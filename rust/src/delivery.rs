use crate::{
    flypy, formats, lex,
    model::{Entry, Project, Table},
};
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;

pub struct Preview {
    pub entries: Vec<Entry>,
    pub excluded: Vec<Entry>,
}
pub fn preview(project: &Project, selected: Option<usize>) -> Result<Preview> {
    let entries = if let Some(i) = selected {
        let t = project.tables.get(i).context("码表选择已失效")?;
        if t.format == "flypy" {
            flypy::to_wubi(&Project {
                tables: vec![t.clone()],
                ..Default::default()
            })
        } else {
            t.entries.iter().filter(|e| !e.deleted).cloned().collect()
        }
    } else {
        flypy::to_wubi(project)
    };
    let (supported, excluded): (Vec<_>, Vec<_>) =
        entries.into_iter().partition(|e| lex::valid_code(&e.code));
    let entries = lex::read(&lex::write(&supported)?)?;
    Ok(Preview { entries, excluded })
}
fn filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.');
    let first = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.as_bytes()[3].is_ascii_digit());
    if clean.is_empty() {
        "码表".into()
    } else if reserved {
        format!("_{clean}")
    } else {
        clean.into()
    }
}
pub fn prepare(
    project: &Project,
    selected: Option<usize>,
    format: &str,
    name: &str,
    skip: bool,
) -> Result<Vec<(String, Vec<u8>)>> {
    ensure!(
        !name.is_empty() && !name.contains(['/', '\\', ':']) && filename(name) == name,
        "请填写有效文件名或导出目录名"
    );
    if format == "flypy-all" {
        let mut used = HashSet::new();
        let mut files = Vec::new();
        for table in project.tables.iter().filter(|t| t.format == "flypy") {
            let stem = filename(&table.alias);
            let mut candidate = stem.clone();
            let mut index = 2;
            while !used.insert(candidate.to_lowercase()) {
                candidate = format!("{stem}-{index}");
                index += 1;
            }
            files.push((
                format!("exports/{name}/{candidate}.txt"),
                formats::write(table, "flypy")?,
            ));
        }
        ensure!(!files.is_empty(), "项目没有小鹤文本表");
        return Ok(files);
    }
    if format == "project" {
        let mut p = project.clone();
        if let Some(i) = selected {
            p.tables = vec![p.tables.get(i).context("选择失效")?.clone()];
        }
        return Ok(vec![(
            format!("exports/{name}"),
            serde_json::to_vec_pretty(&p)?,
        )]);
    }
    let mut table = if let Some(i) = selected {
        let t = project.tables.get(i).context("选择失效")?;
        if t.format == "flypy" && matches!(format, "lex" | "text" | "lzma") {
            Table {
                entries: flypy::to_wubi(&Project {
                    tables: vec![t.clone()],
                    ..Default::default()
                }),
                ..Default::default()
            }
        } else {
            t.clone()
        }
    } else {
        ensure!(
            matches!(format, "lex" | "text" | "lzma"),
            "此格式请先选一张表"
        );
        Table {
            entries: flypy::to_wubi(project),
            ..Default::default()
        }
    };
    let mut files = Vec::new();
    if matches!(format, "lex" | "lzma") {
        let excluded: Vec<_> = table
            .entries
            .iter()
            .filter(|e| !lex::valid_code(&e.code))
            .cloned()
            .collect();
        ensure!(
            excluded.is_empty() || skip,
            "{} 条长码/特殊编码不能写入微软 lex；需明确排除并保留报告",
            excluded.len()
        );
        if !excluded.is_empty() {
            files.push((
                format!("exports/{name}.incompatible.json"),
                serde_json::to_vec_pretty(&excluded)?,
            ));
            table.entries.retain(|e| lex::valid_code(&e.code));
        }
    }
    files.push((format!("exports/{name}"), formats::write(&table, format)?));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_names_and_original_flypy_content_are_preserved() {
        let mut e = Entry::new("abcdef", "长码");
        e.fixed = true;
        e.deleted = true;
        let p = Project {
            tables: ["CON", "same", "SAME", "bad/name"]
                .iter()
                .map(|alias| Table {
                    alias: (*alias).into(),
                    category: "分类".into(),
                    format: "flypy".into(),
                    entries: vec![e.clone()],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let files = prepare(&p, None, "flypy-all", "小鹤", false).unwrap();
        assert_eq!(files.len(), 4);
        assert!(files[0].0.contains("_CON.txt"));
        assert!(files[2].0.contains("SAME-2.txt"));
        for (_, b) in files {
            let t = formats::read(&b, "a.txt").unwrap();
            assert_eq!(t.entries[0].code, "abcdef");
            assert!(t.entries[0].fixed && t.entries[0].deleted);
            assert!(b.starts_with(&[0xef, 0xbb, 0xbf]));
        }
        assert!(prepare(&p, None, "project", "../escape", false).is_err());
    }
    #[test]
    fn unsupported_codes_require_explicit_exclusion() {
        let p = Project {
            tables: vec![Table {
                format: "flypy".into(),
                entries: vec![Entry::new("abcdef", "完整"), Entry::new("aa", "词")],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(prepare(&p, None, "lex", "a.lex", false).is_err());
        let files = prepare(&p, None, "lex", "a.lex", true).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(lex::read(&files[1].1).unwrap()[0].word, "词");
        let report: Vec<Entry> = serde_json::from_slice(&files[0].1).unwrap();
        assert_eq!(report[0].code, "abcdef");
    }
}
