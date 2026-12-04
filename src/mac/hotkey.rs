//! 全域快捷鍵（`global-hotkey`，底層是 Carbon 的 `RegisterEventHotKey`）。
//! 管理器必須在主執行緒建立與操作；UI 本來就跑在主執行緒。

use std::cell::RefCell;
use std::str::FromStr;

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::hotkey::Hotkey;
use crate::tray;

thread_local! {
    static MANAGER: RefCell<Option<GlobalHotKeyManager>> = const { RefCell::new(None) };
    static CURRENT: RefCell<Option<HotKey>> = const { RefCell::new(None) };
}

/// 建立管理器並設定按下時的處理（顯示主視窗並請 egui 重繪）。
pub fn start(ctx: &egui::Context) {
    let ctx = ctx.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            tray::show_main();
            ctx.request_repaint();
        }
    }));
    MANAGER.with(|m| *m.borrow_mut() = GlobalHotKeyManager::new().ok());
}

fn code_of(vk: u32) -> Option<Code> {
    let name = match vk {
        0x30..=0x39 => format!("Digit{}", char::from_u32(vk)?),
        0x41..=0x5A => format!("Key{}", char::from_u32(vk)?),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        _ => return None,
    };
    Code::from_str(&name).ok()
}

/// 註冊新的快捷鍵（先取消舊的）；`None` 表示只取消。回傳 `false` 代表註冊失敗（多半被佔用）。
pub fn set(hk: Option<Hotkey>) -> bool {
    MANAGER.with(|m| {
        let m = m.borrow();
        let Some(m) = m.as_ref() else { return false };
        if let Some(old) = CURRENT.with(|c| c.borrow_mut().take()) {
            let _ = m.unregister(old);
        }
        let Some(h) = hk else { return true };
        let mut mods = Modifiers::empty();
        if h.ctrl {
            mods |= Modifiers::CONTROL;
        }
        if h.alt {
            mods |= Modifiers::ALT;
        }
        if h.shift {
            mods |= Modifiers::SHIFT;
        }
        let Some(code) = code_of(h.vk) else { return false };
        let hotkey = HotKey::new(Some(mods), code);
        if m.register(hotkey).is_ok() {
            CURRENT.with(|c| *c.borrow_mut() = Some(hotkey));
            true
        } else {
            false
        }
    })
}

/// 各虛擬鍵上一次偵測到的按下狀態（用來判斷「剛按下」）。
pub type KeyState = [bool; 256];

/// ANSI 鍵盤的實體按鍵碼（kVK_ANSI_*）。快捷鍵依實體位置註冊，所以這裡也用位置。
fn keycode(vk: u32) -> Option<u16> {
    Some(match vk {
        0x41 => 0x00, 0x53 => 0x01, 0x44 => 0x02, 0x46 => 0x03, 0x48 => 0x04, 0x47 => 0x05,
        0x5A => 0x06, 0x58 => 0x07, 0x43 => 0x08, 0x56 => 0x09, 0x42 => 0x0B, 0x51 => 0x0C,
        0x57 => 0x0D, 0x45 => 0x0E, 0x52 => 0x0F, 0x59 => 0x10, 0x54 => 0x11, 0x4F => 0x1F,
        0x55 => 0x20, 0x49 => 0x22, 0x50 => 0x23, 0x4C => 0x25, 0x4A => 0x26, 0x4B => 0x28,
        0x4E => 0x2D, 0x4D => 0x2E,
        0x31 => 0x12, 0x32 => 0x13, 0x33 => 0x14, 0x34 => 0x15, 0x36 => 0x16, 0x35 => 0x17,
        0x39 => 0x19, 0x37 => 0x1A, 0x38 => 0x1C, 0x30 => 0x1D,
        0x70 => 0x7A, 0x71 => 0x78, 0x72 => 0x63, 0x73 => 0x76, 0x74 => 0x60, 0x75 => 0x61,
        0x76 => 0x62, 0x77 => 0x64, 0x78 => 0x65, 0x79 => 0x6D, 0x7A => 0x67, 0x7B => 0x6F,
        _ => return None,
    })
}

fn supported_vks() -> impl Iterator<Item = u32> {
    (0x30..=0x39).chain(0x41..=0x5A).chain(0x70..=0x7B)
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
}

/// 查詢實體按鍵目前是否按著（kCGEventSourceStateHIDSystemState = 1），不需要額外權限。
fn is_down(code: u16) -> bool {
    unsafe { CGEventSourceKeyState(1, code) }
}

/// 目前的按鍵狀態快照；開始錄製時先拍一張，避免把「已經按著」的鍵當成新按下。
pub fn snapshot() -> KeyState {
    let mut s = [false; 256];
    for vk in supported_vks() {
        if let Some(c) = keycode(vk) {
            s[vk as usize] = is_down(c);
        }
    }
    s
}

/// 直接向系統查詢實際按鍵，回傳這次「剛按下」的組合（含當下的 Ctrl／Option／Shift）。
pub fn poll_pressed(prev: &mut KeyState) -> Option<Hotkey> {
    let mut found = None;
    for vk in supported_vks() {
        let Some(c) = keycode(vk) else { continue };
        let down = is_down(c);
        if down && !prev[vk as usize] && found.is_none() {
            found = Some(Hotkey {
                ctrl: is_down(0x3B) || is_down(0x3E),
                alt: is_down(0x3A) || is_down(0x3D),
                shift: is_down(0x38) || is_down(0x3C),
                vk,
            });
        }
        prev[vk as usize] = down;
    }
    found
}
