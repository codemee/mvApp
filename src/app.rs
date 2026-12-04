//! egui UI：工具列＋每個螢幕一個群組窗格，以圖示列出視窗，支援拖放搬移。
//!
//! 風格：Windows 11 Fluent 式的輕量扁平——中性底色、細框群組、標題嵌在框線上、
//! 內部白色清單區、灰色細線條圖示。鋼彈（淺色）／EVA 初號機（深色）的色彩只用在強調色。

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Stroke, ThemePreference, Vec2};

use crate::hotkey::{self, Hotkey};
use crate::i18n::{self, Lang, LangPref, Tr};
use crate::icons::IconCache;
use crate::monitors::{self, Monitor};
use crate::mover::{self, MoveError};
use crate::settings::Settings;
use crate::toolbar::{self, IconFn};
use crate::tray::{self, Tray};
#[cfg(windows)]
use crate::window_chrome;
use crate::windows_list::{self, WinInfo};

/// 工具列高度：Windows 的工具列兼任標題列（見 window_chrome）；macOS 使用原生標題列，工具列高度相同。
#[cfg(windows)]
const BAR_HEIGHT: f32 = window_chrome::BAR_HEIGHT;
#[cfg(target_os = "macos")]
const BAR_HEIGHT: f32 = 42.0;

const REFRESH: Duration = Duration::from_millis(600);
const ICON_SIZE: f32 = 40.0;
const CELL_W: f32 = 84.0;
const CELL_H: f32 = 84.0;

/// 窗格最小寬度；容不下所有螢幕並排時，改成上下排列。
const MIN_PANE_W: f32 = 300.0;
/// 上下排列時每個窗格的最小高度。
const MIN_PANE_H: f32 = 230.0;

/// 群組框上緣預留給「嵌在框線上的標題」的高度。
const TITLE_GAP: f32 = 9.0;
/// 群組框內距（上方較大，讓出標題位置）。
const GROUP_PAD: f32 = 10.0;
const GROUP_PAD_TOP: f32 = 16.0;
/// 內部白色清單區的內距。
const LIST_PAD: f32 = 6.0;
/// 窗格內除了清單內容區以外的固定高度（標題空隙＋兩層框的內距與框線）。
const CHROME_H: f32 = TITLE_GAP + GROUP_PAD_TOP + GROUP_PAD + LIST_PAD * 2.0 + 6.0;

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 配色。
struct Palette {
    /// 視窗底色（工具列、狀態列與其相同）。
    bg: Color32,
    /// 群組框底色。
    group: Color32,
    /// 細框線。
    border: Color32,
    /// 內部清單區底色。
    inner: Color32,
    text: Color32,
    /// 次要文字與工具列圖示。
    muted: Color32,
    /// 滑過時的底色。
    hover: Color32,
    /// 各螢幕的強調色（用在螢幕圖示）。
    accents: [Color32; 5],
    /// 拖放目標高亮。
    accent: Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            // 新世紀福音戰士 初號機：暗紫機體 + 螢光綠，搭配二號機橘紅、零號機黃
            Palette {
                bg: rgb(0x16121F),
                group: rgb(0x1E1830),
                border: rgb(0x3B2F58),
                inner: rgb(0x120E1B),
                text: rgb(0xE8E4F2),
                muted: rgb(0xA89FC0),
                hover: rgb(0x2D2446),
                accents: [rgb(0x7CFF3A), rgb(0xFF7A1A), rgb(0xB57CFF), rgb(0xFF3B4E), rgb(0xFFD60A)],
                accent: rgb(0x7CFF3A),
            }
        } else {
            // 鋼彈 RX-78-2：機體白 + 藍，搭配紅、黃與膝甲灰
            Palette {
                bg: rgb(0xF4F5F7),
                group: rgb(0xEDEFF3),
                border: rgb(0xD3D8E0),
                inner: rgb(0xFFFFFF),
                text: rgb(0x1F2937),
                muted: rgb(0x5F6B7A),
                hover: rgb(0xE1E5EB),
                accents: [rgb(0x1C4E9C), rgb(0xC8102E), rgb(0xE0A100), rgb(0x5B6573), rgb(0x2F7AC9)],
                accent: rgb(0x1C4E9C),
            }
        }
    }

    fn monitor_accent(&self, i: usize) -> Color32 {
        self.accents[i % self.accents.len()]
    }
}

