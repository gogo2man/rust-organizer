//! Windows integration: start with Windows (registry Run key) and native
//! reminder pop-ups. On other systems these are no-ops / unavailable.

#[cfg(windows)]
const RUN_VALUE: &str = "RustOrganizer";

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The command line registered to run at sign-in, if any.
#[cfg(windows)]
pub fn autostart_command() -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).ok()?.get_value::<String, _>(RUN_VALUE).ok()
}

#[cfg(not(windows))]
pub fn autostart_command() -> Option<String> {
    None
}

pub fn autostart_supported() -> bool {
    cfg!(windows)
}

/// Turn "start with Windows" on or off for the current user.
#[cfg(windows)]
pub fn set_autostart(on: bool, minimized: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY).map_err(|e| format!("無法開啟登錄機碼：{e}"))?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut cmd = format!("\"{}\"", exe.display());
        if minimized {
            cmd.push_str(" --minimized");
        }
        key.set_value(RUN_VALUE, &cmd).map_err(|e| format!("無法寫入登錄：{e}"))
    } else {
        match key.delete_value(RUN_VALUE) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("無法刪除登錄值：{e}")),
        }
    }
}

#[cfg(not(windows))]
pub fn set_autostart(_on: bool, _minimized: bool) -> Result<(), String> {
    Err("只有 Windows 支援開機自動執行".into())
}

/// Show a topmost system message box with the reminder. Returns true when the
/// user asked to be reminded again later ("否").
#[cfg(windows)]
pub fn reminder_box(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let body = wide(&format!("{text}\n\n按「是」表示知道了；按「否」10 分鐘後再提醒。"));
    let title = wide("⏰ 個人管理 提醒");
    let r = unsafe {
        MessageBoxW(std::ptr::null_mut(), body.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND | MB_SYSTEMMODAL)
    };
    r == IDNO
}
