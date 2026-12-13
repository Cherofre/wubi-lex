use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: u64,
    pub word: String,
    pub code: String,
    pub fixed: bool,
    pub deleted: bool,
    pub source_line: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_path: String,
    pub weight: Option<u16>,
}
impl Entry {
    pub fn new(code: &str, word: &str) -> Self {
        Self {
            code: code.into(),
            word: word.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub alias: String,
    pub category: String,
    pub relative_path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_path: String,
    pub entries: Vec<Entry>,
    pub format: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub root: String,
    #[serde(default)]
    pub source_root: String,
    pub tables: Vec<Table>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub personal: crate::personal::Profile,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub rankings: std::collections::BTreeMap<String, crate::ranking::Rule>,
}
impl Project {
    pub fn assign_ids(&mut self) {
        let mut next = 1;
        for table in &mut self.tables {
            for entry in &mut table.entries {
                entry.id = next;
                next += 1;
            }
        }
    }
    pub fn next_id(&self) -> u64 {
        self.tables
            .iter()
            .flat_map(|t| &t.entries)
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
            + 1
    }
}
