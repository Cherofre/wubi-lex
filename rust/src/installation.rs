//! Read-only Windows target discovery and workspace-only backup/rollback rehearsal.
//! No ACL, registry, process termination or writes to real targets are performed.
use crate::{
    delivery, lex, phrase,
    storage::{Store, hash},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
#[derive(Serialize, Deserialize)]
pub struct Target {
    pub source: String,
    pub sha256: String,
    pub snapshot: String,
    pub trial: String,
}
#[derive(Serialize, Deserialize)]
pub struct PhraseCandidate {
    pub first_target: usize,
    pub candidate: String,
    pub sha256: String,
    pub records: usize,
    pub retained: usize,
    #[serde(default)]
    pub retired: usize,
    #[serde(default)]
    pub history_steps: Option<usize>,
}
#[derive(Serialize, Deserialize)]
pub struct Plan {
    #[serde(default)]
    pub phrases: Option<PhraseCandidate>,
    #[serde(default)]
    pub project_sha256: Option<String>,
    #[serde(default)]
    pub incompatible: usize,
    pub version: u32,
    pub id: String,
    pub candidate: String,
    pub candidate_sha256: String,
    pub records: usize,
    pub targets: Vec<Target>,
    pub real_installation: bool,
    pub phrase_review_required: bool,
    #[serde(default)]
    pub phrase_excluded_count: usize,
}
pub use crate::phrase::codes as phrase_codes;
pub fn windows_targets() -> Vec<PathBuf> {
    let win = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into());
    [
        "InputMethod/CHS",
        "System32/InputMethod/CHS",
        "SysWOW64/InputMethod/CHS",
    ]
    .iter()
    .flat_map(|dir| {
        let base = win.join(dir);
        ["ChsWubi.lex", "ChsWubiNew.lex"]
            .iter()
            .map(move |name| base.join(name))
    })
    .filter(|p| p.is_file())
    .collect()
}
pub fn user_phrase_targets() -> Result<Vec<PathBuf>> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").context("找不到当前用户的 AppData")?)
        .join("Microsoft/InputMethod/Chs");
    let mut paths = vec![];
    for name in ["ChsWubiEUDPv1.lex", "ChsWubiEUDPv2.lex"] {
        let path = dir.join(name);
        if path.try_exists()? {
            paths.push(path);
        }
    }
    Ok(paths)
}

