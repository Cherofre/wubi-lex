use crate::{
    flypy, lex,
    model::{Entry, Table},
};
use anyhow::{Result, ensure};

pub fn validate_entry(format: &str, entry: &Entry) -> Result<()> {
    ensure!(
        !entry.word.is_empty() && !entry.word.contains('\0'),
        "词条不能为空或含 NUL"
    );
    if format == "lex" {
        let mut checked = entry.clone();
        checked.deleted = false;
        lex::write(std::slice::from_ref(&checked))?;
        ensure!(!entry.fixed, "微软词库不支持小鹤固顶标记");
        ensure!(
            lex::valid_code(&entry.code),
            "微软编码必须是 1-4 位小写字母"
        );
    } else {
        ensure!(entry.code == entry.code.trim(), "编码首尾不能含空白");
        ensure!(entry.weight.is_none(), "小鹤文本不能保存微软权重");
        flypy::write(&Table {
            entries: vec![entry.clone()],
            ..Default::default()
        })?;
    }
    Ok(())
}

/// Local table scope. Deleted rows never occupy candidate positions.
pub fn candidate_indices(table: &Table, id: u64) -> Result<Vec<usize>> {
    let entry = table
        .entries
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| anyhow::anyhow!("词条不存在"))?;
    ensure!(!entry.deleted, "请先恢复删除标记，再调整候选");
    let key = flypy::candidate_key(&entry.code);
    let indices: Vec<_> = table
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            !e.deleted
                && if table.format == "lex" {
                    e.code == entry.code
                } else {
                    flypy::candidate_key(&e.code) == key
                }
        })
        .map(|(i, _)| i)
        .collect();
    order_indices(table, indices)
}

/// Compute every local group in one pass instead of scanning the table per row.
pub fn candidate_groups(table: &Table) -> Result<Vec<Vec<usize>>> {
    let mut groups = std::collections::HashMap::<String, Vec<usize>>::new();
    for (i, e) in table.entries.iter().enumerate().filter(|(_, e)| !e.deleted) {
        let key = if table.format == "lex" {
            e.code.clone()
        } else {
            flypy::candidate_key(&e.code)
        };
        groups.entry(key).or_default().push(i);
    }
    groups
        .into_values()
        .map(|group| order_indices(table, group))
        .collect()
}
fn order_indices(table: &Table, mut indices: Vec<usize>) -> Result<Vec<usize>> {
    if table.format == "lex" {
        // The original editor ranks smaller weights first; ties retain physical order.
        // None follows the same preceding-weight rule as lex::write, without mutating data.
        let mut weight = 0u16;
        let mut weighted: Vec<_> = indices
            .iter()
            .map(|&i| {
                weight = lex::next_weight(weight, table.entries[i].weight)?;
                Ok((i, weight))
            })
            .collect::<Result<_>>()?;
        weighted.sort_by_key(|(_, w)| *w);
        indices = weighted.into_iter().map(|(i, _)| i).collect();
    }
    Ok(indices)
}
/// Change only candidate slots, preserving unrelated rows and all their fields.
/// rank is zero-based; numeric lex weights are assigned only to this exact code.
pub fn set_priority(table: &mut Table, id: u64, rank: usize) -> Result<bool> {
    let group = candidate_indices(table, id)?;
    ensure!(rank < group.len(), "候选名次超出范围");
    let position = group
        .iter()
        .position(|&i| table.entries[i].id == id)
        .unwrap();
    if rank == position {
        return Ok(false);
    }
    ensure!(
        table.format != "lex" || group.len() <= u16::MAX as usize + 1,
        "同码候选超出权重范围"
    );
    let mut candidates: Vec<_> = group.iter().map(|&i| table.entries[i].clone()).collect();
    let moved = candidates.remove(position);
    candidates.insert(rank, moved);
    let mut slots = group.clone();
    slots.sort_unstable();
    for (weight, (&index, mut e)) in slots.iter().zip(candidates).enumerate() {
        if table.format == "lex" {
            e.weight = Some(weight as u16);
        }
        table.entries[index] = e;
    }
    Ok(true)
}

