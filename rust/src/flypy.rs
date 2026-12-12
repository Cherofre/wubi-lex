use crate::model::{Entry, Project, Table};
use anyhow::{Result, ensure};
use std::collections::{HashMap, HashSet};

pub fn parse(text: &str, relative_path: &str) -> Result<Table> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let category = lines
        .next()
        .and_then(|l| l.strip_prefix("---config@码表分类="));
    let alias = lines
        .next()
        .and_then(|l| l.strip_prefix("---config@码表别名="));
    ensure!(
        category.is_some() && alias.is_some(),
        "缺少两行小鹤 config 头：{relative_path}"
    );
    let mut table = Table {
        alias: alias.unwrap().into(),
        category: category.unwrap().into(),
        relative_path: relative_path.into(),
        format: "flypy".into(),
        ..Table::default()
    };
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() || line.starts_with("//") {
            continue;
        }
        let Some((word, raw)) = line.split_once('\t') else {
            anyhow::bail!("第 {} 行缺少 Tab", index + 3);
        };
        let code = raw.replace("#固", "").replace("#删", "").trim().to_string();
        ensure!(
            !word.is_empty() && !code.is_empty() && !code.contains(['\t', '\n', '\r', '#']),
            "第 {} 行词条或编码错误",
            index + 3
        );
        table.entries.push(Entry {
            id: table.entries.len() as u64 + 1,
            word: word.into(),
            code,
            fixed: raw.contains("#固"),
            deleted: raw.contains("#删"),
            source_line: index + 3,
            source_path: String::new(),
            weight: None,
        });
    }
    Ok(table)
}
pub fn write(table: &Table) -> Result<Vec<u8>> {
    ensure!(
        !table.alias.contains(['\n', '\r']) && !table.category.contains(['\n', '\r']),
        "头部含换行"
    );
    let mut s = format!(
        "\u{feff}---config@码表分类={}\r\n---config@码表别名={}\r\n",
        table.category, table.alias
    );
    for e in &table.entries {
        ensure!(
            !e.word.is_empty()
                && !e.word.starts_with("//")
                && e.code.trim() == e.code
                && !e.word.contains(['\t', '\r', '\n', '\0'])
                && !e.code.is_empty()
                && !e.code.contains(['\t', '\r', '\n', '#', '\0']),
            "不能保存非法小鹤行"
        );
        s.push_str(&format!(
            "{}\t{}{}{}\r\n",
            e.word,
            e.code,
            if e.deleted { "#删" } else { "" },
            if e.fixed { "#固" } else { "" }
        ));
    }
    parse(&s, &table.relative_path)?;
    Ok(s.into_bytes())
}
pub fn candidate_key(code: &str) -> String {
    code.trim().to_lowercase().chars().take(3).collect()
}
pub fn move_entry(table: &mut Table, from: usize, to: usize) -> Result<()> {
    ensure!(
        from < table.entries.len() && to < table.entries.len(),
        "移动索引越界"
    );
    let entry = table.entries.remove(from);
    table.entries.insert(to, entry);
    Ok(())
}
pub fn prefer(table: &mut Table, index: usize, fallback: bool) -> Result<usize> {
    ensure!(index < table.entries.len(), "选择无效");
    let key = candidate_key(&table.entries[index].code);
    let target = table
        .entries
        .iter()
        .enumerate()
        .find(|(i, e)| *i != index && candidate_key(&e.code) == key)
        .map(|(i, _)| i)
        .unwrap_or(if fallback { 0 } else { index });
    if target < index {
        move_entry(table, index, target)?;
        Ok(target)
    } else {
        Ok(index)
    }
}
fn priority(t: &Table) -> usize {
    if t.alias.contains("用户") {
        0
    } else if t.category == "微软五笔导入" || t.alias.contains("首选字词") {
        10
    } else if t.alias.contains("次选字词") {
        30
    } else if t.alias.contains("二重简码") {
        40
    } else {
        100
    }
}
pub fn to_wubi(project: &Project) -> Vec<Entry> {
    if project.tables.iter().all(|t| t.format == "lex") {
        return project
            .tables
            .iter()
            .flat_map(|t| t.entries.iter().filter(|e| !e.deleted).cloned())
            .collect();
    }
    let mut records = Vec::new();
    for (ti, t) in project.tables.iter().enumerate() {
        if t.format == "lex" {
            continue;
        }
        for (ei, e) in t.entries.iter().enumerate() {
            if !e.deleted {
                records.push((priority(t), ti, ei, e));
            }
        }
    }
    records.sort_by_key(|(p, ti, ei, _)| (*p, *ti, *ei));
    let codes: HashSet<_> = project
        .tables
        .iter()
        .flat_map(|t| {
            t.entries
                .iter()
                .filter(|e| !e.deleted)
                .map(|e| e.code.as_str())
        })
        .collect();
    let mut groups: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, r) in records.iter().enumerate() {
        if r.3.code.is_ascii() && r.3.code.len() == 4 {
            groups.entry(&r.3.code[..3]).or_default().push(i);
        }
    }
    let mut ranks = HashMap::new();
    for group in groups.values() {
        for (rank, index) in group.iter().enumerate() {
            ranks.insert(*index, rank);
        }
    }
    let mut anchors = HashSet::new();
    let mut seen = HashSet::new();
    let mut output = Vec::new();
    for (i, r) in records.iter().enumerate() {
        let e = r.3;
        if e.code.is_ascii() && e.code.len() == 4 {
            let prefix = &e.code[..3];
            let group = &groups[prefix];
            if group.len() > 1
                && !codes.contains(prefix)
                && !anchors.contains(prefix)
                && group[0] == i
                && r.0 <= 10
            {
                output.push(Entry::new(prefix, &e.word));
                anchors.insert(prefix);
            }
        }
        if !seen.insert((&e.code, &e.word)) {
            continue;
        }
        let mut entry = e.clone();
        entry.fixed = false;
        entry.deleted = false;
        if e.code.is_ascii() && e.code.len() == 4 && groups[&e.code[..3]].len() > 1 && r.0 <= 10 {
            // Do not wrap at 65536: lex writer validates the representable range below.
            entry.weight = u16::try_from(ranks[&i]).ok();
        }
        output.push(entry);
    }
    // Existing lex records retain their duplicate candidates and explicit weights,
    // even when a project also contains Flypy tables. Flypy-only anchor/dedup rules
    // must never rewrite another lexicon's records.
    output.extend(
        project
            .tables
            .iter()
            .filter(|t| t.format == "lex")
            .flat_map(|t| t.entries.iter().filter(|e| !e.deleted).cloned()),
    );
    output
}
pub fn to_wubi_text(project: &Project) -> String {
    to_wubi(project)
        .iter()
        .map(|e| match e.weight {
            Some(w) => format!("{}\t{}\t{}\r\n", e.code, e.word, w),
            None => format!("{}\t{}\r\n", e.code, e.word),
        })
        .collect()
}

