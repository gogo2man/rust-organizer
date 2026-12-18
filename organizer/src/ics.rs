//! Minimal iCalendar (RFC 5545) reader for Google Calendar feeds and .ics files:
//! time zones, all-day events, and the common recurrence rules.

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Date(NaiveDate),
    Floating(NaiveDateTime),
    Utc(NaiveDateTime),
    Zoned(NaiveDateTime, Tz),
}

impl When {
    pub fn is_date(&self) -> bool {
        matches!(self, When::Date(_))
    }
    /// Local wall-clock time of this instant (dates map to midnight).
    pub fn local(&self) -> NaiveDateTime {
        match self {
            When::Date(d) => d.and_time(NaiveTime::MIN),
            When::Floating(t) => *t,
            When::Utc(t) => Utc.from_utc_datetime(t).with_timezone(&Local).naive_local(),
            When::Zoned(t, tz) => match tz.from_local_datetime(t).earliest() {
                Some(z) => z.with_timezone(&Local).naive_local(),
                None => *t,
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VEvent {
    pub uid: String,
    pub summary: String,
    pub description: String,
    pub location: String,
    pub start: Option<When>,
    pub end: Option<When>,
    pub duration: Option<Duration>,
    pub rrule: Option<String>,
    pub exdates: Vec<When>,
    pub rdates: Vec<When>,
    pub recurrence_id: Option<When>,
    pub cancelled: bool,
}

/// One concrete occurrence in local time.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    pub uid: String,
    pub title: String,
    pub notes: String,
    pub all_day: bool,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_when(params: &str, value: &str) -> Option<When> {
    let value = value.trim();
    let is_date = params.to_ascii_uppercase().contains("VALUE=DATE") && !params.to_ascii_uppercase().contains("VALUE=DATE-TIME") || value.len() == 8;
    if is_date {
        return NaiveDate::parse_from_str(&value[..8.min(value.len())], "%Y%m%d").ok().map(When::Date);
    }
    let (v, utc) = match value.strip_suffix('Z') {
        Some(v) => (v, true),
        None => (value, false),
    };
    let t = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").or_else(|_| NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M")).ok()?;
    if utc {
        return Some(When::Utc(t));
    }
    let tzid = params.split(';').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.eq_ignore_ascii_case("TZID").then(|| v.trim_matches('"').to_string())
    });
    match tzid.and_then(|z| z.parse::<Tz>().ok()) {
        Some(tz) => Some(When::Zoned(t, tz)),
        None => Some(When::Floating(t)),
    }
}

fn parse_duration(v: &str) -> Option<Duration> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.trim_start_matches('+')),
    };
    let v = v.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut num = String::new();
    for c in v.chars() {
        match c {
            '0'..='9' => num.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match c {
                    'W' => Duration::weeks(n),
                    'D' => Duration::days(n),
                    'H' => Duration::hours(n),
                    'M' => Duration::minutes(n),
                    _ => Duration::seconds(n),
                };
            }
            _ => return None,
        }
    }
    Some(if neg { -total } else { total })
}

