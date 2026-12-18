//! dBASE (.dbf + .dbt memo) writer in the same layout Lotus Organizer 97
//! itself uses for its dBASE export, which is also what it can import:
//!
//! * version byte 0x8B (dBASE IV with memo) or 0x03 without memo fields;
//! * field names are the Chinese column titles in Big5 (as in the CSV);
//! * every text field is `C` 254 wide and dates are stored as text
//!   `YYYY-MM-DD HH:MM:SS`; yes/no flags are `L` fields;
//! * descriptions and notes are `M` memo fields in a dBASE IV .dbt file laid
//!   out exactly like Organizer's: header with the table name, `02 01` at
//!   0x12 and block size 512 at 0x14; each memo is `FF FF 08 00`, length
//!   (text + 8), the text; an empty memo is a single space; the last memo is
//!   not padded to a whole block.

use std::fs;
use std::path::Path;

/// Columns Organizer stores as yes/no (`L`) fields.
const FLAGS: &[&str] = &["機密", "暫訂", "每年重複", "已完成"];
/// CSV-only columns that Organizer's dBASE tables do not have.
const SKIP: &[&str] = &["附件"];
/// Columns stored as memo (`M`) fields.
const MEMOS: &[&str] = &["說明", "註解", "備註", "住家-備註"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Char,
    Logical,
    Memo,
}

fn big5(s: &str) -> Vec<u8> {
    encoding_rs::BIG5.encode(s).0.into_owned()
}

/// Big5 bytes of `s`, cut at a character boundary to at most `max` bytes.
fn big5_cut(s: &str, max: usize) -> Vec<u8> {
    let mut out = vec![];
    for c in s.chars() {
        let b = big5(c.encode_utf8(&mut [0; 4]));
        if out.len() + b.len() > max {
            break;
        }
        out.extend(b);
    }
    out
}

