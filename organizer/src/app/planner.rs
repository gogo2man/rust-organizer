//! The paper-planner look: a leather binder with rings, two facing pages,
//! coloured index tabs on the right edge and page turning.

use super::*;
use chrono::Timelike;
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, Ui, UiBuilder};

pub const DESK: Color32 = Color32::from_rgb(0x3a, 0x30, 0x2a);
const COVER: Color32 = Color32::from_rgb(0x6b, 0x34, 0x2c);
const COVER_EDGE: Color32 = Color32::from_rgb(0x4e, 0x24, 0x1e);
const PAPER: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xe9);
const PAPER_EDGE: Color32 = Color32::from_rgb(0xe6, 0xdc, 0xc4);
pub(crate) const INK: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x3a);
pub(crate) const BLUE_INK: Color32 = Color32::from_rgb(0x26, 0x4a, 0x8c);
const RED_INK: Color32 = Color32::from_rgb(0xb2, 0x2e, 0x2e);
const RULE: Color32 = Color32::from_rgb(0xc9, 0xd9, 0xea);
const MARGIN: Color32 = Color32::from_rgb(0xe8, 0xa6, 0xa6);
const FAINT: Color32 = Color32::from_rgb(0x8a, 0x84, 0x78);
const HIGHLIGHT: Color32 = Color32::from_rgb(0xff, 0xe8, 0x8a);

const TURN_SECS: f64 = 0.35;

pub(crate) fn start_turn_pub(app: &mut OrganizerApp, ctx: &egui::Context, forward: bool) {
    app.start_turn(ctx, forward);
}

/// How the calendar spread is laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CalView {
    /// 週計畫：一～三在左頁，四～日在右頁。
    Week,
    /// 月曆在左頁，選取日的時間表在右頁。
    Month,
    /// 整月行事曆攤在左右兩頁（日～三／四～六＋備忘）。
    FullMonth,
}

fn lunar_color(l: &crate::lunar::Lunar) -> Color32 {
    if l.festival.is_some() {
        RED_INK.gamma_multiply(0.85)
    } else {
        FAINT
    }
}

pub fn paper_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::from_rgb(0xec, 0xe4, 0xd2);
    v.window_fill = PAPER;
    v.extreme_bg_color = Color32::from_rgb(0xff, 0xfc, 0xf4);
    v.faint_bg_color = Color32::from_rgb(0xf4, 0xed, 0xdc);
    v.hyperlink_color = BLUE_INK;
    v.selection.bg_fill = HIGHLIGHT;
    v.selection.stroke = Stroke::new(1.0, INK);
    v.override_text_color = Some(INK);
    v
}

fn ink(s: impl Into<String>) -> RichText {
    RichText::new(s.into()).color(INK)
}

/// A label that reacts to clicks like a link but keeps the ink colour.
/// egui's normal body text size; `TextStyle::k` scales from it.
pub(crate) const BODY: f32 = 12.5;

/// Apply a section's text style to a piece of ink (size relative to `base`).
fn styled(t: RichText, st: &crate::model::TextStyle, base: f32) -> RichText {
    let t = if st.scale.is_some() { t.size(base * st.k()) } else { t };
    match st.color {
        Some([r, g, b]) => t.color(Color32::from_rgb(r, g, b)),
        None => t,
    }
}

fn anniv_color(a: &crate::model::Anniversary) -> Color32 {
    a.color.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or(RED_INK)
}

fn rgb(c: Option<[u8; 3]>) -> Option<Color32> {
    c.map(|[r, g, b]| Color32::from_rgb(r, g, b))
}

fn style_color(st: &crate::model::TextStyle, default: Color32) -> Color32 {
    st.color.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or(default)
}

fn ink_link(ui: &mut Ui, text: RichText) -> egui::Response {
    let r = ui.add(egui::Label::new(text).sense(Sense::click()).truncate());
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().line_segment([r.rect.left_bottom(), r.rect.right_bottom()], Stroke::new(1.0, BLUE_INK.gamma_multiply(0.6)));
    }
    r
}

fn plain_edit(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).frame(egui::Frame::NONE).text_color(INK)
}

fn ruled(p: &egui::Painter, rect: Rect, first_y: f32, step: f32) {
    let mut y = first_y;
    while y < rect.bottom() - 2.0 {
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, RULE));
        y += step;
    }
}

impl OrganizerApp {
    fn hand(&self, size: f32) -> FontId {
        FontId::new(size, self.hand.clone())
    }
    fn htext(&self, s: impl Into<String>, size: f32) -> RichText {
        RichText::new(s.into()).family(self.hand.clone()).size(size).color(INK)
    }

    fn start_turn(&mut self, ctx: &egui::Context, forward: bool) {
        self.turn = Some((ctx.input(|i| i.time), forward));
        ctx.request_repaint();
    }

    pub(super) fn binder(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let p = ui.painter().clone();
        let tab_w = 78.0;
        let cover = Rect::from_min_max(full.min + vec2(14.0, 12.0), full.max - vec2(14.0 + tab_w - 8.0, 12.0));
        p.rect_filled(cover.translate(vec2(4.0, 6.0)), 16.0, Color32::from_black_alpha(90));
        p.rect_filled(cover, 16.0, COVER);
        p.rect_stroke(cover.shrink(6.0), 12.0, Stroke::new(1.0, Color32::from_rgb(0x9a, 0x5a, 0x4a)), egui::StrokeKind::Inside);
        p.rect_stroke(cover, 16.0, Stroke::new(2.0, COVER_EDGE), egui::StrokeKind::Inside);

        let inner = cover.shrink2(vec2(20.0, 18.0));
        let spine = 46.0;
        let page_w = ((inner.width() - spine) / 2.0).floor();
        let left = Rect::from_min_size(inner.min, vec2(page_w, inner.height()));
        let right = Rect::from_min_size(pos2(left.right() + spine, inner.top()), vec2(page_w, inner.height()));

        // Page stacks for thickness, then the pages.
        for k in (1..=3).rev() {
            let o = k as f32 * 2.0;
            p.rect_filled(left.translate(vec2(-o, o)), 4.0, PAPER_EDGE);
            p.rect_filled(right.translate(vec2(o, o)), 4.0, PAPER_EDGE);
        }
        p.rect_filled(left, 4.0, PAPER);
        p.rect_filled(right, 4.0, PAPER);
        // Shading towards the spine.
        for i in 0..10 {
            let a = (10 - i) as u8 * 3;
            let w = 2.0;
            p.rect_filled(Rect::from_min_size(pos2(left.right() - (i as f32 + 1.0) * w, left.top()), vec2(w, left.height())), 0.0, Color32::from_black_alpha(a));
            p.rect_filled(Rect::from_min_size(pos2(right.left() + i as f32 * w, right.top()), vec2(w, right.height())), 0.0, Color32::from_black_alpha(a));
        }

        self.index_tabs(ui, cover, right);

        let pad = vec2(26.0, 18.0);
        let lc = left.shrink2(pad);
        let rc = Rect::from_min_max(right.min + vec2(30.0, 18.0), right.max - vec2(22.0, 18.0));
        let searching = !self.search.trim().is_empty();
        if searching {
            self.search_pages(ui, lc, rc);
        } else {
            match self.tab {
                Tab::Calendar => self.calendar_pages(ui, lc, rc),
                Tab::Todo => self.todo_pages(ui, lc, rc),
                Tab::Contacts => self.contact_pages(ui, lc, rc),
                Tab::Notepad => self.note_pages(ui, lc, rc),
                Tab::Anniversary => self.anniv_pages(ui, lc, rc),
            }
        }

        // Dog-ear corners turn the page.
        if !searching && matches!(self.tab, Tab::Calendar | Tab::Contacts | Tab::Notepad) {
            if self.corner(ui, left, true) {
                self.turn_page(ui.ctx(), false);
            }
            if self.corner(ui, right, false) {
                self.turn_page(ui.ctx(), true);
            }
            let keys = ui.ctx().input(|i| (i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::PageDown)));
            if keys.0 {
                self.turn_page(ui.ctx(), false);
            }
            if keys.1 {
                self.turn_page(ui.ctx(), true);
            }
        }

