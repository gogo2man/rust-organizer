//! Reader for the Lotus Organizer 97 `.OR3` database format.
//!
//! The format was reverse engineered from sample files:
//!
//! * The whole file is stored as little-endian 16-bit words, each rotated
//!   right by one bit. Rotating every word left by one bit yields the real
//!   bytes ([`decode_words`]).
//! * The decoded file is a heap of records. Every record starts with a
//!   header `flag:u32, self_offset:u32, length:u32, record_id:u32`, so a
//!   record can be recognised because its second word equals its own offset.
//! * Field definitions are records with flag `0xFFFFFFFD`. They name the
//!   table they belong to (`+0x18`) and describe each field's index, type,
//!   size and offset inside a data record, plus a UTF-16 name at `+0x30`.
//! * Data records carry the table id at `+0x18`, and their flag equals the
//!   section type (0x100 calendar, 0x200 planner, 0x400 address, 0x510
//!   notepad page, ...).
//! * Records that are too large for a normal block are stored with flag
//!   `0xFFFFFFFC`; they lose the table id, so they are matched to a table by
//!   their field count (`+0x28`) and by validating their contents.

use std::collections::{BTreeMap, HashMap, HashSet};

pub const FLAG_FIELD_DEF: u32 = 0xFFFF_FFFD;
pub const FLAG_INDEX: u32 = 0xFFFF_FFFE;
pub const FLAG_LARGE: u32 = 0xFFFF_FFFC;

/// Undo the on-disk 16-bit rotation.
pub fn decode_words(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    for ch in raw.chunks(2) {
        if ch.len() == 2 {
            let w = u16::from_le_bytes([ch[0], ch[1]]).rotate_left(1);
            out.extend_from_slice(&w.to_le_bytes());
        } else {
            out.push(ch[0]);
        }
    }
    out
}

