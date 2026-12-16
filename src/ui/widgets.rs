//! Shared UI pieces: theme colours, cover cards with background thumbnail loading, chips, and
//! a small helper for running slow work (network lookups) off the UI thread.

use crate::ctx::CoreRef;
use crossbeam_channel::{unbounded, Receiver, Sender};
use egui::{
    Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle,
    Ui, Vec2,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub use super::buttons::{DexButton, Variant};

/// The current ComiDex theme, turned into egui colours. Every screen reads colours from here
/// (`pal()`), never from hard-coded values, so switching theme restyles the whole window.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub sunken: Color32,
    pub line: Color32,
    pub soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_dim: Color32,
    pub highlight: Color32,
    pub on_highlight: Color32,
    pub info: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub warn: Color32,
    pub ok_container: Color32,
    pub err_container: Color32,
    pub on_container: Color32,
    pub chrome: Color32,
    pub on_chrome: Color32,
    pub inverse: Color32,
    pub on_inverse: Color32,
    pub reader_bg: Color32,
    pub reader_surface: Color32,
    pub reader_surface2: Color32,
    pub reader_text: Color32,
    pub reader_muted: Color32,
    pub epub_paper: Color32,
    pub epub_ink: Color32,
    pub shadow: Color32,
    pub shadow_offset: f32,
    pub border: f32,
    pub border_thin: f32,
    pub radius_sm: u8,
    pub radius_md: u8,
    pub placeholder: [Color32; 4],
}

impl Palette {
    pub fn from_theme(id: &str) -> Palette {
        let t = crate::design::tokens(id);
        let c = |k: &str| {
            t.get(k)
                .and_then(|v| crate::design::parse_color(v))
                .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
                .unwrap_or(Color32::MAGENTA)
        };
        let px = |k: &str, d: f32| {
            t.get(k)
                .and_then(|v| crate::design::parse_px(v))
                .unwrap_or(d)
        };
        let (sx, _, sc) = t
            .get("shadow-pop")
            .and_then(|v| crate::design::parse_shadow(v))
            .unwrap_or((4.0, 4.0, [0, 0, 0, 255]));
        Palette {
            dark: crate::design::is_dark(id),
            bg: c("md-sys-color-surface"),
            panel: c("surface-card"),
            card: c("md-sys-color-surface-container"),
            sunken: c("surface-sunken"),
            line: c("border-ink"),
            soft: c("border-soft"),
            text: c("md-sys-color-on-surface"),
            muted: c("text-muted"),
            accent: c("md-sys-color-primary"),
            on_accent: c("md-sys-color-on-primary"),
            accent_dim: c("md-sys-color-primary-container"),
            highlight: c("accent-secondary"),
            on_highlight: c("text-on-yellow"),
            info: c("info"),
            good: c("success"),
            bad: c("danger"),
            warn: c("warning"),
            ok_container: c("md-sys-color-tertiary-container"),
            err_container: c("md-sys-color-error-container"),
            on_container: c("md-sys-color-on-surface"),
            chrome: c("surface-chrome"),
            on_chrome: c(crate::design::CHROME_TEXT),
            inverse: c("surface-inverse"),
            on_inverse: c("text-inverse"),
            reader_bg: c("reader-bg"),
            reader_surface: c("reader-surface"),
            reader_surface2: c("reader-surface-2"),
            reader_text: c("reader-text"),
            reader_muted: c("reader-text-muted"),
            epub_paper: c("surface-card"),
            epub_ink: c("text-primary"),
            shadow: Color32::from_rgba_unmultiplied(sc[0], sc[1], sc[2], sc[3]),
            shadow_offset: sx,
            border: px("border-base", 3.0),
            border_thin: px("border-thin", 2.0),
            radius_sm: px("radius-sm", 3.0) as u8,
            radius_md: px("radius-md", 6.0) as u8,
            placeholder: [
                c("md-sys-color-primary"),
                c("accent-secondary"),
                c("accent-tertiary"),
                c("md-sys-color-tertiary-container"),
            ],
        }
    }
}

static PALETTE: std::sync::RwLock<Option<Palette>> = std::sync::RwLock::new(None);

/// The colours of the active theme.
pub fn pal() -> Palette {
    if let Some(p) = *PALETTE.read().unwrap() {
        return p;
    }
    let p = Palette::from_theme("light");
    *PALETTE.write().unwrap() = Some(p);
    p
}

