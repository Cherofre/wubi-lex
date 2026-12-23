//! Exact-code overrides are project data. Keep table order and Flypy flags intact.
use crate::{
    direct, flypy, lex,
    model::{Entry, Project},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rule {
    pub order: Vec<String>,
    pub pin: Option<String>,
}
impl Rule {
    pub fn apply(&self, rows: &mut [Entry]) -> Result<()> {
        // Match each occurrence once. A lex table may contain identical words.
        let mut by_word: HashMap<_, std::collections::VecDeque<usize>> = HashMap::new();
        for (i, e) in rows.iter().enumerate() {
            by_word.entry(e.word.clone()).or_default().push_back(i);
        }
        let mut indices = Vec::with_capacity(rows.len());
        let mut used = vec![false; rows.len()];
        for word in &self.order {
            if let Some(i) = by_word.get_mut(word).and_then(|q| q.pop_front()) {
                indices.push(i);
                used[i] = true;
            }
        }
        let matched = !indices.is_empty();
        indices.extend((0..rows.len()).filter(|i| !used[*i]));
        if let Some(pin) = &self.pin
            && let Some(pos) = indices.iter().position(|i| rows[*i].word == *pin)
        {
            indices[..=pos].rotate_right(1);
        } else if !matched {
            return Ok(());
        }
        ensure!(
            rows.len() <= u16::MAX as usize + 1,
            "该编码的候选数量超过权重上限"
        );
        let mut original: Vec<_> = rows.iter_mut().map(std::mem::take).collect();
        for (rank, i) in indices.into_iter().enumerate() {
            rows[rank] = std::mem::take(&mut original[i]);
            rows[rank].weight = Some(rank as u16);
        }
        Ok(())
    }
}
pub struct Output {
    pub entries: Vec<Entry>,
    pub excluded: Vec<Entry>,
}
/// Compute the physical records once for both the editor and Microsoft exports.
/// Exclude unsupported rows before grouping so they cannot generate short codes.
pub fn build(project: &Project, selected: Option<usize>) -> Result<Output> {
    let mut output = base(project, selected)?;
    if selected.is_none() {
        for rows in output.entries.chunk_by_mut(|a, b| a.code == b.code) {
            if let Some(rule) = project.rankings.get(&rows[0].code) {
                rule.apply(rows)?;
            }
        }
    }
    Ok(output)
}
// A rename can leave a tombstone only in the personal profile. Keep these
// out of generated shortcuts and historical phrases, including on the sender.
pub(crate) fn removed(project: &Project, selected: Option<usize>) -> HashSet<(&str, &str)> {
    let mut removed: HashSet<_> = project
        .tables
        .iter()
        .enumerate()
        .filter(|(i, _)| selected.is_none_or(|j| *i == j))
        .flat_map(|(_, t)| &t.entries)
        .filter(|e| e.deleted)
        .map(|e| (e.code.as_str(), e.word.as_str()))
        .collect();
    if selected.is_none() {
        removed.extend(project.personal.iter().filter_map(|(key, rev)| {
            if matches!(
                rev.value,
                crate::personal::Value::Word { deleted: true, .. }
            ) {
                key.split_once('\t')
            } else {
                None
            }
        }));
    }
    // One deleted copy must not hide a still-enabled copy in another table.
    if !removed.is_empty() {
        for (_, t) in project
            .tables
            .iter()
            .enumerate()
            .filter(|(i, _)| selected.is_none_or(|j| j == *i))
        {
            for row in t.entries.iter().filter(|e| !e.deleted) {
                removed.remove(&(row.code.as_str(), row.word.as_str()));
            }
        }
    }
    removed
}

pub fn base(project: &Project, selected: Option<usize>) -> Result<Output> {
    ensure!(
        selected.is_none_or(|i| i < project.tables.len()),
        "码表选择已失效"
    );
    let mut src = Project::default();
    let mut excluded = vec![];
    for (i, t) in project.tables.iter().enumerate() {
        if selected.is_some_and(|j| j != i) {
            continue;
        }
        let mut table = t.clone();
        table.entries.retain(|e| {
            if e.deleted {
                return false;
            }
            if direct::is_macro(&e.word) || !lex::valid_code(&e.code) {
                excluded.push(e.clone());
                return false;
            }
            true
        });
        src.tables.push(table);
    }
    // Collect flags before Flypy-to-lex deduplication drops source metadata.
    // Match the complete code, never the automatically generated prefix.
    let fixed: HashSet<_> = src
        .tables
        .iter()
        .filter(|t| t.format == "flypy")
        .flat_map(|t| &t.entries)
        .filter(|e| e.fixed)
        .map(|e| (e.code.as_str(), e.word.as_str()))
        .collect();
    let mut entries = flypy::to_wubi(&src);
    let deleted = removed(project, selected);
    entries.retain(|e| {
        e.id != 0 || e.code.len() != 3 || !deleted.contains(&(e.code.as_str(), e.word.as_str()))
    });
    entries.sort_by(|a, b| a.code.cmp(&b.code));
    for rows in entries.chunk_by_mut(|a, b| a.code == b.code) {
        let is_fixed = |e: &Entry| fixed.contains(&(e.code.as_str(), e.word.as_str()));
        if rows.len() > 1 && rows.iter().any(is_fixed) {
            // Stable within each class. Explicit project rules are applied last.
            rows.sort_by_key(|e| !is_fixed(e));
            for (i, row) in rows.iter_mut().enumerate() {
                row.weight = Some(
                    u16::try_from(i)
                        .map_err(|_| anyhow::anyhow!("该编码的候选数量超过权重上限"))?,
                );
            }
            continue;
        }
        let mut weight = 0;
        for row in rows {
            weight = lex::next_weight(weight, row.weight)?;
            row.weight = Some(weight);
        }
    }
    Ok(Output { entries, excluded })
}
