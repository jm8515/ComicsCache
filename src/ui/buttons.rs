//! ComiDex buttons for the desktop window: the same five variants as the design system's
//! `Button` / `IconButton` (src/design-system/components/src/actions), drawn with egui.
//!
//! - chunky ink border (`border-base` 3px, `border-thin` 2px on small buttons), `radius-sm` corners;
//! - hard, unblurred ink shadow (`shadow-pop` 4px, `shadow-pop-sm` 2px on small buttons);
//! - hover lifts the button up-left and the shadow grows, pressing slams it into the page;
//! - uppercase, tracked display text (Bangers); small buttons use Archivo SemiBold instead, ComiDex's
//!   label role, because heavy display text is hard to read at that size.
//!
//! Every action in the window uses these instead of text links or frameless buttons. Colours come
//! from the active theme (`pal()`), so all 8 themes restyle them.

use super::widgets::{pal, Palette};
use egui::{Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo};

/// ComiDex button variants. Use one `Primary` per view (the main thing to do there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Pow Red: the one main action of a view.
    Primary,
    /// Zap Yellow: a highlighted secondary action, or something that is "on" (busy jobs).
    Secondary,
    /// Paper with an ink border: the everyday action button.
    Outline,
    /// Ink with paper text: an action sitting on a light surface that needs weight.
    Ink,
    /// No chrome until hovered: only for crowded toolbars inside dark chrome.
    Ghost,
}

/// Button sizes: `Md` for page actions, `Sm` for rows, toolbars and table cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
}

/// The measurements of one size, mirroring the design system's `SIZES` table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub height: f32,
    pub pad_x: f32,
    pub font: f32,
    /// Lighter label face (Archivo SemiBold) instead of display text (Bangers), for small sizes.
    pub light: bool,
    /// Shadow offset at rest; hover adds `lift`, pressing drops it to 1px.
    pub shadow: f32,
    pub lift: f32,
    pub press: f32,
}

pub fn metrics(size: Size) -> Metrics {
    match size {
        Size::Md => Metrics { height: 34.0, pad_x: 16.0, font: 15.0, light: false, shadow: 4.0, lift: 2.0, press: 3.0 },
        Size::Sm => Metrics { height: 26.0, pad_x: 10.0, font: 12.5, light: true, shadow: 2.0, lift: 1.0, press: 1.5 },
    }
}

/// Fill and text colour of a variant in the active theme.
pub fn colors(variant: Variant) -> (Color32, Color32) {
    colors_in(&pal(), variant)
}

/// Fill and text colour of a variant in a given palette.
pub fn colors_in(p: &Palette, variant: Variant) -> (Color32, Color32) {
    match variant {
        Variant::Primary => (p.accent, p.on_accent),
        Variant::Secondary => (p.highlight, p.on_highlight),
        Variant::Outline => (p.panel, p.text),
        Variant::Ink => (p.inverse, p.on_inverse),
        Variant::Ghost => (Color32::TRANSPARENT, p.text),
    }
}

/// Letter spacing of small button labels, as a share of the font size (ComiDex's `--tracking-label`).
pub const LABEL_TRACKING: f32 = 0.08;
/// Letter spacing of display-text button labels, as a share of the font size.
pub const DISPLAY_TRACKING: f32 = 0.04;

/// The text a button shows: ComiDex buttons are always uppercase.
pub fn label_text(text: &str) -> String {
    text.to_uppercase()
}

/// A ComiDex button. `ui.add(DexButton::outline("Refresh").small())`; works with `ui.add_enabled`.
#[must_use = "add it with ui.add(...)"]
pub struct DexButton {
    text: String,
    variant: Variant,
    size: Size,
    min_width: f32,
    square: bool,
    text_color: Option<Color32>,
}

