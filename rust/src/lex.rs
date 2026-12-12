//! Microsoft imscwubi format from lib/wubi/lexFile.aardio; stable code groups.
use crate::model::Entry;
use anyhow::{Result, bail, ensure};
const TABLE: usize = 0xa8;
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn utf16(b: &[u8]) -> Result<String> {
    ensure!(b.len().is_multiple_of(2), "UTF-16 字节长度错误");
    Ok(String::from_utf16(
        &b.chunks_exact(2)
            .map(|x| u16::from_le_bytes([x[0], x[1]]))
            .collect::<Vec<_>>(),
    )?)
}
pub fn valid_code(code: &str) -> bool {
    (1..=4).contains(&code.len()) && code.bytes().all(|x| x.is_ascii_lowercase())
}
pub fn read(b: &[u8]) -> Result<Vec<Entry>> {
    ensure!(
        b.len() >= TABLE && &b[..8] == b"imscwubi",
        "不是微软五笔 .lex"
    );
    ensure!(u16_at(b, 8) == 1 && u16_at(b, 10) == 1, "不支持此 lex 版本");
    ensure!(
        u32_at(b, 12) == 0x40 && u32_at(b, 16) == TABLE as u32,
        "不支持此 lex 索引布局"
    );
    ensure!(u32_at(b, 20) as usize == b.len(), "lex 文件长度与头部不符");
    for i in 0..26 {
        ensure!(
            u32_at(b, 0x40 + i * 4) as usize <= b.len() - TABLE,
            "lex 索引越界"
        );
    }
    let mut records = Vec::new();
    let mut pos = TABLE;
    while pos < b.len() {
        ensure!(b.len() - pos >= 16, "lex 记录头截断：{pos}");
        let len = u16_at(b, pos) as usize;
        let n = u16_at(b, pos + 4) as usize;
        ensure!(
            len >= 16 && len.is_multiple_of(2) && len <= b.len() - pos && (1..=4).contains(&n),
            "lex 记录损坏：{pos}"
        );
        ensure!(
            b[pos + len - 2..pos + len] == [0, 0],
            "lex 记录缺少终止符：{pos}"
        );
        let code = utf16(&b[pos + 6..pos + 6 + n * 2])?;
        ensure!(valid_code(&code), "lex 编码无效：{code}");
        let word = utf16(&b[pos + 14..pos + len - 2])?;
        ensure!(!word.is_empty() && !word.contains('\0'), "lex 词条无效");
        records.push(Entry {
            id: records.len() as u64 + 1,
            weight: Some(u16_at(b, pos + 2)),
            ..Entry::new(&code, &word)
        });
        pos += len;
    }
    Ok(records)
}
fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend(v.to_le_bytes());
}
fn set32(out: &mut [u8], i: usize, v: u32) {
    out[i..i + 4].copy_from_slice(&v.to_le_bytes());
}
pub(crate) fn next_weight(previous: u16, value: Option<u16>) -> Result<u16> {
    match value {
        Some(w) => Ok(w),
        None => previous
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("候选权重超过 u16")),
    }
}
pub fn write(entries: &[Entry]) -> Result<Vec<u8>> {
    let mut out = vec![0; TABLE];
    out[..8].copy_from_slice(b"imscwubi");
    out[8..12].copy_from_slice(&[1, 0, 1, 0]);
    set32(&mut out, 12, 0x40);
    set32(&mut out, 16, TABLE as u32);
    set32(&mut out, 24, 0x78563412);
    let mut ordered: Vec<_> = entries.iter().filter(|e| !e.deleted).collect();
    ordered.sort_by(|a, b| a.code.cmp(&b.code)); // stable: preserve duplicates and physical candidate order
    let mut letter = b'a';
    let mut prev_code = String::new();
    let mut weight = 0u16;
    for entry in &ordered {
        ensure!(
            valid_code(&entry.code),
            "微软五笔编码必须是 1-4 位小写字母：{}",
            entry.code
        );
        ensure!(
            !entry.word.is_empty() && !entry.word.contains('\0'),
            "无效词条"
        );
        while letter <= entry.code.as_bytes()[0] {
            let offset = u32::try_from(out.len() - TABLE)?;
            set32(&mut out, 0x40 + (letter - b'a') as usize * 4, offset);
            letter += 1;
        }
        if prev_code != entry.code {
            weight = 0;
            prev_code = entry.code.clone();
        }
        weight = next_weight(weight, entry.weight)?;
        let word: Vec<u16> = entry.word.encode_utf16().collect();
        let length = 16usize + word.len() * 2;
        if length > u16::MAX as usize {
            bail!("词条过长");
        }
        put16(&mut out, length as u16);
        put16(&mut out, weight);
        put16(&mut out, entry.code.len() as u16);
        let mut code: Vec<u16> = entry.code.encode_utf16().collect();
        code.resize(4, 0);
        for c in code {
            put16(&mut out, c);
        }
        for c in word {
            put16(&mut out, c);
        }
        put16(&mut out, 0);
    }
    while letter <= b'z' {
        let offset = u32::try_from(out.len() - TABLE)?;
        set32(&mut out, 0x40 + (letter - b'a') as usize * 4, offset);
        letter += 1;
    }
    let len = u32::try_from(out.len())?;
    set32(&mut out, 20, len);
    let decoded = read(&out)?;
    ensure!(
        decoded.len() == ordered.len()
            && decoded
                .iter()
                .zip(ordered)
                .all(|(actual, expected)| actual.code == expected.code
                    && actual.word == expected.word
                    && expected.weight.is_none_or(|w| actual.weight == Some(w))),
        "lex 回读候选顺序或权重不一致"
    );
    Ok(out)
}
