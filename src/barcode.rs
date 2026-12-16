//! Reads EAN-13 (ISBN) barcodes from page images, scanning many horizontal lines of the picture.

use crate::formats::BookSource;

// Widths (in modules) of the L-code digits; R-codes use the same widths, G-codes the reverse.
const L: [[u8; 4]; 10] = [
    [3, 2, 1, 1],
    [2, 2, 2, 1],
    [2, 1, 2, 2],
    [1, 4, 1, 1],
    [1, 1, 3, 2],
    [1, 2, 3, 1],
    [1, 1, 1, 4],
    [1, 3, 1, 2],
    [1, 2, 1, 3],
    [3, 1, 1, 2],
];
const PARITY: [&str; 10] = [
    "LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL",
    "LGGLGL",
];

fn best_digit(w: &[f32], reversed: bool) -> (u8, f32) {
    let mut best = (0u8, f32::MAX);
    for (d, pat) in L.iter().enumerate() {
        let err: f32 = (0..4)
            .map(|i| {
                let p = if reversed { pat[3 - i] } else { pat[i] } as f32;
                (w[i] - p).abs()
            })
            .sum();
        if err < best.1 {
            best = (d as u8, err);
        }
    }
    best
}

fn checksum_ok(d: &[u8; 13]) -> bool {
    let sum: u32 = d[..12]
        .iter()
        .enumerate()
        .map(|(i, &x)| x as u32 * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    (10 - sum % 10) % 10 == d[12] as u32
}

/// Decodes run lengths (starting with a dark bar) into 13 digits.
fn decode_runs(runs: &[u32]) -> Option<String> {
    if runs.len() < 59 {
        return None;
    }
    for start in (0..=runs.len() - 59).step_by(2) {
        let r = &runs[start..start + 59];
        let total: u32 = r.iter().sum();
        let m = total as f32 / 95.0;
        if m < 0.8 {
            continue;
        }
        let near = |x: u32| ((x as f32 / m) - 1.0).abs() < 0.7;
        if !(near(r[0]) && near(r[1]) && near(r[2]))
            || !(near(r[27]) && near(r[28]) && near(r[29]) && near(r[30]) && near(r[31]))
            || !(near(r[56]) && near(r[57]) && near(r[58]))
        {
            continue;
        }
        let mut digits = [0u8; 13];
        let mut parity = String::new();
        let mut bad = false;
        for k in 0..6 {
            let w: Vec<f32> = r[3 + k * 4..7 + k * 4].iter().map(|&x| x as f32).collect();
            let s: f32 = w.iter().sum();
            let w: Vec<f32> = w.iter().map(|x| x * 7.0 / s).collect();
            let (dl, el) = best_digit(&w, false);
            let (dg, eg) = best_digit(&w, true);
            if el.min(eg) > 1.6 {
                bad = true;
                break;
            }
            if el <= eg {
                digits[k + 1] = dl;
                parity.push('L');
            } else {
                digits[k + 1] = dg;
                parity.push('G');
            }
        }
        if bad {
            continue;
        }
        for k in 0..6 {
            let w: Vec<f32> = r[32 + k * 4..36 + k * 4]
                .iter()
                .map(|&x| x as f32)
                .collect();
            let s: f32 = w.iter().sum();
            let w: Vec<f32> = w.iter().map(|x| x * 7.0 / s).collect();
            let (d, e) = best_digit(&w, false);
            if e > 1.6 {
                bad = true;
                break;
            }
            digits[k + 7] = d;
        }
        if bad {
            continue;
        }
        let Some(first) = PARITY.iter().position(|p| *p == parity) else {
            continue;
        };
        digits[0] = first as u8;
        if checksum_ok(&digits) {
            return Some(digits.iter().map(|d| (b'0' + d) as char).collect());
        }
    }
    None
}

fn runs_of(row: &[u8], threshold: u8) -> Vec<u32> {
    let mut runs = Vec::new();
    let mut i = row.iter().position(|&p| p < threshold).unwrap_or(row.len());
    let mut dark = true;
    let mut len = 0u32;
    while i < row.len() {
        let is_dark = row[i] < threshold;
        if is_dark == dark {
            len += 1;
        } else {
            runs.push(len);
            len = 1;
            dark = is_dark;
        }
        i += 1;
    }
    if len > 0 && dark {
        runs.push(len);
    }
    runs
}

/// Finds an EAN-13 barcode anywhere in an image. Returns the 13 digits.
pub fn find_ean13(img: &image::DynamicImage) -> Option<String> {
    let img = if img.width() > 1600 {
        img.resize(
            1600,
            1600 * img.height() / img.width().max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img.clone()
    };
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    let steps = 80u32.min(h);
    for s in 0..steps {
        let y = (h - 1) * s / steps.max(1);
        let row: Vec<u8> = (0..w).map(|x| gray.get_pixel(x, y)[0]).collect();
        let (min, max) = row
            .iter()
            .fold((255u8, 0u8), |a, &p| (a.0.min(p), a.1.max(p)));
        if max.saturating_sub(min) < 60 {
            continue;
        }
        let t = ((min as u16 + max as u16) / 2) as u8;
        for rev in [false, true] {
            let r: Vec<u8> = if rev {
                row.iter().rev().copied().collect()
            } else {
                row.clone()
            };
            if let Some(code) = decode_runs(&runs_of(&r, t)) {
                return Some(code);
            }
        }
    }
    None
}

/// ISBN barcodes start with 978/979; other EAN-13 codes (e.g. UPC-based) are returned as-is too.
pub fn find_isbn_in_book(src: &mut dyn BookSource) -> Option<String> {
    let n = src.pages().len();
    if n == 0 {
        return None;
    }
    let mut candidates = vec![n - 1, 0];
    if n > 2 {
        candidates.push(n - 2);
    }
    candidates.dedup();
    for i in candidates {
        let Ok(bytes) = src.page(i) else { continue };
        let Ok(img) = crate::imaging::decode(&bytes) else {
            continue;
        };
        if let Some(code) = find_ean13(&img) {
            return Some(code);
        }
    }
    None
}

/// Draws an EAN-13 barcode (tests and sample books).
pub fn render_ean13(code: &str, module: u32, height: u32) -> image::GrayImage {
    let d: Vec<u8> = code.bytes().map(|b| b - b'0').collect();
    let mut bits = String::from("101");
    let parity = PARITY[d[0] as usize].as_bytes();
    for k in 0..6 {
        let pat = L[d[k + 1] as usize];
        let widths: Vec<u8> = if parity[k] == b'L' {
            pat.to_vec()
        } else {
            pat.iter().rev().copied().collect()
        };
        for (i, wd) in widths.iter().enumerate() {
            let c = if i % 2 == 0 { '0' } else { '1' };
            bits.extend(std::iter::repeat(c).take(*wd as usize));
        }
    }
    bits.push_str("01010");
    for k in 0..6 {
        for (i, wd) in L[d[k + 7] as usize].iter().enumerate() {
            let c = if i % 2 == 0 { '1' } else { '0' };
            bits.extend(std::iter::repeat(c).take(*wd as usize));
        }
    }
    bits.push_str("101");
    let quiet = 10 * module;
    let w = bits.len() as u32 * module + 2 * quiet;
    let mut img = image::GrayImage::from_pixel(w, height, image::Luma([255]));
    for (i, b) in bits.chars().enumerate() {
        if b == '1' {
            for x in 0..module {
                for y in 0..height {
                    img.put_pixel(quiet + i as u32 * module + x, y, image::Luma([0]));
                }
            }
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rendered_barcode() {
        let code = "9780306406157";
        let img = image::DynamicImage::ImageLuma8(render_ean13(code, 3, 60));
        assert_eq!(find_ean13(&img).as_deref(), Some(code));
        let flipped = img.fliph();
        assert_eq!(find_ean13(&flipped).as_deref(), Some(code));
    }

    #[test]
    fn checksum() {
        let d: Vec<u8> = "9780306406157".bytes().map(|b| b - b'0').collect();
        let mut a = [0u8; 13];
        a.copy_from_slice(&d);
        assert!(checksum_ok(&a));
        a[12] = 8;
        assert!(!checksum_ok(&a));
    }
}
