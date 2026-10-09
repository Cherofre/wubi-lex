use std::fs;
use wubilex_rust::{
    algorithms, flypy, formats, lex,
    model::{Entry, Project, Table},
    storage::Store,
};

fn sample() -> Table {
    flypy::parse("---config@码表分类=主码\n---config@码表别名=首选字词\n有没有\tymyy#固\n有没有啊\tymyu\n哈哈哈\thhhx\n呵呵呵\thhhe\n已删\tzzzz#删#固\n","sample.txt").unwrap()
}
#[test]
fn flypy_markers_order_and_bom() {
    let t = sample();
    let b = flypy::write(&t).unwrap();
    assert!(b.starts_with(&[0xef, 0xbb, 0xbf]));
    let restored = flypy::parse(std::str::from_utf8(&b).unwrap(), "sample.txt").unwrap();
    assert_eq!(t, restored);
    assert!(String::from_utf8(b).unwrap().contains("zzzz#删#固"));
}
#[test]
fn anchors_keep_full_codes_and_weights() {
    let p = Project {
        version: 1,
        tables: vec![sample()],
        ..Project::default()
    };
    let entries = flypy::to_wubi(&p);
    assert!(
        entries
            .iter()
            .any(|e| e.code == "ymy" && e.word == "有没有")
    );
    assert!(
        entries
            .iter()
            .any(|e| e.code == "hhh" && e.word == "哈哈哈")
    );
    assert!(
        entries
            .iter()
            .any(|e| e.code == "ymyy" && e.word == "有没有" && e.weight == Some(0))
    );
    assert!(!entries.iter().any(|e| e.word == "已删"));
    let bytes = lex::write(&entries).unwrap();
    let read = lex::read(&bytes).unwrap();
    assert_eq!(
        read.iter().find(|e| e.code == "ymyy").unwrap().weight,
        Some(0)
    );
}
#[test]
fn explicit_short_code_suppresses_anchor() {
    let mut t = sample();
    t.entries.push(Entry::new("ymy", "已有"));
    let p = Project {
        tables: vec![t],
        ..Project::default()
    };
    let out = flypy::to_wubi(&p);
    assert_eq!(out.iter().filter(|e| e.code == "ymy").count(), 1);
}
#[test]
fn lex_stable_duplicate_nonbmp_and_zero() {
    let mut entries = vec![
        Entry::new("zz", "𠮷"),
        Entry::new("a", "是"),
        Entry::new("a", "时"),
        Entry::new("a", "是"),
    ];
    entries[1].weight = Some(0);
    entries[2].weight = Some(9);
    let read = lex::read(&lex::write(&entries).unwrap()).unwrap();
    assert_eq!(
        read.iter()
            .map(|e| (&*e.code, &*e.word, e.weight))
            .collect::<Vec<_>>(),
        vec![
            ("a", "是", Some(0)),
            ("a", "时", Some(9)),
            ("a", "是", Some(10)),
            ("zz", "𠮷", Some(1))
        ]
    );
    assert_eq!(lex::write(&read).unwrap(), lex::write(&entries).unwrap());
}
#[test]
fn lex_bad_bounds_never_panic() {
    let bytes = lex::write(&sample().entries).unwrap();
    for n in 0..bytes.len() {
        assert!(lex::read(&bytes[..n]).is_err());
    }
    for pos in [16, 20, 0x40, 0xa8, 0xac] {
        let mut b = bytes.clone();
        b[pos] = 255;
        assert!(lex::read(&b).is_err(), "offset {pos}");
    }
}
#[test]
fn text_direction_multicode_and_escape() {
    let read = formats::parse_text("aa\t词%20条\t0\n文字\tab ac\nz = 8,特殊%09值\n").unwrap();
    assert_eq!(read[0].word, "词 条");
    assert_eq!(read[0].weight, Some(0));
    assert_eq!(read[1].code, "ab");
    assert_eq!(read[2].code, "ac");
    assert_eq!(read[3].word, "特殊\t值");
    let t = Table {
        entries: read,
        ..Table::default()
    };
    let out = formats::write(&t, "text").unwrap();
    let again = formats::read(&out, "export.txt").unwrap();
    assert_eq!(
        again
            .entries
            .iter()
            .map(|e| (&e.code, &e.word, e.weight))
            .collect::<Vec<_>>(),
        t.entries
            .iter()
            .map(|e| (&e.code, &e.word, e.weight))
            .collect::<Vec<_>>()
    );
}
#[test]
fn legacy_csv_json_and_lzma() {
    let t = Table {
        entries: vec![
            Entry::new("ab", "逗,号"),
            Entry::new("ab", "引\"号"),
            Entry::new("ac", "𠮷"),
        ],
        ..Table::default()
    };
    for format in ["csv", "json", "lzma"] {
        let bytes = formats::write(&t, format).unwrap();
        let name = if format == "lzma" {
            "a.lex.lzma"
        } else if format == "json" {
            "a.json"
        } else {
            "a.csv"
        };
        let round = formats::read(&bytes, name).unwrap();
        assert_eq!(
            round
                .entries
                .iter()
                .map(|e| (&e.code, &e.word))
                .collect::<Vec<_>>(),
            t.entries
                .iter()
                .map(|e| (&e.code, &e.word))
                .collect::<Vec<_>>()
        );
    }
    let mut weighted = t;
    weighted.entries[0].weight = Some(0);
    assert!(formats::write(&weighted, "csv").is_err());
    assert!(formats::write(&weighted, "flypy").is_err());
    let long = Table {
        entries: vec![Entry::new("abcdef", "长码")],
        ..Default::default()
    };
    for f in ["csv", "json", "text", "reverse"] {
        assert!(formats::write(&long, f).is_err());
    }
    let escaped = Table {
        entries: vec![Entry::new("ab", "保留%20文字")],
        ..Default::default()
    };
    assert!(formats::write(&escaped, "text").is_err());
    let ambiguous = Table {
        entries: vec![Entry::new("ab", "xyz")],
        ..Default::default()
    };
    assert!(formats::write(&ambiguous, "reverse").is_err());
}
#[test]
fn legacy_encoding_requires_explicit_choice() {
    let (gbk, _, _) = encoding_rs::GBK.encode("文字\taa\n");
    assert!(formats::decode(&gbk).is_err());
    assert_eq!(formats::decode_gbk(&gbk).unwrap(), "文字\taa\n");
    assert!(formats::decode(&[0xff, 0xfe, 1]).is_err());
}
#[test]
fn merge_and_preferred_preserve_identity() {
    let mut p = Project {
        tables: vec![sample()],
        ..Project::default()
    };
    p.assign_ids();
    let user=flypy::parse("---config@码表分类=主码-用户码表\n---config@码表别名=用户\n有没有\tymyy#删\n候选后\tymyu\n用户首选\tymyx#固\n","用户.txt").unwrap();
    let s = flypy::merge_user(&mut p, &user).unwrap();
    assert_eq!((s.added, s.deleted, s.fixed), (2, 1, 1));
    assert!(p.tables[0].entries[0].deleted);
    assert_eq!(p.tables[1].entries[0].word, "用户首选");
    let id = p.tables[1].entries[0].id;
    flypy::move_entry(&mut p.tables[1], 0, 1).unwrap();
    assert_eq!(p.tables[1].entries[1].id, id);
    flypy::prefer(&mut p.tables[1], 1, true).unwrap();
    assert_eq!(p.tables[1].entries[0].id, id);
}
#[test]
fn independent_copies_safe_save_reload_restore_and_conflict() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("original.txt");
    let original = flypy::write(&sample()).unwrap();
    fs::write(&source, &original).unwrap();
    let root = temp.path().join("workspace");
    let mut store = Store::open(&root).unwrap();
    store.import_file(&source).unwrap();
    store.save().unwrap();
    let copy = store.copy_table(0).unwrap();
    assert_ne!(
        store.project.tables[0].relative_path,
        store.project.tables[copy].relative_path
    );
    store.project.tables[copy].entries[0].word = "独立副本".into();
    store.save().unwrap();
    assert_eq!(fs::read(&source).unwrap(), original);
    let work = store.project.tables[0].relative_path.clone();
    let before = fs::read(store.resolve(&work).unwrap()).unwrap();
    store.project.tables[0].entries[0].word = "更改".into();
    let backups = store.save().unwrap();
    let b = backups.iter().find(|s| s.ends_with(&work)).unwrap().clone();
    store.restore(&b).unwrap();
    assert_eq!(fs::read(store.resolve(&work).unwrap()).unwrap(), before);
    assert_eq!(Store::open(&root).unwrap().project.tables.len(), 2);
    fs::write(store.resolve(&work).unwrap(), b"external").unwrap();
    assert!(store.save().is_err());
    assert_eq!(
        fs::read(store.resolve(&work).unwrap()).unwrap(),
        b"external"
    );
    assert!(Store::open(&root).is_err());
}
#[test]
fn no_backup_collisions_or_path_escape() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = Store::open(temp.path()).unwrap();
    for path in [
        "../evil",
        "exports/../../evil",
        "C:\\evil",
        "/absolute",
        "exports/x:ads",
    ] {
        assert!(store.resolve(path).is_err());
    }
    let a = store.export("exports/a.txt", b"one").unwrap();
    assert!(a.is_none());
    let b = store.export("exports/a.txt", b"two").unwrap().unwrap();
    let c = store.export("exports/a.txt", b"three").unwrap().unwrap();
    assert_ne!(b, c);
    assert_eq!(fs::read(store.resolve(&b).unwrap()).unwrap(), b"one");
    assert_eq!(fs::read(store.resolve(&c).unwrap()).unwrap(), b"two");
}
#[test]
fn corrupt_project_kept_and_partial_import_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("project.json"), b"broken").unwrap();
    assert!(Store::open(&root).is_err());
    assert_eq!(fs::read(root.join("project.json")).unwrap(), b"broken");
    let input = temp.path().join("input");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("good.txt"), flypy::write(&sample()).unwrap()).unwrap();
    fs::write(input.join("bad.txt"), b"broken").unwrap();
    let mut store = Store::open(&temp.path().join("other")).unwrap();
    assert!(store.import_directory(&input).is_err());
    assert!(store.project.tables.is_empty());
}
#[test]
fn smart_word_schemes_and_empty_only() {
    let mut entries = vec![
        Entry::new("abcd", "一"),
        Entry::new("efgh", "二"),
        Entry::new("ijkl", "三"),
        Entry::new("mnop", "四"),
        Entry::new("qrst", "五"),
    ];
    let map = algorithms::char_codes(&entries);
    assert_eq!(algorithms::combine(&map, "一二", "86").unwrap(), "abef");
    assert_eq!(algorithms::combine(&map, "一二三", "86").unwrap(), "aeij");
    assert_eq!(
        algorithms::combine(&map, "一二三", "zhengma").unwrap(),
        "aefi"
    );
    assert_eq!(algorithms::combine(&map, "一二三", "bxm").unwrap(), "abei");
    assert_eq!(
        algorithms::combine(&map, "一二三四五", "zhengma").unwrap(),
        "aeim"
    );
    assert_eq!(
        algorithms::combine(&map, "一二三四五", "86").unwrap(),
        "aeiq"
    );
    assert!(algorithms::combine(&map, "缺字", "86").is_none());
    assert_eq!(
        algorithms::fill_empty(&mut entries, &["一二".into(), "一二".into()], "86"),
        1
    );
}
