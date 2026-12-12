//! Bounded edit history, storing entry patches and id order rather than project copies.
use crate::model::{Entry, Project};
use anyhow::{Context, Result, ensure};
use std::collections::{HashMap, VecDeque};
#[derive(Clone)]
pub enum Edit {
    Ranking {
        code: String,
        before: Option<crate::ranking::Rule>,
        after: Option<crate::ranking::Rule>,
    },
    NewTable {
        index: usize,
        table: crate::model::Table,
    },
    Entry {
        table: String,
        index: usize,
        before: Option<Entry>,
        after: Option<Entry>,
    },
    Order {
        table: String,
        before: Vec<u64>,
        after: Vec<u64>,
        old_weights: Vec<(u64, Option<u16>)>,
        new_weights: Vec<(u64, Option<u16>)>,
    },
    Properties {
        table: String,
        before: (String, String),
        after: (String, String),
    },
    Tables {
        before: Vec<String>,
        after: Vec<String>,
    },
    Batch(Vec<Edit>),
}
impl Edit {
    /// Validate the complete patch before changing entries.
    pub fn apply_forward(&self, project: &mut Project) -> Result<()> {
        self.apply(project, true)
    }
    fn cost(&self) -> usize {
        match self {
            Self::Ranking {
                code,
                before,
                after,
            } => {
                code.len()
                    + 128
                    + before
                        .iter()
                        .chain(after)
                        .flat_map(|r| r.order.iter().chain(&r.pin))
                        .map(|w| w.len() + 24)
                        .sum::<usize>()
            }
            Self::NewTable { table, .. } => {
                table.alias.len() + table.category.len() + table.relative_path.len() + 128
            }
            Self::Entry { before, after, .. } => before
                .iter()
                .chain(after)
                .map(|e| e.word.len() + e.code.len() + e.source_path.len() + 128)
                .sum(),
            Self::Order {
                before,
                after,
                old_weights,
                new_weights,
                ..
            } => (before.len() + after.len()) * 8 + (old_weights.len() + new_weights.len()) * 24,
            Self::Properties { before, after, .. } => {
                before.0.len() + before.1.len() + after.0.len() + after.1.len() + 128
            }
            Self::Tables { before, after } => {
                before.iter().chain(after).map(|s| s.len() + 24).sum()
            }
            Self::Batch(edits) => edits.iter().map(Self::cost).sum(),
        }
    }
    fn apply(&self, p: &mut Project, forward: bool) -> Result<()> {
        if let Self::NewTable { index, table } = self {
            if forward {
                ensure!(
                    table.entries.is_empty()
                        && !p
                            .tables
                            .iter()
                            .any(|t| t.relative_path == table.relative_path),
                    "新表目标已存在或不是空表"
                );
                p.tables.insert((*index).min(p.tables.len()), table.clone());
            } else {
                let i = p
                    .tables
                    .iter()
                    .position(|t| t.relative_path == table.relative_path)
                    .context("新表已不存在")?;
                ensure!(&p.tables[i] == table, "新表内容已变化，不能撤销建表");
                p.tables.remove(i);
            }
            return Ok(());
        }
        if let Self::Tables { before, after } = self {
            let (old, new) = if forward {
                (before, after)
            } else {
                (after, before)
            };
            ensure!(
                p.tables.iter().map(|t| &t.relative_path).eq(old.iter()),
                "码表顺序已变化"
            );
            let mut tables: HashMap<_, _> = p
                .tables
                .drain(..)
                .map(|t| (t.relative_path.clone(), t))
                .collect();
            p.tables = new
                .iter()
                .map(|path| tables.remove(path).unwrap())
                .collect();
            return Ok(());
        }
        if let Self::Batch(edits) = self {
            if edits.iter().all(|e| matches!(e, Self::Entry { .. })) {
                return apply_entry_batch(p, edits, forward);
            }
            if forward {
                for e in edits {
                    e.apply(p, true)?;
                }
            } else {
                for e in edits.iter().rev() {
                    e.apply(p, false)?;
                }
            }
            return Ok(());
        }
        if let Self::Ranking {
            code,
            before,
            after,
        } = self
        {
            let (old, new) = if forward {
                (before, after)
            } else {
                (after, before)
            };
            ensure!(p.rankings.get(code) == old.as_ref(), "此编码的排序已更改");
            if let Some(rule) = new {
                p.rankings.insert(code.clone(), rule.clone());
            } else {
                p.rankings.remove(code);
            }
            return Ok(());
        }
        let path = match self {
            Self::Entry { table, .. }
            | Self::Order { table, .. }
            | Self::Properties { table, .. } => table,
            _ => unreachable!(),
        };
        let t = p
            .tables
            .iter_mut()
            .find(|t| &t.relative_path == path)
            .context("历史码表已不存在")?;
        match self {
            Self::Entry {
                index,
                before,
                after,
                ..
            } => {
                let (old, new) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                if let Some(e) = old {
                    let i = t
                        .entries
                        .iter()
                        .position(|v| v.id == e.id)
                        .context("历史记录不存在")?;
                    ensure!(&t.entries[i] == e, "记录已变更，不能覆盖");
                    t.entries.remove(i);
                }
                if let Some(e) = new {
                    ensure!(!t.entries.iter().any(|v| v.id == e.id), "历史身份冲突");
                    t.entries.insert((*index).min(t.entries.len()), e.clone());
                }
            }
            Self::Order {
                before,
                after,
                old_weights,
                new_weights,
                ..
            } => {
                let (old, new, weights) = if forward {
                    (before, after, new_weights)
                } else {
                    (after, before, old_weights)
                };
                ensure!(
                    t.entries.iter().map(|e| e.id).eq(old.iter().copied()),
                    "候选顺序已变化"
                );
                let mut by_id: HashMap<_, _> = t.entries.drain(..).map(|e| (e.id, e)).collect();
                t.entries = new.iter().map(|id| by_id.remove(id).unwrap()).collect();
                let weights: HashMap<_, _> = weights.iter().copied().collect();
                for e in &mut t.entries {
                    if let Some(w) = weights.get(&e.id) {
                        e.weight = *w;
                    }
                }
            }
            Self::Properties { before, after, .. } => {
                let (old, new) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                ensure!((&t.alias, &t.category) == (&old.0, &old.1), "表属性已变化");
                t.alias = new.0.clone();
                t.category = new.1.clone();
            }
            Self::Ranking { .. } | Self::Batch(_) | Self::Tables { .. } | Self::NewTable { .. } => {
                unreachable!()
            }
        }
        Ok(())
    }
}
// Validate every entry before changing any table; bulk replacement/removal is linear.
fn apply_entry_batch(p: &mut Project, edits: &[Edit], forward: bool) -> Result<()> {
    let mut groups: HashMap<&str, Vec<_>> = HashMap::new();
    for edit in edits {
        if let Edit::Entry {
            table,
            index,
            before,
            after,
        } = edit
        {
            let (old, new) = if forward {
                (before, after)
            } else {
                (after, before)
            };
            groups.entry(table).or_default().push((*index, old, new));
        }
    }
    for (path, patches) in &groups {
        let table = p
            .tables
            .iter()
            .find(|t| &t.relative_path == path)
            .context("历史码表已不存在")?;
        let entries: HashMap<_, _> = table.entries.iter().map(|e| (e.id, e)).collect();
        let mut touched = std::collections::HashSet::new();
        for (_, old, new) in patches {
            if let Some(e) = old {
                ensure!(
                    entries.get(&e.id).copied() == Some(e),
                    "记录已变更，不能覆盖"
                );
                ensure!(touched.insert(e.id), "重复历史操作");
            }
            if let Some(e) = new {
                ensure!(
                    old.as_ref().is_some_and(|o| o.id == e.id) || !entries.contains_key(&e.id),
                    "历史身份冲突"
                );
            }
        }
    }
    for (path, patches) in groups {
        let table = p
            .tables
            .iter_mut()
            .find(|t| t.relative_path == path)
            .unwrap();
        let mut replacements = HashMap::new();
        let mut inserts = Vec::new();
        for (index, old, new) in patches {
            if let Some(e) = old {
                replacements.insert(e.id, new.as_ref());
            } else if let Some(e) = new {
                inserts.push((index, e));
            }
        }
        table
            .entries
            .retain_mut(|entry| match replacements.get(&entry.id) {
                Some(Some(new)) => {
                    *entry = (*new).clone();
                    true
                }
                Some(None) => false,
                None => true,
            });
        inserts.sort_by_key(|(index, _)| *index);
        for (index, e) in inserts {
            table
                .entries
                .insert(index.min(table.entries.len()), e.clone());
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct History {
    undo: VecDeque<(Edit, u64, u64)>,
    redo: Vec<(Edit, u64, u64)>,
    current: u64,
    saved: u64,
    next: u64,
}
impl History {
    pub fn record(&mut self, edit: Edit) {
        self.next += 1;
        let before = self.current;
        self.current = self.next;
        self.undo.push_back((edit, before, self.current));
        self.redo.clear();
        while self.undo.len() > 1
            && (self.undo.len() > 100
                || self.undo.iter().map(|(e, _, _)| e.cost()).sum::<usize>() > 32 * 1024 * 1024)
        {
            self.undo.pop_front();
        }
    }
    pub fn changed(&self) -> bool {
        self.current != self.saved
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.current;
    }
    pub fn reset(&mut self, dirty: bool) {
        self.undo.clear();
        self.redo.clear();
        self.next += 1;
        self.current = self.next;
        if !dirty {
            self.saved = self.current;
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, p: &mut Project) -> Result<()> {
        if let Some((e, b, a)) = self.undo.back() {
            e.apply(p, false)?;
            self.current = *b;
            let item = (e.clone(), *b, *a);
            self.undo.pop_back();
            self.redo.push(item);
        }
        Ok(())
    }
    pub fn redo(&mut self, p: &mut Project) -> Result<()> {
        if let Some((e, b, a)) = self.redo.last() {
            e.apply(p, true)?;
            self.current = *a;
            let item = (e.clone(), *b, *a);
            self.redo.pop();
            self.undo.push_back(item);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Table, operations};
    #[test]
    fn order_undo_restores_original_weights_and_save_checkpoint() {
        let mut t = Table {
            format: "lex".into(),
            relative_path: "work/a.lex".into(),
            entries: vec![Entry::new("aa", "甲"), Entry::new("aa", "乙")],
            ..Default::default()
        };
        t.entries[0].id = 1;
        t.entries[1].id = 2;
        t.entries[0].weight = Some(500);
        t.entries[1].weight = Some(700);
        let original = t.clone();
        operations::reorder(&mut t, 2, "preferred").unwrap();
        let e = Edit::Order {
            table: t.relative_path.clone(),
            before: original.entries.iter().map(|e| e.id).collect(),
            after: t.entries.iter().map(|e| e.id).collect(),
            old_weights: original.entries.iter().map(|e| (e.id, e.weight)).collect(),
            new_weights: t.entries.iter().map(|e| (e.id, e.weight)).collect(),
        };
        let mut p = Project {
            tables: vec![t],
            ..Default::default()
        };
        let mut h = History::default();
        h.record(e);
        h.mark_saved();
        h.undo(&mut p).unwrap();
        assert_eq!(p.tables[0], original);
        assert!(h.changed());
        h.redo(&mut p).unwrap();
        assert!(!h.changed());
    }
    #[test]
    fn bulk_undo_is_atomic_on_conflict_and_handles_large_insertions() {
        let mut p = Project {
            tables: vec![Table {
                relative_path: "work/a.txt".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let edits = (0..10000)
            .map(|i| {
                let mut e = Entry::new("aa", &format!("词{i}"));
                e.id = i as u64 + 1;
                Edit::Entry {
                    table: "work/a.txt".into(),
                    index: i,
                    before: None,
                    after: Some(e),
                }
            })
            .collect();
        let batch = Edit::Batch(edits);
        batch.apply(&mut p, true).unwrap();
        let expected = p.clone();
        p.tables[0].entries[9999].word = "外部修改".into();
        let changed = p.clone();
        assert!(batch.apply(&mut p, false).is_err());
        assert_eq!(p, changed);
        p = expected;
        batch.apply(&mut p, false).unwrap();
        assert!(p.tables[0].entries.is_empty());
        batch.apply(&mut p, true).unwrap();
        assert_eq!(p.tables[0].entries.len(), 10000);
    }
    #[test]
    fn deleted_fixed_batch_and_insertion_roundtrip() {
        let mut e = Entry::new("abcdef", "长码");
        e.id = 1;
        let before = e.clone();
        e.fixed = true;
        e.deleted = true;
        let mut p = Project {
            tables: vec![Table {
                relative_path: "work/a.txt".into(),
                entries: vec![e.clone()],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut h = History::default();
        h.record(Edit::Batch(vec![Edit::Entry {
            table: "work/a.txt".into(),
            index: 0,
            before: Some(before.clone()),
            after: Some(e),
        }]));
        h.undo(&mut p).unwrap();
        assert_eq!(p.tables[0].entries[0], before);
        h.redo(&mut p).unwrap();
        assert!(p.tables[0].entries[0].deleted);
    }
}
