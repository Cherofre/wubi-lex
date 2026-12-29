//! A portable snapshot contains only user decisions. Each key has its own
//! content-addressed ancestry, so a stale laptop cannot resurrect a deletion.
use crate::{
    direct, lex,
    model::{Entry, Project, Table},
    ranking::Rule,
    storage::{Store, hash},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type Profile = BTreeMap<String, Revision>;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub value: Value,
    ancestors: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Value {
    Word { deleted: bool, fixed: bool },
    Ranking(Option<Rule>),
}
impl Value {
    pub fn describe(&self) -> String {
        match self {
            Self::Word { deleted: true, .. } => "删除".into(),
            Self::Word { fixed: true, .. } => "保留 · #固".into(),
            Self::Word { .. } => "保留".into(),
            Self::Ranking(None) => "恢复默认顺序".into(),
            Self::Ranking(Some(r)) => format!(
                "{}{}",
                r.pin
                    .as_ref()
                    .map(|w| format!("置顶 {w}  "))
                    .unwrap_or_default(),
                r.order.join(" › ")
            ),
        }
    }
}
impl Revision {
    fn id(&self, key: &str) -> String {
        hash(&serde_json::to_vec(&(key, self)).expect("serializable revision"))
    }
    fn child(&self, key: &str, value: Value) -> Self {
        let mut ancestors = self.ancestors.clone();
        ancestors.insert(self.id(key));
        Self { value, ancestors }
    }
}
pub(crate) fn set(profile: &mut Profile, key: String, value: Value) {
    let rev = match profile.get(&key) {
        Some(old) if old.value == value => return,
        Some(old) => old.child(&key, value),
        None => Revision {
            value,
            ancestors: Default::default(),
        },
    };
    profile.insert(key, rev);
}
fn valid_word(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with("//")
        && !word.contains(['\r', '\n', '\t', '\0'])
        && !direct::is_macro(word)
}
pub fn validate(profile: &Profile) -> Result<()> {
    for (key, rev) in profile {
        ensure!(
            rev.ancestors
                .iter()
                .all(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())),
            "个人改动版本无效"
        );
        match &rev.value {
            Value::Word { .. } => {
                let (code, word) = key.split_once('\t').context("个人词条缺少编码")?;
                ensure!(
                    valid_word(word)
                        && !code.is_empty()
                        && code == code.trim()
                        && !code.contains(['#', '\n', '\r', '\0']),
                    "个人词条或编码无效，禁止直通宏"
                );
            }
            Value::Ranking(rule) => {
                ensure!(lex::valid_code(key), "排序编码无效");
                if let Some(r) = rule {
                    ensure!(
                        r.order.iter().chain(r.pin.iter()).all(|w| valid_word(w)),
                        "排序包含非法词条或直通宏"
                    );
                }
            }
        }
    }
    Ok(())
}

fn table_states(table: &Table) -> HashMap<(&String, &String), (bool, bool)> {
    let mut states = HashMap::new();
    for e in &table.entries {
        let state = states.entry((&e.code, &e.word)).or_insert((true, false));
        state.0 &= e.deleted;
        state.1 |= e.fixed;
    }
    states
}

