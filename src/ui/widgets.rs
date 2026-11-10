//! Shared UI pieces: theme colours, cover cards with background thumbnail loading, chips, and
//! a small helper for running slow work (network lookups) off the UI thread.

use crate::ctx::CoreRef;
use crossbeam_channel::{unbounded, Receiver, Sender};
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1c);
pub const PANEL: Color32 = Color32::from_rgb(0x1a, 0x1d, 0x25);
pub const CARD: Color32 = Color32::from_rgb(0x23, 0x27, 0x31);
pub const LINE: Color32 = Color32::from_rgb(0x2e, 0x33, 0x40);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xe9, 0xef);
pub const MUTED: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xad);
pub const ACCENT: Color32 = Color32::from_rgb(0xf0, 0xa3, 0x3a);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x5a, 0x40, 0x1c);
pub const GOOD: Color32 = Color32::from_rgb(0x5c, 0xc9, 0x8a);
pub const BAD: Color32 = Color32::from_rgb(0xe5, 0x6b, 0x6b);

pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x10, 0x12, 0x17);
    v.faint_bg_color = Color32::from_rgb(0x1c, 0x1f, 0x27);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2d, 0x32, 0x3e);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x2d, 0x32, 0x3e);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_DIM);
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    v.widgets.active.bg_fill = ACCENT_DIM;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(6);
    }
    v.window_corner_radius = CornerRadius::same(10);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        use egui::TextStyle::*;
        s.text_styles.insert(Heading, FontId::proportional(22.0));
        s.text_styles.insert(Body, FontId::proportional(14.5));
        s.text_styles.insert(Button, FontId::proportional(14.0));
        s.text_styles.insert(Small, FontId::proportional(12.0));
    });
}

// ------------------------------------------------------------------ thumbnails

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThumbKey {
    Book(i64),
    /// A series, with the book whose cover stands in when the series has no artwork of its own.
    Series(i64, Option<i64>),
}

enum Slot {
    Loading,
    Ready(TextureHandle, u64),
    Missing,
}

pub struct Thumbs {
    map: HashMap<ThumbKey, Slot>,
    tx: Sender<ThumbKey>,
    rx: Receiver<(ThumbKey, Option<egui::ColorImage>)>,
    frame: u64,
    version: u64,
}

fn load_color_image(path: &Path) -> Option<egui::ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

fn book_thumb(core: &CoreRef, id: i64) -> Option<egui::ColorImage> {
    let p = crate::imaging::book_thumb_path(&core.data_dir, id);
    if !p.exists() {
        let b = crate::repo::book(&core.db, id)?;
        let lib = crate::repo::library(&core.db, b.library_id)?;
        let mut src = crate::formats::open(Path::new(&b.path)).ok()?;
        crate::scanner::make_book_thumbnail(core, &lib, id, Path::new(&b.path), src.as_mut(), false);
    }
    load_color_image(&p)
}