fn one_line(s: &str) -> String {
    s.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

fn kind_of(header: &str) -> (Kind, usize) {
    if FLAGS.contains(&header) {
        (Kind::Logical, 1)
    } else if MEMOS.contains(&header) {
        (Kind::Memo, 10)
    } else {
        (Kind::Char, 254)
    }
}

/// Field name: the column title in Big5, at most 10 bytes, unique.
fn field_name(header: &str, used: &mut Vec<Vec<u8>>) -> Vec<u8> {
    let mut n = big5_cut(header, 10);
    let mut k = 2;
    while used.contains(&n) {
        let suffix = k.to_string();
        n = big5_cut(header, 10 - suffix.len());
        n.extend(suffix.bytes());
        k += 1;
    }
    used.push(n.clone());
    n
}

/// Write `path` (.dbf) and, when a memo column is needed, the matching .dbt.
/// Returns the number of files written.
pub fn write(path: &Path, header: &[&str], rows: &[Vec<String>]) -> std::io::Result<usize> {
    let mut used = vec![];
    let cols: Vec<(Vec<u8>, Kind, usize, usize)> = header
        .iter()
        .enumerate()
        .filter(|(_, h)| !SKIP.contains(h))
        .map(|(i, h)| {
            let (k, len) = kind_of(h);
            (field_name(h, &mut used), k, len, i)
        })
        .collect();
    let has_memo = cols.iter().any(|c| c.1 == Kind::Memo);
    let rec_len: usize = 1 + cols.iter().map(|c| c.2).sum::<usize>();
    let header_len = 32 + 32 * cols.len() + 1;
    let now = today();
    let mut out = Vec::with_capacity(header_len + rec_len * rows.len() + 1);
    out.push(if has_memo { 0x8B } else { 0x03 });
    out.extend([now.0, now.1, now.2]);
    out.extend((rows.len() as u32).to_le_bytes());
    out.extend((header_len as u16).to_le_bytes());
    out.extend((rec_len as u16).to_le_bytes());
    out.extend([0u8; 20]);
    for (name, kind, len, _) in &cols {
        let mut n = [0u8; 11];
        n[..name.len()].copy_from_slice(name);
        out.extend(n);
        out.push(match kind {
            Kind::Char => b'C',
            Kind::Logical => b'L',
            Kind::Memo => b'M',
        });
        out.extend([0u8; 4]);
        out.push(*len as u8);
        out.push(0);
        out.extend([0u8; 14]);
    }
    out.push(0x0D);

    // dBASE IV memo file: block 0 = header, memos from block 1.
    const BLOCK: usize = 512;
    let mut dbt: Vec<u8> = vec![0; BLOCK];
    for r in rows {
        out.push(b' ');
        for (_, kind, len, i) in &cols {
            let v = r.get(*i).map(|s| s.as_str()).unwrap_or("");
            let mut field: Vec<u8> = match kind {
                Kind::Logical => vec![if v.trim() == "1" { b'T' } else { b'F' }],
                Kind::Memo => {
                    // Organizer writes a memo block for every record, even an empty one.
                    {
                        let block = dbt.len().div_ceil(BLOCK);
                        let v = if v.is_empty() { " " } else { v };
                        let text = big5(&v.replace("\r\n", "\n").replace('\n', "\r\n"));
                        dbt.resize(dbt.len().div_ceil(BLOCK) * BLOCK, 0);
                        dbt.extend([0xFF, 0xFF, 0x08, 0x00]);
                        dbt.extend(((text.len() + 8) as u32).to_le_bytes());
                        dbt.extend(text);
                        format!("{block:>10}").into_bytes()
                    }
                }
                Kind::Char => big5_cut(&one_line(v), *len),
            };
            field.resize(*len, b' ');
            out.extend(field);
        }
    }
    out.push(0x1A);
    fs::write(path, out)?;
    if has_memo {
        let next = dbt.len().div_ceil(BLOCK) as u32;
        dbt[..4].copy_from_slice(&next.to_le_bytes());
        let stem: Vec<u8> = path.file_stem().map(|s| s.to_string_lossy().bytes().filter(|b| b.is_ascii()).take(8).collect()).unwrap_or_default();
        dbt[8..8 + stem.len()].copy_from_slice(&stem);
        dbt[0x12..0x14].copy_from_slice(&[0x02, 0x01]);
        dbt[0x14..0x16].copy_from_slice(&(BLOCK as u16).to_le_bytes());
        fs::write(path.with_extension("DBT"), dbt)?;
        return Ok(2);
    }
    Ok(1)
}

/// (years since 1900, month, day) of today, from the system clock (UTC).
fn today() -> (u8, u8, u8) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (y, m, d) = super::export::civil_from_days_pub((secs / 86400) as i64);
    ((y - 1900).clamp(0, 255) as u8, m as u8, d as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_layout_as_organizer() {
        let dir = std::env::temp_dir().join("or3export_dbf_test");
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("T.DBF");
        let header = ["機密", "分類", "開始日、時", "結束日、時", "說明", "費用代碼", "客戶代碼", "暫訂"];
        let rows = vec![
            vec!["0".into(), "".into(), "2020-02-10 13:30:00".into(), "2020-02-10 15:30:00".into(), "會議".into(), "".into(), "".into(), "0".into()],
            vec!["1".into(), "".into(), "2020-02-15 00:00:00".into(), "2020-02-15 23:55:00".into(), "長".repeat(400), "".into(), "".into(), "1".into()],
        ];
        assert_eq!(write(&p, &header, &rows).unwrap(), 2);
        let b = fs::read(&p).unwrap();
        assert_eq!(b[0], 0x8B);
        let hl = u16::from_le_bytes([b[8], b[9]]) as usize;
        let rl = u16::from_le_bytes([b[10], b[11]]) as usize;
        // Same header and record length as Organizer 97's own calendar export.
        assert_eq!((hl, rl), (289, 1283));
        assert_eq!(&b[32..40], &big5("機密")[..].iter().chain(&[0u8; 4]).cloned().collect::<Vec<u8>>()[..]);
        assert_eq!(&b[64 + 32..64 + 42], &big5("開始日、時")[..]);
        let rec = &b[hl..hl + rl];
        assert_eq!(rec[1], b'F');
        assert_eq!(&rec[256..275], b"2020-02-10 13:30:00");
        assert_eq!(&rec[764..774], b"         1");
        let rec2 = &b[hl + rl..hl + 2 * rl];
        assert_eq!(&rec2[764..774], b"         2");
        let dbt = fs::read(p.with_extension("DBT")).unwrap();
        assert_eq!(&dbt[512..516], &[0xFF, 0xFF, 0x08, 0x00]);
        assert_eq!(u32::from_le_bytes(dbt[516..520].try_into().unwrap()), 8 + 4);
        assert_eq!(&dbt[520..524], &big5("會議")[..]);
        assert_eq!(u32::from_le_bytes(dbt[0..4].try_into().unwrap()), 4);
        assert_eq!(&dbt[0x12..0x16], &[0x02, 0x01, 0x00, 0x02]);
        assert_eq!(*b.last().unwrap(), 0x1A);
    }
}
