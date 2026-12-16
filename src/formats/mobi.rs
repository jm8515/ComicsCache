//! MOBI (Mobipocket / older Kindle) books: PalmDB records, the MOBI and EXTH headers,
//! PalmDOC-compressed text and embedded images.
//!
//! A MOBI file is unpacked into memory and handed to the EPUB code (`Epub::from_memory`), so it
//! reads through the same chapter blocks, cover and thumbnail paths as an EPUB. Supported: MOBI 6
//! text with no compression or PalmDOC compression, in UTF-8 or Windows-1252, including the MOBI 6
//! part of "dual" MOBI/KF8 files. Not supported, with a clear error: DRM-protected books and the
//! rare Huffman (HUFF/CDIC) compression. KF8-only files (`.azw3`) aren't MOBI 6 and aren't read.

use super::epub::{Epub, EpubMeta, SpineItem};
use super::Format;
use std::collections::HashMap;
use std::path::Path;

/// Chapters without a page break are cut near this size so one chapter never holds a whole book.
const CHAPTER_TARGET: usize = 60_000;

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]]))
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4)
        .map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

/// True when the file starts like a Mobipocket book (PalmDB type "BOOKMOBI" or plain PalmDOC "TEXtREAd").
pub fn is_mobi(head: &[u8]) -> bool {
    matches!(head.get(60..68), Some(b"BOOKMOBI") | Some(b"TEXtREAd"))
}

/// Splits a PalmDB file into its records.
fn records(data: &[u8]) -> Result<Vec<&[u8]>, String> {
    let n = u16_at(data, 76).ok_or("This MOBI file is too short")? as usize;
    let mut offsets = Vec::with_capacity(n);
    for i in 0..n {
        let o = u32_at(data, 78 + i * 8).ok_or("This MOBI file's record list is cut off")? as usize;
        offsets.push(o);
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let start = offsets[i];
        let end = if i + 1 < n {
            offsets[i + 1]
        } else {
            data.len()
        };
        if start > end || end > data.len() {
            return Err("This MOBI file's records point outside the file".into());
        }
        out.push(&data[start..end]);
    }
    Ok(out)
}

/// PalmDOC (LZ77-style) decompression of one text record.
pub fn palmdoc_decompress(input: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 2);
    let mut i = 0;
    while i < input.len() {
        let c = input[i];
        i += 1;
        match c {
            0x01..=0x08 => {
                let end = (i + c as usize).min(input.len());
                out.extend_from_slice(&input[i..end]);
                i = end;
            }
            0x00 | 0x09..=0x7f => out.push(c),
            0x80..=0xbf => {
                let Some(&c2) = input.get(i) else { break };
                i += 1;
                let v = ((c as usize) << 8) | c2 as usize;
                let dist = (v >> 3) & 0x07ff;
                let len = (v & 0x07) + 3;
                if dist == 0 || dist > out.len() {
                    continue;
                }
                let start = out.len() - dist;
                for k in 0..len {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            0xc0..=0xff => {
                out.push(b' ');
                out.push(c ^ 0x80);
            }
        }
    }
    out
}

/// PalmDOC compression (used to write test and sample files): literals plus back-references.
pub fn palmdoc_compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        // Try a back-reference of 3–10 bytes within the last 2047 bytes.
        let mut best = (0usize, 0usize);
        let window_start = i.saturating_sub(2047);
        if i + 3 <= input.len() {
            for start in window_start..i {
                let mut l = 0;
                while l < 10 && i + l < input.len() && input[start + l] == input[i + l] {
                    l += 1;
                }
                if l >= 3 && l > best.1 {
                    best = (i - start, l);
                }
            }
        }
        if best.1 >= 3 {
            let v = 0x8000 | (best.0 << 3) | (best.1 - 3);
            out.push((v >> 8) as u8);
            out.push((v & 0xff) as u8);
            i += best.1;
            continue;
        }
        let c = input[i];
        if c == b' ' && i + 1 < input.len() && (0x40..=0x7f).contains(&input[i + 1]) {
            out.push(input[i + 1] ^ 0x80);
            i += 2;
        } else if c == 0 || (0x09..=0x7f).contains(&c) {
            out.push(c);
            i += 1;
        } else {
            // Bytes 0x01–0x08 and 0x80+ go out as a literal run.
            let mut n = 0;
            while n < 8
                && i + n < input.len()
                && (input[i + n] == 0
                    || (0x01..=0x08).contains(&input[i + n])
                    || input[i + n] >= 0x80)
            {
                n += 1;
            }
            let n = n.max(1);
            out.push(n as u8);
            out.extend_from_slice(&input[i..i + n]);
            i += n;
        }
    }
    out
}

