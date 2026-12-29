//! ComiDex design tokens, read from the bundled `design-system/css/tokens.css`, so the desktop window
//! and the web pages share one source of colours, radii, borders and shadows for all 14 themes.

use std::collections::HashMap;

pub const TOKENS_CSS: &str = include_str!("design-system/css/tokens.css");

/// (id, display name, is dark) — the same list as `design-system/theme.js`.
pub const THEMES: [(&str, &str, bool); 14] = [
    ("light", "Light", false),
    ("dark", "Noir", true),
    ("steel", "Steel", false),
    ("bolt", "Bolt", false),
    ("knight", "Knight", true),
    ("wildcard", "Wildcard", true),
    ("tycoon", "Tycoon", true),
    ("sovereign", "Sovereign", true),
    ("quartet", "Quartet", false),
    ("webslinger", "Webslinger", false),
    ("snikt", "Snikt", true),
    ("devourer", "Devourer", true),
    ("sentinel", "Sentinel", true),
    ("hardboiled", "Hardboiled", true),
];

/// Text on the ink sidebar and top chrome (`surface-chrome`). ComiDex: "text on the sidebar uses
/// `paper-50`"; `text-inverse` is only for `surface-inverse`, and in the ink themes (Noir, Knight,
/// Wildcard, Tycoon) it is near-black, which would vanish on the black sidebar.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
pub const CHROME_TEXT: &str = "paper-50";

/// Themes that were renamed or replaced: a saved old id opens its successor.
pub const RENAMED: [(&str, &str); 1] = [("carnival", "hardboiled")];

pub fn theme_id(id: &str) -> &'static str {
    let id = RENAMED.iter().find(|r| r.0 == id).map(|r| r.1).unwrap_or(id);
    THEMES.iter().find(|t| t.0 == id).map(|t| t.0).unwrap_or("light")
}

/// The setting value for "light by day, dark in the evening" instead of one theme. The web app
/// (`server/web_theme.js`) and the Android app (`ThemeChoice.kt`) follow the same rule with the same start values.
pub const AUTO: &str = "auto";

/// A saved theme choice: [`AUTO`], or a theme id that exists (see [`theme_id`]).
pub fn theme_choice(id: &str) -> &'static str {
    if id == AUTO { AUTO } else { theme_id(id) }
}

/// The (id, display name) of every light theme, or every dark one, in the order pickers list them.
pub fn themes(dark: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
    THEMES.into_iter().filter(move |t| t.2 == dark).map(|t| (t.0, t.1))
}

#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
pub fn theme_name(id: &str) -> &'static str {
    let id = theme_id(id);
    THEMES.iter().find(|t| t.0 == id).map(|t| t.1).unwrap_or("Light")
}

/// Whether `hour` (0 to 23) is daytime. The day may run past midnight (a night shift: 20 to 6), and is the
/// whole day when both ends are the same hour.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
pub fn is_daytime(hour: u32, day_starts: u8, night_starts: u8) -> bool {
    let (day, night) = (day_starts as u32, night_starts as u32);
    if day < night { (day..night).contains(&hour) } else { hour >= day || hour < night }
}

/// An hour of the day as people write it: `7:00 AM`.
pub fn hour_label(hour: u8) -> String {
    format!("{}:00 {}", if hour % 12 == 0 { 12 } else { hour % 12 }, if hour < 12 { "AM" } else { "PM" })
}

pub fn is_dark(id: &str) -> bool {
    let id = theme_id(id);
    THEMES.iter().find(|t| t.0 == id).map(|t| t.2).unwrap_or(false)
}

/// Every token for one theme, with `var(...)` references resolved.
pub fn tokens(theme: &str) -> HashMap<String, String> {
    let theme = theme_id(theme);
    let mut raw: HashMap<String, String> = HashMap::new();
    let mut themed: HashMap<String, String> = HashMap::new();
    for (selector, body) in blocks(TOKENS_CSS) {
        let is_root = selector.split(',').any(|s| s.trim() == ":root");
        let is_theme = selector.contains(&format!("[data-theme=\"{theme}\"]"));
        if !is_root && !is_theme {
            continue;
        }
        for decl in body.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                let k = k.trim();
                if let Some(name) = k.strip_prefix("--") {
                    let target = if is_theme { &mut themed } else { &mut raw };
                    target.insert(name.to_string(), v.trim().to_string());
                }
            }
        }
    }
    raw.extend(themed);
    let keys: Vec<String> = raw.keys().cloned().collect();
    keys.into_iter().map(|k| {
        let v = resolve(&raw, &raw[&k], 0);
        (k, v)
    }).collect()
}

