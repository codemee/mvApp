//! 各平台的設定／資料資料夾。

use std::path::PathBuf;

/// 應用程式的設定資料夾：Windows 為 `%APPDATA%\mvapp`，macOS 為 `~/Library/Application Support/mvapp`。
pub fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("mvapp"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join("Library/Application Support/mvapp"))
    }
}
