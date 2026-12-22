//! The user interface.

use crate::model::*;
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Weekday};
use eframe::egui::{self, Color32, RichText};

mod planner;
pub use planner::paper_visuals;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Calendar,
    Todo,
    Contacts,
    Notepad,
    Anniversary,
}

impl Tab {
    const ALL: [Tab; 5] = [Tab::Calendar, Tab::Todo, Tab::Contacts, Tab::Notepad, Tab::Anniversary];
    fn label(self) -> &'static str {
        match self {
            Tab::Calendar => "日曆",
            Tab::Todo => "待辦事項",
            Tab::Contacts => "通訊錄",
            Tab::Notepad => "記事本",
            Tab::Anniversary => "紀念日",
        }
    }
    fn color(self) -> Color32 {
        match self {
            Tab::Calendar => Color32::from_rgb(0x6f, 0x9c, 0xd6),
            Tab::Todo => Color32::from_rgb(0x7f, 0xbf, 0x86),
            Tab::Contacts => Color32::from_rgb(0xe8, 0xb4, 0x5c),
            Tab::Notepad => Color32::from_rgb(0xb3, 0x92, 0xd6),
            Tab::Anniversary => Color32::from_rgb(0xe6, 0x86, 0x9a),
        }
    }
}


/// Form state for the event editor window.
struct EventForm {
    id: Option<u64>,
    title: String,
    date: String,
    end_date: String,
    all_day: bool,
    start: String,
    end: String,
    category: String,
    notes: String,
    important: bool,
    remind: Option<i64>,
    color: Option<[u8; 3]>,
    error: String,
}

/// Reminder choices: (minutes before, label).
const REMIND_CHOICES: &[(Option<i64>, &str)] = &[
    (None, "不提醒"),
    (Some(0), "準時"),
    (Some(5), "5 分鐘前"),
    (Some(10), "10 分鐘前"),
    (Some(15), "15 分鐘前"),
    (Some(30), "30 分鐘前"),
    (Some(60), "1 小時前"),
    (Some(120), "2 小時前"),
    (Some(1440), "1 天前"),
    (Some(2880), "2 天前"),
    (Some(10080), "1 週前"),
];

/// Quick colours offered next to the colour picker.
const SWATCHES: [[u8; 3]; 8] = [
    [0xc0, 0x1c, 0x1c],
    [0xe0, 0x6c, 0x00],
    [0xb8, 0x8a, 0x00],
    [0x1e, 0x8e, 0x3e],
    [0x03, 0x7b, 0xc5],
    [0x26, 0x4a, 0x8c],
    [0x8e, 0x24, 0xaa],
    [0x6d, 0x4c, 0x41],
];

/// 「顏色」 row for one entry: default ink, a few quick colours, or any colour.
/// Returns true when the choice changed.
pub(crate) fn color_choice(ui: &mut egui::Ui, color: &mut Option<[u8; 3]>) -> bool {
    let before = *color;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui.selectable_label(color.is_none(), "預設").clicked() {
            *color = None;
        }
        for c in SWATCHES {
            let col = Color32::from_rgb(c[0], c[1], c[2]);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
            ui.painter().rect_filled(r.shrink(1.0), 3.0, col);
            if *color == Some(c) {
                ui.painter().rect_stroke(r, 3.0, egui::Stroke::new(2.0, Color32::BLACK), egui::StrokeKind::Outside);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *color = Some(c);
            }
        }
        let mut c = color.unwrap_or([0x2b, 0x2b, 0x3a]);
        if ui.color_edit_button_srgb(&mut c).on_hover_text("其他顏色").changed() {
            *color = Some(c);
        }
    });
    *color != before
}

fn remind_label(m: Option<i64>) -> String {
    REMIND_CHOICES.iter().find(|(v, _)| *v == m).map(|(_, l)| l.to_string()).unwrap_or_else(|| format!("{} 分鐘前", m.unwrap_or(0)))
}

impl EventForm {
    fn new(date: NaiveDate) -> Self {
        EventForm {
            id: None,
            title: String::new(),
            date: date.to_string(),
            end_date: date.to_string(),
            all_day: false,
            start: "09:00".into(),
            end: "10:00".into(),
            category: String::new(),
            notes: String::new(),
            important: false,
            remind: None,
            color: None,
            error: String::new(),
        }
    }
    fn from(e: &Event) -> Self {
        EventForm {
            id: Some(e.id),
            title: e.title.clone(),
            date: e.date.to_string(),
            end_date: e.end_date.to_string(),
            all_day: e.start.is_none(),
            start: e.start.map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "09:00".into()),
            end: e.end.map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "10:00".into()),
            category: e.category.clone(),
            notes: e.notes.clone(),
            important: e.important,
            remind: e.remind,
            color: e.color,
            error: String::new(),
        }
    }
    fn build(&self, id: u64) -> Result<Event, String> {
        let date = parse_date(&self.date).ok_or("開始日期格式應為 YYYY-MM-DD")?;
        let end_date = if self.end_date.trim().is_empty() { date } else { parse_date(&self.end_date).ok_or("結束日期格式應為 YYYY-MM-DD")? };
        if end_date < date {
            return Err("結束日期不能早於開始日期".into());
        }
        let (start, end) = if self.all_day {
            (None, None)
        } else {
            let s = parse_time(&self.start).ok_or("開始時間格式應為 HH:MM")?;
            let e = parse_time(&self.end).ok_or("結束時間格式應為 HH:MM")?;
            if end_date == date && e < s {
                return Err("結束時間不能早於開始時間".into());
            }
            (Some(s), Some(e))
        };
        if self.title.trim().is_empty() {
            return Err("請輸入標題".into());
        }
        Ok(Event { id, title: self.title.trim().into(), date, start, end_date, end, notes: self.notes.clone(), category: self.category.trim().into(), source: None, important: self.important, remind: self.remind, uid: String::new(), color: self.color })
    }
}

struct AnnivForm {
    id: Option<u64>,
    title: String,
    date: String,
    yearly: bool,
    color: Option<[u8; 3]>,
    error: String,
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim().replace('/', "-");
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()
}
fn parse_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim().replace('：', ":");
    NaiveTime::parse_from_str(&s, "%H:%M").ok()
}

/// Parse a date typed by the user (2021-03-15, 2021/3/15, 20210315, 2021-03, 2021).
fn parse_day_input(s: &str, end: bool) -> Result<NaiveDate, String> {
    let k = or3export::export::parse_day(s, end)?;
    NaiveDate::from_ymd_opt((k / 10000) as i32, k / 100 % 100, k % 100).ok_or_else(|| format!("看不懂的日期：{s}"))
}

pub struct PrintForm {
    what: crate::print::What,
    from: String,
    to: String,
    error: String,
}

pub struct PurgeForm {
    from: String,
    to: String,
    confirm: bool,
}

pub struct RangeExport {
    file: Option<std::path::PathBuf>,
    from: String,
    to: String,
    big5: bool,
    /// Export the planner's own data (true) or another .OR3 file (false).
    from_book: bool,
    include_subs: bool,
}

