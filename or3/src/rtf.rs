//! Minimal RTF reader: plain text plus embedded OLE objects and pictures.
//!
//! Organizer stores notepad pages as RTF written by the Windows rich edit
//! control, so this handles that dialect: code pages (`\ansicpg`, per-font
//! `\fcharset`), `\'hh` escapes, `\uN` with `\ucN`, `\bin`, and the usual
//! destinations that hold no visible text.

use encoding_rs::Encoding;
use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Picture {
    pub ext: &'static str,
    pub data: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Object {
    pub class: String,
    /// The OLE1 `\objdata` payload, hex-decoded.
    pub data: Vec<u8>,
    /// Character position in [`RtfDoc::text`] where the object sits.
    pub pos: usize,
}

#[derive(Debug, Default)]
pub struct RtfDoc {
    pub text: String,
    pub objects: Vec<Object>,
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dest {
    Text,
    Skip,
    FontTable,
    ObjClass,
    ObjData,
    Pict,
    ObjectGroup,
    Result,
}

#[derive(Clone)]
struct State {
    dest: Dest,
    uc: usize,
    font: i32,
    enc: &'static Encoding,
    pict_ext: &'static str,
}

pub fn encoding_for_codepage(cp: i32) -> &'static Encoding {
    use encoding_rs::*;
    match cp {
        950 => BIG5,
        936 | 54936 => GB18030,
        932 => SHIFT_JIS,
        949 => EUC_KR,
        874 => WINDOWS_874,
        1250 => WINDOWS_1250,
        1251 => WINDOWS_1251,
        1253 => WINDOWS_1253,
        1254 => WINDOWS_1254,
        1255 => WINDOWS_1255,
        1256 => WINDOWS_1256,
        1257 => WINDOWS_1257,
        1258 => WINDOWS_1258,
        65001 => UTF_8,
        _ => WINDOWS_1252,
    }
}

fn encoding_for_charset(cs: i32) -> Option<&'static Encoding> {
    use encoding_rs::*;
    Some(match cs {
        128 => SHIFT_JIS,
        129 => EUC_KR,
        134 => GB18030,
        136 => BIG5,
        161 => WINDOWS_1253,
        162 => WINDOWS_1254,
        177 => WINDOWS_1255,
        178 => WINDOWS_1256,
        186 => WINDOWS_1257,
        204 => WINDOWS_1251,
        222 => WINDOWS_874,
        238 => WINDOWS_1250,
        0 => WINDOWS_1252,
        _ => return None,
    })
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    out: String,
    pending: Vec<u8>,
    pending_enc: &'static Encoding,
    fonts: HashMap<i32, &'static Encoding>,
    font_def: i32,
    skip_chars: usize,
    doc: RtfDoc,
    cur_obj: Option<Object>,
    hex: Vec<u8>,
    hex_half: Option<u8>,
    classbuf: Vec<u8>,
}

