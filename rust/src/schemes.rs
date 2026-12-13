//! The original root remains the default scheme. Extra schemes have separate
//! Store roots, including history, exports, installation plans and backups.
use crate::{delivery, storage::Store};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};
pub enum Mode {
    Open,
    New,
    Copy,
}

pub fn list(home: &Path) -> Result<Vec<String>> {
    let root = Store::system_recovery(home)?;
    let folder = root.resolve("schemes")?;
    if !folder.try_exists()? {
        return Ok(vec![]);
    }
    let mut names = vec![];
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
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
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
        return Store::open(&path);
    }
    ensure!(!path.try_exists()?, "方案已存在，请换个名称");
    fs::create_dir_all(&folder)?;
    path = root.resolve(&relative)?;
    fs::create_dir(&path)?;
    let mut next = Store::open(&root.resolve(&relative)?)?;
    if matches!(mode, Mode::Copy) {
        let new_root = next.project.root.clone();
        next.project = current.project.clone();
        next.project.root = new_root;
    }
    next.save()?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Table};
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
