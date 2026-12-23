//! Recover missing Flypy three-letter preferences from a reference lexicon.
//! Only change the source order that drives generated shortcuts. Never add words.
use crate::{formats, history::Edit, lex, model::Project, ranking};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

pub struct Suggestion {
    pub code: String,
    pub current: String,
    pub preferred: String,
    pub full_code: String,
    pub selected: bool,
    slots: Vec<usize>,
}
pub struct Plan {
    pub rows: Vec<Suggestion>,
    table: String,
    ids: Vec<u64>,
}

pub fn preview(p: &Project, path: &Path) -> Result<Plan> {
    let bytes = std::fs::read(path).context("未找到小鹤音形小词库，请检查预设资源")?;
    let reference = formats::read(&bytes, &path.to_string_lossy())?;
    ensure!(reference.format == "lex", "请使用小鹤音形 lex 参考词库");
    let mut words = HashMap::new();
    for e in &reference.entries {
        if e.code.len() == 3 {
            // Ambiguous reference codes are never applied automatically.
            words
                .entry(e.code.as_str())
                .and_modify(|w: &mut Option<&str>| {
                    if *w != Some(&e.word) {
                        *w = None;
                    }
                })
                .or_insert(Some(e.word.as_str()));
        }
    }
    let mut tables = p.tables.iter().filter(|t| {
        t.format == "flypy" && t.alias.contains("首选字词") && !t.alias.contains("用户")
    });
    let table = tables.next().context("需要小鹤「首选字词」分表")?;
    ensure!(
        tables.next().is_none(),
        "多张首选字词表同时存在，请先核对分表"
    );
    let mut protected = HashSet::new();
    for key in p.rankings.keys().chain(p.personal.keys()) {
        if let Some(prefix) = key.get(..3) {
            protected.insert(prefix);
        }
    }
    for t in &p.tables {
        for e in &t.entries {
            if let Some(prefix) = e.code.get(..3)
                && (e.code.len() == 3
                    || (e.code.len() == 4
                        && (e.fixed
                            || e.deleted
                            || t.alias.contains("用户")
                            || t.format == "lex"
                            || t.category == "微软五笔导入")))
            {
                protected.insert(prefix);
            }
        }
    }
    let output = ranking::base(p, None)?;
    let generated: HashMap<_, _> = output
        .entries
        .iter()
        .filter(|e| e.id == 0 && e.code.len() == 3)
        .map(|e| (e.code.as_str(), e.word.as_str()))
        .collect();
    let mut groups = BTreeMap::<_, Vec<usize>>::new();
    for (i, e) in table.entries.iter().enumerate() {
        if e.code.len() == 4 && lex::valid_code(&e.code) && !crate::direct::is_macro(&e.word) {
            groups.entry(&e.code[..3]).or_default().push(i);
        }
    }
    let mut rows = vec![];
    for (code, mut slots) in groups {
        let (Some(&current), Some(&Some(preferred))) = (generated.get(code), words.get(code))
        else {
            continue;
        };
        // Keep explicit settings, non-alphabetic (possibly manual) order and
        // duplicate full codes, whose relative order must never be disturbed.
        if current == preferred
            || protected.contains(code)
            || table.entries[slots[0]].word != current
            || !slots
                .windows(2)
                .all(|s| table.entries[s[0]].code < table.entries[s[1]].code)
        {
            continue;
        }
        let Some(pos) = slots
            .iter()
            .position(|&i| table.entries[i].word == preferred)
        else {
            continue;
        };
        let full_code = table.entries[slots[pos]].code.clone();
        slots.truncate(pos + 1);
        rows.push(Suggestion {
            code: code.to_owned(),
            current: current.to_owned(),
            preferred: preferred.to_owned(),
            full_code,
            slots,
            selected: true,
        });
    }
    Ok(Plan {
        rows,
        table: table.relative_path.clone(),
        ids: table.entries.iter().map(|e| e.id).collect(),
    })
}
impl Plan {
    pub fn edit(&self) -> Result<Edit> {
        let mut after = self.ids.clone();
        for change in self.rows.iter().filter(|r| r.selected) {
            let first = change.slots[0];
            for pair in change.slots.windows(2).rev() {
                after[pair[1]] = self.ids[pair[0]];
            }
            after[first] = self.ids[*change.slots.last().unwrap()];
        }
        ensure!(after != self.ids, "未勾选需要校正的简码");
        Ok(Edit::Order {
            table: self.table.clone(),
            before: self.ids.clone(),
            after,
            old_weights: vec![],
            new_weights: vec![],
        })
    }
}
