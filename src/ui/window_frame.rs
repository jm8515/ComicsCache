//! ComicsCache draws its own window frame: the system title bar is turned off and minimize, maximize/restore
//! and close sit at the right end of the app's own top bar (and the reader's toolbar), styled with ComiDex.
//!
//! - Dragging an empty part of the top bar moves the window; double-clicking it maximizes or restores.
//! - Without a system frame the window has no native resize border (Windows draws none, and neither do X11
//!   or Wayland), so [`edge_resize`] watches the outer few pixels of the window, shows the resize cursor
//!   there and hands the drag to the system with `BeginResize`.
//! - The setting Interface › "Use the system title bar" brings the native frame back on the next start.

use super::widgets::pal;
use egui::{
    Color32, CornerRadius, PointerButton, Pos2, Rect, ResizeDirection, Response, Sense, Stroke, Ui,
    Vec2, ViewportCommand,
};
use std::sync::atomic::{AtomicBool, Ordering};

static CUSTOM: AtomicBool = AtomicBool::new(true);

/// How far in from the window's edge a press starts a resize, in points.
pub const GRIP: f32 = 6.0;
/// Corners take a larger grip so they are easy to hit.
pub const CORNER: f32 = 14.0;

/// Chooses the frame for this run. Call once before the window opens; it can't change while it is open.
pub fn set_custom(on: bool) {
    CUSTOM.store(on, Ordering::Relaxed);
}

/// True when ComicsCache draws its own title bar (the default), false with the system's.
pub fn custom() -> bool {
    CUSTOM.load(Ordering::Relaxed)
}

/// The window decorations to ask the system for.
pub fn decorations() -> bool {
    !custom()
}

/// Which resize handle, if any, a point near the window's edge is on.
pub fn edge_at(window: Rect, pos: Pos2) -> Option<ResizeDirection> {
    if !window.expand(1.0).contains(pos) {
        return None;
    }
    let left = pos.x - window.left() < GRIP;
    let right = window.right() - pos.x < GRIP;
    let top = pos.y - window.top() < GRIP;
    let bottom = window.bottom() - pos.y < GRIP;
    let near_left = pos.x - window.left() < CORNER;
    let near_right = window.right() - pos.x < CORNER;
    let near_top = pos.y - window.top() < CORNER;
    let near_bottom = window.bottom() - pos.y < CORNER;
    use ResizeDirection::*;
    Some(match () {
        _ if (top && near_left) || (left && near_top) => NorthWest,
        _ if (top && near_right) || (right && near_top) => NorthEast,
        _ if (bottom && near_left) || (left && near_bottom) => SouthWest,
        _ if (bottom && near_right) || (right && near_bottom) => SouthEast,
        _ if top => North,
        _ if bottom => South,
        _ if left => West,
        _ if right => East,
        _ => return None,
    })
}

pub fn cursor_for(dir: ResizeDirection) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    use ResizeDirection::*;
    match dir {
        North => C::ResizeNorth,
        South => C::ResizeSouth,
        East => C::ResizeEast,
        West => C::ResizeWest,
        NorthEast => C::ResizeNorthEast,
        NorthWest => C::ResizeNorthWest,
        SouthEast => C::ResizeSouthEast,
        SouthWest => C::ResizeSouthWest,
    }
}

fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// Resizing from the window's edges. Call at the end of each frame of a custom-framed viewport, so the
/// resize cursor wins over whatever is drawn under the edge.
pub fn edge_resize(ctx: &egui::Context) {
    if !custom() || is_maximized(ctx) || is_fullscreen(ctx) {
        return;
    }
    let (window, pos, pressed) = ctx.input(|i| {
        (
            i.viewport_rect(),
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
        )
    });
    let Some(dir) = pos.and_then(|p| edge_at(window, p)) else {
        return;
    };
    ctx.set_cursor_icon(cursor_for(dir));
    if pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

/// Makes `rect` (the whole top bar) move the window when dragged and maximize/restore it on a double-click.
/// Call it before the bar's own widgets are added, so buttons and the search box still get their clicks.
pub fn drag_area(ui: &Ui, rect: Rect) {
    if !custom() || is_fullscreen(ui.ctx()) {
        return;
    }
    let resp = ui.interact(
        rect,
        ui.scope_id().with("window-drag"),
        Sense::click_and_drag(),
    );
    if resp.double_clicked_by(PointerButton::Primary) {
        toggle_maximized(ui.ctx());
    } else if resp.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

pub fn toggle_maximized(ctx: &egui::Context) {
    let max = is_maximized(ctx);
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Control {
    pub fn label(self) -> &'static str {
        match self {
            Control::Minimize => "window.minimize",
            Control::Maximize => "window.maximize",
            Control::Restore => "window.restore",
            Control::Close => "window.close",
        }
    }
}

/// Size of one window button.
pub const BUTTON: Vec2 = Vec2::new(40.0, 32.0);

/// Minimize, maximize/restore and close, for a right-to-left layout at the end of a bar. `fg` is the bar's
/// text colour (the reader's toolbar is dark in every theme). Draws nothing with the system title bar or in
/// full screen.
pub fn controls(ui: &mut Ui, fg: Color32) {
    if !custom() || is_fullscreen(ui.ctx()) {
        return;
    }
    let ctx = ui.ctx().clone();
    ui.spacing_mut().item_spacing.x = 2.0;
    if button(ui, Control::Close, fg).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    let max = is_maximized(&ctx);
    if button(
        ui,
        if max {
            Control::Restore
        } else {
            Control::Maximize
        },
        fg,
    )
    .clicked()
    {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    if button(ui, Control::Minimize, fg).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    ui.add_space(10.0);
    // A short ink rule between the window buttons and the app's own.
    let (r, _) = ui.allocate_exact_size(Vec2::new(2.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, fg.gamma_multiply(0.35));
    ui.add_space(8.0);
}

fn button(ui: &mut Ui, c: Control, fg: Color32) -> Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(BUTTON, Sense::click());
    let text = crate::i18n::t(c.label());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let resp = resp.on_hover_text(text);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hot = resp.hovered() || resp.has_focus();
    let down = resp.is_pointer_button_down_on();
    let painter = ui.painter();
    let radius = CornerRadius::same(p.radius_sm);
    let glyph = if c == Control::Close && hot {
        painter.rect_filled(
            rect,
            radius,
            if down {
                p.bad.gamma_multiply(0.8)
            } else {
                p.bad
            },
        );
        p.on_accent
    } else {
        if hot {
            painter.rect_filled(
                rect,
                radius,
                fg.gamma_multiply(if down { 0.22 } else { 0.14 }),
            );
        }
        fg
    };
    if resp.has_focus() {
        painter.rect_stroke(
            rect.expand(1.0),
            radius,
            Stroke::new(2.0, p.info),
            egui::StrokeKind::Outside,
        );
    }
    let stroke = Stroke::new(1.6, glyph);
    let c0 = rect.center();
    let s = 5.0; // half the glyph's size
    match c {
        Control::Minimize => {
            painter.line_segment([c0 + Vec2::new(-s, 0.5), c0 + Vec2::new(s, 0.5)], stroke);
        }
        Control::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(c0, Vec2::splat(2.0 * s)),
                1.0,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Control::Restore => {
            let front =
                Rect::from_center_size(c0 + Vec2::new(-1.5, 1.5), Vec2::splat(2.0 * s - 2.0));
            let back = front.translate(Vec2::new(3.0, -3.0));
            painter.line_segment(
                [Pos2::new(back.left(), front.top()), back.left_top()],
                stroke,
            );
            painter.line_segment([back.left_top(), back.right_top()], stroke);
            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
            painter.line_segment(
                [back.right_bottom(), Pos2::new(front.right(), back.bottom())],
                stroke,
            );
            painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Middle);
        }
        Control::Close => {
            painter.line_segment([c0 + Vec2::new(-s, -s), c0 + Vec2::new(s, s)], stroke);
            painter.line_segment([c0 + Vec2::new(-s, s), c0 + Vec2::new(s, -s)], stroke);
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResizeDirection::*;

    fn win() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))
    }

    #[test]
    fn edges_and_corners() {
        assert_eq!(edge_at(win(), Pos2::new(500.0, 2.0)), Some(North));
        assert_eq!(edge_at(win(), Pos2::new(500.0, 698.0)), Some(South));
        assert_eq!(edge_at(win(), Pos2::new(1.0, 300.0)), Some(West));
        assert_eq!(edge_at(win(), Pos2::new(997.0, 300.0)), Some(East));
        assert_eq!(edge_at(win(), Pos2::new(2.0, 2.0)), Some(NorthWest));
        assert_eq!(
            edge_at(win(), Pos2::new(10.0, 2.0)),
            Some(NorthWest),
            "corner grip is wider along the edge"
        );
        assert_eq!(edge_at(win(), Pos2::new(998.0, 10.0)), Some(NorthEast));
        assert_eq!(edge_at(win(), Pos2::new(3.0, 690.0)), Some(SouthWest));
        assert_eq!(edge_at(win(), Pos2::new(990.0, 698.0)), Some(SouthEast));
    }

    #[test]
    fn inside_is_not_an_edge() {
        assert_eq!(edge_at(win(), Pos2::new(500.0, 350.0)), None);
        assert_eq!(edge_at(win(), Pos2::new(GRIP + 1.0, 300.0)), None);
        assert_eq!(
            edge_at(win(), Pos2::new(500.0, 50.0)),
            None,
            "the top bar's body moves the window, not resizes it"
        );
        assert_eq!(
            edge_at(win(), Pos2::new(-50.0, 300.0)),
            None,
            "outside the window"
        );
    }

    #[test]
    fn the_frame_can_be_switched_off() {
        set_custom(false);
        assert!(decorations());
        set_custom(true);
        assert!(!decorations() && custom());
    }

    #[test]
    fn every_control_has_a_translated_label() {
        for c in [
            Control::Minimize,
            Control::Maximize,
            Control::Restore,
            Control::Close,
        ] {
            assert_ne!(
                crate::i18n::t(c.label()),
                c.label(),
                "{c:?} needs a string in i18n/en.json"
            );
        }
    }
}
