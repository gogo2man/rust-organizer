//! Writers for CSV, iCalendar, vCard and per-page text files.

use or3::or3::{DateTime, Entry, Kind, Or3, Value};
use or3::rtf;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Options {
    pub out: PathBuf,
    pub big5: bool,
    pub raw: bool,
    /// Inclusive date range as yyyymmdd; dated records outside it are skipped.
    pub range: Option<(u32, u32)>,
    /// Name the table files `.TXT` (as Organizer 97's own export does) instead of `.csv`.
    pub txt: bool,
    /// Also write dBASE III .dbf files (Big5) for Organizer 97's import.
    pub dbf: bool,
}

impl Options {
    fn write_table(&self, base: &str, header: &[&str], rows: &[Vec<String>], rep: &mut Report) -> std::io::Result<()> {
        write_csv(&self.table_file(base), header, rows, self.big5)?;
        if self.dbf {
            let dir = self.out.join("dbf");
            fs::create_dir_all(&dir)?;
            rep.files += crate::dbf::write(&dir.join(format!("{}.DBF", rep.dbf_stem)), header, rows)?;
        }
        Ok(())
    }

    fn table_file(&self, base: &str) -> PathBuf {
        self.out.join(format!("{base}.{}", if self.txt { "TXT" } else { "csv" }))
    }
}

/// Parse a date as yyyymmdd; a year or month alone means its first day
/// (or last day when `end` is set).
pub fn parse_day(s: &str, end: bool) -> Result<u32, String> {
    let bad = || format!("看不懂的日期：{s}（例如 2021-03-15、2021-03 或 2021）");
    let t = s.trim();
    let parts: Vec<&str> = if t.contains(['-', '/', '.']) {
        t.split(['-', '/', '.']).collect()
    } else if t.len() == 8 {
        vec![&t[..4], &t[4..6], &t[6..]]
    } else if t.len() == 6 {
        vec![&t[..4], &t[4..]]
    } else {
        vec![t]
    };
    let nums: Vec<u32> = parts.iter().map(|p| p.trim().parse::<u32>().map_err(|_| bad())).collect::<Result<_, _>>()?;
    let (y, m, d) = match nums[..] {
        [y] => (y, if end { 12 } else { 1 }, if end { 31 } else { 1 }),
        [y, m] => (y, m, if end { days_in_month(y, m) } else { 1 }),
        [y, m, d] => (y, m, d),
        _ => return Err(bad()),
    };
    if !(1900..=2200).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return Err(bad());
    }
    Ok(y * 10000 + m * 100 + d)
}

pub fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        2 if (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}


pub fn day_key(d: &DateTime) -> u32 {
    d.year as u32 * 10000 + d.month as u32 * 100 + d.day as u32
}

/// Whether a dated record (calendar, planner, to do, calls) overlaps the range.
fn in_range(o: &Or3, e: &Entry, range: (u32, u32)) -> bool {
    let Some(s) = o.get(e, "StartDateTime").date() else { return false };
    let start = day_key(&s);
    let end = o.get(e, "EndDateTime").date().map(|d| day_key(&d)).filter(|&k| k >= start).unwrap_or(start);
    start <= range.1 && end >= range.0
}

#[derive(Default)]
pub struct Report {
    pub lines: Vec<String>,
    pub files: usize,
    /// ASCII file stem for the .dbf of the section being exported.
    dbf_stem: String,
}

fn clean(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n").trim_end().to_string()
}

pub fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let s = s.trim().trim_end_matches('.').to_string();
    let s: String = s.chars().take(60).collect();
    if s.is_empty() { "_".into() } else { s }
}

fn flag(v: &Value) -> String {
    if v.int() != 0 { "1".into() } else { "0".into() }
}

fn date(v: &Value) -> String {
    v.date().map(|d| d.fmt()).unwrap_or_default()
}