/// Switches the whole window to a ComiDex theme (`light`, `dark`, `steel`, ...).
pub fn apply_theme(ctx: &egui::Context, theme: &str) {
    let p = Palette::from_theme(theme);
    *PALETTE.write().unwrap() = Some(p);
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.panel;
    v.faint_bg_color = p.sunken;
    v.code.bg_color = p.sunken;
    v.hyperlink_color = p.accent;
    // No `override_text_color`: egui bakes it into every label, so the ink text a selected or pressed
    // widget asks for (`on_highlight`) was ignored and dark themes drew light text on the yellow highlight,
    // e.g. the chosen option of an open dropdown in Noir. Text takes each widget state's `fg_stroke` instead.
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.bad;
    v.selection.bg_fill = p.highlight;
    v.selection.stroke = Stroke::new(1.0_f32, p.on_highlight);
    v.window_stroke = Stroke::new(p.border, p.line);
    v.window_shadow = egui::epaint::Shadow {
        offset: [p.shadow_offset as i8 + 2, p.shadow_offset as i8 + 2],
        blur: 0,
        spread: 0,
        color: p.shadow,
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [p.shadow_offset as i8, p.shadow_offset as i8],
        blur: 0,
        spread: 0,
        color: p.shadow,
    };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.soft);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.weak_bg_fill = p.panel;
    v.widgets.inactive.bg_fill = p.panel;
    v.widgets.inactive.bg_stroke = Stroke::new(p.border_thin, p.line);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.weak_bg_fill = p.accent_dim;
    v.widgets.hovered.bg_fill = p.accent_dim;
    v.widgets.hovered.bg_stroke = Stroke::new(p.border_thin, p.line);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    v.widgets.hovered.expansion = 1.0;
    v.widgets.active.weak_bg_fill = p.highlight;
    v.widgets.active.bg_fill = p.highlight;
    v.widgets.active.bg_stroke = Stroke::new(p.border_thin, p.line);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.on_highlight);
    v.widgets.open.weak_bg_fill = p.highlight;
    v.widgets.open.bg_fill = p.highlight;
    v.widgets.open.fg_stroke = Stroke::new(1.5_f32, p.on_highlight);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
        &mut v.widgets.noninteractive,
    ] {
        w.corner_radius = CornerRadius::same(p.radius_sm);
    }
    v.window_corner_radius = CornerRadius::same(p.radius_sm);
    v.menu_corner_radius = CornerRadius::same(p.radius_sm);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        use egui::TextStyle::*;
        s.text_styles.insert(Heading, display_font(28.0));
        s.text_styles.insert(Body, FontId::proportional(14.5));
        s.text_styles.insert(Button, FontId::proportional(14.0));
        s.text_styles.insert(Small, FontId::proportional(12.0));
        s.text_styles.insert(Monospace, FontId::monospace(13.0));
    });
}

/// The ComiDex fonts, built into the program: Archivo for text, Archivo SemiBold for button labels (ComiDex's
/// label role), Bangers for display text (headings, big numbers, the wordmark) and Space Mono for numbers and paths. egui draws only fonts it is given, never the ones installed
/// in Windows or Linux, so without this the window fell back to egui's own Ubuntu Light. egui's fonts stay behind
/// each one as fallbacks for symbols and emoji. The files and their OFL licences are in `assets/desktop-fonts/`.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

const DISPLAY: &str = "display";
const LABEL: &str = "label";

/// Archivo SemiBold, the button face: ComiDex's label role (uppercase, tracked Archivo), lighter and easier to
/// read at button sizes than Bangers.
pub fn label_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(LABEL.into()))
}

/// Bangers, the ComiDex display face (the web's `--font-display`).
pub fn display_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(DISPLAY.into()))
}