/// Size of the "trailing entries" a text record carries after its text (MOBI extra data flags).
fn trailing_size(rec: &[u8], extra_flags: u16) -> usize {
    let mut num = 0usize;
    let mut flags = extra_flags >> 1;
    while flags != 0 {
        if flags & 1 != 0 {
            // A backwards variable-length integer at the end of what's left.
            let end = rec.len().saturating_sub(num);
            let (mut bitpos, mut result, mut p) = (0u32, 0usize, end);
            while p > 0 {
                let v = rec[p - 1];
                result |= ((v & 0x7f) as usize) << bitpos;
                bitpos += 7;
                p -= 1;
                if v & 0x80 != 0 || bitpos >= 28 {
                    break;
                }
            }
            num += result;
        }
        flags >>= 1;
    }
    if extra_flags & 1 != 0 {
        if let Some(&b) = rec.len().checked_sub(num + 1).and_then(|o| rec.get(o)) {
            num += (b & 0x3) as usize + 1;
        }
    }
    num.min(rec.len())
}

/// Windows-1252 to text (the bytes 0x80–0x9F differ from Latin-1).
fn cp1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{81}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{8D}',
        '\u{017D}', '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}',
        '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}',
        '\u{9D}', '\u{017E}', '\u{0178}',
    ];
    bytes
        .iter()
        .map(|&b| {
            if (0x80..0xa0).contains(&b) {
                HIGH[(b - 0x80) as usize]
            } else {
                b as char
            }
        })
        .collect()
}

