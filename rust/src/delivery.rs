use crate::{
    flypy, formats, lex,
    model::{Entry, Project, Table},
    phrase, ranking,
};
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;

pub struct Preview {
    pub entries: Vec<Entry>,
    pub excluded: Vec<Entry>,
}
pub fn preview(project: &Project, selected: Option<usize>) -> Result<Preview> {
    let output = crate::ranking::build(project, selected)?;
    let excluded = output.excluded;
    let entries = lex::read(&lex::write(&output.entries)?)?;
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
pub(crate) fn check_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && !name.contains(['/', '\\', ':']) && filename(name) == name,
        "请填写有效文件名或导出目录名"
    );
    Ok(())
}

pub fn preview_split(
    project: &Project,
    selected: Option<usize>,
    source: Option<&std::path::Path>,
) -> Result<phrase::Split> {
    let existing = if let Some(path) = source {
        phrase::read_input(&std::fs::read(path).context("读取旧短语库失败")?)?
    } else {
        Default::default()
    };
    let mut split = split_existing(project, selected, existing)?;
    split.source = source.map(std::fs::canonicalize).transpose()?;
    Ok(split)
}
pub(crate) fn split_existing(
    project: &Project,
    selected: Option<usize>,
    mut existing: phrase::Existing,
) -> Result<phrase::Split> {
    let output = ranking::build(project, selected)?;
    let original = existing.rows.len();
    if original > 0 {
        // A phrase from an older backup must not restore a user deletion.
        let removed: HashSet<_> = project
            .tables
            .iter()
            .enumerate()
            .filter(|(i, _)| selected.is_none_or(|j| j == *i))
            .flat_map(|(_, t)| t.entries.iter())
            .filter(|e| e.deleted)
            .map(|e| (&e.code, &e.word))
            .collect();
        existing
            .rows
            .retain(|p| !removed.contains(&(&p.code, &p.word)));
    }
    let suppressed = original - existing.rows.len();
    let mut split = phrase::split(output, existing)?;
    split.report.suppressed = suppressed;
    Ok(split)
}

pub fn export_split(
    store: &mut crate::storage::Store,
    split: &phrase::Split,
    name: &str,
    skip: bool,
) -> Result<()> {
    let files = prepare_split(split, name, skip)?;
    if let Some(source) = &split.source {
        for (path, _) in &files {
            let dest = store.resolve(path)?;
            ensure!(
                !dest.try_exists()? || dest.canonicalize()? != *source,
                "导出会覆盖所选旧短语文件，请换用其他目录名"
            );
        }
    }
    store.export_batch(files, "微软五笔分库导出")?;
    Ok(())
}

pub fn prepare_split(
    split: &phrase::Split,
    name: &str,
    skip: bool,
) -> Result<Vec<(String, Vec<u8>)>> {
    check_name(name)?;
    ensure!(
        split.excluded.is_empty() || skip,
        "请明确排除 {} 条宏、长码或特殊编码后再导出",
        split.excluded.len()
    );
    let dir = format!("exports/{name}");
    let text = phrase::to_text(&split.phrases)?;
    ensure!(
        phrase::parse_text(&text)? == split.phrases,
        "短语文本回读不一致"
    );
    // Write the full set on every run, including empty lists. This prevents
    // a previous export's phrases or exclusion list surviving a re-export.
    Ok(vec![
        (format!("{dir}/main.lex"), lex::write(&split.main)?),
        (format!("{dir}/phrases.lex"), phrase::write(&split.phrases)?),
        (format!("{dir}/phrases.txt"), text.into_bytes()),
        (
            format!("{dir}/incompatible.json"),
            serde_json::to_vec_pretty(&split.excluded)?,
        ),
        (
            format!("{dir}/summary.json"),
            serde_json::to_vec_pretty(&split.report)?,
        ),
    ])
}

pub fn prepare(
    project: &Project,
    selected: Option<usize>,
    format: &str,
    name: &str,
    skip: bool,
) -> Result<Vec<(String, Vec<u8>)>> {
    check_name(name)?;
    if format == "wubi" {
        let split = preview_split(project, selected, None)?;
        return prepare_split(&split, name, skip);
    }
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
        let order: Vec<_> = files
            .iter()
            .map(|(path, _)| path.rsplit('/').next().unwrap())
            .collect();
        let manifest = serde_json::to_vec_pretty(&serde_json::json!({"tableOrder":order}))?;
        files.push((format!("exports/{name}/.flypy-manager.json"), manifest));
        return Ok(files);
    }
    if format == "project" {
        let mut p = project.clone();
        if let Some(i) = selected {
            p.rankings.clear();
            p.personal.clear();
            p.tables = vec![p.tables.get(i).context("选择失效")?.clone()];
        }
        return Ok(vec![(
            format!("exports/{name}"),
            serde_json::to_vec_pretty(&p)?,
        )]);
    }
    let mut files = Vec::new();
    let table = if matches!(format, "lex" | "lzma") {
        let output = crate::ranking::build(project, selected)?;
        ensure!(
            output.excluded.is_empty() || skip,
            "{} 条直通宏、长码或特殊编码不能写入微软 lex，请确认排除并保留报告",
            output.excluded.len()
        );
        if !output.excluded.is_empty() {
            files.push((
                format!("exports/{name}.incompatible.json"),
                serde_json::to_vec_pretty(&output.excluded)?,
            ));
        }
        Table {
            entries: output.entries,
            ..Default::default()
        }
    } else if let Some(i) = selected {
        let t = project.tables.get(i).context("选择失效")?;
        if t.format == "flypy" && format == "text" {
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
        ensure!(format == "text", "此格式请先选一张表");
        Table {
            entries: flypy::to_wubi(project),
            ..Default::default()
        }
    };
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
        assert_eq!(files.len(), 5);
        assert!(files[0].0.contains("_CON.txt"));
        assert!(files[2].0.contains("SAME-2.txt"));
        for (_, b) in files.into_iter().take(4) {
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