pub fn font_definitions() -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    let mut f = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            "archivo",
            &include_bytes!("../../assets/desktop-fonts/Archivo-Regular.ttf")[..],
        ),
        (
            "archivo-semibold",
            &include_bytes!("../../assets/desktop-fonts/Archivo-SemiBold.ttf")[..],
        ),
        (
            "bangers",
            &include_bytes!("../../assets/desktop-fonts/Bangers-Regular.ttf")[..],
        ),
        (
            "space-mono",
            &include_bytes!("../../assets/desktop-fonts/SpaceMono-Regular.ttf")[..],
        ),
    ] {
        f.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
    }
    let fallbacks = f
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    f.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "archivo".to_owned());
    f.families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "space-mono".to_owned());
    f.families.insert(
        FontFamily::Name(DISPLAY.into()),
        std::iter::once("bangers".to_owned())
            .chain(fallbacks.iter().cloned())
            .collect(),
    );
    f.families.insert(
        FontFamily::Name(LABEL.into()),
        std::iter::once("archivo-semibold".to_owned())
            .chain(fallbacks)
            .collect(),
    );
    f
}

/// The reader is the one dark surface in every theme: switch a panel's text and buttons to it.
pub fn reader_chrome(ui: &mut Ui) {
    let p = pal();
    let v = ui.visuals_mut();
    v.override_text_color = Some(p.reader_text);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.weak_bg_fill = p.reader_surface2;
        w.bg_fill = p.reader_surface2;
        w.bg_stroke = Stroke::new(1.0_f32, p.reader_surface2);
        w.fg_stroke = Stroke::new(1.5_f32, p.reader_text);
    }
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.reader_muted);
    v.selection.bg_fill = p.highlight;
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
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

fn book_thumb(core: &CoreRef, id: i64) -> Option<egui::ColorImage> {
    let p = crate::imaging::book_thumb_path(&core.data_dir, id);
    if !p.exists() {
        let b = crate::repo::book(&core.db, id)?;
        let lib = crate::repo::library(&core.db, b.library_id)?;
        let mut src = crate::formats::open(Path::new(&b.path)).ok()?;
        crate::scanner::make_book_thumbnail(
            core,
            &lib,
            id,
            Path::new(&b.path),
            src.as_mut(),
            false,
        );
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
                            load_color_image(&p)
                                .or_else(|| cover.and_then(|b| book_thumb(&core, b)))
                        }
                    };
                    if res_tx.send((key, img)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Thumbs {
            map: HashMap::new(),
            tx,
            rx,
            frame: 0,
            version: 0,
        }
    }

    /// Call once per frame: uploads finished thumbnails and evicts old ones.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let mut n = 0;
        while let Ok((key, img)) = self.rx.try_recv() {
            let slot = match img {
                Some(ci) => Slot::Ready(
                    ctx.load_texture(
                        format!("thumb-{key:?}-{}", self.version),
                        ci,
                        egui::TextureOptions::LINEAR,
                    ),
                    self.frame,
                ),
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
            self.map
                .retain(|_, s| !matches!(s, Slot::Ready(_, used) if *used < cutoff));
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

pub fn truncated(
    ui: &Ui,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat {
            font_id: FontId::proportional(size),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

fn placeholder(ui: &Ui, rect: Rect, title: &str) {
    // ComiDex placeholder: a flat process-ink block with a halftone dot pattern and the initials.
    let p = pal();
    let h = title
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let fill = p.placeholder[(h % 4) as usize];
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    let dot = p.line.gamma_multiply(0.16);
    let mut y = rect.top() + 4.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 4.0;
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.3, dot);
            x += 8.0;
        }
        y += 8.0;
    }
    let initials: String = title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials.to_uppercase(),
        FontId::proportional(rect.width() / 3.5),
        p.line,
    );
}

/// Draws an image so it covers `rect` (cropping the overflow) with rounded corners.
pub fn paint_cover(ui: &Ui, tex: &TextureHandle, rect: Rect) {
    let [w, h] = tex.resolution();
    let (w, h) = (w as f32, h as f32);
    let want = rect.width() / rect.height();
    let have = w / h;
    let uv = if have > want {
        let f = want / have;
        Rect::from_min_max(
            Pos2::new((1.0 - f) / 2.0, 0.0),
            Pos2::new((1.0 + f) / 2.0, 1.0),
        )
    } else {
        let f = have / want;
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, f.min(1.0)))
    };
    egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
        .uv(uv)
        .paint_at(ui, rect);
}

pub const CARD_W: f32 = 148.0;
pub const CARD_COVER_H: f32 = 222.0;
pub const CARD_H: f32 = CARD_COVER_H + 44.0;

