use crate::{formats, model::Project};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;

pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub struct Store {
    pub root: PathBuf,
    pub project: Project,
    hashes: HashMap<String, String>,
    imported: Vec<crate::model::Table>,
}
#[derive(Clone)]
pub struct BackupInfo {
    pub path: String,
    pub created_ms: u128,
    pub reason: String,
    pub target: String,
}
#[derive(Clone)]
pub struct BackupPreview {
    pub target: String,
    pub tables: usize,
    pub entries: usize,
    pub checksum_verified: bool,
    pub restorable: bool,
}
impl Store {
    /// System rollback must remain available even when project.json is corrupt.
    /// This shell never loads or saves project state.
    pub fn system_recovery(root: &Path) -> Result<Self> {
        Self::recovery_shell(root)
    }
    fn read_backup(&self, path: &str) -> Result<(Vec<u8>, bool)> {
        let parts: Vec<_> = path.split('/').collect();
        ensure!(
            parts.len() >= 3 && parts[0] == "backups" && Uuid::parse_str(parts[1]).is_ok(),
            "备份路径无效"
        );
        let bytes = fs::read(self.resolve(path)?)?;
        let metadata = self.resolve(&format!("backups/{}/metadata.json", parts[1]))?;
        let mut verified = false;
        if metadata.exists() {
            let v: serde_json::Value = serde_json::from_slice(&fs::read(metadata)?)?;
            if let Some(expected) = v["sha256"][parts[2..].join("/")].as_str() {
                ensure!(hash(&bytes) == expected, "备份校验值不一致，拒绝恢复");
                verified = true;
            }
        }
        Ok((bytes, verified))
    }
    pub fn inspect_backup(root: &Path, path: &str) -> Result<BackupPreview> {
        let store = Self::recovery_shell(root)?;
        let (bytes, checksum_verified) = store.read_backup(path)?;
        let target = path.split('/').skip(2).collect::<Vec<_>>().join("/");
        let (tables, entries, restorable) = if target == "project.json" {
            let p: Project = serde_json::from_slice(&bytes)?;
            ensure!(p.version == 1, "快照版本不支持");
            for t in &p.tables {
                ensure!(t.relative_path.starts_with("work/"), "快照路径无效");
                store.resolve(&t.relative_path)?;
                formats::write(t, &t.format)?;
            }
            (
                p.tables.len(),
                p.tables.iter().map(|t| t.entries.len()).sum(),
                true,
            )
        } else if target.starts_with("work/") {
            let t = formats::read(&bytes, &target)?;
            (1, t.entries.len(), true)
        } else {
            (0, 0, false)
        };
        Ok(BackupPreview {
            target,
            tables,
            entries,
            checksum_verified,
            restorable,
        })
    }

