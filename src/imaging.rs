//! Image decoding, thumbnails and on-the-fly conversion to browser-friendly formats.

use image::{DynamicImage, GenericImageView, ImageFormat};
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub fn mime_of(bytes: &[u8]) -> &'static str {
    match bytes {
        [0xFF, 0xD8, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [0xFF, 0x0A, ..] | [0, 0, 0, 0x0C, b'J', b'X', b'L', b' ', ..] => "image/jxl",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => "image/avif",
        _ => "application/octet-stream",
    }
}

pub fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    image::load_from_memory(bytes).map_err(|e| match mime_of(bytes) {
        "image/avif" | "image/jxl" => {
            format!("This page is {} which can't be shown yet", mime_of(bytes))
        }
        _ => format!("Couldn't decode image: {e}"),
    })
}

pub fn encode_jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let rgb = img.to_rgb8();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn encode_png(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Returns bytes a browser or reader app can show. JPEG/PNG/GIF pass through untouched;
/// WebP passes through only when the client says it accepts it; anything else becomes JPEG
/// (or PNG when it has transparency).
pub fn browser_safe(bytes: Vec<u8>, accepts_webp: bool) -> Result<(Vec<u8>, &'static str), String> {
    let mime = mime_of(&bytes);
    match mime {
        "image/jpeg" | "image/png" | "image/gif" => return Ok((bytes, mime)),
        "image/webp" if accepts_webp => return Ok((bytes, mime)),
        _ => {}
    }
    let img = decode(&bytes)?;
    if img.color().has_alpha() {
        Ok((encode_png(&img.to_rgba8())?, "image/png"))
    } else {
        Ok((encode_jpeg(&img, 88)?, "image/jpeg"))
    }
}

/// Makes a JPEG thumbnail that fits in `max` x (1.5 * max).
pub fn thumbnail(bytes: &[u8], max: u32) -> Result<Vec<u8>, String> {
    let img = decode(bytes)?;
    let t = img.thumbnail(max, max * 3 / 2);
    encode_jpeg(&t, 82)
}

pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::load_from_memory(bytes).ok().map(|i| i.dimensions())
}

pub fn thumb_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("thumbnails")
}

/// Thumbnails live in shards so no single folder gets huge.
pub fn book_thumb_path(data_dir: &Path, book_id: i64) -> PathBuf {
    thumb_dir(data_dir)
        .join(format!("{:03}", book_id % 1000))
        .join(format!("b{book_id}.jpg"))
}

pub fn series_thumb_path(data_dir: &Path, series_id: i64) -> PathBuf {
    thumb_dir(data_dir)
        .join("series")
        .join(format!("s{series_id}.jpg"))
}

/// Draws a simple generated cover (gradient + panel shapes), used for sample books.
pub fn generated_page(w: u32, h: u32, hue: f32, seed: u32, cover: bool) -> image::RgbaImage {
    let mut img = image::RgbaImage::new(w, h);
    let (r1, g1, b1) = hsv(hue, 0.65, 0.95);
    let (r2, g2, b2) = hsv((hue + 0.12) % 1.0, 0.8, 0.35);
    for y in 0..h {
        let t = y as f32 / h as f32;
        let c = image::Rgba([lerp(r1, r2, t), lerp(g1, g2, t), lerp(b1, b2, t), 255]);
        for x in 0..w {
            img.put_pixel(x, y, c);
        }
    }
    let white = image::Rgba([250, 248, 240, 255]);
    let ink = image::Rgba([25, 25, 35, 255]);
    if cover {
        // Title band and a big emblem.
        fill(&mut img, w / 12, h / 14, w - w / 6, h / 7, white);
        fill(
            &mut img,
            w / 12 + 6,
            h / 14 + 6,
            (w - w / 6).saturating_sub(12),
            (h / 7).saturating_sub(12),
            ink,
        );
        let cx = w / 2;
        let cy = h * 3 / 5;
        let rad = w / 4 + (seed % 5) * w / 60;
        for y in cy.saturating_sub(rad)..(cy + rad).min(h) {
            for x in cx.saturating_sub(rad)..(cx + rad).min(w) {
                let dx = x as i64 - cx as i64;
                let dy = y as i64 - cy as i64;
                let d2 = dx * dx + dy * dy;
                let r2 = (rad * rad) as i64;
                if d2 < r2 && d2 > r2 * 6 / 10 {
                    img.put_pixel(x, y, white);
                } else if d2 <= r2 * 6 / 10 && (dx + dy + seed as i64).rem_euclid(9) < 4 {
                    img.put_pixel(x, y, image::Rgba([255, 230, 120, 255]));
                }
            }
        }
    } else {
        // Comic page: white page with a grid of panels.
        fill(&mut img, 0, 0, w, h, white);
        let rows = 3;
        let m = w / 30;
        let ph = (h - m * (rows + 1)) / rows;
        for r in 0..rows {
            let split = (seed + r) % 3;
            let y = m + r * (ph + m);
            let cols = if split == 0 { 1 } else { 2 };
            let pw = (w - m * (cols + 1)) / cols;
            for c in 0..cols {
                let x = m + c * (pw + m);
                fill(&mut img, x, y, pw, ph, ink);
                let (pr, pg, pb) = hsv((hue + 0.07 * (r + c) as f32) % 1.0, 0.45, 0.9);
                fill(
                    &mut img,
                    x + 3,
                    y + 3,
                    pw.saturating_sub(6),
                    ph.saturating_sub(6),
                    image::Rgba([pr, pg, pb, 255]),
                );
                fill(&mut img, x + pw / 8, y + ph / 8, pw / 3, ph / 5, white);
            }
        }
    }
    img
}

fn fill(img: &mut image::RgbaImage, x: u32, y: u32, w: u32, h: u32, c: image::Rgba<u8>) {
    for yy in y..(y + h).min(img.height()) {
        for xx in x..(x + w).min(img.width()) {
            img.put_pixel(xx, yy, c);
        }
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t) as u8
}

pub fn hsv(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webp_is_converted_when_not_accepted() {
        let img = generated_page(40, 60, 0.3, 1, true);
        let mut webp = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut webp, ImageFormat::WebP)
            .unwrap();
        let webp = webp.into_inner();
        assert_eq!(mime_of(&webp), "image/webp");
        let (_, m) = browser_safe(webp.clone(), true).unwrap();
        assert_eq!(m, "image/webp");
        let (out, m) = browser_safe(webp, false).unwrap();
        assert!(m == "image/png" || m == "image/jpeg");
        assert!(decode(&out).is_ok());
    }

    #[test]
    fn thumbnails_shrink() {
        let png = encode_png(&generated_page(600, 900, 0.6, 2, false)).unwrap();
        let t = thumbnail(&png, 100).unwrap();
        let (w, h) = dimensions(&t).unwrap();
        assert!(w <= 100 && h <= 150);
    }
}
