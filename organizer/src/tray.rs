//! System-tray (notification area) icon. Windows only; elsewhere these are no-ops.
//!
//! The window can go into the tray (when started with `--minimized`, or when
//! it is minimized). Clicking the tray icon, or「開啟個人管理」in its menu,
//! brings it back; 「結束」 quits the program.

use std::sync::atomic::{AtomicBool, Ordering};

/// Set by the tray menu's 「結束」; the app then closes its window.
pub static EXIT: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod imp {
    //! "Hiding" parks the window off-screen as a tool window (no taskbar
    //! button) instead of really hiding it: eframe stops running the app for
    //! hidden windows, and we want autosave, Google refreshes and reminders to
    //! keep working while the planner sits in the tray.
    use super::EXIT;
    use eframe::egui;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::Mutex;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    /// Minimize goes into the tray (setting「按最小化時縮到系統匣」).
    pub static MIN_TO_TRAY: AtomicBool = AtomicBool::new(true);
    const MUTEX_NAME: &str = "Local\\RustOrganizer.SingleInstance";
    const SHOW_EVENT: &str = "Local\\RustOrganizer.Show";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// true if this is the only running copy. Otherwise asks the running copy
    /// to show its window (unless `quiet`) and returns false.
    pub fn single_instance(quiet: bool) -> bool {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent};
        unsafe {
            let m = CreateMutexW(std::ptr::null(), 0, wide(MUTEX_NAME).as_ptr());
            if m.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return true; // the mutex handle stays open until the process ends
            }
            if !quiet {
                let ev = CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr());
                if !ev.is_null() {
                    SetEvent(ev);
                }
            }
            false
        }
    }

    /// Background watcher: another copy asked us to show up, or the window was minimized.
    fn watch(ctx: egui::Context) {
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
        let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr()) } as isize;
        std::thread::spawn(move || loop {
            let signalled = ev != 0 && unsafe { WaitForSingleObject(ev as _, 250) } == 0;
            if signalled {
                show_window();
                ctx.request_repaint();
            } else if ev == 0 {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            if let Some(h) = hwnd() {
                if MIN_TO_TRAY.load(Ordering::Relaxed) && !PARKED.load(Ordering::Relaxed) && unsafe { IsIconic(h) } != 0 {
                    hide_window();
                }
            }
        });
    }
    static PARKED: AtomicBool = AtomicBool::new(false);
    static SAVED: Mutex<Option<WINDOWPLACEMENT>> = Mutex::new(None);
    const OFF: i32 = -32000;

    pub struct Tray {
        _icon: TrayIcon,
        _menu: Menu,
    }

    fn hwnd() -> Option<HWND> {
        let h = WINDOW.load(Ordering::Relaxed);
        (h != 0).then_some(h as HWND)
    }

    fn placement(h: HWND) -> Option<WINDOWPLACEMENT> {
        let mut p: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
        p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        (unsafe { GetWindowPlacement(h, &mut p) } != 0).then_some(p)
    }

    fn set_tool_window(h: HWND, on: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let ex = if on { (ex | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW } else { (ex & !WS_EX_TOOLWINDOW) | WS_EX_APPWINDOW };
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
        }
    }

    /// Move the window into the tray.
    pub fn hide_window() -> bool {
        let Some(h) = hwnd() else { return false };
        if PARKED.swap(true, Ordering::Relaxed) {
            return true;
        }
        let Some(mut p) = placement(h) else { return false };
        *SAVED.lock().unwrap() = Some(p);
        let r = p.rcNormalPosition;
        p.rcNormalPosition = RECT { left: OFF, top: OFF, right: OFF + (r.right - r.left), bottom: OFF + (r.bottom - r.top) };
        p.flags = 0;
        p.showCmd = SW_HIDE as u32;
        unsafe {
            ShowWindow(h, SW_HIDE);
            set_tool_window(h, true);
            SetWindowPlacement(h, &p);
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        true
    }

    /// Bring the window back from the tray (or to the front).
    pub fn show_window() {
        let Some(h) = hwnd() else { return };
        unsafe {
            if PARKED.swap(false, Ordering::Relaxed) {
                let saved = SAVED.lock().unwrap().take();
                let mut p = saved.or_else(|| placement(h)).unwrap();
                let r = p.rcNormalPosition;
                if r.left <= OFF / 2 || r.top <= OFF / 2 {
                    // Started in the tray: it never had a real position.
                    p.rcNormalPosition = RECT { left: 80, top: 60, right: 80 + (r.right - r.left), bottom: 60 + (r.bottom - r.top) };
                }
                let max = p.flags & WPF_RESTORETOMAXIMIZED != 0 || p.showCmd == SW_SHOWMAXIMIZED as u32;
                p.showCmd = SW_HIDE as u32;
                ShowWindow(h, SW_HIDE);
                set_tool_window(h, false);
                SetWindowPlacement(h, &p);
                ShowWindow(h, if max { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
            } else if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }

    #[allow(dead_code)]
    pub fn is_hidden() -> bool {
        PARKED.load(Ordering::Relaxed)
    }

    pub fn create(handle: &dyn raw_window_handle::HasWindowHandle, ctx: &egui::Context, rgba: &[u8], size: u32) -> Option<Tray> {
        let raw = handle.window_handle().ok()?.as_raw();
        let raw_window_handle::RawWindowHandle::Win32(w) = raw else { return None };

        let menu = Menu::new();
        let open = MenuItem::new("開啟個人管理", true, None);
        let quit = MenuItem::new("結束", true, None);
        menu.append(&open).ok()?;
        menu.append(&quit).ok()?;
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());

        let icon = tray_icon::Icon::from_rgba(rgba.to_vec(), size, size).ok()?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("個人管理")
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        WINDOW.store(w.hwnd.get(), Ordering::Relaxed);
        watch(ctx.clone());

        let c = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
            if ev.id == quit_id {
                EXIT.store(true, Ordering::Relaxed);
            }
            if ev.id == open_id || ev.id == quit_id {
                show_window();
                c.request_repaint();
            }
        })));
        let c = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            let open = matches!(
                ev,
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                    | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
            );
            if open {
                show_window();
                c.request_repaint();
            }
        }));
        Some(Tray { _icon: tray, _menu: menu })
    }

    pub const OFFSCREEN: Option<[f32; 2]> = Some([OFF as f32, OFF as f32]);
}

#[cfg(not(windows))]
mod imp {
    use eframe::egui;
    pub struct Tray;
    pub const OFFSCREEN: Option<[f32; 2]> = None;
    pub static MIN_TO_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    pub fn single_instance(_: bool) -> bool {
        true
    }
    #[allow(dead_code)]
    pub fn show_window() {}
    pub fn hide_window() -> bool {
        false
    }
    #[allow(dead_code)]
    pub fn is_hidden() -> bool {
        false
    }
    pub fn create(_: &dyn raw_window_handle::HasWindowHandle, _: &egui::Context, _: &[u8], _: u32) -> Option<Tray> {
        None
    }
}

#[allow(unused_imports)]
pub use imp::{create, hide_window, is_hidden, show_window, single_instance, Tray, MIN_TO_TRAY, OFFSCREEN};

pub fn exit_requested() -> bool {
    EXIT.swap(false, Ordering::Relaxed)
}