/// Parses all VEVENTs in an iCalendar text.
pub fn parse(text: &str) -> Vec<VEvent> {
    // Unfold continuation lines.
    let mut lines: Vec<String> = vec![];
    for raw in text.split('\n') {
        let l = raw.trim_end_matches('\r');
        if (l.starts_with(' ') || l.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&l[1..]);
        } else {
            lines.push(l.to_string());
        }
    }
    let mut out = vec![];
    let mut cur: Option<VEvent> = None;
    let mut depth = 0; // nested components inside VEVENT (VALARM)
    for l in lines {
        let Some((head, value)) = l.split_once(':') else { continue };
        let (name, params) = match head.split_once(';') {
            Some((n, p)) => (n.to_ascii_uppercase(), p.to_string()),
            None => (head.to_ascii_uppercase(), String::new()),
        };
        match (name.as_str(), value.trim().to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => {
                cur = Some(VEvent::default());
                depth = 0;
                continue;
            }
            ("BEGIN", _) if cur.is_some() => {
                depth += 1;
                continue;
            }
            ("END", "VEVENT") => {
                if let Some(e) = cur.take() {
                    out.push(e);
                }
                continue;
            }
            ("END", _) if cur.is_some() => {
                depth -= 1;
                continue;
            }
            _ => {}
        }
        let Some(e) = cur.as_mut() else { continue };
        if depth > 0 {
            continue;
        }
        match name.as_str() {
            "UID" => e.uid = value.trim().to_string(),
            "SUMMARY" => e.summary = unescape(value),
            "DESCRIPTION" => e.description = unescape(value),
            "LOCATION" => e.location = unescape(value),
            "DTSTART" => e.start = parse_when(&params, value),
            "DTEND" => e.end = parse_when(&params, value),
            "DURATION" => e.duration = parse_duration(value),
            "RRULE" => e.rrule = Some(value.trim().to_string()),
            "EXDATE" => e.exdates.extend(value.split(',').filter_map(|v| parse_when(&params, v))),
            "RDATE" => e.rdates.extend(value.split(',').filter_map(|v| parse_when(&params, v))),
            "RECURRENCE-ID" => e.recurrence_id = parse_when(&params, value),
            "STATUS" => e.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }
    out
}

fn add_months(d: NaiveDate, n: i32) -> Option<NaiveDate> {
    let m0 = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1)
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

/// Days of month `first` (the 1st) matching BYDAY entries like `MO`, `2TU`, `-1FR`.
fn month_bydays(first: NaiveDate, byday: &[(i32, Weekday)]) -> Vec<NaiveDate> {
    let mut days = vec![];
    let next = add_months(first, 1).unwrap_or(first);
    let all: Vec<NaiveDate> = first.iter_days().take_while(|d| *d < next).collect();
    for (n, wd) in byday {
        let hits: Vec<NaiveDate> = all.iter().copied().filter(|d| d.weekday() == *wd).collect();
        match *n {
            0 => days.extend(hits),
            n if n > 0 => days.extend(hits.get(n as usize - 1)),
            n => days.extend(hits.len().checked_sub((-n) as usize).and_then(|i| hits.get(i))),
        }
    }
    days.sort();
    days.dedup();
    days
}

