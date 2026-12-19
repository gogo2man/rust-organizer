//! Background reminder clock. It runs on its own thread so reminders fire
//! even while the window is minimised.

use chrono::{Duration, Local, NaiveDateTime};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Due {
    pub at: NaiveDateTime,
    pub text: String,
}

#[derive(Default)]
pub struct State {
    /// All upcoming and past reminders of local events.
    pub items: Vec<Due>,
    /// Snoozed reminders.
    pub snoozed: Vec<Due>,
    /// Everything due up to here has been shown.
    pub checked: Option<NaiveDateTime>,
    /// Reminders waiting to be shown inside the window (non-Windows, or for the in-app list).
    pub pending_ui: Vec<Due>,
}

pub type Shared = Arc<Mutex<State>>;

/// Reminders due in (from, to].
pub fn due_between(items: &[Due], from: NaiveDateTime, to: NaiveDateTime) -> Vec<Due> {
    let mut v: Vec<Due> = items.iter().filter(|d| d.at > from && d.at <= to).cloned().collect();
    v.sort_by_key(|d| d.at);
    v
}

/// Check once: returns the reminders that are due now and advances `checked`.
pub fn tick(state: &Shared, now: NaiveDateTime) -> Vec<Due> {
    let mut s = state.lock().unwrap();
    // Missed while the program was closed: show at most the last 12 hours.
    let from = s.checked.unwrap_or(now).max(now - Duration::hours(12));
    let mut due = due_between(&s.items, from, now);
    let (ready, later): (Vec<Due>, Vec<Due>) = s.snoozed.drain(..).partition(|d| d.at <= now);
    s.snoozed = later;
    due.extend(ready);
    s.checked = Some(now);
    due
}

pub fn start(state: Shared, ctx: eframe::egui::Context) {
    std::thread::spawn(move || loop {
        let now = Local::now().naive_local();
        for d in tick(&state, now) {
            show(&state, &ctx, d);
        }
        std::thread::sleep(std::time::Duration::from_secs(15));
    });
}

fn show(state: &Shared, ctx: &eframe::egui::Context, d: Due) {
    #[cfg(windows)]
    {
        let state = state.clone();
        std::thread::spawn(move || {
            if crate::sys::reminder_box(&d.text) {
                let again = Due { at: Local::now().naive_local() + Duration::minutes(10), text: d.text.clone() };
                state.lock().unwrap().snoozed.push(again);
            }
        });
        let _ = ctx;
    }
    #[cfg(not(windows))]
    {
        state.lock().unwrap().pending_ui.push(d);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn t(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 19).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn fires_once() {
        let s: Shared = Default::default();
        s.lock().unwrap().items = vec![Due { at: t(10, 0), text: "a".into() }, Due { at: t(11, 0), text: "b".into() }];
        assert!(tick(&s, t(9, 0)).is_empty());
        assert_eq!(tick(&s, t(10, 0)).len(), 1);
        assert!(tick(&s, t(10, 30)).is_empty());
        assert_eq!(tick(&s, t(11, 5))[0].text, "b");
        s.lock().unwrap().snoozed.push(Due { at: t(11, 15), text: "b".into() });
        assert!(tick(&s, t(11, 10)).is_empty());
        assert_eq!(tick(&s, t(11, 16)).len(), 1);
    }
}
