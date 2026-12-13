//! Separate Microsoft Wubi user phrases. Matches the layout emitted by
//! lib/wubi/phrase.aardio. This module never reads or writes a system path.
use crate::{direct, formats, model::Entry};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Phrase {
    pub code: String,
    pub word: String,
    pub position: u8,
}

#[derive(Default)]
pub struct Existing {
    pub rows: Vec<Phrase>,
    pub deleted: usize,
}

const HEADER: usize = 64;
const RECORD: usize = 16;
const MAGIC: u32 = 0x00600002;
pub const SIGNATURE: &[u8; 8] = b"mschxudp";

fn validate(row: &Phrase) -> Result<()> {
    ensure!(
        !row.code.is_empty()
            && row.code.bytes().all(|c| c.is_ascii_lowercase())
            && row.code.len() < (u16::MAX as usize - RECORD) / 2,
        "短语编码必须为小写字母且能写入记录头"
    );
    ensure!(
        row.position != 0,
        "{} 的短语名次必须在 1–255 之间",
        row.code
    );
    ensure!(
        !row.word.is_empty() && !row.word.contains('\0'),
        "{} 的短语为空或含 NUL",
        row.code
    );
    ensure!(
        !direct::is_macro(&row.word),
        "{} 含小鹤宏，无法作为微软短语",
        row.code
    );
    Ok(())
}

fn read_string(bytes: &[u8]) -> Result<String> {
    ensure!(
        bytes.len() >= 4 && bytes.len().is_multiple_of(2) && bytes.ends_with(&[0, 0]),
        "短语字符串长度或终止符无效"
    );
    let units = bytes[..bytes.len() - 2]
        .chunks_exact(2)
        .map(|w| u16::from_le_bytes([w[0], w[1]]))
        .collect::<Vec<_>>();
    Ok(String::from_utf16(&units)?)
}

/// Read the known v1 header used for both target filenames in the old writer.
/// Validate the entire offset table against file bounds before allocating rows.
pub fn read(b: &[u8]) -> Result<Existing> {
    ensure!(
        b.len() >= HEADER && b.starts_with(SIGNATURE),
        "缺少 mschxudp 短语文件头"
    );
    let field = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    ensure!(
        field(8) == MAGIC && field(12) == 1 && field(16) == HEADER as u32,
        "不支持该短语版本或索引布局"
    );
    let count = field(28) as usize;
    let start = field(20) as usize;
    ensure!(
        count <= (b.len() - HEADER) / 4
            && start == HEADER + 4 * count
            && field(24) as usize == b.len(),
        "短语索引或文件大小错误"
    );
    let size = b.len() - start;
    let offset = |i: usize| {
        if i == count {
            size
        } else {
            field(HEADER + 4 * i) as usize
        }
    };
    ensure!(offset(0) == 0, "短语首项偏移无效");
    let mut result = Existing::default();
    for i in 0..count {
        let (a, z) = (offset(i), offset(i + 1));
        ensure!(
            a < z && z <= size && z - a >= RECORD,
            "短语第 {} 项越界",
            i + 1
        );
        let record = &b[start + a..start + z];
        ensure!(record[..4] == [16, 0, 16, 0], "短语记录头不支持");
        let split = u16::from_le_bytes([record[4], record[5]]) as usize;
        ensure!((RECORD..record.len()).contains(&split), "短语正文偏移错误");
        if record[9] != 0 {
            result.deleted += 1;
            continue;
        }
        let row = Phrase {
            code: read_string(&record[RECORD..split])?,
            word: read_string(&record[split..])?,
            position: record[6],
        };
        validate(&row).with_context(|| format!("短语第 {} 项错误", i + 1))?;
        result.rows.push(row);
    }
    Ok(result)
}