/// Expands every event into occurrences that overlap [from, to).
pub fn occurrences(events: &[VEvent], from: NaiveDate, to: NaiveDate) -> Vec<Occurrence> {
    let from_t = from.and_time(NaiveTime::MIN);
    let to_t = to.and_time(NaiveTime::MIN);
    // Instances replaced by a RECURRENCE-ID override.
    let overridden: HashSet<(String, NaiveDateTime)> =
        events.iter().filter_map(|e| Some((e.uid.clone(), e.recurrence_id.as_ref()?.local()))).collect();
    let mut out = vec![];
    for e in events {
        let Some(start) = e.start.as_ref() else { continue };
        if e.cancelled {
            continue;
        }
        let all_day = start.is_date();
        let s0 = start.local();
        let dur = match (&e.end, e.duration) {
            (Some(end), _) => end.local() - s0,
            (None, Some(d)) => d,
            (None, None) => if all_day { Duration::days(1) } else { Duration::zero() },
        };
        let dur = dur.max(Duration::zero());
        let title = if e.summary.trim().is_empty() { "(無標題)".to_string() } else { e.summary.trim().to_string() };
        let notes = [e.location.trim(), e.description.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        let exdates: HashSet<NaiveDateTime> = e.exdates.iter().map(|w| w.local()).collect();
        let exdays: HashSet<NaiveDate> = e.exdates.iter().filter(|w| w.is_date()).map(|w| w.local().date()).collect();
        let mut push = |s: NaiveDateTime| {
            if exdates.contains(&s) || exdays.contains(&s.date()) {
                return;
            }
            if e.recurrence_id.is_none() && e.rrule.is_some() && overridden.contains(&(e.uid.clone(), s)) {
                return;
            }
            let end = s + dur;
            if end > from_t || (dur.is_zero() && s >= from_t) {
                if s < to_t {
                    out.push(Occurrence { uid: e.uid.clone(), title: title.clone(), notes: notes.clone(), all_day, start: s, end });
                }
            }
        };
        let Some(rule) = e.rrule.as_ref().filter(|_| e.recurrence_id.is_none()) else {
            push(s0);
            for r in &e.rdates {
                push(r.local());
            }
            continue;
        };
        let mut freq = "";
        let mut interval: i64 = 1;
        let mut count: Option<usize> = None;
        let mut until: Option<NaiveDateTime> = None;
        let mut byday: Vec<(i32, Weekday)> = vec![];
        let mut bymonthday: Vec<i32> = vec![];
        let mut bymonth: Vec<u32> = vec![];
        for part in rule.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = match v.to_ascii_uppercase().as_str() {
                        "DAILY" => "D",
                        "WEEKLY" => "W",
                        "MONTHLY" => "M",
                        "YEARLY" => "Y",
                        _ => "",
                    }
                }
                "INTERVAL" => interval = v.parse().unwrap_or(1).max(1),
                "COUNT" => count = v.parse().ok(),
                "UNTIL" => {
                    until = parse_when("", v).map(|w| match w {
                        When::Date(d) => d.and_hms_opt(23, 59, 59).unwrap(),
                        other => other.local(),
                    })
                }
                "BYDAY" => {
                    for d in v.split(',') {
                        let d = d.trim().to_ascii_uppercase();
                        let (n, w) = d.split_at(d.len().saturating_sub(2));
                        if let Some(w) = weekday(w) {
                            byday.push((n.parse().unwrap_or(0), w));
                        }
                    }
                }
                "BYMONTHDAY" => bymonthday = v.split(',').filter_map(|x| x.parse().ok()).collect(),
                "BYMONTH" => bymonth = v.split(',').filter_map(|x| x.parse().ok()).collect(),
                _ => {}
            }
        }
        if freq.is_empty() {
            push(s0);
            continue;
        }
        let time = s0.time();
        let mut emitted = 0usize;
        let mut done = false;
        let mut emit = |d: NaiveDate, push: &mut dyn FnMut(NaiveDateTime)| -> bool {
            let s = d.and_time(time);
            if s < s0 {
                return false;
            }
            if until.is_some_and(|u| s > u) || count.is_some_and(|c| emitted >= c) || s >= to_t {
                return true;
            }
            emitted += 1;
            push(s);
            false
        };
        let mut step: i64 = 0;
        while !done && step < 20000 {
            let cands: Vec<NaiveDate> = match freq {
                "D" => vec![s0.date() + Duration::days(step * interval)],
                "W" => {
                    let monday = s0.date() - Duration::days(s0.weekday().num_days_from_monday() as i64) + Duration::weeks(step * interval);
                    let mut days: Vec<NaiveDate> = if byday.is_empty() {
                        vec![monday + Duration::days(s0.weekday().num_days_from_monday() as i64)]
                    } else {
                        byday.iter().map(|(_, w)| monday + Duration::days(w.num_days_from_monday() as i64)).collect()
                    };
                    days.sort();
                    days.dedup();
                    days
                }
                "M" => {
                    let Some(first) = add_months(s0.date().with_day(1).unwrap(), (step * interval) as i32) else { break };
                    if !byday.is_empty() {
                        month_bydays(first, &byday)
                    } else {
                        let days = if bymonthday.is_empty() { vec![s0.day() as i32] } else { bymonthday.clone() };
                        let last = add_months(first, 1).map(|n| (n - Duration::days(1)).day() as i32).unwrap_or(28);
                        let mut v: Vec<NaiveDate> = days
                            .iter()
                            .filter_map(|&d| {
                                let d = if d < 0 { last + 1 + d } else { d };
                                NaiveDate::from_ymd_opt(first.year(), first.month(), d as u32)
                            })
                            .collect();
                        v.sort();
                        v
                    }
                }
                _ => {
                    let y = s0.year() + (step * interval) as i32;
                    let months = if bymonth.is_empty() { vec![s0.month()] } else { bymonth.clone() };
                    let mut v = vec![];
                    for m in months {
                        let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) else { continue };
                        if !byday.is_empty() {
                            v.extend(month_bydays(first, &byday));
                        } else {
                            v.extend(NaiveDate::from_ymd_opt(y, m, s0.day()));
                        }
                    }
                    v.sort();
                    v
                }
            };
            for d in cands {
                if emit(d, &mut push) {
                    done = true;
                    break;
                }
            }
            step += 1;
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start));
    out
}

