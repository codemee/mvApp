//! 螢幕列舉。座標一律是 CoreGraphics 的全域座標（左上為原點、單位 point），
//! 與輔助使用 API 回報的視窗位置同一套，不需要再換算。

use core_graphics::display::CGDisplay;
use objc2_app_kit::NSScreen;
use objc2_foundation::MainThreadMarker;

pub use crate::rect::Rc;

#[derive(Clone, Debug)]
pub struct Monitor {
    pub handle: isize,
    pub name: String,
    pub rect: Rc,
    /// 扣掉選單列與 Dock 之後的可用範圍。
    pub work: Rc,
    pub primary: bool,
    /// 縮放倍率 × 96（Retina 2x ＝ 192），只用於顯示縮放百分比。
    pub dpi: u32,
}

fn rc(x: f64, y: f64, w: f64, h: f64) -> Rc {
    Rc { left: x.round() as i32, top: y.round() as i32, right: (x + w).round() as i32, bottom: (y + h).round() as i32 }
}

/// 列出所有使用中的螢幕，依實體位置由左至右、上至下排序。
pub fn list() -> Vec<Monitor> {
    let ids = CGDisplay::active_displays().unwrap_or_default();
    let main_id = CGDisplay::main().id;
    let mut v: Vec<Monitor> = ids
        .into_iter()
        .map(|id| {
            let b = CGDisplay::new(id).bounds();
            let rect = rc(b.origin.x, b.origin.y, b.size.width, b.size.height);
            Monitor {
                handle: id as isize,
                name: format!("Display {id}"),
                rect,
                work: rect,
                primary: id == main_id,
                dpi: 96,
            }
        })
        .collect();
    // NSScreen 才有名稱、可用範圍與縮放；只能在主執行緒呼叫（UI 本來就在主執行緒）
    if let Some(mtm) = MainThreadMarker::new() {
        let screens = NSScreen::screens(mtm);
        // NSScreen 以「主螢幕左下角」為原點、y 向上；換成 CG 的左上原點
        let primary_h = screens.iter().next().map(|s| s.frame().size.height).unwrap_or(0.0);
        for s in screens.iter() {
            let f = s.frame();
            let frame = rc(f.origin.x, primary_h - (f.origin.y + f.size.height), f.size.width, f.size.height);
            let Some(m) = v.iter_mut().find(|m| m.rect == frame) else { continue };
            let vf = s.visibleFrame();
            m.work = rc(vf.origin.x, primary_h - (vf.origin.y + vf.size.height), vf.size.width, vf.size.height);
            m.name = s.localizedName().to_string();
            m.dpi = (s.backingScaleFactor() * 96.0).round() as u32;
        }
    }
    v.sort_by_key(|m| (m.rect.left, m.rect.top));
    v
}

/// 視窗矩形所在的螢幕：重疊面積最大者；完全沒有重疊時取中心點最近者。
pub fn monitor_for(r: Rc, monitors: &[Monitor]) -> Option<isize> {
    let overlap = |m: &Monitor| {
        let w = (r.right.min(m.rect.right) - r.left.max(m.rect.left)).max(0) as i64;
        let h = (r.bottom.min(m.rect.bottom) - r.top.max(m.rect.top)).max(0) as i64;
        w * h
    };
    if let Some(m) = monitors.iter().max_by_key(|m| overlap(m)).filter(|m| overlap(m) > 0) {
        return Some(m.handle);
    }
    let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let dist = |m: &Monitor| {
        let dx = (cx - cx.clamp(m.rect.left, m.rect.right)) as i64;
        let dy = (cy - cy.clamp(m.rect.top, m.rect.bottom)) as i64;
        dx * dx + dy * dy
    };
    monitors.iter().min_by_key(|m| dist(m)).map(|m| m.handle)
}