pub fn write(rows: &[Phrase]) -> Result<Vec<u8>> {
    let start = HEADER
        .checked_add(rows.len().checked_mul(4).context("短语过多")?)
        .context("短语过多")?;
    let mut out = Vec::new();
    out.extend(SIGNATURE);
    let now = u32::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())?;
    for field in [
        MAGIC,
        1,
        HEADER as u32,
        u32::try_from(start)?,
        0,
        u32::try_from(rows.len())?,
        now,
    ] {
        out.extend(field.to_le_bytes());
    }
    out.resize(start, 0);
    for (i, row) in rows.iter().enumerate() {
        validate(row)?;
        let offset = u32::try_from(out.len() - start)?;
        let index = HEADER + i * 4;
        out[index..index + 4].copy_from_slice(&offset.to_le_bytes());
        let split = u16::try_from(RECORD + (row.code.len() + 1) * 2)?;
        out.extend([16, 0, 16, 0]);
        out.extend(split.to_le_bytes());
        out.extend([row.position, 6, 0, 0, 0, 0, 0, 0, 0, 0]);
        for s in [&row.code, &row.word] {
            for unit in s.encode_utf16().chain([0]) {
                out.extend(unit.to_le_bytes());
            }
        }
    }
    let len = u32::try_from(out.len())?;
    out[24..28].copy_from_slice(&len.to_le_bytes());
    ensure!(read(&out)?.rows == rows, "短语回读结果不一致");
    Ok(out)
}

pub fn read_input(bytes: &[u8]) -> Result<Existing> {
    if bytes.starts_with(SIGNATURE) {
        return read(bytes);
    }
    ensure!(
        !bytes.starts_with(b"imscwubi"),
        "这是普通主词库，请选择 mschxudp 短语库或短语文本"
    );
    Ok(Existing {
        rows: parse_text(&formats::decode(bytes)?)?,
        deleted: 0,
    })
}

pub fn to_text(rows: &[Phrase]) -> Result<String> {
    use std::fmt::Write;
    let mut result = String::new();
    for row in rows {
        validate(row)?;
        let word = formats::escape(&row.word);
        ensure!(
            formats::unescape(&word) == row.word,
            "{} 含有与旧版空白转义冲突的字面量，无法无损导出短语文本",
            row.code
        );
        write!(result, "{}={},{}\r\n", row.code, row.position, word)?;
    }
    Ok(result)
}

// Old WubiLex accepts code=position,text, code,position=text, code=text,
// and whitespace-separated code/text[/position]. Explicit position makes
// a literal "$[...]" or a numeric suffix unambiguous.
fn fields(line: &str) -> Result<(&str, Option<u8>, &str)> {
    let end = line
        .find(|c: char| !c.is_ascii_lowercase())
        .context("缺少短语正文")?;
    let code = &line[..end];
    ensure!(!code.is_empty(), "缺少小写字母编码");
    let tail = line[end..].trim_start();
    if let Some(value) = tail.strip_prefix('=') {
        let value = value.trim_start();
        if let Some((n, text)) = value.split_once(',')
            && !n.trim().is_empty()
            && n.trim().bytes().all(|x| x.is_ascii_digit())
        {
            return Ok((code, Some(n.trim().parse()?), text.trim_start()));
        }
        return Ok((code, None, value));
    }
    if let Some(value) = tail.strip_prefix(',') {
        let (n, text) = value.split_once('=').context("短语名次后缺少等号")?;
        return Ok((
            code,
            Some(n.trim().parse()?),
            text.strip_prefix('#').unwrap_or(text),
        ));
    }
    ensure!(
        line[end..].starts_with(char::is_whitespace),
        "编码后需要分隔符"
    );
    if let Some((text, n)) = tail.rsplit_once(char::is_whitespace)
        && !n.is_empty()
        && n.bytes().all(|x| x.is_ascii_digit())
    {
        return Ok((code, Some(n.parse()?), text.trim_end()));
    }
    Ok((code, None, tail))
}

