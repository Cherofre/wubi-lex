use std::{fs, path::Path};
use wubilex_rust::{irime, model::Entry, personal, ranking::Rule, storage::Store};
fn load(root: &Path) -> Store {
    let mut s = Store::open(root).unwrap();
    let src = root.join("src.txt");
    fs::write(&src, "\u{feff}---config@码表分类=主码\r\n---config@码表别名=首选字词\r\n甲\taa\r\n乙\taa\r\n旧\tbb\r\n$ddcmd(test)\toju\r\n").unwrap();
    s.import_file(&src).unwrap();
    s
}
fn pair(s: &mut Store) {
    let mut new = Entry::new("aa", "丙");
    new.id = s.project.next_id();
    let rows = &mut s.project.tables[0].entries;
    rows.push(new);
    rows[1].fixed = true;
    rows[2].deleted = true;
    s.project.rankings.insert(
        "aa".into(),
        Rule {
            order: vec!["乙".into(), "甲".into(), "丙".into()],
            pin: Some("丙".into()),
        },
    );
    s.save().unwrap();
}
fn read(s: &mut Store) -> personal::Profile {
    let file = personal::export(s).unwrap();
    let text = fs::read_to_string(s.resolve(&file).unwrap()).unwrap();
    for bad in ["sourcePath", "$ddcmd", "src.txt", "work/"] {
        assert!(!text.contains(bad));
    }
    personal::decode(text.as_bytes()).unwrap()
}
#[test]
fn sparse_reload_rebase_and_repeat() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    pair(&mut s);
    let old = read(&mut s);
    assert_eq!(old.len(), 4);
    assert_eq!(Store::open(a.path()).unwrap().project.personal, old);
    let mut t = Store::open(b.path()).unwrap();
    let src = b.path().join("base.txt");
    fs::write(&src, "---config@码表分类=主码\n---config@码表别名=次选字词\n新底表\taa\n乙\taa\n旧\tbb\n甲\taa\n").unwrap();
    t.import_file(&src).unwrap();
    t.save().unwrap();
    let plan = personal::plan(&t.project, old.clone()).unwrap();
    assert!(plan.conflicts.is_empty());
    plan.apply(&mut t.project, &Default::default()).unwrap();
    t.save().unwrap();
    let rows = &t.project.tables[0].entries;
    assert!(rows[1].fixed && rows[2].deleted);
    assert_eq!(t.project.tables.len(), 2);
    assert_eq!(t.project.tables[1].entries[0].word, "丙");
    let ranked = wubilex_rust::ranking::build(&t.project, None).unwrap();
    assert_eq!(
        ranked
            .entries
            .iter()
            .filter(|e| e.code == "aa")
            .map(|e| e.word.as_str())
            .collect::<Vec<_>>(),
        ["丙", "乙", "甲", "新底表"]
    );
    assert_eq!(old, read(&mut t));
    let before = t.project.clone();
    personal::plan(&t.project, old)
        .unwrap()
        .apply(&mut t.project, &Default::default())
        .unwrap();
    assert_eq!(t.project, before);
}
#[test]
fn conflicting_order_requires_resolution_and_clearing_propagates() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    pair(&mut s);
    let old = read(&mut s);
    let mut t = load(b.path());
    t.save().unwrap();
    personal::plan(&t.project, old.clone())
        .unwrap()
        .apply(&mut t.project, &Default::default())
        .unwrap();
    t.save().unwrap();
    s.project.rankings.clear();
    s.save().unwrap();
    t.project.rankings.get_mut("aa").unwrap().pin = Some("甲".into());
    t.save().unwrap();
    let other = read(&mut s);
    let plan = personal::plan(&t.project, other.clone()).unwrap();
    assert_eq!(plan.conflicts.len(), 1);
    let before = t.project.clone();
    assert!(plan.apply(&mut t.project, &Default::default()).is_err());
    assert_eq!(t.project, before);
    plan.apply(&mut t.project, &[("aa".to_string(), true)].into())
        .unwrap();
    t.save().unwrap();
    assert!(t.project.rankings.is_empty());
    for previous in [old, other, before.personal] {
        let plan = personal::plan(&t.project, previous).unwrap();
        assert!(plan.conflicts.is_empty());
        plan.apply(&mut t.project, &Default::default()).unwrap();
        assert!(t.project.rankings.is_empty());
    }
}
#[test]
fn mobile_weight_order_seed_and_exclusions() {
    let a = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    pair(&mut s);
    let report = irime::export(&mut s, false).unwrap();
    assert_eq!(report.top, 3);
    let text = fs::read_to_string(a.path().join("exports/irime/flypy_top.txt")).unwrap();
    assert!(text.contains("丙\taa\t3\n乙\taa\t2\n甲\taa\t1\n"));
    assert!(!text.contains("旧"));
    let d = a.path().join("phone");
    fs::create_dir(&d).unwrap();
    fs::write(
        d.join("flypy_top.txt"),
        "\u{feff}# coding: utf-8\n旧\tbb\n丁\tzz\t1\n戊\tzz\t6\n",
    )
    .unwrap();
    fs::write(d.join("flypy_user.txt"), "己\tzz\n").unwrap();
    let incoming = irime::seed(&s.project, &d).unwrap();
    personal::plan(&s.project, incoming)
        .unwrap()
        .apply(&mut s.project, &Default::default())
        .unwrap();
    assert!(s.project.tables[0].entries[2].deleted);
    assert_eq!(s.project.rankings["zz"].order, ["戊", "丁", "己"]);
    fs::write(d.join("flypy_user.txt"), "$ddcmd(test)\tab\n").unwrap();
    assert!(irime::seed(&s.project, &d).is_err());
}

