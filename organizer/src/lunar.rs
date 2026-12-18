//! 農曆、節氣與傳統節日。
//!
//! 農曆換算用 `chinese-lunisolar-calendar`（1901–2100）；二十四節氣的日期表
//! 由 PyEphem 以 UTC+8 計算後產生（同樣涵蓋 1901–2100）。

use chinese_lunisolar_calendar::LunisolarDate;
use chrono::{Datelike, NaiveDate};

pub struct Lunar {
    /// 農曆月份，例如「正月」「閏四月」。
    pub month: String,
    /// 農曆日，例如「初一」「十五」。
    pub day: &'static str,
    /// 節氣或傳統節日，沒有則為 None。
    pub festival: Option<&'static str>,
}

impl Lunar {
    /// 月曆格子裡用的短標籤：節日／節氣優先，初一顯示月份，其他顯示日。
    pub fn short(&self) -> String {
        if let Some(f) = self.festival {
            f.to_string()
        } else if self.day == "初一" {
            self.month.clone()
        } else {
            self.day.to_string()
        }
    }

    /// 完整寫法，例如「農曆臘月初八 臘八」。
    pub fn full(&self) -> String {
        match self.festival {
            Some(f) => format!("農曆{}{}　{f}", self.month, self.day),
            None => format!("農曆{}{}", self.month, self.day),
        }
    }
}

const MONTHS: [&str; 12] = ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"];

const TERMS: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "驚蟄", "春分", "清明", "穀雨", "立夏", "小滿", "芒種", "夏至", "小暑", "大暑", "立秋", "處暑", "白露", "秋分", "寒露",
    "霜降", "立冬", "小雪", "大雪", "冬至",
];

const TERM_BASE: [u8; 24] = [4, 19, 3, 18, 4, 19, 4, 19, 4, 20, 4, 20, 6, 22, 6, 22, 6, 22, 7, 22, 6, 21, 6, 21];
/// Two bits per term: day offset from TERM_BASE, years 1901..=2100 (UTC+8), generated with PyEphem.
const TERM_OFFSETS: [u64; 200] = [
    0x6aaaa6aa9a5a, 0xaaaaaabaaa6a, 0xaaabbabbafaa, 0x5aa665a65aab,
    0x6aaaa6aa9a5a, 0xaaaaaaaaaa6a, 0xaaabbabbafaa, 0x5aa665a65aab,
    0x6aaaa6aa9a5a, 0xaaaaaaaaaa6a, 0xaaabbabbafaa, 0x56a665a65aab,
    0x6aa6a6aa9a56, 0xaaaaaaaa9a5a, 0xaaabaabaaeaa, 0x569665a65aaa,
    0x6aa6a6a69a56, 0x6aaaaaaa9a5a, 0xaaabaabaaeaa, 0x569665a65aaa,
    0x5aa6a6a65a56, 0x6aaaaaaa9a5a, 0xaaabaabaaa6a, 0x569665a65aaa,
    0x5aa6a6a65a56, 0x6aaaa6aa9a5a, 0xaaabaabaaa6a, 0x555665a65aaa,
    0x5aa665a65a56, 0x6aaaa6aa9a5a, 0xaaaaaabaaa6a, 0x555665665aaa,
    0x5aa665a65a56, 0x6aaaa6aa9a5a, 0xaaaaaaaaaa6a, 0x555665665aaa,
    0x5aa665a65a56, 0x6aaaa6aa9a5a, 0xaaaaaaaaaa6a, 0x555665665aaa,
    0x5aa665a65a56, 0x6aaaa6aa9a5a, 0xaaaaaaaaaa6a, 0x555665655aaa,
    0x569665a65a56, 0x6aa6a6aa9a56, 0xaaaaaaaa9a5a, 0x5556556559aa,
    0x569665a65a55, 0x6aa6a6a65a56, 0x6aaaaaaa9a5a, 0x5556556559aa,
    0x569665a65a55, 0x5aa6a6a65a56, 0x6aaaa6aa9a5a, 0x5556556555aa,
    0x569665a65a55, 0x5aa665a65a56, 0x6aaaa6aa9a5a, 0x55555565556a,
    0x555665665a55, 0x5aa665a65a56, 0x6aaaa6aa9a5a, 0x55555565556a,
    0x555665665a55, 0x5aa665a65a56, 0x6aaaa6aa9a5a, 0x55555555556a,
    0x555665665a55, 0x5aa665a65a56, 0x6aaaa6aa9a5a, 0x55555555556a,
    0x555665655a55, 0x5aa665a65a56, 0x6aa6a6aa9a5a, 0x55555555456a,
    0x555655655a55, 0x5a9665a65a56, 0x6aa6a6a69a56, 0x55555555456a,
    0x555655655a55, 0x569665a65a56, 0x6aa6a6a65a56, 0x55555155455a,
    0x555655655955, 0x569665a65a55, 0x5aa6a5a65a56, 0x15555155455a,
    0x555555655555, 0x569665665a55, 0x5aa665a65a56, 0x15555155455a,
    0x555555655515, 0x555665665a55, 0x5aa665a65a56, 0x15555155455a,
    0x555555555515, 0x555665665a55, 0x5aa665a65a56, 0x15555155455a,
    0x555555555515, 0x555665665a55, 0x5aa665a65a56, 0x15555155455a,
    0x555555555515, 0x555655655a55, 0x5aa665a65a56, 0x15515155455a,
    0x555555554515, 0x555655655a55, 0x5a9665a65a56, 0x15515151455a,
    0x555551554515, 0x555655655a55, 0x569665a65a56, 0x155151510556,
    0x555551554505, 0x555655655955, 0x569665665a55, 0x155110510556,
    0x155551554505, 0x555555655555, 0x569665665a55, 0x055110510556,
    0x155551554505, 0x555555555515, 0x555665665a55, 0x055110510556,
    0x155551554505, 0x555555555515, 0x555665665a55, 0x055110510556,
    0x155551554505, 0x555555555515, 0x555655655a55, 0x055110510556,
    0x155551554505, 0x555555555515, 0x555655655a55, 0x055110510556,
    0x155151514505, 0x555555554515, 0x555655655a55, 0x054110510556,
    0x155151510505, 0x555551554515, 0x555655655a55, 0x014110110556,
    0x155110510501, 0x555551554505, 0x555555655555, 0x014110110555,
    0x155110510501, 0x555551554505, 0x555555555555, 0x014110110555,
    0x055110510501, 0x155551554505, 0x555555555555, 0x000110110555,
    0x055110510501, 0x155551554505, 0x555555555515, 0x000110110555,
    0x055110510501, 0x155551554505, 0x555555555515, 0x000100100555,
    0x055110510501, 0x155151514505, 0x555555555515, 0x000100100555,
    0x054110510501, 0x155151514505, 0x555551554515, 0x000100100555,
    0x054110510501, 0x155150510505, 0x555551554515, 0x000100100555,
    0x014110110501, 0x155110510505, 0x555551554505, 0x000000100055,
    0x014110110500, 0x155110510501, 0x555551554505, 0x000000000055,
    0x014110110500, 0x055110510501, 0x155551554505, 0x000000000055,
    0x000110110500, 0x055110510501, 0x155551554505, 0x000000000015,
    0x000100110500, 0x055110510501, 0x155551554505, 0x555555555515,
];

