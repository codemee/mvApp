//! 自繪的視窗標題列：系統標題列拿掉，改由主工具列兼任。
//!
//! - 最左邊是應用程式圖示（32×32，上下各留白 5），最右邊是最小化、最大化（還原）、關閉三顆鈕；
//! - 工具列的空白處可以拖曳視窗，雙按切換最大化。
//!
//! 視窗標題（工作列、Alt+Tab 看到的）仍然照常設定，只是不畫在視窗裡。
//! 視窗邊緣縮放與最大化鈕的貼齊版面見 `win_frame`；做法參考 FEditor 的 `docs/windows-titlebar.md`。

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, TextureHandle, Ui, ViewportCommand, vec2,
};

use crate::i18n::Tr;

/// 應用程式圖示的邊長。
const ICON_SIZE: f32 = 24.0;
/// 工具列（兼標題列）的高度：34 高的按鈕加上下各 4 的留白；圖示與其他按鈕都在這個高度裡垂直置中。
pub const BAR_HEIGHT: f32 = 42.0;
/// 視窗按鈕的寬度（高度與工具列同高，緊貼視窗上緣與右緣）。
const BUTTON_WIDTH: f32 = 46.0;
/// 關閉鈕滑鼠移上去的底色（Windows 慣用的紅色）。
const CLOSE_HOVER: Color32 = Color32::from_rgb(232, 17, 35);

/// 工具列最左邊的應用程式圖示。
///
/// 用 256 像素的大圖縮到這麼小，細線會糊掉；ico 裡有手工調過線條粗細的小尺寸，
/// 這裡依實際像素數挑最接近的原生尺寸，而且圖放在整數像素的位置，才不會被插值弄糊。
#[derive(Default)]
pub struct AppIcon {
    textures: HashMap<u32, TextureHandle>,
}

impl AppIcon {
    fn texture(&mut self, ctx: &egui::Context, px: u32) -> Option<&TextureHandle> {
        if !self.textures.contains_key(&px) {
            let bytes: &[u8] = match px {
                24 => include_bytes!("../assets/icon-24.png"),
                32 => include_bytes!("../assets/icon-32.png"),
                40 => include_bytes!("../assets/icon-40.png"),
                48 => include_bytes!("../assets/icon-48.png"),
                _ => include_bytes!("../assets/icon-64.png"),
            };
            let img = eframe::icon_data::from_png_bytes(bytes).ok()?;
            let color = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.rgba);
            let tex = ctx.load_texture(format!("app-icon-{px}"), color, egui::TextureOptions::LINEAR);
            self.textures.insert(px, tex);
        }
        self.textures.get(&px)
    }

    pub fn show(&mut self, ui: &mut Ui) {
        // 先配一個和工具列等高的格子，圖示再畫在正中央（直接 add 會貼著列的上緣）
        let (slot, _) = ui.allocate_exact_size(vec2(ICON_SIZE + 4.0, BAR_HEIGHT), Sense::hover());
        let ppp = ui.ctx().pixels_per_point();
        let wanted = (ICON_SIZE * ppp).round();
        // ico 裡有的原生尺寸：24、32、40、48、64；挑不小於需要像素數的最小一個
        let px = [24, 32, 40, 48, 64].into_iter().find(|&s| wanted <= s as f32).unwrap_or(64);
        let snap = |v: f32| (v * ppp).round() / ppp;
        let size = px as f32 / ppp;
        let min = Pos2::new(snap(slot.center().x - size / 2.0), snap(slot.center().y - size / 2.0));
        let rect = Rect::from_min_size(min, vec2(size, size));
        let ctx = ui.ctx().clone();
        if let Some(tex) = self.texture(&ctx, px) {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
        }
    }
}