pub struct OrganizerApp {
    store: Store,
    data: Data,
    dirty_since: Option<f64>,
    status: String,
    tab: Tab,
    search: String,
    // calendar
    month: NaiveDate,
    selected: NaiveDate,
    event_form: Option<EventForm>,
    // todo
    new_todo: String,
    editing_todo: Option<u64>,
    // contacts
    contact_filter: String,
    selected_contact: Option<u64>,
    // notes
    selected_note: Option<u64>,
    note_filter: String,
    // anniversaries
    anniv_form: Option<AnnivForm>,
    // dialogs
    message: Option<(String, String)>,
    confirm_delete: Option<(Tab, u64, String)>,
    // planner look
    cal_view: planner::CalView,
    // calendar subscriptions
    view_event: Option<Event>,
    subs_open: bool,
    range_export: Option<RangeExport>,
    goto: Option<(String, String)>,
    purge: Option<PurgeForm>,
    print_form: Option<PrintForm>,
    settings_open: bool,
    text_open: bool,
    clear_done_confirm: bool,
    autostart_on: bool,
    start_minimized: bool,
    tray: Option<crate::tray::Tray>,
    frames: u32,
    reminders: crate::reminders::Shared,
    new_sub_name: String,
    new_sub_url: String,
    sync_tx: std::sync::mpsc::Sender<(u64, Result<Vec<crate::ics::Occurrence>, String>)>,
    sync_rx: std::sync::mpsc::Receiver<(u64, Result<Vec<crate::ics::Occurrence>, String>)>,
    syncing: std::collections::HashSet<u64>,
    sync_started: std::collections::HashMap<u64, f64>,
    /// Page-turn animation: (start time, forward).
    turn: Option<(f64, bool)>,
    hand: egui::FontFamily,
}

impl OrganizerApp {
    pub fn new(hand: egui::FontFamily, start_minimized: bool, tray: Option<crate::tray::Tray>) -> Self {
        let store = Store::locate();
        let (mut data, status) = match store.load() {
            Ok(d) => (d, format!("資料檔：{}", store.file.display())),
            Err(e) => (Data::default(), e),
        };
        crate::model::apply_marks(&mut data);
        let t = today();
        let (sync_tx, sync_rx) = std::sync::mpsc::channel();
        OrganizerApp {
            view_event: None,
            subs_open: false,
            range_export: None,
            goto: None,
            purge: None,
            print_form: None,
            settings_open: false,
            text_open: false,
            clear_done_confirm: false,
            autostart_on: crate::sys::autostart_command().is_some(),
            start_minimized,
            tray,
            frames: 0,
            reminders: Default::default(),
            new_sub_name: String::new(),
            new_sub_url: String::new(),
            sync_tx,
            sync_rx,
            syncing: Default::default(),
            sync_started: Default::default(),
            store,
            data,
            dirty_since: None,
            status,
            tab: Tab::Calendar,
            search: String::new(),
            month: t.with_day(1).unwrap(),
            selected: t,
            event_form: None,
            new_todo: String::new(),
            editing_todo: None,
            contact_filter: String::new(),
            selected_contact: None,
            selected_note: None,
            note_filter: String::new(),
            anniv_form: None,
            message: None,
            confirm_delete: None,
            cal_view: planner::CalView::Week,
            turn: None,
            hand,
        }
    }