/// 這一天的節氣。
pub fn solar_term(d: NaiveDate) -> Option<&'static str> {
    let y = d.year();
    if !(1901..=2100).contains(&y) {
        return None;
    }
    let bits = TERM_OFFSETS[(y - 1901) as usize];
    let m = d.month0() as usize;
    for i in [2 * m, 2 * m + 1] {
        let day = TERM_BASE[i] as u32 + ((bits >> (2 * i)) & 3) as u32;
        if day == d.day() {
            return Some(TERMS[i]);
        }
    }
    None
}

fn lunar_md(d: NaiveDate) -> Option<(u8, bool, u8)> {
    let l = LunisolarDate::from_date(d).ok()?;
    let m = l.to_lunar_month();
    Some((m.to_u8(), m.is_leap_month(), l.to_lunar_day().to_u8()))
}

pub fn lunar(d: NaiveDate) -> Option<Lunar> {
    let l = LunisolarDate::from_date(d).ok()?;
    let m = l.to_lunar_month();
    let (mon, leap, day) = (m.to_u8(), m.is_leap_month(), l.to_lunar_day().to_u8());
    let festival = if leap {
        None
    } else {
        match (mon, day) {
            (1, 1) => Some("春節"),
            (1, 15) => Some("元宵節"),
            (5, 5) => Some("端午節"),
            (7, 7) => Some("七夕"),
            (7, 15) => Some("中元節"),
            (8, 15) => Some("中秋節"),
            (9, 9) => Some("重陽節"),
            (12, 8) => Some("臘八"),
            (12, _) if d.succ_opt().and_then(lunar_md) == Some((1, false, 1)) => Some("除夕"),
            _ => None,
        }
    };
    Some(Lunar {
        month: format!("{}{}", if leap { "閏" } else { "" }, MONTHS[(mon - 1) as usize]),
        day: l.to_lunar_day().to_str(),
        festival: festival.or_else(|| solar_term(d)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn conversions() {
        // 2026 春節是 2 月 17 日，除夕 2 月 16 日。
        assert_eq!(lunar(d(2026, 2, 17)).unwrap().festival, Some("春節"));
        assert_eq!(lunar(d(2026, 2, 16)).unwrap().festival, Some("除夕"));
        // 2025 中秋 10 月 6 日；2025 有閏六月（7 月 25 日 = 閏六月初一）。
        assert_eq!(lunar(d(2025, 10, 6)).unwrap().festival, Some("中秋節"));
        let l = lunar(d(2025, 7, 25)).unwrap();
        assert_eq!((l.month.as_str(), l.day), ("閏六月", "初一"));
        assert_eq!(l.short(), "閏六月");
        // 2019-01-15 = 臘月初十
        let l = lunar(d(2019, 1, 15)).unwrap();
        assert_eq!((l.month.as_str(), l.day), ("十二月", "初十"));
    }

    #[test]
    fn terms() {
        assert_eq!(solar_term(d(2026, 2, 4)), Some("立春"));
        assert_eq!(solar_term(d(2026, 2, 18)), Some("雨水"));
        assert_eq!(solar_term(d(2021, 12, 21)), Some("冬至"));
        assert_eq!(solar_term(d(2016, 7, 7)), Some("小暑"));
        assert_eq!(solar_term(d(2026, 12, 22)), Some("冬至"));
        assert_eq!(solar_term(d(2026, 12, 21)), None);
        assert_eq!(solar_term(d(2026, 4, 5)), Some("清明"));
    }
}
