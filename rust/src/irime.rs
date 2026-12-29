//! StableDB text files used by the Flypy iRime scheme. Never write the phone source.
use crate::{
    direct, lex,
    model::Project,
    personal::{self, Profile, Value},
    ranking::{self, Rule},
    storage::Store,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

fn supported(code: &str, word: &str) -> bool {
    !code.is_empty()
        && code
            .bytes()
            .all(|c| c.is_ascii_lowercase() || matches!(c, b';' | b'\''))
        && !word.trim().is_empty()
        && !word.starts_with('#')
        && !word.contains(['\n', '\r', '\t', '\0'])
        && !direct::is_macro(word)
}
/// Explicit, initial migration only. Never re-import a deleted word.
pub fn seed(p: &Project, dir: &Path) -> Result<Profile> {
    let mut groups = BTreeMap::new();
    let mut found = false;
    for (lower, name) in [(false, "flypy_top.txt"), (true, "flypy_user.txt")] {
        let path = dir.join(name);
        if !path.try_exists()? {
            continue;
        }
        found = true;
        let text = fs::read_to_string(path).context("手机词表需要 UTF-8 文本")?;
        for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let parts: Vec<_> = line.split('\t').collect();
            ensure!(
                (2..=3).contains(&parts.len()) && supported(parts[1], parts[0]),
                "{name} 第 {} 行词条或编码不支持",
                n + 1
            );
            let weight = parts
                .get(2)
                .map(|w| w.parse::<u32>())
                .transpose()
                .with_context(|| format!("{name} 第 {} 行权重无效", n + 1))?
                .unwrap_or(0);
            let key = format!("{}\t{}", parts[1], parts[0]);
            if p.personal
                .get(&key)
                .is_some_and(|r| matches!(r.value, Value::Word { deleted: true, .. }))
            {
                continue;
            }
            groups
                .entry(parts[1].to_owned())
                .or_insert_with(Vec::new)
                .push((lower, std::cmp::Reverse(weight), n, parts[0].to_owned()));
        }
    }
    ensure!(found, "目录里没有 flypy_top.txt 或 flypy_user.txt");
    let mut changes = Profile::new();
    let mut existing = BTreeMap::new();
    for e in ranking::build(p, None)?.entries {
        if groups.contains_key(&e.code) {
            existing.entry(e.code).or_insert_with(Vec::new).push(e.word);
        }
    }
    for (code, mut rows) in groups {
        rows.sort();
        let mut top = vec![];
        let mut user = vec![];
        let mut seen = HashSet::new();
        for (lower, _, _, word) in rows {
            if !seen.insert(word.clone()) {
                continue;
            }
            let key = format!("{code}\t{word}");
            let fixed = !lower
                || p.personal
                    .get(&key)
                    .is_some_and(|r| matches!(r.value, Value::Word { fixed: true, .. }));
            personal::set(
                &mut changes,
                key,
                Value::Word {
                    deleted: false,
                    fixed,
                },
            );
            if lower {
                user.push(word)
            } else {
                top.push(word)
            }
        }
        if lex::valid_code(&code) && (!top.is_empty() || user.len() > 1) {
            let pin = top.first().cloned();
            top.extend(
                existing
                    .remove(&code)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|w| !seen.contains(w)),
            );
            top.extend(user);
            personal::set(
                &mut changes,
                code,
                Value::Ranking(Some(Rule { order: top, pin })),
            );
        }
    }
    personal::validate(&changes)?;
    Ok(changes)
}

#[derive(Default, serde::Serialize)]
pub struct Report {
    pub top: usize,
    pub user: usize,
    pub excluded: usize,
    pub deleted: usize,
}
impl Report {
    pub fn summary(&self) -> String {
        format!(
            "置顶 {} · 普通 {} · 排除 {} · 删除标记 {}",
            self.top, self.user, self.excluded, self.deleted
        )
    }
}
pub fn folder(full: bool) -> &'static str {
    if full {
        "exports/irime-full"
    } else {
        "exports/irime"
    }
}
pub fn export(store: &mut Store, full: bool) -> Result<Report> {
    let (report, top, user) = render(&store.project, full)?;
    let dir = folder(full);
    store.export_batch(
        vec![
            (format!("{dir}/flypy_top.txt"), top),
            (format!("{dir}/flypy_user.txt"), user),
            (
                format!("{dir}/report.json"),
                serde_json::to_vec_pretty(&report)?,
            ),
        ],
        "生成 iRime 词表",
    )?;
    Ok(report)
}
pub(crate) fn render(p: &Project, full: bool) -> Result<(Report, Vec<u8>, Vec<u8>)> {
    let mut report = Report::default();
    let mut prefs = BTreeMap::new();
    for (key, rev) in &p.personal {
        if let Value::Word { deleted, fixed } = rev.value {
            let (code, word) = key.split_once('\t').context("无效个人改动")?;
            prefs.insert((code, word), (deleted, fixed));
            report.deleted += usize::from(deleted);
        }
    }
    let output = ranking::build(p, None)?;
    let mut groups = BTreeMap::new();
    let mut seen = HashSet::new();
    for row in output.entries.iter().chain(&output.excluded) {
        let code = row.code.as_str();
        let word = row.word.as_str();
        let pref = prefs.get(&(code, word));
        let ranked = p.rankings.contains_key(code);
        if (!full && !ranked && pref.is_none())
            || pref.is_some_and(|x| x.0)
            || !seen.insert((code, word))
        {
            continue;
        }
        if !supported(code, word) {
            report.excluded += 1;
            continue;
        }
        let fixed = pref.is_some_and(|x| x.1);
        let top = ranked || fixed;
        groups
            .entry((code, top))
            .or_insert_with(Vec::new)
            .push(word);
    }
    let mut top = "# coding: utf-8\n# 置顶词库 · 词条、编码、权重（越大越靠前）\n".to_string();
    let mut user = "# coding: utf-8\n# 用户词库 · 词条、编码、权重（越大越靠前）\n".to_string();
    for ((code, above), words) in groups {
        let (file, count) = if above {
            (&mut top, &mut report.top)
        } else {
            (&mut user, &mut report.user)
        };
        *count += words.len();
        for (index, word) in words.iter().enumerate() {
            file.push_str(&format!("{word}\t{code}\t{}\n", words.len() - index));
        }
    }
    ensure!(
        report.top + report.user > 0 || report.deleted > 0,
        "未找到可导出的手机词条"
    );
    Ok((report, top.into_bytes(), user.into_bytes()))
}
