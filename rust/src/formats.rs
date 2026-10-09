use crate::{
    flypy, lex,
    model::{Entry, Table},
};
use anyhow::{Result, bail, ensure};
use std::io::Cursor;

pub fn decode(b: &[u8]) -> Result<String> {
    if b.starts_with(&[0xff, 0xfe]) || b.starts_with(&[0xfe, 0xff]) {
        ensure!((b.len() - 2).is_multiple_of(2), "UTF-16 文件被截断");
        let little = b[0] == 0xff;
        let u: Vec<_> = b[2..]
            .chunks_exact(2)
            .map(|x| {
                if little {
                    u16::from_le_bytes([x[0], x[1]])
                } else {
                    u16::from_be_bytes([x[0], x[1]])
                }
            })
            .collect();
        return Ok(String::from_utf16(&u)?);
    }
    Ok(std::str::from_utf8(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b))?.into())
}
pub fn decode_gbk(b: &[u8]) -> Result<String> {
    let (s, _, bad) = encoding_rs::GBK.decode(b);
    ensure!(!bad, "GBK 解码失败");
    Ok(s.into_owned())
}
pub fn escape(s: &str) -> String {
    s.replace(' ', "%20")
        .replace('\t', "%09")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}
pub fn unescape(s: &str) -> String {
    s.replace("%20", " ")
        .replace("%09", "\t")
        .replace("%0D", "\r")
        .replace("%0A", "\n")
}
fn code(s: &str) -> bool {
    lex::valid_code(s)
}
pub fn parse_text(s: &str) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    let mut yaml = false;
    let mut descending = Vec::new();
    for (ln, l) in s.lines().enumerate() {
        let l = l.trim();
        if l == "---" {
            yaml = true;
            continue;
        }
        if yaml && l == "..." {
            yaml = false;
            continue;
        }
        if yaml
            || l.is_empty()
            || l.starts_with(['#', ';'])
            || l.starts_with("//")
            || l.starts_with('[')
        {
            continue;
        }
        let pieces: Vec<_> = l.split_whitespace().collect();
        if let Some((c, tail)) = l.split_once('=')
            && let Some((w, word)) = tail.split_once(',')
            && code(c.trim())
        {
            let mut e = Entry::new(c.trim(), &unescape(word.trim()));
            e.weight = Some(w.trim().parse()?);
            out.push(e);
            continue;
        }
        ensure!(pieces.len() >= 2, "无法识别第 {} 行", ln + 1);
        if code(pieces[0]) {
            if pieces.len() == 3 && pieces[2].parse::<u16>().is_ok() {
                let mut e = Entry::new(pieces[0], &unescape(pieces[1]));
                e.weight = Some(pieces[2].parse()?);
                out.push(e);
            } else {
                for word in &pieces[1..] {
                    out.push(Entry::new(pieces[0], &unescape(word)));
                }
            }
        } else if pieces.len() >= 3 && code(pieces[1]) && pieces[2].parse::<u16>().is_ok() {
            let mut e = Entry::new(pieces[1], &unescape(pieces[0]));
            e.weight = Some(u16::MAX - pieces[2].parse::<u16>()?);
            descending.push(out.len());
            out.push(e);
        } else {
            for c in &pieces[1..] {
                ensure!(code(c), "第 {} 行编码无效", ln + 1);
                out.push(Entry::new(c, &unescape(pieces[0])));
            }
        }
    }
    if let Some(min) = descending.iter().filter_map(|&i| out[i].weight).min()
        && min > 5000
    {
        for i in descending {
            out[i].weight = Some(out[i].weight.unwrap() - min + 5000);
        }
    }
    for (i, e) in out.iter_mut().enumerate() {
        e.id = i as u64 + 1;
    }
    Ok(out)
}
fn parse_rows(rows: Vec<Vec<String>>) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    for row in rows {
        ensure!(
            row.len() >= 2 && code(&row[0]),
            "CSV/JSON 行必须是 [编码, 词条, ...]"
        );
        for word in &row[1..] {
            out.push(Entry::new(&row[0], word));
        }
    }
    Ok(out)
}
pub fn read(bytes: &[u8], name: &str) -> Result<Table> {
    read_encoded(bytes, name, false)
}
pub fn read_encoded(bytes: &[u8], name: &str, gbk: bool) -> Result<Table> {
    let lower = name.to_lowercase();
    if lower.ends_with(".lzma") {
        let mut unpacked = Vec::new();
        lzma_rs::lzma_decompress(&mut Cursor::new(bytes), &mut unpacked)?;
        return read_encoded(&unpacked, &name[..name.len() - 5], gbk);
    }
    let mut t = Table {
        alias: name.rsplit(['/', '\\']).next().unwrap_or(name).into(),
        category: "微软五笔导入".into(),
        format: "lex".into(),
        ..Table::default()
    };
    if bytes.starts_with(b"imscwubi") {
        t.entries = lex::read(bytes)?;
        return Ok(t);
    }
    let text = if gbk
        && !bytes.starts_with(&[0xef, 0xbb, 0xbf])
        && !bytes.starts_with(&[0xff, 0xfe])
        && !bytes.starts_with(&[0xfe, 0xff])
    {
        decode_gbk(bytes)?
    } else {
        decode(bytes)?
    };
    if text.starts_with("---config@") {
        return flypy::parse(&text, name);
    }
    t.entries = if lower.ends_with(".json") {
        parse_rows(serde_json::from_str(&text)?)?
    } else if lower.ends_with(".csv") {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(text.as_bytes());
        let rows = reader
            .records()
            .map(|r| Ok(r?.iter().map(String::from).collect::<Vec<_>>()))
            .collect::<Result<Vec<_>>>()?;
        parse_rows(rows)?
    } else {
        parse_text(&text)?
    };
    for (i, e) in t.entries.iter_mut().enumerate() {
        e.id = i as u64 + 1;
    }
    Ok(t)
}
pub fn write(table: &Table, format: &str) -> Result<Vec<u8>> {
    match format {
        "project" => Ok(serde_json::to_vec_pretty(&crate::model::Project {
            version: 1,
            tables: vec![table.clone()],
            ..Default::default()
        })?),
        "flypy" => {
            ensure!(
                table.entries.iter().all(|e| e.weight.is_none()),
                "小鹤文本不能表达微软 lex 权重；请使用 lex、码前词后或项目 JSON"
            );
            flypy::write(table)
        }
        "lex" => lex::write(&table.entries),
        "lzma" => {
            let mut out = Vec::new();
            lzma_rs::lzma_compress(&mut Cursor::new(lex::write(&table.entries)?), &mut out)?;
            Ok(out)
        }
        "json" | "csv" => {
            ensure!(
                table.entries.iter().all(|e| code(&e.code)),
                "旧版 CSV/JSON 仅接受微软五笔编码；完整小鹤长码请使用小鹤文本或项目 JSON"
            );
            // Legacy CSV/JSON is code followed by candidate strings, and cannot represent weights/markers.
            ensure!(
                table
                    .entries
                    .iter()
                    .all(|e| !e.fixed && !e.deleted && e.weight.is_none()),
                "旧版 CSV/JSON 无权重和标记字段；请使用 .lex 或项目 JSON 保留这些字段"
            );
            let mut rows: Vec<Vec<String>> = vec![];
            let mut indexes = std::collections::HashMap::new();
            for e in &table.entries {
                let index = *indexes.entry(&e.code).or_insert_with(|| {
                    rows.push(vec![e.code.clone()]);
                    rows.len() - 1
                });
                rows[index].push(e.word.clone());
            }
            if format == "json" {
                Ok(serde_json::to_vec_pretty(&rows)?)
            } else {
                let mut writer = csv::WriterBuilder::new()
                    .has_headers(false)
                    .flexible(true)
                    .from_writer(vec![]);
                for row in rows {
                    writer.write_record(row)?;
                }
                Ok(writer.into_inner()?)
            }
        }
        "text" | "reverse" => {
            ensure!(
                table.entries.iter().all(|e| code(&e.code)),
                "此文本格式仅接受微软五笔编码；长码/快符请导出小鹤文本或项目 JSON"
            );
            ensure!(
                table
                    .entries
                    .iter()
                    .all(|e| unescape(&escape(&e.word)) == e.word),
                "词条含与旧版百分号转义冲突的文字；请使用 lex 或项目 JSON 保留原词"
            );
            ensure!(
                format != "reverse" || table.entries.iter().all(|e| !code(&e.word)),
                "词前码后中词条与编码有歧义；请选择码前词后、lex 或项目 JSON"
            );
            ensure!(
                table.entries.iter().all(|e| !e.fixed && !e.deleted),
                "此格式不能表达小鹤标记"
            );
            let text: String = table
                .entries
                .iter()
                .map(|e| {
                    let body = if format == "reverse" {
                        format!("{}\t{}", escape(&e.word), e.code)
                    } else {
                        format!("{}\t{}", e.code, escape(&e.word))
                    };
                    match e.weight {
                        Some(w) if format == "text" => format!("{body}\t{w}\r\n"),
                        Some(_) => body + "\r\n",
                        None => body + "\r\n",
                    }
                })
                .collect();
            ensure!(
                format != "reverse" || table.entries.iter().all(|e| e.weight.is_none()),
                "词前码后格式无法无损表达此权重；选择码前词后"
            );
            let mut b = vec![0xff, 0xfe];
            for c in text.encode_utf16() {
                b.extend(c.to_le_bytes());
            }
            Ok(b)
        }
        _ => bail!("不支持的格式：{format}"),
    }
}