/// 套用樣式：細框線、圓角、依配色設定底色（淺色、深色各設定一次）。
fn apply_styles(ctx: &egui::Context) {
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        let pal = Palette::new(dark);
        ctx.style_mut_of(theme, |s| {
            let v = &mut s.visuals;
            v.override_text_color = Some(pal.text);
            v.panel_fill = pal.bg;
            v.extreme_bg_color = pal.inner;
            v.window_fill = pal.group;
            v.selection.bg_fill = mix(pal.group, pal.accent, 0.30);
            v.selection.stroke = Stroke::new(1.0, pal.accent);
            let w = &mut v.widgets;
            // 面板之間的分隔線
            w.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
            for ws in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                ws.expansion = 0.0;
                ws.corner_radius = egui::CornerRadius::same(6);
            }
            // 拖曳時，放置區會改用這兩組樣式重畫：一般狀態與靜止時相同，
            // 可放置且游標在上方時，換成強調色外框與淡淡的強調色底，作為回饋。
            w.inactive.bg_fill = pal.group;
            w.inactive.weak_bg_fill = pal.group;
            w.inactive.bg_stroke = Stroke::new(1.0, pal.border);
            w.hovered.bg_stroke = Stroke::new(1.0, pal.border);
            w.active.bg_fill = mix(pal.group, pal.accent, 0.12);
            w.active.weak_bg_fill = w.active.bg_fill;
            w.active.bg_stroke = Stroke::new(1.5, pal.accent);
        });
    }
}

/// 拖放的 payload：視窗 HWND。
struct DragWin(isize);

/// 狀態列顯示的內容（以資料保存，語言切換時才能即時重新翻譯）。
enum Status {
    Hint,
    Moved { title: String, to: usize },
    Failed(MoveError),
    /// 啟動時註冊快捷鍵失敗（多半被其他程式佔用）。
    HotkeyStartupFailed(Hotkey),
    HotkeyChanged(Hotkey),
    /// macOS：尚未授權「輔助使用」，列不出也搬不動其他程式的視窗。
    #[cfg(target_os = "macos")]
    NeedAccessibility,
}

/// 快捷鍵設定面板上的錯誤提示。
#[derive(Clone, Copy)]
enum HotkeyMsg {
    NeedModifier,
    /// 常用的編輯／系統快捷鍵（如 Ctrl+C），設成全域快捷鍵會讓其他程式失效。
    Common(Hotkey),
    InUse(Hotkey),
}

pub struct App {
    monitors: Vec<Monitor>,
    windows: Vec<WinInfo>,
    icons: IconCache,
    last: Instant,
    status: Status,
    settings: Settings,
    system_lang: Lang,
    title_lang: Option<Lang>,
    /// 系統匣；建立失敗時為 None（此時直接顯示主視窗，且關閉視窗＝結束程式）。
    tray: Option<Tray>,
    /// 已執行的啟動影格數（用來在 eframe 顯示視窗之後把它藏起來）。
    startup_frames: u8,
    /// 快捷鍵設定面板是否展開。
    hotkey_panel: bool,
    /// 正在錄製新的快捷鍵（此時全域快捷鍵會暫時取消註冊，否則按下舊組合會被攔截）。
    capturing: bool,
    /// 工具列最左邊的應用程式圖示（含各尺寸的 texture 快取）。
    #[cfg(windows)]
    app_icon: window_chrome::AppIcon,
    /// 錄製中上一次偵測到的實際按鍵狀態（判斷「剛按下」用）。
    key_state: hotkey::KeyState,
    hotkey_msg: Option<HotkeyMsg>,
}

