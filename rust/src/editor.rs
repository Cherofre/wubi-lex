//! Prepare cross-table edits without dropping markers, weights or duplicate candidates.
use crate::{formats, history::Edit, model::Project, operations};
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;

pub fn transfer(project: &Project, ids: &HashSet<u64>, target: &str, moving: bool) -> Result<Edit> {
    ensure!(!ids.is_empty(), "请先选择词条");
    let destination = project
        .tables
        .iter()
        .find(|t| t.relative_path == target)
        .context("目标码表不存在")?;
    let mut output = destination.clone();
    let mut next = project.next_id();
    let mut patches = vec![];
    let mut found = HashSet::new();
    for table in &project.tables {
        for (index, entry) in table
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| ids.contains(&e.id))
        {
            ensure!(
                table.relative_path != target,
                "选择中含目标表词条，请先取消这些词条的选择"
            );
            ensure!(found.insert(entry.id), "记录身份重复");
            operations::validate_entry(&destination.format, entry)?;
            let mut copy = entry.clone();
            if copy.source_path.is_empty() {
                copy.source_path = if table.source_path.is_empty() {
                    table.relative_path.clone()
                } else {
                    table.source_path.clone()
                };
            }
            copy.id = next;
            next = next.checked_add(1).context("记录身份超出范围")?;
            patches.push(Edit::Entry {
                table: target.into(),
                index: output.entries.len(),
                before: None,
                after: Some(copy.clone()),
            });
            output.entries.push(copy);
            if moving {
                patches.push(Edit::Entry {
                    table: table.relative_path.clone(),
                    index,
                    before: Some(entry.clone()),
                    after: None,
                });
            }
        }
    }
    ensure!(found == *ids, "所选词条已不存在，请刷新后重新选择");
    formats::write(&output, &output.format)?;
    if moving {
        for table in project
            .tables
            .iter()
            .filter(|t| t.entries.iter().any(|e| ids.contains(&e.id)))
        {
            let mut checked = table.clone();
            checked.entries.retain(|e| !ids.contains(&e.id));
            formats::write(&checked, &checked.format)?;
        }
    }
    Ok(Edit::Batch(patches))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::History,
        model::{Entry, Table},
        storage::Store,
    };
    #[test]
    fn transfer_preserves_fields_order_duplicates_and_undo_after_save() {
        for moving in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(temp.path()).unwrap();
            let mut entries = vec![
                Entry::new("aa", "甲"),
                Entry::new("aa", "甲"),
                Entry::new("bb", "乙"),
            ];
            for (i, e) in entries.iter_mut().enumerate() {
                e.id = i as u64 + 1;
                e.weight = Some(500 + i as u16);
            }
            entries[1].deleted = true;
            store.project.tables = vec![
                Table {
                    relative_path: "work/a.lex".into(),
                    format: "lex".into(),
                    entries,
                    ..Default::default()
                },
                Table {
                    relative_path: "work/b.lex".into(),
                    format: "lex".into(),
                    ..Default::default()
                },
            ];
            let before = store.project.clone();
            let patch =
                transfer(&store.project, &HashSet::from([1, 2]), "work/b.lex", moving).unwrap();
            patch.apply_forward(&mut store.project).unwrap();
            let mut history = History::default();
            history.record(patch);
            store.save().unwrap();
            let mut reopened = Store::open(temp.path()).unwrap();
            assert_eq!(
                reopened.project.tables[1]
                    .entries
                    .iter()
                    .map(|e| (&e.word, e.weight, e.deleted))
                    .collect::<Vec<_>>(),
                vec![
                    (&"甲".into(), Some(500), false),
                    (&"甲".into(), Some(501), true)
                ]
            );
            assert_eq!(
                reopened.project.tables[0].entries.len(),
                if moving { 1 } else { 3 }
            );
            history.undo(&mut reopened.project).unwrap();
            assert_eq!(reopened.project.tables, before.tables);
            history.redo(&mut reopened.project).unwrap();
            assert_eq!(reopened.project.tables, store.project.tables);
        }
    }
    #[test]
    fn incompatible_or_stale_selection_is_atomic_and_never_strips_fields() {
        let mut entry = Entry::new("abcdef", "长码");
        entry.id = 1;
        entry.fixed = true;
        let mut project = Project {
            tables: vec![
                Table {
                    relative_path: "work/a.txt".into(),
                    format: "flypy".into(),
                    entries: vec![entry],
                    ..Default::default()
                },
                Table {
                    relative_path: "work/b.lex".into(),
                    format: "lex".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let original = project.clone();
        assert!(transfer(&project, &HashSet::from([1]), "work/b.lex", true).is_err());
        assert_eq!(project, original);
        project.tables[1].format = "flypy".into();
        project.tables[1].relative_path = "work/b.txt".into();
        let patch = transfer(&project, &HashSet::from([1]), "work/b.txt", true).unwrap();
        patch.apply_forward(&mut project).unwrap();
        assert!(project.tables[1].entries[0].fixed);
        assert_eq!(project.tables[1].entries[0].code, "abcdef");
        assert!(transfer(&project, &HashSet::from([99]), "work/b.txt", false).is_err());
    }
}
