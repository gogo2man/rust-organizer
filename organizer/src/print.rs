//! Printable HTML pages. The page is opened in the default browser, which
//! shows its print dialog automatically.

use crate::lunar;
use crate::model::{Data, Event};
use chrono::{Datelike, Duration, NaiveDate, Weekday};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Week,
    Month,
    List,
    Todos,
    Contacts,
    Note,
}

pub const WHATS: &[(What, &str)] = &[
    (What::Week, "這一週（週計畫）"),
    (What::Month, "這個月（月曆）"),
    (What::List, "一段日期的行程清單"),
    (What::Todos, "待辦事項"),
    (What::Contacts, "通訊錄"),
    (What::Note, "目前的記事本頁"),
];

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const WEEKDAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

fn wd(d: NaiveDate) -> &'static str {
    WEEKDAYS[d.weekday().num_days_from_monday() as usize]
}

fn event_html(e: &Event) -> String {
    let time = e.start.map(|t| format!("<span class=t>{}</span> ", t.format("%H:%M"))).unwrap_or_default();
    let star = if e.important { "<span class=imp>★</span>" } else { "" };
    let cls = if e.important { " class=impev" } else { "" };
    format!("<div{cls}>{star}{time}{}</div>", esc(&e.title))
}

fn day_head(d: NaiveDate) -> String {
    let l = lunar::lunar(d).map(|l| match l.festival {
        Some(f) => format!("<span class=lunar>{}{}　<b>{}</b></span>", l.month, l.day, f),
        None => format!("<span class=lunar>{}{}</span>", l.month, l.day),
    });
    let red = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
    format!(
        "<span class='num{}'>{}</span> <span class=wd>星期{}</span> {}",
        if red { " red" } else { "" },
        d.day(),
        wd(d),
        l.unwrap_or_default()
    )
}

fn day_items(data: &Data, d: NaiveDate) -> String {
    let mut s = String::new();
    for a in data.anniversaries.iter().filter(|a| a.falls_on(d)) {
        s.push_str(&format!("<div class=anniv>🎂 {}</div>", esc(&a.title)));
    }
    for e in data.events_on(d) {
        s.push_str(&event_html(e));
    }
    s
}