/// Lex candidates use the full code. Flypy keeps the existing three-code contract.
/// Return false for boundary/no-op actions; unrelated candidates/weights stay intact.
pub fn reorder(table: &mut Table, id: u64, mode: &str) -> Result<bool> {
    ensure!(
        matches!(mode, "preferred" | "top" | "up" | "down"),
        "未知移动方式"
    );
    let index = table
        .entries
        .iter()
        .position(|e| e.id == id)
        .ok_or_else(|| anyhow::anyhow!("词条不存在"))?;
    if table.format != "lex" {
        let target = match mode {
            "preferred" => return Ok(flypy::prefer(table, index, true)? != index),
            "top" => 0,
            "up" => index.saturating_sub(1),
            _ => (index + 1).min(table.entries.len() - 1),
        };
        if target == index {
            return Ok(false);
        }
        flypy::move_entry(table, index, target)?;
        return Ok(true);
    }
    let group = candidate_indices(table, id)?;
    let position = group.iter().position(|&i| i == index).unwrap();
    let target = match mode {
        "preferred" | "top" => 0,
        "up" => position.saturating_sub(1),
        _ => (position + 1).min(group.len() - 1),
    };
    set_priority(table, id, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> Table {
        let mut entries = vec![
            Entry::new("abcd", "甲"),
            Entry::new("abce", "无关"),
            Entry::new("abcd", "乙"),
            Entry::new("zz", "保留零"),
        ];
        for (i, e) in entries.iter_mut().enumerate() {
            e.id = i as u64 + 1;
            e.weight = Some([50, 500, 60, 0][i]);
        }
        Table {
            format: "lex".into(),
            entries,
            ..Default::default()
        }
    }
    #[test]
    fn move_only_exact_group_and_no_op_preserves_bytes() {
        let mut t = table();
        let original = t.clone();
        assert!(!reorder(&mut t, 1, "up").unwrap());
        assert_eq!(t, original);
        assert!(!reorder(&mut t, 2, "preferred").unwrap());
        assert_eq!(t, original);
        assert!(reorder(&mut t, 3, "preferred").unwrap());
        assert_eq!(t.entries[0].id, 3);
        assert_eq!(t.entries[2].id, 1);
        assert_eq!(t.entries[1], original.entries[1]);
        assert_eq!(t.entries[3], original.entries[3]);
        let records = lex::read(&lex::write(&t.entries).unwrap()).unwrap();
        assert_eq!(
            records
                .iter()
                .filter(|e| e.code == "abcd")
                .map(|e| (e.word.as_str(), e.weight))
                .collect::<Vec<_>>(),
            vec![("乙", Some(0)), ("甲", Some(1))]
        );
    }
    #[test]
    fn chosen_rank_changes_only_active_exact_code_and_invalid_or_noop_is_inert() {
        let mut t = table();
        let mut deleted = Entry::new("abcd", "已删");
        deleted.id = 5;
        deleted.deleted = true;
        deleted.weight = Some(777);
        t.entries.push(deleted);
        let before = t.clone();
        assert!(set_priority(&mut t, 3, 2).is_err());
        assert_eq!(t, before);
        assert!(set_priority(&mut t, 5, 0).is_err());
        assert_eq!(t, before);
        assert!(!set_priority(&mut t, 1, 0).unwrap());
        assert_eq!(t, before);
        assert!(set_priority(&mut t, 3, 0).unwrap());
        for index in [1, 3, 4] {
            assert_eq!(t.entries[index], before.entries[index]);
        }
        assert_eq!(t.entries[0].id, 3);
        assert_eq!(t.entries[0].weight, Some(0));
        assert_eq!(t.entries[2].weight, Some(1));
        assert!(set_priority(&mut t, 3, 1).unwrap());
        assert_eq!(t.entries[2].id, 3);
    }
    #[test]
    fn rank_follows_existing_weights_when_physical_order_differs() {
        let mut t = table();
        t.entries[0].weight = Some(900);
        t.entries[2].weight = Some(50);
        assert_eq!(candidate_indices(&t, 1).unwrap(), [2, 0]);
        let before = t.clone();
        assert!(!set_priority(&mut t, 3, 0).unwrap());
        assert_eq!(t, before);
        assert!(set_priority(&mut t, 1, 0).unwrap());
        assert_eq!(t.entries[0].weight, Some(0));
        assert_eq!(t.entries[2].weight, Some(1));
        assert_eq!(t.entries[1], before.entries[1]);
        assert_eq!(t.entries[3], before.entries[3]);
        assert_eq!(candidate_indices(&t, 1).unwrap(), [0, 2]);
    }
    #[test]
    fn flypy_priority_preserves_other_slots_full_codes_and_unrelated_anchor() {
        let mut t = Table {
            alias: "首选字词".into(),
            category: "主码".into(),
            format: "flypy".into(),
            entries: vec![
                Entry::new("ymyy", "有没有"),
                Entry::new("hhhx", "哈哈哈"),
                Entry::new("ymyx", "乙"),
                Entry::new("hhhe", "呵呵呵"),
                Entry::new("abcdef", "长码"),
            ],
            ..Default::default()
        };
        for (i, e) in t.entries.iter_mut().enumerate() {
            e.id = i as u64 + 1;
            e.source_line = i + 3;
        }
        t.entries[2].fixed = true;
        let before = t.clone();
        let output = |t: Table| {
            flypy::to_wubi(&crate::model::Project {
                tables: vec![t],
                ..Default::default()
            })
        };
        let old_output = output(before.clone());
        assert!(set_priority(&mut t, 3, 0).unwrap());
        for i in [1, 3, 4] {
            assert_eq!(t.entries[i], before.entries[i]);
        }
        assert_eq!(t.entries[0], before.entries[2]);
        assert_eq!(t.entries[2], before.entries[0]);
        let new_output = output(t);
        assert_eq!(
            old_output
                .iter()
                .filter(|e| e.code.starts_with("hhh"))
                .collect::<Vec<_>>(),
            new_output
                .iter()
                .filter(|e| e.code.starts_with("hhh"))
                .collect::<Vec<_>>()
        );
        assert!(new_output.iter().any(|e| e.code == "ymy" && e.word == "乙"));
    }
    #[test]
    fn flypy_order_keeps_long_codes_and_flags() {
        let mut t = table();
        t.format = "flypy".into();
        for e in &mut t.entries {
            e.weight = None;
        }
        t.entries[2].code = "abcdefgh".into();
        t.entries[2].fixed = true;
        assert!(reorder(&mut t, 3, "preferred").unwrap());
        assert_eq!(t.entries[0].code, "abcdefgh");
        assert!(t.entries[0].fixed);
    }
}