/// 把 `rect`（整條工具列）登記成拖曳視窗的區域。要在工具列的其他元件**之前**呼叫，
/// 這樣按鈕在它上面，點到按鈕不會變成拖曳視窗。
pub fn drag_area(ui: &mut Ui, rect: Rect) {
    let response = ui.interact(rect, ui.scope_id().with("window_drag"), Sense::click_and_drag());
    let ctx = ui.ctx();
    if response.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized(ctx)));
    }
}

fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// 滑過去時的底色與圖形顏色（由呼叫端依目前配色提供）。
#[derive(Clone, Copy)]
pub struct Colors {
    /// 最小化、最大化鈕的懸停底色（淺灰）。
    pub hover: Color32,
    /// 圖形顏色。
    pub glyph: Color32,
}

/// 最小化、最大化（還原）、關閉三顆鈕。放在由右往左排的版面裡：先放的在最右邊，所以先畫關閉鈕。
pub fn buttons(ui: &mut Ui, colors: Colors, tr: Tr) {
    // 三顆鈕緊貼在一起（滑過去的底色填滿整格）
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let maximized = is_maximized(ui.ctx());
        if caption_button(ui, Kind::Close, tr.win_close(), colors).clicked() {
            // 走一般的關閉流程：有系統匣時會縮回系統匣
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        let (kind, tip) = if maximized { (Kind::Restore, tr.win_restore()) } else { (Kind::Maximize, tr.win_maximize()) };
        if caption_button(ui, kind, tip, colors).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        if caption_button(ui, Kind::Minimize, tr.win_minimize(), colors).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    });
}

fn caption_button(ui: &mut Ui, kind: Kind, tip: &str, colors: Colors) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON_WIDTH, BAR_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    if ui.is_rect_visible(rect) {
        // 最大化鈕上的滑鼠訊息由系統接手（為了貼齊版面選單），egui 看不到懸停，要問原生那邊
        let native_hover = matches!(kind, Kind::Maximize | Kind::Restore) && {
            crate::win_frame::set_max_button(rect, ui.ctx().pixels_per_point());
            crate::win_frame::max_button_hovered()
        };
        let hot = response.hovered() || response.is_pointer_button_down_on() || native_hover;
        let close_hot = kind == Kind::Close && hot;
        if hot {
            let fill = if close_hot { CLOSE_HOVER } else { colors.hover };
            // 和 Windows 的標題列一樣：底色填滿整格，沒有圓角
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
        }
        let color = if close_hot { Color32::WHITE } else { colors.glyph };
        draw_glyph(ui, kind, rect.center(), Stroke::new(1.0, color));
    }
    // 最大化鈕因為由系統接手，滑鼠停上去時這個提示不會出現（貼齊版面選單取代它）
    response.on_hover_text(tip)
}

/// 在 `c` 為中心的 10×10 範圍畫出圖形。座標取整數再加 0.5，1 像素的線才不會糊掉。
fn draw_glyph(ui: &Ui, kind: Kind, c: Pos2, stroke: Stroke) {
    let c = Pos2::new(c.x.round() + 0.5, c.y.round() + 0.5);
    let p = |dx: f32, dy: f32| Pos2::new(c.x + dx, c.y + dy);
    let painter = ui.painter();
    match kind {
        Kind::Minimize => {
            painter.line_segment([p(-5.0, 0.0), p(5.0, 0.0)], stroke);
        }
        Kind::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(10.0, 10.0)),
                CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Kind::Restore => {
            // 前面的方框，加上藏在它後面、露出右上角的那一個
            painter.rect_stroke(
                Rect::from_min_max(p(-5.0, -3.0), p(3.0, 5.0)),
                CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line(vec![p(-3.0, -3.0), p(-3.0, -5.0), p(5.0, -5.0), p(5.0, 3.0), p(3.0, 3.0)], stroke);
        }
        Kind::Close => {
            painter.line_segment([p(-5.0, -5.0), p(5.0, 5.0)], stroke);
            painter.line_segment([p(-5.0, 5.0), p(5.0, -5.0)], stroke);
        }
    }
}