// Only the code,position= variant uses the legacy $name date variables.
// Token boundaries keep unknown variables and literal suffixes intact.
fn dates(text: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split('$');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let end = part
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(part.len());
        let mapped = match &part[..end] {
            "year" => "%yyyy%",
            "year_yy" => "%yy%",
            "month_mm" => "%MM%",
            "month" => "%M%",
            "day" | "day_dd" => "%dd%",
            "fullhour" => "%HH%",
            "minute" => "%mm%",
            "second" => "%ss%",
            _ => {
                out.push('$');
                out.push_str(part);
                continue;
            }
        };
        out.push_str(mapped);
        out.push_str(&part[end..]);
    }
    out
}

pub fn parse_text(text: &str) -> Result<Vec<Phrase>> {
    let mut rows = Vec::new();
    let mut last = HashMap::new();
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .peekable();
    let mut comment = false;
    while let Some((line_no, line)) = lines.next() {
        let line = line.trim();
        if comment || line.starts_with("/*") {
            if let Some((_, rest)) = line.split_once("*/") {
                ensure!(
                    rest.trim().is_empty(),
                    "短语文本第 {} 行的注释后有内容，请单独换行",
                    line_no + 1
                );
                comment = false;
            } else {
                comment = true;
            }
            continue;
        }
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let mut parse = || -> Result<()> {
            let (code, pos, value) = fields(line)?;
            let mapped;
            let value = if line[code.len()..].trim_start().starts_with(',') {
                mapped = dates(value);
                &mapped
            } else {
                value
            };
            let mut push = |word: &str, position: Option<u8>| -> Result<()> {
                let position = match position {
                    Some(n) => n,
                    None => last
                        .get(code)
                        .copied()
                        .unwrap_or(0u8)
                        .checked_add(1)
                        .context("同码短语超过 255 条")?,
                };
                let p = Phrase {
                    code: code.to_owned(),
                    word: formats::unescape(word),
                    position,
                };
                validate(&p)?;
                last.insert(code, position);
                rows.push(p);
                Ok(())
            };
            if value.is_empty() {
                let mut parts = vec![];
                while let Some((_, next)) = lines.peek() {
                    let s = next.trim();
                    if s.starts_with("/*") || s.starts_with("//") || fields(s).is_ok() {
                        break;
                    }
                    parts.push(*next);
                    lines.next();
                }
                return push(&parts.join("\n"), pos);
            }
            if pos.is_none() && value.starts_with("$[") {
                let array = value[2..].strip_suffix(']').context("数组缺少右括号")?;
                ensure!(
                    !array.trim().is_empty() && !array.contains('\t'),
                    "数组不能为空，请用空格分隔"
                );
                if array.contains(' ') {
                    for word in array.split_ascii_whitespace() {
                        push(word, None)?;
                    }
                } else {
                    for c in array.chars() {
                        push(&c.to_string(), None)?;
                    }
                }
            } else {
                push(value, pos)?;
            }
            Ok(())
        };
        parse().with_context(|| format!("短语文本第 {} 行错误", line_no + 1))?;
    }
    ensure!(!comment, "短语文本注释没有结束");
    Ok(rows)
}

/// Use exactly the same compatibility boundary for a workspace export and
/// the main-lex installation guard. Evaluate after applying user rankings.
pub fn needs_phrase<'a>(code: &str, words: impl Iterator<Item = &'a str>) -> bool {
    if code.contains('z') {
        return true;
    }
    if code.len() != 4 || !code.bytes().all(|b| b == code.as_bytes()[0]) {
        return false;
    }
    let (mut common, mut rare, mut has_word, mut count) = (0, 0, false, 0);
    for word in words {
        count += 1;
        if word.chars().count() != 1 {
            has_word = true;
            continue;
        }
        let (bytes, _, errors) = encoding_rs::GBK.encode(word);
        if !errors
            && (word.is_ascii()
                || (bytes.len() == 2
                    && (0xa1..=0xf7).contains(&bytes[0])
                    && (0xa1..=0xfe).contains(&bytes[1])))
        {
            common += 1;
        } else if has_word {
            rare += 1;
        }
    }
    (common > 0 && common + rare > 4 && count >= 9) || (common == 0 && rare > 0)
}

