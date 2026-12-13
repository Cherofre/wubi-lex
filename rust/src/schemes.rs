//! The original root remains the default scheme. Extra schemes have separate
//! Store roots, including history, exports, installation plans and backups.
use crate::{delivery, storage::Store};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone)]
pub enum Mode {
    Open,
    New,
    Copy,
    Import(PathBuf),
}

pub fn list(home: &Path) -> Result<Vec<String>> {
    Ok(catalog(home)?.0)
}

pub fn catalog(home: &Path) -> Result<(Vec<String>, Vec<String>)> {
    let root = Store::system_recovery(home)?;
    let folder = root.resolve("schemes")?;
    if !folder.try_exists()? {
        return Ok(Default::default());
    }
    let mut names = vec![];
    let mut archived = vec![];
    for item in fs::read_dir(folder)? {
        let item = item?;
        let Some(name) = item.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if item.file_type()?.is_dir()
            && delivery::check_name(&name).is_ok()
            && root
                .resolve(&format!("schemes/{name}/project.json"))?
                .is_file()
        {
            if root
                .resolve(&format!("schemes/{name}/.archived"))?
                .is_file()
            {
                archived.push(name);
            } else {
                names.push(name);
            }
        }
    }
    names.sort();
    archived.sort();
    Ok((names, archived))
}

/// Only change our visibility marker. Do not move a workspace containing
/// absolute installation paths, source baselines and recovery journals.
pub fn archive(home: &Path, current: &Store, name: &str, hide: bool) -> Result<()> {
    delivery::check_name(name)?;
    let root = Store::system_recovery(home)?;
    let folder = root.resolve(&format!("schemes/{name}"))?;
    ensure!(
        folder.canonicalize()? != current.root && folder.canonicalize()? != root.root,
        "请先切换到其他方案"
    );
    ensure!(
        root.resolve(&format!("schemes/{name}/project.json"))?
            .is_file(),
        "找不到方案"
    );
    let flag = root.resolve(&format!("schemes/{name}/.archived"))?;
    if hide {
        fs::File::create_new(flag)?;
    } else {
        ensure!(
            fs::symlink_metadata(&flag)?.is_file() && fs::metadata(&flag)?.len() == 0,
            "归档标记异常"
        );
        fs::remove_file(flag)?;
    }
    Ok(())
}
/// Discover local Aardio files without evaluating its configuration scripts.
/// A downloaded .lex and its .lex.lzma archive represent one preset.
pub fn local_sources(base: &Path) -> Vec<(String, PathBuf)> {
    let mut files = vec![];
    if let Ok(items) = fs::read_dir(base.join("lex")) {
        for item in items.flatten() {
            if !item.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let path = item.path();
            let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = file.to_ascii_lowercase();
            let suffix = if lower.ends_with(".lex") {
                4
            } else if lower.ends_with(".lex.lzma") && !path.with_extension("").is_file() {
                9
            } else {
                continue;
            };
            files.push((file[..file.len() - suffix].to_owned(), path));
        }
    }
    files.sort();
    let project = base.join("xhyx/project.json");
    if project.is_file() {
        files.push(("小鹤音形（旧版项目）".into(), project));
    }
    files
}