pub fn card(ui: &mut Ui, thumbs: &mut Thumbs, info: &CardInfo) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = pal();
    // Hover lifts the cover up-left and the hard ink shadow grows (ComiDex "pop").
    let lift = if resp.hovered() { 2.0 } else { 0.0 };
    let base = Rect::from_min_size(
        rect.min + Vec2::new(p.border, p.border),
        Vec2::new(
            CARD_W - p.border * 2.0 - 6.0,
            CARD_COVER_H - p.border * 2.0 - 6.0,
        ),
    );
    let cover = base.translate(Vec2::splat(-lift));
    let sh = p.shadow_offset + lift;
    ui.painter().rect_filled(
        cover.expand(p.border).translate(Vec2::splat(sh)),
        CornerRadius::ZERO,
        p.shadow,
    );
    match thumbs.get(info.key) {
        Some(t) => paint_cover(ui, &t, cover),
        None => placeholder(ui, cover, info.title),
    }
    ui.painter().rect_stroke(
        cover,
        CornerRadius::ZERO,
        Stroke::new(p.border, p.line),
        StrokeKind::Outside,
    );
    if let Some(prog) = info.progress {
        let bar = Rect::from_min_size(
            Pos2::new(cover.left() + 6.0, cover.bottom() - 12.0),
            Vec2::new(cover.width() - 12.0, 7.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(4), p.panel);
        ui.painter().rect_filled(
            Rect::from_min_size(
                bar.min,
                Vec2::new(bar.width() * prog.clamp(0.0, 1.0), bar.height()),
            ),
            CornerRadius::same(4),
            p.highlight,
        );
        ui.painter().rect_stroke(
            bar,
            CornerRadius::same(4),
            Stroke::new(1.5_f32, p.line),
            StrokeKind::Outside,
        );
    }
    if info.done {
        let c = Pos2::new(cover.right() - 14.0, cover.top() + 14.0);
        ui.painter().circle_filled(c, 10.0, p.good);
        ui.painter()
            .circle_stroke(c, 10.0, Stroke::new(p.border_thin, p.line));
        ui.painter().text(
            c,
            egui::Align2::CENTER_CENTER,
            "✔",
            FontId::proportional(12.0),
            p.on_accent,
        );
    }
    if let Some(b) = &info.badge {
        let g = truncated(ui, &b.to_uppercase(), 11.0, p.on_accent, CARD_W - 20.0);
        let r = Rect::from_min_size(
            Pos2::new(cover.left() + 6.0, cover.top() + 6.0),
            g.size() + Vec2::new(10.0, 4.0),
        );
        ui.painter()
            .rect_filled(r, CornerRadius::same(p.radius_sm), p.accent);
        ui.painter().rect_stroke(
            r,
            CornerRadius::same(p.radius_sm),
            Stroke::new(p.border_thin, p.line),
            StrokeKind::Outside,
        );
        ui.painter()
            .galley(r.min + Vec2::new(5.0, 2.0), g, p.on_accent);
    }
    let cover = base.expand(p.border);
    let t = truncated(ui, info.title, 13.5, pal().text, CARD_W);
    ui.painter()
        .galley(Pos2::new(rect.left(), cover.bottom() + 5.0), t, pal().text);
    let s = truncated(ui, info.subtitle, 12.0, pal().muted, CARD_W);
    ui.painter().galley(
        Pos2::new(rect.left(), cover.bottom() + 24.0),
        s,
        pal().muted,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A grid of cards that only draws visible rows.
pub fn card_grid<T>(
    ui: &mut Ui,
    id: &str,
    items: &[T],
    thumbs: &mut Thumbs,
    info: impl Fn(&T) -> CardInfo,
    mut clicked: impl FnMut(&T, &Response),
) {
    let gap = 18.0;
    let w = ui.available_width().min(ui.max_rect().width());
    let cols = (((w + gap) / (CARD_W + gap)).floor() as usize).max(1);
    let rows = items.len().div_ceil(cols);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show_rows(ui, CARD_H + gap, rows, |ui, range| {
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
pub fn shelf<T>(
    ui: &mut Ui,
    id: &str,
    title: &str,
    items: &[T],
    thumbs: &mut Thumbs,
    info: impl Fn(&T) -> CardInfo,
    mut clicked: impl FnMut(&T, &Response),
) {
    if items.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title)
            .size(17.0)
            .strong()
            .color(pal().text),
    );
    ui.add_space(2.0);
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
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
    let fill = if selected {
        pal().accent_dim
    } else {
        pal().card
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, pal().accent)
    } else {
        Stroke::new(1.0_f32, pal().line)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(13.0))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(12)),
    )
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(display_font(24.0))
            .color(pal().text),
    );
    ui.add_space(4.0);
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text.into()).color(pal().muted));
}

