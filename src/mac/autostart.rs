//! 開機（登入）自動執行：在 `~/Library/LaunchAgents` 放一個 plist，下次登入時由 launchd 啟動。

use std::path::PathBuf;

const LABEL: &str = "io.github.codemee.mvapp";

fn plist_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
}

/// 啟動指令：在 .app 內執行時用 `open -a` 開 bundle，否則直接執行檔案。
fn program_arguments() -> Option<Vec<String>> {
    let exe = std::env::current_exe().ok()?;
    let s = exe.to_string_lossy().into_owned();
    if let Some(i) = s.find(".app/Contents/MacOS/") {
        Some(vec!["/usr/bin/open".into(), "-a".into(), s[..i + 4].to_string()])
    } else {
        Some(vec![s])
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn render(args: &[String]) -> String {
    let items: String = args.iter().map(|a| format!("        <string>{}</string>\n", xml_escape(a))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n    <key>Label</key>\n    <string>{LABEL}</string>\n    <key>ProgramArguments</key>\n    <array>\n{items}    </array>\n    <key>RunAtLoad</key>\n    <true/>\n</dict>\n</plist>\n"
    )
}

pub fn is_enabled() -> bool {
    plist_path().is_some_and(|p| p.exists())
}

/// 開啟或關閉登入自動執行。失敗時回傳錯誤碼。
pub fn set_enabled(enable: bool) -> Result<(), u32> {
    let p = plist_path().ok_or(1u32)?;
    if enable {
        let args = program_arguments().ok_or(1u32)?;
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.raw_os_error().unwrap_or(1) as u32)?;
        }
        std::fs::write(&p, render(&args)).map_err(|e| e.raw_os_error().unwrap_or(1) as u32)
    } else {
        match std::fs::remove_file(&p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.raw_os_error().unwrap_or(1) as u32),
        }
    }
}

/// 若已啟用但路徑與目前執行檔不同（例如程式被搬動過），把路徑更新成目前位置。
pub fn refresh_path_if_stale() {
    if !is_enabled() {
        return;
    }
    if let (Some(p), Some(args)) = (plist_path(), program_arguments())
        && std::fs::read_to_string(&p).ok().as_deref() != Some(render(&args).as_str())
    {
        let _ = set_enabled(true);
    }
}
