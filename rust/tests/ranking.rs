use wubilex_rust::{
    delivery, flypy, lex,
    model::{Entry, Project, Table},
};
fn table(alias: &str, list: &[(&str, &str)]) -> Table {
    Table {
        alias: alias.into(),
        format: "flypy".into(),
        relative_path: format!("work/{alias}.txt"),
        entries: list.iter().map(|(c, w)| Entry::new(c, w)).collect(),
        ..Default::default()
    }
}
#[test]
fn exclude_commands_before_generating_short_codes() {
    let p = Project {
        tables: vec![table(
            "首选字词",
            &[
                ("oju", "$ddcmd(run(notepad.exe),[记事本])"),
                ("ojs", "$ddcmd(run(calc.exe),[计算器])"),
                ("abcd", "$ddcmd(unknown)"),
                ("abce", "甲"),
                ("abc;", "乙"),
            ],
        )],
        ..Default::default()
    };
    assert!(delivery::prepare(&p, None, "lex", "full.lex", false).is_err());
    let v = delivery::preview(&p, None).unwrap();
    assert_eq!(v.excluded.len(), 4);
    assert_eq!(v.entries.len(), 1);
    assert_eq!(v.entries[0].code, "abce");
}
#[test]
fn exact_order_respects_scope_and_new_entries() {
    let mut p = Project {
        tables: vec![
            table("首选字词", &[("ymy", "短"), ("ymyy", "甲"), ("ymyz", "邻")]),
            table("次选字词", &[("ymyy", "乙")]),
        ],
        ..Default::default()
    };
    let before = delivery::preview(&p, None).unwrap();
    let orig = p.tables.clone();
    let mut json = serde_json::to_value(&p).unwrap();
    json["rankings"] = serde_json::json!({"ymyy":{"order":["甲","乙"],"pin":"乙"}});
    p = serde_json::from_value(json).unwrap();
    let rows = delivery::preview(&p, None).unwrap().entries;
    assert_eq!(
        rows.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(),
        ["短", "乙", "甲", "邻"]
    );
    assert_eq!(
        (&rows[0], &rows[3]),
        (&before.entries[0], &before.entries[3])
    );
    assert_eq!(p.tables, orig);
    let files = delivery::prepare(&p, None, "lex", "full.lex", false).unwrap();
    assert_eq!(lex::read(&files[0].1).unwrap(), rows);
    assert_eq!(
        delivery::preview(&p, Some(0)).unwrap().entries[1].word,
        "甲"
    );
    let mut t = table("用户", &[("ymyy", "丙")]);
    t.entries[0].id = 75;
    p.tables.push(t);
    assert_eq!(delivery::preview(&p, None).unwrap().entries[1].word, "乙");
}
#[test]
fn protect_lex_and_reject_comment_loss() {
    let mut t = table("用户", &[("aa", "甲")]);
    t.format = "lex".into();
    let mut p = Project {
        tables: vec![t.clone()],
        ..Default::default()
    };
    let mut user = table("新词", &[("aa", "甲"), ("bb", "乙")]);
    user.entries[0].deleted = true;
    flypy::merge_user(&mut p, &user).unwrap();
    assert_eq!(p.tables[0], t);
    assert_eq!(p.tables.len(), 2);
    assert!(flypy::write(&table("用户", &[("aa", "//注释")])).is_err());
}

use wubilex_rust::{ranking::Rule, storage::Store};
#[test]
fn restore_single_lex_includes_deleted_and_automatic_weight() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let mut t = table("原表", &[("a", "甲"), ("a", "乙")]);
    t.relative_path = "work/main.lex".into();
    t.format = "lex".into();
    t.entries[0].deleted = true;
    t.entries[1].source_line = 12;
    s.project.tables.push(t);
    s.project.assign_ids();
    s.save().unwrap();
    let first = s.project.tables[0].clone();
    s.project.tables[0].entries[1].word = "丙".into();
    let files = s.save().unwrap();
    let backup = files.iter().find(|p| p.ends_with("work/main.lex")).unwrap();
    s.restore(backup).unwrap();
    assert_eq!(Store::open(dir.path()).unwrap().project.tables[0], first);
}
#[test]
fn empty_table_order_and_project_rules_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(&dir.path().join("new")).unwrap();
    s.project.tables = vec![
        table("Z", &[("u", "甲")]),
        table("A", &[]),
        table("a", &[("u", "乙")]),
    ];
    s.project.assign_ids();
    s.project.rankings.insert(
        "u".into(),
        Rule {
            order: vec![],
            pin: Some("乙".into()),
        },
    );
    for (format, name) in [("project", "all.json"), ("flypy-all", "source")] {
        let files = delivery::prepare(&s.project, None, format, name, false).unwrap();
        s.export_batch(files, "验证").unwrap();
    }
    let mut txt = Store::open(&dir.path().join("txt")).unwrap();
    txt.import_directory(&s.root.join("exports/source"))
        .unwrap();
    assert_eq!(
        txt.project
            .tables
            .iter()
            .map(|t| t.alias.as_str())
            .collect::<Vec<_>>(),
        ["Z", "A", "a"]
    );
    let mut copy = Store::open(&dir.path().join("copy")).unwrap();
    copy.import_aardio_project(&s.root.join("exports/all.json"))
        .unwrap();
    copy.save().unwrap();
    let reopened = Store::open(&copy.root).unwrap();
    assert_eq!(reopened.project.rankings, s.project.rankings);
    assert_eq!(
        delivery::preview(&reopened.project, None).unwrap().entries[0].word,
        "乙"
    );
}
#[test]
fn identical_lex_records_keep_occurrences() {
    let mut rows = vec![
        Entry::new("u", "甲"),
        Entry::new("u", "甲"),
        Entry::new("u", "乙"),
    ];
    let rule = Rule {
        order: vec!["甲".into(), "乙".into(), "甲".into()],
        pin: None,
    };
    rule.apply(&mut rows).unwrap();
    assert_eq!(
        rows.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(),
        ["甲", "乙", "甲"]
    );
}
