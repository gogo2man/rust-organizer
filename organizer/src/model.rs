//! Data model, storage and .OR3 import.

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub id: u64,
    pub title: String,
    pub date: NaiveDate,
    /// `None` means an all-day event.
    pub start: Option<NaiveTime>,
    pub end_date: NaiveDate,
    pub end: Option<NaiveTime>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub category: String,
    /// Set for events that come from a subscribed calendar (read-only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<u64>,
    /// Marked as important (shown with a star, in red).
    #[serde(default, skip_serializing_if = "is_false")]
    pub important: bool,
    /// Remind this many minutes before the start (all-day events: before 08:00).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<i64>,
    /// iCalendar UID of an event that comes from a subscribed calendar.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
    /// Text colour chosen for this one entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Event {
    /// Key under which a mark for a subscribed event is stored.
    pub fn mark_key(&self) -> Option<String> {
        let src = self.source?;
        let uid = if self.uid.is_empty() { &self.title } else { &self.uid };
        Some(format!("{src}|{uid}|{}", self.date))
    }

    /// When the reminder for this event is due, if it has one.
    pub fn remind_at(&self) -> Option<NaiveDateTime> {
        let m = self.remind?;
        let start = self.date.and_time(self.start.unwrap_or(NaiveTime::from_hms_opt(8, 0, 0).unwrap()));
        Some(start - chrono::Duration::minutes(m))
    }
}

/// A subscribed calendar feed, e.g. Google Calendar's "secret address in iCal format".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Subscription {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub color: [u8; 3],
    #[serde(default)]
    pub last_sync: Option<NaiveDateTime>,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub event_count: usize,
    /// Default reminder for every timed/all-day event of this calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<i64>,
}

