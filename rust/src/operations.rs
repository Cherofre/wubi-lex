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
        lex::write(std::slice::from_ref(entry))?;
        ensure!(
            lex::valid_code(&entry.code),
            "微软编码必须是 1-4 位小写字母"
        );
    } else {
        flypy::write(&Table {
            entries: vec![entry.clone()],
            ..Default::default()
        })?;
    }
    Ok(())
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
    ensure!(
        !table.entries[index].deleted,
        "请先恢复删除标记，再调整候选"
    );
    let code = &table.entries[index].code;
    let group: Vec<_> = table
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.deleted && e.code == *code)
        .map(|(i, _)| i)
        .collect();
    let position = group.iter().position(|&i| i == index).unwrap();
    let target = match mode {
        "preferred" | "top" => 0,
        "up" => position.saturating_sub(1),
        _ => (position + 1).min(group.len() - 1),
    };
    if target == position {
        return Ok(false);
    }
    ensure!(group.len() <= u16::MAX as usize + 1, "同码候选超出权重范围");
    let mut candidates: Vec<_> = group.iter().map(|&i| table.entries[i].clone()).collect();
    let moved = candidates.remove(position);
    candidates.insert(target, moved);
    for (rank, (&index, mut entry)) in group.iter().zip(candidates).enumerate() {
        entry.weight = Some(rank as u16);
        table.entries[index] = entry;
    }
    Ok(true)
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