impl Parser<'_> {
    fn flush(&mut self) {
        if !self.pending.is_empty() {
            let (t, _, _) = self.pending_enc.decode(&self.pending);
            self.out.push_str(&t);
            self.pending.clear();
        }
    }
    fn emit_byte(&mut self, st: &State, b: u8) {
        if self.skip_chars > 0 {
            self.skip_chars -= 1;
            return;
        }
        match st.dest {
            Dest::Text => {
                if !std::ptr::eq(self.pending_enc, st.enc) {
                    self.flush();
                    self.pending_enc = st.enc;
                }
                self.pending.push(b);
            }
            Dest::ObjClass => self.classbuf.push(b),
            Dest::ObjData | Dest::Pict => {
                let v = match b {
                    b'0'..=b'9' => b - b'0',
                    b'a'..=b'f' => b - b'a' + 10,
                    b'A'..=b'F' => b - b'A' + 10,
                    _ => return,
                };
                match self.hex_half.take() {
                    Some(h) => self.hex.push(h << 4 | v),
                    None => self.hex_half = Some(v),
                }
            }
            _ => {}
        }
    }
    fn emit_str(&mut self, st: &State, s: &str) {
        if st.dest == Dest::Text {
            self.flush();
            self.out.push_str(s);
        }
    }
    fn end_group(&mut self, closing: &State) {
        match closing.dest {
            Dest::ObjClass => {
                if let Some(o) = self.cur_obj.as_mut() {
                    o.class = String::from_utf8_lossy(&self.classbuf).trim().trim_end_matches(';').to_string();
                }
                self.classbuf.clear();
            }
            Dest::ObjData => {
                if let Some(o) = self.cur_obj.as_mut() {
                    o.data = std::mem::take(&mut self.hex);
                }
                self.hex_half = None;
            }
            Dest::Pict => {
                let data = std::mem::take(&mut self.hex);
                self.hex_half = None;
                if !data.is_empty() {
                    self.doc.pictures.push(Picture { ext: closing.pict_ext, data });
                }
            }
            Dest::ObjectGroup => {
                if let Some(mut o) = self.cur_obj.take() {
                    self.flush();
                    o.pos = self.out.len();
                    self.doc.objects.push(o);
                }
            }
            _ => {}
        }
    }

    fn run(mut self) -> RtfDoc {
        let mut stack: Vec<State> = vec![];
        let mut st = State { dest: Dest::Text, uc: 1, font: -1, enc: encoding_rs::WINDOWS_1252, pict_ext: "bin" };
        self.pending_enc = st.enc;
        let mut fonttbl_font: i32 = -1;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            match c {
                b'{' => {
                    self.i += 1;
                    stack.push(st.clone());
                    self.skip_chars = 0;
                }
                b'}' => {
                    self.i += 1;
                    let closing = st.clone();
                    st = stack.pop().unwrap_or(closing.clone());
                    if closing.dest != st.dest || closing.dest == Dest::Pict {
                        self.end_group(&closing);
                    }
                    self.skip_chars = 0;
                }
                b'\\' => {
                    self.i += 1;
                    let Some(&n) = self.s.get(self.i) else { break };
                    if n.is_ascii_alphabetic() {
                        let ws = self.i;
                        while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
                            self.i += 1;
                        }
                        let word = std::str::from_utf8(&self.s[ws..self.i]).unwrap_or("").to_string();
                        let ps = self.i;
                        if self.i < self.s.len() && (self.s[self.i] == b'-' || self.s[self.i].is_ascii_digit()) {
                            self.i += 1;
                            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                                self.i += 1;
                            }
                        }
                        let param: Option<i32> = std::str::from_utf8(&self.s[ps..self.i]).ok().and_then(|x| x.parse().ok());
                        if self.i < self.s.len() && self.s[self.i] == b' ' {
                            self.i += 1;
                        }
                        self.control(&word, param, &mut st, &mut fonttbl_font);
                    } else {
                        self.i += 1;
                        match n {
                            b'\'' => {
                                let h = self.s.get(self.i..self.i + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                                self.i += 2;
                                if let Some(b) = h {
                                    if st.dest == Dest::Text || st.dest == Dest::ObjClass {
                                        self.emit_byte(&st, b);
                                    }
                                }
                            }
                            b'*' => {
                                if st.dest == Dest::ObjectGroup {
                                    let mut j = self.i;
                                    while j < self.s.len() && self.s[j] == b' ' {
                                        j += 1;
                                    }
                                    let w: Vec<u8> = self.s.get(j + 1..).unwrap_or(&[]).iter().take_while(|b| b.is_ascii_alphabetic()).cloned().collect();
                                    if w != b"objclass" && w != b"objdata" {
                                        st.dest = Dest::Skip;
                                    }
                                } else if st.dest == Dest::Text {
                                    st.dest = Dest::Skip;
                                }
                            }
                            b'~' => self.emit_str(&st, "\u{a0}"),
                            b'_' => self.emit_str(&st, "-"),
                            b'-' => {}
                            b'\r' | b'\n' => self.emit_str(&st, "\n"),
                            b'\\' | b'{' | b'}' => self.emit_byte(&st, n),
                            _ => {}
                        }
                    }
                }
                b'\r' | b'\n' => self.i += 1,
                _ => {
                    self.i += 1;
                    if st.dest == Dest::FontTable {
                        continue;
                    }
                    self.emit_byte(&st, c);
                }
            }
        }
        self.flush();
        let mut text = self.out;
        while text.ends_with('\0') || text.ends_with('\n') || text.ends_with(' ') {
            text.pop();
        }
        text = text.replace('\0', "");
        self.doc.text = text;
        self.doc
    }

    fn control(&mut self, word: &str, param: Option<i32>, st: &mut State, fonttbl_font: &mut i32) {
        let in_obj = matches!(st.dest, Dest::ObjectGroup);
        match word {
            "ansicpg" => {
                let e = encoding_for_codepage(param.unwrap_or(1252));
                st.enc = e;
                self.fonts.insert(-1, e);
            }
            "deff" => self.font_def = param.unwrap_or(0),
            "fonttbl" => st.dest = Dest::FontTable,
            "f" => {
                let n = param.unwrap_or(0);
                if st.dest == Dest::FontTable {
                    *fonttbl_font = n;
                } else {
                    st.font = n;
                    if let Some(e) = self.fonts.get(&n).or_else(|| self.fonts.get(&-1)) {
                        st.enc = e;
                    }
                }
            }
            "fcharset" if st.dest == Dest::FontTable => {
                if let Some(e) = encoding_for_charset(param.unwrap_or(0)) {
                    self.fonts.insert(*fonttbl_font, e);
                }
            }
            "colortbl" | "stylesheet" | "info" | "header" | "footer" | "headerl" | "headerr" | "footerl" | "footerr"
            | "listtable" | "listoverridetable" | "rsidtbl" | "generator" | "themedata" | "latentstyles"
            | "datastore" | "xmlnstbl" | "fldinst" | "bkmkstart" | "bkmkend" => {
                st.dest = Dest::Skip;
            }
            "object" if st.dest == Dest::Text => {
                self.flush();
                st.dest = Dest::ObjectGroup;
                self.cur_obj = Some(Object::default());
            }
            "objclass" if in_obj => st.dest = Dest::ObjClass,
            "objdata" if in_obj => {
                st.dest = Dest::ObjData;
                self.hex.clear();
                self.hex_half = None;
            }
            "result" => st.dest = Dest::Result,
            "pict" => {
                if st.dest == Dest::Text {
                    st.dest = Dest::Pict;
                    self.hex.clear();
                    self.hex_half = None;
                } else {
                    st.dest = Dest::Skip;
                }
            }
            "pngblip" if st.dest == Dest::Pict => st.pict_ext = "png",
            "jpegblip" if st.dest == Dest::Pict => st.pict_ext = "jpg",
            "emfblip" if st.dest == Dest::Pict => st.pict_ext = "emf",
            "wmetafile" if st.dest == Dest::Pict => st.pict_ext = "wmf",
            "dibitmap" | "wbitmap" if st.dest == Dest::Pict => st.pict_ext = "bmp",
            "bin" => {
                let n = param.unwrap_or(0).max(0) as usize;
                let end = (self.i + n).min(self.s.len());
                if matches!(st.dest, Dest::Pict | Dest::ObjData) {
                    self.hex.extend_from_slice(&self.s[self.i..end]);
                }
                self.i = end;
            }
            "uc" => st.uc = param.unwrap_or(1).max(0) as usize,
            "u" => {
                let v = param.unwrap_or(0);
                let v = if v < 0 { v + 65536 } else { v } as u32;
                if st.dest == Dest::Text {
                    self.flush();
                    if let Some(ch) = char::from_u32(v) {
                        self.out.push(ch);
                    }
                }
                self.skip_chars = st.uc;
            }
            "par" | "line" | "sect" | "page" => self.emit_str(st, "\n"),
            "row" => self.emit_str(st, "\n"),
            "tab" | "cell" => self.emit_str(st, "\t"),
            "emdash" => self.emit_str(st, "\u{2014}"),
            "endash" => self.emit_str(st, "\u{2013}"),
            "bullet" => self.emit_str(st, "\u{2022}"),
            "lquote" => self.emit_str(st, "\u{2018}"),
            "rquote" => self.emit_str(st, "\u{2019}"),
            "ldblquote" => self.emit_str(st, "\u{201c}"),
            "rdblquote" => self.emit_str(st, "\u{201d}"),
            "plain" => {
                if let Some(e) = self.fonts.get(&self.font_def).or_else(|| self.fonts.get(&-1)) {
                    st.enc = e;
                }
            }
            _ => {}
        }
    }
}