#[test]
fn rename_tombstones_even_without_base_and_suppresses_old_phrases() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    s.save().unwrap();
    s.project.tables[0].entries[2].word = "新".into();
    s.save().unwrap();
    let mut t = Store::open(b.path()).unwrap();
    personal::plan(&t.project, read(&mut s))
        .unwrap()
        .apply(&mut t.project, &Default::default())
        .unwrap();
    t.save().unwrap();
    let mut t = Store::open(b.path()).unwrap();
    let old = b.path().join("phrases.txt");
    fs::write(&old, "bb=1,旧\n").unwrap();
    // The sender no longer has an entry row for the old key after a rename.
    let sender = wubilex_rust::delivery::preview_split(&s.project, None, Some(&old)).unwrap();
    assert_eq!(sender.report.suppressed, 1);
    assert!(!sender.phrases.iter().any(|e| e.word == "旧"));
    let split = wubilex_rust::delivery::preview_split(&t.project, None, Some(&old)).unwrap();
    assert_eq!(split.report.suppressed, 1);
    assert!(
        t.project.tables[0]
            .entries
            .iter()
            .any(|e| e.word == "旧" && e.deleted)
    );
    assert_eq!(read(&mut t), read(&mut s));
}
#[test]
fn removed_auto_shortcut_stays_removed() {
    let a = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    let t = &mut s.project.tables[0];
    for (id, code, word) in [(5, "abca", "甲"), (6, "abcb", "乙"), (7, "abc", "甲")] {
        t.entries.push(Entry {
            id,
            deleted: id == 7,
            ..Entry::new(code, word)
        });
    }
    s.save().unwrap();
    assert!(
        wubilex_rust::ranking::build(&s.project, None)
            .unwrap()
            .entries
            .iter()
            .all(|e| e.code != "abc")
    );
}
#[test]
fn failed_save_and_bad_import_leave_profile_intact() {
    let a = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    pair(&mut s);
    let path = personal::export(&mut s).unwrap();
    let text = fs::read_to_string(s.resolve(&path).unwrap()).unwrap();
    assert!(personal::decode(text.replace("丙", "丁").as_bytes()).is_err());
    let mut bad = s.project.personal.clone();
    let rev = bad.remove("aa\t丙").unwrap();
    bad.insert("xx\t$ddcmd(test)".into(), rev);
    assert!(personal::plan(&s.project, bad).is_err());
    let old = s.project.personal.clone();
    s.project.tables[0].entries[0].deleted = true;
    fs::write(
        s.resolve(&s.project.tables[0].relative_path).unwrap(),
        b"external",
    )
    .unwrap();
    assert!(s.save().is_err());
    assert_eq!(s.project.personal, old);
}
#[test]
fn two_computers_merge_independent_edits_and_ignore_older_files() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    let mut t = load(b.path());
    pair(&mut s);
    t.project.tables[0].entries[0].fixed = true;
    t.save().unwrap();
    let old = read(&mut s);
    personal::plan(&t.project, old.clone())
        .unwrap()
        .apply(&mut t.project, &Default::default())
        .unwrap();
    t.save().unwrap();
    let row = &mut t.project.tables[0].entries[1];
    row.fixed = false;
    row.deleted = true;
    t.save().unwrap();
    personal::plan(&s.project, read(&mut t))
        .unwrap()
        .apply(&mut s.project, &Default::default())
        .unwrap();
    s.save().unwrap();
    assert_eq!(read(&mut t), read(&mut s));
    let before = s.project.clone();
    personal::plan(&s.project, old)
        .unwrap()
        .apply(&mut s.project, &Default::default())
        .unwrap();
    assert!(s.project.tables[0].entries[1].deleted && s.project.tables[0].entries[0].fixed);
    assert_eq!(before, s.project);
}

#[test]
fn full_transfer_preserves_scheme_and_separates_mobile_outputs() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut s = load(a.path());
    pair(&mut s);
    let relative = personal::export_scheme(&mut s).unwrap();
    let path = s.resolve(&relative).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains("src.txt")
            && !text.contains(&a.path().file_name().unwrap().to_string_lossy()[..])
    );
    let mut t = Store::open(b.path()).unwrap();
    t.import_files(&[path]).unwrap();
    t.save().unwrap();
    let t = Store::open(b.path()).unwrap();
    assert_eq!(t.project.rankings, s.project.rankings);
    assert_eq!(t.project.personal, s.project.personal);
    let entries = |store: &Store| {
        store.project.tables[0]
            .entries
            .iter()
            .map(|r| (r.word.clone(), r.code.clone(), r.deleted, r.fixed, r.weight))
            .collect::<Vec<_>>()
    };
    assert_eq!(entries(&t), entries(&s));
    irime::export(&mut s, false).unwrap();
    let read_mobile = |full| {
        ["flypy_top.txt", "flypy_user.txt", "report.json"]
            .map(|name| fs::read(a.path().join(irime::folder(full)).join(name)).unwrap())
    };
    let original = read_mobile(false);
    irime::export(&mut s, true).unwrap();
    assert_eq!(original, read_mobile(false));
    read_mobile(true);
}