fn write_csv(path: &Path, header: &[&str], rows: &[Vec<String>], big5: bool) -> std::io::Result<()> {
    let mut w = csv::WriterBuilder::new().quote_style(csv::QuoteStyle::NonNumeric).from_writer(vec![]);
    w.write_record(header)?;
    for r in rows {
        w.write_record(r)?;
    }
    let data = w.into_inner().map_err(|e| std::io::Error::other(e.to_string()))?;
    let text = String::from_utf8_lossy(&data).replace('\n', "\r\n").replace("\r\r\n", "\r\n");
    let mut f = fs::File::create(path)?;
    if big5 {
        let (b, _, _) = encoding_rs::BIG5.encode(&text);
        f.write_all(&b)?;
    } else {
        f.write_all(b"\xEF\xBB\xBF")?;
        f.write_all(text.as_bytes())?;
    }
    Ok(())
}

// ---------- date helpers (proleptic Gregorian) ----------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub(crate) fn civil_from_days_pub(z: i64) -> (i64, i64, i64) {
    civil_from_days(z)
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn ics_date(d: &DateTime) -> String {
    format!("{:04}{:02}{:02}", d.year, d.month, d.day)
}
fn ics_datetime(d: &DateTime) -> String {
    format!("{:04}{:02}{:02}T{:02}{:02}{:02}", d.year, d.month, d.day, d.hour, d.minute, d.second)
}
fn next_day(d: &DateTime) -> String {
    let (y, m, dd) = civil_from_days(days_from_civil(d.year as i64, d.month as i64, d.day as i64) + 1);
    format!("{y:04}{m:02}{dd:02}")
}
fn now_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    let s = secs.rem_euclid(86400);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

fn is_all_day(s: &DateTime, e: Option<&DateTime>) -> bool {
    if s.hour != 0 || s.minute != 0 {
        return false;
    }
    match e {
        None => true,
        Some(e) => (e.year, e.month, e.day) == (s.year, s.month, s.day) && (e.hour, e.minute) >= (23, 55) || e == s,
    }
}

// ---------- iCalendar / vCard text ----------

fn ics_escape(s: &str) -> String {
    clean(s).replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

fn fold(line: &str, out: &mut String) {
    let mut count = 0usize;
    for ch in line.chars() {
        let n = ch.len_utf8();
        if count + n > 75 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(ch);
        count += n;
    }
    out.push_str("\r\n");
}

struct Ics {
    body: String,
    stamp: String,
}

impl Ics {
    fn new(name: &str) -> Ics {
        let mut body = String::new();
        for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//or3export//Lotus Organizer export//ZH", "CALSCALE:GREGORIAN"] {
            fold(l, &mut body);
        }
        fold(&format!("X-WR-CALNAME:{}", ics_escape(name)), &mut body);
        Ics { body, stamp: now_utc() }
    }
    fn line(&mut self, l: &str) {
        fold(l, &mut self.body);
    }
    fn finish(mut self, path: &Path) -> std::io::Result<()> {
        self.line("END:VCALENDAR");
        fs::write(path, self.body)
    }
    fn common(&mut self, o: &Or3, e: &Entry, summary: &str) {
        self.line(&format!("UID:or3-{}-{:x}@or3export", e.rec.rid, e.table));
        self.line(&format!("DTSTAMP:{}", self.stamp));
        let s = clean(summary);
        let first = s.lines().next().unwrap_or("").to_string();
        self.line(&format!("SUMMARY:{}", ics_escape(&first)));
        if s.contains('\n') {
            self.line(&format!("DESCRIPTION:{}", ics_escape(&s)));
        }
        let cats = o.get(e, "Categories").text();
        if !cats.trim().is_empty() {
            self.line(&format!("CATEGORIES:{}", ics_escape(cats.trim())));
        }
        if o.get(e, "Confidential").int() != 0 {
            self.line("CLASS:PRIVATE");
        }
    }
    fn dates(&mut self, s: &DateTime, e: Option<&DateTime>) {
        if is_all_day(s, e) {
            self.line(&format!("DTSTART;VALUE=DATE:{}", ics_date(s)));
            let end = match e {
                Some(e) if (e.year, e.month, e.day) > (s.year, s.month, s.day) && !(e.hour == 0 && e.minute == 0) => next_day(e),
                Some(e) if (e.year, e.month, e.day) > (s.year, s.month, s.day) => ics_date(e),
                _ => next_day(s),
            };
            self.line(&format!("DTEND;VALUE=DATE:{end}"));
        } else {
            self.line(&format!("DTSTART:{}", ics_datetime(s)));
            if let Some(e) = e.filter(|e| *e >= s) {
                self.line(&format!("DTEND:{}", ics_datetime(e)));
            }
        }
    }
}