pub fn switch(current: &Store, home: &Path, name: Option<&str>, mode: Mode) -> Result<Store> {
    let root = Store::system_recovery(home)?;
    if name.is_none() && matches!(mode, Mode::Open) {
        return Store::open(&root.root);
    }
    let name = name.context("缺少方案名称")?;
    delivery::check_name(name)?;
    ensure!(name.chars().count() <= 64, "方案名称不能超过 64 个字符");
    let folder = root.resolve("schemes")?;
    let relative = format!("schemes/{name}");
    let mut path = root.resolve(&relative)?;
    if matches!(mode, Mode::Open) {
        ensure!(
            root.resolve(&format!("{relative}/project.json"))?.is_file(),
            "方案不存在，请刷新"
        );
        ensure!(
            !root.resolve(&format!("{relative}/.archived"))?.exists(),
            "请先恢复已归档的方案"
        );
        return Store::open(&path);
    }
    ensure!(!path.try_exists()?, "方案已存在，请换个名称");
    fs::create_dir_all(&folder)?;
    path = root.resolve(&relative)?;
    // Build off-list first. A failed parse leaves no empty preset or occupied name.
    let staging = tempfile::Builder::new()
        .prefix(".scheme-")
        .tempdir_in(&root.root)?;
    let mut next = Store::open(staging.path())?;
    match mode {
        Mode::Copy => next.project = current.project.clone(),
        Mode::Import(source) => {
            next.import_files(&[source])?;
        }
        Mode::New => {}
        Mode::Open => unreachable!(),
    }
    next.project.root = path.to_string_lossy().into_owned();
    next.save()?;
    ensure!(!path.try_exists()?, "该名称已被使用");
    fs::rename(staging.path(), &path)?;
    next.root = path;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Table};
    #[test]
    fn presets_are_independent_and_archiving_is_reversible() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let mut s = Store::open(home).unwrap();
        s.save().unwrap();
        let file = home.join("lex/demo.lex");
        fs::create_dir(home.join("lex")).unwrap();
        let data = crate::lex::write(&[Entry::new("aa", "甲")]).unwrap();
        fs::write(&file, &data).unwrap();
        fs::write(file.with_extension("lex.lzma"), b"archive").unwrap();
        assert_eq!(local_sources(home), vec![("demo".into(), file.clone())]);
        let saved = fs::read(home.join("project.json")).unwrap();
        let name = Some("甲方案");
        let imported = switch(&s, home, name, Mode::Import(file.clone())).unwrap();
        assert_eq!(imported.project.tables[0].entries[0].word, "甲");
        assert_eq!(fs::read(&file).unwrap(), data);
        assert!(archive(home, &imported, "甲方案", true).is_err());
        assert!(archive(home, &s, "../", true).is_err());
        archive(home, &s, "甲方案", true).unwrap();
        assert!(list(home).unwrap().is_empty());
        assert!(switch(&s, home, name, Mode::Open).is_err());
        assert!(switch(&s, home, name, Mode::New).is_err());
        archive(home, &s, "甲方案", false).unwrap();
        assert_eq!(
            switch(&s, home, name, Mode::Open).unwrap().project,
            imported.project
        );
        assert_eq!(fs::read(home.join("project.json")).unwrap(), saved);
        fs::write(&file, b"").unwrap();
        assert!(switch(&s, home, Some("坏文件"), Mode::Import(file)).is_err());
        assert!(!home.join("schemes/坏文件").exists());
    }

    #[test]
    fn detach_is_atomic_and_restorable_after_reopen() {
        let d = tempfile::tempdir().unwrap();
        let mut s = Store::open(d.path()).unwrap();
        for (name, code, word) in [
            ("直通", "oju", "$ddcmd(run(notepad.exe),[记事本])"),
            ("Ｏ符", "oz", "☆"),
            ("拼字", "abcdef", "甲"),
        ] {
            s.project.tables.push(Table {
                alias: name.into(),
                relative_path: format!("work/{name}.txt"),
                format: "flypy".into(),
                entries: vec![Entry::new(code, word)],
                ..Default::default()
            });
        }
        s.project.assign_ids();
        s.save().unwrap();
        let original = s.project.clone();
        let paths = ["work/Ｏ符.txt".to_string(), "work/拼字.txt".to_string()];
        assert!(
            s.detach_tables(&[paths[0].clone(), "work/missing.txt".into()])
                .is_err()
        );
        assert!(
            s.detach_tables(&[paths[0].clone(), paths[0].clone()])
                .is_err()
        );
        assert_eq!(s.project, original);
        let mut stale = Store::open(d.path()).unwrap();
        let backup = s.detach_tables(&paths).unwrap();
        assert_eq!(backup.len(), 1);
        assert!(stale.detach_tables(&paths).is_err());
        let mut s = Store::open(d.path()).unwrap();
        assert_eq!(s.project.tables, original.tables[..1]);
        assert_eq!(s.project.personal, original.personal);
        let path = s.resolve(&paths[0]).unwrap();
        let data = fs::read(&path).unwrap();
        fs::write(&path, b"external").unwrap();
        assert!(s.restore(&backup[0]).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external");
        fs::write(&path, data).unwrap();
        s.restore(&backup[0]).unwrap();
        assert_eq!(Store::open(d.path()).unwrap().project, original);
    }

    #[test]
    fn schemes_are_independent_and_cannot_escape_the_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let mut s = Store::open(home).unwrap();
        s.project.tables.push(Table {
            alias: "首选字词".into(),
            format: "flypy".into(),
            relative_path: "work/table.txt".into(),
            entries: vec![Entry::new("aa", "甲")],
            ..Default::default()
        });
        s.project.assign_ids();
        s.save().unwrap();
        let mut copy = switch(&s, home, Some("试用"), Mode::Copy).unwrap();
        copy.project.tables[0].entries[0].word = "乙".into();
        copy.save().unwrap();
        assert_eq!(
            switch(&copy, home, None, Mode::Open)
                .unwrap()
                .project
                .tables[0]
                .entries[0]
                .word,
            "甲"
        );
        assert_eq!(
            switch(&s, home, Some("试用"), Mode::Open)
                .unwrap()
                .project
                .tables[0]
                .entries[0]
                .word,
            "乙"
        );
        for bad in ["试用", "..", "../outside", r"..\out", "AUX", "a:b", ""] {
            assert!(switch(&s, home, Some(bad), Mode::New).is_err());
        }
        assert!(
            switch(&s, home, Some("空白"), Mode::New)
                .unwrap()
                .project
                .tables
                .is_empty()
        );
        assert_eq!(list(home).unwrap().len(), 2);
    }
}