    fn touch(&mut self, ctx: &egui::Context) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(ctx.input(|i| i.time));
        }
    }

    /// Hand the reminder clock the current list of reminders.
    fn sync_reminders(&mut self) {
        let items: Vec<crate::reminders::Due> = self
            .data
            .events
            .iter()
            .filter_map(|e| {
                let at = e.remind_at()?;
                let when = match e.start {
                    Some(t) => format!("{} {}", e.date.format("%Y-%m-%d"), t.format("%H:%M")),
                    None => format!("{}（整天）", e.date.format("%Y-%m-%d")),
                };
                let mut text = format!("{}{}\n{when}", if e.important { "★ " } else { "" }, e.title);
                if !e.notes.trim().is_empty() {
                    text.push_str(&format!("\n\n{}", e.notes.trim()));
                }
                Some(crate::reminders::Due { at, text })
            })
            .collect();
        let mut st = self.reminders.lock().unwrap();
        st.items = items;
        if st.checked.is_none() {
            st.checked = self.data.reminders_checked;
        }
        self.data.reminders_checked = st.checked;
    }

    pub fn start_reminders(&mut self, ctx: &egui::Context) {
        self.sync_reminders();
        crate::reminders::start(self.reminders.clone(), ctx.clone());
    }

    fn save_now(&mut self) {
        self.sync_reminders();
        match self.store.save(&self.data) {
            Ok(()) => {
                self.dirty_since = None;
                self.status = format!("已儲存 {}", now().format("%H:%M:%S"));
            }
            Err(e) => self.status = e,
        }
    }

    fn import_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("Lotus Organizer", &["or3", "OR3", "or4", "OR4", "or5", "OR5", "org", "ORG"]).add_filter("所有檔案", &["*"]).pick_file() else {
            return;
        };
        let res = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|raw| import_or3(&mut self.data, &raw, &self.store.attachments));
        match res {
            Ok(r) => {
                self.touch(ctx);
                self.save_now();
                self.message = Some((
                    "匯入完成".into(),
                    format!(
                        "從 {} 匯入：\n\n行程 {} 筆\n待辦事項 {} 筆\n通訊錄 {} 筆\n記事本 {} 頁\n紀念日 {} 筆\n\n已存在而略過 {} 筆",
                        path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                        r.events,
                        r.todos,
                        r.contacts,
                        r.notes,
                        r.anniversaries,
                        r.skipped_duplicates
                    ),
                ));
            }
            Err(e) => self.message = Some(("匯入失敗".into(), e)),
        }
    }

    fn import_ics_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("iCalendar", &["ics", "ICS"]).add_filter("所有檔案", &["*"]).pick_file() else {
            return;
        };
        match std::fs::read(&path) {
            Ok(b) => {
                let text = String::from_utf8_lossy(&b);
                if !text.contains("BEGIN:VCALENDAR") {
                    self.message = Some(("匯入失敗".into(), "這不是 iCalendar (.ics) 檔案。".into()));
                    return;
                }
                let (added, skipped) = import_ics(&mut self.data, &text);
                self.touch(ctx);
                self.message = Some(("匯入完成".into(), format!("加入 {added} 筆行程，已存在而略過 {skipped} 筆。")));
            }
            Err(e) => self.message = Some(("匯入失敗".into(), e.to_string())),
        }
    }

    /// Downloads a subscribed calendar in the background.
    fn start_sync(&mut self, ctx: &egui::Context, id: u64) {
        let Some(sub) = self.data.subscriptions.iter().find(|s| s.id == id) else { return };
        if !self.syncing.insert(id) {
            return;
        }
        self.sync_started.insert(id, ctx.input(|i| i.time));
        let url = sub.url.clone();
        let tx = self.sync_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = crate::ics::fetch(&url).map(|text| {
                let evs = crate::ics::parse(&text);
                let (from, to) = feed_window();
                crate::ics::occurrences(&evs, from, to)
            });
            let _ = tx.send((id, res));
            ctx.request_repaint();
        });
    }

    fn poll_sync(&mut self, ctx: &egui::Context) {
        while let Ok((id, res)) = self.sync_rx.try_recv() {
            self.syncing.remove(&id);
            if !self.data.subscriptions.iter().any(|s| s.id == id) {
                continue; // removed meanwhile
            }
            let n = match &res {
                Ok(occ) => Some(apply_feed(&mut self.data, id, occ)),
                Err(_) => None,
            };
            if let Some(s) = self.data.subscriptions.iter_mut().find(|s| s.id == id) {
                match res {
                    Ok(_) => {
                        s.last_sync = Some(now());
                        s.last_error.clear();
                        s.event_count = n.unwrap_or(0);
                        self.status = format!("已更新「{}」：{} 筆行程", s.name, s.event_count);
                    }
                    Err(e) => {
                        s.last_error = e.clone();
                        self.status = format!("「{}」更新失敗：{e}", s.name);
                    }
                }
            }
            self.touch(ctx);
        }
        // Refresh every 30 minutes while the planner is open.
        let t = ctx.input(|i| i.time);
        let due: Vec<u64> = self
            .data
            .subscriptions
            .iter()
            .filter(|s| self.sync_started.get(&s.id).is_none_or(|started| t - started > 30.0 * 60.0))
            .map(|s| s.id)
            .collect();
        for id in due {
            self.start_sync(ctx, id);
        }
        if !self.data.subscriptions.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(60));
        }
    }

    pub(crate) fn event_color(&self, e: &Event) -> Option<Color32> {
        let src = e.source?;
        self.data.subscriptions.iter().find(|s| s.id == src).map(|s| Color32::from_rgb(s.color[0], s.color[1], s.color[2]))
    }

    pub(crate) fn open_event(&mut self, e: Event) {
        if e.source.is_some() {
            self.view_event = Some(e);
        } else {
            self.event_form = Some(EventForm::from(&e));
        }
    }

    fn view_event_window(&mut self, ctx: &egui::Context) {
        let Some(e) = self.view_event.clone() else { return };
        let sub = e.source.and_then(|id| self.data.subscriptions.iter().find(|s| s.id == id));
        let src = sub.map(|s| s.name.clone()).unwrap_or_default();
        let sub_default = sub.and_then(|s| s.remind);
        let mut changed: Option<crate::model::Mark> = None;
        let mut open = true;
        let mut close = false;
        egui::Window::new("行程").open(&mut open).collapsible(false).resizable(true).default_width(360.0).show(ctx, |ui| {
            ui.heading(&e.title);
            let when = match (e.start, e.end) {
                (Some(s), Some(en)) if e.end_date != e.date => format!("{} {} – {} {}", e.date, s.format("%H:%M"), e.end_date, en.format("%H:%M")),
                (Some(s), Some(en)) => format!("{}　{} – {}", e.date, s.format("%H:%M"), en.format("%H:%M")),
                (Some(s), None) => format!("{}　{}", e.date, s.format("%H:%M")),
                _ if e.end_date != e.date => format!("{} – {}（整天）", e.date, e.end_date),
                _ => format!("{}（整天）", e.date),
            };
            ui.label(when);
            if !e.notes.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    ui.label(&e.notes);
                });
            }
            ui.separator();
            let key = e.mark_key().unwrap_or_default();
            let mut mark = self.data.sub_marks.get(&key).cloned().unwrap_or_default();
            let before = mark.clone();
            ui.horizontal(|ui| {
                ui.checkbox(&mut mark.important, RichText::new("★ 重要").color(Color32::from_rgb(190, 30, 30)));
                ui.add_space(12.0);
                ui.label("⏰ 提醒");
                let cur = if mark.custom_remind { remind_label(mark.remind) } else { format!("跟日曆預設（{}）", remind_label(sub_default)) };
                egui::ComboBox::from_id_salt("sub_ev_remind").selected_text(cur).width(170.0).show_ui(ui, |ui| {
                    if ui.selectable_label(!mark.custom_remind, format!("跟日曆預設（{}）", remind_label(sub_default))).clicked() {
                        mark.custom_remind = false;
                        mark.remind = None;
                    }
                    for (v, l) in REMIND_CHOICES {
                        if ui.selectable_label(mark.custom_remind && mark.remind == *v, *l).clicked() {
                            mark.custom_remind = true;
                            mark.remind = *v;
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("顏色");
                color_choice(ui, &mut mark.color);
            });
            if mark != before {
                changed = Some(mark);
            }
            ui.weak(format!("來自訂閱的日曆「{src}」。內容請到 Google 日曆修改；星號、提醒和顏色只存在這台電腦。"));
            if ui.button("關閉").clicked() {
                close = true;
            }
        });
        if let Some(mark) = changed {
            if let Some(key) = e.mark_key() {
                if mark == crate::model::Mark::default() {
                    self.data.sub_marks.remove(&key);
                } else {
                    self.data.sub_marks.insert(key, mark);
                }
                crate::model::apply_marks(&mut self.data);
                if let Some(ev) = self.data.events.iter().find(|x| x.id == e.id) {
                    self.view_event = Some(ev.clone());
                }
                self.touch(ctx);
            }
        }
        if !open || close {
            self.view_event = None;
        }
    }

    fn subs_window(&mut self, ctx: &egui::Context) {
        if !self.subs_open {
            return;
        }
        let mut open = true;
        let mut remove: Option<u64> = None;
        let mut refresh: Option<u64> = None;
        let mut add = false;
        let mut remind_changed = false;
        egui::Window::new("Google 日曆訂閱").open(&mut open).collapsible(false).resizable(true).default_width(520.0).show(ctx, |ui| {
            ui.label("把 Google 日曆的行程顯示在手帳上（唯讀，開著程式時每 30 分鐘自動更新）。");
            ui.label("按左邊的色塊可以換這個日曆的顏色；「⏰」可以替整個日曆設預設提醒；點開個別行程可以另外加星號或改提醒時間。");
            egui::CollapsingHeader::new("怎麼取得網址？").default_open(self.data.subscriptions.is_empty()).show(ui, |ui| {
                ui.label("1. 在電腦瀏覽器開啟 Google 日曆，點右上角齒輪 →「設定」。");
                ui.label("2. 左邊「我的日曆的設定」點選要顯示的日曆。");
                ui.label("3. 往下找到「整合日曆」→「iCal 格式的私人網址」，按複製。");
                ui.label("4. 貼到下面的「網址」欄，按「加入」。");
                ui.weak("這個私人網址等同密碼，任何拿到的人都能看到這個日曆，不要分享給別人。");
            });
            ui.separator();
            if self.data.subscriptions.is_empty() {
                ui.weak("還沒有訂閱任何日曆。");
            }
            egui::Grid::new("subs").num_columns(5).spacing([10.0, 6.0]).show(ui, |ui| {
                for s in self.data.subscriptions.iter_mut() {
                    let before = s.color;
                    ui.color_edit_button_srgb(&mut s.color).on_hover_text("按一下選這個日曆的行程顏色");
                    if s.color != before {
                        remind_changed = true;
                    }
                    ui.label(RichText::new(&s.name).strong());
                    let st = if self.syncing.contains(&s.id) {
                        RichText::new("更新中…")
                    } else if !s.last_error.is_empty() {
                        RichText::new(format!("錯誤：{}", s.last_error)).color(Color32::RED)
                    } else if let Some(t) = s.last_sync {
                        RichText::new(format!("{} 筆，{} 更新", s.event_count, t.format("%m/%d %H:%M"))).weak()
                    } else {
                        RichText::new("尚未更新").weak()
                    };
                    ui.label(st);
                    let mut r = s.remind;
                    egui::ComboBox::from_id_salt(("sub_remind", s.id)).selected_text(format!("⏰ {}", remind_label(r))).width(110.0).show_ui(ui, |ui| {
                        for (v, l) in REMIND_CHOICES {
                            ui.selectable_value(&mut r, *v, *l);
                        }
                    }).response.on_hover_text("這個日曆所有行程預設的提醒時間；個別行程可以點開另外設定。");
                    if r != s.remind {
                        s.remind = r;
                        remind_changed = true;
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("立即更新").clicked() {
                            refresh = Some(s.id);
                        }
                        if ui.small_button(RichText::new("移除").color(Color32::RED)).clicked() {
                            remove = Some(s.id);
                        }
                    });
                    ui.end_row();
                }
            });
            ui.separator();
            ui.strong("加入新的日曆");
            egui::Grid::new("newsub").num_columns(2).show(ui, |ui| {
                ui.label("名稱");
                ui.add(egui::TextEdit::singleline(&mut self.new_sub_name).hint_text("例如：我的 Google 日曆").desired_width(360.0));
                ui.end_row();
                ui.label("網址");
                ui.add(egui::TextEdit::singleline(&mut self.new_sub_url).hint_text("https://calendar.google.com/calendar/ical/…/basic.ics").desired_width(360.0));
                ui.end_row();
            });
            if ui.button("加入").clicked() {
                add = true;
            }
        });
        if !open {
            self.subs_open = false;
        }
        if remind_changed {
            crate::model::apply_marks(&mut self.data);
            self.touch(ctx);
        }
        if add {
            let url = crate::ics::normalize_url(&self.new_sub_url);
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                self.message = Some(("無法加入".into(), "請貼上以 https:// 開頭的 iCal 網址。".into()));
            } else {
                let id = self.data.new_id();
                let color = SUB_COLORS[self.data.subscriptions.len() % SUB_COLORS.len()];
                let name = if self.new_sub_name.trim().is_empty() { "Google 日曆".to_string() } else { self.new_sub_name.trim().to_string() };
                self.data.subscriptions.push(Subscription { id, name, url, color, last_sync: None, last_error: String::new(), event_count: 0, remind: None });
                self.new_sub_name.clear();
                self.new_sub_url.clear();
                self.touch(ctx);
                self.start_sync(ctx, id);
            }
        }
        if let Some(id) = refresh {
            self.start_sync(ctx, id);
        }
        if let Some(id) = remove {
            self.data.subscriptions.retain(|s| s.id != id);
            self.data.events.retain(|e| e.source != Some(id));
            self.sync_started.remove(&id);
            self.touch(ctx);
        }
    }

    fn open_print(&mut self) {
        let first = self.selected.with_day(1).unwrap();
        let what = match (self.tab, self.cal_view) {
            (Tab::Todo, _) => crate::print::What::Todos,
            (Tab::Contacts, _) => crate::print::What::Contacts,
            (Tab::Notepad, _) => crate::print::What::Note,
            (_, planner::CalView::Week) => crate::print::What::Week,
            _ => crate::print::What::Month,
        };
        self.print_form = Some(PrintForm {
            what,
            from: first.format("%Y-%m-%d").to_string(),
            to: (add_months(first, 1) - Duration::days(1)).format("%Y-%m-%d").to_string(),
            error: String::new(),
        });
    }

    fn print_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.print_form.take() else { return };
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        egui::Window::new("列印").anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(360.0).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("要列印什麼？");
            for (w, label) in crate::print::WHATS {
                ui.radio_value(&mut f.what, *w, *label);
            }
            match f.what {
                crate::print::What::Week | crate::print::What::Month => {
                    ui.label(RichText::new(format!("以目前選取的日期 {} 為準。", self.selected.format("%Y-%m-%d"))).size(12.0).weak());
                }
                crate::print::What::List => {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut f.from).desired_width(100.0));
                        ui.label("到");
                        ui.add(egui::TextEdit::singleline(&mut f.to).desired_width(100.0));
                    });
                }
                _ => {}
            }
            if !f.error.is_empty() {
                ui.colored_label(Color32::RED, &f.error);
            }
            ui.label(RichText::new("會用瀏覽器開啟可列印的頁面並自動出現列印視窗，可選擇印表機或「另存為 PDF」。").size(12.0).weak());
            ui.horizontal(|ui| {
                if ui.button("🖨 預覽並列印").clicked() {
                    go = true;
                }
                if ui.button("取消").clicked() {
                    cancel = true;
                }
            });
        });
        if go {
            let range = (|| -> Result<(NaiveDate, NaiveDate), String> {
                let a = parse_day_input(&f.from, false)?;
                let b = parse_day_input(&f.to, true)?;
                if a > b {
                    return Err("開始日期晚於結束日期".into());
                }
                Ok((a, b))
            })();
            match (f.what, range) {
                (crate::print::What::List, Err(e)) => f.error = e,
                (what, r) => {
                    let r = r.unwrap_or((self.selected, self.selected));
                    let html = crate::print::render(&self.data, what, self.selected, r, self.selected_note);
                    let path = std::env::temp_dir().join("organizer-print.html");
                    match std::fs::write(&path, html) {
                        Ok(()) => {
                            open_path(&path);
                            return;
                        }
                        Err(e) => f.error = format!("無法寫入 {}：{e}", path.display()),
                    }
                }
            }
        }
        if open && !cancel {
            self.print_form = Some(f);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let mut change: Option<(bool, bool)> = None;
        let mut tray_changed = false;
        egui::Window::new("設定").anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            if !crate::sys::autostart_supported() {
                ui.label("開機自動執行只支援 Windows。");
                return;
            }
            let mut on = self.autostart_on;
            let mut min = self.data.autostart_minimized;
            let a = ui.checkbox(&mut on, "開機（登入 Windows）時自動執行個人管理").changed();
            let b = ui.add_enabled(on, egui::Checkbox::new(&mut min, "自動執行時縮到系統匣（右下角時鐘旁的小圖示）")).changed();
            if a || b {
                change = Some((on, min));
            }
            ui.separator();
            let mut tray = !self.data.keep_in_taskbar;
            if ui.checkbox(&mut tray, "按「最小化」時縮到系統匣，不佔工作列").changed() {
                self.data.keep_in_taskbar = !tray;
                tray_changed = true;
            }
            ui.label(RichText::new("在系統匣圖示上按一下可以叫出視窗；按右鍵可以選「結束」。縮在系統匣時提醒照樣會跳出。").size(12.0).weak());
            ui.label(RichText::new("提醒要在個人管理開著時才會跳出，建議開啟開機自動執行。").size(12.0).weak());
            if let Some(cmd) = crate::sys::autostart_command() {
                ui.label(RichText::new(format!("目前設定：{cmd}")).size(11.0).weak());
            }
        });
        if let Some((on, min)) = change {
            self.data.autostart_minimized = min;
            match crate::sys::set_autostart(on, min) {
                Ok(()) => self.autostart_on = on,
                Err(e) => self.message = Some(("無法設定".into(), e)),
            }
            self.touch(ctx);
        }
        if tray_changed {
            self.touch(ctx);
        }
        if !open {
            self.settings_open = false;
        }
    }

    /// 檢視 → 文字大小與顏色: one size and colour per section.
    fn text_window(&mut self, ctx: &egui::Context) {
        if !self.text_open {
            return;
        }
        let mut open = true;
        let before = self.data.text;
        egui::Window::new("文字大小與顏色").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("每個分頁可以各自設定內容文字的大小和顏色。");
            ui.add_space(4.0);
            let t = &mut self.data.text;
            egui::Grid::new("textstyles").num_columns(5).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.weak("分頁");
                ui.weak("大小");
                ui.weak("顏色");
                ui.weak("預覽");
                ui.label("");
                ui.end_row();
                for (name, st, sample) in [
                    ("日曆", &mut t.calendar, "09:30 和客戶開會"),
                    ("待辦事項", &mut t.todo, "寄出報價單"),
                    ("通訊錄", &mut t.contacts, "王小明"),
                    ("記事本", &mut t.notes, "今天的筆記"),
                    ("紀念日", &mut t.anniv, "12日　結婚紀念日"),
                ] {
                    ui.label(RichText::new(name).strong());
                    let mut pct = (st.k() * 100.0).round();
                    if ui.add(egui::Slider::new(&mut pct, 70.0..=250.0).step_by(10.0).suffix("%")).changed() {
                        st.scale = if (pct - 100.0).abs() < 1.0 { None } else { Some(pct / 100.0) };
                    }
                    ui.horizontal(|ui| {
                        let mut custom = st.color.is_some();
                        if ui.checkbox(&mut custom, "自訂").changed() {
                            st.color = if custom { Some([0x1f, 0x2a, 0x44]) } else { None };
                        }
                        if let Some(c) = st.color.as_mut() {
                            ui.color_edit_button_srgb(c);
                        }
                    });
                    let base = if name == "記事本" { 15.0 } else { planner::BODY };
                    let col = st.color.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or(if name == "日曆" { planner::BLUE_INK } else { planner::INK });
                    ui.label(RichText::new(sample).size(base * st.k()).color(col));
                    if ui.small_button("恢復預設").clicked() {
                        *st = Default::default();
                    }
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("日曆裡重要事項仍是紅色，Google 日曆的行程用該日曆的顏色（在「Google 日曆訂閱」裡換）。").size(12.0).weak());
        });
        if self.data.text != before {
            self.touch(ctx);
        }
        if !open {
            self.text_open = false;
        }
    }

    /// In-app reminder list (used where native pop-ups are unavailable).
    fn alerts_window(&mut self, ctx: &egui::Context) {
        let pending: Vec<crate::reminders::Due> = self.reminders.lock().unwrap().pending_ui.clone();
        if pending.is_empty() {
            return;
        }
        let mut done = false;
        let mut snooze = false;
        egui::Window::new("⏰ 提醒").anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).collapsible(false).resizable(false).show(ctx, |ui| {
            for d in &pending {
                ui.label(RichText::new(&d.text).size(16.0));
                ui.separator();
            }
            ui.horizontal(|ui| {
                done = ui.button("知道了").clicked();
                snooze = ui.button("10 分鐘後再提醒").clicked();
            });
        });
        if done || snooze {
            let mut st = self.reminders.lock().unwrap();
            let items = std::mem::take(&mut st.pending_ui);
            if snooze {
                let at = now() + Duration::minutes(10);
                st.snoozed.extend(items.into_iter().map(|d| crate::reminders::Due { at, text: d.text }));
            }
        }
    }

    pub(crate) fn go_to(&mut self, ctx: &egui::Context, d: NaiveDate) {
        let fwd = d > self.selected;
        self.tab = Tab::Calendar;
        self.selected = d;
        self.month = d.with_day(1).unwrap();
        planner::start_turn_pub(self, ctx, fwd);
    }

    fn goto_window(&mut self, ctx: &egui::Context) {
        let Some((mut text, mut err)) = self.goto.take() else { return };
        let mut open = true;
        let mut go: Option<NaiveDate> = None;
        egui::Window::new("跳到日期").anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("例如 2021-03-15").desired_width(160.0));
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("前往").clicked() || enter {
                    match parse_day_input(&text, false) {
                        Ok(d) => go = Some(d),
                        Err(e) => err = e,
                    }
                }
            });
            ui.horizontal(|ui| {
                for (label, days) in [("一年前", -365i64), ("一個月前", -30), ("今天", 0), ("下個月", 30)] {
                    if ui.small_button(label).clicked() {
                        go = Some(if days == 0 { today() } else if days.abs() == 365 { add_months(today(), -12) } else { add_months(today(), days.signum() as i32) });
                    }
                }
            });
            ui.label(RichText::new("可輸入 2021-03-15、2021/3/15、20210315、2021-03（該月 1 日）或 2021。").size(12.0).weak());
            if !err.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(0xb2, 0x2e, 0x2e), &err);
            }
        });
        if let Some(d) = go {
            self.go_to(ctx, d);
            return;
        }
        if open && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.goto = Some((text, err));
        }
    }

    fn purge_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.purge.take() else { return };
        let mut open = true;
        let mut cancel = false;
        let mut delete = false;
        let from = if f.from.trim().is_empty() { Ok(NaiveDate::MIN) } else { parse_day_input(&f.from, false) };
        let to = if f.to.trim().is_empty() { Err("請填結束日期".to_string()) } else { parse_day_input(&f.to, true) };
        let range = match (&from, &to) {
            (Ok(a), Ok(b)) if a <= b => Ok((*a, *b)),
            (Ok(_), Ok(_)) => Err("開始日期晚於結束日期".to_string()),
            (Err(e), _) | (_, Err(e)) => Err(e.clone()),
        };
        let matches: Vec<&Event> = match &range {
            Ok((a, b)) => self.data.events.iter().filter(|e| e.source.is_none() && e.date >= *a && e.date <= *b).collect(),
            Err(_) => vec![],
        };
        let n = matches.len();
        let sample: Vec<String> = matches.iter().take(3).map(|e| format!("{} {}", e.date.format("%Y-%m-%d"), e.title)).collect();
        egui::Window::new("刪除一段時間的行事曆").anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(420.0).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("刪除開始日期落在這段時間內的行程（日曆和計畫表）。待辦事項、通訊錄、記事本、紀念日不受影響。");
            ui.add_space(4.0);
            egui::Grid::new("purge_grid").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
                ui.label("開始日期");
                if ui.add(egui::TextEdit::singleline(&mut f.from).hint_text("空白 = 最早").desired_width(120.0)).changed() {
                    f.confirm = false;
                }
                ui.end_row();
                ui.label("結束日期");
                if ui.add(egui::TextEdit::singleline(&mut f.to).hint_text("例如 2021-12-31").desired_width(120.0)).changed() {
                    f.confirm = false;
                }
                ui.end_row();
                ui.label("");
                ui.horizontal(|ui| {
                    let y = today().year();
                    for (label, last) in [(format!("到 {} 年底", y - 2), y - 2), (format!("到 {} 年底", y - 1), y - 1)] {
                        if ui.small_button(label).clicked() {
                            f.from.clear();
                            f.to = format!("{last}-12-31");
                            f.confirm = false;
                        }
                    }
                });
                ui.end_row();
            });
            match &range {
                Ok(_) => {
                    ui.label(RichText::new(format!("符合的行程：{n} 筆")).strong());
                    for s in &sample {
                        ui.label(RichText::new(format!("・{s}")).size(12.0).weak());
                    }
                    if n > sample.len() {
                        ui.label(RichText::new("・…").size(12.0).weak());
                    }
                }
                Err(e) if !f.to.trim().is_empty() || !f.from.trim().is_empty() => {
                    ui.colored_label(egui::Color32::from_rgb(0xb2, 0x2e, 0x2e), e);
                }
                Err(_) => {}
            }
            ui.label(RichText::new("Google 日曆訂閱的行程不會被刪除。刪除前會自動把目前的資料另存一份備份檔。").size(12.0).weak());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !f.confirm {
                    if ui.add_enabled(n > 0, egui::Button::new(format!("刪除 {n} 筆…"))).clicked() {
                        f.confirm = true;
                    }
                } else {
                    ui.colored_label(egui::Color32::from_rgb(0xb2, 0x2e, 0x2e), format!("確定要刪除這 {n} 筆行程嗎？"));
                    if ui.button("確定刪除").clicked() {
                        delete = true;
                    }
                }
                if ui.button("取消").clicked() {
                    cancel = true;
                }
            });
        });
        if delete {
            if let Ok((a, b)) = range {
                match self.purge_events(a, b) {
                    Ok((removed, backup)) => {
                        self.message = Some(("已刪除".into(), format!("已刪除 {removed} 筆行程。\n\n刪除前的資料備份在：\n{}", backup.display())));
                    }
                    Err(e) => self.message = Some(("刪除失敗".into(), e)),
                }
            }
            return;
        }
        if open && !cancel {
            self.purge = Some(f);
        }
    }

    /// Back up the data file, then remove local events whose start date is in [a, b].
    fn purge_events(&mut self, a: NaiveDate, b: NaiveDate) -> Result<(usize, std::path::PathBuf), String> {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let backup = self.store.file.with_file_name(format!("organizer-data.刪除前-{stamp}.json"));
        let json = serde_json::to_vec_pretty(&self.data).map_err(|e| e.to_string())?;
        std::fs::write(&backup, json).map_err(|e| format!("無法寫入備份 {}：{e}", backup.display()))?;
        let before = self.data.events.len();
        self.data.events.retain(|e| e.source.is_some() || e.date < a || e.date > b);
        let removed = before - self.data.events.len();
        self.save_now();
        Ok((removed, backup))
    }

    fn range_export_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.range_export.take() else { return };
        let mut open = true;
        let mut run = false;
        let mut cancel = false;
        egui::Window::new("依日期區段匯出（給 Organizer 97）").anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(460.0).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("匯出什麼：");
                ui.radio_value(&mut r.from_book, true, "手帳裡的資料");
                ui.radio_value(&mut r.from_book, false, "其他 .OR3 檔");
            });
            ui.add_space(4.0);
            egui::Grid::new("range_grid").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
                if !r.from_book {
                ui.label(".OR3 檔案");
                ui.horizontal(|ui| {
                    let name = r.file.as_ref().map(|f| f.display().to_string()).unwrap_or_else(|| "（尚未選擇）".into());
                    ui.label(name);
                    if ui.button("選擇…").clicked() {
                        if let Some(f) = rfd::FileDialog::new().add_filter("Lotus Organizer", &["or3", "OR3"]).pick_file() {
                            r.file = Some(f);
                        }
                    }
                });
                ui.end_row();
                }
                ui.label("開始日期");
                ui.add(egui::TextEdit::singleline(&mut r.from).hint_text("空白 = 最早").desired_width(120.0));
                ui.end_row();
                ui.label("結束日期");
                ui.add(egui::TextEdit::singleline(&mut r.to).hint_text("空白 = 最後").desired_width(120.0));
                ui.end_row();
                ui.label("");
                ui.horizontal(|ui| {
                    let first = self.selected.with_day(1).unwrap();
                    if ui.small_button(format!("{}月", first.month())).clicked() {
                        r.from = first.format("%Y-%m-%d").to_string();
                        r.to = (add_months(first, 1) - Duration::days(1)).format("%Y-%m-%d").to_string();
                    }
                    if ui.small_button(format!("{}年", first.year())).clicked() {
                        r.from = format!("{}-01-01", first.year());
                        r.to = format!("{}-12-31", first.year());
                    }
                    if ui.small_button("全部").clicked() {
                        r.from.clear();
                        r.to.clear();
                    }
                });
                ui.end_row();
            });
            if r.from_book {
                ui.checkbox(&mut r.include_subs, "包含 Google 日曆訂閱的行程");
                ui.label(RichText::new("輸出和 Organizer 97 自己匯出相同格式的 dBASE 檔（CALENDAR.DBF、TODO.DBF、ADDRESS.DBF、NOTEPAD.DBF、ANNIV.DBF，說明與內文在同名 .DBT，Big5 中文）。做成新的 .OR3：在 Organizer 97 選「檔案 → 新增」，再用「檔案 → 匯入」選 dBASE 格式，把各個 .DBF 匯入對應的區段，最後存檔。").size(12.0).weak());
                ui.label(RichText::new("日期可寫 2021-03-15、2021-03 或 2021。區段只套用在日曆和待辦事項（依截止日）；通訊錄、記事本、紀念日會全部匯出。").size(12.0).weak());
            } else {
            ui.checkbox(&mut r.big5, "給 Organizer 97 匯入用（dBASE .dbf，Big5 中文）");
            if r.big5 {
                ui.label(RichText::new("會多一個 dbf 資料夾（CALENDAR.DBF、PLANNER.DBF…）。做成新的 .OR3：在 Organizer 97 選「檔案 → 新增」，再用「檔案 → 匯入」選 dBASE 格式，把各個 .DBF 匯入對應的區段，最後存檔。").size(12.0).weak());
            } else {
                ui.label(RichText::new("輸出 UTF-8 的 .csv（Excel 可開）。").size(12.0).weak());
            }
            ui.label(RichText::new("日期可寫 2021-03-15、2021-03 或 2021。區段只套用在行事曆、計畫表、待辦事項、通話記錄；記事本、通訊錄、紀念日會全部匯出。").size(12.0).weak());
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(r.from_book || r.file.is_some(), egui::Button::new("匯出…")).clicked() {
                    run = true;
                }
                if ui.button("取消").clicked() {
                    cancel = true;
                }
            });
        });
        if run {
            match self.run_range_export(&r) {
                Ok(Some(msg)) => {
                    self.message = Some(("匯出完成".into(), msg));
                    return;
                }
                Ok(None) => {}
                Err(e) => self.message = Some(("匯出失敗".into(), e)),
            }
        }
        if open && !cancel {
            self.range_export = Some(r);
        }
    }

    /// Returns Ok(None) when the user cancelled the folder picker.
    fn run_range_export(&mut self, r: &RangeExport) -> Result<Option<String>, String> {
        use or3export::export;
        if r.from_book {
            return self.run_book_export(r);
        }
        let file = r.file.clone().ok_or("請先選擇 .OR3 檔案")?;
        let from = if r.from.trim().is_empty() { None } else { Some(export::parse_day(&r.from, false)?) };
        let to = if r.to.trim().is_empty() { None } else { Some(export::parse_day(&r.to, true)?) };
        let range = match (from, to) {
            (None, None) => None,
            (f, t) => Some((f.unwrap_or(0), t.unwrap_or(u32::MAX))),
        };
        if let Some((f, t)) = range {
            if f > t {
                return Err("開始日期晚於結束日期".into());
            }
        }
        let start_dir = file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let Some(dir) = rfd::FileDialog::new().set_title("選擇匯出到哪個資料夾").set_directory(&start_dir).pick_folder() else {
            return Ok(None);
        };
        let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "or3".into());
        let span = match range {
            None => "全部".to_string(),
            Some((f, t)) => format!(
                "{}～{}",
                if f == 0 { "最早".into() } else { f.to_string() },
                if t == u32::MAX { "最後".into() } else { t.to_string() }
            ),
        };
        let out = dir.join(format!("{stem}_匯出_{span}"));
        let raw = std::fs::read(&file).map_err(|e| format!("讀不到 {}：{e}", file.display()))?;
        let db = or3::or3::Or3::open(&raw)?;
        let opt = export::Options { out: out.clone(), big5: r.big5, raw: false, range, txt: r.big5, dbf: r.big5 };
        let rep = export::export_all(&db, &opt).map_err(|e| format!("寫入 {} 失敗：{e}", out.display()))?;
        open_path(&out);
        Ok(Some(format!("共寫出 {} 個檔案到\n{}\n\n{}", rep.files, out.display(), rep.lines.join("\n"))))
    }

    fn run_book_export(&mut self, r: &RangeExport) -> Result<Option<String>, String> {
        let parse = |s: &str, end: bool| -> Result<Option<NaiveDate>, String> {
            if s.trim().is_empty() {
                return Ok(None);
            }
            let k = or3export::export::parse_day(s, end)?;
            Ok(NaiveDate::from_ymd_opt((k / 10000) as i32, k / 100 % 100, k % 100))
        };
        let (from, to) = (parse(&r.from, false)?, parse(&r.to, true)?);
        let range = match (from, to) {
            (None, None) => None,
            (f, t) => Some((f.unwrap_or(NaiveDate::MIN), t.unwrap_or(NaiveDate::MAX))),
        };
        if let Some((f, t)) = range {
            if f > t {
                return Err("開始日期晚於結束日期".into());
            }
        }
        let Some(dir) = rfd::FileDialog::new().set_title("選擇匯出到哪個資料夾").pick_folder() else {
            return Ok(None);
        };
        let span = match range {
            None => "全部".to_string(),
            Some((f, t)) => format!(
                "{}～{}",
                if f == NaiveDate::MIN { "最早".into() } else { f.format("%Y%m%d").to_string() },
                if t == NaiveDate::MAX { "最後".into() } else { t.format("%Y%m%d").to_string() }
            ),
        };
        let out = dir.join(format!("手帳匯出_{span}"));
        let sum = crate::book_export::export(&self.data, &out, range, r.include_subs).map_err(|e| format!("寫入 {} 失敗：{e}", out.display()))?;
        open_path(&out);
        Ok(Some(format!("共寫出 {} 個檔案到\n{}\n\n{}", sum.files, out.display(), sum.lines.join("\n"))))
    }

    fn export_ics_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_file_name("organizer.ics").add_filter("iCalendar", &["ics"]).save_file() else {
            return;
        };
        let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//rust-organizer//ZH\r\n");
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n");
        for e in self.data.events.iter().filter(|e| e.source.is_none()) {
            s.push_str("BEGIN:VEVENT\r\n");
            s.push_str(&format!("UID:event-{}@rust-organizer\r\nDTSTAMP:{stamp}\r\n", e.id));
            match (e.start, e.end) {
                (Some(st), en) => {
                    s.push_str(&format!("DTSTART:{}\r\n", e.date.and_time(st).format("%Y%m%dT%H%M%S")));
                    if let Some(en) = en {
                        s.push_str(&format!("DTEND:{}\r\n", e.end_date.and_time(en).format("%Y%m%dT%H%M%S")));
                    }
                }
                (None, _) => {
                    s.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", e.date.format("%Y%m%d")));
                    s.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", (e.end_date + Duration::days(1)).format("%Y%m%d")));
                }
            }
            s.push_str(&format!("SUMMARY:{}\r\n", esc(&e.title)));
            if !e.notes.is_empty() {
                s.push_str(&format!("DESCRIPTION:{}\r\n", esc(&e.notes)));
            }
            if !e.category.is_empty() {
                s.push_str(&format!("CATEGORIES:{}\r\n", esc(&e.category)));
            }
            s.push_str("END:VEVENT\r\n");
        }
        for a in &self.data.anniversaries {
            let y = a.year.unwrap_or(2000);
            let Some(d) = NaiveDate::from_ymd_opt(y, a.month, a.day) else { continue };
            s.push_str(&format!(
                "BEGIN:VEVENT\r\nUID:anniv-{}@rust-organizer\r\nDTSTAMP:{stamp}\r\nDTSTART;VALUE=DATE:{}\r\nDTEND;VALUE=DATE:{}\r\nSUMMARY:{}\r\n{}END:VEVENT\r\n",
                a.id,
                d.format("%Y%m%d"),
                (d + Duration::days(1)).format("%Y%m%d"),
                esc(&a.title),
                if a.yearly { "RRULE:FREQ=YEARLY\r\n" } else { "" }
            ));
        }
        s.push_str("END:VCALENDAR\r\n");
        // Fold long lines per RFC 5545.
        let mut out = String::new();
        for line in s.split("\r\n").filter(|l| !l.is_empty()) {
            let mut n = 0;
            for ch in line.chars() {
                if n + ch.len_utf8() > 75 {
                    out.push_str("\r\n ");
                    n = 1;
                }
                out.push(ch);
                n += ch.len_utf8();
            }
            out.push_str("\r\n");
        }
        self.status = match std::fs::write(&path, out) {
            Ok(()) => format!("已匯出 {}", path.display()),
            Err(e) => format!("匯出失敗：{e}"),
        };
    }

    // ------------------------------------------------------------ calendar
    fn event_window(&mut self, ctx: &egui::Context) {
        let Some(form) = self.event_form.as_mut() else { return };
        let mut open = true;
        let mut action: Option<&str> = None;
        egui::Window::new(if form.id.is_some() { "編輯行程" } else { "新增行程" })
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(380.0)
            .show(ctx, |ui| {
                egui::Grid::new("event_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("標題");
                    ui.add(egui::TextEdit::singleline(&mut form.title).desired_width(260.0));
                    ui.end_row();
                    ui.label("開始日期");
                    ui.add(egui::TextEdit::singleline(&mut form.date).desired_width(110.0).hint_text("YYYY-MM-DD"));
                    ui.end_row();
                    ui.label("結束日期");
                    ui.add(egui::TextEdit::singleline(&mut form.end_date).desired_width(110.0).hint_text("YYYY-MM-DD"));
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut form.all_day, "整天");
                    ui.end_row();
                    if !form.all_day {
                        ui.label("時間");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut form.start).desired_width(60.0).hint_text("HH:MM"));
                            ui.label("到");
                            ui.add(egui::TextEdit::singleline(&mut form.end).desired_width(60.0).hint_text("HH:MM"));
                        });
                        ui.end_row();
                    }
                    ui.label("重要");
                    ui.checkbox(&mut form.important, "★ 重要事項（以紅色星號標示）");
                    ui.end_row();
                    ui.label("提醒");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("remind_combo").selected_text(remind_label(form.remind)).show_ui(ui, |ui| {
                            for (v, l) in REMIND_CHOICES {
                                ui.selectable_value(&mut form.remind, *v, *l);
                            }
                        });
                        if form.all_day && form.remind.is_some() {
                            ui.weak("（整天的行程以當天 08:00 為準）");
                        }
                    });
                    ui.end_row();
                    ui.label("顏色");
                    color_choice(ui, &mut form.color);
                    ui.end_row();
                    ui.label("分類");
                    ui.add(egui::TextEdit::singleline(&mut form.category).desired_width(260.0));
                    ui.end_row();
                    ui.label("備註");
                    ui.add(egui::TextEdit::multiline(&mut form.notes).desired_width(260.0).desired_rows(4));
                    ui.end_row();
                });
                if !form.error.is_empty() {
                    ui.colored_label(Color32::RED, &form.error);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("儲存").clicked() {
                        action = Some("save");
                    }
                    if ui.button("取消").clicked() {
                        action = Some("cancel");
                    }
                    if form.id.is_some() && ui.button(RichText::new("刪除").color(Color32::RED)).clicked() {
                        action = Some("delete");
                    }
                });
            });
        if !open {
            action = Some("cancel");
        }
        match action {
            Some("save") => {
                let id = form.id.unwrap_or(0);
                match form.build(id) {
                    Ok(mut ev) => {
                        if form.id.is_none() {
                            ev.id = self.data.new_id();
                            self.data.events.push(ev.clone());
                        } else if let Some(x) = self.data.events.iter_mut().find(|x| x.id == id) {
                            *x = ev.clone();
                        }
                        self.selected = ev.date;
                        self.month = ev.date.with_day(1).unwrap();
                        self.event_form = None;
                        self.touch(ctx);
                    }
                    Err(e) => form.error = e,
                }
            }
            Some("delete") => {
                let id = form.id.unwrap();
                self.confirm_delete = Some((Tab::Calendar, id, form.title.clone()));
                self.event_form = None;
            }
            Some("cancel") => self.event_form = None,
            _ => {}
        }
    }
    fn anniv_window(&mut self, ctx: &egui::Context) {
        let Some(f) = self.anniv_form.as_mut() else { return };
        let mut open = true;
        let mut action = "";
        egui::Window::new(if f.id.is_some() { "編輯紀念日" } else { "新增紀念日" }).open(&mut open).collapsible(false).show(ctx, |ui| {
            egui::Grid::new("ag").num_columns(2).show(ui, |ui| {
                ui.label("名稱");
                ui.text_edit_singleline(&mut f.title);
                ui.end_row();
                ui.label("日期");
                ui.add(egui::TextEdit::singleline(&mut f.date).hint_text("YYYY-MM-DD").desired_width(110.0));
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut f.yearly, "每年重複");
                ui.end_row();
                ui.label("顏色");
                color_choice(ui, &mut f.color);
                ui.end_row();
            });
            if !f.error.is_empty() {
                ui.colored_label(Color32::RED, &f.error);
            }
            ui.horizontal(|ui| {
                if ui.button("儲存").clicked() {
                    action = "save";
                }
                if ui.button("取消").clicked() {
                    action = "cancel";
                }
                if f.id.is_some() && ui.button(RichText::new("刪除").color(Color32::RED)).clicked() {
                    action = "delete";
                }
            });
        });
        if !open {
            action = "cancel";
        }
        match action {
            "save" => match parse_date(&f.date) {
                Some(d) if !f.title.trim().is_empty() => {
                    let a = Anniversary { id: f.id.unwrap_or(0), title: f.title.trim().into(), month: d.month(), day: d.day(), year: Some(d.year()), yearly: f.yearly, color: f.color };
                    match f.id {
                        Some(id) => {
                            if let Some(x) = self.data.anniversaries.iter_mut().find(|x| x.id == id) {
                                *x = a;
                            }
                        }
                        None => {
                            let id = self.data.new_id();
                            self.data.anniversaries.push(Anniversary { id, ..a });
                        }
                    }
                    self.anniv_form = None;
                    self.touch(ctx);
                }
                Some(_) => f.error = "請輸入名稱".into(),
                None => f.error = "日期格式應為 YYYY-MM-DD".into(),
            },
            "delete" => {
                self.confirm_delete = Some((Tab::Anniversary, f.id.unwrap(), f.title.clone()));
                self.anniv_form = None;
            }
            "cancel" => self.anniv_form = None,
            _ => {}
        }
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some((title, body)) = self.message.clone() {
            let mut close = false;
            egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(body);
                ui.add_space(8.0);
                if ui.button("確定").clicked() {
                    close = true;
                }
            });
            if close {
                self.message = None;
            }
        }
        if let Some((tab, id, title)) = self.confirm_delete.clone() {
            let mut answer: Option<bool> = None;
            egui::Window::new("確認刪除").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(format!("確定要刪除「{title}」嗎？"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("刪除").color(Color32::RED)).clicked() {
                        answer = Some(true);
                    }
                    if ui.button("取消").clicked() {
                        answer = Some(false);
                    }
                });
            });
            if let Some(yes) = answer {
                if yes {
                    match tab {
                        Tab::Calendar => self.data.events.retain(|x| x.id != id),
                        Tab::Todo => self.data.todos.retain(|x| x.id != id),
                        Tab::Contacts => {
                            self.data.contacts.retain(|x| x.id != id);
                            self.selected_contact = None;
                        }
                        Tab::Notepad => {
                            self.data.notes.retain(|x| x.id != id);
                            self.selected_note = None;
                        }
                        Tab::Anniversary => self.data.anniversaries.retain(|x| x.id != id),
                    }
                    self.touch(ctx);
                }
                self.confirm_delete = None;
            }
        }
    }
}