fn vcard_escape(s: &str) -> String {
    ics_escape(s)
}

// ---------- per-kind exporters ----------

fn sort_by_start(o: &Or3, v: &mut [&Entry]) {
    v.sort_by_key(|e| (o.get(e, "StartDateTime").date(), e.rec.rid));
}

pub fn export_all(o: &Or3, opt: &Options) -> std::io::Result<Report> {
    fs::create_dir_all(&opt.out)?;
    let entries = o.entries();
    // Typical record flag per table, for large records that lost theirs.
    let mut typical: BTreeMap<u32, u32> = BTreeMap::new();
    for e in &entries {
        if e.rec.flag >> 24 == 0 {
            typical.entry(e.table).or_insert(e.rec.flag);
        }
    }
    let mut groups: BTreeMap<(Kind, String), Vec<&Entry>> = BTreeMap::new();
    for e in &entries {
        if let Some(k) = o.kind_of(e) {
            let name = o.section_name(e, typical.get(&e.table).copied().unwrap_or(0));
            groups.entry((k, name)).or_default().push(e);
        }
    }
    let mut rep = Report::default();
    let mut stems: BTreeMap<&str, usize> = BTreeMap::new();
    for ((kind, name), mut list) in groups {
        let base = sanitize(&name);
        let short = match kind {
            Kind::Calendar => "CALENDAR",
            Kind::Planner => "PLANNER",
            Kind::ToDo => "TODO",
            Kind::Address => "ADDRESS",
            Kind::Notepad => "NOTEPAD",
            Kind::Anniversary => "ANNIV",
            Kind::Calls => "CALLS",
        };
        let n_same = stems.entry(short).or_default();
        *n_same += 1;
        rep.dbf_stem = if *n_same == 1 { short.to_string() } else { format!("{}{}", &short[..short.len().min(7)], n_same) };
        let dated = matches!(kind, Kind::Calendar | Kind::Planner | Kind::ToDo | Kind::Calls);
        let mut skipped = 0;
        if let (Some(r), true) = (opt.range, dated) {
            let before = list.len();
            list.retain(|e| in_range(o, e, r));
            skipped = before - list.len();
        }
        let n = list.len();
        match kind {
            Kind::Calendar | Kind::Planner => {
                sort_by_start(o, &mut list);
                export_events(o, &list, &name, &base, kind, opt, &mut rep)?;
            }
            Kind::ToDo => {
                sort_by_start(o, &mut list);
                export_todo(o, &list, &name, &base, opt, &mut rep)?;
            }
            Kind::Address => {
                let cards = export_address(o, &list, &base, opt, &mut rep)?;
                rep.lines.push(format!("{name} ({}): {cards} 筆（另有 {} 張空白索引卡略過）", kind.default_name(), n - cards));
                continue;
            }
            Kind::Notepad => export_notepad(o, &mut list, &base, opt, &mut rep)?,
            Kind::Anniversary => {
                sort_by_start(o, &mut list);
                export_anniv(o, &list, &name, &base, opt, &mut rep)?;
            }
            Kind::Calls => {
                sort_by_start(o, &mut list);
                export_calls(o, &list, &base, opt, &mut rep)?;
            }
        }
        if skipped > 0 {
            rep.lines.push(format!("{name} ({}): {n} 筆（區段外 {skipped} 筆未匯出）", kind.default_name()));
        } else {
            rep.lines.push(format!("{name} ({}): {n} 筆", kind.default_name()));
        }
    }
    if opt.raw {
        export_raw(o, &entries, opt, &mut rep)?;
    }
    Ok(rep)
}