fn blocks(css: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        let selector = rest[..open].rsplit("*/").next().unwrap_or("").trim();
        out.push((selector, &rest[open + 1..open + close]));
        rest = &rest[open + close + 1..];
    }
    out
}

fn resolve(map: &HashMap<String, String>, value: &str, depth: u8) -> String {
    if depth > 8 {
        return value.to_string();
    }
    let mut out = String::new();
    let mut rest = value;
    while let Some(i) = rest.find("var(--") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 6..];
        let end = after.find(')').unwrap_or(after.len());
        let inner = &after[..end];
        let (name, fallback) = inner.split_once(',').map(|(a, b)| (a.trim(), Some(b.trim()))).unwrap_or((inner.trim(), None));
        match map.get(name) {
            Some(v) => out.push_str(&resolve(map, v, depth + 1)),
            None => out.push_str(fallback.unwrap_or("")),
        }
        rest = &after[(end + 1).min(after.len())..];
    }
    out.push_str(rest);
    out
}

/// Parses `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)` and `rgba(...)` into RGBA bytes.
pub fn parse_color(v: &str) -> Option<[u8; 4]> {
    let v = v.trim();
    if let Some(hex) = v.strip_prefix('#') {
        let h = |s: &str| u8::from_str_radix(s, 16).ok();
        return match hex.len() {
            3 => {
                let c: Vec<u8> = hex.chars().filter_map(|c| u8::from_str_radix(&c.to_string(), 16).ok()).map(|x| x * 17).collect();
                (c.len() == 3).then(|| [c[0], c[1], c[2], 255])
            }
            6 => Some([h(&hex[0..2])?, h(&hex[2..4])?, h(&hex[4..6])?, 255]),
            8 => Some([h(&hex[0..2])?, h(&hex[2..4])?, h(&hex[4..6])?, h(&hex[6..8])?]),
            _ => None,
        };
    }
    let inner = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb("))?.trim_end_matches(')');
    let parts: Vec<f32> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() < 3 {
        return None;
    }
    let a = parts.get(3).map(|a| (a * 255.0).round() as u8).unwrap_or(255);
    Some([parts[0] as u8, parts[1] as u8, parts[2] as u8, a])
}

/// Parses a size like `3px` or `0`.
pub fn parse_px(v: &str) -> Option<f32> {
    v.trim().trim_end_matches("px").parse().ok()
}

/// Parses a hard shadow such as `4px 4px 0 #121212` into (x, y, colour).
pub fn parse_shadow(v: &str) -> Option<(f32, f32, [u8; 4])> {
    let first = v.split("),").next().unwrap_or(v);
    let mut nums = Vec::new();
    let mut colour = None;
    let mut rest = first.trim();
    while !rest.is_empty() {
        if rest.starts_with('#') || rest.starts_with("rgb") {
            let end = if rest.starts_with("rgb") { rest.find(')').map(|i| i + 1).unwrap_or(rest.len()) } else { rest.find(' ').unwrap_or(rest.len()) };
            colour = parse_color(&rest[..end]);
            rest = rest[end..].trim_start();
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            if let Some(n) = parse_px(&rest[..end]) {
                nums.push(n);
            }
            rest = rest[end..].trim_start();
        }
    }
    Some((*nums.first()?, *nums.get(1)?, colour?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_resolves_core_roles() {
        for (id, _, _) in THEMES {
            let t = tokens(id);
            for role in ["md-sys-color-primary", "md-sys-color-on-primary", "md-sys-color-surface", "md-sys-color-on-surface", "surface-card", "border-ink", "text-muted", "accent-secondary", "reader-bg"] {
                let v = t.get(role).unwrap_or_else(|| panic!("{id}: missing {role}"));
                assert!(parse_color(v).is_some(), "{id}: {role} = {v}");
            }
            assert!(parse_shadow(&t["shadow-pop"]).is_some(), "{id}: shadow-pop");
            assert_eq!(parse_px(&t["border-base"]), Some(3.0));
        }
    }

    fn luminance(c: [u8; 4]) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
    }

    fn contrast(a: [u8; 4], b: [u8; 4]) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn sidebar_text_reads_in_every_theme() {
        for (id, _, _) in THEMES {
            let t = tokens(id);
            let chrome = parse_color(&t["surface-chrome"]).unwrap();
            let text = parse_color(&t[CHROME_TEXT]).unwrap();
            let ratio = contrast(chrome, text);
            assert!(ratio >= 4.5, "{id}: sidebar text {} on {} is only {ratio:.1}:1", t[CHROME_TEXT], t["surface-chrome"]);
        }
    }

    #[test]
    fn text_on_every_role_passes_aa_in_every_theme() {
        let pairs = [
            ("md-sys-color-on-primary", "md-sys-color-primary"),
            ("md-sys-color-on-secondary-container", "md-sys-color-secondary-container"),
            ("md-sys-color-on-tertiary", "md-sys-color-tertiary"),
            ("text-on-accent", "accent-primary"),
            ("text-on-yellow", "accent-secondary"),
            ("text-primary", "surface-page"),
            ("text-primary", "surface-card"),
            ("text-secondary", "surface-card"),
        ];
        for (id, _, _) in THEMES {
            let t = tokens(id);
            for (fg, bg) in pairs {
                let ratio = contrast(parse_color(&t[fg]).unwrap(), parse_color(&t[bg]).unwrap());
                assert!(ratio >= 4.5, "{id}: {fg} {} on {bg} {} is only {ratio:.1}:1", t[fg], t[bg]);
            }
        }
    }

    #[test]
    fn every_theme_has_its_own_banner_and_button_colours() {
        // No two themes may share both the primary action colour and the selection colour, so each looks different.
        let mut seen = std::collections::HashSet::new();
        for (id, _, _) in THEMES {
            let t = tokens(id);
            let key = (t["md-sys-color-primary"].to_uppercase(), t["md-sys-color-secondary-container"].to_uppercase());
            assert!(seen.insert(key), "{id} repeats another theme's colours");
        }
        assert_eq!(THEMES.len(), crate::design::THEMES.iter().map(|t| t.0).collect::<std::collections::HashSet<_>>().len());
    }

    #[test]
    fn themes_group_into_light_and_dark() {
        let names = |dark| themes(dark).map(|t| t.1).collect::<Vec<_>>();
        assert_eq!(names(false), ["Light", "Steel", "Bolt", "Quartet", "Webslinger"]);
        assert_eq!(names(true), ["Noir", "Knight", "Wildcard", "Tycoon", "Sovereign", "Snikt", "Devourer", "Sentinel", "Hardboiled"]);
        // The label has to match what you see: a light theme's page is lighter than its text.
        for (id, _, dark) in THEMES {
            let t = tokens(id);
            let page_is_darker = luminance(parse_color(&t["surface-page"]).unwrap()) < luminance(parse_color(&t["text-primary"]).unwrap());
            assert_eq!(page_is_darker, dark, "{id}");
            // theme.js groups the web app's picker, and has to agree.
            let js = include_str!("design-system/theme.js").lines().find(|l| l.contains(&format!("id: '{id}'"))).unwrap_or_else(|| panic!("{id} isn't in theme.js"));
            assert!(js.contains(if dark { "mode: 'dark'" } else { "mode: 'light'" }), "{id}: {js}");
        }
    }

    #[test]
    fn day_and_night_change_on_the_hour() {
        let day_hours = |from, to| (0..24).filter(|h| is_daytime(*h, from, to)).collect::<Vec<u32>>();
        assert_eq!(day_hours(7, 19), (7..19).collect::<Vec<_>>());
        assert_eq!(day_hours(20, 6), [0, 1, 2, 3, 4, 5, 20, 21, 22, 23], "a day that runs past midnight");
        assert_eq!(day_hours(7, 7).len(), 24);
        assert_eq!([0, 7, 12, 19].map(hour_label), ["12:00 AM", "7:00 AM", "12:00 PM", "7:00 PM"]);
    }

    #[test]
    fn themes_differ_and_parse_colours() {
        assert_ne!(tokens("light")["md-sys-color-surface"], tokens("dark")["md-sys-color-surface"]);
        assert_eq!(parse_color("#D92B24"), Some([0xd9, 0x2b, 0x24, 255]));
        assert_eq!(parse_color("rgba(18,18,18,.72)"), Some([18, 18, 18, 184]));
        assert_eq!(parse_shadow("4px 4px 0 #121212"), Some((4.0, 4.0, [0x12, 0x12, 0x12, 255])));
        assert_eq!(theme_id("nope"), "light");
        assert_eq!([theme_choice("auto"), theme_choice("snikt"), theme_choice("carnival"), theme_choice("nope")], ["auto", "snikt", "hardboiled", "light"]);
        // Carnival was replaced by Hardboiled; people who picked it move over.
        assert_eq!(theme_id("carnival"), "hardboiled");
        assert!(is_dark("carnival"));
    }
}
