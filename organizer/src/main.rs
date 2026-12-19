//! 個人管理 — a small personal organizer that can import Lotus Organizer files.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod book_export;
mod ics;
mod print;
mod reminders;
mod sys;
mod tray;
mod lunar;
mod model;

use eframe::egui;

/// Adds a CJK system font as a fallback so Chinese text renders.
fn install_cjk_font(ctx: &egui::Context) -> bool {
    let candidates: &[&str] = &[
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msjh.ttf",
        r"C:\Windows\Fonts\mingliu.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/System/Library/Fonts/PingFang.ttc",
    ];
    for p in candidates {
        if let Ok(bytes) = std::fs::read(p) {
            let mut data = egui::FontData::from_owned(bytes);
            // Noto CJK collections list JP first; index 3 is Traditional Chinese.
            if p.contains("NotoSansCJK") {
                data.index = 3;
            }
            ctx.add_font(egui::epaint::text::FontInsert::new(
                "cjk",
                data,
                vec![
                    egui::epaint::text::InsertFontFamily { family: egui::FontFamily::Proportional, priority: egui::epaint::text::FontPriority::Lowest },
                    egui::epaint::text::InsertFontFamily { family: egui::FontFamily::Monospace, priority: egui::epaint::text::FontPriority::Lowest },
                ],
            ));
            return true;
        }
    }
    false
}

/// A brush-style font (標楷體) for headings, so the pages look handwritten.
fn install_hand_font(ctx: &egui::Context, have_cjk: bool) -> egui::FontFamily {
    let hand = egui::FontFamily::Name("hand".into());
    let fam = |f: egui::FontFamily| vec![egui::epaint::text::InsertFontFamily { family: f, priority: egui::epaint::text::FontPriority::Lowest }];
    for p in [r"C:\Windows\Fonts\kaiu.ttf", "/usr/share/fonts/truetype/arphic/ukai.ttc", "/usr/share/fonts/truetype/arphic-ukai/ukai.ttc"] {
        if let Ok(bytes) = std::fs::read(p) {
            ctx.add_font(egui::epaint::text::FontInsert::new("hand", egui::FontData::from_owned(bytes), fam(hand.clone())));
            return hand;
        }
    }
    if have_cjk {
        // Same CJK font under the "hand" name so the family always resolves.
        for p in [r"C:\Windows\Fonts\msjh.ttc", r"C:\Windows\Fonts\mingliu.ttc", "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf"] {
            if let Ok(bytes) = std::fs::read(p) {
                ctx.add_font(egui::epaint::text::FontInsert::new("hand", egui::FontData::from_owned(bytes), fam(hand.clone())));
                return hand;
            }
        }
    }
    egui::FontFamily::Proportional
}

/// `organizer --import file.OR3` merges an Organizer file before the window opens.
fn import_from_args() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if let Some(i) = args.iter().position(|a| a == "--import") {
        let Some(path) = args.get(i + 1) else { return };
        let store = model::Store::locate();
        let mut data = match store.load() {
            Ok(d) => d,
            Err(e) => {
                eprintln!("{e}");
                return;
            }
        };
        let res = std::fs::read(path).map_err(|e| e.to_string()).and_then(|raw| model::import_or3(&mut data, &raw, &store.attachments));
        match res.and_then(|r| store.save(&data).map(|_| r)) {
            Ok(r) => eprintln!("匯入完成：{r:?}"),
            Err(e) => eprintln!("匯入失敗：{e}"),
        }
    }
}

const ICON: &[u8] = include_bytes!("../assets/icon64.rgba");

fn main() -> eframe::Result {
    import_from_args();
    let minimized = std::env::args().any(|a| a == "--minimized");
    if !tray::single_instance(minimized) {
        // Already running (maybe in the tray): that copy shows its window instead.
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default().with_title("個人管理").with_inner_size([1240.0, 800.0]).with_min_inner_size([900.0, 560.0])
        .with_icon(std::sync::Arc::new(egui::IconData { rgba: ICON.to_vec(), width: 64, height: 64 }));
    if let (true, Some(p)) = (minimized, tray::OFFSCREEN) {
        // Start out of sight; the app moves itself into the tray on the first frames.
        viewport = viewport.with_position(p);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "個人管理",
        options,
        Box::new(|cc| {
            let cjk = install_cjk_font(&cc.egui_ctx);
            let hand = install_hand_font(&cc.egui_ctx, cjk);
            cc.egui_ctx.set_theme(egui::Theme::Light);
            cc.egui_ctx.set_visuals_of(egui::Theme::Light, app::paper_visuals());
            let tray = tray::create(cc, &cc.egui_ctx, ICON, 64);
            let mut app = app::OrganizerApp::new(hand, minimized, tray);
            app.start_reminders(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
