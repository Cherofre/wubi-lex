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
}
impl Store {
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
            },
            hashes: HashMap::new(),
        };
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
    fn atomic(
        &self,
        relative: &str,
        bytes: &[u8],
        expected: Option<&str>,
    ) -> Result<Option<String>> {
        ensure!(!relative.starts_with("baselines/"), "原始基准只读");
        let path = self.resolve(relative)?;
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        self.resolve(relative)?;
        let old = if path.exists() {
            Some(fs::read(&path)?)
        } else {
            None
        };
        if let Some(expected) = expected {
            ensure!(
                old.as_ref().map(|b| hash(b)).as_deref() == Some(expected),
                "文件被外部修改，保存已停止：{relative}"
            );
        } else {
            ensure!(
                old.is_none(),
                "目标已经存在，拒绝无预期校验的覆盖：{relative}"
            );
        }
        let backup = if let Some(ref old) = old {
            let name = format!("backups/{}/{}", Uuid::new_v4(), relative);
            let dest = self.resolve(&name)?;
            fs::create_dir_all(dest.parent().unwrap())?;
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dest)?;
            f.write_all(old)?;
            f.sync_all()?;
            ensure!(fs::read(&dest)? == *old, "备份校验失败");
            Some(name)
        } else {
            None
        };
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        ensure!(fs::read(temp.path())? == bytes, "临时文件校验失败");
        // A second check catches external edits while writing the temporary file.
        ensure!(
            (if path.exists() {
                Some(fs::read(&path)?)
            } else {
                None
            }) == old,
            "写入期间目标发生变化：{relative}"
        );
        temp.persist(&path).map_err(|e| e.error)?;
        Ok(backup)
    }
    pub fn import_file(&mut self, source: &Path) -> Result<usize> {
        let bytes = fs::read(source)?;
        let name = source.file_name().context("文件名无效")?.to_string_lossy();
        let mut table = formats::read(&bytes, &name)?;
        ensure!(
            !table.entries.is_empty(),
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
        self.project.tables.extend(imported);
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
    pub fn save(&mut self) -> Result<Vec<String>> {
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
        let mut backups = Vec::new();
        for (name, bytes) in prepared {
            if self.hashes.get(&name) == Some(&hash(&bytes)) {
                continue;
            }
            if let Some(b) =
                self.atomic(&name, &bytes, self.hashes.get(&name).map(String::as_str))?
            {
                backups.push(b);
            }
            self.hashes.insert(name, hash(&bytes));
        }
        Ok(backups)
    }
    pub fn export(&mut self, name: &str, bytes: &[u8]) -> Result<Option<String>> {
        ensure!(name.starts_with("exports/"), "导出必须在根目录 exports/ 内");
        // Existing exports have a fresh expected hash, and still receive unique backups.
        let path = self.resolve(name)?;
        let expected = if path.exists() {
            Some(hash(&fs::read(path)?))
        } else {
            None
        };
        self.atomic(name, bytes, expected.as_deref())
    }
    pub fn backups(&self) -> Result<Vec<String>> {
        let dir = self.resolve("backups")?;
        if !dir.exists() {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        for e in walkdir::WalkDir::new(dir).follow_links(false) {
            let e = e?;
            if e.file_type().is_file() {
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
        let bytes = fs::read(self.resolve(backup)?)?;
        let before = self.project.clone();
        if target == "project.json" {
            let p: Project = serde_json::from_slice(&bytes)?;
            ensure!(p.version == 1, "备份版本无效");
            for t in &p.tables {
                ensure!(t.relative_path.starts_with("work/"), "备份指向源文件");
                self.resolve(&t.relative_path)?;
                formats::write(t, &t.format)?;
            }
            self.project = p;
            self.project.root = self.root.to_string_lossy().into();
        } else {
            let table = self
                .project
                .tables
                .iter_mut()
                .find(|t| t.relative_path == target)
                .context("备份不属于当前项目工作码表")?;
            let mut recovered = formats::read(&bytes, &target)?;
            recovered.alias = table.alias.clone();
            recovered.category = table.category.clone();
            recovered.relative_path = target.clone();
            *table = recovered;
            self.project.assign_ids();
        }
        if let Err(err) = self.save() {
            self.project = before;
            return Err(err);
        }
        Ok(target)
    }
}