#[derive(Default, Debug, serde::Serialize)]
pub struct MergeStats {
    pub added: usize,
    pub updated: usize,
    pub deleted: usize,
    pub fixed: usize,
}
fn ensure_user(project: &mut Project, incoming: &Table) -> usize {
    if let Some(i) = project
        .tables
        .iter()
        .position(|t| t.format == "flypy" && t.alias.contains("用户"))
    {
        return i;
    }
    project.tables.push(Table {
        alias: if !incoming.alias.contains("用户") {
            "用户".into()
        } else {
            incoming.alias.clone()
        },
        category: if incoming.category.is_empty() {
            "主码-用户码表".into()
        } else {
            incoming.category.clone()
        },
        relative_path: format!("work/用户-{}.txt", uuid::Uuid::new_v4()),
        format: "flypy".into(),
        entries: vec![],
        source_path: incoming.source_path.clone(),
    });
    project.tables.len() - 1
}
pub fn merge_user(project: &mut Project, incoming: &Table) -> Result<MergeStats> {
    ensure!(incoming.format == "flypy", "合并用户表需要小鹤文本");
    write(incoming)?;
    let mut stats = MergeStats::default();
    let mut next_id = project.next_id();
    for src in &incoming.entries {
        if src.deleted {
            let mut marked = 0;
            for t in project.tables.iter_mut().filter(|t| t.format == "flypy") {
                for e in &mut t.entries {
                    if e.word == src.word && e.code == src.code && !e.deleted {
                        e.deleted = true;
                        marked += 1;
                    }
                }
            }
            stats.deleted += marked;
            if marked != 0 {
                continue;
            }
        }
        let ti = ensure_user(project, incoming);
        let t = &mut project.tables[ti];
        let index = if let Some(i) = t
            .entries
            .iter()
            .position(|e| e.word == src.word && e.code == src.code)
        {
            let entry = &mut t.entries[i];
            entry.fixed |= src.fixed;
            entry.deleted = src.deleted;
            if src.source_line != 0 {
                entry.source_line = src.source_line;
            }
            stats.updated += 1;
            i
        } else {
            let mut entry = src.clone();
            entry.id = next_id;
            next_id += 1;
            t.entries.push(entry);
            if !src.deleted {
                stats.added += 1;
            }
            t.entries.len() - 1
        };
        if src.fixed && !src.deleted {
            prefer(t, index, false)?;
            stats.fixed += 1;
        }
    }
    Ok(stats)
}
