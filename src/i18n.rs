//! 介面語系（繁體中文 / English）與系統語系偵測。

use crate::mover::MoveError;

/// 應用程式顯示名稱。需與 build.rs 的 `APP_NAME` 一致（後者寫入 exe 的版本資訊）。
pub const APP_NAME: &str = "mvApp-應用程式歸位器";
/// 版本號，取自 Cargo.toml。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 實際使用的語言。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

/// 使用者的語言偏好（可為「隨系統」）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangPref {
    System,
    Zh,
    En,
}

impl LangPref {
    pub fn resolve(self, system: Lang) -> Lang {
        match self {
            LangPref::System => system,
            LangPref::Zh => Lang::Zh,
            LangPref::En => Lang::En,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LangPref::System => "system",
            LangPref::Zh => "zh",
            LangPref::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(LangPref::System),
            "zh" => Some(LangPref::Zh),
            "en" => Some(LangPref::En),
            _ => None,
        }
    }
}

/// 偵測系統語言：zh 開頭視為繁體中文介面，其餘用英文。
pub fn system_lang() -> Lang {
    if sys_locale().to_ascii_lowercase().starts_with("zh") { Lang::Zh } else { Lang::En }
}

#[cfg(windows)]
fn sys_locale() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if n > 1 { String::from_utf16_lossy(&buf[..(n as usize - 1)]) } else { String::new() }
}

/// 使用者偏好語言清單的第一項（例如 `zh-Hant-TW`、`en-US`）。
#[cfg(target_os = "macos")]
fn sys_locale() -> String {
    use objc2_foundation::NSLocale;
    NSLocale::preferredLanguages().iter().next().map(|s| s.to_string()).unwrap_or_default()
}

/// 翻譯表。
#[derive(Clone, Copy)]
pub struct Tr(pub Lang);

impl Tr {
    fn pick(self, zh: &'static str, en: &'static str) -> &'static str {
        match self.0 {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }

