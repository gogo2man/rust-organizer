//! Export the planner's own data as dBASE III files for Lotus Organizer 97.

use crate::model::Data;
use chrono::{Datelike, NaiveDate, NaiveTime};
use or3export::dbf;
use or3export::export::ADDRESS_FIELDS;
use std::path::Path;

pub struct Summary {
    pub files: usize,
    pub lines: Vec<String>,
}

fn dt(d: NaiveDate, t: NaiveTime) -> String {
    d.and_time(t).format("%Y-%m-%d %H:%M:%S").to_string()
}

fn flag(b: bool) -> String {
    if b { "1".into() } else { "0".into() }
}

/// Calendar entries and to-dos are limited to `range` (inclusive); contacts,
/// notepad pages and anniversaries are always exported in full.
pub fn export(data: &Data, out: &Path, range: Option<(NaiveDate, NaiveDate)>, include_subscribed: bool) -> std::io::Result<Summary> {
    std::fs::create_dir_all(out)?;
    let mut s = Summary { files: 0, lines: vec![] };
    let in_range = |a: NaiveDate, b: NaiveDate| range.is_none_or(|(f, t)| a <= t && b.max(a) >= f);

    // Calendar: all-day entries use 00:00–23:55 like Organizer itself.
    let mut events: Vec<_> = data.events.iter().filter(|e| (include_subscribed || e.source.is_none()) && in_range(e.date, e.end_date)).collect();
    events.sort_by_key(|e| (e.date, e.start));
    let rows: Vec<Vec<String>> = events
        .iter()
        .map(|e| {
            let start = e.start.unwrap_or(NaiveTime::MIN);
            let end = match (e.start, e.end) {
                (_, Some(t)) => t,
                (Some(t), None) => t,
                (None, None) => NaiveTime::from_hms_opt(23, 55, 0).unwrap(),
            };
            let subject = if e.notes.trim().is_empty() { e.title.clone() } else { format!("{}／{}", e.title, e.notes.trim()) };
            vec![flag(false), e.category.clone(), dt(e.date, start), dt(e.end_date.max(e.date), end), subject, String::new(), String::new(), flag(false)]
        })
        .collect();
    let header = ["機密", "分類", "開始日、時", "結束日、時", "說明", "費用代碼", "客戶代碼", "暫訂"];
    s.files += dbf::write(&out.join("CALENDAR.DBF"), &header, &rows)?;
    s.lines.push(format!("日曆 CALENDAR.DBF：{} 筆", rows.len()));

    // To do: limited by due date when a range is given (undated items are kept only without a range).
    let todos: Vec<_> = data.todos.iter().filter(|t| range.is_none() || t.due.is_some_and(|d| in_range(d, d))).collect();
    let rows: Vec<Vec<String>> = todos
        .iter()
        .map(|t| {
            let due = t.due.map(|d| dt(d, NaiveTime::MIN)).unwrap_or_default();
            let done = t.done.map(|d| dt(d, NaiveTime::MIN)).unwrap_or_default();
            let title = if t.notes.trim().is_empty() { t.title.clone() } else { format!("{}／{}", t.title, t.notes.trim()) };
            vec![
                flag(false),
                t.category.clone(),
                due.clone(),
                due,
                title,
                String::new(),
                String::new(),
                if t.priority == 0 { String::new() } else { t.priority.to_string() },
                done,
                if t.done.is_some() { "完成".into() } else { String::new() },
            ]
        })
        .collect();
    let header = ["機密", "分類", "開始日期", "截止日期", "說明", "費用代碼", "客戶代碼", "優先順序", "完成日期", "狀態"];
    s.files += dbf::write(&out.join("TODO.DBF"), &header, &rows)?;
    s.lines.push(format!("待辦事項 TODO.DBF：{} 筆", rows.len()));

    // Address
    let mut header = vec!["機密", "分類"];
    header.extend(ADDRESS_FIELDS.iter().map(|(_, zh)| *zh));
    let rows: Vec<Vec<String>> = data
        .contacts
        .iter()
        .map(|c| {
            let mut row = vec![flag(false), c.category.clone()];
            row.extend(ADDRESS_FIELDS.iter().map(|(f, _)| {
                match *f {
                    "Title" => &c.title,
                    "FirstName" => &c.first_name,
                    "LastName" => &c.last_name,
                    "Position" => &c.position,
                    "Company" => &c.company,
                    "Address" => &c.address,
                    "Phone" => &c.phone,
                    "Fax" => &c.fax,
                    "E-mail" => &c.email,
                    "Notes" => &c.notes,
                    "Home-Address" => &c.home_address,
                    "Home-Phone" => &c.home_phone,
                    "Home-EMail" => &c.home_email,
                    "Unused 1" => &c.mobile,
                    _ => "",
                }
                .to_string()
            }));
            row
        })
        .collect();
    s.files += dbf::write(&out.join("ADDRESS.DBF"), &header, &rows)?;
    s.lines.push(format!("通訊錄 ADDRESS.DBF：{} 筆（手機放在「自訂1」欄）", rows.len()));

    // Notepad
    let rows: Vec<Vec<String>> = data
        .notes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            vec![
                flag(false),
                String::new(),
                n.title.clone(),
                n.text.clone(),
                (i + 1).to_string(),
                n.created.format("%Y-%m-%d %H:%M:%S").to_string(),
                n.attachments.join("; "),
            ]
        })
        .collect();
    let header = ["機密", "分類", "標題", "註解", "頁碼", "建立日、時", "附件"];
    s.files += dbf::write(&out.join("NOTEPAD.DBF"), &header, &rows)?;
    s.lines.push(format!("記事本 NOTEPAD.DBF：{} 頁（內文在 NOTEPAD.DBT）", rows.len()));

    // Anniversary
    let this_year = chrono::Local::now().year();
    let rows: Vec<Vec<String>> = data
        .anniversaries
        .iter()
        .filter_map(|a| {
            let y = a.year.unwrap_or(this_year);
            let d = NaiveDate::from_ymd_opt(y, a.month, a.day).or_else(|| NaiveDate::from_ymd_opt(y, a.month, 28))?;
            Some(vec![flag(false), String::new(), dt(d, NaiveTime::MIN), a.title.clone(), flag(a.yearly)])
        })
        .collect();
    let header = ["機密", "分類", "日期", "說明", "每年重複"];
    s.files += dbf::write(&out.join("ANNIV.DBF"), &header, &rows)?;
    s.lines.push(format!("紀念日 ANNIV.DBF：{} 筆", rows.len()));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BOOK_JSON=organizer-data.json cargo test -p organizer book_export -- --ignored
    #[test]
    #[ignore]
    fn export_real_book() {
        let path = std::env::var("BOOK_JSON").unwrap();
        let data: Data = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let out = std::env::temp_dir().join("book_export_test");
        let r = (NaiveDate::from_ymd_opt(2021, 3, 1).unwrap(), NaiveDate::from_ymd_opt(2021, 3, 31).unwrap());
        let s = export(&data, &out, Some(r), false).unwrap();
        println!("{} files: {:?}", s.files, s.lines);
    }
}