fn u16_at(d: &[u8], p: usize) -> Option<u16> {
    d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32_at(d: &[u8], p: usize) -> Option<u32> {
    d.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

#[derive(Debug, Clone)]
pub struct Record {
    pub off: usize,
    pub flag: u32,
    pub len: usize,
    pub rid: u32,
    pub table: u32,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub idx: u16,
    pub typ: u8,
    pub flags: u8,
    pub size: u16,
    pub off: u16,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Calendar,
    Planner,
    ToDo,
    Address,
    Notepad,
    Anniversary,
    Calls,
}

impl Kind {
    pub fn default_name(self) -> &'static str {
        match self {
            Kind::Calendar => "Calendar",
            Kind::Planner => "Planner",
            Kind::ToDo => "To Do",
            Kind::Address => "Address",
            Kind::Notepad => "Notepad",
            Kind::Anniversary => "Anniversary",
            Kind::Calls => "Calls",
        }
    }
    /// High byte of the section type used by Organizer.
    pub fn section_code(self) -> u32 {
        match self {
            Kind::Calendar => 1,
            Kind::Planner => 2,
            Kind::ToDo => 3,
            Kind::Address => 4,
            Kind::Notepad => 5,
            Kind::Anniversary => 6,
            Kind::Calls => 7,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Table {
    pub id: u32,
    pub fields: Vec<Field>,
    pub kind: Option<Kind>,
}

impl Table {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
    pub fn field_count(&self) -> usize {
        self.fields.iter().map(|f| f.idx as usize + 1).max().unwrap_or(0)
    }
    fn has(&self, names: &[&str]) -> bool {
        names.iter().all(|n| self.field(n).is_some())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DateTime {
    pub fn parse(b: &[u8]) -> Option<DateTime> {
        if b.len() < 7 {
            return None;
        }
        let year = u16::from_le_bytes([b[0], b[1]]);
        if year == 0 {
            return None;
        }
        Some(DateTime { year, month: b[2], day: b[3], hour: b[4], minute: b[5], second: b[6] })
    }
    pub fn is_plausible(&self) -> bool {
        (1900..=2200).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=31).contains(&self.day)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
    }
    pub fn fmt(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

#[derive(Debug, Clone)]
pub enum Value<'a> {
    Empty,
    Int(i64),
    Text(String),
    Date(DateTime),
    Blob(&'a [u8]),
    Raw(&'a [u8]),
}

impl Value<'_> {
    pub fn text(&self) -> String {
        match self {
            Value::Empty => String::new(),
            Value::Int(i) => i.to_string(),
            Value::Text(s) => s.clone(),
            Value::Date(d) => d.fmt(),
            Value::Blob(b) => format!("<{} bytes>", b.len()),
            Value::Raw(b) => b.iter().map(|x| format!("{x:02x}")).collect(),
        }
    }
    pub fn int(&self) -> i64 {
        match self {
            Value::Int(i) => *i,
            _ => 0,
        }
    }
    pub fn date(&self) -> Option<DateTime> {
        match self {
            Value::Date(d) => Some(*d),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub section_type: u32,
}

pub struct Or3 {
    pub data: Vec<u8>,
    pub records: Vec<Record>,
    pub tables: BTreeMap<u32, Table>,
    pub sections: Vec<Section>,
}

/// A data entry, already attributed to a table and section.
#[derive(Debug, Clone)]
pub struct Entry {
    pub rec: Record,
    pub table: u32,
}

impl Or3 {
    pub fn open(raw: &[u8]) -> Result<Or3, String> {
        let data = decode_words(raw);
        let mut records = Vec::new();
        let mut p = 0usize;
        while p + 0x20 <= data.len() {
            let selfo = u32_at(&data, p + 4).unwrap() as usize;
            if selfo == p {
                let flag = u32_at(&data, p).unwrap();
                let len = u32_at(&data, p + 8).unwrap() as usize;
                if len >= 0x18 && p + len <= data.len() {
                    let rid = u32_at(&data, p + 12).unwrap();
                    let table = u32_at(&data, p + 0x18).unwrap();
                    records.push(Record { off: p, flag, len, rid, table });
                }
            }
            p += 4;
        }

        let mut tables: BTreeMap<u32, Table> = BTreeMap::new();
        for r in records.iter().filter(|r| r.flag == FLAG_FIELD_DEF) {
            let d = &data[r.off..r.off + r.len];
            if d.len() < 0x32 {
                continue;
            }
            let f = Field {
                idx: u16_at(d, 0x24).unwrap(),
                typ: d[0x26],
                flags: d[0x27],
                size: u16_at(d, 0x28).unwrap(),
                off: u16_at(d, 0x2a).unwrap(),
                name: utf16z(d, 0x30),
            };
            let t = tables.entry(r.table).or_insert_with(|| Table { id: r.table, fields: vec![], kind: None });
            if !t.fields.iter().any(|x| x.idx == f.idx) {
                t.fields.push(f);
            }
        }
        if tables.is_empty() {
            return Err("no Organizer table definitions found; is this really an .OR3 file?".into());
        }
        for t in tables.values_mut() {
            t.fields.sort_by_key(|f| f.idx);
            t.kind = if t.has(&["Page Title", "Page Note"]) {
                Some(Kind::Notepad)
            } else if t.has(&["FirstName", "LastName"]) {
                Some(Kind::Address)
            } else if t.has(&["TelephoneNumber", "StartDateTime"]) {
                Some(Kind::Calls)
            } else if t.has(&["Repeated Yearly", "StartDateTime"]) {
                Some(Kind::Anniversary)
            } else if t.has(&["Priority", "Completion", "StartDateTime"]) {
                Some(Kind::ToDo)
            } else if t.has(&["KeyID", "ZOrder", "StartDateTime"]) {
                Some(Kind::Planner)
            } else if t.has(&["StartDateTime", "EndDateTime", "Subject"]) {
                Some(Kind::Calendar)
            } else {
                None
            };
        }

        let mut or3 = Or3 { data, records, tables, sections: vec![] };
        or3.sections = or3.read_sections();
        Ok(or3)
    }

    fn read_sections(&self) -> Vec<Section> {
        let Some(t) = self.tables.values().find(|t| t.has(&["Table Name", "Section Type"])) else {
            return vec![];
        };
        let name_f = t.field("Table Name").unwrap();
        let type_f = t.field("Section Type").unwrap();
        let mut out: Vec<Section> = vec![];
        for r in self.records.iter().filter(|r| r.table == t.id && r.flag != FLAG_FIELD_DEF && r.flag != FLAG_INDEX) {
            let name = self.value(r, name_f).text();
            let st = self.value(r, type_f).int() as u32;
            if name.is_empty() || name.starts_with("__") || st >> 24 != 0 {
                continue;
            }
            if !out.iter().any(|s| s.section_type == st) {
                out.push(Section { name, section_type: st });
            }
        }
        out
    }

    pub fn record_bytes(&self, r: &Record) -> &[u8] {
        &self.data[r.off..r.off + r.len]
    }

    pub fn value<'a>(&'a self, r: &Record, f: &Field) -> Value<'a> {
        let d = self.record_bytes(r);
        let o = f.off as usize;
        match f.typ {
            2 | 5 => u16_at(d, o).map(|v| Value::Int(v as i16 as i64)).unwrap_or(Value::Empty),
            3 => u32_at(d, o).map(|v| Value::Int(v as i32 as i64)).unwrap_or(Value::Empty),
            8 => d.get(o..o + 8).and_then(DateTime::parse).map(Value::Date).unwrap_or(Value::Empty),
            6 => match u16_at(d, o) {
                Some(so) if so != 0 && (so as usize) + 2 <= d.len() => Value::Text(utf16z(d, so as usize + 2)),
                _ => Value::Empty,
            },
            12 => match u16_at(d, o) {
                Some(so) if so != 0 => {
                    let so = so as usize;
                    match u32_at(d, so) {
                        Some(n) if so + 4 + n as usize <= d.len() => Value::Blob(&d[so + 4..so + 4 + n as usize]),
                        _ => Value::Empty,
                    }
                }
                _ => Value::Empty,
            },
            _ => {
                let n = (f.size as usize).max(2);
                d.get(o..o + n).map(Value::Raw).unwrap_or(Value::Empty)
            }
        }
    }

    pub fn get<'a>(&'a self, e: &Entry, name: &str) -> Value<'a> {
        match self.tables.get(&e.table).and_then(|t| t.field(name)) {
            Some(f) => self.value(&e.rec, f),
            None => Value::Empty,
        }
    }

    /// Checks that a large record really has the layout of table `t`.
    fn fits_table(&self, r: &Record, t: &Table) -> bool {
        let d = self.record_bytes(r);
        if u32_at(d, 0x28) != Some(t.field_count() as u32) {
            return false;
        }
        for f in &t.fields {
            let o = f.off as usize;
            match f.typ {
                6 | 12 => {
                    let Some(so) = u16_at(d, o) else { return false };
                    let so = so as usize;
                    if so != 0 && (so >= d.len() || !so.is_multiple_of(2) || so < 0x2c) {
                        return false;
                    }
                }
                8 => {
                    let Some(b) = d.get(o..o + 8) else { return false };
                    if let Some(dt) = DateTime::parse(b) {
                        if !dt.is_plausible() {
                            return false;
                        }
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// All live data entries of every recognised table.
    pub fn entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        let mut seen: HashSet<u32> = HashSet::new();
        for r in &self.records {
            if r.flag >> 24 != 0 || r.flag == 0 {
                continue;
            }
            if let Some(t) = self.tables.get(&r.table) {
                if t.kind.is_some() {
                    seen.insert(r.rid);
                    out.push(Entry { rec: r.clone(), table: t.id });
                }
            }
        }
        // Large records: keep the last copy of each record id.
        let mut large: HashMap<u32, Entry> = HashMap::new();
        let mut order: Vec<u32> = vec![];
        for r in self.records.iter().filter(|r| r.flag == FLAG_LARGE && r.table == 0) {
            if seen.contains(&r.rid) {
                continue;
            }
            let mut kinds: Vec<&Table> = self.tables.values().filter(|t| t.kind.is_some()).collect();
            kinds.sort_by_key(|t| t.kind);
            if let Some(t) = kinds.into_iter().find(|t| self.fits_table(r, t)) {
                if !large.contains_key(&r.rid) {
                    order.push(r.rid);
                }
                large.insert(r.rid, Entry { rec: r.clone(), table: t.id });
            }
        }
        out.extend(order.into_iter().filter_map(|rid| large.remove(&rid)));
        out
    }

    pub fn kind_of(&self, e: &Entry) -> Option<Kind> {
        self.tables.get(&e.table).and_then(|t| t.kind)
    }

    /// Display name of the section holding `e`.
    pub fn section_name(&self, e: &Entry, typical_flag: u32) -> String {
        let kind = self.kind_of(e);
        let flag = if e.rec.flag >> 24 == 0 { e.rec.flag } else { typical_flag };
        if let Some(s) = self.sections.iter().find(|s| s.section_type == flag) {
            return s.name.clone();
        }
        if let Some(k) = kind {
            if let Some(s) = self.sections.iter().find(|s| s.section_type >> 8 == k.section_code()) {
                return s.name.clone();
            }
            return k.default_name().to_string();
        }
        format!("table_{:x}", e.table)
    }
}

/// Reads a NUL-terminated UTF-16LE string.
pub fn utf16z(d: &[u8], p: usize) -> String {
    let mut units = Vec::new();
    let mut i = p;
    while i + 1 < d.len() {
        let u = u16::from_le_bytes([d[i], d[i + 1]]);
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_roundtrip() {
        // "U" stored as 0x802a on disk.
        assert_eq!(decode_words(&[0x2a, 0x80, 0x37, 0x00]), vec![0x55, 0x00, 0x6e, 0x00]);
    }

    #[test]
    fn datetime() {
        let d = DateTime::parse(&[0xe4, 0x07, 2, 25, 8, 30, 15, 0]).unwrap();
        assert_eq!(d.fmt(), "2020-02-25 08:30:15");
        assert!(d.is_plausible());
        assert!(DateTime::parse(&[0; 8]).is_none());
    }

    #[test]
    fn utf16() {
        let b = [0xcb, 0x59, 0x6d, 0x69, 0x0f, 0x5f, 0, 0];
        assert_eq!(utf16z(&b, 0), "始業式");
    }
}