impl Thumbs {
    pub fn new(core: CoreRef, ctx: egui::Context) -> Thumbs {
        let (tx, req_rx) = unbounded::<ThumbKey>();
        let (res_tx, rx) = unbounded();
        for _ in 0..3 {
            let req_rx = req_rx.clone();
            let res_tx = res_tx.clone();
            let core = core.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                while let Ok(key) = req_rx.recv() {
                    let img = match key {
                        ThumbKey::Book(id) => book_thumb(&core, id),
                        ThumbKey::Series(sid, cover) => {
                            let p = crate::imaging::series_thumb_path(&core.data_dir, sid);
                            load_color_image(&p).or_else(|| cover.and_then(|b| book_thumb(&core, b)))
                        }
                    };
                    if res_tx.send((key, img)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Thumbs { map: HashMap::new(), tx, rx, frame: 0, version: 0 }
    }

    /// Call once per frame: uploads finished thumbnails and evicts old ones.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let mut n = 0;
        while let Ok((key, img)) = self.rx.try_recv() {
            let slot = match img {
                Some(ci) => Slot::Ready(ctx.load_texture(format!("thumb-{key:?}-{}", self.version), ci, egui::TextureOptions::LINEAR), self.frame),
                None => Slot::Missing,
            };
            self.map.insert(key, slot);
            n += 1;
            if n > 40 {
                break;
            }
        }
        if self.map.len() > 900 {
            let cutoff = self.frame.saturating_sub(600);
            self.map.retain(|_, s| !matches!(s, Slot::Ready(_, used) if *used < cutoff));
        }
    }

    pub fn get(&mut self, key: ThumbKey) -> Option<TextureHandle> {
        match self.map.get_mut(&key) {
            Some(Slot::Ready(t, used)) => {
                *used = self.frame;
                Some(t.clone())
            }
            Some(_) => None,
            None => {
                self.map.insert(key, Slot::Loading);
                let _ = self.tx.send(key);
                None
            }
        }
    }

    /// Forgets cached thumbnails (after a cover changed).
    pub fn invalidate(&mut self) {
        self.version += 1;
        self.map.clear();
    }
}

// ------------------------------------------------------------------ cards

pub struct CardInfo<'a> {
    pub key: ThumbKey,
    pub title: &'a str,
    pub subtitle: &'a str,
    /// 0..=1 reading progress; None hides the bar.
    pub progress: Option<f32>,
    pub badge: Option<String>,
    pub done: bool,
}

pub fn truncated(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: FontId::proportional(size), color, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.fonts(|f| f.layout_job(job))
}

fn placeholder(ui: &Ui, rect: Rect, title: &str) {
    let h = title.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = crate::imaging::hsv((h % 360) as f32 / 360.0, 0.35, 0.35);
    ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(r, g, b));
    let initials: String = title.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initials.to_uppercase(), FontId::proportional(rect.width() / 4.0), Color32::from_white_alpha(140));
}

/// Draws an image so it covers `rect` (cropping the overflow) with rounded corners.
pub fn paint_cover(ui: &Ui, tex: &TextureHandle, rect: Rect) {
    let [w, h] = tex.size();
    let (w, h) = (w as f32, h as f32);
    let want = rect.width() / rect.height();
    let have = w / h;
    let uv = if have > want {
        let f = want / have;
        Rect::from_min_max(Pos2::new((1.0 - f) / 2.0, 0.0), Pos2::new((1.0 + f) / 2.0, 1.0))
    } else {
        let f = have / want;
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, f.min(1.0)))
    };
    egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size())).uv(uv).corner_radius(6).paint_at(ui, rect);
}

pub const CARD_W: f32 = 148.0;
pub const CARD_COVER_H: f32 = 222.0;
pub const CARD_H: f32 = CARD_COVER_H + 44.0;

pub fn card(ui: &mut Ui, thumbs: &mut Thumbs, info: &CardInfo) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let cover = Rect::from_min_size(rect.min, Vec2::new(CARD_W, CARD_COVER_H));
    match thumbs.get(info.key) {
        Some(t) => paint_cover(ui, &t, cover),
        None => placeholder(ui, cover, info.title),
    }
    if resp.hovered() {
        ui.painter().rect_stroke(cover.expand(1.0), CornerRadius::same(7), Stroke::new(2.0_f32, ACCENT), StrokeKind::Outside);
    }
    if let Some(p) = info.progress {
        let bar = Rect::from_min_size(Pos2::new(cover.left() + 6.0, cover.bottom() - 9.0), Vec2::new(cover.width() - 12.0, 4.0));
        ui.painter().rect_filled(bar, CornerRadius::same(2), Color32::from_black_alpha(160));
        ui.painter().rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * p.clamp(0.0, 1.0), 4.0)), CornerRadius::same(2), ACCENT);
    }
    if info.done {
        let c = Pos2::new(cover.right() - 14.0, cover.top() + 14.0);
        ui.painter().circle_filled(c, 10.0, GOOD);
        ui.painter().text(c, egui::Align2::CENTER_CENTER, "✔", FontId::proportional(12.0), Color32::BLACK);
    }
    if let Some(b) = &info.badge {
        let g = truncated(ui, b, 11.5, Color32::BLACK, CARD_W - 20.0);
        let r = Rect::from_min_size(Pos2::new(cover.left() + 6.0, cover.top() + 6.0), g.size() + Vec2::new(10.0, 4.0));
        ui.painter().rect_filled(r, CornerRadius::same(4), ACCENT);
        ui.painter().galley(r.min + Vec2::new(5.0, 2.0), g, Color32::BLACK);
    }
    let t = truncated(ui, info.title, 13.5, TEXT, CARD_W);
    ui.painter().galley(Pos2::new(rect.left(), cover.bottom() + 5.0), t, TEXT);
    let s = truncated(ui, info.subtitle, 12.0, MUTED, CARD_W);
    ui.painter().galley(Pos2::new(rect.left(), cover.bottom() + 24.0), s, MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A grid of cards that only draws visible rows.
pub fn card_grid<T>(ui: &mut Ui, id: &str, items: &[T], thumbs: &mut Thumbs, info: impl Fn(&T) -> CardInfo, mut clicked: impl FnMut(&T, &Response)) {
    let gap = 18.0;
    let w = ui.available_width().min(ui.max_rect().width());
    let cols = (((w + gap) / (CARD_W + gap)).floor() as usize).max(1);
    let rows = items.len().div_ceil(cols);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show_rows(ui, CARD_H + gap, rows, |ui, range| {
        for r in range {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for c in 0..cols {
                    if let Some(item) = items.get(r * cols + c) {
                        let resp = card(ui, thumbs, &info(item));
                        clicked(item, &resp);
                    }
                }
            });
            ui.add_space(gap - 7.0);
        }
    });
}

