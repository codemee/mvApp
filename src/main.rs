#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod hotkey;
mod i18n;
mod platform_dirs;
mod rect;
mod settings;
mod toolbar;
mod tray;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
use mac::{autostart, icons, monitors, single_instance, windows_list};

#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod monitors;
#[cfg(windows)]
mod single_instance;
#[cfg(windows)]
mod win_frame;
#[cfg(windows)]
mod window_chrome;
#[cfg(windows)]
mod windows_list;

mod mover;

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// 載入系統中文字型，避免視窗標題顯示成方塊。
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    #[cfg(windows)]
    let candidates = [
        ("msjh", r"C:\Windows\Fonts\msjh.ttc"),
        ("msyh", r"C:\Windows\Fonts\msyh.ttc"),
        ("meiryo", r"C:\Windows\Fonts\meiryo.ttc"),
    ];
    // macOS：蘋方（PingFang）在新版系統不是獨立檔案，所以依序找系統內建的中文字型
    #[cfg(target_os = "macos")]
    let candidates = [
        ("pingfang", "/System/Library/Fonts/PingFang.ttc"),
        ("stheiti", "/System/Library/Fonts/STHeiti Medium.ttc"),
        ("hiragino", "/System/Library/Fonts/Hiragino Sans GB.ttc"),
        ("arial-unicode", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
    ];
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().push(name.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod smoke {
    #[test]
    fn monitors_list() {
        let m = crate::monitors::list();
        println!("monitors: {m:?}");
        assert!(!m.is_empty());
    }

    #[test]
    fn windows_list() {
        let w = crate::windows_list::list();
        println!("windows: {}", w.len());
        for x in &w {
            println!("{:?}", x);
        }
    }

    #[test]
    fn icons_load() {
        for w in crate::windows_list::list() {
            let ok = crate::icons::probe(w.hwnd, &w.exe_path);
            println!("{} -> {ok}", w.title);
        }
    }
}

fn main() -> eframe::Result {
    // 只允許執行一份：已有實例在執行時，通知它把主視窗叫出來，自己直接結束
    let guard = match single_instance::acquire() {
        single_instance::Acquire::First(g) => g,
        single_instance::Acquire::AlreadyRunning => {
            single_instance::notify_existing();
            return Ok(());
        }
    };
    // Intel 的 Vulkan 驅動（igvk64.dll）在部分機器上會崩潰，預設改用 DX12；
    // 仍可由使用者自行設定 WGPU_BACKEND 覆寫。
    #[cfg(windows)]
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: 在任何其他執行緒啟動之前、於 main 開頭設定。
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }
    // 初始標題依使用者的語言設定決定，避免啟動瞬間出現錯誤語言的標題
    let lang = settings::Settings::load().lang.resolve(i18n::system_lang());
    let viewport = egui::ViewportBuilder::default()
        .with_title(i18n::Tr(lang).app_title())
        .with_inner_size([900.0, 520.0])
        .with_min_inner_size([400.0, 300.0]);
    // Windows：沒有系統標題列，由主工具列兼任（見 window_chrome / win_frame）；
    // 啟動時只顯示在系統匣，雙按系統匣圖示才顯示主視窗。
    #[cfg(windows)]
    let viewport = viewport
        .with_icon(eframe::icon_data::from_png_bytes(ICON_PNG).expect("icon.png 格式錯誤"))
        .with_decorations(false)
        .with_visible(false);
    // macOS：使用系統原生標題列（紅黃綠按鈕）。刻意不設 `with_icon`：那會在執行時改寫 Dock 圖示；
    // Dock 與 Finder 的圖示一律交給 app bundle 內的 .icns（見 packaging/macos）。
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_decorations(true).with_visible(false);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "mvapp",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            // 之後若有人再啟動第二份，由這條執行緒收到通知並顯示主視窗
            guard.spawn_listener(&cc.egui_ctx);
            // 記下主視窗 HWND，供系統匣事件直接顯示／隱藏視窗
            #[cfg(windows)]
            if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
                tray::set_main_hwnd(h.hwnd.get());
                win_frame::install(h.hwnd.get(), cc.egui_ctx.clone());
                tray::make_invisible_for_startup();
            }
            #[cfg(target_os = "macos")]
            if let Ok(RawWindowHandle::AppKit(h)) = cc.window_handle().map(|h| h.as_raw()) {
                tray::set_main_window(h.ns_view.as_ptr() as usize);
            }
            Ok(Box::new(app::App::new(&cc.egui_ctx, ICON_PNG)))
        }),
    )
}
