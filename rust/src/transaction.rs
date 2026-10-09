//! Recoverable multi-file workspace commit. Immutable journal and verified backups
//! are durable before replacement; a checksum marker is the commit point.
use crate::storage::{Store, hash};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
struct Item {
    target: String,
    old_hash: Option<String>,
    new_hash: String,
    stage: String,
    backup: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Plan {
    version: u32,
    id: String,
    created_ms: u128,
    reason: String,
    items: Vec<Item>,
}
pub(crate) struct Transaction {
    plan: Plan,
    checksum: String,
    _lock: Option<fs::File>,
}

// Kernel lock is released on process exit; the lock file may safely remain.
fn lock(store: &Store) -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(store.resolve(".workspace-write.lock")?)?;
    file.try_lock()
        .map_err(|e| anyhow::anyhow!("工作目录正在保存/恢复，或文件锁不可用：{e}"))?;
    Ok(file)
}
pub fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
fn allowed(target: &str) -> bool {
    target == "project.json"
        || target.starts_with("work/")
        || target.starts_with("exports/")
        || target.starts_with("installation-sandbox/")
}
fn create(store: &Store, path: &str, bytes: &[u8]) -> Result<()> {
    let p = store.resolve(path)?;
    fs::create_dir_all(p.parent().unwrap())?;
    let p = store.resolve(path)?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&p)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    ensure!(fs::read(p)? == bytes, "阶段文件校验失败：{path}");
    Ok(())
}
fn replace(store: &Store, path: &str, bytes: &[u8]) -> Result<()> {
    let p = store.resolve(path)?;
    fs::create_dir_all(p.parent().unwrap())?;
    let p = store.resolve(path)?;
    let mut file = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    ensure!(fs::read(file.path())? == bytes, "临时文件校验失败");
    file.persist(&p).map_err(|e| e.error)?;
    ensure!(fs::read(p)? == bytes, "替换校验失败");
    Ok(())
}
fn current(store: &Store, name: &str) -> Result<Option<String>> {
    let p = store.resolve(name)?;
    if p.exists() {
        Ok(Some(hash(&fs::read(p)?)))
    } else {
        Ok(None)
    }
}
impl Transaction {
    pub(crate) fn prepare(
        store: &Store,
        writes: &[(String, Vec<u8>)],
        expected: &HashMap<String, String>,
        reason: &str,
    ) -> Result<Self> {
        let guard = lock(store)?;
        let id = uuid::Uuid::new_v4().to_string();
        let mut plan = Plan {
            version: 1,
            id,
            created_ms: now_ms(),
            reason: reason.into(),
            items: vec![],
        };
        let mut names = HashSet::new();
        // All conflict checks occur before any stage/backup is created.
        for (target, _) in writes {
            ensure!(
                allowed(target) && names.insert(target),
                "非法/重复事务目标：{target}"
            );
            ensure!(
                current(store, target)?.as_ref() == expected.get(target),
                "文件已外部修改：{target}"
            );
        }
        for (index, (target, bytes)) in writes.iter().enumerate() {
            if expected.get(target) == Some(&hash(bytes)) {
                continue;
            }
            let old_hash = expected.get(target).cloned();
            let backup = if old_hash.is_some() {
                let old = fs::read(store.resolve(target)?)?;
                ensure!(Some(hash(&old)) == old_hash, "备份前文件发生变化：{target}");
                let path = format!("backups/{}/{}", plan.id, target);
                create(store, &path, &old)?;
                Some(path)
            } else {
                None
            };
            let stage = format!(".transactions/{}/new/{index}", plan.id);
            create(store, &stage, bytes)?;
            plan.items.push(Item {
                target: target.clone(),
                old_hash,
                new_hash: hash(bytes),
                stage,
                backup,
            });
        }
        let bytes = serde_json::to_vec_pretty(&plan)?;
        let checksum = hash(&bytes);
        create(
            store,
            &format!(".transactions/{}/plan.json", plan.id),
            &bytes,
        )?;
        if plan.items.iter().any(|i| i.backup.is_some()) {
            create(
                store,
                &format!("backups/{}/metadata.json", plan.id),
                &serde_json::to_vec_pretty(&serde_json::json!({
                    "sha256":plan.items.iter().filter_map(|i| i.old_hash.as_ref().map(|h| (i.target.clone(),h.clone()))).collect::<HashMap<_,_>>(),"version":1,"created_ms":plan.created_ms,"reason":plan.reason,"targets":plan.items.iter().filter(|i| i.backup.is_some()).map(|i| &i.target).collect::<Vec<_>>()
                }))?,
            )?;
        }
        Ok(Self {
            plan,
            checksum,
            _lock: Some(guard),
        })
    }
    fn validate(&self, store: &Store) -> Result<()> {
        ensure!(
            self.plan.version == 1 && uuid::Uuid::parse_str(&self.plan.id).is_ok(),
            "事务格式无效"
        );
        let mut targets = HashSet::new();
        for item in &self.plan.items {
            ensure!(
                allowed(&item.target) && targets.insert(&item.target),
                "事务目标无效"
            );
            store.resolve(&item.target)?;
            ensure!(
                item.stage
                    .starts_with(&format!(".transactions/{}/new/", self.plan.id)),
                "阶段路径无效"
            );
            ensure!(
                hash(&fs::read(store.resolve(&item.stage)?)?) == item.new_hash,
                "阶段文件损坏"
            );
            if let Some(b) = &item.backup {
                ensure!(
                    *b == format!("backups/{}/{}", self.plan.id, item.target),
                    "备份路径无效"
                );
                ensure!(
                    Some(hash(&fs::read(store.resolve(b)?)?)) == item.old_hash,
                    "事务备份损坏"
                );
            } else {
                ensure!(item.old_hash.is_none(), "事务缺少备份");
            }
        }
        Ok(())
    }
    pub(crate) fn commit(&self, store: &Store) -> Result<Vec<String>> {
        self.commit_with_hook(store, |_| Ok(()))
    }
    fn commit_with_hook(
        &self,
        store: &Store,
        mut hook: impl FnMut(usize) -> Result<()>,
    ) -> Result<Vec<String>> {
        self.validate(store)?;
        for item in &self.plan.items {
            ensure!(
                current(store, &item.target)? == item.old_hash,
                "提交前目标已修改：{}",
                item.target
            );
        }
        for (index, item) in self.plan.items.iter().enumerate() {
            let bytes = fs::read(store.resolve(&item.stage)?)?;
            ensure!(
                current(store, &item.target)? == item.old_hash,
                "提交期间目标已修改：{}",
                item.target
            );
            replace(store, &item.target, &bytes)?;
            hook(index + 1)?;
        }
        create(
            store,
            &format!(".transactions/{}/COMMITTED", self.plan.id),
            self.checksum.as_bytes(),
        )?;
        Ok(self
            .plan
            .items
            .iter()
            .filter_map(|i| i.backup.clone())
            .collect())
    }
    pub(crate) fn rollback(&self, store: &Store) -> Result<()> {
        self.validate(store)?;
        // Preflight the complete rollback to avoid clobbering an external edit.
        for item in &self.plan.items {
            let state = current(store, &item.target)?;
            ensure!(
                state == item.old_hash || state == Some(item.new_hash.clone()),
                "恢复检测到外部修改：{}；已保留日志和备份",
                item.target
            );
        }
        for item in self.plan.items.iter().rev() {
            if current(store, &item.target)? == item.old_hash {
                continue;
            }
            if let Some(b) = &item.backup {
                replace(store, &item.target, &fs::read(store.resolve(b)?)?)?;
            } else {
                fs::remove_file(store.resolve(&item.target)?)?;
            }
        }
        let marker = format!(".transactions/{}/ROLLED_BACK", self.plan.id);
        if store.resolve(&marker)?.exists() {
            fs::remove_file(store.resolve(&marker)?)?;
        }
        create(store, &marker, self.checksum.as_bytes())
    }
}
pub(crate) fn recover(store: &Store) -> Result<fs::File> {
    let guard = lock(store)?;
    let dir = store.resolve(".transactions")?;
    if !dir.exists() {
        return Ok(guard);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        ensure!(uuid::Uuid::parse_str(&id).is_ok(), "事务目录无效");
        let plan_path = store.resolve(&format!(".transactions/{id}/plan.json"))?;
        if !plan_path.exists() {
            continue;
        } // Preparation failed before durable journal; no targets were replaced.
        let bytes = fs::read(plan_path)?;
        let checksum = hash(&bytes);
        let done = ["COMMITTED", "ROLLED_BACK"].iter().any(|name| {
            store
                .resolve(&format!(".transactions/{id}/{name}"))
                .ok()
                .and_then(|p| fs::read(p).ok())
                .as_deref()
                == Some(checksum.as_bytes())
        });
        if done {
            continue;
        }
        let plan: Plan = serde_json::from_slice(&bytes).context("事务日志损坏；保留全部文件")?;
        ensure!(plan.id == id, "事务身份不匹配");
        Transaction {
            plan,
            checksum,
            _lock: None,
        }
        .rollback(store)?;
    }
    Ok(guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_commit_restarts_without_partial_state() {
        for interruption in 1..=3 {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(dir.path()).unwrap();
            let targets = ["exports/a", "exports/b", "exports/c"];
            let mut expected = HashMap::new();
            for (i, t) in targets.iter().enumerate() {
                if i != 1 {
                    create(&store, t, b"before").unwrap();
                    expected.insert(t.to_string(), hash(b"before"));
                }
            }
            let tx = Transaction::prepare(
                &store,
                &targets
                    .iter()
                    .map(|t| (t.to_string(), b"after".to_vec()))
                    .collect::<Vec<_>>(),
                &expected,
                "测试",
            )
            .unwrap();
            assert!(
                tx.commit_with_hook(&store, |n| {
                    ensure!(n != interruption, "模拟进程中断");
                    Ok(())
                })
                .is_err()
            );
            drop(tx);
            let reopened = Store::open(dir.path()).unwrap();
            assert_eq!(
                fs::read(reopened.resolve(targets[0]).unwrap()).unwrap(),
                b"before"
            );
            assert!(!reopened.resolve(targets[1]).unwrap().exists());
            assert_eq!(
                fs::read(reopened.resolve(targets[2]).unwrap()).unwrap(),
                b"before"
            );
            Store::open(dir.path()).unwrap(); // Recovery is idempotent.
        }
    }
    #[test]
    fn active_writer_is_not_recovered_or_overwritten_by_second_instance() {
        let dir = tempfile::tempdir().unwrap();
        let a = Store::open(dir.path()).unwrap();
        let b = Store::open(dir.path()).unwrap();
        let writes = [("exports/a".into(), b"new".to_vec())];
        let expected = HashMap::new();
        let tx = Transaction::prepare(&a, &writes, &expected, "writer1").unwrap();
        assert!(Transaction::prepare(&b, &writes, &expected, "writer2").is_err());
        assert!(Store::open(dir.path()).is_err());
        assert!(!a.resolve("exports/a").unwrap().exists());
        drop(tx);
        Store::open(dir.path()).unwrap(); // Process-exit-style release permits recovery.
        let tx = Transaction::prepare(&b, &writes, &expected, "writer2").unwrap();
        tx.commit(&b).unwrap();
        drop(tx);
        Store::open(dir.path()).unwrap();
        assert_eq!(fs::read(a.resolve("exports/a").unwrap()).unwrap(), b"new");
    }
    #[test]
    fn recovery_refuses_external_changes_and_keeps_backup() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        create(&store, "exports/a", b"before").unwrap();
        let expected = HashMap::from([("exports/a".into(), hash(b"before"))]);
        let tx = Transaction::prepare(
            &store,
            &[("exports/a".into(), b"after".to_vec())],
            &expected,
            "测试",
        )
        .unwrap();
        assert!(
            tx.commit_with_hook(&store, |_| anyhow::bail!("中断"))
                .is_err()
        );
        let backup = tx.plan.items[0].backup.clone().unwrap();
        drop(tx);
        fs::write(store.resolve("exports/a").unwrap(), b"external").unwrap();
        assert!(Store::open(dir.path()).is_err());
        assert_eq!(
            fs::read(store.resolve("exports/a").unwrap()).unwrap(),
            b"external"
        );
        assert_eq!(
            fs::read(store.resolve(&backup).unwrap()).unwrap(),
            b"before"
        );
    }
}
