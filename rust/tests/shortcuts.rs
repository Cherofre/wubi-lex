use std::{fs, path::Path};
use wubilex_rust::{
    delivery, flypy,
    history::History,
    lex,
    model::{Entry, Project},
    ranking, shortcuts,
};

fn sample() -> Project {
    let mut t=flypy::parse("---config@码表分类=主码\n---config@码表别名=首选字词\n自命不凡\tzmbf\n差不多了\tibdl\n别处\taaaa\n怎么办\tzmbj\n差不多\tibdo\n怎么不行\tzmbx\n", "source.txt").unwrap();
    t.relative_path = "work/source.txt".into();
    let mut p = Project {
        tables: vec![t],
        ..Default::default()
    };
    p.assign_ids();
    p
}
fn reference(path: &Path) {
    fs::write(
        path,
        lex::write(&[Entry::new("zmb", "怎么办"), Entry::new("ibd", "差不多")]).unwrap(),
    )
    .unwrap();
}
#[test]
fn correct_both_install_paths_without_touching_unrelated_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("short.lex");
    reference(&path);
    let mut p = sample();
    let original = p.clone();
    let mut plan = shortcuts::preview(&p, &path).unwrap();
    assert_eq!(plan.rows.len(), 2);
    assert_eq!(plan.rows[0].code, "ibd");
    plan.rows[0].selected = false;
    let mut partial = p.clone();
    plan.edit().unwrap().apply_forward(&mut partial).unwrap();
    assert_eq!(partial.tables[0].entries[1].word, "差不多了");
    assert_eq!(partial.tables[0].entries[0].word, "怎么办");
    plan.rows[0].selected = true;
    let edit = plan.edit().unwrap();
    edit.apply_forward(&mut p).unwrap();
    assert_eq!(p.tables[0].entries[2], original.tables[0].entries[2]);
    assert!(shortcuts::preview(&p, &path).unwrap().rows.is_empty());
    let previous = tmp.path().join("previous.txt");
    fs::write(&previous, "zmb=1,自命不凡\nzmb=2,怎么办\n").unwrap();
    let split = delivery::preview_split(&p, None, Some(&previous)).unwrap();
    assert!(
        split
            .main
            .iter()
            .any(|e| e.code == "ibd" && e.word == "差不多")
    );
    assert!(
        split
            .main
            .iter()
            .any(|e| e.code == "ibdl" && e.word == "差不多了")
    );
    assert_eq!(
        split
            .phrases
            .iter()
            .filter(|e| e.code == "zmb")
            .map(|e| (e.position, e.word.as_str()))
            .collect::<Vec<_>>(),
        [(1, "怎么办"), (2, "自命不凡")]
    );
    let mut history = History::default();
    history.record(edit);
    history.undo(&mut p).unwrap();
    assert_eq!(p, original);
    history.redo(&mut p).unwrap();
    assert_eq!(p.tables[0].entries[0].word, "怎么办");
}

#[test]
fn respect_explicit_codes_user_words_marks_rankings_and_manual_order() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("ref.lex");
    reference(&path);
    for mode in 0..8 {
        let mut p = sample();
        let t = &mut p.tables[0];
        match mode {
            0 => t.entries.push(Entry::new("zmb", "手动")),
            1 => t.entries[5].fixed = true,
            2 => t.entries[5].deleted = true,
            3 => t.entries.swap(3, 5),
            4 => {
                p.rankings.insert("zmbj".into(), ranking::Rule::default());
            }
            5 => t.entries.push(Entry::new("zmbx", "重复")),
            6 => {
                let mut user = t.clone();
                user.alias = "用户".into();
                user.entries = vec![Entry::new("zmbw", "个人")];
                p.tables.push(user);
            }
            _ => fs::write(
                &path,
                lex::write(&[
                    Entry::new("zmb", "怎么办"),
                    Entry::new("zmb", "另一词"),
                    Entry::new("ibd", "差不多"),
                ])
                .unwrap(),
            )
            .unwrap(),
        }
        p.assign_ids();
        let plan = shortcuts::preview(&p, &path).unwrap();
        assert_eq!(plan.rows.len(), 1, "mode {mode}");
        assert_eq!(plan.rows[0].code, "ibd");
    }
}