impl eframe::App for OrganizerApp {
    fn on_exit(&mut self) {
        // e.g. 「結束」 from the tray right after an edit: don't lose it.
        if self.dirty_since.is_some() {
            self.save_now();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("檔案", |ui| {
                    if ui.button("匯入 Lotus Organizer 檔案 (.OR3)…").clicked() {
                        ui.close();
                        self.import_dialog(&ctx);
                    }
                    if ui.button("匯入 .ics 檔（Google 日曆匯出）…").clicked() {
                        ui.close();
                        self.import_ics_dialog(&ctx);
                    }
                    if ui.button("Google 日曆訂閱…").clicked() {
                        ui.close();
                        self.subs_open = true;
                    }
                    ui.separator();
                    if ui.button("依日期區段匯出（給 Organizer 97）…").clicked() {
                        ui.close();
                        let first = self.selected.with_day(1).unwrap();
                        let last = add_months(first, 1) - Duration::days(1);
                        let file = self.range_export.take().and_then(|r| r.file);
                        self.range_export = Some(RangeExport { file, from: first.format("%Y-%m-%d").to_string(), to: last.format("%Y-%m-%d").to_string(), big5: true, from_book: true, include_subs: false });
                    }
                    if ui.button("列印…    Ctrl+P").clicked() {
                        ui.close();
                        self.open_print();
                    }
                    if ui.button("設定（開機自動執行、系統匣）…").clicked() {
                        ui.close();
                        self.settings_open = true;
                        self.autostart_on = crate::sys::autostart_command().is_some();
                    }
                    ui.separator();
                    if ui.button("刪除一段時間的行事曆…").clicked() {
                        ui.close();
                        self.purge = Some(PurgeForm { from: String::new(), to: String::new(), confirm: false });
                    }
                    if ui.button("匯出日曆與紀念日 (.ics)…").clicked() {
                        ui.close();
                        self.export_ics_dialog();
                    }
                    ui.separator();
                    if ui.button("立即儲存").clicked() {
                        ui.close();
                        self.save_now();
                    }
                    if ui.button("開啟資料夾").clicked() {
                        ui.close();
                        if let Some(dir) = self.store.file.parent() {
                            open_path(dir);
                        }
                    }
                    ui.separator();
                    if ui.button("結束").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("檢視", |ui| {
                    for (v, label) in [
                        (planner::CalView::Week, "週計畫"),
                        (planner::CalView::Month, "月曆＋當天時間表"),
                        (planner::CalView::FullMonth, "整月行事曆"),
                    ] {
                        let on = self.tab == Tab::Calendar && self.cal_view == v;
                        if ui.radio(on, label).clicked() {
                            ui.close();
                            self.tab = Tab::Calendar;
                            self.cal_view = v;
                        }
                    }
                    ui.separator();
                    if ui.button("文字大小與顏色…").clicked() {
                        ui.close();
                        self.text_open = true;
                    }
                    if ui.button("跳到日期…    Ctrl+G").clicked() {
                        ui.close();
                        self.goto = Some((String::new(), String::new()));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.search.is_empty() && ui.small_button("✕").clicked() {
                        self.search.clear();
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.search).id_salt("global_search").hint_text("🔍 搜尋全部").desired_width(200.0));
                });
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.weak(&self.status);
                if self.dirty_since.is_some() {
                    ui.weak("（尚未儲存）");
                }
            });
        });