/// The one main action of a view: a ComiDex primary (Pow Red) button.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(DexButton::primary(text))
}

/// A ComiDex button that opens a drop-down menu (replaces `ui.menu_button`).
pub fn dex_menu<R>(
    ui: &mut Ui,
    button: DexButton,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let resp = ui.add(button);
    egui::Popup::menu(&resp).show(add_contents).map(|r| r.inner)
}

/// An everyday action: a ComiDex outline button.
pub fn dex_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(DexButton::outline(text))
}

/// A row, toolbar or table-cell action: a small ComiDex outline button.
pub fn small_dex_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(DexButton::outline(text).small())
}

pub fn status_color(status: &str) -> Color32 {
    match status {
        "Wanted" => pal().accent,
        "Downloaded" | "PostProcessed" | "Done" | "Completed" | "Seeding" => pal().good,
        "Snatched" | "Downloading" | "Running" => pal().info,
        "Failed" | "Cancelled" => pal().bad,
        _ => pal().muted,
    }
}

pub fn frame_panel() -> egui::Frame {
    let p = pal();
    egui::Frame::NONE
        .fill(p.panel)
        .corner_radius(CornerRadius::same(p.radius_sm))
        .inner_margin(egui::Margin::same(14))
        .stroke(Stroke::new(p.border, p.line))
        .shadow(egui::epaint::Shadow {
            offset: [p.shadow_offset as i8, p.shadow_offset as i8],
            blur: 0,
            spread: 0,
            color: p.shadow,
        })
        .outer_margin(egui::Margin {
            left: 0,
            top: 0,
            right: p.shadow_offset as i8,
            bottom: p.shadow_offset as i8,
        })
}

/// Opens an address in the default web browser.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r.map(|_| ())
        .map_err(|e| format!("Couldn't open the browser: {e}"))
}

// ------------------------------------------------------------------ background tasks

/// The result of slow work running on another thread, polled by the UI each frame.
pub struct Pending<T> {
    slot: Arc<Mutex<Option<Result<T, String>>>>,
}

impl<T: Send + 'static> Pending<T> {
    pub fn spawn(
        ctx: &egui::Context,
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Pending<T> {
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
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();
        let mut text = String::new();
        for e in walkdir::WalkDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui"))
            .into_iter()
            .flatten()
        {
            if e.path().extension().map(|x| x == "rs").unwrap_or(false)
                && !e.path().ends_with("widgets.rs")
            {
                text.push_str(&std::fs::read_to_string(e.path()).unwrap());
            }
        }
        text.push_str(include_str!("../../i18n/en.json"));
        let mut missing: Vec<char> = ctx.fonts_mut(|f| {
            text.chars()
                .filter(|c| !c.is_ascii() && !f.has_glyph(&egui::FontId::proportional(14.0), *c))
                .collect()
        });
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "symbols without a glyph: {missing:?}");
    }
}

#[cfg(test)]
mod font_tests {
    #[test]
    fn the_comidex_fonts_are_built_in() {
        // Archivo, Bangers and Space Mono come first in their families, with egui's fonts behind them for symbols.
        let f = super::font_definitions();
        assert_eq!(f.families[&egui::FontFamily::Proportional][0], "archivo");
        assert_eq!(f.families[&egui::FontFamily::Monospace][0], "space-mono");
        let display = &f.families[&egui::FontFamily::Name(super::DISPLAY.into())];
        assert_eq!(display[0], "bangers");
        assert!(
            display.len() > 1,
            "display text needs fallbacks for symbols"
        );
        let label = &f.families[&egui::FontFamily::Name(super::LABEL.into())];
        assert_eq!(
            label[0], "archivo-semibold",
            "buttons use Archivo SemiBold, not Bangers"
        );
        assert!(
            label.len() > 1,
            "button labels need fallbacks for symbols such as ✔ and 👤"
        );
        let ctx = egui::Context::default();
        ctx.set_fonts(f);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for c in "COMICSCACHE Welcome é 0123"
                .chars()
                .filter(|c| !c.is_whitespace())
            {
                assert!(fonts.has_glyph(&super::display_font(20.0), c), "{c}");
                assert!(fonts.has_glyph(&super::label_font(14.0), c), "{c}");
                assert!(fonts.has_glyph(&egui::FontId::monospace(13.0), c), "{c}");
            }
            assert!(
                fonts.has_glyph(&super::display_font(20.0), '📖'),
                "emoji falls back"
            );
            for c in ['✔', '👤', '❓', '⬅', '⟳'] {
                assert!(
                    fonts.has_glyph(&super::label_font(14.0), c),
                    "button symbol {c} falls back"
                );
            }
        });
    }
}