/// Google shows "webcal://" links; fetch them over HTTPS.
pub fn normalize_url(url: &str) -> String {
    let u = url.trim();
    match u.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => u.to_string(),
    }
}

pub fn fetch(url: &str) -> Result<String, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let url = normalize_url(url);
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("網址要以 https:// 開頭".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).build().into();
    let mut resp = agent.get(&url).call().map_err(|e| format!("下載失敗：{e}"))?;
    let text = resp.body_mut().with_config().limit(50 * 1024 * 1024).read_to_string().map_err(|e| format!("讀取失敗：{e}"))?;
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("這個網址傳回的不是 iCal 日曆資料（請確認是「iCal 格式的私人網址」）".into());
    }
    Ok(text)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    const SAMPLE: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20240105\r\nDTEND;VALUE=DATE:20240106\r\nSUMMARY:全天\\, 測試\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART;TZID=Asia/Taipei:20240101T090000\r\nDTEND;TZID=Asia/Taipei:20240101T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5\r\nEXDATE;TZID=Asia/Taipei:20240103T090000\r\nSUMMARY:週會\r\nBEGIN:VALARM\r\nSUMMARY:not me\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nRECURRENCE-ID;TZID=Asia/Taipei:20240108T090000\r\nDTSTART;TZID=Asia/Taipei:20240108T140000\r\nDTEND;TZID=Asia/Taipei:20240108T150000\r\nSUMMARY:週會(改時間)\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:c\r\nDTSTART;VALUE=DATE:20200229\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:生日\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:e\r\nDTSTART;TZID=Asia/Taipei:20240131T080000\r\nDURATION:PT30M\r\nRRULE:FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20240430T000000Z\r\nSUMMARY:月底\r\n DESCRIPTION 折行\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn parse_and_expand() {
        let ev = parse(SAMPLE);
        assert_eq!(ev.len(), 5);
        assert_eq!(ev[0].summary, "全天, 測試");
        assert_eq!(ev[4].summary, "月底DESCRIPTION 折行");
        let occ = occurrences(&ev, d(2024, 1, 1), d(2024, 12, 31));
        let titles = |t: &str| occ.iter().filter(|o| o.title == t).map(|o| o.start.date()).collect::<Vec<_>>();
        // COUNT=5 → Jan 1,3,8,10,15; Jan 3 excluded; Jan 8 overridden.
        assert_eq!(titles("週會"), vec![d(2024, 1, 1), d(2024, 1, 10), d(2024, 1, 15)]);
        assert_eq!(titles("週會(改時間)"), vec![d(2024, 1, 8)]);
        assert_eq!(titles("生日"), vec![d(2024, 2, 29)]);
        // Last Friday of Jan–Apr 2024 (Jan 26 is before DTSTART Jan 31).
        assert_eq!(titles("月底DESCRIPTION 折行"), vec![d(2024, 2, 23), d(2024, 3, 29), d(2024, 4, 26)]);
        let all_day = occ.iter().find(|o| o.uid == "a").unwrap();
        assert!(all_day.all_day);
        assert_eq!(all_day.end - all_day.start, Duration::days(1));
    }

    #[test]
    fn webcal() {
        assert_eq!(normalize_url(" webcal://x/y.ics"), "https://x/y.ics");
        assert_eq!(parse_duration("P1DT2H"), Some(Duration::hours(26)));
    }
}

#[cfg(test)]
mod net_tests {
    #[test]
    #[ignore]
    fn fetch_url() {
        let url = std::env::var("ICS_URL").unwrap();
        let text = super::fetch(&url).unwrap();
        let ev = super::parse(&text);
        eprintln!("events parsed: {}", ev.len());
        assert!(!ev.is_empty());
    }
}