pub fn codes(entries: &[Entry]) -> HashSet<String> {
    let mut groups = HashMap::<&str, Vec<&str>>::new();
    for e in entries.iter().filter(|e| !e.deleted) {
        groups.entry(&e.code).or_default().push(&e.word);
    }
    groups
        .into_iter()
        .filter_map(|(code, words)| needs_phrase(code, words.into_iter()).then(|| code.to_owned()))
        .collect()
}

#[derive(Default, Serialize)]
pub struct Report {
    pub main: usize,
    pub phrases: usize,
    pub incompatible: usize,
    pub existing_deleted: usize,
    pub suppressed: usize,
    pub duplicate_existing: usize,
    pub collisions: std::collections::BTreeSet<String>,
}

pub struct Split {
    pub main: Vec<Entry>,
    pub phrases: Vec<Phrase>,
    pub excluded: Vec<Entry>,
    pub report: Report,
    pub source: Option<std::path::PathBuf>,
    project_positions: HashMap<String, u8>,
}
impl Split {
    pub fn is_project_phrase(&self, row: &Phrase) -> bool {
        self.project_positions
            .get(&row.code)
            .is_some_and(|last| row.position <= *last)
    }
}

/// Inputs from ranking::build are in stable code order. Move entire groups,
/// append existing phrases by position only on collisions, leave unrelated
/// phrase positions (including gaps) untouched.
pub(crate) fn split(output: crate::ranking::Output, mut existing: Existing) -> Result<Split> {
    let mut report = Report {
        existing_deleted: existing.deleted,
        incompatible: output.excluded.len(),
        ..Default::default()
    };
    let mut main = Vec::new();
    let mut phrases = Vec::new();
    let mut matched = HashMap::<String, HashSet<String>>::new();
    let occupied: HashSet<_> = existing.rows.iter().map(|r| r.code.as_str()).collect();
    let mut counts = HashMap::new();
    let next = |code: &str, counts: &mut HashMap<String, u8>| -> Result<u8> {
        let n = counts.entry(code.to_owned()).or_default();
        *n = n
            .checked_add(1)
            .with_context(|| format!("{code} 的短语超过 255 个，请调整后重试"))?;
        Ok(*n)
    };
    for group in output.entries.chunk_by(|a, b| a.code == b.code) {
        let code = &group[0].code;
        if occupied.contains(code.as_str()) {
            report.collisions.insert(code.clone());
            matched.insert(code.clone(), group.iter().map(|e| e.word.clone()).collect());
        } else if !needs_phrase(code, group.iter().map(|e| e.word.as_str())) {
            main.extend_from_slice(group);
            continue;
        }
        for e in group {
            phrases.push(Phrase {
                code: code.clone(),
                word: e.word.clone(),
                position: next(code, &mut counts)?,
            });
        }
    }
    let project_positions = counts.clone();
    existing.rows.sort_by_key(|p| p.position);
    for mut row in existing.rows {
        validate(&row)?;
        if let Some(words) = matched.get(&row.code) {
            if words.contains(&row.word) {
                report.duplicate_existing += 1;
                continue;
            }
            row.position = next(&row.code, &mut counts)?;
        }
        phrases.push(row);
    }
    phrases.sort_by(|a, b| a.code.cmp(&b.code).then(a.position.cmp(&b.position)));
    ensure!(
        !main.is_empty() || !phrases.is_empty(),
        "没有可导出的候选或短语"
    );
    report.main = main.len();
    report.phrases = phrases.len();
    Ok(Split {
        main,
        phrases,
        excluded: output.excluded,
        report,
        source: None,
        project_positions,
    })
}