fn export_events(o: &Or3, list: &[&Entry], name: &str, base: &str, kind: Kind, opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    let mut header = vec!["機密", "分類", "開始日、時", "結束日、時", "說明", "費用代碼", "客戶代碼", "暫訂"];
    if kind == Kind::Planner {
        header = vec!["機密", "分類", "開始日、時", "結束日、時", "說明", "列"];
    }
    let mut rows = vec![];
    let mut ics = Ics::new(name);
    for e in list {
        let subject = o.get(e, "Subject").text();
        let mut row = vec![
            flag(&o.get(e, "Confidential")),
            o.get(e, "Categories").text(),
            date(&o.get(e, "StartDateTime")),
            date(&o.get(e, "EndDateTime")),
            clean(&subject),
        ];
        if kind == Kind::Planner {
            row.push(o.get(e, "Row").text());
        } else {
            row.push(o.get(e, "OrgCostCode").text());
            row.push(o.get(e, "OrgCostRate").text());
            row.push(flag(&o.get(e, "OrgPenciledIn")));
        }
        rows.push(row);
        if let Some(s) = o.get(e, "StartDateTime").date() {
            ics.line("BEGIN:VEVENT");
            ics.common(o, e, &subject);
            ics.dates(&s, o.get(e, "EndDateTime").date().as_ref());
            if o.get(e, "OrgPenciledIn").int() != 0 {
                ics.line("STATUS:TENTATIVE");
            }
            ics.line("END:VEVENT");
        }
    }
    opt.write_table(base, &header, &rows, rep)?;
    ics.finish(&opt.out.join(format!("{base}.ics")))?;
    rep.files += 2;
    Ok(())
}

fn export_todo(o: &Or3, list: &[&Entry], name: &str, base: &str, opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    let header = ["機密", "分類", "開始日期", "截止日期", "說明", "費用代碼", "客戶代碼", "優先順序", "完成日期", "狀態"];
    let mut rows = vec![];
    let mut ics = Ics::new(name);
    for e in list {
        let subject = o.get(e, "Subject").text();
        let done = o.get(e, "Completion").date();
        rows.push(vec![
            flag(&o.get(e, "Confidential")),
            o.get(e, "Categories").text(),
            date(&o.get(e, "StartDateTime")),
            date(&o.get(e, "EndDateTime")),
            clean(&subject),
            o.get(e, "OrgCostCode").text(),
            o.get(e, "OrgCostRate").text(),
            o.get(e, "Priority").text(),
            done.map(|d| d.fmt()).unwrap_or_default(),
            o.get(e, "Status").text(),
        ]);
        ics.line("BEGIN:VTODO");
        ics.common(o, e, &subject);
        if let Some(s) = o.get(e, "StartDateTime").date() {
            ics.line(&format!("DTSTART:{}", ics_datetime(&s)));
        }
        if let Some(d) = o.get(e, "EndDateTime").date() {
            ics.line(&format!("DUE:{}", ics_datetime(&d)));
        }
        let pr = o.get(e, "Priority").int();
        if (1..=9).contains(&pr) {
            ics.line(&format!("PRIORITY:{pr}"));
        }
        if let Some(d) = done {
            ics.line(&format!("COMPLETED:{}", ics_datetime(&d)));
            ics.line("STATUS:COMPLETED");
        } else {
            ics.line("STATUS:NEEDS-ACTION");
        }
        ics.line("END:VTODO");
    }
    opt.write_table(base, &header, &rows, rep)?;
    ics.finish(&opt.out.join(format!("{base}.ics")))?;
    rep.files += 2;
    Ok(())
}

