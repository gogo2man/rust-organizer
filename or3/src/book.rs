//! A format-neutral view of an Organizer file: plain structs per section.

use crate::ole;
use crate::or3::{DateTime, Entry, Kind, Or3, Value};
use crate::rtf;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Event {
    pub section: String,
    pub planner: bool,
    pub start: DateTime,
    pub end: Option<DateTime>,
    pub subject: String,
    pub categories: String,
    pub confidential: bool,
    pub tentative: bool,
}

#[derive(Debug, Clone)]
pub struct Todo {
    pub start: Option<DateTime>,
    pub due: Option<DateTime>,
    pub subject: String,
    pub priority: i64,
    pub completed: Option<DateTime>,
    pub categories: String,
    pub confidential: bool,
}

#[derive(Debug, Clone)]
pub struct Contact {
    /// Organizer field name (e.g. `FirstName`, `Home-Phone`) to value; only non-empty fields.
    pub fields: BTreeMap<String, String>,
    pub categories: String,
    pub confidential: bool,
}

#[derive(Debug, Clone)]
pub struct Attachment {
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub title: String,
    pub sequence: i64,
    pub created: Option<DateTime>,
    pub text: String,
    pub rtf: Option<Vec<u8>>,
    pub attachments: Vec<Attachment>,
    pub categories: String,
    pub confidential: bool,
}

#[derive(Debug, Clone)]
pub struct Anniversary {
    pub date: DateTime,
    pub subject: String,
    pub yearly: bool,
    pub categories: String,
}

#[derive(Debug, Clone)]
pub struct Call {
    pub start: Option<DateTime>,
    pub end: Option<DateTime>,
    pub subject: String,
    pub phone: String,
    pub name: String,
    pub company: String,
    pub status: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Book {
    pub events: Vec<Event>,
    pub todos: Vec<Todo>,
    pub contacts: Vec<Contact>,
    pub notes: Vec<Note>,
    pub anniversaries: Vec<Anniversary>,
    pub calls: Vec<Call>,
}

pub fn clean(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n").trim_end().to_string()
}

/// Text and attachments of a notepad page blob (normally RTF).
pub struct NoteContent {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

pub fn note_content(blob: &[u8]) -> NoteContent {
    if !rtf::is_rtf(blob) {
        let (t, _, _) = encoding_rs::BIG5.decode(blob);
        return NoteContent { text: clean(&t.replace('\0', "")), attachments: vec![] };
    }
    let doc = rtf::parse(blob);
    let mut attachments = vec![];
    let mut pieces: Vec<(usize, String)> = vec![];
    for (k, obj) in doc.objects.iter().enumerate() {
        let x = ole::extract(&obj.data, &obj.class);
        // Rich edit often keeps a plain-text copy next to the object; only
        // add the document text when it is missing.
        if let Some(t) = x.text {
            let squash = |s: &str| s.split_whitespace().collect::<String>();
            let head: String = squash(&t).chars().take(40).collect();
            if !head.is_empty() && !squash(&doc.text).contains(&head) {
                pieces.push((obj.pos, t));
            }
        }
        attachments.push(Attachment { name: format!("物件{}.{}", k + 1, x.ext), data: x.data });
    }
    for (k, p) in doc.pictures.iter().enumerate() {
        attachments.push(Attachment { name: format!("圖片{}.{}", k + 1, p.ext), data: p.data.clone() });
    }
    let mut t = doc.text.clone();
    for (pos, s) in pieces.into_iter().rev() {
        let pos = pos.min(t.len());
        t.insert_str(pos, &s);
    }
    NoteContent { text: clean(&t), attachments }
}

const CONTACT_FIELDS: &[&str] = &[
    "Title", "FirstName", "LastName", "Position", "Company", "Address", "City", "State", "Zip", "Country", "Phone", "Extn", "Fax",
    "E-mail", "Unused 1", "Unused 2", "Notes", "Home-Position", "Home-Company", "Home-Address", "Home-City", "Home-State",
    "Home-Zip", "Home-Country", "Home-Phone", "Home-Extn", "Home-Fax", "Home-EMail", "Home-Unused1", "Home-Unused2", "Home-Notes",
];

pub fn read_book(raw: &[u8]) -> Result<Book, String> {
    let o = Or3::open(raw)?;
    let entries = o.entries();
    let mut typical: BTreeMap<u32, u32> = BTreeMap::new();
    for e in &entries {
        if e.rec.flag >> 24 == 0 {
            typical.entry(e.table).or_insert(e.rec.flag);
        }
    }
    let mut b = Book::default();
    let s = |e: &Entry, n: &str| clean(&o.get(e, n).text());
    let d = |e: &Entry, n: &str| o.get(e, n).date();
    let flag = |e: &Entry, n: &str| o.get(e, n).int() != 0;
    for e in &entries {
        let Some(kind) = o.kind_of(e) else { continue };
        let cats = s(e, "Categories");
        let conf = flag(e, "Confidential");
        match kind {
            Kind::Calendar | Kind::Planner => {
                if let Some(start) = d(e, "StartDateTime") {
                    b.events.push(Event {
                        section: o.section_name(e, typical.get(&e.table).copied().unwrap_or(0)),
                        planner: kind == Kind::Planner,
                        start,
                        end: d(e, "EndDateTime"),
                        subject: s(e, "Subject"),
                        categories: cats,
                        confidential: conf,
                        tentative: flag(e, "OrgPenciledIn"),
                    });
                }
            }
            Kind::ToDo => b.todos.push(Todo {
                start: d(e, "StartDateTime"),
                due: d(e, "EndDateTime"),
                subject: s(e, "Subject"),
                priority: o.get(e, "Priority").int(),
                completed: d(e, "Completion"),
                categories: cats,
                confidential: conf,
            }),
            Kind::Address => {
                let fields: BTreeMap<String, String> =
                    CONTACT_FIELDS.iter().map(|f| (f.to_string(), s(e, f))).filter(|(_, v)| !v.trim().is_empty()).collect();
                if !fields.is_empty() {
                    b.contacts.push(Contact { fields, categories: cats, confidential: conf });
                }
            }
            Kind::Notepad => {
                let (text, attachments, rtf) = match o.get(e, "Page Note") {
                    Value::Blob(blob) => {
                        let c = note_content(blob);
                        (c.text, c.attachments, rtf::is_rtf(blob).then(|| blob.to_vec()))
                    }
                    _ => (String::new(), vec![], None),
                };
                b.notes.push(Note {
                    title: s(e, "Page Title"),
                    sequence: o.get(e, "Sequence").int(),
                    created: d(e, "Creation Date"),
                    text,
                    rtf,
                    attachments,
                    categories: cats,
                    confidential: conf,
                });
            }
            Kind::Anniversary => {
                if let Some(date) = d(e, "StartDateTime") {
                    b.anniversaries.push(Anniversary { date, subject: s(e, "Subject"), yearly: flag(e, "Repeated Yearly"), categories: cats });
                }
            }
            Kind::Calls => b.calls.push(Call {
                start: d(e, "StartDateTime"),
                end: d(e, "EndDateTime"),
                subject: s(e, "Subject"),
                phone: s(e, "TelephoneNumber"),
                name: s(e, "Name1"),
                company: s(e, "Company"),
                status: s(e, "Status"),
                completed: flag(e, "Completed"),
            }),
        }
    }
    b.events.sort_by_key(|x| x.start);
    b.notes.sort_by_key(|x| x.sequence);
    Ok(b)
}