// Compare only tables with the same identity. Importing a base or copying a
// table must never turn the whole dictionary into thousands of personal words.
pub(crate) fn capture(p: &Project, old: &Project, pending: &[Table]) -> Profile {
    let mut profile = p.personal.clone();
    let mut touched = BTreeSet::new();
    for table in &p.tables {
        let saved = old
            .tables
            .iter()
            .chain(pending)
            .find(|t| t.relative_path == table.relative_path);
        if let Some(saved) = saved {
            if table.entries == saved.entries {
                continue;
            }
            // Compare portable keys instead of numeric IDs, which are reassigned
            // when an older work table is restored.
            let mut prior = table_states(saved);
            for (key, state) in table_states(table) {
                if prior.remove(&key) != Some(state) {
                    touched.insert(key);
                }
            }
            touched.extend(prior.into_keys());
        }
    }
    let mut states = HashMap::new();
    for t in &p.tables {
        for e in &t.entries {
            if touched.contains(&(&e.code, &e.word)) {
                let state = states
                    .entry((&e.code, &e.word))
                    .or_insert((true, false, false));
                state.2 |= t.format == "flypy";
                state.0 &= e.deleted;
                state.1 |= e.fixed;
            }
        }
    }
    for (code, word) in touched {
        if valid_word(word) {
            let (deleted, mut fixed, flypy) = states
                .get(&(code, word))
                .copied()
                .unwrap_or((true, false, false));
            // A lex-only workspace has no #固 field. Carry it through a sync
            // without setting a flag which cannot be edited in a lex row.
            if !flypy
                && let Some(Revision {
                    value: Value::Word { fixed: prior, .. },
                    ..
                }) = profile.get(&format!("{code}\t{word}"))
            {
                fixed = *prior;
            }
            set(
                &mut profile,
                format!("{code}\t{word}"),
                Value::Word { deleted, fixed },
            );
        }
    }
    for code in old.rankings.keys().chain(p.rankings.keys()) {
        set(
            &mut profile,
            code.clone(),
            Value::Ranking(p.rankings.get(code).cloned()),
        );
    }
    seed_legacy(p, &mut profile);
    profile
}
fn seed_legacy(p: &Project, profile: &mut Profile) {
    for t in &p.tables {
        let user = t.alias.contains("用户");
        for e in &t.entries {
            if (user || e.deleted || e.fixed || (t.format == "flypy" && e.source_line == 0))
                && valid_word(&e.word)
            {
                let key = format!("{}\t{}", e.code, e.word);
                if !profile.contains_key(&key) {
                    set(
                        profile,
                        key,
                        Value::Word {
                            deleted: e.deleted,
                            fixed: e.fixed,
                        },
                    );
                }
            }
        }
    }
    for (code, rule) in &p.rankings {
        if !profile.contains_key(code) {
            set(profile, code.clone(), Value::Ranking(Some(rule.clone())));
        }
    }
}
pub(crate) fn initialize(p: &mut Project) {
    let mut profile = std::mem::take(&mut p.personal);
    seed_legacy(p, &mut profile);
    p.personal = profile;
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    changes: Profile,
    checksum: String,
}
/// First transfer to another computer. Preserve all tables, order, tombstones
/// and personal choices, but never include machine-local paths or system files.
pub fn export_scheme(store: &mut Store) -> Result<String> {
    store.saved_checksum()?;
    let snapshot = portable(&store.project)?;
    let bytes = serde_json::to_vec(&snapshot)?;
    let path = format!("exports/sync/scheme-{}.json", &hash(&bytes)[..16]);
    store.export(&path, &bytes)?;
    Ok(path)
}
pub(crate) fn portable(project: &Project) -> Result<Project> {
    let mut snapshot = project.clone();
    ensure!(!snapshot.tables.is_empty(), "当前方案没有分表");
    snapshot.root.clear();
    snapshot.source_root.clear();
    for (i, table) in snapshot.tables.iter_mut().enumerate() {
        table.source_path.clear();
        table.relative_path = format!(
            "work/{}.{}",
            i + 1,
            if table.format == "flypy" {
                "txt"
            } else {
                "lex"
            }
        );
        for entry in &mut table.entries {
            entry.source_path.clear();
        }
    }
    Ok(snapshot)
}

pub fn export(store: &mut Store) -> Result<String> {
    ensure!(!store.project.personal.is_empty(), "还没有个人改动");
    let (checksum, bytes) = encode(&store.project.personal)?;
    let path = format!("exports/sync/personal-{}.json", &checksum[..16]);
    store.export(&path, &bytes)?;
    Ok(path)
}
pub(crate) fn encode(changes: &Profile) -> Result<(String, Vec<u8>)> {
    validate(changes)?;
    let checksum = hash(&serde_json::to_vec(changes)?);
    let bytes = serde_json::to_vec_pretty(&File {
        version: 1,
        changes: changes.clone(),
        checksum: checksum.clone(),
    })?;
    Ok((checksum, bytes))
}
pub fn decode(bytes: &[u8]) -> Result<Profile> {
    let file: File = serde_json::from_slice(bytes).context("请选择个人改动 JSON")?;
    ensure!(
        file.version == 1 && hash(&serde_json::to_vec(&file.changes)?) == file.checksum,
        "同步文件版本不支持或校验失败"
    );
    validate(&file.changes)?;
    Ok(file.changes)
}