#[cfg(test)]
mod theme_text_tests {
    /// egui draws `.strong()` text in the *pressed-widget* colour, which is ink in every theme so it reads
    /// on the yellow highlight. In Noir and the other dark themes that made bold headings and names vanish
    /// on the dark page, so every bold label outside the reader names its colour.
    #[test]
    fn bold_labels_name_their_colour() {
        let mut bare = Vec::new();
        for e in walkdir::WalkDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui"))
            .into_iter()
            .flatten()
        {
            let path = e.path();
            if path.extension().map(|x| x != "rs").unwrap_or(true)
                || path.ends_with("reader.rs")
                || path.ends_with("widgets.rs")
            {
                continue;
            }
            for (i, line) in std::fs::read_to_string(path).unwrap().lines().enumerate() {
                if line.contains(".strong()") && !line.contains("color(") {
                    bare.push(format!(
                        "{}:{}",
                        path.file_name().unwrap().to_string_lossy(),
                        i + 1
                    ));
                }
            }
        }
        assert!(
            bare.is_empty(),
            "bold text without a colour (unreadable in dark themes): {bare:?}"
        );
    }

    /// WCAG contrast ratio of two colours.
    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let lin = |c: u8| {
            let c = c as f32 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let l = |c: egui::Color32| 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
        let (x, y) = (l(a), l(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// The text egui really draws on a widget in a given state: the override when one is set, else the state's.
    fn drawn_text(v: &egui::Visuals, state_fg: egui::Color32) -> egui::Color32 {
        v.override_text_color.unwrap_or(state_fg)
    }

    /// Open a dropdown (the theme picker in Settings → Interface, sort, filters…) and the chosen option sits
    /// on the yellow highlight. In Noir its light text vanished there; every theme must keep it readable, and
    /// the hovered and plain options too.
    #[test]
    fn dropdown_options_read_in_every_theme() {
        let ctx = egui::Context::default();
        let mut bad = Vec::new();
        for (id, name, _) in crate::design::THEMES {
            super::apply_theme(&ctx, id);
            let v = ctx.global_style().visuals.clone();
            let w = &v.widgets;
            let cases = [
                (
                    "selected option",
                    v.selection.bg_fill,
                    drawn_text(&v, v.selection.stroke.color),
                ),
                (
                    "hovered option",
                    w.hovered.weak_bg_fill,
                    drawn_text(&v, w.hovered.fg_stroke.color),
                ),
                (
                    "pressed option",
                    w.active.weak_bg_fill,
                    drawn_text(&v, w.active.fg_stroke.color),
                ),
                (
                    "open dropdown button",
                    w.open.weak_bg_fill,
                    drawn_text(&v, w.open.fg_stroke.color),
                ),
                (
                    "plain option",
                    v.window_fill,
                    drawn_text(&v, w.inactive.fg_stroke.color),
                ),
                (
                    "label",
                    v.panel_fill,
                    drawn_text(&v, w.noninteractive.fg_stroke.color),
                ),
            ];
            for (what, bg, fg) in cases {
                let r = contrast(fg, bg);
                if r < 4.5 {
                    bad.push(format!("{name} {what}: {r:.1}:1 ({fg:?} on {bg:?})"));
                }
            }
        }
        assert!(bad.is_empty(), "unreadable text: {bad:#?}");
    }

    #[test]
    fn sidebar_text_is_light_on_the_noir_sidebar() {
        let p = super::Palette::from_theme("dark");
        let lum = |c: egui::Color32| {
            0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
        };
        assert!(
            lum(p.on_chrome) - lum(p.chrome) > 150.0,
            "{:?} on {:?}",
            p.on_chrome,
            p.chrome
        );
    }
}
