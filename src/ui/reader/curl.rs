//! Page-turn maths for the comic reader: a page curling around a cylinder like paper (Curl), or swinging
//! on its spine like a stiff card (Flip). Everything here works in the turning sheet's own frame: `w` × `h`,
//! the spine (where the page is bound) along the left edge x = 0, and the page peeled from the right edge.
//! The reader mirrors it for right-to-left books and turns the grid points into textured triangles.
//! The Android app uses the same maths (`android/core/.../reading/PageTurn.kt`).

use std::f32::consts::PI;

/// How the reader shows a page turn (the `reader.<user>.turn` setting).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Curl,
    Flip,
    /// The page changes at once, as before page turns were animated.
    Off,
}

impl Style {
    pub fn from_setting(s: Option<&str>) -> Style {
        match s {
            Some("flip") => Style::Flip,
            Some("none") => Style::Off,
            _ => Style::Curl,
        }
    }

    pub fn setting(self) -> &'static str {
        match self {
            Style::Curl => "curl",
            Style::Flip => "flip",
            Style::Off => "none",
        }
    }
}

/// A grid point of the turning page after the turn: where it shows (sheet frame), how far it's lifted off
/// the page underneath, whether the back of the paper faces the reader there, and how much light it
/// catches (1 is a flat page, less is shaded).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub back: bool,
    pub light: f32,
}

/// The line the paper bends along, the direction it's peeled towards (a unit vector pointing from the
/// fold to the free edge) and the radius of the bend.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fold {
    pub px: f32,
    pub py: f32,
    pub dx: f32,
    pub dy: f32,
    pub r: f32,
}

/// Where the lifted corner is at `progress` (0 flat … 1 turned over) when the page is held at height
/// `grab` (0 top … `h` bottom). Returns the corner's resting point and where it is now. Held near the
/// middle the page folds straight down; held low or high its nearest corner leads, rising towards the
/// hand mid-turn. The page stays bound at the spine, so the corner never pulls further from the spine
/// than the paper allows.
pub fn drag_point(progress: f32, w: f32, h: f32, grab: f32) -> ((f32, f32), (f32, f32)) {
    let p = progress.clamp(0.0, 1.0);
    let grab = grab.clamp(0.0, h);
    let middle = h <= 0.0 || (grab / h - 0.5).abs() < 0.15;
    let cy = if middle {
        grab
    } else if grab > h / 2.0 {
        h
    } else {
        0.0
    };
    let lift = (3.0 * p).min(3.0 * (1.0 - p)).min(1.0);
    let mut d = (w - 2.0 * w * p, cy + (grab - cy) * lift);
    for (ax, ay, len) in [
        (0.0, cy, w),
        (0.0, 0.0, (w * w + cy * cy).sqrt()),
        (0.0, h, (w * w + (h - cy) * (h - cy)).sqrt()),
    ] {
        let (vx, vy) = (d.0 - ax, d.1 - ay);
        let dist = (vx * vx + vy * vy).sqrt();
        if dist > len && dist > 0.0 {
            d = (ax + vx * len / dist, ay + vy * len / dist);
        }
    }
    ((w, cy), d)
}

/// The fold for a curl at `progress`, or None while the page lies flat.
pub fn fold(progress: f32, w: f32, h: f32, grab: f32) -> Option<Fold> {
    let ((cx, cy), (x, y)) = drag_point(progress, w, h, grab);
    let (vx, vy) = (cx - x, cy - y);
    let len = (vx * vx + vy * vy).sqrt();
    if len < 0.5 {
        return None;
    }
    let (dx, dy) = (vx / len, vy / len);
    // A small bend while the page starts to lift, up to about a twelfth of the page's width.
    let r = (len / 6.0).min(w * 0.085).max(0.01);
    // Far enough back from the corner that, wrapped over the bend, the corner lands where it's held.
    let a = (len + PI * r) / 2.0;
    Some(Fold {
        px: cx - dx * a,
        py: cy - dy * a,
        dx,
        dy,
        r,
    })
}

/// Where the point (x, y) of the page goes when it's curled along `f`: the part before the fold stays
/// flat, the next stretch wraps round a cylinder of radius r, and the rest lies on top, face down.
pub fn curl_point(f: &Fold, x: f32, y: f32) -> Point {
    let s = (x - f.px) * f.dx + (y - f.py) * f.dy;
    if s <= 0.0 {
        return Point {
            x,
            y,
            z: 0.0,
            back: false,
            light: 1.0,
        };
    }
    let (s2, z, back, light) = if s < PI * f.r {
        let th = s / f.r;
        (
            f.r * th.sin(),
            f.r * (1.0 - th.cos()),
            th > PI / 2.0,
            0.62 + 0.38 * th.cos().abs(),
        )
    } else {
        (PI * f.r - s, 2.0 * f.r, true, 1.0)
    };
    Point {
        x: x + f.dx * (s2 - s),
        y: y + f.dy * (s2 - s),
        z,
        back,
        light,
    }
}

/// Where the point (x, y) goes when the page swings on its spine like a card, `progress` 0 flat … 1 over,
/// seen in perspective from in front of the page.
pub fn flip_point(progress: f32, w: f32, h: f32, x: f32, y: f32) -> Point {
    let th = PI * progress.clamp(0.0, 1.0);
    let (c, s) = (th.cos(), th.sin());
    let z = x * s;
    let eye = 2.5 * w.max(h);
    let k = eye / (eye - z);
    Point {
        x: x * c * k,
        y: h / 2.0 + (y - h / 2.0) * k,
        z,
        back: c < 0.0,
        light: 0.6 + 0.4 * c.abs(),
    }
}

