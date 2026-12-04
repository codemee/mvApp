//! 單一執行個體：以 Unix domain socket 判斷。第一個實例在
//! `~/Library/Application Support/mvapp/instance.sock` 監聽；第二個實例連得上就表示已有實例，
//! 送出通知（讓它顯示主視窗）後結束。

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

use eframe::egui;

use crate::tray;

pub struct Guard {
    listener: Option<UnixListener>,
}

pub enum Acquire {
    /// 這是第一個實例，可以繼續啟動。
    First(Guard),
    /// 已有其他實例在執行。
    AlreadyRunning,
}

fn socket_path() -> Option<PathBuf> {
    crate::platform_dirs::config_dir().map(|d| d.join("instance.sock"))
}

pub fn acquire() -> Acquire {
    let Some(path) = socket_path() else { return Acquire::First(Guard { listener: None }) };
    if UnixStream::connect(&path).is_ok() {
        return Acquire::AlreadyRunning;
    }
    // 連不上：沒有實例，或上次異常結束留下的舊檔案；清掉重建
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::remove_file(&path);
    // 建不了 socket（極少見）：寧可讓程式照常啟動
    Acquire::First(Guard { listener: UnixListener::bind(&path).ok() })
}

/// 通知已在執行的實例：把主視窗顯示出來。
pub fn notify_existing() {
    if let Some(Ok(mut s)) = socket_path().map(UnixStream::connect) {
        let _ = s.write_all(b"show");
    }
}

impl Guard {
    /// 開一條背景執行緒，等待第二個實例的通知，收到就顯示主視窗。
    pub fn spawn_listener(&self, ctx: &egui::Context) {
        let Some(listener) = self.listener.as_ref().and_then(|l| l.try_clone().ok()) else { return };
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("single-instance-listener".into()).spawn(move || {
            for conn in listener.incoming() {
                if conn.is_err() {
                    break;
                }
                tray::show_main();
                ctx.request_repaint();
            }
        });
    }
}