impl App {
    pub fn new(ctx: &egui::Context, icon_png: &[u8]) -> Self {
        apply_styles(ctx);
        let settings = Settings::load();
        // macOS：尚未授權「輔助使用」時請系統跳出授權提示
        #[cfg(target_os = "macos")]
        windows_list::request_accessibility();
        ctx.set_theme(settings.theme);
        let system_lang = i18n::system_lang();
        let tr = Tr(settings.lang.resolve(system_lang));
        let tray = match Tray::new(ctx, icon_png, tr) {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("無法建立系統匣圖示：{e}");
                tray::show_main(); // 沒有系統匣就直接顯示視窗，避免使用者找不到程式
                None
            }
        };
        hotkey::start(ctx);
        let status = if hotkey::set(Some(settings.hotkey)) {
            Status::Hint
        } else {
            Status::HotkeyStartupFailed(settings.hotkey)
        };
        let mut a = App {
            monitors: Vec::new(),
            windows: Vec::new(),
            icons: IconCache::default(),
            last: Instant::now(),
            status,
            settings,
            system_lang,
            title_lang: None,
            tray,
            startup_frames: 0,
            hotkey_panel: false,
            capturing: false,
            #[cfg(windows)]
            app_icon: window_chrome::AppIcon::default(),
            key_state: [false; 256],
            hotkey_msg: None,
        };
        a.refresh();
        a
    }

    fn begin_capture(&mut self) {
        self.capturing = true;
        self.hotkey_msg = None;
        self.key_state = hotkey::snapshot();
        hotkey::set(None);
    }

    /// 結束錄製（取消或離開）並恢復原本的快捷鍵，同時清掉錄製時的錯誤提示。
    fn cancel_capture(&mut self) {
        if self.capturing {
            self.capturing = false;
            hotkey::set(Some(self.settings.hotkey));
        }
        self.hotkey_msg = None;
    }

    /// 套用新的快捷鍵；註冊失敗（被佔用）時維持舊的。
    fn apply_hotkey(&mut self, hk: Hotkey) {
        self.capturing = false;
        if hotkey::set(Some(hk)) {
            self.settings.hotkey = hk;
            self.settings.save();
            self.hotkey_msg = None;
            self.status = Status::HotkeyChanged(hk);
        } else {
            hotkey::set(Some(self.settings.hotkey));
            self.hotkey_msg = Some(HotkeyMsg::InUse(hk));
        }
    }

    /// 錄製中：取得下一個按下的組合鍵。
    fn poll_capture(&mut self, ctx: &egui::Context) {
        if !self.capturing {
            return;
        }
        let hit = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        if matches!(hit, Some((egui::Key::Escape, m)) if !m.any()) {
            self.cancel_capture();
            return;
        }
        // 每個影格都要查詢（即使 egui 已收到按鍵）才能維持「上一次狀態」的記錄。
        // 這是補強：egui-winit 會把 Ctrl+X/C/V 轉成剪貼簿事件、且剪貼簿沒內容時連事件都沒有，
        // 光靠 egui 的按鍵事件會漏掉這幾組。
        let polled = hotkey::poll_pressed(&mut self.key_state);
        let from_egui = hit.and_then(|(k, m)| Hotkey::from_egui(k, m));
        // macOS 的 Cmd+C/V/X 不會產生按鍵事件，且全域快捷鍵依實體按鍵位置註冊，所以以直接查詢的結果為主
        #[cfg(target_os = "macos")]
        let found = polled.or(from_egui);
        #[cfg(windows)]
        let found = from_egui.or(polled);
        let Some(hk) = found else { return };
        if !hk.is_valid() {
            self.hotkey_msg = Some(HotkeyMsg::NeedModifier);
        } else if hk.is_common() {
            self.hotkey_msg = Some(HotkeyMsg::Common(hk));
        } else {
            self.apply_hotkey(hk);
        }
    }

    fn lang(&self) -> Lang {
        self.settings.lang.resolve(self.system_lang)
    }

    fn refresh(&mut self) {
        self.monitors = monitors::list();
        self.windows = windows_list::list();
        // macOS 要先授權「輔助使用」才能操作其他程式的視窗；授權後自動回到一般提示
        #[cfg(target_os = "macos")]
        {
            let trusted = windows_list::accessibility_trusted();
            if !trusted {
                self.status = Status::NeedAccessibility;
            } else if matches!(self.status, Status::NeedAccessibility) {
                self.status = Status::Hint;
            }
        }
        self.system_lang = i18n::system_lang();
        let alive: std::collections::HashSet<isize> = self.windows.iter().map(|w| w.hwnd).collect();
        self.icons.retain(|h| alive.contains(&h));
        self.last = Instant::now();
    }
}

