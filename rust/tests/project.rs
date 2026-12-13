use std::fs;
use wubilex_rust::lex;
use wubilex_rust::{
    flypy,
    model::{Entry, Project, Table},
    storage::Store,
};
#[test]
fn old_project_import_keeps_order_markers_source_root_and_independent_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("old.json");
    let bytes=br#"{"version":1,"root":"D:/source","tables":[{"alias":"old","category":"base","relativePath":"../../outside.txt","entries":[{"word":"one","code":"abcdef","fixed":"1","deleted":0,"sourceLine":20},{"word":"two","code":";","fixed":false,"deleted":true}]}]}"#;
    fs::write(&input, bytes).unwrap();
    let mut store = Store::open(&tmp.path().join("root")).unwrap();
    store.import_aardio_project(&input).unwrap();
    let t = &store.project.tables[0];
    assert!(t.relative_path.starts_with("work/"));
    assert_ne!(t.relative_path, "../../outside.txt");
    assert_eq!(t.entries[0].code, "abcdef");
    assert!(t.entries[0].fixed);
    assert_eq!(t.entries[0].source_line, 20);
    assert!(t.entries[1].deleted);
    assert_eq!(store.project.source_root, "D:/source");
    store.save().unwrap();
    assert_eq!(fs::read(input).unwrap(), bytes);
    assert_eq!(
        Store::open(&store.root).unwrap().project.tables[0].entries[0].code,
        "abcdef"
    );
}
#[test]
fn failed_batch_does_not_leave_untracked_pending_project_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let good = tmp.path().join("good.txt");
    let bad = tmp.path().join("bad.txt");
    let t = Table {
        alias: "a".into(),
        entries: vec![Entry::new("aa", "字")],
        ..Default::default()
    };
    fs::write(&good, flypy::write(&t).unwrap()).unwrap();
    fs::write(&bad, b"invalid").unwrap();
    let mut store = Store::open(&tmp.path().join("root")).unwrap();
    assert!(store.import_files(&[good, bad]).is_err());
    assert!(store.project.tables.is_empty());
    assert!(!store.root.join("project.json").exists());
}
#[test]
fn ordinary_lex_project_preserves_duplicates_and_weights() {
    let mut e = Entry::new("abcd", "one");
    e.weight = Some(100);
    let p = Project {
        tables: vec![Table {
            format: "lex".into(),
            entries: vec![e.clone(), e.clone(), Entry::new("abce", "two")],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(flypy::to_wubi(&p), p.tables[0].entries);
}
#[test]
fn save_rejects_shared_targets_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::open(tmp.path()).unwrap();
    let t = Table {
        alias: "a".into(),
        relative_path: "work/a.txt".into(),
        format: "flypy".into(),
        entries: vec![],
        ..Default::default()
    };
    store.project.tables = vec![t.clone(), t];
    assert!(store.save().is_err());
    assert!(!tmp.path().join("work/a.txt").exists());
}

#[test]
fn corrupt_state_has_a_verified_snapshot_recovery_path() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source.txt");
    let t = Table {
        alias: "原表".into(),
        format: "flypy".into(),
        entries: vec![Entry::new("abcdef", "长码")],
        ..Default::default()
    };
    let original = flypy::write(&t).unwrap();
    fs::write(&source, &original).unwrap();
    let mut s = Store::open(&tmp.path().join("workspace")).unwrap();
    s.import_file(&source).unwrap();
    s.save().unwrap();
    s.project.tables[0].entries[0].word = "修改".into();
    s.save().unwrap();
    let backup = Store::backup_catalog(&s.root)
        .unwrap()
        .into_iter()
        .find(|b| b.target == "project.json")
        .unwrap();
    assert!(backup.created_ms > 0);
    let work = s.resolve(&s.project.tables[0].relative_path).unwrap();
    fs::write(s.root.join("project.json"), b"corrupt-json").unwrap();
    fs::write(&work, b"corrupt-work").unwrap();
    assert!(Store::open(&s.root).is_err());
    let restored = Store::recover_snapshot(&s.root, &backup.path).unwrap();
    assert_eq!(restored.project.tables[0].entries[0].word, "长码");
    assert_eq!(fs::read(source).unwrap(), original);
    let backups = restored.backups().unwrap();
    assert!(
        backups
            .iter()
            .any(|b| fs::read(restored.resolve(b).unwrap()).unwrap() == b"corrupt-json")
    );
    assert!(
        backups
            .iter()
            .any(|b| fs::read(restored.resolve(b).unwrap()).unwrap() == b"corrupt-work")
    );
}

#[test]
fn complete_project_export_reimports_without_weight_or_marker_loss() {
    let temp = tempfile::tempdir().unwrap();
    let mut entry = Entry::new("ab", "原始候选");
    entry.id = 20;
    entry.weight = Some(0);
    entry.deleted = true;
    entry.source_line = 42;
    let t = Table {
        format: "lex".into(),
        entries: vec![entry.clone()],
        ..Default::default()
    };
    let file = temp.path().join("export.json");
    let snapshot = Project {
        personal: Default::default(),
        rankings: Default::default(),
        version: 1,
        root: "D:/old-workspace".into(),
        source_root: "D:/original-source".into(),
        tables: vec![t],
    };
    fs::write(&file, serde_json::to_vec_pretty(&snapshot).unwrap()).unwrap();
    let mut s = Store::open(&temp.path().join("workspace")).unwrap();
    s.import_files(&[file]).unwrap();
    assert_eq!(s.project.source_root, "D:/original-source");
    let imported = &s.project.tables[0].entries[0];
    assert_eq!(
        (
            &imported.code,
            &imported.word,
            imported.weight,
            imported.deleted,
            imported.source_line
        ),
        (
            &entry.code,
            &entry.word,
            entry.weight,
            entry.deleted,
            entry.source_line
        )
    );
    let mut long = Entry::new("abcdefghi", "完整长码");
    long.fixed = true;
    let table = Table {
        format: "flypy".into(),
        entries: vec![long.clone()],
        ..Default::default()
    };
    let file = temp.path().join("flypy.json");
    fs::write(
        &file,
        wubilex_rust::formats::write(&table, "project").unwrap(),
    )
    .unwrap();
    s.import_files(&[file]).unwrap();
    assert_eq!(s.project.tables[1].entries[0].code, long.code);
    assert!(s.project.tables[1].entries[0].fixed);
    s.save().unwrap();
    assert_eq!(
        Store::open(&s.root).unwrap().project.tables[0].entries[0].weight,
        Some(0)
    );
}

#[test]
fn mixed_project_does_not_rewrite_existing_lex_candidates() {
    let mut original = Entry::new("ymyy", "已有");
    original.weight = Some(500);
    let p = Project {
        tables: vec![
            Table {
                format: "lex".into(),
                entries: vec![original.clone(), original.clone()],
                ..Default::default()
            },
            Table {
                format: "flypy".into(),
                alias: "首选字词".into(),
                entries: vec![Entry::new("ymyy", "有没有"), Entry::new("ymyu", "又没用")],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let output = flypy::to_wubi(&p);
    let preserved: Vec<_> = output.iter().filter(|e| e.word == "已有").collect();
    assert_eq!(preserved, vec![&original, &original]);
    assert!(output.iter().any(|e| e.code == "ymy" && e.word == "有没有"));
    let bytes = wubilex_rust::lex::write(&output).unwrap();
    assert_eq!(
        wubilex_rust::lex::read(&bytes)
            .unwrap()
            .iter()
            .filter(|e| e.word == "已有" && e.weight == Some(500))
            .count(),
        2
    );
}

#[test]
fn snapshot_preview_checks_checksum_before_restoring() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("input.txt");
    std::fs::write(
        &source,
        "---config@码表分类=主码\n---config@码表别名=测试\n甲\taaaa\n",
    )
    .unwrap();
    let root = temp.path().join("workspace");
    let mut store = Store::open(&root).unwrap();
    store.import_file(&source).unwrap();
    store.save().unwrap();
    store.project.tables[0].entries[0].word = "乙".into();
    let backups = store.save().unwrap();
    let backup = backups
        .iter()
        .find(|b| b.ends_with("/project.json"))
        .unwrap();
    let preview = Store::inspect_backup(&root, backup).unwrap();
    assert!(preview.checksum_verified);
    assert!(preview.restorable);
    assert_eq!(preview.entries, 1);
    let file = store.resolve(backup).unwrap();
    let mut p: Project = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    p.tables[0].entries[0].word = "损坏但仍为有效格式".into();
    std::fs::write(file, serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(Store::inspect_backup(&root, backup).is_err());
    assert!(Store::recover_snapshot(&root, backup).is_err());
    assert_eq!(
        Store::open(&root).unwrap().project.tables[0].entries[0].word,
        "乙"
    );
}

#[test]
fn priority_save_and_reopen_preserve_source_other_codes_and_other_tables() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("workspace");
    let source = temp.path().join("original.lex");
    let mut rows = vec![
        Entry::new("aa", "甲"),
        Entry::new("aa", "乙"),
        Entry::new("ab", "无关"),
        Entry::new("zz", "保留零"),
    ];
    for (e, w) in rows.iter_mut().zip([50, 900, 500, 0]) {
        e.weight = Some(w);
    }
    let original = lex::write(&rows).unwrap();
    std::fs::write(&source, &original).unwrap();
    let mut s = Store::open(&root).unwrap();
    s.import_file(&source).unwrap();
    s.copy_table(0).unwrap();
    s.save().unwrap();
    let other = s.project.tables[1].clone();
    let other_bytes = std::fs::read(s.resolve(&other.relative_path).unwrap()).unwrap();
    let id = s.project.tables[0].entries[1].id;
    wubilex_rust::operations::set_priority(&mut s.project.tables[0], id, 0).unwrap();
    s.save().unwrap();
    let reopen = Store::open(&root).unwrap();
    assert_eq!(reopen.project.tables[1], other);
    assert_eq!(
        std::fs::read(reopen.resolve(&other.relative_path).unwrap()).unwrap(),
        other_bytes
    );
    assert_eq!(std::fs::read(source).unwrap(), original);
    let parsed = lex::read(
        &std::fs::read(
            reopen
                .resolve(&reopen.project.tables[0].relative_path)
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        parsed
            .iter()
            .filter(|e| e.code == "aa")
            .map(|e| (&*e.word, e.weight))
            .collect::<Vec<_>>(),
        [("乙", Some(0)), ("甲", Some(1))]
    );
    assert_eq!(
        parsed
            .iter()
            .filter(|e| e.code != "aa")
            .cloned()
            .collect::<Vec<_>>(),
        lex::read(&original)
            .unwrap()
            .into_iter()
            .filter(|e| e.code != "aa")
            .collect::<Vec<_>>()
    );
}