// Index only completed installations whose journals bind the plan to the
// same Windows targets. Unverified previews never establish phrase ownership.
struct Link {
    originals: Vec<(PathBuf, String)>,
}
type History = std::collections::HashMap<String, Option<Link>>;
fn index_history(store: &Store, users: &[PathBuf], history: &mut History) -> Result<()> {
    let folder = store.resolve("installation-sandbox")?;
    if !folder.try_exists()? {
        return Ok(());
    }
    for item in fs::read_dir(folder)? {
        let item = item?;
        let id = item.file_name().to_string_lossy().into_owned();
        if uuid::Uuid::parse_str(&id).is_err() || !item.file_type()?.is_dir() {
            continue;
        }
        let base = format!("installation-sandbox/{id}");
        let journal = store.resolve(&format!("{base}/system-journal.json"))?;
        if !journal.is_file() {
            continue;
        }
        let Ok(log) = serde_json::from_slice::<serde_json::Value>(&fs::read(journal)?) else {
            continue;
        };
        if log["phase"] != "installed" {
            continue;
        }
        let path = store.resolve(&format!("{base}/plan.json"))?;
        if !path.is_file() {
            continue;
        }
        let bytes = fs::read(path)?;
        if log["plan_hash"] != hash(&bytes) {
            continue;
        }
        let plan: Plan = serde_json::from_slice(&bytes)?;
        let Some(p) = &plan.phrases else { continue };
        if plan.id != id {
            continue;
        }
        plan.validate_layout()?;
        let targets = &plan.targets[p.first_target..];
        if targets.len() != users.len()
            || !targets.iter().zip(users).all(|(t, u)| {
                u.canonicalize().is_ok_and(|v| {
                    v.to_string_lossy()
                        .trim_start_matches(r"\\?\")
                        .eq_ignore_ascii_case(&t.source)
                })
            })
        {
            continue;
        }
        let mut originals = vec![];
        for (i, t) in targets.iter().enumerate() {
            ensure!(
                t.snapshot == format!("{base}/original/{}.lex", p.first_target + i),
                "原短语备份路径无效"
            );
            originals.push((store.resolve(&t.snapshot)?, t.sha256.clone()));
        }
        history
            .entry(p.sha256.clone())
            .and_modify(|link| *link = None)
            .or_insert(Some(Link { originals }));
    }
    Ok(())
}

// Follow exact file hashes back through earlier installations only when the
// user requested the workspace-wide preview. Stop at a modification or gap.
// If there is a fork or cycle, do not discard any live phrases.
fn previous_user_rows(
    store: &Store,
    users: &[PathBuf],
    old: &[Vec<u8>],
    home: Option<&std::path::Path>,
) -> Result<Option<(phrase::Existing, usize)>> {
    let Some(first) = old.first() else {
        return Ok(None);
    };
    if old.iter().any(|bytes| bytes != first) {
        return Ok(None);
    }
    let mut history = History::new();
    if let Some(home) = home {
        ensure!(home.is_dir(), "请指定已有方案根目录");
        let root = Store::system_recovery(home)?;
        let mut member = root.root == store.root;
        index_history(&root, users, &mut history)?;
        let (names, archived) = crate::schemes::catalog(&root.root)?;
        for name in names.into_iter().chain(archived) {
            let folder = root.resolve(&format!("schemes/{name}"))?;
            let child = Store::system_recovery(&folder)?;
            member |= child.root == store.root;
            index_history(&child, users, &mut history)?;
        }
        ensure!(member, "当前方案不在指定方案根目录中");
    } else {
        index_history(store, users, &mut history)?;
    }
    let mut key = hash(first);
    let mut visited = std::collections::HashSet::new();
    let mut baseline = None;
    while let Some(link) = history.get(&key) {
        let Some(link) = link else { return Ok(None) };
        if !visited.insert(key.clone()) {
            return Ok(None);
        }
        let mut prior: Option<phrase::Existing> = None;
        for (path, expected) in &link.originals {
            let bytes = fs::read(path)?;
            ensure!(hash(&bytes) == *expected, "原短语备份校验失败，请先核对");
            let parsed = phrase::read(&bytes)?;
            if let Some(prev) = &prior {
                ensure!(prev.rows == parsed.rows, "原短语备份不一致，请先核对");
            }
            prior = Some(parsed);
        }
        baseline = prior;
        let previous = &link.originals[0].1;
        if home.is_none() || link.originals.iter().any(|(_, s)| s != previous) {
            break;
        }
        key.clone_from(previous);
    }
    Ok(baseline.map(|b| (b, visited.len())))
}

/// Read each user file once. Split and back up exactly the same bytes.
pub fn prepare_scheme(
    store: &mut Store,
    main: &[PathBuf],
    users: &[PathBuf],
    skip: bool,
) -> Result<(String, Plan)> {
    prepare_with_history(store, main, users, skip, None)
}

pub fn prepare_with_history(
    store: &mut Store,
    main: &[PathBuf],
    users: &[PathBuf],
    skip: bool,
    history_home: Option<&std::path::Path>,
) -> Result<(String, Plan)> {
    let project_sha256 = Some(store.saved_checksum()?);
    ensure!(!main.is_empty(), "未找到微软五笔主词库，请先启用微软五笔");
    let mut old = Vec::new();
    let mut existing = None;
    for path in users {
        let bytes = fs::read(path)?;
        let parsed = phrase::read(&bytes).context("用户短语库格式不受支持，未修改任何原件")?;
        if let Some(prev) = &existing {
            let prev: &phrase::Existing = prev;
            ensure!(
                prev.rows == parsed.rows && prev.deleted == parsed.deleted,
                "两份用户短语库内容不一致，请先核对，未覆盖任一份"
            );
        }
        existing = Some(parsed);
        old.push(bytes);
    }
    let mut existing = existing.unwrap_or_default();
    let mut generated = std::collections::HashSet::new();
    let mut history_steps = history_home.map(|_| 0);
    if let Some((mut original, depth)) = previous_user_rows(store, users, &old, history_home)? {
        history_steps = history_home.map(|_| depth);
        let live: std::collections::HashSet<_> =
            existing.rows.iter().map(|r| (&r.code, &r.word)).collect();
        original.rows.retain(|r| live.contains(&(&r.code, &r.word)));
        generated.extend(existing.rows.into_iter().map(|r| (r.code, r.word)));
        for r in &original.rows {
            generated.remove(&(r.code.clone(), r.word.clone()));
        }
        existing.rows = original.rows;
    }
    let split = delivery::split_existing(&store.project, None, existing)?;
    if !generated.is_empty() {
        for r in &split.phrases {
            generated.remove(&(r.code.clone(), r.word.clone()));
        }
        for r in &split.main {
            generated.remove(&(r.code.clone(), r.word.clone()));
        }
    }
    ensure!(
        skip || split.excluded.is_empty(),
        "有 {} 条不兼容编码或宏，请先确认排除并保留报告",
        split.excluded.len()
    );
    ensure!(!split.main.is_empty(), "方案没有可安装的主词库候选");
    ensure!(
        split.phrases.is_empty() || !users.is_empty(),
        "未找到微软五笔用户短语库，请先在微软五笔添加一条自定义短语，再生成计划"
    );
    let bytes = lex::write(&split.main)?;
    ensure!(
        lex::read(&bytes)?.len() == split.main.len(),
        "主词库回读校验失败"
    );
    let id = uuid::Uuid::new_v4().to_string();
    let base = format!("installation-sandbox/{id}");
    let mut plan = Plan {
        version: 2,
        id,
        project_sha256,
        candidate: format!("{base}/candidate.lex"),
        candidate_sha256: hash(&bytes),
        records: split.main.len(),
        targets: vec![],
        real_installation: false,
        phrase_review_required: false,
        phrase_excluded_count: 0,
        phrases: None,
        incompatible: split.excluded.len(),
    };
    let mut writes = vec![
        (plan.candidate.clone(), bytes),
        (
            format!("{base}/split-report.json"),
            serde_json::to_vec_pretty(&split.report)?,
        ),
        (
            format!("{base}/incompatible.json"),
            serde_json::to_vec_pretty(&split.excluded)?,
        ),
    ];
    for source in main {
        let bytes = fs::read(source)?;
        lex::read(&bytes)?;
        add_target(&mut plan, &mut writes, source, bytes)?;
    }
    if !users.is_empty() {
        let bytes = phrase::write(&split.phrases)?;
        let file = format!("{base}/phrases.lex");
        plan.phrases = Some(PhraseCandidate {
            first_target: plan.targets.len(),
            candidate: file.clone(),
            sha256: hash(&bytes),
            records: split.phrases.len(),
            retired: generated.len(),
            history_steps,
            retained: split
                .phrases
                .iter()
                .filter(|r| !split.is_project_phrase(r))
                .count(),
        });
        if !generated.is_empty() {
            let mut retired = generated.into_iter().collect::<Vec<_>>();
            retired.sort();
            writes.push((
                format!("{base}/retired-phrases.json"),
                serde_json::to_vec_pretty(&retired)?,
            ));
        }
        writes.push((file, bytes));
        for (path, bytes) in users.iter().zip(old) {
            add_target(&mut plan, &mut writes, path, bytes)?;
        }
    }
    let path = format!("{base}/plan.json");
    writes.push((path.clone(), serde_json::to_vec_pretty(&plan)?));
    store.export_batch(writes, "整套方案安装预览与主词库、用户短语原件备份")?;
    Ok((path, plan))
}

fn add_target(
    plan: &mut Plan,
    writes: &mut Vec<(String, Vec<u8>)>,
    source: &std::path::Path,
    bytes: Vec<u8>,
) -> Result<()> {
    let i = plan.targets.len();
    let base = format!("installation-sandbox/{}", plan.id);
    let snapshot = format!("{base}/original/{i}.lex");
    let trial = format!("{base}/targets/{i}.lex");
    let source = source
        .canonicalize()?
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    ensure!(
        !plan
            .targets
            .iter()
            .any(|t| t.source.eq_ignore_ascii_case(&source)),
        "重复安装目标"
    );
    plan.targets.push(Target {
        source,
        sha256: hash(&bytes),
        snapshot: snapshot.clone(),
        trial: trial.clone(),
    });
    writes.push((snapshot, bytes.clone()));
    writes.push((trial, bytes));
    Ok(())
}

impl Plan {
    pub fn validate_layout(&self) -> Result<()> {
        ensure!(
            matches!(self.version, 1 | 2)
                && !self.real_installation
                && uuid::Uuid::parse_str(&self.id).is_ok(),
            "安装计划版本或标识无效"
        );
        if let Some(p) = &self.phrases {
            ensure!(
                self.version == 2
                    && p.first_target > 0
                    && p.first_target < self.targets.len()
                    && self.targets.len() - p.first_target <= 2
                    && p.candidate == format!("installation-sandbox/{}/phrases.lex", self.id),
                "短语计划目标或路径无效"
            );
        }
        Ok(())
    }
    pub fn phrase_bytes(&self, store: &Store) -> Result<Option<Vec<u8>>> {
        self.validate_layout()?;
        let Some(p) = &self.phrases else {
            return Ok(None);
        };
        let bytes = fs::read(store.resolve(&p.candidate)?)?;
        ensure!(hash(&bytes) == p.sha256, "短语候选文件已改变");
        let parsed = phrase::read(&bytes)?;
        ensure!(
            parsed.deleted == 0 && parsed.rows.len() == p.records,
            "短语候选数不符"
        );
        Ok(Some(bytes))
    }
}

pub fn prepare(store: &mut Store, candidate: &[u8], sources: &[PathBuf]) -> Result<(String, Plan)> {
    prepare_supported(store, candidate, sources, false)
}
pub fn prepare_supported(
    store: &mut Store,
    candidate: &[u8],
    sources: &[PathBuf],
    exclude_phrases: bool,
) -> Result<(String, Plan)> {
    let entries = lex::read(candidate)?;
    ensure!(!entries.is_empty(), "不能安装空词库");
    let codes = phrase_codes(&entries);
    let excluded: Vec<_> = entries
        .iter()
        .filter(|e| codes.contains(&e.code))
        .cloned()
        .collect();
    let supported: Vec<_> = entries
        .iter()
        .filter(|e| !exclude_phrases || !codes.contains(&e.code))
        .cloned()
        .collect();
    ensure!(!supported.is_empty(), "排除短语编码后没有可安装词条");
    let bytes = if exclude_phrases {
        lex::write(&supported)?
    } else {
        candidate.to_vec()
    };
    let id = uuid::Uuid::new_v4().to_string();
    let base = format!("installation-sandbox/{id}");
    let mut plan = Plan {
        version: 1,
        project_sha256: None,
        phrases: None,
        incompatible: 0,
        id,
        candidate: format!("{base}/candidate.lex"),
        candidate_sha256: hash(&bytes),
        records: supported.len(),
        targets: vec![],
        real_installation: false,
        phrase_review_required: !exclude_phrases && !excluded.is_empty(),
        phrase_excluded_count: if exclude_phrases { excluded.len() } else { 0 },
    };
    let mut writes = vec![(plan.candidate.clone(), bytes)];
    if exclude_phrases && !excluded.is_empty() {
        writes.push((
            format!("{base}/phrase-excluded.json"),
            serde_json::to_vec_pretty(&excluded)?,
        ));
    }
    for source in sources {
        let bytes = fs::read(source)?;
        lex::read(&bytes)?;
        add_target(&mut plan, &mut writes, source, bytes)?;
    }
    let name = format!("{base}/plan.json");
    writes.push((name.clone(), serde_json::to_vec_pretty(&plan)?));
    store.export_batch(writes, "安装预览：只读系统目标，写入工作目录")?;
    Ok((name, plan))
}
pub fn exercise(store: &mut Store, plan_path: &str) -> Result<String> {
    exercise_with_hook(store, plan_path, || Ok(()))
}
fn exercise_with_hook(
    store: &mut Store,
    plan_path: &str,
    hook: impl FnOnce() -> Result<()>,
) -> Result<String> {
    ensure!(
        plan_path.starts_with("installation-sandbox/"),
        "请选择工作目录安装预览"
    );
    let plan_bytes = fs::read(store.resolve(plan_path)?)?;
    let plan: Plan = serde_json::from_slice(&plan_bytes)?;
    ensure!(
        plan.validate_layout().is_ok()
            && plan_path == format!("installation-sandbox/{}/plan.json", plan.id),
        "预览计划无效"
    );
    ensure!(
        !plan.targets.is_empty(),
        "未检测到系统词库，无法进行对应副本演练"
    );
    let base = format!("installation-sandbox/{}/", plan.id);
    ensure!(
        plan.candidate == format!("{base}candidate.lex"),
        "候选路径无效"
    );
    let candidate = fs::read(store.resolve(&plan.candidate)?)?;
    ensure!(
        hash(&candidate) == plan.candidate_sha256,
        "候选文件已改变，请重新预览"
    );
    lex::read(&candidate)?;
    let phrases = plan.phrase_bytes(store)?;
    let data_for = |index: usize| -> &Vec<u8> {
        if plan
            .phrases
            .as_ref()
            .is_some_and(|p| index >= p.first_target)
        {
            phrases.as_ref().unwrap()
        } else {
            &candidate
        }
    };
    let mut restore = vec![];
    for (i, t) in plan.targets.iter().enumerate() {
        ensure!(
            t.snapshot == format!("{base}original/{i}.lex")
                && t.trial == format!("{base}targets/{i}.lex"),
            "演练路径无效"
        );
        let old = fs::read(store.resolve(&t.snapshot)?)?;
        ensure!(
            hash(&old) == t.sha256 && hash(&fs::read(&t.source)?) == t.sha256,
            "原目标或备份已改变"
        );
        restore.push((t.trial.clone(), old));
    }
    store.export_batch(
        plan.targets
            .iter()
            .enumerate()
            .map(|(i, t)| (t.trial.clone(), data_for(i).clone()))
            .collect(),
        "安装演练：应用到临时副本",
    )?;
    let applied = (|| -> Result<()> {
        for (i, t) in plan.targets.iter().enumerate() {
            ensure!(
                fs::read(store.resolve(&t.trial)?)? == *data_for(i),
                "应用校验失败"
            );
        }
        hook()
    })();
    store.export_batch(restore, "安装演练：恢复原始副本")?;
    for t in &plan.targets {
        ensure!(
            hash(&fs::read(store.resolve(&t.trial)?)?) == t.sha256
                && hash(&fs::read(&t.source)?) == t.sha256,
            "恢复或真实目标校验失败"
        );
    }
    let report = format!("{base}rehearsal.json");
    store.export_batch(vec![(report.clone(),serde_json::to_vec_pretty(&serde_json::json!({"plan_sha256":hash(&plan_bytes),"targets":plan.targets.len(),"backup_verified":true,"rollback_verified":true,"real_targets_unchanged":true,"real_installation":false,"simulated_failure":applied.is_err()}))?)],"安装演练验证报告")?;
    applied?;
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Entry;
    #[test]
    fn phrase_boundary_is_explicit_and_single_letter_codes_remain_supported() {
        let entries = vec![
            Entry::new("a", "工"),
            Entry::new("abz", "特殊"),
            Entry::new("zzzz", "短语"),
            Entry::new("aaaa", "多字词"),
            Entry::new("aaaa", "𠀀"),
        ];
        let codes = phrase_codes(&entries);
        assert!(!codes.contains("a"));
        assert!(codes.contains("abz"));
        assert!(codes.contains("aaaa"));
        let d = tempfile::tempdir().unwrap();
        let mut s = Store::open(d.path()).unwrap();
        let candidate = lex::write(&entries).unwrap();
        let (_, blocked) = prepare(&mut s, &candidate, &[]).unwrap();
        assert!(blocked.phrase_review_required);
        let (_, plan) = prepare_supported(&mut s, &candidate, &[], true).unwrap();
        assert!(!plan.phrase_review_required);
        assert_eq!(plan.phrase_excluded_count, 4);
        assert_eq!(
            lex::read(&fs::read(s.resolve(&plan.candidate).unwrap()).unwrap()).unwrap()[0].code,
            "a"
        );
        assert_eq!(candidate, lex::write(&entries).unwrap());
    }
    #[test]
    fn only_verified_installed_phrases_are_retired_after_detaching() {
        use crate::{model::Table, phrase::Phrase};
        let d = tempfile::tempdir().unwrap();
        let mut store = Store::open(d.path()).unwrap();
        let main = [d.path().join("ChsWubi.lex")];
        let users = [d.path().join("phrases.lex")];
        fs::write(&main[0], lex::write(&[Entry::new("aa", "甲")]).unwrap()).unwrap();
        let personal = Phrase {
            code: "zz".into(),
            word: "原有".into(),
            position: 2,
        };
        fs::write(
            &users[0],
            phrase::write(std::slice::from_ref(&personal)).unwrap(),
        )
        .unwrap();
        for (name, entries) in [
            ("main", vec![Entry::new("aa", "甲")]),
            (
                "symbols",
                vec![Entry::new("zz", "☆"), Entry::new("zz", "原有")],
            ),
        ] {
            store.project.tables.push(Table {
                alias: name.into(),
                format: "flypy".into(),
                relative_path: format!("work/{name}.txt"),
                entries,
                ..Default::default()
            });
        }
        store.project.assign_ids();
        store.save().unwrap();
        let (path, plan) = prepare_scheme(&mut store, &main, &users, false).unwrap();
        let candidate = plan.phrase_bytes(&store).unwrap().unwrap();
        fs::write(&users[0], &candidate).unwrap();
        store.detach_tables(&["work/symbols.txt".into()]).unwrap();
        let preview = |s: &mut Store| {
            let (_, plan) = prepare_scheme(s, &main, &users, false).unwrap();
            let data = phrase::read(&plan.phrase_bytes(s).unwrap().unwrap()).unwrap();
            (plan.phrases.unwrap().retired, data.rows)
        };
        assert_eq!(preview(&mut store).1.len(), 2);
        let journal = store
            .resolve(&path)
            .unwrap()
            .with_file_name("system-journal.json");
        let checksum = hash(&fs::read(store.resolve(&path).unwrap()).unwrap());
        fs::write(
            journal,
            serde_json::to_vec(&serde_json::json!({"phase":"installed","plan_hash":checksum}))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(preview(&mut store), (1, vec![personal]));
        assert_eq!(fs::read(&users[0]).unwrap(), candidate);
        let mut changed = phrase::read(&candidate).unwrap().rows;
        changed.push(Phrase {
            code: "za".into(),
            word: "手动添加".into(),
            position: 1,
        });
        fs::write(&users[0], phrase::write(&changed).unwrap()).unwrap();
        let (retired, rows) = preview(&mut store);
        assert_eq!((retired, rows.len()), (0, 3));
    }
    #[test]
    fn workspace_history_retires_only_generated_phrases_with_contiguous_verified_backups() {
        use crate::{model::Table, phrase::Phrase};
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let main = [home.join("ChsWubi.lex")];
        let users = [home.join("phrases.lex")];
        let personal = Phrase {
            code: "zz".into(),
            word: "个人".into(),
            position: 1,
        };
        fs::write(&main[0], lex::write(&[Entry::new("a", "甲")]).unwrap()).unwrap();
        fs::write(
            &users[0],
            phrase::write(std::slice::from_ref(&personal)).unwrap(),
        )
        .unwrap();
        let install_copy = |store: &mut Store, word: &str| {
            store.project.tables.push(Table {
                format: "flypy".into(),
                alias: "首选字词".into(),
                relative_path: "work/base.txt".into(),
                entries: vec![Entry::new("a", "甲"), Entry::new("zmb", word)],
                ..Default::default()
            });
            store.project.assign_ids();
            store.save().unwrap();
            let (file, plan) = prepare_scheme(store, &main, &users, false).unwrap();
            fs::write(&users[0], plan.phrase_bytes(store).unwrap().unwrap()).unwrap();
            let plan_path = store.resolve(&file).unwrap();
            let journal = plan_path.with_file_name("system-journal.json");
            fs::write(
                &journal,
                serde_json::to_vec(&serde_json::json!({
                    "phase":"installed","plan_hash":hash(&fs::read(&plan_path).unwrap())
                }))
                .unwrap(),
            )
            .unwrap();
            (journal, store.resolve(&plan.targets[1].snapshot).unwrap())
        };
        let mut base = Store::open(home).unwrap();
        let (journal, original) = install_copy(&mut base, "自命不凡");
        let mut next = Store::open(&home.join("schemes/new")).unwrap();
        install_copy(&mut next, "怎么办");
        let live = fs::read(&users[0]).unwrap();
        let ordinary = prepare_scheme(&mut next, &main, &users, false).unwrap().1;
        assert_eq!(ordinary.phrases.unwrap().retired, 0);
        let preview = |s: &mut Store| prepare_with_history(s, &main, &users, false, Some(home));
        let (file, plan) = preview(&mut next).unwrap();
        let data = phrase::read(&plan.phrase_bytes(&next).unwrap().unwrap()).unwrap();
        let info = plan.phrases.unwrap();
        assert_eq!((info.history_steps, info.retired), (Some(2), 1));
        assert!(data.rows.contains(&personal));
        assert!(data.rows.iter().any(|r| r.word == "怎么办"));
        assert!(!data.rows.iter().any(|r| r.word == "自命不凡"));
        let retired = next
            .resolve(&file)
            .unwrap()
            .with_file_name("retired-phrases.json");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(retired).unwrap()).unwrap(),
            serde_json::json!([["zmb", "自命不凡"]])
        );
        // A gap in history must preserve the earlier record. Corrupt original
        // bytes on a matching chain must block that preview.
        fs::write(&original, b"damaged").unwrap();
        assert!(preview(&mut next).is_err());
        fs::write(&journal, b"{}").unwrap();
        let info = preview(&mut next).unwrap().1.phrases.unwrap();
        assert_eq!((info.history_steps, info.retired), (Some(1), 0));
        assert_eq!(fs::read(&users[0]).unwrap(), live);
        let mut rows = phrase::read(&live).unwrap().rows;
        rows.push(Phrase {
            code: "za".into(),
            position: 1,
            word: "手动添加".into(),
        });
        fs::write(&users[0], phrase::write(&rows).unwrap()).unwrap();
        let info = preview(&mut next).unwrap().1.phrases.unwrap();
        assert_eq!((info.history_steps, info.retired), (Some(0), 0));
    }
    #[test]
    fn rehearsal_and_failure_never_modify_original_target() {
        for failure in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let source = d.path().join("ChsWubi.lex");
            let original = lex::write(&[Entry::new("aa", "原系统词")]).unwrap();
            fs::write(&source, &original).unwrap();
            let mut s = Store::open(&d.path().join("workspace")).unwrap();
            let candidate = lex::write(&[Entry::new("ab", "新词")]).unwrap();
            let (path, plan) = prepare(&mut s, &candidate, std::slice::from_ref(&source)).unwrap();
            let result = exercise_with_hook(&mut s, &path, || {
                ensure!(!failure, "应用后模拟故障");
                Ok(())
            });
            assert_eq!(result.is_err(), failure);
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(
                fs::read(s.resolve(&plan.targets[0].trial).unwrap()).unwrap(),
                original
            );
            assert_eq!(
                fs::read(s.resolve(&plan.targets[0].snapshot).unwrap()).unwrap(),
                original
            );
            assert!(s.backups().unwrap().len() >= 2);
        }
    }
}