/// How far a held page has turned: dragging a whole page width towards the spine turns it over. `along`
/// is how far the pointer moved towards the spine since it took hold, `forward` whether it took hold of
/// the flat page (true) or of the page already turned over, being pulled back (false).
pub fn held_progress(along: f32, w: f32, forward: bool) -> f32 {
    let moved = if w > 0.0 { along / w } else { 0.0 };
    if forward {
        moved.clamp(0.0, 1.0)
    } else {
        (1.0 + moved).clamp(0.0, 1.0)
    }
}

/// Where a page let go of settles: over if it was dragged a little way from where it started.
pub fn settle(progress: f32, forward: bool) -> f32 {
    if forward {
        if progress > 0.2 {
            1.0
        } else {
            0.0
        }
    } else if progress < 0.8 {
        0.0
    } else {
        1.0
    }
}

/// One frame of an animated turn: eases out towards `target`, never slower than a full turn in 0.8 s.
pub fn step_towards(progress: f32, target: f32, dt: f32) -> f32 {
    let gap = target - progress;
    let step = (gap.abs() * (1.0 - (-dt * 7.0).exp())).max(dt * 1.25);
    if step >= gap.abs() {
        target
    } else {
        progress + step * gap.signum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 600.0;
    const H: f32 = 900.0;

    fn grid(mut each: impl FnMut(f32, f32)) {
        for i in 0..=12 {
            for j in 0..=18 {
                each(W * i as f32 / 12.0, H * j as f32 / 18.0);
            }
        }
    }

    #[test]
    fn a_flat_page_doesnt_move() {
        assert_eq!(fold(0.0, W, H, H * 0.92), None);
        assert_eq!(drag_point(0.0, W, H, H * 0.92), ((W, H), (W, H)));
    }

    #[test]
    fn half_way_the_corner_is_over_and_the_spine_stays_put() {
        let f = fold(0.5, W, H, H * 0.92).unwrap();
        let corner = curl_point(&f, W, H);
        assert!(corner.back, "the corner shows the back of the paper");
        assert!(
            corner.x < W * 0.6,
            "the corner has moved towards the spine: {corner:?}"
        );
        for j in 0..=18 {
            let y = H * j as f32 / 18.0;
            let p = curl_point(&f, 0.0, y);
            assert_eq!(
                (p.x, p.y, p.back),
                (0.0, y, false),
                "the bound edge never moves"
            );
        }
    }

    #[test]
    fn turned_over_nothing_is_left_on_the_page() {
        for grab in [H * 0.92, H * 0.5, H * 0.05] {
            let f = fold(1.0, W, H, grab).unwrap();
            grid(|x, y| {
                let p = curl_point(&f, x, y);
                assert!(
                    p.x <= 0.5,
                    "({x}, {y}) still shows at {p:?} (held at {grab})"
                );
            });
        }
    }

    #[test]
    fn the_corner_moves_steadily_towards_the_spine() {
        let mut last = W + 1.0;
        for k in 1..=20 {
            let f = fold(k as f32 / 20.0, W, H, H * 0.92).unwrap();
            let c = curl_point(&f, W, H);
            assert!(c.x < last, "step {k}: {} then {}", last, c.x);
            last = c.x;
        }
    }

    #[test]
    fn the_curl_keeps_the_paper_its_own_length() {
        // Across the fold, two points a short way apart on the page stay about that far apart once curled.
        let f = fold(0.4, W, H, H / 2.0).unwrap();
        let (y, step) = (H / 2.0, 2.0);
        let mut x = 0.0;
        while x + step <= W {
            let (a, b) = (curl_point(&f, x, y), curl_point(&f, x + step, y));
            let dist = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt();
            assert!((dist - step).abs() < 0.05, "stretched at x = {x}: {dist}");
            x += step;
        }
    }

    #[test]
    fn flipping_swings_on_the_spine() {
        let quarter = flip_point(0.25, W, H, W, H / 2.0);
        assert!(!quarter.back && quarter.x < W && quarter.x > 0.0);
        assert_eq!(flip_point(0.25, W, H, 0.0, H / 2.0).x, 0.0);
        assert!(flip_point(0.75, W, H, W, H / 2.0).back);
        let over = flip_point(1.0, W, H, W, 0.0);
        assert!(
            (over.x + W).abs() < 0.5 && (over.y).abs() < 0.5,
            "lies flat on the other side: {over:?}"
        );
    }

    #[test]
    fn dragging_and_letting_go() {
        assert_eq!(held_progress(W / 2.0, W, true), 0.5);
        assert_eq!(held_progress(-50.0, W, true), 0.0);
        assert_eq!(held_progress(-W / 4.0, W, false), 0.75);
        assert_eq!(settle(0.3, true), 1.0);
        assert_eq!(settle(0.1, true), 0.0);
        assert_eq!(settle(0.6, false), 0.0);
        assert_eq!(settle(0.9, false), 1.0);
    }

    #[test]
    fn animated_turns_arrive() {
        let mut p = 0.0;
        let mut frames = 0;
        while p < 1.0 {
            p = step_towards(p, 1.0, 1.0 / 60.0);
            frames += 1;
            assert!(frames < 60, "a turn takes under a second");
        }
        assert_eq!(step_towards(0.5, 0.0, 10.0), 0.0);
    }

    #[test]
    fn style_setting_round_trips() {
        for s in [Style::Curl, Style::Flip, Style::Off] {
            assert_eq!(Style::from_setting(Some(s.setting())), s);
        }
        assert_eq!(Style::from_setting(None), Style::Curl);
    }
}