pub fn parse(rtf: &[u8]) -> RtfDoc {
    let p = Parser {
        s: rtf,
        i: 0,
        out: String::new(),
        pending: vec![],
        pending_enc: encoding_rs::WINDOWS_1252,
        fonts: HashMap::new(),
        font_def: 0,
        skip_chars: 0,
        doc: RtfDoc::default(),
        cur_obj: None,
        hex: vec![],
        hex_half: None,
        classbuf: vec![],
    };
    p.run()
}

/// True when the blob looks like RTF.
pub fn is_rtf(b: &[u8]) -> bool {
    b.starts_with(b"{\\rtf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big5_text() {
        let r = br"{\rtf1\ansi\ansicpg950\deff0{\fonttbl{\f0\froman\fcharset136 \'b7\'73;}}{\colortbl ;\red0\green0\blue0;}\pard\f0\fs18 abc \'a4\'a4\'a4\'e5\par next\par}";
        let d = parse(r);
        assert_eq!(d.text, "abc 中文\nnext");
    }

    #[test]
    fn unicode_escape_skips_fallback() {
        let d = parse(br"{\rtf1\ansi\uc1 x\u20013?y}");
        assert_eq!(d.text, "x中y");
    }

    #[test]
    fn object_and_picture() {
        let d = parse(br"{\rtf1\ansi a{\object\objemb{\*\objclass Word.Document.12}{\*\objdata 0102ff}{\result{\pict\wmetafile8 abcd}}}b{\pict\pngblip 89504e47}}");
        assert_eq!(d.text, "ab");
        assert_eq!(d.objects.len(), 1);
        assert_eq!(d.objects[0].class, "Word.Document.12");
        assert_eq!(d.objects[0].data, vec![1, 2, 0xff]);
        assert_eq!(d.objects[0].pos, 1);
        assert_eq!(d.pictures.len(), 1);
        assert_eq!(d.pictures[0].ext, "png");
        assert_eq!(d.pictures[0].data, vec![0x89, 0x50, 0x4e, 0x47]);
    }
}