pub const ADDRESS_FIELDS: &[(&str, &str)] = &[
    ("Title", "稱謂"),
    ("FirstName", "名"),
    ("LastName", "姓"),
    ("Position", "職稱"),
    ("Company", "公司"),
    ("Address", "地址"),
    ("City", "城市"),
    ("State", "州/省"),
    ("Zip", "郵遞區號"),
    ("Country", "國家"),
    ("Phone", "電話"),
    ("Extn", "分機"),
    ("Fax", "傳真"),
    ("E-mail", "電子郵件"),
    ("Notes", "備註"),
    ("Home-Position", "住家-職稱"),
    ("Home-Company", "住家-公司"),
    ("Home-Address", "住家-地址"),
    ("Home-City", "住家-城市"),
    ("Home-State", "住家-州/省"),
    ("Home-Zip", "住家-郵遞區號"),
    ("Home-Country", "住家-國家"),
    ("Home-Phone", "住家-電話"),
    ("Home-Extn", "住家-分機"),
    ("Home-Fax", "住家-傳真"),
    ("Home-EMail", "住家-電子郵件"),
    ("Home-Notes", "住家-備註"),
    ("Unused 1", "自訂1"),
    ("Unused 2", "自訂2"),
    ("Home-Unused1", "住家-自訂1"),
    ("Home-Unused2", "住家-自訂2"),
];