impl DexButton {
    pub fn new(variant: Variant, text: impl Into<String>) -> Self {
        DexButton { text: text.into(), variant, size: Size::Md, min_width: 0.0, square: false, text_color: None }
    }
    pub fn primary(text: impl Into<String>) -> Self {
        Self::new(Variant::Primary, text)
    }
    pub fn secondary(text: impl Into<String>) -> Self {
        Self::new(Variant::Secondary, text)
    }
    pub fn outline(text: impl Into<String>) -> Self {
        Self::new(Variant::Outline, text)
    }
    pub fn ink(text: impl Into<String>) -> Self {
        Self::new(Variant::Ink, text)
    }
    pub fn ghost(text: impl Into<String>) -> Self {
        Self::new(Variant::Ghost, text)
    }
    /// A square button holding one symbol (the design system's `IconButton`).
    pub fn icon(variant: Variant, symbol: impl Into<String>) -> Self {
        DexButton { square: true, ..Self::new(variant, symbol) }
    }
    pub fn small(mut self) -> Self {
        self.size = Size::Sm;
        self
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
    /// Colours the label (e.g. `pal().bad` on a destructive row action); the button stays outline.
    pub fn text_color(mut self, c: Color32) -> Self {
        self.text_color = Some(c);
        self
    }
}

impl Widget for DexButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = pal();
        let m = metrics(self.size);
        let flat = self.variant == Variant::Ghost;
        let border = if self.size == Size::Sm { p.border_thin } else { p.border };
        let (fill, mut fg) = colors(self.variant);
        if let Some(c) = self.text_color {
            fg = c;
        }
        let label = label_text(&self.text);
        let (font, tracking) = if m.light {
            (crate::ui::widgets::label_font(m.font), LABEL_TRACKING)
        } else {
            (crate::ui::widgets::display_font(m.font), DISPLAY_TRACKING)
        };
        let mut job = egui::text::LayoutJob::default();
        job.append(&label, 0.0, egui::TextFormat { font_id: font, color: fg, extra_letter_spacing: m.font * tracking, ..Default::default() });
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let width = if self.square { m.height } else { (galley.size().x + m.pad_x * 2.0).max(self.min_width) };
        let shadow_room = if flat { 0.0 } else { m.shadow };
        let (outer, resp) = ui.allocate_exact_size(Vec2::new(width + shadow_room, m.height + shadow_room), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &self.text));
        if !ui.is_rect_visible(outer) {
            return resp;
        }
        let enabled = ui.is_enabled();
        let pressed = enabled && resp.is_pointer_button_down_on();
        let hovered = enabled && resp.hovered();
        let (shift, shadow) = if flat || !enabled {
            (0.0, 0.0)
        } else if pressed {
            (m.press, 1.0)
        } else if hovered {
            (-m.lift, m.shadow + m.lift)
        } else {
            (0.0, m.shadow)
        };
        let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let rest = egui::Rect::from_min_size(outer.min, Vec2::new(width, m.height));
        let rect = rest.translate(Vec2::splat(shift));
        let radius = CornerRadius::same(p.radius_sm);
        let painter = ui.painter();
        if shadow > 0.0 {
            painter.rect_filled(rect.translate(Vec2::splat(shadow)), radius, p.shadow);
        }
        let fill = if flat && hovered { fg.gamma_multiply(0.14) } else { fade(fill) };
        painter.rect_filled(rect, radius, fill);
        if !flat {
            painter.rect_stroke(rect, radius, Stroke::new(border, fade(p.line)), StrokeKind::Inside);
        }
        if resp.has_focus() {
            painter.rect_stroke(rect.expand(3.0), radius, Stroke::new(2.0, p.info), StrokeKind::Outside);
        }
        let pos = rect.center() - galley.size() / 2.0;
        // Once only: a second copy, even half a pixel over, fills the gaps between Bangers' letters.
        painter.galley(pos, galley, fade(fg));
        if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_uppercase() {
        assert_eq!(label_text("Open web page"), "OPEN WEB PAGE");
        assert_eq!(label_text("❓ Help"), "❓ HELP");
    }

    #[test]
    fn small_buttons_are_lighter_than_page_buttons() {
        let (sm, md) = (metrics(Size::Sm), metrics(Size::Md));
        assert!(sm.height < md.height && sm.font < md.font);
        assert!(sm.light && !md.light, "only small buttons use the lighter label face");
        assert_eq!(md.shadow, 4.0, "shadow-pop");
        assert_eq!(sm.shadow, 2.0, "shadow-pop-sm");
    }

    #[test]
    fn every_variant_has_theme_colours_in_every_theme() {
        for (id, _, _) in crate::design::THEMES {
            let p = Palette::from_theme(id);
            for v in [Variant::Primary, Variant::Secondary, Variant::Outline, Variant::Ink] {
                let (fill, fg) = colors_in(&p, v);
                assert_ne!(fill, Color32::MAGENTA, "{id}: {v:?} fill missing");
                assert_ne!(fg, Color32::MAGENTA, "{id}: {v:?} text missing");
                assert_ne!(fill, fg, "{id}: {v:?} text is invisible");
            }
        }
    }

    #[test]
    fn a_button_lays_out_and_clicks() {
        let ctx = egui::Context::default();
        let mut size = Vec2::ZERO;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let r = ui.add(DexButton::outline("Refresh").small());
            size = r.rect.size();
        });
        out.textures_delta.clear();
        let m = metrics(Size::Sm);
        assert_eq!(size.y, m.height + m.shadow);
        assert!(size.x > m.pad_x * 2.0);
    }

    /// Drawing a label twice, a little apart, to make it bolder fills the gaps between its letters and reads
    /// as a smeared shadow. Every button paints its words exactly once.
    #[test]
    fn every_button_paints_its_label_once() {
        fn labels(s: &egui::Shape) -> usize {
            match s {
                egui::Shape::Text(_) => 1,
                egui::Shape::Vec(v) => v.iter().map(labels).sum(),
                _ => 0,
            }
        }
        for size in [Size::Sm, Size::Md] {
            for v in [Variant::Primary, Variant::Secondary, Variant::Outline, Variant::Ink, Variant::Ghost] {
                for enabled in [true, false] {
                    let ctx = egui::Context::default();
                    ctx.set_fonts(crate::ui::widgets::font_definitions());
                    let mut out = ctx.run_ui(Default::default(), |ui| {
                        ui.add_enabled(enabled, DexButton::new(v, "Undo changes").size(size));
                    });
                    out.textures_delta.clear();
                    let n: usize = out.shapes.iter().map(|c| labels(&c.shape)).sum();
                    assert_eq!(n, 1, "{v:?} {size:?} enabled={enabled}");
                }
            }
        }
    }
}