/// 畫小螢幕圖示（細線外框＋底座）於 `rect`。
fn paint_monitor_glyph(p: &egui::Painter, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let body = egui::Rect::from_min_max(rect.min + Vec2::new(1.0, 1.0), egui::pos2(rect.right() - 1.0, rect.bottom() - 4.0));
    p.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Inside);
    let cx = rect.center().x;
    p.line_segment([egui::pos2(cx, body.bottom()), egui::pos2(cx, rect.bottom() - 1.5)], stroke);
    p.line_segment([egui::pos2(cx - 4.0, rect.bottom() - 1.0), egui::pos2(cx + 4.0, rect.bottom() - 1.0)], stroke);
}

/// 畫一個螢幕窗格：細框群組（標題嵌在框線上）＋內部白色清單區（內含視窗圖示）。
#[allow(clippy::too_many_arguments)]
fn monitor_pane(
    ui: &mut egui::Ui,
    index: usize,
    m: &Monitor,
    pane_w: f32,
    pane_h: f32,
    windows: &[WinInfo],
    icons: &mut IconCache,
    pal: &Palette,
    tr: Tr,
    focus: &mut Option<isize>,
    moves: &mut Vec<(isize, usize)>,
) {
    let accent = pal.monitor_accent(index);
    let layout = egui::Layout::top_down(egui::Align::Min);
    ui.allocate_ui_with_layout(Vec2::new(pane_w, pane_h), layout, |ui| {
        ui.set_width(pane_w);
        ui.add_space(TITLE_GAP);

        let zone_h = (pane_h - CHROME_H).max(60.0);
        let group_w = pane_w - GROUP_PAD * 2.0 - 2.0;
        let list_w = group_w - LIST_PAD * 2.0 - 2.0;

        // 群組框：細框線、圓角；上方內距較大，讓出標題的位置
        let group = egui::Frame::new()
            .fill(pal.group)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(8)
            .inner_margin(egui::Margin {
                left: GROUP_PAD as i8,
                right: GROUP_PAD as i8,
                top: GROUP_PAD_TOP as i8,
                bottom: GROUP_PAD as i8,
            });
        let (inner, dropped) = ui.dnd_drop_zone::<DragWin, ()>(group, |ui| {
            ui.set_width(group_w);
            // 內部白色清單區
            egui::Frame::new()
                .fill(pal.inner)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(6)
                .inner_margin(LIST_PAD)
                .show(ui, |ui| {
                    ui.set_width(list_w);
                    ui.set_min_height(zone_h);
                    egui::ScrollArea::vertical()
                        .id_salt(("pane", index))
                        .auto_shrink([false, false])
                        .max_width(list_w)
                        .max_height(zone_h)
                        .show(ui, |ui| {
                            let wins: Vec<&WinInfo> = windows.iter().filter(|w| w.monitor == m.handle).collect();
                            let step = CELL_W + ui.spacing().item_spacing.x;
                            let cols = (((list_w - 20.0) / step).floor() as usize).max(1);
                            for row in wins.chunks(cols) {
                                ui.horizontal(|ui| {
                                    for &w in row {
                                        window_cell(ui, w, icons, pal, tr, focus);
                                    }
                                });
                            }
                        });
                });
        });

        // 標題嵌在上緣框線上：先用視窗底色蓋住那一段框線，再畫圖示與文字
        let r = inner.response.rect;
        let title = tr.monitor_title(index + 1, m.primary, m.rect.width(), m.rect.height());
        let galley = ui.painter().layout_no_wrap(title, egui::FontId::proportional(13.0), pal.text);
        let glyph = Vec2::new(18.0, 14.0);
        let pad = 6.0;
        let total = Vec2::new(glyph.x + 6.0 + galley.size().x, galley.size().y.max(glyph.y));
        let origin = egui::pos2(r.left() + 14.0, r.top() - total.y / 2.0);
        let title_rect = egui::Rect::from_min_size(origin, total);
        let p = ui.painter();
        p.rect_filled(title_rect.expand2(Vec2::new(pad, 0.0)), 0.0, pal.bg);
        let glyph_rect = egui::Rect::from_min_size(
            egui::pos2(origin.x, origin.y + (total.y - glyph.y) / 2.0),
            glyph,
        );
        paint_monitor_glyph(p, glyph_rect, accent);
        let text_pos = egui::pos2(origin.x + glyph.x + 6.0, origin.y + (total.y - galley.size().y) / 2.0);
        p.galley(text_pos, galley, pal.text);
        ui.interact(title_rect, ui.scope_id().with(("monitor-title", index)), egui::Sense::hover())
            .on_hover_text(tr.monitor_tip(&m.name, m.dpi));

        if let Some(p) = dropped {
            let from = windows.iter().find(|w| w.hwnd == p.0).map(|w| w.monitor);
            if from != Some(m.handle) {
                moves.push((p.0, index));
            }
        }
    });
}