fn export_address(o: &Or3, list: &[&Entry], base: &str, opt: &Options, rep: &mut Report) -> std::io::Result<usize> {
    let mut header = vec!["機密", "分類"];
    header.extend(ADDRESS_FIELDS.iter().map(|(_, zh)| *zh));
    let mut rows = vec![];
    let mut vcf = String::new();
    let mut cards = 0;
    for e in list {
        let g = |n: &str| clean(&o.get(e, n).text());
        let vals: Vec<String> = ADDRESS_FIELDS.iter().map(|(f, _)| g(f)).collect();
        if vals.iter().all(|v| v.trim().is_empty()) {
            continue; // Organizer keeps blank placeholder cards for the A–Z tabs.
        }
        let mut row = vec![flag(&o.get(e, "Confidential")), o.get(e, "Categories").text()];
        row.extend(vals);
        rows.push(row);
        cards += 1;
        let mut lines = vec!["BEGIN:VCARD".to_string(), "VERSION:3.0".to_string()];
        let (first, last, company) = (g("FirstName"), g("LastName"), g("Company"));
        lines.push(format!("N:{};{};;{};", vcard_escape(&last), vcard_escape(&first), vcard_escape(&g("Title"))));
        let fnm = [last.as_str(), first.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("");
        lines.push(format!("FN:{}", vcard_escape(if fnm.is_empty() { &company } else { &fnm })));
        if !company.is_empty() {
            lines.push(format!("ORG:{}", vcard_escape(&company)));
        }
        if !g("Position").is_empty() {
            lines.push(format!("TITLE:{}", vcard_escape(&g("Position"))));
        }
        for (pre, typ) in [("", "WORK"), ("Home-", "HOME")] {
            let a = |n: &str| g(&format!("{pre}{n}"));
            if [a("Address"), a("City"), a("State"), a("Zip"), a("Country")].iter().any(|s| !s.is_empty()) {
                lines.push(format!(
                    "ADR;TYPE={typ}:;;{};{};{};{};{}",
                    vcard_escape(&a("Address")),
                    vcard_escape(&a("City")),
                    vcard_escape(&a("State")),
                    vcard_escape(&a("Zip")),
                    vcard_escape(&a("Country"))
                ));
            }
            let tel = a("Phone");
            if !tel.is_empty() {
                let ext = a("Extn");
                let t = if ext.is_empty() { tel } else { format!("{tel} ext. {ext}") };
                lines.push(format!("TEL;TYPE={typ},VOICE:{}", vcard_escape(&t)));
            }
            if !a("Fax").is_empty() {
                lines.push(format!("TEL;TYPE={typ},FAX:{}", vcard_escape(&a("Fax"))));
            }
        }
        for m in [g("E-mail"), g("Home-EMail")] {
            if !m.is_empty() {
                lines.push(format!("EMAIL;TYPE=INTERNET:{}", vcard_escape(&m)));
            }
        }
        let notes: Vec<String> = [g("Notes"), g("Home-Notes")].into_iter().filter(|s| !s.is_empty()).collect();
        if !notes.is_empty() {
            lines.push(format!("NOTE:{}", vcard_escape(&notes.join("\n"))));
        }
        let cats = o.get(e, "Categories").text();
        if !cats.trim().is_empty() {
            lines.push(format!("CATEGORIES:{}", vcard_escape(cats.trim())));
        }
        lines.push("END:VCARD".into());
        for l in lines {
            fold(&l, &mut vcf);
        }
    }
    opt.write_table(base, &header, &rows, rep)?;
    rep.files += 1;
    if cards > 0 {
        fs::write(opt.out.join(format!("{base}.vcf")), vcf)?;
        rep.files += 1;
    }
    Ok(cards)
}

fn export_notepad(o: &Or3, list: &mut Vec<&Entry>, base: &str, opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    list.sort_by_key(|e| (o.get(e, "Sequence").int(), e.rec.rid));
    let dir = opt.out.join(base);
    fs::create_dir_all(&dir)?;
    let header = ["機密", "分類", "標題", "註解", "頁碼", "建立日、時", "附件"];
    let mut rows = vec![];
    for e in list.iter() {
        let title = clean(&o.get(e, "Page Title").text());
        let seq = o.get(e, "Sequence").int();
        let stem = format!("{:03}_{}", seq, sanitize(if title.is_empty() { "untitled" } else { &title }));
        let mut text = String::new();
        let mut attachments = vec![];
        if let Value::Blob(b) = o.get(e, "Page Note") {
            if rtf::is_rtf(b) {
                fs::write(dir.join(format!("{stem}.rtf")), b)?;
                rep.files += 1;
            }
            let c = or3::book::note_content(b);
            for a in &c.attachments {
                let fname = format!("{stem}_{}", a.name);
                fs::write(dir.join(&fname), &a.data)?;
                rep.files += 1;
                attachments.push(fname);
            }
            text = c.text;
        }
        fs::write(dir.join(format!("{stem}.txt")), format!("\u{feff}{}\r\n\r\n{}\r\n", title, text.replace('\n', "\r\n")))?;
        rep.files += 1;
        rows.push(vec![
            flag(&o.get(e, "Confidential")),
            o.get(e, "Categories").text(),
            title,
            text,
            seq.to_string(),
            date(&o.get(e, "Creation Date")),
            attachments.join("; "),
        ]);
    }
    opt.write_table(base, &header, &rows, rep)?;
    rep.files += 1;
    Ok(())
}

fn export_anniv(o: &Or3, list: &[&Entry], name: &str, base: &str, opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    let header = ["機密", "分類", "日期", "說明", "每年重複"];
    let mut rows = vec![];
    let mut ics = Ics::new(name);
    for e in list {
        let subject = o.get(e, "Subject").text();
        let yearly = o.get(e, "Repeated Yearly").int() != 0;
        rows.push(vec![
            flag(&o.get(e, "Confidential")),
            o.get(e, "Categories").text(),
            date(&o.get(e, "StartDateTime")),
            clean(&subject),
            if yearly { "1".into() } else { "0".into() },
        ]);
        if let Some(s) = o.get(e, "StartDateTime").date() {
            ics.line("BEGIN:VEVENT");
            ics.common(o, e, &subject);
            ics.line(&format!("DTSTART;VALUE=DATE:{}", ics_date(&s)));
            ics.line(&format!("DTEND;VALUE=DATE:{}", next_day(&s)));
            if yearly {
                ics.line("RRULE:FREQ=YEARLY");
            }
            ics.line("END:VEVENT");
        }
    }
    opt.write_table(base, &header, &rows, rep)?;
    ics.finish(&opt.out.join(format!("{base}.ics")))?;
    rep.files += 2;
    Ok(())
}

fn export_calls(o: &Or3, list: &[&Entry], base: &str, opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    let header = ["機密", "分類", "開始日、時", "結束日、時", "說明", "電話號碼", "姓名", "姓名2", "公司", "狀態", "已完成"];
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|e| {
            vec![
                flag(&o.get(e, "Confidential")),
                o.get(e, "Categories").text(),
                date(&o.get(e, "StartDateTime")),
                date(&o.get(e, "EndDateTime")),
                clean(&o.get(e, "Subject").text()),
                o.get(e, "TelephoneNumber").text(),
                o.get(e, "Name1").text(),
                o.get(e, "Name2").text(),
                o.get(e, "Company").text(),
                o.get(e, "Status").text(),
                flag(&o.get(e, "Completed")),
            ]
        })
        .collect();
    opt.write_table(base, &header, &rows, rep)?;
    rep.files += 1;
    Ok(())
}

