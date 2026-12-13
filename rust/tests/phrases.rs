use wubilex_rust::{
    delivery, lex,
    model::{Entry, Project, Table},
    ranking::Rule,
};

fn project() -> Project {
    let mut p = Project {
        tables: vec![Table {
            format: "flypy".into(),
            alias: "首选字词".into(),
            entries: vec![
                Entry::new("a", "工"),
                Entry::new("az", "甲"),
                Entry::new("az", "乙"),
                Entry::new("aaaa", "双字"),
                Entry::new("aaaa", "𠀀"),
                Entry::new("ab", "主词"),
                Entry::new("oju", "$ddcmd(run(notepad.exe),[记事本])"),
                Entry::new("abcde", "长码"),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    p.rankings.insert(
        "az".into(),
        Rule {
            order: vec![],
            pin: Some("乙".into()),
        },
    );
    p.assign_ids();
    p
}

#[test]
fn split_is_opt_in_and_preserves_original_ranked_data() {
    let p = project();
    let before = p.clone();
    assert!(delivery::prepare(&p, None, "wubi", "../outside", true).is_err());
    assert!(delivery::prepare(&p, None, "wubi", "test", false).is_err());
    let files = delivery::prepare(&p, None, "wubi", "test", true).unwrap();
    let file = |name: &str| {
        &files
            .iter()
            .find(|(path, _)| path == &format!("exports/test/{name}"))
            .unwrap()
            .1
    };
    let rows = lex::read(file("main.lex")).unwrap();
    assert_eq!(
        rows.iter().map(|e| e.code.as_str()).collect::<Vec<_>>(),
        ["a", "aaa", "ab"]
    );
    let b = file("phrases.lex");
    assert_eq!(&b[..8], b"mschxudp");
    assert_eq!(&b[28..32], &4u32.to_le_bytes());
    let text = String::from_utf8(file("phrases.txt").clone()).unwrap();
    assert!(text.contains("az=1,乙\r\naz=2,甲\r\n"));
    assert_eq!(
        serde_json::from_slice::<Vec<Entry>>(file("incompatible.json"))
            .unwrap()
            .len(),
        2
    );
    assert_eq!(before, p);
}
use std::fs;
use wubilex_rust::{phrase, storage::Store};

#[test]
fn old_binary_layout_and_corruption_are_checked() {
    let rows = phrase::parse_text("ab=1,甲\nzz=4,🐶%20乙%0A丙").unwrap();
    let bytes = phrase::write(&rows).unwrap();
    assert_eq!(bytes.len(), 72 + 26 + 16 + 6 + 14);
    assert_eq!(
        &bytes[8..24],
        &[2, 0, 96, 0, 1, 0, 0, 0, 64, 0, 0, 0, 72, 0, 0, 0]
    );
    assert_eq!(&bytes[64..72], &[0, 0, 0, 0, 26, 0, 0, 0]);
    assert_eq!(
        &bytes[72..88],
        &[16, 0, 16, 0, 22, 0, 1, 6, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(&bytes[88..98], &[97, 0, 98, 0, 0, 0, 0x32, 0x75, 0, 0]);
    for n in 0..bytes.len() {
        assert!(phrase::read(&bytes[..n]).is_err());
    }
    for i in [
        0,
        8,
        12,
        16,
        20,
        24,
        28,
        64,
        68,
        72,
        74,
        76,
        92,
        bytes.len() - 1,
    ] {
        let mut bad = bytes.clone();
        bad[i] = 255;
        assert!(phrase::read(&bad).is_err(), "offset {i}");
    }
    let mut deleted = bytes.clone();
    deleted[81] = 1;
    let result = phrase::read(&deleted).unwrap();
    assert_eq!(result.deleted, 1);
    assert_eq!(result.rows, rows[1..]);
    assert_eq!(phrase::read(&bytes).unwrap().rows, rows);
    assert_eq!(
        phrase::read(&phrase::write(&[]).unwrap())
            .unwrap()
            .rows
            .len(),
        0
    );
}

#[test]
fn legacy_arrays_dates_multiline_and_variable_spaces_round_trip() {
    let text = "\u{feff}/* 格式示例 */\nzz=2,%yyyy%年%MM%月%dd%日 %HH%:%mm%:%ss%\nzz,5=#空 格\nab=$[甲𠀀😁]\nac=$[「」 『』 🐶]\nad=\n第一行\n第二行\nae\t有\t制表符\t7\naf=8,$[不展开]";
    let rows = phrase::parse_text(text).unwrap();
    assert_eq!(rows.len(), 11);
    assert_eq!(rows[0].word, "%yyyy%年%MM%月%dd%日 %HH%:%mm%:%ss%");
    assert_eq!((rows[1].word.as_str(), rows[1].position), ("空 格", 5));
    assert_eq!(rows[3].word, "𠀀");
    assert_eq!(rows[5].word, "「」");
    assert_eq!(rows[8].word, "第一行\n第二行");
    assert_eq!(rows[9].word, "有\t制表符");
    assert_eq!(rows[10].word, "$[不展开]");
    assert_eq!(
        phrase::parse_text(&phrase::to_text(&rows).unwrap()).unwrap(),
        rows
    );
    for bad in [
        "zz=256,甲",
        "zz=0,甲",
        "zz=$[]",
        "zz=$[甲",
        "zz=1,$ddcmd(run(a))",
        "aa=",
        "oops",
        "zz=1,甲\0",
        "aa=词\n/* unclosed",
    ] {
        assert!(phrase::parse_text(bad).is_err(), "{bad}");
    }
    let mut literal = rows[0].clone();
    literal.word = "保留%20".into();
    assert!(phrase::to_text(&[literal]).is_err());
}

#[test]
fn collision_merges_as_one_group_respects_deletion_and_protects_source() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Store::open(tmp.path()).unwrap();
    let path = tmp.path().join("exports/same/phrases.txt");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = "ab=4,旧二\nab=2,旧一\nab=1,主词\nab=3,不要\nbb=7,独立";
    fs::write(&path, text).unwrap();
    let mut p = project();
    let mut gone = Entry::new("ab", "不要");
    gone.deleted = true;
    p.tables[0].entries.push(gone);
    let split = delivery::preview_split(&p, None, Some(&path)).unwrap();
    assert_eq!(split.report.duplicate_existing, 1);
    assert_eq!(split.report.suppressed, 1);
    for r in &split.phrases {
        assert_eq!(
            split.is_project_phrase(r),
            !["旧一", "旧二", "独立"].contains(&r.word.as_str())
        );
    }
    assert_eq!(split.report.collisions.iter().collect::<Vec<_>>(), ["ab"]);
    assert!(!split.main.iter().any(|e| e.code == "ab"));
    let words: Vec<_> = split
        .phrases
        .iter()
        .filter(|e| e.code == "ab")
        .map(|e| (e.position, e.word.as_str()))
        .collect();
    assert_eq!(words, [(1, "主词"), (2, "旧一"), (3, "旧二")]);
    assert!(
        split
            .phrases
            .iter()
            .any(|e| e.code == "bb" && e.position == 7)
    );
    assert!(delivery::export_split(&mut s, &split, "same", true).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert!(!path.with_file_name("main.lex").exists());
    delivery::export_split(&mut s, &split, "other", true).unwrap();
    let b = fs::read(s.resolve("exports/other/phrases.lex").unwrap()).unwrap();
    assert_eq!(phrase::read(&b).unwrap().rows, split.phrases);
    let mut plain = project();
    plain.tables[0].entries.truncate(1);
    let plain = delivery::preview_split(&plain, None, None).unwrap();
    delivery::export_split(&mut s, &plain, "other", false).unwrap();
    assert_eq!(
        fs::read(s.resolve("exports/other/incompatible.json").unwrap()).unwrap(),
        b"[]"
    );
    let new = fs::read(s.resolve("exports/other/phrases.lex").unwrap()).unwrap();
    assert!(phrase::read(&new).unwrap().rows.is_empty());
    assert!(
        s.backups()
            .unwrap()
            .iter()
            .any(|n| n.ends_with("phrases.lex"))
    );
}

#[test]
fn position_limit_never_wraps_and_scope_is_exact() {
    let mut p = project();
    p.tables[0].entries = (0..255).map(|i| Entry::new("uz", &i.to_string())).collect();
    let split = delivery::preview_split(&p, None, None).unwrap();
    assert_eq!(split.phrases[254].position, 255);
    assert!(split.main.is_empty());
    p.tables[0].entries.push(Entry::new("uz", "溢出"));
    assert!(delivery::preview_split(&p, None, None).is_err());
    let p = project();
    let single = delivery::preview_split(&p, Some(0), None).unwrap();
    assert_eq!(
        single.phrases.iter().find(|r| r.code == "az").unwrap().word,
        "甲"
    );
    assert!(delivery::preview_split(&p, Some(99), None).is_err());
}

#[test]
fn legacy_default_and_date_aliases_keep_text_semantics() {
    let original = include_str!("../../lib/wubi/phrase.aardio");
    let default = original
        .split_once("default = /**")
        .unwrap()
        .1
        .split_once("**/")
        .unwrap()
        .0;
    let rows = phrase::parse_text(default).unwrap();
    assert!(rows.len() > 300);
    let b = phrase::write(&rows).unwrap();
    assert_eq!(phrase::read(&b).unwrap().rows, rows);
    let aliases = phrase::parse_text(
        "z,1=#$year_yy-$month_mm-$day_dd $fullhour:$minute:$second $yearx\nz=2,$year",
    )
    .unwrap();
    assert_eq!(aliases[0].word, "%yy%-%MM%-%dd% %HH%:%mm%:%ss% $yearx");
    assert_eq!(aliases[1].word, "$year");
}
