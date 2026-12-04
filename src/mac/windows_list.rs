//! 列舉可見的頂層視窗（經由輔助使用 API；需要使用者授權）。
//!
//! 視窗代號 `hwnd`（沿用 Windows 版的欄位名稱）＝ `(行程 pid << 32) | CGWindowID`。

use objc2_app_kit::{NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};

use super::ax::{self, Element};
use super::monitors::{self, Rc};

#[derive(Clone, Debug)]
pub struct WinInfo {
    pub hwnd: isize,
    pub title: String,
    /// 應用程式 bundle 的路徑（例如 `/Applications/Safari.app`），用來取圖示。
    pub exe_path: String,
    pub monitor: isize,
    pub minimized: bool,
}

impl WinInfo {
    /// 顯示用的程式名稱：bundle 名稱去掉 `.app`。
    pub fn exe_name(&self) -> &str {
        let name = self.exe_path.rsplit('/').next().unwrap_or(&self.exe_path);
        name.strip_suffix(".app").unwrap_or(name)
    }
}

pub fn encode(pid: i32, window_id: u32) -> isize {
    (((pid as u64) << 32) | window_id as u64) as isize
}

pub fn decode(h: isize) -> (i32, u32) {
    let v = h as u64;
    ((v >> 32) as i32, v as u32)
}

pub fn accessibility_trusted() -> bool {
    ax::trusted()
}

/// 啟動時呼叫：尚未授權就請系統跳出授權提示。
pub fn request_accessibility() {
    ax::trusted_prompt();
}

/// 以 (pid, CGWindowID) 找回 AX 視窗元素。
pub fn find_window(pid: i32, window_id: u32) -> Option<Element> {
    Element::application(pid)?.windows().into_iter().find(|w| w.window_id() == Some(window_id))
}

pub fn rect_of(w: &Element) -> Option<Rc> {
    let (x, y) = w.position()?;
    let (cw, ch) = w.size()?;
    Some(Rc {
        left: x.round() as i32,
        top: y.round() as i32,
        right: (x + cw).round() as i32,
        bottom: (y + ch).round() as i32,
    })
}

pub fn list() -> Vec<WinInfo> {
    let mut out = Vec::new();
    if !ax::trusted() {
        return out;
    }
    let monitors = monitors::list();
    let own = std::process::id() as i32;
    for app in NSWorkspace::sharedWorkspace().runningApplications().iter() {
        let pid = app.processIdentifier();
        if pid == own || app.activationPolicy() != NSApplicationActivationPolicy::Regular {
            continue;
        }
        let path = app.bundleURL().and_then(|u| u.path()).map(|p| p.to_string()).unwrap_or_default();
        let app_name = app.localizedName().map(|n| n.to_string()).unwrap_or_default();
        let Some(el) = Element::application(pid) else { continue };
        for w in el.windows() {
            // 只要一般的文件／應用程式視窗，略過浮動面板、工具提示等
            if w.string("AXSubrole").as_deref() != Some("AXStandardWindow") {
                continue;
            }
            let (Some(id), Some(rect)) = (w.window_id(), rect_of(&w)) else { continue };
            let title = w.string("AXTitle").filter(|t| !t.is_empty()).unwrap_or_else(|| app_name.clone());
            out.push(WinInfo {
                hwnd: encode(pid, id),
                title,
                exe_path: path.clone(),
                monitor: monitors::monitor_for(rect, &monitors).unwrap_or(0),
                minimized: w.bool("AXMinimized").unwrap_or(false),
            });
        }
    }
    out
}

/// 把視窗喚到前景（最小化的先還原）。
pub fn focus(h: isize) {
    let (pid, id) = decode(h);
    if let Some(w) = find_window(pid, id) {
        if w.bool("AXMinimized") == Some(true) {
            let _ = w.set_bool("AXMinimized", false);
        }
        w.perform("AXRaise");
    }
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        #[allow(deprecated)]
        app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
    }
}