        self.rings(&p, left, right);
        self.turn_overlay(ui, left, right);
    }

    fn rings(&self, p: &egui::Painter, left: Rect, right: Rect) {
        let n = 6;
        let x0 = left.right() - 8.0;
        let x1 = right.left() + 8.0;
        let top = left.top() + 40.0;
        let step = (left.height() - 80.0) / (n - 1) as f32;
        for i in 0..n {
            let y = top + i as f32 * step;
            for k in [-9.0, 9.0] {
                let y = y + k;
                p.circle_filled(pos2(x0, y), 4.0, Color32::from_rgb(0x55, 0x4a, 0x40));
                p.circle_filled(pos2(x1, y), 4.0, Color32::from_rgb(0x55, 0x4a, 0x40));
                let pts = [pos2(x0, y), pos2((x0 + x1) / 2.0, y - 7.0), pos2(x1, y)];
                let shape = egui::epaint::QuadraticBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(4.0, Color32::from_rgb(0x9c, 0xa3, 0xab)));
                p.add(shape);
                let hi = [pos2(x0 + 2.0, y - 1.0), pos2((x0 + x1) / 2.0, y - 8.5), pos2(x1 - 2.0, y - 1.0)];
                let shape = egui::epaint::QuadraticBezierShape::from_points_stroke(hi, false, Color32::TRANSPARENT, Stroke::new(1.2, Color32::from_rgb(0xe8, 0xec, 0xf0)));
                p.add(shape);
            }
        }
    }

    fn index_tabs(&mut self, ui: &mut Ui, cover: Rect, right: Rect) {
        let n = Tab::ALL.len();
        let top = cover.top() + 30.0;
        let gap = 6.0;
        let h = ((cover.height() - 60.0) / n as f32 - gap).min(86.0);
        let searching = !self.search.trim().is_empty();
        let mut clicked = None;
        for (i, t) in Tab::ALL.iter().enumerate() {
            let sel = *t == self.tab && !searching;
            let x0 = if sel { right.right() - 6.0 } else { cover.right() - 4.0 };
            let r = Rect::from_min_size(pos2(x0, top + i as f32 * (h + gap)), vec2(cover.right() + 68.0 - x0, h));
            let resp = ui.interact(r, ui.make_persistent_id(("tab", i)), Sense::click());
            let fill = if resp.hovered() && !sel { t.color().gamma_multiply(1.1) } else { t.color() };
            let p = ui.painter();
            p.rect_filled(r.translate(vec2(2.0, 2.0)), egui::CornerRadius { nw: 0, sw: 0, ne: 10, se: 10 }, Color32::from_black_alpha(60));
            p.rect_filled(r, egui::CornerRadius { nw: 0, sw: 0, ne: 10, se: 10 }, fill);
            if sel {
                // The selected tab belongs to the open page.
                p.rect_filled(Rect::from_min_max(pos2(right.right() - 6.0, r.top()), pos2(right.right(), r.bottom())), 0.0, fill);
            }
            // Vertical label, one character per line.
            let chars: Vec<char> = t.label().chars().collect();
            let fs = 15.0;
            let lh = fs + 2.0;
            let cx = r.right() - 30.0;
            let y0 = r.center().y - lh * chars.len() as f32 / 2.0 + lh / 2.0;
            for (k, c) in chars.iter().enumerate() {
                p.text(pos2(cx, y0 + k as f32 * lh), Align2::CENTER_CENTER, c.to_string(), self.hand(fs), Color32::from_rgb(0x2a, 0x22, 0x1c));
            }
            if resp.clicked() {
                clicked = Some(*t);
            }
        }
        if let Some(t) = clicked {
            let from = Tab::ALL.iter().position(|x| *x == self.tab).unwrap_or(0);
            let to = Tab::ALL.iter().position(|x| *x == t).unwrap_or(0);
            if t != self.tab || searching {
                self.search.clear();
                self.tab = t;
                self.start_turn(ui.ctx(), to >= from);
            }
        }
    }

    /// Folded page corner; returns true when clicked.
    fn corner(&self, ui: &mut Ui, page: Rect, left: bool) -> bool {
        let s = 30.0;
        let (a, b, c) = if left {
            (page.left_bottom(), page.left_bottom() + vec2(s, 0.0), page.left_bottom() + vec2(0.0, -s))
        } else {
            (page.right_bottom(), page.right_bottom() + vec2(-s, 0.0), page.right_bottom() + vec2(0.0, -s))
        };
        let hit = Rect::from_two_pos(a, a + vec2(if left { s } else { -s }, -s));
        let resp = ui.interact(hit, ui.make_persistent_id(("corner", left)), Sense::click());
        let p = ui.painter();
        p.add(egui::Shape::convex_polygon(vec![a, b, c], DESK, Stroke::NONE));
        let fold = if resp.hovered() { Color32::from_rgb(0xf0, 0xe6, 0xcc) } else { Color32::from_rgb(0xe9, 0xdf, 0xc6) };
        let tip = if left { page.left_bottom() + vec2(s, -s) } else { page.right_bottom() + vec2(-s, -s) };
        p.add(egui::Shape::convex_polygon(vec![b, c, tip], fold, Stroke::new(1.0, PAPER_EDGE)));
        let label_pos = if left { tip + vec2(-11.0, 11.0) } else { tip + vec2(11.0, 11.0) };
        p.text(label_pos, Align2::CENTER_CENTER, if left { "◀" } else { "▶" }, FontId::proportional(11.0), FAINT);
        resp.on_hover_text(if left { "上一頁 (PageUp)" } else { "下一頁 (PageDown)" }).clicked()
    }

    fn turn_page(&mut self, ctx: &egui::Context, forward: bool) {
        let step: i32 = if forward { 1 } else { -1 };
        match self.tab {
            Tab::Calendar => {
                if self.cal_view == CalView::Week {
                    self.selected += Duration::days(7 * step as i64);
                } else {
                    let d = add_months(self.selected.with_day(1).unwrap(), step);
                    self.selected = d;
                }
                self.month = self.selected.with_day(1).unwrap();
            }
            Tab::Contacts => {
                let ids = self.sorted_contacts();
                if ids.is_empty() {
                    return;
                }
                let i = self.selected_contact.and_then(|id| ids.iter().position(|(x, _)| *x == id));
                let j = match i {
                    Some(i) => (i as i32 + step).clamp(0, ids.len() as i32 - 1) as usize,
                    None => 0,
                };
                self.selected_contact = Some(ids[j].0);
            }
            Tab::Notepad => {
                let n = self.data.notes.len();
                if n == 0 {
                    return;
                }
                let i = self.selected_note.and_then(|id| self.data.notes.iter().position(|x| x.id == id));
                let j = match i {
                    Some(i) => (i as i32 + step).clamp(0, n as i32 - 1) as usize,
                    None => 0,
                };
                self.selected_note = Some(self.data.notes[j].id);
            }
            _ => return,
        }
        self.start_turn(ctx, forward);
    }

    fn turn_overlay(&mut self, ui: &mut Ui, left: Rect, right: Rect) {
        let Some((t0, fwd)) = self.turn else { return };
        let t = ui.ctx().input(|i| i.time);
        let k = ((t - t0) / TURN_SECS) as f32;
        if k >= 1.0 {
            self.turn = None;
            return;
        }
        let k = k * k * (3.0 - 2.0 * k); // ease
        let spine_l = left.right();
        let spine_r = right.left();
        let span = right.right() - left.left();
        // Position of the turning page's free edge, sweeping across the spread.
        let x = if fwd { right.right() - k * span } else { left.left() + k * span };
        let p = ui.painter();
        let page = if x > spine_r {
            Some(Rect::from_min_max(pos2(spine_r, right.top()), pos2(x, right.bottom())))
        } else if x < spine_l {
            Some(Rect::from_min_max(pos2(x, left.top()), pos2(spine_l, left.bottom())))
        } else {
            None
        };
        if let Some(r) = page {
            let lift = 6.0 * (1.0 - (2.0 * k - 1.0).abs());
            let r = r.expand2(vec2(0.0, lift));
            p.rect_filled(r.translate(vec2(if fwd { -4.0 } else { 4.0 }, 3.0)), 3.0, Color32::from_black_alpha(50));
            p.rect_filled(r, 3.0, PAPER);
            let edge_x = if (x > spine_r) == fwd { r.left() } else { r.right() };
            let _ = edge_x;
            for i in 0..8 {
                let w = 3.0;
                let a = (8 - i) as u8 * 4;
                let xs = if x > spine_r { r.right() - (i as f32 + 1.0) * w } else { r.left() + i as f32 * w };
                p.rect_filled(Rect::from_min_size(pos2(xs, r.top()), vec2(w, r.height())), 0.0, Color32::from_black_alpha(a));
            }
        }
        ui.ctx().request_repaint();
    }

    fn page_header(&self, ui: &mut Ui, title: &str, sub: &str) {
        ui.horizontal(|ui| {
            ui.label(self.htext(title, 24.0));
            if !sub.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(sub).color(FAINT));
            }
        });
        let r = ui.available_rect_before_wrap();
        let p = ui.painter();
        p.line_segment([pos2(r.left(), r.top()), pos2(r.right(), r.top())], Stroke::new(1.5, INK.gamma_multiply(0.7)));
        p.line_segment([pos2(r.left(), r.top() + 3.0), pos2(r.right(), r.top() + 3.0)], Stroke::new(0.8, INK.gamma_multiply(0.5)));
        ui.add_space(8.0);
    }

    fn in_page<R>(&mut self, ui: &mut Ui, rect: Rect, salt: &str, f: impl FnOnce(&mut Self, &mut Ui) -> R) -> R {
        ui.scope_builder(UiBuilder::new().max_rect(rect).id_salt(salt).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.set_clip_rect(rect.expand(4.0));
            f(self, ui)
        })
        .inner
    }

    // ------------------------------------------------------------ calendar

    fn calendar_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        if self.cal_view == CalView::FullMonth {
            self.full_month(ui, lc, rc);
        } else if self.cal_view == CalView::Week {
            let monday = self.selected - Duration::days(self.selected.weekday().num_days_from_monday() as i64);
            let week_no = monday.iso_week().week();
            let title = format!("{}年{}月", monday.year(), monday.month());
            let head_h = self.in_page(ui, lc, "cal_lhead", |s, ui| {
                s.cal_header(ui, &title, &format!("第 {week_no} 週"));
                ui.min_rect().height()
            });
            let sunday = monday + Duration::days(6);
            self.in_page(ui, rc, "cal_rhead", |s, ui| {
                let sub = format!("{} – {}", monday.format("%m/%d"), sunday.format("%m/%d"));
                s.page_header(ui, &format!("{}月", sunday.month()), &sub);
            });
            let body_l = Rect::from_min_max(pos2(lc.left(), lc.top() + head_h + 2.0), lc.max);
            let body_r = Rect::from_min_max(pos2(rc.left(), lc.top() + head_h + 2.0), rc.max);
            let hl = body_l.height() / 3.0;
            for i in 0..3 {
                let r = Rect::from_min_size(pos2(body_l.left(), body_l.top() + i as f32 * hl), vec2(body_l.width(), hl));
                self.day_box(ui, r, monday + Duration::days(i));
            }
            let hr = body_r.height() / 4.0;
            for i in 0..4 {
                let r = Rect::from_min_size(pos2(body_r.left(), body_r.top() + i as f32 * hr), vec2(body_r.width(), hr));
                self.day_box(ui, r, monday + Duration::days(3 + i));
            }
        } else {
            let first = self.selected.with_day(1).unwrap();
            let title = format!("{}年{}月", first.year(), first.month());
            let head_h = self.in_page(ui, lc, "cal_lhead", |s, ui| {
                s.cal_header(ui, &title, "");
                ui.min_rect().height()
            });
            let body = Rect::from_min_max(pos2(lc.left(), lc.top() + head_h + 2.0), lc.max);
            self.month_grid(ui, body, first);
            self.day_schedule(ui, rc);
        }
    }

    fn cal_header(&mut self, ui: &mut Ui, title: &str, sub: &str) {
        ui.horizontal(|ui| {
            ui.label(self.htext(title, 24.0));
            if !sub.is_empty() {
                ui.label(RichText::new(sub).color(FAINT));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("今天").clicked() {
                    let t = today();
                    let fwd = t > self.selected;
                    self.selected = t;
                    self.month = t.with_day(1).unwrap();
                    self.start_turn(ui.ctx(), fwd);
                }
                if ui.button("跳到…").on_hover_text("跳到任何一天 (Ctrl+G)").clicked() {
                    self.goto = Some((String::new(), String::new()));
                }
                for (v, label, tip) in [
                    (CalView::FullMonth, "整月", "整個月的行事曆攤開在兩頁"),
                    (CalView::Month, "月", "月曆＋當天時間表"),
                    (CalView::Week, "週", "週計畫"),
                ] {
                    if ui.selectable_label(self.cal_view == v, label).on_hover_text(tip).clicked() && self.cal_view != v {
                        let fwd = (v as u8) > (self.cal_view as u8);
                        self.cal_view = v;
                        self.start_turn(ui.ctx(), fwd);
                    }
                }
            });
        });
        let r = ui.available_rect_before_wrap();
        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, INK.gamma_multiply(0.7)));
        ui.painter().line_segment([r.left_top() + vec2(0.0, 3.0), r.right_top() + vec2(0.0, 3.0)], Stroke::new(0.8, INK.gamma_multiply(0.5)));
        ui.add_space(6.0);
    }

    fn event_line(&self, e: &Event) -> RichText {
        let time = match e.start {
            Some(s) => s.format("%H:%M ").to_string(),
            None => String::new(),
        };
        let c = self.cal_color(e);
        let star = if e.important { "★" } else { "" };
        let bell = if e.remind.is_some() { "⏰" } else { "" };
        let t = RichText::new(format!("{star}{time}{}{bell}", e.title)).color(c).size(BODY * self.data.text.calendar.k());
        if e.important { t.strong() } else { t }
    }

    /// Colour of an event: its Google calendar's colour, red when important,
    /// otherwise the colour chosen for 「日曆」 (or the default blue / black ink).
    fn cal_color(&self, e: &Event) -> Color32 {
        if let Some([r, g, b]) = e.color {
            return Color32::from_rgb(r, g, b);
        }
        self.event_color(e).unwrap_or(if e.important {
            RED_INK
        } else {
            style_color(&self.data.text.calendar, if e.start.is_some() { BLUE_INK } else { INK })
        })
    }

    fn day_box(&mut self, ui: &mut Ui, r: Rect, d: NaiveDate) {
        let p = ui.painter().clone();
        let t = today();
        let resp = ui.interact(r, ui.make_persistent_id(("daybox", d)), Sense::click());
        if d == self.selected {
            p.rect_filled(r.shrink(1.0), 2.0, HIGHLIGHT.gamma_multiply(0.35));
        }
        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, INK.gamma_multiply(0.35)));
        let red = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let num_col = if red { RED_INK } else { INK };
        let num_rect = p.text(r.left_top() + vec2(2.0, 4.0), Align2::LEFT_TOP, d.day().to_string(), self.hand(26.0), num_col);
        if d == t {
            p.circle_stroke(num_rect.center(), num_rect.height() * 0.62, Stroke::new(1.5, RED_INK.gamma_multiply(0.8)));
        }
        let wd = p.text(num_rect.right_bottom() + vec2(6.0, -4.0), Align2::LEFT_BOTTOM, weekday_zh(d.weekday()), FontId::proportional(12.0), FAINT);
        if let Some(l) = crate::lunar::lunar(d) {
            let text = match l.festival {
                Some(f) => format!("{}{}　{f}", l.month, l.day),
                None => format!("{}{}", l.month, l.day),
            };
            p.text(r.right_top() + vec2(-4.0, wd.bottom() - r.top()), Align2::RIGHT_BOTTOM, text, FontId::proportional(11.0), lunar_color(&l));
        }
        // ruled lines inside the box
        ruled(&p, Rect::from_min_max(pos2(r.left() + 44.0, r.top()), r.max), r.top() + 24.0 + 20.0, 20.0);

        let content = Rect::from_min_max(pos2(r.left() + 46.0, r.top() + 26.0), pos2(r.right() - 2.0, r.bottom() - 2.0));
        let mut open: Option<Event> = None;
        let mut more = false;
        let annivs: Vec<(String, Color32)> = self.data.anniversaries.iter().filter(|a| a.falls_on(d)).map(|a| (a.title.clone(), anniv_color(a))).collect();
        let events: Vec<Event> = self.data.events_on(d).into_iter().cloned().collect();
        let max_lines = ((content.height()) / (20.0 * self.data.text.calendar.k().max(1.0))).floor().max(1.0) as usize;
        ui.scope_builder(UiBuilder::new().max_rect(content).id_salt(("dayc", d)), |ui| {
            ui.set_clip_rect(content);
            ui.spacing_mut().item_spacing.y = 4.0;
            let mut used = 0;
            for (a, ac) in &annivs {
                ui.label(RichText::new(format!("🎂 {a}")).color(*ac));
                used += 1;
            }
            let total = events.len();
            for (i, e) in events.iter().enumerate() {
                if used + 1 >= max_lines && i + 1 < total {
                    if ink_link(ui, RichText::new(format!("…還有 {} 筆", total - i)).color(FAINT)).clicked() {
                        more = true;
                    }
                    break;
                }
                if ink_link(ui, self.event_line(e)).on_hover_text(&e.title).clicked() {
                    open = Some(e.clone());
                }
                used += 1;
            }
        });
        if let Some(e) = open {
            self.open_event(e);
        }
        if more {
            self.selected = d;
            self.cal_view = CalView::Month;
            self.start_turn(ui.ctx(), true);
        }
        if resp.double_clicked() {
            self.selected = d;
            self.event_form = Some(EventForm::new(d));
        } else if resp.clicked() {
            self.selected = d;
        }
        resp.on_hover_text("按兩下新增行程");
    }

    /// 整月行事曆：日～三在左頁，四～六與本月備忘在右頁。
    fn full_month(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let first = self.selected.with_day(1).unwrap();
        let next = add_months(first, 1);
        let title = format!("{}年{}月", first.year(), first.month());
        let head_h = self.in_page(ui, lc, "fm_lhead", |s, ui| {
            s.cal_header(ui, &title, "");
            ui.min_rect().height()
        });
        let lunar_span = match (crate::lunar::lunar(first), crate::lunar::lunar(next - Duration::days(1))) {
            (Some(a), Some(b)) if a.month != b.month => format!("農曆 {} ～ {}", a.month, b.month),
            (Some(a), _) => format!("農曆 {}", a.month),
            _ => String::new(),
        };
        self.in_page(ui, rc, "fm_rhead", |s, ui| {
            s.page_header(ui, &format!("{}月", first.month()), &lunar_span);
        });
        let top = lc.top() + head_h + 2.0;
        let body_l = Rect::from_min_max(pos2(lc.left(), top), lc.max);
        let body_r = Rect::from_min_max(pos2(rc.left(), top), rc.max);
        let start = first - Duration::days(first.weekday().num_days_from_sunday() as i64);
        let weeks = ((next - start).num_days() + 6) / 7;
        let head = 22.0;
        let rh = (body_l.height() - head) / weeks as f32;
        let cw_l = body_l.width() / 4.0;
        let cw_r = body_r.width() / 4.0;
        let p = ui.painter().clone();
        for (i, n) in ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"].iter().enumerate() {
            let (page, col, cw) = if i < 4 { (body_l, i, cw_l) } else { (body_r, i - 4, cw_r) };
            let c = if i == 0 || i == 6 { RED_INK } else { INK };
            p.text(pos2(page.left() + (col as f32 + 0.5) * cw, page.top() + head / 2.0), Align2::CENTER_CENTER, *n, self.hand(15.0), c);
        }
        for page in [body_l, body_r] {
            p.line_segment([pos2(page.left(), page.top() + head), pos2(page.right(), page.top() + head)], Stroke::new(1.2, INK.gamma_multiply(0.5)));
        }
        let mut action: Option<(NaiveDate, u8)> = None; // 0 select, 1 new, 2 more
        let mut open: Option<Event> = None;
        for k in 0..weeks * 7 {
            let d = start + Duration::days(k);
            let (row, wd) = ((k / 7) as f32, (k % 7) as usize);
            let (page, col, cw) = if wd < 4 { (body_l, wd, cw_l) } else { (body_r, wd - 4, cw_r) };
            let r = Rect::from_min_size(pos2(page.left() + col as f32 * cw, page.top() + head + row * rh), vec2(cw, rh));
            self.full_month_cell(ui, r, d, d.month() == first.month(), &mut action, &mut open);
        }
        // 備忘欄：本月的節日、節氣與紀念日。
        let memo = Rect::from_min_size(pos2(body_r.left() + 3.0 * cw_r, body_r.top() + head), vec2(cw_r, rh * weeks as f32));
        p.text(pos2(memo.center().x, body_r.top() + head / 2.0), Align2::CENTER_CENTER, "備忘", self.hand(15.0), INK);
        p.line_segment([memo.left_top(), memo.left_bottom()], Stroke::new(1.0, INK.gamma_multiply(0.35)));
        ruled(&p, memo.shrink2(vec2(6.0, 0.0)), memo.top() + 20.0, 20.0);
        let mut items: Vec<(NaiveDate, String, Color32)> = vec![];
        let mut d = first;
        while d < next {
            if let Some(f) = crate::lunar::lunar(d).and_then(|l| l.festival) {
                items.push((d, f.to_string(), RED_INK.gamma_multiply(0.85)));
            }
            for a in self.data.anniversaries.iter().filter(|a| a.falls_on(d)) {
                items.push((d, format!("🎂 {}", a.title), anniv_color(a)));
            }
            d += Duration::days(1);
        }
        let inner = memo.shrink2(vec2(8.0, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(pos2(inner.left(), memo.top() + 4.0), inner.max)).id_salt("fm_memo"), |ui| {
            ui.set_clip_rect(memo);
            ui.spacing_mut().item_spacing.y = 4.0;
            for (d, text, c) in items {
                let resp = ink_link(ui, RichText::new(format!("{}/{} {text}", d.month(), d.day())).color(c).size(12.0));
                if resp.clicked() {
                    action = Some((d, 0));
                }
            }
        });
        if let Some(e) = open {
            self.open_event(e);
        }
        if let Some((d, what)) = action {
            self.selected = d;
            match what {
                1 => self.event_form = Some(EventForm::new(d)),
                2 => {
                    self.cal_view = CalView::Month;
                    self.start_turn(ui.ctx(), false);
                }
                _ => {}
            }
        }
    }

    fn full_month_cell(&mut self, ui: &mut Ui, r: Rect, d: NaiveDate, in_month: bool, action: &mut Option<(NaiveDate, u8)>, open: &mut Option<Event>) {
        let p = ui.painter().clone();
        let resp = ui.interact(r, ui.make_persistent_id(("fmcell", d)), Sense::click());
        if d == self.selected {
            p.rect_filled(r.shrink(1.0), 2.0, HIGHLIGHT.gamma_multiply(0.4));
        } else if resp.hovered() {
            p.rect_filled(r.shrink(1.0), 2.0, HIGHLIGHT.gamma_multiply(0.15));
        }
        p.rect_stroke(r, 0.0, Stroke::new(0.6, RULE), egui::StrokeKind::Inside);
        let weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let c = if !in_month { FAINT.gamma_multiply(0.5) } else if weekend { RED_INK } else { INK };
        let nr = p.text(r.left_top() + vec2(4.0, 1.0), Align2::LEFT_TOP, d.day().to_string(), self.hand(20.0), c);
        if d == today() {
            p.circle_stroke(nr.center(), nr.height() * 0.62, Stroke::new(1.3, RED_INK.gamma_multiply(0.8)));
        }
        if let Some(l) = crate::lunar::lunar(d) {
            let lc = if in_month { lunar_color(&l) } else { FAINT.gamma_multiply(0.5) };
            p.text(pos2(r.right() - 4.0, nr.center().y), Align2::RIGHT_CENTER, l.short(), FontId::proportional(11.0), lc);
        }
        if !in_month {
            if resp.clicked() {
                *action = Some((d, 0));
            }
            return;
        }
        let content = Rect::from_min_max(pos2(r.left() + 4.0, nr.bottom() + 1.0), pos2(r.right() - 2.0, r.bottom() - 1.0));
        let k = self.data.text.calendar.k();
        let line_h = 16.0 * k;
        let max_lines = (content.height() / line_h).floor().max(0.0) as usize;
        let annivs: Vec<(String, Color32)> = self.data.anniversaries.iter().filter(|a| a.falls_on(d)).map(|a| (a.title.clone(), anniv_color(a))).collect();
        let events: Vec<Event> = self.data.events_on(d).into_iter().cloned().collect();
        let total = annivs.len() + events.len();
        ui.scope_builder(UiBuilder::new().max_rect(content).id_salt(("fmc", d)), |ui| {
            ui.set_clip_rect(content.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing.y = 1.0;
            let mut used = 0;
            let fits = |used: usize| used + 1 < max_lines || total <= max_lines;
            for (a, ac) in &annivs {
                if !fits(used) {
                    break;
                }
                ui.add(egui::Label::new(RichText::new(format!("🎂 {a}")).color(*ac).size(11.5)).truncate());
                used += 1;
            }
            for e in &events {
                if !fits(used) {
                    break;
                }
                let resp = ui.add(egui::Label::new(self.event_line(e).size(11.5 * k)).truncate().sense(Sense::click()));
                if resp.clicked() {
                    *open = Some(e.clone());
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&e.title);
                used += 1;
            }
            if used < total && ink_link(ui, RichText::new(format!("…還有 {} 筆", total - used)).color(FAINT).size(11.0)).clicked() {
                *action = Some((d, 2));
            }
        });
        if resp.double_clicked() {
            *action = Some((d, 1));
        } else if resp.clicked() {
            *action = Some((d, 0));
        }
        resp.on_hover_text("按兩下新增行程");
    }

    fn month_grid(&mut self, ui: &mut Ui, rect: Rect, first: NaiveDate) {
        let p = ui.painter().clone();
        let offset = first.weekday().num_days_from_sunday() as i64;
        let start = first - Duration::days(offset);
        let head_h = 22.0;
        let cw = rect.width() / 7.0;
        let ch = (rect.height() - head_h) / 6.0;
        for (i, n) in ["日", "一", "二", "三", "四", "五", "六"].iter().enumerate() {
            let c = if i == 0 || i == 6 { RED_INK } else { INK };
            p.text(pos2(rect.left() + (i as f32 + 0.5) * cw, rect.top() + head_h / 2.0), Align2::CENTER_CENTER, *n, self.hand(15.0), c);
        }
        let t = today();
        let mut clicked = None;
        for k in 0..42i64 {
            let d = start + Duration::days(k);
            let (row, col) = ((k / 7) as f32, (k % 7) as f32);
            let r = Rect::from_min_size(pos2(rect.left() + col * cw, rect.top() + head_h + row * ch), vec2(cw, ch));
            let resp = ui.interact(r, ui.make_persistent_id(("mcell", d)), Sense::click());
            if d == self.selected {
                p.rect_filled(r.shrink(1.0), 2.0, HIGHLIGHT.gamma_multiply(0.55));
            } else if resp.hovered() {
                p.rect_filled(r.shrink(1.0), 2.0, HIGHLIGHT.gamma_multiply(0.2));
            }
            p.rect_stroke(r, 0.0, Stroke::new(0.6, RULE), egui::StrokeKind::Inside);
            let in_month = d.month() == first.month();
            let c = if !in_month { FAINT.gamma_multiply(0.6) } else if col == 0.0 || col == 6.0 { RED_INK } else { INK };
            let nr = p.text(r.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, d.day().to_string(), self.hand(17.0), c);
            if d == t {
                p.circle_stroke(nr.center(), nr.height() * 0.65, Stroke::new(1.3, RED_INK.gamma_multiply(0.8)));
            }
            if let Some(l) = crate::lunar::lunar(d) {
                let c = if in_month { lunar_color(&l) } else { FAINT.gamma_multiply(0.5) };
                p.text(pos2(r.right() - 3.0, nr.center().y), Align2::RIGHT_CENTER, l.short(), FontId::proportional(10.0), c);
            }
            let evs = self.data.events_on(d);
            let annivs = self.data.anniversaries.iter().filter(|a| a.falls_on(d)).count();
            let k = self.data.text.calendar.k();
            let lines = ((ch - 24.0) / (14.0 * k)).floor().max(0.0) as usize;
            let mut y = r.top() + 22.0;
            let mut shown = 0;
            for _ in 0..annivs.min(lines) {
                p.text(pos2(r.left() + 4.0, y), Align2::LEFT_TOP, "🎂", FontId::proportional(10.0 * k), RED_INK);
                y += 14.0 * k;
                shown += 1;
            }
            for e in evs.iter() {
                if shown >= lines {
                    break;
                }
                let c = self.cal_color(e);
                let g = p.layout_no_wrap(format!("{}{}", if e.important { "★" } else { "" }, e.title), FontId::proportional(11.0 * k), c);
                let clip = Rect::from_min_max(pos2(r.left() + 3.0, y), pos2(r.right() - 2.0, y + 14.0 * k));
                p.with_clip_rect(clip).galley(pos2(r.left() + 4.0, y), g, INK);
                y += 14.0 * k;
                shown += 1;
            }
            if evs.len() + annivs > shown && lines > 0 {
                p.text(r.right_bottom() + vec2(-3.0, -2.0), Align2::RIGHT_BOTTOM, format!("共{}", evs.len() + annivs), FontId::proportional(9.0), FAINT);
            }
            if resp.double_clicked() {
                clicked = Some((d, true));
            } else if resp.clicked() {
                clicked = Some((d, false));
            }
        }
        if let Some((d, dbl)) = clicked {
            self.selected = d;
            self.month = d.with_day(1).unwrap();
            if dbl {
                self.event_form = Some(EventForm::new(d));
            }
        }
    }

    fn day_schedule(&mut self, ui: &mut Ui, rc: Rect) {
        let d = self.selected;
        let mut open: Option<Event> = None;
        let mut new = false;
        self.in_page(ui, rc, "sched", |s, ui| {
            ui.horizontal(|ui| {
                ui.label(s.htext(format!("{}月{}日", d.month(), d.day()), 24.0));
                ui.label(RichText::new(weekday_zh(d.weekday())).color(if matches!(d.weekday(), Weekday::Sat | Weekday::Sun) { RED_INK } else { FAINT }));
                if let Some(l) = crate::lunar::lunar(d) {
                    ui.label(RichText::new(l.full()).color(lunar_color(&l)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("＋ 新增行程").clicked() {
                        new = true;
                    }
                });
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, INK.gamma_multiply(0.7)));
            ui.add_space(6.0);
            let events: Vec<Event> = s.data.events_on(d).into_iter().cloned().collect();
            for a in s.data.anniversaries.iter().filter(|a| a.falls_on(d)) {
                ui.label(RichText::new(format!("🎂 {}", a.title)).color(anniv_color(a)));
            }
            for e in events.iter().filter(|e| e.start.is_none()) {
                let c = s.cal_color(e);
                if ink_link(ui, RichText::new(format!("整天　{}{}", if e.important { "★" } else { "" }, e.title)).color(c).size(BODY * s.data.text.calendar.k())).clicked() {
                    open = Some(e.clone());
                }
            }
            ui.add_space(4.0);
            // Hour lines 07–21; earlier/later events go to the first/last row.
            let area = ui.available_rect_before_wrap();
            let rows = 15;
            let rh = (area.height() / rows as f32).max(18.0);
            let p = ui.painter().clone();
            for i in 0..rows {
                let y = area.top() + i as f32 * rh;
                p.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(1.0, RULE));
                p.text(pos2(area.left() + 2.0, y + 2.0), Align2::LEFT_TOP, format!("{:02}", 7 + i), s.hand(14.0), FAINT);
                let row_events: Vec<&Event> = events
                    .iter()
                    .filter(|e| e.start.map(|t| (t.hour() as i32).clamp(7, 21) - 7 == i as i32).unwrap_or(false))
                    .collect();
                if row_events.is_empty() {
                    continue;
                }
                let rr = Rect::from_min_max(pos2(area.left() + 30.0, y + 1.0), pos2(area.right(), y + rh));
                ui.scope_builder(UiBuilder::new().max_rect(rr).id_salt(("hr", i)).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)), |ui| {
                    ui.set_clip_rect(rr);
                    for e in row_events {
                        if ink_link(ui, s.event_line(e)).on_hover_text(&e.title).clicked() {
                            open = Some(e.clone());
                        }
                        ui.add_space(8.0);
                    }
                });
            }
            p.line_segment([pos2(area.left() + 26.0, area.top()), pos2(area.left() + 26.0, area.top() + rh * rows as f32)], Stroke::new(1.0, MARGIN));
        });
        if let Some(e) = open {
            self.open_event(e);
        }
        if new {
            self.event_form = Some(EventForm::new(d));
        }
    }

    // ------------------------------------------------------------ to do

    fn todo_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let todo_style = self.data.text.todo;
        let ctx = ui.ctx().clone();
        let t = today();
        let mut changed = false;
        self.in_page(ui, lc, "todo_l", |s, ui| {
            let open_n = s.data.todos.iter().filter(|x| x.done.is_none()).count();
            s.page_header(ui, "待辦事項", &format!("{open_n} 項未完成"));
            ui.horizontal(|ui| {
                ui.label(ink("＋"));
                let r = ui.add(plain_edit(&mut s.new_todo).hint_text("寫下新的待辦事項，按 Enter").desired_width(ui.available_width() - 50.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button("加入").clicked() || enter) && !s.new_todo.trim().is_empty() {
                    let id = s.data.new_id();
                    s.data.todos.push(Todo { id, title: s.new_todo.trim().into(), due: None, priority: 0, done: None, notes: String::new(), category: String::new(), color: None });
                    s.new_todo.clear();
                    changed = true;
                    r.request_focus();
                }
            });
            let area = ui.available_rect_before_wrap();
            ruled(ui.painter(), area, area.top() + 26.0, 26.0);
            ui.painter().line_segment([pos2(area.left() + 26.0, area.top()), pos2(area.left() + 26.0, area.bottom())], Stroke::new(1.0, MARGIN));
            let mut order: Vec<usize> = (0..s.data.todos.len()).filter(|&i| s.data.todos[i].done.is_none()).collect();
            order.sort_by_key(|&i| {
                let x = &s.data.todos[i];
                (x.due.unwrap_or(NaiveDate::MAX), if x.priority == 0 { 9 } else { x.priority }, x.id)
            });
            egui::ScrollArea::vertical().id_salt("todo_scroll").show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for i in order {
                    let editing = s.editing_todo == Some(s.data.todos[i].id);
                    let x = &mut s.data.todos[i];
                    ui.allocate_ui(vec2(ui.available_width(), 22.0), |ui| {
                        ui.horizontal(|ui| {
                            let mut done = false;
                            if ui.checkbox(&mut done, "").changed() && done {
                                x.done = Some(t);
                                changed = true;
                            }
                            let mark = match x.priority {
                                1 => RichText::new("！").color(RED_INK).strong(),
                                2 => RichText::new("・").color(Color32::from_rgb(0xc0, 0x80, 0x10)),
                                _ => RichText::new("　"),
                            };
                            ui.label(mark);
                            let mut title = styled(ink(&x.title), &todo_style, BODY);
                            if let Some(c) = rgb(x.color) {
                                title = title.color(c);
                            }
                            if editing {
                                title = title.background_color(HIGHLIGHT);
                            }
                            if ink_link(ui, title).clicked() {
                                s.editing_todo = if editing { None } else { Some(x.id) };
                            }
                            if let Some(due) = x.due {
                                let txt = RichText::new(due.format("%m/%d").to_string()).size(12.0);
                                ui.label(if due < t { txt.color(RED_INK) } else { txt.color(FAINT) });
                            }
                        });
                    });
                }
            });
        });
        let mut delete = None;
        self.in_page(ui, rc, "todo_r", |s, ui| {
            if let Some(idx) = s.editing_todo.and_then(|id| s.data.todos.iter().position(|x| x.id == id)) {
                s.page_header(ui, "內容", "");
                let x = &mut s.data.todos[idx];
                egui::Grid::new("todo_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label(RichText::new("事項").color(FAINT));
                    changed |= ui.add(egui::TextEdit::singleline(&mut x.title).desired_width(300.0)).changed();
                    ui.end_row();
                    ui.label(RichText::new("到期日").color(FAINT));
                    let mut sd = x.due.map(|d| d.to_string()).unwrap_or_default();
                    if ui.add(egui::TextEdit::singleline(&mut sd).desired_width(110.0).hint_text("YYYY-MM-DD")).changed() {
                        if sd.trim().is_empty() {
                            x.due = None;
                            changed = true;
                        } else if let Some(d) = parse_date(&sd) {
                            x.due = Some(d);
                            changed = true;
                        }
                    }
                    ui.end_row();
                    ui.label(RichText::new("優先").color(FAINT));
                    ui.horizontal(|ui| {
                        for (v, n) in [(1u8, "高"), (2, "中"), (3, "低"), (0, "無")] {
                            changed |= ui.selectable_value(&mut x.priority, v, n).changed();
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new("分類").color(FAINT));
                    changed |= ui.add(egui::TextEdit::singleline(&mut x.category).desired_width(200.0)).changed();
                    ui.end_row();
                    ui.label(RichText::new("備註").color(FAINT));
                    changed |= ui.add(egui::TextEdit::multiline(&mut x.notes).desired_width(300.0).desired_rows(3)).changed();
                    ui.end_row();
                    ui.label(RichText::new("顏色").color(FAINT));
                    changed |= crate::app::color_choice(ui, &mut x.color);
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    if ui.button("完成").clicked() {
                        x.done = Some(t);
                        changed = true;
                        s.editing_todo = None;
                    }
                    if ui.button("關閉").clicked() {
                        s.editing_todo = None;
                    }
                    if ui.button(RichText::new("刪除").color(RED_INK)).clicked() {
                        delete = Some((x.id, x.title.clone()));
                    }
                });
                ui.add_space(14.0);
            }
            let mut done: Vec<usize> = (0..s.data.todos.len()).filter(|&i| s.data.todos[i].done.is_some()).collect();
            done.sort_by_key(|&i| std::cmp::Reverse((s.data.todos[i].done, s.data.todos[i].id)));
            s.page_header(ui, "已完成", &format!("{} 項", done.len()));
            if !done.is_empty() {
                ui.horizontal(|ui| {
                    if s.clear_done_confirm {
                        ui.label(RichText::new(format!("確定要刪除全部 {} 項已完成的事項？", done.len())).color(RED_INK));
                        if ui.button(RichText::new("刪除").color(RED_INK)).clicked() {
                            s.data.todos.retain(|x| x.done.is_none());
                            s.clear_done_confirm = false;
                            changed = true;
                        }
                        if ui.button("取消").clicked() {
                            s.clear_done_confirm = false;
                        }
                    } else if ui.small_button("🗑 刪除全部已完成…").clicked() {
                        s.clear_done_confirm = true;
                    }
                });
                ui.add_space(4.0);
            }
            egui::ScrollArea::vertical().id_salt("done_scroll").show(ui, |ui| {
                for i in done {
                    let Some(x) = s.data.todos.get_mut(i) else { continue };
                    if x.done.is_none() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        let mut d = true;
                        if ui.checkbox(&mut d, "").on_hover_text("取消勾選＝改回未完成").changed() && !d {
                            x.done = None;
                            changed = true;
                        }
                        let mut t = RichText::new(&x.title).strikethrough().color(FAINT).size(BODY * todo_style.k());
                        if let Some(c) = rgb(x.color) {
                            t = t.color(c.gamma_multiply(0.6));
                        }
                        ui.label(t);
                        if let Some(dd) = x.done {
                            ui.label(RichText::new(dd.format("%m/%d").to_string()).size(11.0).color(FAINT));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(RichText::new("刪除").color(RED_INK)).on_hover_text("刪除這一項").clicked() {
                                delete = Some((x.id, x.title.clone()));
                            }
                        });
                    });
                }
            });
        });
        if changed {
            self.touch(&ctx);
        }
        if let Some((id, title)) = delete {
            self.confirm_delete = Some((Tab::Todo, id, title));
        }
    }

    // ------------------------------------------------------------ contacts

    fn sorted_contacts(&self) -> Vec<(u64, String)> {
        let mut v: Vec<(u64, String)> = self.data.contacts.iter().map(|c| (c.id, c.display_name())).collect();
        v.sort_by(|a, b| a.1.cmp(&b.1));
        v
    }

    fn contact_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let card_k = self.data.text.contacts.k();
        let card_color = style_color(&self.data.text.contacts, INK);
        let ctx = ui.ctx().clone();
        let mut changed = false;
        self.in_page(ui, lc, "con_l", |s, ui| {
            s.page_header(ui, "通訊錄", &format!("{} 位", s.data.contacts.len()));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut s.contact_filter).hint_text("搜尋姓名、電話…").desired_width(ui.available_width() - 70.0));
                if ui.button("＋ 新增").clicked() {
                    let id = s.data.new_id();
                    s.data.contacts.push(Contact { id, last_name: "新聯絡人".into(), ..Default::default() });
                    s.selected_contact = Some(id);
                    changed = true;
                }
            });
            ui.add_space(4.0);
            let area = ui.available_rect_before_wrap();
            ruled(ui.painter(), area, area.top() + 24.0, 24.0);
            let list: Vec<(u64, String, String, Option<[u8; 3]>)> = {
                let mut l: Vec<&Contact> = s.data.contacts.iter().filter(|c| c.matches(&s.contact_filter)).collect();
                l.sort_by_key(|c| c.display_name());
                l.into_iter().map(|c| (c.id, c.display_name(), if c.phone.is_empty() { c.mobile.clone() } else { c.phone.clone() }, c.color)).collect()
            };
            egui::ScrollArea::vertical().id_salt("con_scroll").show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if list.is_empty() {
                    ui.label(RichText::new("（還沒有聯絡人）").color(FAINT));
                }
                for (id, name, phone, color) in list {
                    ui.horizontal(|ui| {
                        let mut t = styled(ink(name), &s.data.text.contacts, BODY);
                        if let Some(c) = rgb(color) {
                            t = t.color(c);
                        }
                        if s.selected_contact == Some(id) {
                            t = t.background_color(HIGHLIGHT);
                        }
                        if ink_link(ui, t).clicked() {
                            s.selected_contact = Some(id);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(phone).color(FAINT).size(12.0));
                        });
                    });
                }
            });
        });
        let mut delete = None;
        self.in_page(ui, rc, "con_r", |s, ui| {
            let Some(c) = s.selected_contact.and_then(|id| s.data.contacts.iter_mut().find(|c| c.id == id)) else {
                s.page_header(ui, "", "");
                ui.label(RichText::new("在左頁選一位聯絡人").color(FAINT));
                return;
            };
            let name = c.display_name();
            ui.horizontal(|ui| {
                ui.label(RichText::new(&name).family(s.hand.clone()).size(26.0).color(INK));
                if !c.company.is_empty() {
                    ui.label(RichText::new(&c.company).color(FAINT));
                }
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, INK.gamma_multiply(0.7)));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt("con_form").show(ui, |ui| {
                let w = ui.available_width() - 90.0;
                let card_color = rgb(c.color).unwrap_or(card_color);
                egui::Grid::new("card").num_columns(2).spacing([10.0, 7.0]).show(ui, |ui| {
                    let mut row = |ui: &mut Ui, label: &str, v: &mut String, multi: bool| {
                        ui.label(RichText::new(label).color(FAINT).size(12.5));
                        let te = if multi { egui::TextEdit::multiline(v).desired_rows(2) } else { egui::TextEdit::singleline(v) };
                        let r = ui.add(te.frame(egui::Frame::NONE).text_color(card_color).font(FontId::proportional(BODY * card_k)).desired_width(w));
                        ui.painter().line_segment([r.rect.left_bottom() + vec2(0.0, 2.0), r.rect.right_bottom() + vec2(0.0, 2.0)], Stroke::new(1.0, RULE));
                        changed |= r.changed();
                        ui.end_row();
                    };
                    row(ui, "姓", &mut c.last_name, false);
                    row(ui, "名", &mut c.first_name, false);
                    row(ui, "稱謂", &mut c.title, false);
                    row(ui, "公司", &mut c.company, false);
                    row(ui, "職稱", &mut c.position, false);
                    row(ui, "電話", &mut c.phone, false);
                    row(ui, "手機", &mut c.mobile, false);
                    row(ui, "傳真", &mut c.fax, false);
                    row(ui, "Email", &mut c.email, false);
                    row(ui, "地址", &mut c.address, true);
                    row(ui, "住家電話", &mut c.home_phone, false);
                    row(ui, "住家 Email", &mut c.home_email, false);
                    row(ui, "住家地址", &mut c.home_address, true);
                    row(ui, "分類", &mut c.category, false);
                    row(ui, "備註", &mut c.notes, true);
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("顏色").color(FAINT).size(12.5));
                    changed |= crate::app::color_choice(ui, &mut c.color);
                });
                ui.add_space(10.0);
                if ui.button(RichText::new("刪除這張名片").color(RED_INK)).clicked() {
                    delete = Some((c.id, name.clone()));
                }
            });
        });
        if changed {
            self.touch(&ctx);
        }
        if let Some((id, n)) = delete {
            self.confirm_delete = Some((Tab::Contacts, id, n));
        }
    }

    // ------------------------------------------------------------ notepad

    fn note_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let note_style = self.data.text.notes;
        let ctx = ui.ctx().clone();
        let mut changed = false;
        if self.selected_note.is_none() {
            self.selected_note = self.data.notes.first().map(|n| n.id);
        }
        self.in_page(ui, lc, "note_l", |s, ui| {
            s.page_header(ui, "目錄", &format!("{} 頁", s.data.notes.len()));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut s.note_filter).hint_text("搜尋記事").desired_width(ui.available_width() - 70.0));
                if ui.button("＋ 新頁").clicked() {
                    let id = s.data.new_id();
                    let t = now();
                    s.data.notes.push(Note { id, title: "新頁面".into(), text: String::new(), created: t, modified: t, attachments: vec![], color: None });
                    s.selected_note = Some(id);
                    changed = true;
                }
            });
            ui.add_space(4.0);
            let area = ui.available_rect_before_wrap();
            ruled(ui.painter(), area, area.top() + 24.0, 24.0);
            let mut pick = None;
            egui::ScrollArea::vertical().id_salt("toc").show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (i, n) in s.data.notes.iter().enumerate() {
                    if !(contains_ci(&n.title, &s.note_filter) || contains_ci(&n.text, &s.note_filter)) {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:>2}", i + 1)).color(FAINT).monospace());
                        let mut t = styled(ink(&n.title), &s.data.text.notes, BODY);
                        if let Some(c) = rgb(n.color) {
                            t = t.color(c);
                        }
                        if s.selected_note == Some(n.id) {
                            t = t.background_color(HIGHLIGHT);
                        }
                        if ink_link(ui, t).clicked() {
                            pick = Some((i, n.id));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(n.created.format("%Y/%m/%d").to_string()).color(FAINT).size(11.5));
                        });
                    });
                }
            });
            if let Some((i, id)) = pick {
                let cur = s.selected_note.and_then(|x| s.data.notes.iter().position(|n| n.id == x)).unwrap_or(0);
                if Some(id) != s.selected_note {
                    s.selected_note = Some(id);
                    s.start_turn(ui.ctx(), i >= cur);
                }
            }
        });
        let mut delete = None;
        let mut move_by = 0i32;
        let mut open_file = None;
        self.in_page(ui, rc, "note_r", |s, ui| {
            let Some(idx) = s.selected_note.and_then(|id| s.data.notes.iter().position(|n| n.id == id)) else {
                s.page_header(ui, "", "");
                ui.label(RichText::new("按「新頁」開始寫").color(FAINT));
                return;
            };
            let hand = s.hand.clone();
            let total = s.data.notes.len();
            let n = &mut s.data.notes[idx];
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut n.title)
                        .frame(egui::Frame::NONE)
                        .font(FontId::new(24.0, hand.clone()))
                        .text_color(INK)
                        .desired_width(ui.available_width() - 110.0),
                );
                changed |= r.changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(RichText::new("刪除").color(RED_INK)).clicked() {
                        delete = Some((n.id, n.title.clone()));
                    }
                    if ui.small_button("↓").on_hover_text("往後移").clicked() {
                        move_by = 1;
                    }
                    if ui.small_button("↑").on_hover_text("往前移").clicked() {
                        move_by = -1;
                    }
                });
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, INK.gamma_multiply(0.7)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("第 {} / {} 頁　建立 {}　修改 {}", idx + 1, total, n.created.format("%Y-%m-%d"), n.modified.format("%Y-%m-%d %H:%M"))).color(FAINT).size(11.5));
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("這頁的字色").color(FAINT).size(11.5));
                changed |= crate::app::color_choice(ui, &mut n.color);
            });
            if !n.attachments.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("📎").color(FAINT));
                    for a in &n.attachments {
                        let name = a.rsplit('/').next().unwrap_or(a);
                        if ui.link(name).on_hover_text("用預設程式開啟").clicked() {
                            open_file = Some(s.store.attachments.join(a));
                        }
                    }
                });
            }
            ui.add_space(4.0);
            let font = FontId::proportional(15.0 * note_style.k());
            let row_h = ui.ctx().fonts_mut(|f| f.row_height(&font));
            egui::ScrollArea::vertical().id_salt(("note_body", n.id)).show(ui, |ui| {
                let avail = ui.available_size();
                let bg = ui.painter().add(egui::Shape::Noop);
                let out = egui::TextEdit::multiline(&mut n.text)
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .font(font.clone())
                    .text_color(rgb(n.color).unwrap_or(style_color(&note_style, INK)))
                    .lock_focus(true)
                    .desired_width(avail.x)
                    .min_size(vec2(avail.x, avail.y.max(200.0)))
                    .show(ui);
                // Ruled lines under every text row, continuing to the page bottom.
                let rr = out.response.rect;
                let mut lines = vec![];
                let mut y = rr.top();
                for row in &out.galley.rows {
                    y = out.galley_pos.y + row.max_y();
                    lines.push(egui::Shape::line_segment([pos2(rr.left(), y + 1.0), pos2(rr.right(), y + 1.0)], Stroke::new(1.0, RULE)));
                }
                y += row_h;
                while y < rr.bottom() {
                    lines.push(egui::Shape::line_segment([pos2(rr.left(), y + 1.0), pos2(rr.right(), y + 1.0)], Stroke::new(1.0, RULE)));
                    y += row_h;
                }
                ui.painter().set(bg, egui::Shape::Vec(lines));
                let resp = out.response;
                if resp.changed() {
                    n.modified = now();
                    changed = true;
                }
            });
        });
        if let Some(pth) = open_file {
            open_path(&pth);
        }
        if move_by != 0 {
            if let Some(i) = self.selected_note.and_then(|id| self.data.notes.iter().position(|n| n.id == id)) {
                let j = i as i32 + move_by;
                if j >= 0 && (j as usize) < self.data.notes.len() {
                    self.data.notes.swap(i, j as usize);
                    changed = true;
                }
            }
        }
        if changed {
            self.touch(&ctx);
        }
        if let Some((id, t)) = delete {
            self.confirm_delete = Some((Tab::Notepad, id, t));
        }
    }

    // ------------------------------------------------------------ anniversaries

    fn anniv_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let year = self.selected.year();
        let mut edit: Option<Anniversary> = None;
        let mut add = false;
        for (half, rect) in [(0u32, lc), (1u32, rc)] {
            self.in_page(ui, rect, if half == 0 { "an_l" } else { "an_r" }, |s, ui| {
                ui.horizontal(|ui| {
                    ui.label(s.htext(if half == 0 { "紀念日" } else { "　" }, 24.0));
                    ui.label(RichText::new(if half == 0 { format!("{year}年 1–6月") } else { format!("{year}年 7–12月") }).color(FAINT));
                    if half == 1 {
                        let t = today();
                        let next = s.data.anniversaries.iter().filter_map(|a| a.next_on_or_after(t).map(|d| (d, a.title.clone()))).min();
                        if let Some((d, title)) = next {
                            let n = (d - t).num_days();
                            let when = if n == 0 { "今天".to_string() } else { format!("{n} 天後") };
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(format!("下一個：{title}（{when}）")).color(RED_INK));
                            });
                        }
                    }
                    if half == 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("＋ 新增紀念日").clicked() {
                                add = true;
                            }
                        });
                    }
                });
                let r = ui.available_rect_before_wrap();
                ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.5, INK.gamma_multiply(0.7)));
                ui.add_space(6.0);
                let area = ui.available_rect_before_wrap();
                let block_h = (area.height() / 6.0).floor();
                let p = ui.painter().clone();
                for (i, m) in (1 + half * 6..=6 + half * 6).enumerate() {
                    let rect = Rect::from_min_size(pos2(area.left(), area.top() + i as f32 * block_h), vec2(area.width(), block_h));
                    p.text(rect.left_top() + vec2(0.0, 2.0), Align2::LEFT_TOP, format!("{m}月"), s.hand(19.0), INK);
                    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(0.8, RULE));
                    let mut list: Vec<&Anniversary> = s.data.anniversaries.iter().filter(|a| a.month == m).collect();
                    list.sort_by_key(|a| (a.day, a.id));
                    let inner = Rect::from_min_max(rect.min + vec2(52.0, 4.0), rect.max - vec2(0.0, 2.0));
                    ui.scope_builder(UiBuilder::new().max_rect(inner).id_salt(("am", m)), |ui| {
                        ui.set_clip_rect(inner);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for a in list {
                            let yrs = a.year.filter(|_| a.yearly).map(|y| year - y).filter(|n| *n > 0);
                            let txt = match yrs {
                                Some(n) => format!("{}日　{}（{} 週年）", a.day, a.title, n),
                                None => format!("{}日　{}", a.day, a.title),
                            };
                            let mut t = styled(ink(txt), &s.data.text.anniv, BODY);
                            if let Some(c) = rgb(a.color) {
                                t = t.color(c);
                            }
                            if ink_link(ui, t).clicked() {
                                edit = Some(a.clone());
                            }
                        }
                    });
                }
            });
        }
        if add {
            self.anniv_form = Some(AnnivForm { id: None, title: String::new(), date: today().to_string(), yearly: true, color: None, error: String::new() });
        }
        if let Some(a) = edit {
            let y = a.year.unwrap_or(year);
            self.anniv_form = Some(AnnivForm {
                id: Some(a.id),
                title: a.title.clone(),
                date: NaiveDate::from_ymd_opt(y, a.month, a.day).map(|d| d.to_string()).unwrap_or_default(),
                yearly: a.yearly,
                color: a.color,
                error: String::new(),
            });
        }
    }

    // ------------------------------------------------------------ search

    fn search_pages(&mut self, ui: &mut Ui, lc: Rect, rc: Rect) {
        let q = self.search.trim().to_string();
        let mut go: Option<(Tab, u64, Option<NaiveDate>)> = None;
        self.in_page(ui, lc, "s_l", |s, ui| {
            s.page_header(ui, "搜尋", &format!("「{q}」"));
            egui::ScrollArea::vertical().id_salt("s_scroll").show(ui, |ui| {
                let mut any = false;
                let mut evs: Vec<&Event> = s.data.events.iter().filter(|e| contains_ci(&e.title, &q) || contains_ci(&e.notes, &q) || contains_ci(&e.category, &q)).collect();
                evs.sort_by_key(|e| std::cmp::Reverse((e.date, e.start)));
                let sections: [(&str, Vec<(Tab, u64, Option<NaiveDate>, String)>); 5] = [
                    ("日曆", evs.iter().take(300).map(|e| (Tab::Calendar, e.id, Some(e.date), format!("{}　{}", e.date, e.title))).collect()),
                    ("待辦事項", s.data.todos.iter().filter(|t| contains_ci(&t.title, &q) || contains_ci(&t.notes, &q)).map(|t| (Tab::Todo, t.id, None, t.title.clone())).collect()),
                    ("通訊錄", s.data.contacts.iter().filter(|c| c.matches(&q)).map(|c| (Tab::Contacts, c.id, None, c.display_name())).collect()),
                    ("記事本", s.data.notes.iter().filter(|n| contains_ci(&n.title, &q) || contains_ci(&n.text, &q)).map(|n| (Tab::Notepad, n.id, None, n.title.clone())).collect()),
                    ("紀念日", s.data.anniversaries.iter().filter(|a| contains_ci(&a.title, &q)).map(|a| (Tab::Anniversary, a.id, None, a.title.clone())).collect()),
                ];
                for (name, items) in sections {
                    if items.is_empty() {
                        continue;
                    }
                    any = true;
                    ui.add_space(4.0);
                    ui.label(s.htext(format!("{name}（{}）", items.len()), 17.0));
                    for (tab, id, d, label) in items {
                        if ink_link(ui, RichText::new(label).color(BLUE_INK)).clicked() {
                            go = Some((tab, id, d));
                        }
                    }
                }
                if !any {
                    ui.label(RichText::new("找不到符合的資料").color(FAINT));
                }
            });
        });
        self.in_page(ui, rc, "s_r", |s, ui| {
            s.page_header(ui, "", "");
            ui.label(RichText::new("點左頁的結果，就會翻到那一頁。").color(FAINT));
        });
        if let Some((tab, id, date)) = go {
            self.search.clear();
            self.tab = tab;
            match tab {
                Tab::Calendar => {
                    let d = date.unwrap();
                    self.selected = d;
                    self.month = d.with_day(1).unwrap();
                }
                Tab::Todo => self.editing_todo = Some(id),
                Tab::Contacts => self.selected_contact = Some(id),
                Tab::Notepad => self.selected_note = Some(id),
                Tab::Anniversary => {}
            }
            self.start_turn(ui.ctx(), true);
        }
    }
}