fn image_ext(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if b.starts_with(b"\x89PNG") {
        Some("png")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.starts_with(b"BM") && b.len() > 14 {
        Some("bmp")
    } else {
        None
    }
}

/// Everything read out of a MOBI file.
pub struct MobiBook {
    pub meta: EpubMeta,
    /// The book's text as HTML.
    pub html: String,
    /// Images by their 1-based `recindex`, with file extension.
    pub images: Vec<(usize, &'static str, Vec<u8>)>,
    pub cover_recindex: Option<usize>,
}

/// Parses a whole MOBI file.
pub fn parse(data: &[u8]) -> Result<MobiBook, String> {
    if !is_mobi(data) {
        return Err("Not a MOBI file".into());
    }
    let recs = records(data)?;
    let r0 = *recs.first().ok_or("This MOBI file has no records")?;
    let compression = u16_at(r0, 0).ok_or("This MOBI file's header is cut off")?;
    let text_count = u16_at(r0, 8).unwrap_or(0) as usize;
    let encryption = u16_at(r0, 12).unwrap_or(0);
    if encryption != 0 {
        return Err("This MOBI book is DRM-protected, so it can't be opened".into());
    }
    if compression == 17480 {
        return Err(
            "This MOBI book uses Huffman compression, which ComicsCache can't read yet".into(),
        );
    }
    if compression != 1 && compression != 2 {
        return Err(format!(
            "This MOBI book uses an unknown compression ({compression})"
        ));
    }

    let mut meta = EpubMeta::default();
    let mut encoding = 1252u32;
    let mut extra_flags = 0u16;
    let mut first_image = usize::MAX;
    let mut cover_offset: Option<usize> = None;
    if r0.get(16..20) == Some(b"MOBI") {
        let header_len = u32_at(r0, 20).unwrap_or(0) as usize;
        encoding = u32_at(r0, 28).unwrap_or(1252);
        let name_off = u32_at(r0, 84).unwrap_or(0) as usize;
        let name_len = u32_at(r0, 88).unwrap_or(0) as usize;
        first_image = u32_at(r0, 108).map(|v| v as usize).unwrap_or(usize::MAX);
        if header_len >= 0xe4 {
            extra_flags = u16_at(r0, 0xf2).unwrap_or(0);
        }
        let decode = |b: &[u8]| -> String {
            if encoding == 65001 {
                String::from_utf8_lossy(b).to_string()
            } else {
                cp1252(b)
            }
        };
        if let Some(n) = r0.get(name_off..name_off + name_len) {
            meta.title = decode(n).trim().to_string();
        }
        let exth_flags = u32_at(r0, 128).unwrap_or(0);
        let exth = 16 + header_len;
        if exth_flags & 0x40 != 0 && r0.get(exth..exth + 4) == Some(b"EXTH") {
            let count = u32_at(r0, exth + 8).unwrap_or(0) as usize;
            let mut p = exth + 12;
            for _ in 0..count {
                let (Some(kind), Some(len)) = (u32_at(r0, p), u32_at(r0, p + 4)) else {
                    break;
                };
                let len = len as usize;
                if len < 8 {
                    break;
                }
                let Some(val) = r0.get(p + 8..p + len) else {
                    break;
                };
                let text = || decode(val).trim().to_string();
                match kind {
                    100 => meta.creators.push(text()),
                    101 => meta.publisher = text(),
                    103 => meta.description = text(),
                    104 => {
                        meta.isbn = text()
                            .chars()
                            .filter(|c| c.is_ascii_digit() || *c == 'X')
                            .collect()
                    }
                    105 => meta.subjects.push(text()),
                    106 => meta.date = text(),
                    201 if val.len() >= 4 => cover_offset = u32_at(val, 0).map(|v| v as usize),
                    503 => meta.title = text(),
                    524 => meta.language = text(),
                    _ => {}
                }
                p += len;
            }
        }
    }
    if meta.title.is_empty() {
        let raw = &data[..32.min(data.len())];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        meta.title = cp1252(&raw[..end]).replace('_', " ").trim().to_string();
    }

    // Text: records 1..=text_count, each stripped of trailing entries and decompressed.
    let mut raw = Vec::new();
    for rec in recs.iter().skip(1).take(text_count) {
        let body = &rec[..rec.len() - trailing_size(rec, extra_flags)];
        if compression == 2 {
            raw.extend(palmdoc_decompress(body));
        } else {
            raw.extend_from_slice(body);
        }
    }
    let html = if encoding == 65001 {
        String::from_utf8_lossy(&raw).to_string()
    } else {
        cp1252(&raw)
    };

    // Images: from the first image record onwards; `recindex` counts from 1 at that record.
    let mut images = Vec::new();
    if first_image != usize::MAX && first_image < recs.len() {
        for (i, rec) in recs.iter().enumerate().skip(first_image) {
            if let Some(ext) = image_ext(rec) {
                images.push((i - first_image + 1, ext, rec.to_vec()));
            }
        }
    }
    let cover_recindex = cover_offset
        .map(|o| o + 1)
        .filter(|ri| images.iter().any(|x| x.0 == *ri))
        .or_else(|| images.first().map(|x| x.0));
    Ok(MobiBook {
        meta,
        html,
        images,
        cover_recindex,
    })
}

/// Cuts the book's HTML into chapters at page breaks, then cuts any very long chapter at a
/// paragraph boundary.
pub fn split_chapters(html: &str) -> Vec<String> {
    let body = match html.to_ascii_lowercase().find("<body") {
        Some(i) => html[i..].split_once('>').map(|x| x.1).unwrap_or(""),
        None => html,
    };
    let body = match body.to_ascii_lowercase().rfind("</body") {
        Some(i) => &body[..i],
        None => body,
    };
    let brk = regex::Regex::new(r"(?i)<mbp:pagebreak\s*/?>").unwrap();
    let mut out = Vec::new();
    for part in brk.split(body) {
        let mut rest = part;
        while rest.len() > CHAPTER_TARGET * 2 {
            // '<' is ASCII, so wherever it's found is a safe place to cut the text.
            let bytes = rest.as_bytes();
            let cut = (CHAPTER_TARGET..bytes.len() - 1)
                .find(|&i| bytes[i] == b'<' && bytes[i + 1].to_ascii_lowercase() == b'p');
            let Some(cut) = cut else { break };
            out.push(rest[..cut].to_string());
            rest = &rest[cut..];
        }
        if super::epub::loose_html_blocks(rest, "")
            .iter()
            .next()
            .is_some()
        {
            out.push(rest.to_string());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Opens a MOBI file as an in-memory book that reads like an EPUB.
pub fn open(path: &Path) -> Result<Epub, String> {
    let data = std::fs::read(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
    let book = parse(&data)?;
    Ok(into_epub(book))
}

pub fn into_epub(book: MobiBook) -> Epub {
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let names: HashMap<usize, String> = book
        .images
        .iter()
        .map(|(ri, ext, _)| (*ri, format!("images/{ri:05}.{ext}")))
        .collect();
    // <img recindex="00012"> points at image record 12; give it a real file path.
    let img_re =
        regex::Regex::new(r#"(?i)<img\b([^>]*?)\brecindex\s*=\s*["']?0*(\d+)["']?([^>]*)>"#)
            .unwrap();
    let html = img_re
        .replace_all(&book.html, |c: &regex::Captures| {
            let ri: usize = c[2].parse().unwrap_or(0);
            match names.get(&ri) {
                Some(n) => format!(r#"<img src="{n}"{}{}>"#, &c[1], &c[3]),
                None => String::new(),
            }
        })
        .to_string();
    let mut spine = Vec::new();
    for (i, ch) in split_chapters(&html).into_iter().enumerate() {
        let name = format!("part{:04}.html", i + 1);
        files.insert(
            name.clone(),
            format!("<html><body>{ch}</body></html>").into_bytes(),
        );
        spine.push(SpineItem {
            href: name,
            media_type: "application/xhtml+xml".into(),
        });
    }
    let cover_href = book.cover_recindex.and_then(|ri| names.get(&ri).cloned());
    for (ri, _, bytes) in book.images {
        files.insert(names[&ri].clone(), bytes);
    }
    Epub::from_memory(Format::Mobi, book.meta, files, spine, cover_href)
}

/// Writes a small uncompressed-or-PalmDOC MOBI file (sample library and tests).
pub fn write_sample_mobi(
    path: &Path,
    title: &str,
    author: &str,
    html: &str,
    images: &[Vec<u8>],
    compress: bool,
) -> Result<(), String> {
    let text = html.as_bytes();
    let mut text_records: Vec<Vec<u8>> = text
        .chunks(4096)
        .map(|c| {
            if compress {
                palmdoc_compress(c)
            } else {
                c.to_vec()
            }
        })
        .collect();
    if text_records.is_empty() {
        text_records.push(Vec::new());
    }
    // Every text record gets one multibyte trailing byte (flag bit 0) to exercise trailing-entry handling.
    for r in &mut text_records {
        r.push(0x00);
    }
    let first_image = 1 + text_records.len();

    let mut exth = Vec::new();
    let mut exth_count = 0u32;
    let mut add = |kind: u32, val: &[u8]| {
        exth.extend_from_slice(&kind.to_be_bytes());
        exth.extend_from_slice(&((val.len() + 8) as u32).to_be_bytes());
        exth.extend_from_slice(val);
        exth_count += 1;
    };
    add(100, author.as_bytes());
    add(101, b"Sample Press");
    add(103, b"A short sample MOBI book.");
    add(104, b"9780000000019");
    add(524, b"en");
    if !images.is_empty() {
        add(201, &0u32.to_be_bytes());
    }
    let mut exth_block = b"EXTH".to_vec();
    exth_block.extend_from_slice(&((12 + exth.len()) as u32).to_be_bytes());
    exth_block.extend_from_slice(&exth_count.to_be_bytes());
    exth_block.extend_from_slice(&exth);
    while exth_block.len() % 4 != 0 {
        exth_block.push(0);
    }

    const MOBI_HEADER_LEN: usize = 0xe8;
    let mut r0 = vec![0u8; 16 + MOBI_HEADER_LEN];
    r0[0..2].copy_from_slice(&(if compress { 2u16 } else { 1u16 }).to_be_bytes());
    r0[4..8].copy_from_slice(&(text.len() as u32).to_be_bytes());
    r0[8..10].copy_from_slice(&(text_records.len() as u16).to_be_bytes());
    r0[10..12].copy_from_slice(&4096u16.to_be_bytes());
    r0[16..20].copy_from_slice(b"MOBI");
    r0[20..24].copy_from_slice(&(MOBI_HEADER_LEN as u32).to_be_bytes());
    r0[24..28].copy_from_slice(&2u32.to_be_bytes());
    r0[28..32].copy_from_slice(&65001u32.to_be_bytes());
    r0[36..40].copy_from_slice(&6u32.to_be_bytes());
    r0[80..84].copy_from_slice(&(first_image as u32).to_be_bytes());
    let name_off = r0.len() + exth_block.len();
    r0[84..88].copy_from_slice(&(name_off as u32).to_be_bytes());
    r0[88..92].copy_from_slice(&(title.len() as u32).to_be_bytes());
    r0[108..112].copy_from_slice(&(first_image as u32).to_be_bytes());
    r0[128..132].copy_from_slice(&0x40u32.to_be_bytes());
    r0[0xf2..0xf4].copy_from_slice(&1u16.to_be_bytes());
    r0.extend_from_slice(&exth_block);
    r0.extend_from_slice(title.as_bytes());
    r0.extend_from_slice(&[0, 0]);

    let mut recs: Vec<Vec<u8>> = vec![r0];
    recs.extend(text_records);
    recs.extend(images.iter().cloned());
    recs.push(b"FLIS\0\0\0\x08".to_vec());

    let mut out = vec![0u8; 78 + recs.len() * 8 + 2];
    let name: Vec<u8> = title
        .bytes()
        .filter(|b| b.is_ascii_alphanumeric() || *b == b' ')
        .take(31)
        .map(|b| if b == b' ' { b'_' } else { b })
        .collect();
    out[..name.len()].copy_from_slice(&name);
    out[60..68].copy_from_slice(b"BOOKMOBI");
    out[76..78].copy_from_slice(&(recs.len() as u16).to_be_bytes());
    let mut offset = out.len();
    for (i, r) in recs.iter().enumerate() {
        out[78 + i * 8..82 + i * 8].copy_from_slice(&(offset as u32).to_be_bytes());
        out[82 + i * 8 + 1..82 + i * 8 + 4]
            .copy_from_slice(&((i as u32 * 2) & 0xff_ffff).to_be_bytes()[1..]);
        offset += r.len();
    }
    for r in recs {
        out.extend_from_slice(&r);
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::epub::Block;

    #[test]
    fn palmdoc_round_trip() {
        let text =
            "<p>Hello hello hello, world! Hello hello hello, world! \u{e9}t\u{e9}</p>".repeat(20);
        let packed = palmdoc_compress(text.as_bytes());
        assert!(
            packed.len() < text.len(),
            "back-references should shrink repeated text"
        );
        assert_eq!(palmdoc_decompress(&packed), text.as_bytes());
    }

    #[test]
    fn palmdoc_known_codes() {
        // literal 'a', space+'b' (0xE2), a 2-byte literal run, then copy 3 bytes from 5 back.
        let input = [b'a', 0xe2, 0x02, 0x01, b'c', 0x80, 0x28];
        assert_eq!(
            palmdoc_decompress(&input),
            vec![b'a', b' ', b'b', 0x01, b'c', b'a', b' ', b'b']
        );
    }

    #[test]
    fn trailing_entries_are_stripped() {
        // One trailing entry of size 3 (flag bit 1) after a multibyte byte (flag bit 0).
        let rec = [b'x', b'y', 0x01, 0xaa, 0xbb, 0x83];
        assert_eq!(trailing_size(&rec, 0b11), 5);
        assert_eq!(trailing_size(&[b'x', 0x00], 1), 1);
    }

    #[test]
    fn windows_1252_text() {
        assert_eq!(
            cp1252(&[0x93, b'h', b'i', 0x94, 0xe9]),
            "\u{201C}hi\u{201D}\u{e9}"
        );
    }

    #[test]
    fn reads_mobi_with_chapters_images_and_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.mobi");
        let png = crate::imaging::encode_png(&image::RgbaImage::from_pixel(
            4,
            4,
            image::Rgba([200, 10, 10, 255]),
        ))
        .unwrap();
        let para =
            "<p>It was a long night on the station, and nobody slept a wink at all.</p>".repeat(30);
        let html = format!("<html><head><guide></guide></head><body><h1>One</h1>{para}<p><img recindex=\"00001\"></p><mbp:pagebreak/><h1>Two</h1><p>The end &amp; more.</p></body></html>");
        for compress in [false, true] {
            write_sample_mobi(
                &p,
                "Night Shift",
                "Ada Lune",
                &html,
                &[png.clone()],
                compress,
            )
            .unwrap();
            assert_eq!(crate::formats::sniff(&p), Some(Format::Mobi));
            let mut src = crate::formats::open(&p).unwrap();
            assert_eq!(src.format(), Format::Mobi);
            assert_eq!(src.pages().len(), 1, "the cover is exposed for thumbnails");
            assert_eq!(src.page(0).unwrap(), png);
            let ep = src.as_epub().unwrap();
            assert_eq!(ep.meta.title, "Night Shift");
            assert_eq!(ep.meta.creators, vec!["Ada Lune"]);
            assert_eq!(ep.meta.isbn, "9780000000019");
            assert_eq!(ep.meta.language, "en");
            assert!(!ep.image_only);
            assert_eq!(ep.chapter_count(), 2);
            let one = ep.chapter(0);
            assert!(matches!(&one[0], Block::Heading(1, t) if t == "One"));
            assert!(one
                .iter()
                .any(|b| matches!(b, Block::Image(p) if p == "images/00001.png")));
            let two = ep.chapter(1);
            assert!(matches!(&two[1], Block::Para(t) if t == "The end & more."));
            assert_eq!(ep.read("images/00001.png").unwrap(), png);
        }
    }

    #[test]
    fn refuses_drm() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("d.mobi");
        write_sample_mobi(&p, "Locked", "A", "<p>x</p>", &[], false).unwrap();
        let mut data = std::fs::read(&p).unwrap();
        let r0 = u32_at(&data, 78).unwrap() as usize;
        data[r0 + 12] = 0;
        data[r0 + 13] = 2;
        assert!(parse(&data).err().unwrap().contains("DRM"));
    }

    #[test]
    fn long_text_is_split() {
        let html = format!(
            "<body>{}</body>",
            "<p>words words words words words</p>".repeat(5000)
        );
        let parts = split_chapters(&html);
        assert!(parts.len() > 1);
        assert!(parts.iter().all(|p| p.len() < CHAPTER_TARGET * 3));
    }
}
