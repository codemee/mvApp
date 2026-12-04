//! macOS 平台實作：與 Windows 版同名模組提供相同介面（見 main.rs 的 `use mac::{…}`）。
//!
//! - 視窗列舉與搬移：輔助使用（Accessibility，AXUIElement）API，需要使用者授權；
//! - 螢幕：CoreGraphics（座標）＋ NSScreen（可用範圍、名稱、縮放）；
//! - 全域快捷鍵：`global-hotkey`（Carbon `RegisterEventHotKey`）；
//! - 開機自動執行：`~/Library/LaunchAgents` 的 plist；
//! - 單一執行個體：Unix domain socket。

pub mod ax;
pub mod autostart;
pub mod hotkey;
pub mod icons;
pub mod monitors;
pub mod mover;
pub mod single_instance;
pub mod window;
pub mod windows_list;