/// A horizontal shelf of cards.
pub fn shelf<T>(ui: &mut Ui, id: &str, title: &str, items: &[T], thumbs: &mut Thumbs, info: impl Fn(&T) -> CardInfo, mut clicked: impl FnMut(&T, &Response)) {
    if items.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).size(17.0).strong().color(TEXT));
    ui.add_space(2.0);
    egui::ScrollArea::horizontal().id_salt(id).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            for it in items {
                let resp = card(ui, thumbs, &info(it));
                clicked(it, &resp);
            }
        });
    });
    ui.add_space(8.0);
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let fill = if selected { ACCENT_DIM } else { CARD };
    let stroke = if selected { Stroke::new(1.0_f32, ACCENT) } else { Stroke::new(1.0_f32, LINE) };
    ui.add(egui::Button::new(egui::RichText::new(text).size(13.0)).fill(fill).stroke(stroke).corner_radius(CornerRadius::same(12)))
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(20.0).strong().color(TEXT));
    ui.add_space(4.0);
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text.into()).color(MUTED));
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(egui::RichText::new(text).color(Color32::from_rgb(0x1a, 0x12, 0x05)).strong()).fill(ACCENT))
}

pub fn status_color(status: &str) -> Color32 {
    match status {
        "Wanted" => ACCENT,
        "Downloaded" | "PostProcessed" | "Done" | "Completed" => GOOD,
        "Snatched" | "Downloading" | "Running" => Color32::from_rgb(0x6b, 0xa7, 0xe5),
        "Failed" | "Cancelled" => BAD,
        _ => MUTED,
    }
}

pub fn frame_panel() -> egui::Frame {
    egui::Frame::NONE.fill(PANEL).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(14)).stroke(Stroke::new(1.0_f32, LINE))
}

/// Opens an address in the default web browser.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r.map(|_| ()).map_err(|e| format!("Couldn't open the browser: {e}"))
}

// ------------------------------------------------------------------ background tasks

/// The result of slow work running on another thread, polled by the UI each frame.
pub struct Pending<T> {
    slot: Arc<Mutex<Option<Result<T, String>>>>,
}

impl<T: Send + 'static> Pending<T> {
    pub fn spawn(ctx: &egui::Context, f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Pending<T> {
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = f();
            *s2.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        Pending { slot }
    }

    pub fn take(&self) -> Option<Result<T, String>> {
        self.slot.lock().unwrap().take()
    }
}

#[cfg(test)]
mod glyph_tests {
    /// Every symbol used in the interface (and its English text) must exist in the bundled fonts,
    /// otherwise it shows up as an empty box.
    #[test]
    fn interface_symbols_have_glyphs() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let mut text = String::new();
        for e in walkdir::WalkDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui")).into_iter().flatten() {
            if e.path().extension().map(|x| x == "rs").unwrap_or(false) && !e.path().ends_with("widgets.rs") {
                text.push_str(&std::fs::read_to_string(e.path()).unwrap());
            }
        }
        text.push_str(include_str!("../../i18n/en.json"));
        let mut missing: Vec<char> = ctx.fonts(|f| text.chars().filter(|c| !c.is_ascii() && !f.has_glyph(&egui::FontId::proportional(14.0), *c)).collect());
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "symbols without a glyph: {missing:?}");
    }
}