        egui::CentralPanel::default_margins().frame(egui::Frame::NONE.fill(planner::DESK)).show(ui, |ui| {
            self.binder(ui);
        });

        self.poll_sync(&ctx);
        self.event_window(&ctx);
        self.view_event_window(&ctx);
        self.subs_window(&ctx);
        self.range_export_window(&ctx);
        self.goto_window(&ctx);
        self.purge_window(&ctx);
        self.print_window(&ctx);
        self.settings_window(&ctx);
        self.text_window(&ctx);
        self.alerts_window(&ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::P)) {
            self.open_print();
        }
        self.frames = self.frames.saturating_add(1);
        if crate::tray::exit_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.start_minimized {
            if self.tray.is_none() {
                self.start_minimized = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            } else if self.frames >= 3 {
                // eframe shows the window after the first painted frame; park it after that.
                self.start_minimized = false;
                crate::tray::hide_window();
            } else {
                ctx.request_repaint();
            }
        }
        // The tray's watcher thread moves a minimized window into the tray.
        crate::tray::MIN_TO_TRAY.store(!self.data.keep_in_taskbar, std::sync::atomic::Ordering::Relaxed);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G)) {
            self.goto = Some((String::new(), String::new()));
        }
        self.anniv_window(&ctx);
        self.dialogs(&ctx);

        // Autosave a second after the last change.
        if let Some(since) = self.dirty_since {
            let t = ctx.input(|i| i.time);
            if t - since > 1.0 {
                self.save_now();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty_since.is_some() {
            self.save_now();
        }
    }
}

impl Drop for OrganizerApp {
    fn drop(&mut self) {
        if self.dirty_since.is_some() {
            let _ = self.store.save(&self.data);
        }
    }
}

fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let m0 = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap()
}

fn weekday_zh(w: Weekday) -> &'static str {
    ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"][w.num_days_from_monday() as usize]
}

fn open_path(p: &std::path::Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(p).spawn();
    let _ = r;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months() {
        let d = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        assert_eq!(add_months(d, -1), NaiveDate::from_ymd_opt(2023, 12, 1).unwrap());
        assert_eq!(add_months(d, 13), NaiveDate::from_ymd_opt(2025, 2, 1).unwrap());
    }

    #[test]
    fn parsing() {
        assert!(parse_date("2024/2/29").is_some());
        assert_eq!(parse_time("9:05"), NaiveTime::from_hms_opt(9, 5, 0));
    }
}