pub struct Plan {
    base: Profile,
    pub incoming: Profile,
    pub conflicts: BTreeSet<String>,
    pub accepted: BTreeSet<String>,
}
pub fn plan(p: &Project, incoming: Profile) -> Result<Plan> {
    validate(&incoming)?;
    let mut conflicts = BTreeSet::new();
    let mut accepted = BTreeSet::new();
    for (key, remote) in &incoming {
        if let Some(local) = p.personal.get(key) {
            if local == remote || local.ancestors.contains(&remote.id(key)) {
                continue;
            }
            if !remote.ancestors.contains(&local.id(key)) && remote.value != local.value {
                conflicts.insert(key.clone());
                continue;
            }
        }
        accepted.insert(key.clone());
    }
    Ok(Plan {
        base: p.personal.clone(),
        incoming,
        conflicts,
        accepted,
    })
}
impl Plan {
    pub fn apply(&self, p: &mut Project, choices: &BTreeMap<String, bool>) -> Result<()> {
        ensure!(self.base == p.personal, "项目已更改，请重新预览");
        ensure!(
            self.conflicts.iter().all(|key| choices.contains_key(key)),
            "存在未处理的冲突"
        );
        let mut merged = self.base.clone();
        for (key, remote) in &self.incoming {
            if !self.accepted.contains(key) && !self.conflicts.contains(key) {
                continue;
            }
            let mut next = remote.clone();
            if let Some(local) = self.base.get(key)
                && !remote.ancestors.contains(&local.id(key))
            {
                let value = if choices.get(key) == Some(&false) {
                    &local.value
                } else {
                    &remote.value
                };
                next = local.child(key, value.clone());
                next.ancestors.extend(remote.ancestors.iter().cloned());
                next.ancestors.insert(remote.id(key));
            }
            merged.insert(key.clone(), next);
        }
        validate(&merged)?;
        // Never rewrite a work table for an unchanged or stale key. This also
        // preserves table-specific flags if the same word occurs several times.
        let mut words = HashMap::new();
        for key in self.accepted.iter().chain(&self.conflicts) {
            if self.conflicts.contains(key) && choices.get(key) == Some(&false) {
                continue;
            }
            match &merged[key].value {
                Value::Word { deleted, fixed } => {
                    words.insert(key.as_str(), (*deleted, *fixed, false));
                }
                Value::Ranking(Some(rule)) => {
                    p.rankings.insert(key.clone(), rule.clone());
                }
                Value::Ranking(None) => {
                    p.rankings.remove(key);
                }
            }
        }
        if words.is_empty() {
            p.personal = merged;
            return Ok(());
        }
        for t in &mut p.tables {
            for e in &mut t.entries {
                if let Some((deleted, fixed, seen)) =
                    words.get_mut(format!("{}\t{}", e.code, e.word).as_str())
                {
                    e.deleted = *deleted;
                    if t.format == "flypy" {
                        e.fixed = *fixed;
                    }
                    *seen = true;
                }
            }
        }
        let mut next = p.next_id();
        let mut new: Vec<_> = words
            .into_iter()
            .filter(|(_, (_, _, seen))| !*seen)
            .collect();
        new.sort_unstable();
        if !new.is_empty() {
            let index = p
                .tables
                .iter()
                .position(|t| t.format == "flypy" && t.alias == "个人用户")
                .unwrap_or_else(|| {
                    p.tables.push(Table {
                        format: "flypy".into(),
                        alias: "个人用户".into(),
                        category: "主码".into(),
                        relative_path: format!("work/{}.txt", uuid::Uuid::new_v4()),
                        ..Default::default()
                    });
                    p.tables.len() - 1
                });
            for (key, (deleted, fixed, _)) in new {
                let (code, word) = key.split_once('\t').unwrap();
                p.tables[index].entries.push(Entry {
                    id: next,
                    deleted,
                    fixed,
                    ..Entry::new(code, word)
                });
                next += 1;
            }
        }
        p.personal = merged;
        Ok(())
    }
}