/// Text size and colour chosen for one section of the planner.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct TextStyle {
    /// Size relative to the standard look (1.0 = 100%).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl TextStyle {
    pub fn k(&self) -> f32 {
        self.scale.unwrap_or(1.0).clamp(0.6, 3.0)
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct TextStyles {
    #[serde(default)]
    pub calendar: TextStyle,
    #[serde(default)]
    pub todo: TextStyle,
    #[serde(default)]
    pub contacts: TextStyle,
    #[serde(default)]
    pub notes: TextStyle,
    #[serde(default)]
    pub anniv: TextStyle,
}

/// Star / reminder the user set on one event of a subscribed calendar.
/// Kept apart from the event because a feed refresh recreates the events.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    #[serde(default, skip_serializing_if = "is_false")]
    pub important: bool,
    /// true: use `remind` instead of the calendar's default.
    #[serde(default, skip_serializing_if = "is_false")]
    pub custom_remind: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

pub const SUB_COLORS: [[u8; 3]; 6] = [[0x1e, 0x8e, 0x3e], [0x8e, 0x24, 0xaa], [0x03, 0x9b, 0xe5], [0xe6, 0x7c, 0x00], [0xd5, 0x00, 0x00], [0x61, 0x61, 0x61]];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Todo {
    pub id: u64,
    pub title: String,
    pub due: Option<NaiveDate>,
    /// 0 = none, 1 = high, 2 = medium, 3 = low.
    #[serde(default)]
    pub priority: u8,
    pub done: Option<NaiveDate>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub category: String,
    /// Text colour chosen for this one entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Contact {
    pub id: u64,
    pub last_name: String,
    pub first_name: String,
    pub title: String,
    pub company: String,
    pub position: String,
    pub phone: String,
    pub mobile: String,
    pub fax: String,
    pub email: String,
    pub address: String,
    pub home_phone: String,
    pub home_email: String,
    pub home_address: String,
    pub notes: String,
    pub category: String,
    /// Text colour chosen for this one entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl Contact {
    pub fn display_name(&self) -> String {
        let n = format!("{}{}", self.last_name, self.first_name);
        let n = n.trim();
        if !n.is_empty() {
            n.to_string()
        } else if !self.company.trim().is_empty() {
            self.company.trim().to_string()
        } else {
            "(未命名)".into()
        }
    }
    pub fn matches(&self, q: &str) -> bool {
        [
            &self.last_name, &self.first_name, &self.company, &self.phone, &self.mobile, &self.email, &self.address, &self.notes,
            &self.home_phone, &self.home_email, &self.home_address,
        ]
        .iter()
        .any(|f| contains_ci(f, q))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u64,
    pub title: String,
    pub text: String,
    pub created: NaiveDateTime,
    pub modified: NaiveDateTime,
    /// Paths relative to the attachments folder.
    #[serde(default)]
    pub attachments: Vec<String>,
    /// Text colour chosen for this one entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Anniversary {
    pub id: u64,
    pub title: String,
    pub month: u32,
    pub day: u32,
    /// Year of the original date, if known (used to show "n 週年").
    pub year: Option<i32>,
    #[serde(default = "yes")]
    pub yearly: bool,
    /// Text colour chosen for this one entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

fn yes() -> bool {
    true
}

impl Anniversary {
    /// Next date on or after `from` when this anniversary falls.
    pub fn next_on_or_after(&self, from: NaiveDate) -> Option<NaiveDate> {
        if !self.yearly {
            return self.year.and_then(|y| NaiveDate::from_ymd_opt(y, self.month, self.day)).filter(|d| *d >= from);
        }
        for y in from.year()..from.year() + 9 {
            // Feb 29 falls back to Feb 28 in common years.
            let d = NaiveDate::from_ymd_opt(y, self.month, self.day)
                .or_else(|| NaiveDate::from_ymd_opt(y, self.month, self.day.saturating_sub(1)));
            if let Some(d) = d {
                if d >= from {
                    return Some(d);
                }
            }
        }
        None
    }
    pub fn falls_on(&self, d: NaiveDate) -> bool {
        if self.yearly {
            d.month() == self.month && d.day() == self.day && self.year.is_none_or(|y| d.year() >= y)
        } else {
            self.year == Some(d.year()) && d.month() == self.month && d.day() == self.day
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Data {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub todos: Vec<Todo>,
    #[serde(default)]
    pub contacts: Vec<Contact>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub anniversaries: Vec<Anniversary>,
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    /// Reminders due up to this moment have already been shown.
    #[serde(default)]
    pub reminders_checked: Option<NaiveDateTime>,
    #[serde(default)]
    pub autostart_minimized: bool,
    /// Minimizing keeps a taskbar button instead of going into the tray.
    #[serde(default)]
    pub keep_in_taskbar: bool,
    /// Text size / colour per section (檢視 → 文字大小與顏色).
    #[serde(default)]
    pub text: TextStyles,
    /// Marks on subscribed events, keyed by `Event::mark_key`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sub_marks: std::collections::BTreeMap<String, Mark>,
}

impl Data {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    pub fn events_on(&self, d: NaiveDate) -> Vec<&Event> {
        let mut v: Vec<&Event> = self.events.iter().filter(|e| e.date <= d && d <= e.end_date.max(e.date)).collect();
        v.sort_by_key(|e| (e.start.is_some(), e.start, e.id));
        v
    }
}

pub fn contains_ci(hay: &str, needle: &str) -> bool {
    needle.is_empty() || hay.to_lowercase().contains(&needle.to_lowercase())
}

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

// ---------------------------------------------------------------- storage

pub struct Store {
    pub file: PathBuf,
    pub attachments: PathBuf,
}

impl Store {
    /// Portable mode (data next to the .exe) when that folder is writable,
    /// otherwise %APPDATA%\RustOrganizer (or ~/.local/share/rust-organizer).
    pub fn locate() -> Store {
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            let probe = dir.join(".organizer-write-test");
            if std::fs::write(&probe, b"x").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return Store { file: dir.join("organizer-data.json"), attachments: dir.join("organizer-attachments") };
            }
        }
        let base = std::env::var_os("APPDATA")
            .map(|a| PathBuf::from(a).join("RustOrganizer"))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/rust-organizer")))
            .unwrap_or_else(|| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&base);
        Store { file: base.join("organizer-data.json"), attachments: base.join("organizer-attachments") }
    }

    pub fn load(&self) -> Result<Data, String> {
        match std::fs::read(&self.file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("資料檔 {} 格式錯誤：{e}", self.file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
            Err(e) => Err(format!("讀不到資料檔 {}：{e}", self.file.display())),
        }
    }

    /// Atomic save: write a temp file, keep the previous version as .bak.
    pub fn save(&self, data: &Data) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| format!("寫入 {} 失敗：{e}", tmp.display()))?;
        if self.file.exists() {
            let _ = std::fs::copy(&self.file, self.file.with_extension("json.bak"));
        }
        std::fs::rename(&tmp, &self.file).map_err(|e| format!("儲存 {} 失敗：{e}", self.file.display()))
    }
}

// ---------------------------------------------------------------- import

fn to_date(d: &or3::or3::DateTime) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(d.year as i32, d.month as u32, d.day as u32)
}
fn to_time(d: &or3::or3::DateTime) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(d.hour as u32, d.minute as u32, d.second as u32)
}

#[derive(Default, Debug)]
pub struct ImportReport {
    pub events: usize,
    pub todos: usize,
    pub contacts: usize,
    pub notes: usize,
    pub anniversaries: usize,
    pub skipped_duplicates: usize,
}

/// Merges an Organizer file into `data`. Entries that already exist (same
/// title and date) are skipped, so importing twice is harmless.
pub fn import_or3(data: &mut Data, raw: &[u8], attachments_dir: &Path) -> Result<ImportReport, String> {
    let book = or3::read_book(raw)?;
    let mut rep = ImportReport::default();

    for e in &book.events {
        let Some(date) = to_date(&e.start) else { continue };
        let end = e.end.as_ref();
        let end_date = end.and_then(to_date).filter(|d| *d >= date).unwrap_or(date);
        let all_day = e.start.hour == 0 && e.start.minute == 0 && end.is_none_or(|x| (x.hour, x.minute) >= (23, 55) || (x.hour, x.minute) == (0, 0));
        let (start, endt) = if all_day { (None, None) } else { (to_time(&e.start), end.and_then(to_time)) };
        let (title, notes) = split_title(&e.subject);
        let category = if e.planner { join_cat(&e.categories, &e.section) } else { e.categories.clone() };
        if data.events.iter().any(|x| x.title == title && x.date == date && x.start == start) {
            rep.skipped_duplicates += 1;
            continue;
        }
        let id = data.new_id();
        data.events.push(Event { id, title, date, start, end_date, end: endt, notes, category, source: None, important: false, remind: None, uid: String::new(), color: None });
        rep.events += 1;
    }

    for t in &book.todos {
        let (title, notes) = split_title(&t.subject);
        let due = t.due.as_ref().and_then(to_date);
        if data.todos.iter().any(|x| x.title == title && x.due == due) {
            rep.skipped_duplicates += 1;
            continue;
        }
        let id = data.new_id();
        data.todos.push(Todo {
            id,
            title,
            due,
            priority: t.priority.clamp(0, 3) as u8,
            done: t.completed.as_ref().and_then(to_date),
            notes,
            category: t.categories.clone(),
            color: None,
        });
        rep.todos += 1;
    }

    for c in &book.contacts {
        let g = |k: &str| c.fields.get(k).cloned().unwrap_or_default();
        let join = |parts: &[&str]| parts.iter().map(|k| g(k)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        let phone = match (g("Phone"), g("Extn")) {
            (p, e) if !e.is_empty() => format!("{p} 分機 {e}"),
            (p, _) => p,
        };
        let mut notes = join(&["Notes", "Home-Notes", "Unused 1", "Unused 2", "Home-Unused1", "Home-Unused2"]);
        if !g("Home-Company").is_empty() || !g("Home-Position").is_empty() {
            notes = [notes, join(&["Home-Company", "Home-Position"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        }
        let contact = Contact {
            id: 0,
            last_name: g("LastName"),
            first_name: g("FirstName"),
            title: g("Title"),
            company: g("Company"),
            position: g("Position"),
            phone,
            mobile: String::new(),
            fax: [g("Fax"), g("Home-Fax")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / "),
            email: g("E-mail"),
            address: join(&["Address", "City", "State", "Zip", "Country"]),
            home_phone: g("Home-Phone"),
            home_email: g("Home-EMail"),
            home_address: join(&["Home-Address", "Home-City", "Home-State", "Home-Zip", "Home-Country"]),
            notes,
            color: None,
            category: c.categories.clone(),
        };
        if data.contacts.iter().any(|x| Contact { id: 0, ..x.clone() } == contact) {
            rep.skipped_duplicates += 1;
            continue;
        }
        let id = data.new_id();
        data.contacts.push(Contact { id, ..contact });
        rep.contacts += 1;
    }

    for n in &book.notes {
        let created = n
            .created
            .as_ref()
            .and_then(|d| Some(NaiveDateTime::new(to_date(d)?, to_time(d)?)))
            .unwrap_or_else(now);
        let title = if n.title.trim().is_empty() { "(未命名)".to_string() } else { n.title.clone() };
        if data.notes.iter().any(|x| x.title == title && x.created == created) {
            rep.skipped_duplicates += 1;
            continue;
        }
        let id = data.new_id();
        let mut files = vec![];
        if !n.attachments.is_empty() {
            let dir = attachments_dir.join(format!("note-{id}"));
            std::fs::create_dir_all(&dir).map_err(|e| format!("無法建立附件資料夾 {}：{e}", dir.display()))?;
            for a in &n.attachments {
                std::fs::write(dir.join(&a.name), &a.data).map_err(|e| format!("無法寫入附件：{e}"))?;
                files.push(format!("note-{id}/{}", a.name));
            }
        }
        data.notes.push(Note { id, title, text: n.text.clone(), created, modified: created, attachments: files, color: None });
        rep.notes += 1;
    }

    for a in &book.anniversaries {
        let Some(date) = to_date(&a.date) else { continue };
        let (title, _) = split_title(&a.subject);
        if data.anniversaries.iter().any(|x| x.title == title && x.month == date.month() && x.day == date.day()) {
            rep.skipped_duplicates += 1;
            continue;
        }
        let id = data.new_id();
        data.anniversaries.push(Anniversary { id, title, month: date.month(), day: date.day(), year: Some(date.year()), yearly: a.yearly, color: None });
        rep.anniversaries += 1;
    }
    Ok(rep)
}

/// Converts iCalendar occurrences into planner events.
fn occ_to_event(o: &crate::ics::Occurrence, id: u64, source: Option<u64>) -> Event {
    let (date, start, end_date, end) = if o.all_day {
        // DTEND of an all-day event is exclusive.
        let last = (o.end - chrono::Duration::days(1)).date().max(o.start.date());
        (o.start.date(), None, last, None)
    } else {
        (o.start.date(), Some(o.start.time()), o.end.date().max(o.start.date()), Some(o.end.time()))
    };
    Event { id, title: o.title.clone(), date, start, end_date, end, notes: o.notes.clone(), category: String::new(), source, important: false, remind: None, uid: o.uid.clone(), color: None }
}

/// Window of dates expanded from recurring feed events.
pub fn feed_window() -> (NaiveDate, NaiveDate) {
    let t = today();
    (t - chrono::Duration::days(2 * 366), t + chrono::Duration::days(3 * 366))
}

/// Replaces the cached events of subscription `sub` with a fresh download.
pub fn apply_feed(data: &mut Data, sub: u64, occ: &[crate::ics::Occurrence]) -> usize {
    data.events.retain(|e| e.source != Some(sub));
    for o in occ {
        let id = data.new_id();
        data.events.push(occ_to_event(o, id, Some(sub)));
    }
    apply_marks(data);
    occ.len()
}

/// Copy the calendar defaults and the user's marks onto subscribed events.
pub fn apply_marks(data: &mut Data) {
    let defaults: std::collections::HashMap<u64, Option<i64>> = data.subscriptions.iter().map(|s| (s.id, s.remind)).collect();
    for e in data.events.iter_mut() {
        let Some(src) = e.source else { continue };
        let mark = e.mark_key().and_then(|k| data.sub_marks.get(&k)).cloned().unwrap_or_default();
        e.important = mark.important;
        e.color = mark.color;
        e.remind = if mark.custom_remind { mark.remind } else { defaults.get(&src).copied().flatten() };
    }
}

/// Imports an .ics file as ordinary, editable events. Returns (added, skipped).
pub fn import_ics(data: &mut Data, text: &str) -> (usize, usize) {
    let evs = crate::ics::parse(text);
    let (from, to) = feed_window();
    // Keep the whole history of one-off events, expand recurrences in the window.
    let from = from.min(NaiveDate::from_ymd_opt(1900, 1, 1).unwrap());
    let occ = crate::ics::occurrences(&evs, from, to);
    let (mut added, mut skipped) = (0, 0);
    for o in &occ {
        let ev = occ_to_event(o, 0, None);
        if data.events.iter().any(|x| x.source.is_none() && x.title == ev.title && x.date == ev.date && x.start == ev.start) {
            skipped += 1;
            continue;
        }
        let id = data.new_id();
        data.events.push(Event { id, ..ev });
        added += 1;
    }
    (added, skipped)
}

fn join_cat(a: &str, b: &str) -> String {
    [a.trim(), b.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Organizer keeps everything in one "subject"; use its first line as the
/// title and the rest as notes.
fn split_title(s: &str) -> (String, String) {
    let s = s.trim();
    match s.split_once('\n') {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (s.to_string(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_marks_survive_refresh() {
        let at = |h| NaiveDate::from_ymd_opt(2026, 12, 20).unwrap().and_hms_opt(h, 0, 0).unwrap();
        let occ = vec![
            crate::ics::Occurrence { uid: "a@google".into(), title: "牙醫".into(), notes: String::new(), all_day: false, start: at(10), end: at(11) },
            crate::ics::Occurrence { uid: "b@google".into(), title: "開會".into(), notes: String::new(), all_day: false, start: at(14), end: at(15) },
        ];
        let mut d = Data::default();
        d.subscriptions.push(Subscription { id: 7, name: "g".into(), url: String::new(), color: [0; 3], last_sync: None, last_error: String::new(), event_count: 0, remind: Some(15) });
        apply_feed(&mut d, 7, &occ);
        let a = d.events.iter().find(|e| e.uid == "a@google").unwrap().clone();
        assert_eq!(a.remind, Some(15));
        assert_eq!(a.remind_at(), Some(at(10) - chrono::Duration::minutes(15)));
        d.sub_marks.insert(a.mark_key().unwrap(), Mark { important: true, custom_remind: true, remind: Some(60), color: None });
        apply_feed(&mut d, 7, &occ); // refresh recreates the events
        let a = d.events.iter().find(|e| e.uid == "a@google").unwrap();
        let b = d.events.iter().find(|e| e.uid == "b@google").unwrap();
        assert!(a.important && a.remind == Some(60));
        assert!(!b.important && b.remind == Some(15));
        let json = serde_json::to_string(&d).unwrap();
        let back: Data = serde_json::from_str(&json).unwrap();
        assert_eq!(back.sub_marks.len(), 1);
    }

    #[test]
    fn anniversary_next() {
        let a = Anniversary { id: 1, title: "x".into(), month: 2, day: 29, year: Some(2000), yearly: true, color: None };
        let n = a.next_on_or_after(NaiveDate::from_ymd_opt(2023, 3, 1).unwrap()).unwrap();
        assert_eq!(n, NaiveDate::from_ymd_opt(2024, 2, 29).unwrap());
        assert!(a.falls_on(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()));
    }

    #[test]
    fn title_split() {
        assert_eq!(split_title("a\r\nb"), ("a".to_string(), "b".to_string()));
    }

    #[test]
    fn events_on_spans() {
        let mut d = Data::default();
        let day = |n| NaiveDate::from_ymd_opt(2024, 1, n).unwrap();
        d.events.push(Event { id: 1, title: "trip".into(), date: day(1), start: None, end_date: day(3), end: None, notes: String::new(), category: String::new(), source: None, important: false, remind: None, uid: String::new(), color: None });
        assert_eq!(d.events_on(day(2)).len(), 1);
        assert_eq!(d.events_on(day(4)).len(), 0);
    }

    #[test]
    fn json_roundtrip() {
        let mut d = Data::default();
        let id = d.new_id();
        d.notes.push(Note { id, title: "t".into(), text: "中文".into(), created: now(), modified: now(), attachments: vec![], color: None });
        let s = serde_json::to_string(&d).unwrap();
        let back: Data = serde_json::from_str(&s).unwrap();
        assert_eq!(back, d);
    }
}
