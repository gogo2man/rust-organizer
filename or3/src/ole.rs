//! Embedded OLE objects found in notepad pages (`\objdata` in RTF).

use std::io::{Cursor, Read};

pub struct Extracted {
    pub ext: String,
    pub data: Vec<u8>,
    /// Plain text of the object when it is a Word document.
    pub text: Option<String>,
}

fn rd_u32(b: &[u8], p: &mut usize) -> Option<u32> {
    let v = b.get(*p..*p + 4)?;
    *p += 4;
    Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

/// Parses an OLE1 `EmbeddedObject` record and returns (class name, native data).
pub fn ole1_native(b: &[u8]) -> Option<(String, &[u8])> {
    let mut p = 0usize;
    let _version = rd_u32(b, &mut p)?;
    let format = rd_u32(b, &mut p)?;
    if format != 2 {
        return None;
    }
    let mut strings = vec![];
    for _ in 0..3 {
        let n = rd_u32(b, &mut p)? as usize;
        let s = b.get(p..p + n)?;
        strings.push(String::from_utf8_lossy(s).trim_end_matches('\0').to_string());
        p += n;
    }
    let n = rd_u32(b, &mut p)? as usize;
    let native = b.get(p..p + n)?;
    Some((strings.swap_remove(0), native))
}

const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

fn ext_for_class(class: &str, fallback: &str) -> String {
    let c = class.to_ascii_lowercase();
    let e = if c.starts_with("word.document.12") {
        "docx"
    } else if c.starts_with("word.document") {
        "doc"
    } else if c.starts_with("excel.sheet.12") {
        "xlsx"
    } else if c.starts_with("excel.sheet") {
        "xls"
    } else if c.starts_with("powerpoint.show.12") {
        "pptx"
    } else if c.starts_with("powerpoint") {
        "ppt"
    } else if c.starts_with("acroexch") || c.contains("pdf") {
        "pdf"
    } else if c.starts_with("paint.picture") || c.starts_with("pbrush") {
        "bmp"
    } else {
        fallback
    };
    e.to_string()
}

pub fn extract(objdata: &[u8], rtf_class: &str) -> Extracted {
    let Some((class, native)) = ole1_native(objdata) else {
        return Extracted { ext: "ole".into(), data: objdata.to_vec(), text: None };
    };
    let class = if class.is_empty() { rtf_class.to_string() } else { class };
    if native.starts_with(&CFB_MAGIC) {
        if let Ok(mut comp) = cfb::CompoundFile::open(Cursor::new(native)) {
            let mut pkg = Vec::new();
            let has_pkg = comp.open_stream("/Package").and_then(|mut s| s.read_to_end(&mut pkg)).is_ok();
            if has_pkg && pkg.starts_with(b"PK") {
                let ext = ext_for_class(&class, "zip");
                let text = if ext == "docx" { docx_text(&pkg) } else { None };
                return Extracted { ext, data: pkg, text };
            }
            let mut content = Vec::new();
            if comp.open_stream("/CONTENTS").and_then(|mut s| s.read_to_end(&mut content)).is_ok() && content.starts_with(b"%PDF") {
                return Extracted { ext: "pdf".into(), data: content, text: None };
            }
        }
        return Extracted { ext: ext_for_class(&class, "ole"), data: native.to_vec(), text: None };
    }
    if native.starts_with(b"PK") {
        let ext = ext_for_class(&class, "zip");
        let text = if ext == "docx" { docx_text(native) } else { None };
        return Extracted { ext, data: native.to_vec(), text };
    }
    Extracted { ext: ext_for_class(&class, "bin"), data: native.to_vec(), text: None }
}

fn xml_unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(j) = rest.find(';') else { break };
        let ent = &rest[1..j];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Plain text of `word/document.xml` inside a .docx package.
pub fn docx_text(pkg: &[u8]) -> Option<String> {
    let mut z = zip::ZipArchive::new(Cursor::new(pkg)).ok()?;
    let mut xml = String::new();
    z.by_name("word/document.xml").ok()?.read_to_string(&mut xml).ok()?;
    let mut out = String::new();
    let mut i = 0usize;
    let b = xml.as_bytes();
    let mut in_text = false;
    let mut text_start = 0usize;
    while i < b.len() {
        if b[i] == b'<' {
            let end = match xml[i..].find('>') {
                Some(e) => i + e,
                None => break,
            };
            if in_text {
                out.push_str(&xml_unescape(&xml[text_start..i]));
                in_text = false;
            }
            let tag = &xml[i + 1..end];
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
            let self_closing = tag.ends_with('/');
            match name {
                "w:t" if !self_closing => {
                    in_text = true;
                    text_start = end + 1;
                }
                "w:tab" => out.push('\t'),
                "w:br" | "w:cr" => out.push('\n'),
                "/w:p" => out.push('\n'),
                _ => {}
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    Some(out.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ole1_header() {
        let mut b = vec![];
        b.extend_from_slice(&0x0501u32.to_le_bytes());
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&5u32.to_le_bytes());
        b.extend_from_slice(b"Test\0");
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(b"abc");
        let (c, n) = ole1_native(&b).unwrap();
        assert_eq!(c, "Test");
        assert_eq!(n, b"abc");
    }

    #[test]
    fn unescape() {
        assert_eq!(xml_unescape("a &amp; b &#x4e2d;&lt;"), "a & b 中<");
    }
}