/// 一個可拖曳的視窗圖示格（滑過時有淺色圓角底）。
fn window_cell(ui: &mut egui::Ui, w: &WinInfo, icons: &mut IconCache, pal: &Palette, tr: Tr, focus: &mut Option<isize>) {
    let id = ui.scope_id().with(("win", w.hwnd));
    let r = ui.dnd_drag_source(id, DragWin(w.hwnd), |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(CELL_W, CELL_H), egui::Sense::hover());
        if ui.rect_contains_pointer(rect) {
            ui.painter().rect_filled(rect, 8.0, pal.hover);
        }
        let painter = ui.painter_at(rect);
        let icon_rect = egui::Rect::from_center_size(
            rect.center_top() + Vec2::new(0.0, 6.0 + ICON_SIZE / 2.0),
            Vec2::splat(ICON_SIZE),
        );
        match icons.get(ui.ctx(), w.hwnd, &w.exe_path) {
            Some(t) => {
                painter.image(
                    t.id(),
                    icon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                painter.rect_filled(icon_rect, 6.0, Color32::from_gray(120));
            }
        }
        let color = if w.minimized { mix(pal.text, pal.inner, 0.55) } else { pal.text };
        // 標題最多兩行，超出以「…」結尾
        let mut job = egui::text::LayoutJob::simple(
            w.title.clone(),
            egui::FontId::proportional(11.0),
            color,
            CELL_W - 8.0,
        );
        job.wrap.max_rows = 2;
        job.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(job);
        painter.galley(egui::pos2(rect.left() + 4.0, icon_rect.bottom() + 4.0), galley, color);
    });
    let resp = r.response.on_hover_text(format!(
        "{}\n{}{}",
        w.title,
        w.exe_name(),
        if w.minimized { tr.minimized() } else { "" }
    ));
    if resp.clicked() {
        *focus = Some(w.hwnd);
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe 會在第一幀畫完後強制顯示視窗，所以要等到第二幀才能縮回系統匣；
        // 立刻要求重繪，讓視窗閃現的時間降到最短。
        if self.startup_frames < 2 {
            self.startup_frames += 1;
            if self.startup_frames == 2 && self.tray.is_some() {
                tray::hide_main();
            } else {
                ctx.request_repaint();
            }
        }
        // 拖曳期間不重新整理，避免清單抖動
        if !egui::DragAndDrop::has_any_payload(ctx) && self.last.elapsed() >= REFRESH {
            self.refresh();
        }
        // 按 Esc 等同按關閉鈕（走下面同一條關閉流程：有系統匣時縮回系統匣）。
        // 錄製快捷鍵時 Esc 是「取消錄製」、拖曳視窗圖示時 Esc 是「取消拖曳」，這兩種情況不關視窗。
        if self.startup_frames >= 2
            && !self.capturing
            && !egui::DragAndDrop::has_any_payload(ctx)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // 按下關閉：有系統匣時改為縮回系統匣（從系統匣選單結束時則放行）
        if self.tray.is_some()
            && !tray::quit_requested()
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel_capture();
            tray::hide_main();
        }
        // 錄製中視窗失去焦點就放棄，避免全域快捷鍵一直處於取消註冊的狀態
        if self.capturing && !ctx.input(|i| i.focused) {
            self.cancel_capture();
        }
        // 語言改變時更新視窗標題與系統匣文字
        let lang = self.lang();
        if self.title_lang != Some(lang) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(Tr(lang).app_title()));
            if let Some(t) = &self.tray {
                t.set_lang(Tr(lang));
            }
            self.title_lang = Some(lang);
        }
        // 錄製快捷鍵時以直接查詢按鍵狀態的方式偵測，需要較頻繁的更新才不會漏掉很短的按鍵
        if self.capturing {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        ctx.request_repaint_after(REFRESH);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut moves: Vec<(isize, usize)> = Vec::new();
        let mut focus: Option<isize> = None;
        let mut refresh_now = false;
        let tr = Tr(self.lang());
        let pal = Palette::new(ui.visuals().dark_mode);
        self.poll_capture(ui.ctx());
        let mut toggle_hotkey_panel = false;
        let mut start_capture = false;
        let mut reset_hotkey = false;

        // 工具列兼任標題列：最左是應用程式圖示，接著是重新整理；
        // 右側依序為快捷鍵設定、語言與配色（兩個扁平三態單鍵，點一下切換到下一個狀態），最右是最小化／最大化／關閉
        let mut new_settings = self.settings;
        egui::Panel::top("toolbar")
            // 工具列下方不畫分隔線（畫面較簡潔）；高度固定，也不需要拖曳調整
            .show_separator_line(false)
            .resizable(false)
            // 高度 42（圖示 32＋上下各留白 5），按鈕 34×34 在其中垂直置中；同組按鈕間距 4。
            // 上、下、右內距為 0，讓視窗按鈕緊貼視窗的上緣與右緣；只有左側留 4。
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(egui::Margin { left: 4, right: if cfg!(windows) { 0 } else { 4 }, top: 0, bottom: 0 }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // 整條工具列登記成拖曳視窗的區域；要在其他元件之前登記，按鈕疊在上面才不會變成拖曳
                #[cfg(windows)]
                {
                    let bar = egui::Rect::from_min_size(ui.max_rect().min, Vec2::new(ui.available_width(), BAR_HEIGHT));
                    window_chrome::drag_area(ui, bar);
                }
                let row = Vec2::new(ui.available_width(), BAR_HEIGHT);
                ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    #[cfg(windows)]
                    self.app_icon.show(ui);
                    let rn = toolbar::RADIUS_NORMAL;
                    if toolbar::icon_button(ui, tr.refresh(), toolbar::icon_refresh, rn, pal.muted, pal.bg, pal.hover) {
                        refresh_now = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // 右到左：先放視窗按鈕（最右），再放配色、語言、快捷鍵設定
                        #[cfg(windows)]
                        {
                            let colors = window_chrome::Colors { hover: pal.hover, glyph: pal.text };
                            window_chrome::buttons(ui, colors, tr);
                        }
                        ui.add_space(4.0);

                        let (icon, tip, next): (IconFn, &str, ThemePreference) = match self.settings.theme {
                            ThemePreference::System => (toolbar::icon_system, tr.theme_system(), ThemePreference::Light),
                            ThemePreference::Light => (toolbar::icon_sun, tr.theme_light(), ThemePreference::Dark),
                            ThemePreference::Dark => (toolbar::icon_moon, tr.theme_dark(), ThemePreference::System),
                        };
                        let tip = format!("{tip}{}", tr.cycle_hint());
                        let rs = toolbar::RADIUS_STATE;
                        if toolbar::icon_button(ui, &tip, icon, rs, pal.muted, pal.bg, pal.hover) {
                            new_settings.theme = next;
                        }

                        let (icon, tip, next): (IconFn, &str, LangPref) = match self.settings.lang {
                            LangPref::System => (toolbar::icon_globe, tr.lang_system(), LangPref::Zh),
                            LangPref::Zh => (toolbar::icon_zh, tr.lang_zh(), LangPref::En),
                            LangPref::En => (toolbar::icon_en, tr.lang_en(), LangPref::System),
                        };
                        let tip = format!("{tip}{}", tr.cycle_hint());
                        if toolbar::icon_button(ui, &tip, icon, rs, pal.muted, pal.bg, pal.hover) {
                            new_settings.lang = next;
                        }

                        // 快捷鍵設定（展開面板的切換鈕）：與語言、配色同一組，排在語言左邊
                        let open = self.hotkey_panel;
                        let rn = toolbar::RADIUS_NORMAL;
                        if toolbar::icon_button_ex(ui, tr.hotkey_tip(), toolbar::icon_keyboard, rn, pal.muted, pal.bg, pal.hover, open) {
                            toggle_hotkey_panel = true;
                        }
                        // 與左側（重新整理）區隔的分隔線
                        toolbar::separator(ui, pal.border);
                    });
                });
            });
        if toggle_hotkey_panel {
            self.hotkey_panel = !self.hotkey_panel;
            if !self.hotkey_panel {
                self.cancel_capture();
            }
        }
        // 快捷鍵設定面板：浮在主視窗內容上方、靠右對齊工具列下緣，不佔用版面
        if self.hotkey_panel {
            // 寬度依內容決定；只有錯誤提示這類長文字才會在此上限換行
            let max_w = (ui.ctx().content_rect().width() - 40.0).clamp(160.0, 240.0);
            egui::Area::new(ui.scope_id().with("hotkey_popup"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-8.0, 46.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(pal.group)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(max_w);
                            // 第一行：說明文字
                            ui.label(egui::RichText::new(tr.hotkey_label()).size(13.0));
                            // 第二行：快捷鍵按鈕＋還原圖示
                            ui.horizontal(|ui| {
                                // 以最高的元件（34 高的圖示按鈕）為列高，讓兩者垂直置中對齊
                                ui.set_min_height(34.0);
                                let (text, color) = if self.capturing {
                                    (tr.hotkey_recording().to_owned(), pal.accent)
                                } else {
                                    (self.settings.hotkey.label(), pal.text)
                                };
                                let key_btn = egui::Button::new(egui::RichText::new(text).size(13.0).strong().color(color))
                                    .min_size(Vec2::new(130.0, 30.0))
                                    .stroke(Stroke::new(1.0, if self.capturing { pal.accent } else { pal.border }));
                                if ui.add(key_btn).on_hover_text(tr.hotkey_change_tip()).clicked() && !self.capturing {
                                    start_capture = true;
                                }
                                // 還原預設：圈圈箭頭圖示；已是預設值時圖示變淡且點了不做事
                                let is_default = self.settings.hotkey == hotkey::DEFAULT;
                                let fg = if is_default { mix(pal.muted, pal.group, 0.6) } else { pal.muted };
                                let tip = tr.hotkey_reset_tip(&hotkey::DEFAULT.label());
                                let rn = toolbar::RADIUS_NORMAL;
                                if toolbar::icon_button(ui, &tip, toolbar::icon_reset, rn, fg, pal.group, pal.hover) && !is_default {
                                    reset_hotkey = true;
                                }
                            });
                            match self.hotkey_msg {
                                Some(HotkeyMsg::NeedModifier) => {
                                    let t = egui::RichText::new(tr.hotkey_need_modifier()).size(12.0).color(pal.accents[1]);
                                    ui.label(t);
                                }
                                Some(HotkeyMsg::Common(hk)) => {
                                    let t = egui::RichText::new(tr.hotkey_common(&hk.label())).size(12.0).color(pal.accents[1]);
                                    ui.label(t);
                                }
                                Some(HotkeyMsg::InUse(hk)) => {
                                    let t = egui::RichText::new(tr.hotkey_in_use(&hk.label())).size(12.0).color(pal.accents[1]);
                                    ui.label(t);
                                }
                                None => {}
                            }
                        });
                });
        }
        if start_capture {
            self.begin_capture();
        }
        if reset_hotkey {
            self.cancel_capture();
            self.apply_hotkey(hotkey::DEFAULT);
        }
        if refresh_now {
            self.last = Instant::now() - REFRESH;
        }
        // 快捷鍵由面板（apply_hotkey）自行更新；工具列開頭複製的 new_settings 帶的是舊值，不能拿來蓋回去
        new_settings.hotkey = self.settings.hotkey;
        if new_settings != self.settings {
            if new_settings.theme != self.settings.theme {
                ui.ctx().set_theme(new_settings.theme);
            }
            self.settings = new_settings;
            self.settings.save();
        }

        let status_text = match &self.status {
            Status::Hint => tr.hint().to_owned(),
            Status::Moved { title, to } => tr.moved(title, *to),
            Status::Failed(e) => tr.move_failed(e),
            Status::HotkeyStartupFailed(hk) => tr.hotkey_startup_failed(&hk.label()),
            Status::HotkeyChanged(hk) => tr.hotkey_changed(&hk.label()),
            #[cfg(target_os = "macos")]
            Status::NeedAccessibility => tr.need_accessibility().to_owned(),
        };
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(status_text).size(12.0).color(pal.muted));
            });

        let Self { monitors, windows, icons, .. } = self;
        egui::CentralPanel::default()
            // 上方不留內距：與工具列之間的距離由群組標題的預留空間（TITLE_GAP）決定，才不會空白過大
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 4 }))
            .show(ui, |ui| {
                if monitors.is_empty() {
                    ui.label(tr.no_monitor());
                    return;
                }
                let n = monitors.len();
                let gap = ui.spacing().item_spacing.x;
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                let side_by_side = avail_w >= n as f32 * MIN_PANE_W + gap * (n as f32 - 1.0);

                if side_by_side {
                    // 左右並排，窗格等寬
                    let pane_w = (avail_w - gap * (n as f32 - 1.0)) / n as f32;
                    ui.horizontal_top(|ui| {
                        for (i, m) in monitors.iter().enumerate() {
                            monitor_pane(ui, i, m, pane_w, avail_h, windows, icons, &pal, tr, &mut focus, &mut moves);
                        }
                    });
                } else {
                    // 視窗太窄：上下排列，整體可捲動
                    let gap_v = ui.spacing().item_spacing.y;
                    let pane_h = ((avail_h - gap_v * (n as f32 - 1.0)) / n as f32).max(MIN_PANE_H);
                    egui::ScrollArea::vertical().id_salt("panes").auto_shrink([false, false]).show(ui, |ui| {
                        let pane_w = (ui.available_width() - 4.0).max(160.0);
                        for (i, m) in monitors.iter().enumerate() {
                            monitor_pane(ui, i, m, pane_w, pane_h, windows, icons, &pal, tr, &mut focus, &mut moves);
                        }
                    });
                }
            });

        let mut changed = false;
        if let Some(h) = focus {
            windows_list::focus(h);
        }
        for (hwnd, idx) in moves {
            let name = self.windows.iter().find(|w| w.hwnd == hwnd).map(|w| w.title.clone());
            self.status = match mover::move_window(hwnd, &self.monitors[idx], &self.monitors) {
                Ok(()) => Status::Moved { title: name.unwrap_or_default(), to: idx + 1 },
                Err(e) => Status::Failed(e),
            };
            changed = true;
        }
        if changed {
            self.refresh();
        }
    }
}