const CSS: &str = r#"
body{font-family:"Microsoft JhengHei","微軟正黑體","PMingLiU",sans-serif;color:#222;margin:16px}
h1{font-size:20px;margin:0 0 8px}
.bar{background:#f4efe2;padding:8px;margin-bottom:12px;border-radius:6px}
.bar button{font-size:16px;padding:4px 16px}
table{border-collapse:collapse;width:100%}
td,th{border:1px solid #999;vertical-align:top;padding:4px;font-size:12px}
th{background:#eee}
.num{font-size:18px;font-weight:bold}.red{color:#b22}
.wd{color:#666}.lunar{color:#888;font-size:11px;float:right}.lunar b{color:#b22}
.t{color:#246}.imp{color:#c00;font-weight:bold}.impev{color:#a00;font-weight:bold}
.anniv{color:#b22}
.week td{height:120px}
.month td{height:95px;width:14.28%}.month .out{color:#aaa}
.list .day{margin-top:8px;border-bottom:1px solid #999;font-weight:bold}
.note{white-space:pre-wrap;font-size:13px;line-height:1.6}
@media print{.bar{display:none}body{margin:0}}
"#;

fn page(title: &str, body: &str, landscape: bool) -> String {
    format!(
        "<!DOCTYPE html><html lang=zh-Hant><head><meta charset=utf-8><title>{t}</title><style>{CSS}@page{{size:A4 {o};margin:12mm}}</style></head><body>\
<div class=bar><button onclick='window.print()'>🖨 列印</button>　如果沒有自動出現列印視窗，請按這個按鈕或 Ctrl+P。</div>\
<h1>{t}</h1>{body}<script>window.addEventListener('load',()=>setTimeout(()=>window.print(),400));</script></body></html>",
        t = esc(title),
        o = if landscape { "landscape" } else { "portrait" }
    )
}

pub fn render(data: &Data, what: What, day: NaiveDate, range: (NaiveDate, NaiveDate), note: Option<u64>) -> String {
    match what {
        What::Week => {
            let monday = day - Duration::days(day.weekday().num_days_from_monday() as i64);
            let mut b = String::from("<table class=week>");
            for i in 0..7 {
                let d = monday + Duration::days(i);
                b.push_str(&format!("<tr><td style='width:28%'>{}</td><td>{}</td></tr>", day_head(d), day_items(data, d)));
            }
            b.push_str("</table>");
            let sunday = monday + Duration::days(6);
            page(&format!("週計畫　{} ～ {}", monday.format("%Y/%m/%d"), sunday.format("%m/%d")), &b, false)
        }
        What::Month => {
            let first = day.with_day(1).unwrap();
            let start = first - Duration::days(first.weekday().num_days_from_sunday() as i64);
            let next = if first.month() == 12 { NaiveDate::from_ymd_opt(first.year() + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1).unwrap() };
            let weeks = ((next - start).num_days() + 6) / 7;
            let mut b = String::from("<table class=month><tr>");
            for n in ["日", "一", "二", "三", "四", "五", "六"] {
                b.push_str(&format!("<th>{n}</th>"));
            }
            b.push_str("</tr>");
            for w in 0..weeks {
                b.push_str("<tr>");
                for k in 0..7 {
                    let d = start + Duration::days(w * 7 + k);
                    if d.month() == first.month() {
                        b.push_str(&format!("<td>{}{}</td>", day_head(d), day_items(data, d)));
                    } else {
                        b.push_str(&format!("<td class=out>{}</td>", d.day()));
                    }
                }
                b.push_str("</tr>");
            }
            b.push_str("</table>");
            page(&format!("{}年{}月", first.year(), first.month()), &b, true)
        }
        What::List => {
            let (a, z) = range;
            let mut b = String::from("<div class=list>");
            let mut d = a;
            while d <= z {
                let items = day_items(data, d);
                if !items.is_empty() {
                    b.push_str(&format!("<div class=day>{} {}</div>{items}", d.format("%Y-%m-%d"), day_head(d)));
                }
                d += Duration::days(1);
            }
            b.push_str("</div>");
            page(&format!("行程清單　{} ～ {}", a.format("%Y/%m/%d"), z.format("%Y/%m/%d")), &b, false)
        }
        What::Todos => {
            let mut todos: Vec<_> = data.todos.iter().collect();
            todos.sort_by_key(|t| (t.done.is_some(), t.due.is_none(), t.due, t.priority));
            let mut b = String::from("<table><tr><th>完成</th><th>事項</th><th>截止日</th><th>優先</th><th>分類</th><th>備註</th></tr>");
            for t in todos {
                b.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    if t.done.is_some() { "✔" } else { "☐" },
                    esc(&t.title),
                    t.due.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                    ["", "高", "中", "低"].get(t.priority as usize).copied().unwrap_or(""),
                    esc(&t.category),
                    esc(&t.notes)
                ));
            }
            b.push_str("</table>");
            page("待辦事項", &b, false)
        }
        What::Contacts => {
            let mut cs: Vec<_> = data.contacts.iter().collect();
            cs.sort_by_key(|c| c.display_name());
            let mut b = String::from("<table><tr><th>姓名</th><th>公司／職稱</th><th>電話</th><th>手機</th><th>電子郵件</th><th>地址</th></tr>");
            for c in cs {
                b.push_str(&format!(
                    "<tr><td>{}</td><td>{} {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&c.display_name()),
                    esc(&c.company),
                    esc(&c.position),
                    esc(&c.phone),
                    esc(&c.mobile),
                    esc(&c.email),
                    esc(&c.address)
                ));
            }
            b.push_str("</table>");
            page("通訊錄", &b, true)
        }
        What::Note => match note.and_then(|id| data.notes.iter().find(|n| n.id == id)) {
            Some(n) => page(&n.title, &format!("<div class=note>{}</div>", esc(&n.text)), false),
            None => page("記事本", "<p>請先在記事本選一頁。</p>", false),
        },
    }
}