/// Every field of every recognised table, for troubleshooting.
fn export_raw(o: &Or3, entries: &[Entry], opt: &Options, rep: &mut Report) -> std::io::Result<()> {
    let dir = opt.out.join("raw");
    fs::create_dir_all(&dir)?;
    for t in o.tables.values() {
        let list: Vec<&Entry> = entries.iter().filter(|e| e.table == t.id).collect();
        if list.is_empty() {
            continue;
        }
        let mut header: Vec<String> = vec!["_offset".into(), "_flag".into(), "_record_id".into()];
        header.extend(t.fields.iter().map(|f| f.name.trim().to_string()));
        let rows: Vec<Vec<String>> = list
            .iter()
            .map(|e| {
                let mut r = vec![format!("{:#x}", e.rec.off), format!("{:#x}", e.rec.flag), e.rec.rid.to_string()];
                r.extend(t.fields.iter().map(|f| o.value(&e.rec, f).text()));
                r
            })
            .collect();
        let h: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
        let kind = t.kind.map(|k| k.default_name()).unwrap_or("table");
        write_csv(&dir.join(format!("{}_{:x}.csv", sanitize(kind), t.id)), &h, &rows, false)?;
        rep.files += 1;
    }
    let mut schema = String::new();
    for t in o.tables.values() {
        schema.push_str(&format!("table {:#x} {:?}\n", t.id, t.kind));
        for f in &t.fields {
            schema.push_str(&format!("  #{:<3} type {:<3} flags {:#04x} size {:<5} offset {:<4} {}\n", f.idx, f.typ, f.flags, f.size, f.off, f.name));
        }
    }
    fs::write(dir.join("schema.txt"), schema)?;
    rep.files += 1;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip() {
        for (y, m, d) in [(2020, 2, 29), (1999, 12, 31), (2024, 1, 1)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        let dt = DateTime { year: 2020, month: 2, day: 28, hour: 0, minute: 0, second: 0 };
        assert_eq!(next_day(&dt), "20200229");
    }

    #[test]
    fn folding_is_utf8_safe() {
        let mut out = String::new();
        fold(&format!("SUMMARY:{}", "中".repeat(40)), &mut out);
        for l in out.split("\r\n") {
            assert!(l.len() <= 75);
        }
    }

    #[test]
    fn escape() {
        assert_eq!(ics_escape("a,b;c\\d\r\ne"), "a\\,b\\;c\\\\d\\ne");
        assert_eq!(sanitize("a/b:c?"), "a_b_c_");
    }
}
