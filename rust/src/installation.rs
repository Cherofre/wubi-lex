//! Read-only Windows target discovery and workspace-only backup/rollback rehearsal.
//! No ACL, registry, process termination or writes to real targets are performed.
use crate::{
    lex,
    storage::{Store, hash},
};
use anyhow::{Result, ensure};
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
pub struct Plan {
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
/// Mirrors the retained key-name compatibility check; z codes require the
/// separate Windows phrase protocol and cannot be installed as ordinary lex.
pub fn phrase_codes(entries: &[crate::model::Entry]) -> std::collections::HashSet<String> {
    let mut groups = std::collections::HashMap::<&str, Vec<&crate::model::Entry>>::new();
    for e in entries.iter().filter(|e| !e.deleted) {
        groups.entry(&e.code).or_default().push(e);
    }
    groups
        .into_iter()
        .filter_map(|(code, rows)| {
            if code.contains('z') {
                return Some(code.to_string());
            }
            let key = code.len() == 4 && code.bytes().all(|c| c == code.as_bytes()[0]);
            if !key {
                return None;
            }
            let (mut common, mut rare, mut word) = (0, 0, false);
            for e in &rows {
                if e.word.chars().count() == 1 {
                    let (bytes, _, errors) = encoding_rs::GBK.encode(&e.word);
                    let gb2312 = !errors
                        && (e.word.is_ascii()
                            || (bytes.len() == 2
                                && (0xa1..=0xf7).contains(&bytes[0])
                                && (0xa1..=0xfe).contains(&bytes[1])));
                    if gb2312 {
                        common += 1;
                    } else if word {
                        rare += 1;
                    }
                } else {
                    word = true;
                }
            }
            ((common > 0 && common + rare > 4 && rows.len() >= 9) || (common == 0 && rare > 0))
                .then(|| code.to_string())
        })
        .collect()
}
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
    for (i, source) in sources.iter().enumerate() {
        let bytes = fs::read(source)?;
        lex::read(&bytes)?;
        let snapshot = format!("{base}/original/{i}.lex");
        let trial = format!("{base}/targets/{i}.lex");
        plan.targets.push(Target {
            source: source
                .canonicalize()?
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .into(),
            sha256: hash(&bytes),
            snapshot: snapshot.clone(),
            trial: trial.clone(),
        });
        writes.push((snapshot, bytes.clone()));
        writes.push((trial, bytes));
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
    let plan: Plan = serde_json::from_slice(&fs::read(store.resolve(plan_path)?)?)?;
    ensure!(
        plan.version == 1 && !plan.real_installation && uuid::Uuid::parse_str(&plan.id).is_ok(),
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
            .map(|t| (t.trial.clone(), candidate.clone()))
            .collect(),
        "安装演练：应用到临时副本",
    )?;
    let applied = (|| -> Result<()> {
        for t in &plan.targets {
            ensure!(
                hash(&fs::read(store.resolve(&t.trial)?)?) == plan.candidate_sha256,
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
    store.export_batch(vec![(report.clone(),serde_json::to_vec_pretty(&serde_json::json!({"targets":plan.targets.len(),"backup_verified":true,"rollback_verified":true,"real_targets_unchanged":true,"real_installation":false,"simulated_failure":applied.is_err()}))?)],"安装演练验证报告")?;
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
