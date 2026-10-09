use crate::model::Entry;
use std::collections::HashMap;
pub fn reverse(entries: &[Entry], word: &str) -> Vec<String> {
    let mut out: Vec<_> = entries
        .iter()
        .filter(|e| !e.deleted && e.word == word)
        .map(|e| e.code.clone())
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.len()));
    out.dedup();
    out
}
pub fn char_codes(entries: &[Entry]) -> HashMap<char, String> {
    let mut map: HashMap<char, String> = HashMap::new();
    for e in entries {
        let mut chars = e.word.chars();
        let Some(ch) = chars.next() else {
            continue;
        };
        if e.deleted || chars.next().is_some() || e.code.len() < 2 || !e.code.is_ascii() {
            continue;
        }
        if map.get(&ch).is_none_or(|c| c.len() < e.code.len()) {
            map.insert(ch, e.code.clone());
        }
    }
    map
}
pub fn combine(map: &HashMap<char, String>, word: &str, scheme: &str) -> Option<String> {
    let chars: Vec<_> = word.chars().collect();
    if chars.len() < 2 {
        return None;
    }
    let a = map.get(&chars[0])?;
    let b = map.get(&chars[1])?;
    if chars.len() == 2 {
        return Some(format!("{}{}", a.get(..2)?, b.get(..2)?));
    }
    let c = map.get(&chars[2])?;
    if chars.len() == 3 {
        return Some(match scheme {
            "zhengma" => format!("{}{}{}", a.get(..1)?, b.get(..2)?, c.get(..1)?),
            "bxm" => format!("{}{}{}", a.get(..2)?, b.get(..1)?, c.get(..1)?),
            _ => format!("{}{}{}", a.get(..1)?, b.get(..1)?, c.get(..2)?),
        });
    }
    let last = map.get(
        &chars[if scheme == "zhengma" {
            3
        } else {
            chars.len() - 1
        }],
    )?;
    Some(format!(
        "{}{}{}{}",
        a.get(..1)?,
        b.get(..1)?,
        c.get(..1)?,
        last.get(..1)?
    ))
}
pub fn fill_empty(entries: &mut Vec<Entry>, words: &[String], scheme: &str) -> usize {
    let map = char_codes(entries);
    let mut occupied: std::collections::HashSet<_> = entries
        .iter()
        .filter(|e| !e.deleted)
        .map(|e| e.code.clone())
        .collect();
    let mut id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
    let mut added = 0;
    for word in words {
        if let Some(c) = combine(&map, word, scheme)
            && occupied.insert(c.clone())
        {
            let mut e = Entry::new(&c, word);
            e.id = id;
            id += 1;
            entries.push(e);
            added += 1;
        }
    }
    added
}