    fn recovery_shell(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        ensure!(
            !fs::symlink_metadata(root)?.file_type().is_symlink(),
            "根目录不能是链接"
        );
        let root = root.canonicalize()?;
        Ok(Self {
            project: Project {
                version: 1,
                root: root.to_string_lossy().into(),
                ..Default::default()
            },
            root,
            hashes: HashMap::new(),
            imported: vec![],
        })
    }
    pub fn backup_catalog(root: &Path) -> Result<Vec<BackupInfo>> {
        let store = Self::recovery_shell(root)?;
        let mut out = Vec::new();
        let mut metadata = HashMap::new();
        for path in store.backups()? {
            let parts: Vec<_> = path.split('/').collect();
            if parts.len() < 3 {
                continue;
            }
            let key = parts[1].to_string();
            let v = metadata.entry(key.clone()).or_insert_with(|| {
                store
                    .resolve(&format!("backups/{key}/metadata.json"))
                    .ok()
                    .and_then(|p| fs::read(p).ok())
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .unwrap_or_default()
            });
            out.push(BackupInfo {
                target: parts[2..].join("/"),
                created_ms: v["created_ms"].as_u64().unwrap_or(0) as u128,
                reason: v["reason"].as_str().unwrap_or("早期备份").into(),
                path,
            });
        }
        out.sort_by(|a, b| b.created_ms.cmp(&a.created_ms).then(a.path.cmp(&b.path)));
        Ok(out)
    }
    pub fn recover_snapshot(root: &Path, backup: &str) -> Result<Self> {
        let mut store = Self::recovery_shell(root)?;
        let recovery_guard = crate::transaction::recover(&store)?;
        let parts: Vec<_> = backup.split('/').collect();
        ensure!(
            parts.len() == 3
                && parts[0] == "backups"
                && uuid::Uuid::parse_str(parts[1]).is_ok()
                && parts[2] == "project.json",
            "启动恢复请选择完整项目快照"
        );
        let (bytes, _) = store.read_backup(backup)?;
        let project: Project = serde_json::from_slice(&bytes)?;
        ensure!(project.version == 1, "快照版本不支持");
        store.project = project;
        store.project.root = store.root.to_string_lossy().into();
        for name in store
            .project
            .tables
            .iter()
            .map(|t| &t.relative_path)
            .chain(std::iter::once(&"project.json".to_string()))
        {
            let p = store.resolve(name)?;
            if p.exists() {
                store.hashes.insert(name.clone(), hash(&fs::read(p)?));
            }
        }
        drop(recovery_guard);
        store.write_snapshot()?; // Existing corrupt bytes receive verified unique backups too.
        Self::open(&store.root)
    }
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        ensure!(
            !fs::symlink_metadata(root)?.file_type().is_symlink(),
            "根目录不能是符号链接"
        );
        let root = root.canonicalize()?;
        let mut store = Self {
            root: root.clone(),
            project: Project {
                version: 1,
                root: root.to_string_lossy().into(),
                source_root: String::new(),
                tables: vec![],
                rankings: Default::default(),
                personal: Default::default(),
            },
            hashes: HashMap::new(),
            imported: vec![],
        };
        let _read_guard = crate::transaction::recover(&store)?;
        let state = store.resolve("project.json")?;
        if state.exists() {
            let bytes = fs::read(&state)?;
            store.project = serde_json::from_slice(&bytes)
                .context("项目文件损坏；原文件保留，请选择其他工作目录或恢复备份")?;
            ensure!(store.project.version == 1, "项目版本不支持");
            store.project.root = root.to_string_lossy().into();
            let mut ids = std::collections::HashSet::new();
            let mut paths = std::collections::HashSet::new();
            for t in &store.project.tables {
                ensure!(paths.insert(&t.relative_path), "项目中有共享写入目标");
                ensure!(
                    t.relative_path.starts_with("work/"),
                    "工作文件必须在 work/ 中"
                );
                let path = store.resolve(&t.relative_path)?;
                let current = fs::read(&path).context("项目工作文件缺失；不会自动新建空词库")?;
                formats::read(&current, &t.relative_path)?;
                let expected = formats::write(t, &t.format)?;
                ensure!(
                    current == expected,
                    "工作文件已被其他程序修改：{}；保留文件，需重新导入",
                    t.relative_path
                );
                store.hashes.insert(t.relative_path.clone(), hash(&current));
                for e in &t.entries {
                    ensure!(e.id != 0 && ids.insert(e.id), "项目记录身份重复/无效");
                }
            }
            store.hashes.insert("project.json".into(), hash(&bytes));
        }
        crate::personal::validate(&store.project.personal)?;
        crate::personal::initialize(&mut store.project);
        Ok(store)
    }
    pub fn resolve(&self, relative: &str) -> Result<PathBuf> {
        ensure!(!relative.is_empty(), "空路径");
        let rel = Path::new(relative);
        ensure!(
            rel.components().all(|c| matches!(c, Component::Normal(_))),
            "路径越界：{relative}"
        );
        ensure!(
            !relative.contains(':') && !relative.contains('\0'),
            "非法路径：{relative}"
        );
        let target = self.root.join(rel);
        let mut cursor = self.root.clone();
        for part in rel.components() {
            cursor.push(part);
            if cursor.exists() {
                ensure!(
                    !fs::symlink_metadata(&cursor)?.file_type().is_symlink(),
                    "拒绝符号链接：{relative}"
                );
                ensure!(
                    cursor.canonicalize()?.starts_with(&self.root),
                    "实际路径越界：{relative}"
                );
            }
        }
        Ok(target)
    }
    pub fn import_file(&mut self, source: &Path) -> Result<usize> {
        self.import_file_encoded(source, false)
    }
    pub fn import_file_encoded(&mut self, source: &Path, gbk: bool) -> Result<usize> {
        let bytes = fs::read(source)?;
        let name = source.file_name().context("文件名无效")?.to_string_lossy();
        let mut table = formats::read_encoded(&bytes, &name, gbk)?;
        table.source_path = source.to_string_lossy().into();
        ensure!(
            table.format == "flypy" || !table.entries.is_empty(),
            "文件无有效词条；不会创建空词库占位"
        );
        let id = Uuid::new_v4();
        let baseline = format!("baselines/{id}/{name}");
        let dest = self.resolve(&baseline)?;
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&dest)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        ensure!(fs::read(&dest)? == bytes, "基准校验失败");
        table.relative_path = format!(
            "work/{id}.{}",
            if table.format == "flypy" {
                "txt"
            } else {
                "lex"
            }
        );
        let mut next = self.project.next_id();
        for e in &mut table.entries {
            e.id = next;
            next += 1;
        }
        self.imported.push(table.clone());
        self.project.tables.push(table);
        Ok(self.project.tables.len() - 1)
    }
    pub fn import_files(&mut self, sources: &[PathBuf]) -> Result<usize> {
        let before = self.project.clone();
        for source in sources {
            let result = (|| -> Result<()> {
                let raw = fs::read(source)?;
                let project = formats::decode(&raw)
                    .ok()
                    .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                    .is_some_and(|v| v.is_object() && v.get("tables").is_some());
                if project {
                    self.import_aardio_project(source)?;
                } else {
                    self.import_file(source)?;
                }
                Ok(())
            })();
            if let Err(err) = result {
                self.project = before;
                return Err(err);
            }
        }
        Ok(self.project.tables.len() - before.tables.len())
    }
    pub fn import_directory(&mut self, source: &Path) -> Result<usize> {
        let mut paths = Vec::new();
        for item in walkdir::WalkDir::new(source)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                !matches!(
                    e.file_name().to_str(),
                    Some(".flypy-backups" | "baselines" | "backups")
                )
            })
        {
            let e = item?;
            if e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
            {
                paths.push(e.into_path());
            }
        }
        paths.sort();
        let state = source.join(".flypy-manager.json");
        if state.exists() {
            let text = formats::decode(&fs::read(state)?)?;
            let data: serde_json::Value = serde_json::from_str(&text)?;
            let order = data
                .get("tableOrder")
                .and_then(|x| x.as_array())
                .context("tableOrder 格式错误")?;
            paths.sort_by_key(|p| {
                order
                    .iter()
                    .position(|v| {
                        v.as_str()
                            == Some(
                                &p.strip_prefix(source)
                                    .unwrap()
                                    .to_string_lossy()
                                    .replace('\\', "/"),
                            )
                    })
                    .unwrap_or(usize::MAX)
            });
        }
        // Parse all files before changing the project. An invalid file cannot cause a partial directory import.
        for p in &paths {
            formats::read(&fs::read(p)?, &p.to_string_lossy())?;
        }
        let before = self.project.tables.len();
        let original = self.project.clone();
        for p in paths {
            if let Err(err) = self.import_file(&p) {
                self.project = original;
                return Err(err);
            }
        }
        self.project.source_root = source.to_string_lossy().into();
        Ok(self.project.tables.len() - before)
    }
    pub fn import_aardio_project(&mut self, source: &Path) -> Result<usize> {
        let bytes = fs::read(source)?;
        let text = formats::decode(&bytes)?;
        let value: serde_json::Value = serde_json::from_str(&text)?;
        ensure!(value["version"].as_u64() == Some(1), "旧项目版本不支持");
        let rows = value["tables"]
            .as_array()
            .context("旧项目 tables 不是数组；原文件保持原样")?;
        ensure!(!rows.is_empty(), "旧项目无码表");
        let mut personal = self.project.personal.clone();
        if let Some(value) = value.get("personal") {
            let changes: crate::personal::Profile = serde_json::from_value(value.clone())?;
            crate::personal::validate(&changes)?;
            for (key, revision) in changes {
                ensure!(
                    personal.get(&key).is_none_or(|local| local == &revision),
                    "项目个人改动冲突，请先在独立项目中打开后导出个人改动"
                );
                personal.insert(key, revision);
            }
        }
        let mut rankings = self.project.rankings.clone();
        if let Some(value) = value.get("rankings") {
            let rules: std::collections::BTreeMap<String, crate::ranking::Rule> =
                serde_json::from_value(value.clone())?;
            for (code, rule) in rules {
                ensure!(crate::lex::valid_code(&code), "项目排序编码无效");
                ensure!(
                    rankings.get(&code).is_none_or(|old| old == &rule),
                    "编码 {code} 已有不同的排序，请在新项目中导入"
                );
                rankings.insert(code, rule);
            }
        }
        let mut imported = Vec::new();
        let mut next = self.project.next_id();
        let flag = |v: &serde_json::Value| {
            v.as_bool().unwrap_or_else(|| {
                v.as_i64().is_some_and(|n| n != 0)
                    || v.as_str()
                        .is_some_and(|s| matches!(s.trim().to_lowercase().as_str(), "true" | "1"))
            })
        };
        for row in rows {
            let format = row["format"].as_str().unwrap_or("flypy");
            ensure!(
                matches!(format, "flypy" | "lex"),
                "项目包含未支持的工作格式"
            );
            let mut table = crate::model::Table {
                alias: row["alias"].as_str().context("旧项目缺少 alias")?.into(),
                category: row["category"].as_str().unwrap_or("未分类").into(),
                relative_path: format!(
                    "work/{}.{}",
                    Uuid::new_v4(),
                    if format == "lex" { "lex" } else { "txt" }
                ),
                format: format.into(),
                source_path: row["sourcePath"]
                    .as_str()
                    .or_else(|| row["relativePath"].as_str())
                    .unwrap_or("")
                    .into(),
                entries: vec![],
            };
            for item in row["entries"]
                .as_array()
                .context("旧项目 entries 不是数组")?
            {
                table.entries.push(crate::model::Entry {
                    id: next,
                    word: item["word"].as_str().context("旧项目词条无效")?.into(),
                    code: item["code"]
                        .as_str()
                        .context("旧项目编码无效")?
                        .trim()
                        .into(),
                    fixed: flag(&item["fixed"]),
                    deleted: flag(&item["deleted"]),
                    source_line: item["sourceLine"]
                        .as_u64()
                        .unwrap_or((table.entries.len() + 3) as u64)
                        as usize,
                    source_path: item["sourcePath"].as_str().unwrap_or("").into(),
                    weight: if item["weight"].is_null() {
                        None
                    } else {
                        Some(u16::try_from(
                            item["weight"].as_u64().context("项目权重无效")?,
                        )?)
                    },
                });
                next += 1;
            }
            formats::write(&table, &table.format)?;
            imported.push(table);
        }
        let original =
            self.resolve(&format!("baselines/{}/aardio-project.json", Uuid::new_v4()))?;
        fs::create_dir_all(original.parent().unwrap())?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&original)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        ensure!(fs::read(original)? == bytes, "旧项目基准校验失败");
        let n = imported.len();
        self.imported.extend(imported.iter().cloned());
        self.project.personal = personal;
        self.project.tables.extend(imported);
        self.project.rankings = rankings;
        self.project.source_root = value["source_root"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| value["root"].as_str())
            .unwrap_or("")
            .replace('\\', "/");
        Ok(n)
    }
    pub fn copy_table(&mut self, index: usize) -> Result<usize> {
        let mut t = self
            .project
            .tables
            .get(index)
            .context("未选择码表")?
            .clone();
        t.alias.push_str(" 副本");
        t.relative_path = format!(
            "work/{}.{}",
            Uuid::new_v4(),
            if t.format == "flypy" { "txt" } else { "lex" }
        );
        let mut next = self.project.next_id();
        for e in &mut t.entries {
            e.id = next;
            next += 1;
        }
        self.project.tables.push(t);
        Ok(self.project.tables.len() - 1)
    }
    pub fn saved_checksum(&self) -> Result<String> {
        let expected = self
            .hashes
            .get("project.json")
            .context("请先保存整套方案")?;
        ensure!(
            hash(&fs::read(self.resolve("project.json")?)?) == *expected,
            "方案已在其他窗口保存，请重新打开项目"
        );
        Ok(expected.clone())
    }
    /// Remove membership only. Keep the work files and the complete pre-edit snapshot.
    pub fn detach_tables(&mut self, paths: &[String]) -> Result<Vec<String>> {
        self.saved_checksum()?;
        let wanted: std::collections::HashSet<_> = paths.iter().collect();
        ensure!(
            !wanted.is_empty() && wanted.len() == paths.len(),
            "请选择不重复的分表"
        );
        let mut remaining = self.project.tables.clone();
        remaining.retain(|t| !wanted.contains(&t.relative_path));
        ensure!(
            remaining.len() + wanted.len() == self.project.tables.len(),
            "分表已变化，请刷新"
        );
        let previous = std::mem::replace(&mut self.project.tables, remaining);
        match self.write_snapshot() {
            Ok(backups) => {
                for path in paths {
                    self.hashes.remove(path);
                }
                Ok(backups)
            }
            Err(e) => {
                self.project.tables = previous;
                Err(e)
            }
        }
    }
    pub fn save(&mut self) -> Result<Vec<String>> {
        let previous = if let Some(expected) = self.hashes.get("project.json") {
            let bytes = fs::read(self.resolve("project.json")?)?;
            ensure!(hash(&bytes) == *expected, "文件已外部修改：project.json");
            serde_json::from_slice(&bytes)?
        } else {
            Project::default()
        };
        let captured = crate::personal::capture(&self.project, &previous, &self.imported);
        drop(previous);
        let original = std::mem::replace(&mut self.project.personal, captured);
        let result = self.write_snapshot();
        if result.is_err() {
            self.project.personal = original;
        }
        result
    }
    pub(crate) fn replace_scheme(
        &mut self,
        mut next: Project,
        binding: (&str, Vec<u8>, String),
    ) -> Result<()> {
        next.root = self.root.to_string_lossy().into_owned();
        next.assign_ids();
        // Keep previous work files for historical snapshots; never use remote paths.
        for table in &mut next.tables {
            let suffix = match table.format.as_str() {
                "lex" => "lex",
                "flypy" => "txt",
                _ => anyhow::bail!("不支持的分表格式"),
            };
            table.relative_path = format!("work/{}.{}", Uuid::new_v4(), suffix);
        }
        let old = std::mem::replace(&mut self.project, next);
        if let Err(err) = self.write_snapshot_with(Some(binding)) {
            self.project = old;
            return Err(err);
        }
        Ok(())
    }
    fn write_snapshot(&mut self) -> Result<Vec<String>> {
        self.write_snapshot_with(None)
    }
    fn write_snapshot_with(
        &mut self,
        binding: Option<(&str, Vec<u8>, String)>,
    ) -> Result<Vec<String>> {
        // Validate every output before creating the first backup or replacing any file.
        let mut prepared = Vec::new();
        let mut unique_paths = std::collections::HashSet::new();
        let mut unique_ids = std::collections::HashSet::new();
        for t in &self.project.tables {
            ensure!(
                unique_paths.insert(&t.relative_path),
                "码表不能共享工作文件"
            );
            for e in &t.entries {
                ensure!(e.id != 0 && unique_ids.insert(e.id), "词条身份重复或无效");
            }
            ensure!(t.relative_path.starts_with("work/"), "禁止写回导入源");
            let bytes = formats::write(t, &t.format)?;
            formats::read(&bytes, &t.relative_path)?;
            self.resolve(&t.relative_path)?;
            prepared.push((t.relative_path.clone(), bytes));
        }
        let state = serde_json::to_vec_pretty(&self.project)?;
        prepared.push(("project.json".into(), state));
        for (name, _) in &prepared {
            let p = self.resolve(name)?;
            if let Some(expected) = self.hashes.get(name) {
                ensure!(
                    p.exists() && hash(&fs::read(p)?) == *expected,
                    "文件已外部修改：{name}"
                );
            } else {
                ensure!(!p.exists(), "未管理的同名文件已存在：{name}");
            }
        }
        if prepared
            .iter()
            .all(|(name, bytes)| self.hashes.get(name) == Some(&hash(bytes)))
        {
            return Ok(vec![]);
        }
        // A pull must update both the scheme and its remote version, or neither.
        let mut expected = self.hashes.clone();
        if let Some((name, bytes, prior)) = binding {
            ensure!(name.starts_with("exports/sync/"), "绑定路径无效");
            expected.insert(name.into(), prior);
            prepared.push((name.into(), bytes));
        }
        let tx = crate::transaction::Transaction::prepare(self, &prepared, &expected, "保存项目")?;
        let backups = match tx.commit(self) {
            Ok(backups) => backups,
            Err(error) => {
                if let Err(recovery) = tx.rollback(self) {
                    anyhow::bail!("保存失败：{error:#}；恢复尚未完成：{recovery:#}");
                }
                return Err(error.context("保存失败，已回滚此次替换"));
            }
        };
        for (name, bytes) in prepared {
            self.hashes.insert(name, hash(&bytes));
        }
        self.imported.clear();
        Ok(backups)
    }
    pub fn export(&mut self, name: &str, bytes: &[u8]) -> Result<Option<String>> {
        ensure!(name.starts_with("exports/"), "导出必须在根目录 exports/ 内");
        Ok(self
            .export_batch(vec![(name.into(), bytes.to_vec())], "单文件导出")?
            .into_iter()
            .next())
    }
    pub fn export_batch(
        &mut self,
        files: Vec<(String, Vec<u8>)>,
        reason: &str,
    ) -> Result<Vec<String>> {
        let mut expected = HashMap::new();
        for (name, _) in &files {
            ensure!(
                name.starts_with("exports/") || name.starts_with("installation-sandbox/"),
                "批量导出路径无效"
            );
            let p = self.resolve(name)?;
            if p.exists() {
                expected.insert(name.clone(), hash(&fs::read(p)?));
            }
        }
        let tx = crate::transaction::Transaction::prepare(self, &files, &expected, reason)?;
        match tx.commit(self) {
            Ok(backups) => Ok(backups),
            Err(error) => {
                tx.rollback(self)?;
                Err(error.context("导出失败，已回滚"))
            }
        }
    }
    pub fn backups(&self) -> Result<Vec<String>> {
        let dir = self.resolve("backups")?;
        if !dir.exists() {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        for e in walkdir::WalkDir::new(dir).follow_links(false) {
            let e = e?;
            if e.file_type().is_file() && e.file_name() != "metadata.json" {
                out.push(
                    e.path()
                        .strip_prefix(&self.root)?
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
        out.sort();
        Ok(out)
    }
    pub fn restore(&mut self, backup: &str) -> Result<String> {
        let parts: Vec<_> = backup.split('/').collect();
        ensure!(
            parts.len() >= 3 && parts[0] == "backups" && Uuid::parse_str(parts[1]).is_ok(),
            "备份路径无效"
        );
        let target = parts[2..].join("/");
        // Restore a complete project snapshot by loading its table contents into memory,
        // then normal save backs up the current project/work files. No blind file swap.
        let (bytes, _) = self.read_backup(backup)?;
        let before = self.project.clone();
        let mut reattached = Vec::new();
        if target == "project.json" {
            let p: Project = serde_json::from_slice(&bytes)?;
            ensure!(p.version == 1, "备份版本无效");
            for t in &p.tables {
                ensure!(t.relative_path.starts_with("work/"), "备份指向源文件");
                let path = self.resolve(&t.relative_path)?;
                let expected = formats::write(t, &t.format)?;
                // Detached files may be reused only when identical to the snapshot.
                if !self.hashes.contains_key(&t.relative_path) && path.try_exists()? {
                    ensure!(
                        fs::read(path)? == expected,
                        "已移出的工作文件有改动，未覆盖：{}",
                        t.relative_path
                    );
                    reattached.push((t.relative_path.clone(), hash(&expected)));
                }
            }
            self.hashes.extend(reattached.iter().cloned());
            self.project = p;
            self.project.root = self.root.to_string_lossy().into();
        } else {
            // A work lex omits tombstones and resolves automatic weights. Recover
            // those fields only from the matching, verified transaction snapshot.
            let snapshot = format!("backups/{}/project.json", parts[1]);
            let original = if self.resolve(&snapshot)?.exists() {
                let (raw, verified) = self.read_backup(&snapshot)?;
                ensure!(verified, "无法核对同批次项目备份");
                let project: Project = serde_json::from_slice(&raw)?;
                let original = project
                    .tables
                    .into_iter()
                    .find(|t| t.relative_path == target)
                    .context("项目备份缺少对应码表")?;
                ensure!(
                    formats::write(&original, &original.format)? == bytes,
                    "备份码表与项目快照不一致"
                );
                Some(original)
            } else {
                None
            };
            let table = self
                .project
                .tables
                .iter_mut()
                .find(|t| t.relative_path == target)
                .context("备份不属于当前项目工作码表")?;
            let mut recovered = match original {
                Some(t) => t,
                None => formats::read(&bytes, &target)?,
            };
            recovered.alias = table.alias.clone();
            recovered.category = table.category.clone();
            recovered.relative_path = target.clone();
            recovered.source_path = table.source_path.clone();
            *table = recovered;
            self.project.assign_ids();
        }
        let result = if target == "project.json" {
            self.write_snapshot()
        } else {
            self.save()
        };
        if let Err(err) = result {
            self.project = before;
            for (path, _) in reattached {
                self.hashes.remove(&path);
            }
            return Err(err);
        }
        Ok(target)
    }
}
