//! 主視窗的顯示／隱藏／結束。系統匣、全域快捷鍵與單一執行個體的通知可能來自任何執行緒，
//! 但 AppKit 只能在主執行緒操作，所以統一丟回主佇列執行。

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSView, NSWindow};

/// 主視窗內容 view 的指標（由 raw-window-handle 取得，視窗存活期間有效）。
static MAIN_VIEW: AtomicUsize = AtomicUsize::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);

pub fn set_main_window(ns_view: usize) {
    MAIN_VIEW.store(ns_view, Ordering::SeqCst);
}

pub fn quit_requested() -> bool {
    QUIT.load(Ordering::SeqCst)
}

fn on_main(f: impl FnOnce(MainThreadMarker, &NSWindow) + Send + 'static) {
    let run = move || {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let p = MAIN_VIEW.load(Ordering::SeqCst);
        if p == 0 {
            return;
        }
        // SAFETY: 指標來自視窗的 NSView，視窗在程式執行期間一直存在。
        let view = unsafe { &*(p as *const NSView) };
        if let Some(w) = view.window() {
            f(mtm, &w);
        }
    };
    if MainThreadMarker::new().is_some() {
        run();
    } else {
        DispatchQueue::main().exec_async(run);
    }
}

/// 顯示並喚到前景。
pub fn show_main() {
    on_main(|mtm, w| {
        // 顯示視窗時才出現在 Dock（圖示來自 bundle 的 .icns）；隱藏時回到只有選單列圖示
        NSApplication::sharedApplication(mtm).setActivationPolicy(NSApplicationActivationPolicy::Regular);
        if w.isMiniaturized() {
            w.deminiaturize(None);
        }
        w.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    });
}

/// 隱藏主視窗（縮回選單列）。
pub fn hide_main() {
    on_main(|mtm, w| {
        w.orderOut(None);
        NSApplication::sharedApplication(mtm).setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    });
}

/// 要求結束。設定都是變更當下就存檔，直接結束即可。
pub fn request_quit() {
    QUIT.store(true, Ordering::SeqCst);
    std::process::exit(0);
}