    /// 應用程式顯示名稱＋版本號（視窗標題、系統匣提示共用）。
    /// 版本號取自 Cargo.toml，升版時只需改那一處。
    pub fn app_title(self) -> String {
        match self.0 {
            Lang::Zh => format!("{APP_NAME} v{VERSION}"),
            Lang::En => format!("mvApp - Move windows between monitors v{VERSION}"),
        }
    }
    pub fn hint(self) -> &'static str {
        self.pick(
            "把圖示拖放到其他螢幕的窗格即可搬移視窗。",
            "Drag an icon onto another monitor's pane to move that window.",
        )
    }
    pub fn refresh(self) -> &'static str {
        self.pick("重新整理", "Refresh")
    }
    pub fn no_monitor(self) -> &'static str {
        self.pick("找不到任何螢幕。", "No monitors found.")
    }
    pub fn minimized(self) -> &'static str {
        self.pick("（已最小化）", " (minimized)")
    }

    pub fn monitor_title(self, n: usize, primary: bool, w: i32, h: i32) -> String {
        match self.0 {
            Lang::Zh => format!("螢幕 {n}{}　{w}×{h}", if primary { "（主要）" } else { "" }),
            Lang::En => format!("Monitor {n}{}  {w}×{h}", if primary { " (Primary)" } else { "" }),
        }
    }
    pub fn monitor_tip(self, name: &str, dpi: u32) -> String {
        let scale = dpi * 100 / 96;
        // macOS 沒有 DPI 的概念，只顯示縮放倍率（Retina 為 200%）
        #[cfg(target_os = "macos")]
        return match self.0 {
            Lang::Zh => format!("{name}\n縮放 {scale}%"),
            Lang::En => format!("{name}\nScale {scale}%"),
        };
        #[cfg(windows)]
        match self.0 {
            Lang::Zh => format!("{name}\nDPI {dpi}（縮放 {scale}%）"),
            Lang::En => format!("{name}\nDPI {dpi} (scale {scale}%)"),
        }
    }

    pub fn moved(self, title: &str, to: usize) -> String {
        match self.0 {
            Lang::Zh => format!("已將「{title}」搬到螢幕 {to}"),
            Lang::En => format!("Moved \"{title}\" to monitor {to}"),
        }
    }
    pub fn move_failed(self, e: &MoveError) -> String {
        let detail = match e {
            MoveError::NoSourceMonitor => self.pick("找不到視窗目前所在的螢幕", "Cannot find the monitor the window is on").to_string(),
            MoveError::ReadRect => self.pick("讀取視窗位置失敗", "Failed to read the window position").to_string(),
            MoveError::Denied(s) => match self.0 {
                Lang::Zh => format!("無法搬移視窗（可能是以系統管理員身分執行的程式）：{s}"),
                Lang::En => format!("Cannot move the window (it may be running as administrator): {s}"),
            },
        };
        match self.0 {
            Lang::Zh => format!("搬移失敗：{detail}"),
            Lang::En => format!("Move failed: {detail}"),
        }
    }

    pub fn tray_quit(self) -> &'static str {
        self.pick("結束", "Exit")
    }
    pub fn tray_autostart(self) -> &'static str {
        self.pick("開機自動執行", "Run at startup")
    }
    /// 附在三態按鈕提示後面，說明點一下會切換到下一個狀態。
    pub fn cycle_hint(self) -> &'static str {
        self.pick("（點一下切換）", " (click to switch)")
    }

    // 視窗按鈕（自繪標題列）
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn win_minimize(self) -> &'static str {
        self.pick("最小化", "Minimize")
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn win_maximize(self) -> &'static str {
        self.pick("最大化", "Maximize")
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn win_restore(self) -> &'static str {
        self.pick("還原", "Restore")
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn win_close(self) -> &'static str {
        self.pick("關閉", "Close")
    }

    // 快捷鍵
    pub fn hotkey_tip(self) -> &'static str {
        self.pick("快捷鍵設定", "Hotkey settings")
    }
    pub fn hotkey_label(self) -> &'static str {
        self.pick("叫出主視窗的快捷鍵", "Hotkey to show this window")
    }
    pub fn hotkey_recording(self) -> &'static str {
        self.pick("請按下新的快捷鍵…", "Press the new hotkey…")
    }
    /// 快捷鍵按鈕的提示：操作方式與組合規則。
    pub fn hotkey_change_tip(self) -> &'static str {
        self.pick(
            "點一下，再按下想要的組合鍵（Esc 取消）\n需包含 Ctrl 或 Alt，主鍵可用 A–Z、0–9、F1–F12；Ctrl+C、Ctrl+V 等常用快捷鍵不能使用。",
            "Click, then press the combination you want (Esc to cancel)\nMust include Ctrl or Alt; the key can be A–Z, 0–9 or F1–F12. Common shortcuts such as Ctrl+C and Ctrl+V are not allowed.",
        )
    }
    /// 還原按鈕（圈圈箭頭）的提示。
    pub fn hotkey_reset_tip(self, default_label: &str) -> String {
        match self.0 {
            Lang::Zh => format!("還原為預設快捷鍵（{default_label}）"),
            Lang::En => format!("Reset to the default hotkey ({default_label})"),
        }
    }
    pub fn hotkey_need_modifier(self) -> &'static str {
        self.pick("請至少搭配 Ctrl 或 Alt。", "Please include Ctrl or Alt.")
    }
    pub fn hotkey_common(self, label: &str) -> String {
        match self.0 {
            Lang::Zh => format!("{label} 是常用的快捷鍵，設成全域快捷鍵會讓其他程式無法使用，請換一組。"),
            Lang::En => format!("{label} is a common shortcut; making it global would break it in other programs. Please pick another."),
        }
    }
    pub fn hotkey_in_use(self, label: &str) -> String {
        match self.0 {
            Lang::Zh => format!("{label} 已被其他程式使用，請換一組。"),
            Lang::En => format!("{label} is already used by another program. Please pick another."),
        }
    }
    pub fn hotkey_changed(self, label: &str) -> String {
        match self.0 {
            Lang::Zh => format!("快捷鍵已設為 {label}"),
            Lang::En => format!("Hotkey set to {label}"),
        }
    }
    /// macOS：需要「輔助使用」權限。
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn need_accessibility(self) -> &'static str {
        self.pick(
            "需要「輔助使用」權限：請到「系統設定 › 隱私權與安全性 › 輔助使用」勾選 mvApp，然後重新整理。",
            "Accessibility permission is required: enable mvApp in System Settings > Privacy & Security > Accessibility, then refresh.",
        )
    }
    pub fn hotkey_startup_failed(self, label: &str) -> String {
        match self.0 {
            Lang::Zh => format!("快捷鍵 {label} 已被其他程式使用，請按工具列的鍵盤按鈕更換。"),
            Lang::En => format!("Hotkey {label} is used by another program. Click the keyboard button to change it."),
        }
    }

    // 工具列提示
    pub fn theme_system(self) -> &'static str {
        self.pick("配色：隨系統", "Theme: follow system")
    }
    pub fn theme_light(self) -> &'static str {
        self.pick("配色：淺色", "Theme: light")
    }
    pub fn theme_dark(self) -> &'static str {
        self.pick("配色：深色", "Theme: dark")
    }
    pub fn lang_system(self) -> &'static str {
        self.pick("語言：隨系統", "Language: follow system")
    }
    pub fn lang_zh(self) -> &'static str {
        self.pick("語言：繁體中文", "Language: Traditional Chinese")
    }
    pub fn lang_en(self) -> &'static str {
        self.pick("語言：English", "Language: English")
    }
}
