//! 視窗搬移（輔助使用 API）。

use super::monitors::{Monitor, monitor_for};
use super::windows_list::{decode, find_window, rect_of};
use crate::mover::{MoveError, map_rect};

/// 把視窗搬到目標螢幕，保持相對位置與大小（比例換算並夾限在目標可用範圍內）。
pub fn move_window(hwnd: isize, dst: &Monitor, monitors: &[Monitor]) -> Result<(), MoveError> {
    let (pid, id) = decode(hwnd);
    let w = find_window(pid, id).ok_or(MoveError::ReadRect)?;
    let rect = rect_of(&w).ok_or(MoveError::ReadRect)?;
    let cur = monitor_for(rect, monitors).ok_or(MoveError::NoSourceMonitor)?;
    let src = monitors.iter().find(|m| m.handle == cur).ok_or(MoveError::NoSourceMonitor)?;
    if src.handle == dst.handle {
        return Ok(());
    }
    if w.bool("AXFullScreen") == Some(true) {
        return Err(MoveError::Denied("full-screen window / 全螢幕視窗".into()));
    }
    let n = map_rect(src.work, dst.work, rect);
    // 先設大小再設位置；跨螢幕後系統可能重新調整大小，所以最後再設一次大小
    // 有些視窗不允許改大小（例如固定大小的對話框），大小失敗不算錯誤，只有位置失敗才算
    let _ = w.set_size(n.width() as f64, n.height() as f64);
    w.set_position(n.left as f64, n.top as f64).map_err(|e| MoveError::Denied(format!("AXError {e}")))?;
    let _ = w.set_size(n.width() as f64, n.height() as f64);
    Ok(())
}
