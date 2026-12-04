//! 取得應用程式圖示並轉成 egui texture（含快取）。圖示取自應用程式 bundle，
//! 與 Dock、Finder 看到的是同一個。

use std::collections::HashMap;
use std::ptr::null_mut;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

const PX: usize = 128;

/// 渲染成 RGBA（straight alpha）。
fn fetch_icon(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    if path.is_empty() {
        return None;
    }
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    unsafe {
        let rep: Retained<NSBitmapImageRep> = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            null_mut(),
            PX as isize,
            PX as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            (PX * 4) as isize,
            32,
        )?;
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(PX as f64, PX as f64)));
        NSGraphicsContext::restoreGraphicsState_class();
        let data = NSBitmapImageRep::bitmapData(&rep);
        if data.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data, PX * PX * 4);
        // 位元圖為預乘 alpha；egui 的 from_rgba_unmultiplied 需要還原
        let mut px = bytes.to_vec();
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a != 0 && a != 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Some((PX, PX, px))
    }
}

/// 測試用：不建立 texture，僅確認能取得圖示像素。
#[cfg(test)]
pub fn probe(_hwnd: isize, exe: &str) -> bool {
    fetch_icon(exe).is_some()
}

/// 以視窗代號為 key 的 texture 快取。
#[derive(Default)]
pub struct IconCache {
    map: HashMap<isize, Option<TextureHandle>>,
}

impl IconCache {
    pub fn get(&mut self, ctx: &egui::Context, hwnd: isize, exe: &str) -> Option<TextureHandle> {
        self.map
            .entry(hwnd)
            .or_insert_with(|| {
                let (w, h, px) = fetch_icon(exe)?;
                let img = ColorImage::from_rgba_unmultiplied([w, h], &px);
                Some(ctx.load_texture(format!("icon-{hwnd}"), img, TextureOptions::LINEAR))
            })
            .clone()
    }

    /// 移除已不存在視窗的快取。
    pub fn retain(&mut self, alive: impl Fn(isize) -> bool) {
        self.map.retain(|k, _| alive(*k));
    }
}

