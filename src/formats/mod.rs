//! One interface over every supported book format: list pages, read a page, read embedded files.

pub mod epub;
pub mod mobi;
pub mod pdf;

use std::cmp::Ordering;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Cbz,
    Cbr,
    Pdf,
    Epub,
    Mobi,
}

impl Format {
    pub fn as_str(&self) -> &'static str {
        match self {
            Format::Cbz => "cbz",
            Format::Cbr => "cbr",
            Format::Pdf => "pdf",
            Format::Epub => "epub",
            Format::Mobi => "mobi",
        }
    }

    pub fn from_str(s: &str) -> Option<Format> {
        Some(match s.to_ascii_lowercase().as_str() {
            "cbz" | "zip" => Format::Cbz,
            "cbr" | "rar" => Format::Cbr,
            "pdf" => Format::Pdf,
            "epub" => Format::Epub,
            "mobi" | "prc" | "azw" => Format::Mobi,
            _ => return None,
        })
    }

    pub fn from_extension(path: &Path) -> Option<Format> {
        Format::from_str(path.extension()?.to_str()?)
    }

    /// The extension a file of this real format should carry.
    pub fn proper_extension(&self) -> &'static str {
        self.as_str()
    }
}

/// Detects the real format from the first bytes of a file, ignoring its extension.
pub fn sniff(path: &Path) -> Option<Format> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 68];
    let mut n = 0;
    while n < head.len() {
        match f.read(&mut head[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    let head = &head[..n];
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        // EPUBs are zips with an epub mimetype entry.
        if let Ok(mut z) = zip::ZipArchive::new(File::open(path).ok()?) {
            if let Ok(mut m) = z.by_name("mimetype") {
                let mut s = String::new();
                let _ = m.read_to_string(&mut s);
                if s.trim() == "application/epub+zip" {
                    return Some(Format::Epub);
                }
            }
            if z.by_name("META-INF/container.xml").is_ok() {
                return Some(Format::Epub);
            }
        }
        return Some(Format::Cbz);
    }
    if head.starts_with(b"Rar!\x1a\x07") {
        return Some(Format::Cbr);
    }
    if head.starts_with(b"%PDF") {
        return Some(Format::Pdf);
    }
    if mobi::is_mobi(head) {
        return Some(Format::Mobi);
    }
    None
}

#[derive(Clone, Debug)]
pub struct PageInfo {
    pub name: String,
    pub size: u64,
}

pub trait BookSource: Send {
    fn format(&self) -> Format;
    fn pages(&self) -> &[PageInfo];
    fn page(&mut self, index: usize) -> Result<Vec<u8>, String>;
    /// Reads a non-page file stored inside the book (e.g. ComicInfo.xml), matched case-insensitively.
    fn entry(&mut self, name: &str) -> Option<Vec<u8>>;
    fn entry_names(&self) -> Vec<String>;
    /// Document-level details (PDF Info dictionary: Title, Author, Subject, Keywords).
    fn info(&self, _key: &str) -> Option<String> {
        None
    }
    /// Text EPUBs and MOBIs return chapters instead of image pages.
    fn as_epub(&mut self) -> Option<&mut epub::Epub> {
        None
    }
}

pub fn open(path: &Path) -> Result<Box<dyn BookSource>, String> {
    let fmt = sniff(path)
        .or_else(|| Format::from_extension(path))
        .ok_or_else(|| format!("Unsupported file: {}", path.display()))?;
    open_as(path, fmt)
}

pub fn open_as(path: &Path, fmt: Format) -> Result<Box<dyn BookSource>, String> {
    Ok(match fmt {
        Format::Cbz => Box::new(ZipBook::open(path)?),
        Format::Cbr => Box::new(RarBook::open(path)?),
        Format::Pdf => Box::new(pdf::PdfBook::open(path)?),
        Format::Epub => Box::new(epub::Epub::open(path)?),
        Format::Mobi => Box::new(mobi::open(path)?),
    })
}

pub const IMAGE_EXTS: [&str; 9] = [
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "avif", "jxl", "heic",
];

pub fn is_image_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let file = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
    if file.starts_with('.') || lower.contains("__macosx/") {
        return false;
    }
    IMAGE_EXTS.iter().any(|e| file.ends_with(&format!(".{e}")))
}

/// Natural ordering so "page2" sorts before "page10".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    bi.next();
                }
                let ta = na.trim_start_matches('0');
                let tb = nb.trim_start_matches('0');
                let o = ta
                    .len()
                    .cmp(&tb.len())
                    .then_with(|| ta.cmp(tb))
                    .then_with(|| na.len().cmp(&nb.len()));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

// ---------------------------------------------------------------- CBZ / ZIP

pub struct ZipBook {
    zip: zip::ZipArchive<File>,
    pages: Vec<PageInfo>,
    index: Vec<usize>,
}

impl ZipBook {
    pub fn open(path: &Path) -> Result<ZipBook, String> {
        let f = File::open(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
        let mut zip =
            zip::ZipArchive::new(f).map_err(|e| format!("Not a readable ZIP/CBZ ({e})"))?;
        let mut items = Vec::new();
        for i in 0..zip.len() {
            if let Ok(e) = zip.by_index_raw(i) {
                // zip 9 returns an error for a name it can't decode; such an entry is skipped.
                let Ok(name) = e.name() else { continue };
                if e.is_file() && is_image_name(&name) {
                    items.push((name.to_string(), e.size(), i));
                }
            }
        }
        items.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        let index = items.iter().map(|x| x.2).collect();
        let pages = items
            .into_iter()
            .map(|(name, size, _)| PageInfo { name, size })
            .collect();
        Ok(ZipBook { zip, pages, index })
    }
}

fn read_zip_entry<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    i: usize,
) -> Result<Vec<u8>, String> {
    let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(e.size() as usize);
    e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

impl BookSource for ZipBook {
    fn format(&self) -> Format {
        Format::Cbz
    }
    fn pages(&self) -> &[PageInfo] {
        &self.pages
    }
    fn page(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let i = *self.index.get(index).ok_or("Page out of range")?;
        read_zip_entry(&mut self.zip, i)
    }
    fn entry(&mut self, name: &str) -> Option<Vec<u8>> {
        let lower = name.to_ascii_lowercase();
        let idx = (0..self.zip.len()).find(|&i| {
            self.zip
                .by_index_raw(i)
                .map(|e| {
                    let Ok(n) = e.name() else { return false };
                    let n = n.to_ascii_lowercase();
                    n == lower || n.ends_with(&format!("/{lower}"))
                })
                .unwrap_or(false)
        })?;
        read_zip_entry(&mut self.zip, idx).ok()
    }
    fn entry_names(&self) -> Vec<String> {
        self.zip
            .file_names()
            .filter_map(Result::ok)
            .map(|s| s.to_string())
            .collect()
    }
}

// ---------------------------------------------------------------- CBR / RAR (RAR4 and RAR5)

pub struct RarBook {
    path: std::path::PathBuf,
    pages: Vec<PageInfo>,
    names: Vec<String>,
    /// RAR archives are often solid, so pages are decoded together once and kept.
    cache: Option<Vec<Vec<u8>>>,
}

impl RarBook {
    pub fn open(path: &Path) -> Result<RarBook, String> {
        let list = unrar::Archive::new(path)
            .open_for_listing()
            .map_err(|e| format!("Not a readable RAR/CBR ({e})"))?;
        let mut names = Vec::new();
        let mut items = Vec::new();
        for entry in list {
            let e = entry.map_err(|e| e.to_string())?;
            let name = e.filename.to_string_lossy().replace('\\', "/");
            if e.is_file() {
                if is_image_name(&name) {
                    items.push((name.clone(), e.unpacked_size));
                }
                names.push(name);
            }
        }
        items.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        Ok(RarBook {
            path: path.to_path_buf(),
            pages: items
                .into_iter()
                .map(|(name, size)| PageInfo { name, size })
                .collect(),
            names,
            cache: None,
        })
    }

    fn extract(&self, wanted: &dyn Fn(&str) -> bool) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut out = Vec::new();
        let mut arch = unrar::Archive::new(&self.path)
            .open_for_processing()
            .map_err(|e| e.to_string())?;
        while let Some(header) = arch.read_header().map_err(|e| e.to_string())? {
            let name = header.entry().filename.to_string_lossy().replace('\\', "/");
            arch = if header.entry().is_file() && wanted(&name) {
                let (data, rest) = header.read().map_err(|e| e.to_string())?;
                out.push((name, data));
                rest
            } else {
                header.skip().map_err(|e| e.to_string())?
            };
        }
        Ok(out)
    }

    fn ensure_cache(&mut self) -> Result<(), String> {
        if self.cache.is_none() {
            let mut all = self.extract(&|n| is_image_name(n))?;
            all.sort_by(|a, b| natural_cmp(&a.0, &b.0));
            self.cache = Some(all.into_iter().map(|x| x.1).collect());
        }
        Ok(())
    }
}

impl BookSource for RarBook {
    fn format(&self) -> Format {
        Format::Cbr
    }
    fn pages(&self) -> &[PageInfo] {
        &self.pages
    }
    fn page(&mut self, index: usize) -> Result<Vec<u8>, String> {
        self.ensure_cache()?;
        self.cache
            .as_ref()
            .and_then(|c| c.get(index).cloned())
            .ok_or_else(|| "Page out of range".into())
    }
    fn entry(&mut self, name: &str) -> Option<Vec<u8>> {
        let lower = name.to_ascii_lowercase();
        let found = self
            .extract(&|n| {
                let n = n.to_ascii_lowercase();
                n == lower || n.ends_with(&format!("/{lower}"))
            })
            .ok()?;
        found.into_iter().next().map(|x| x.1)
    }
    fn entry_names(&self) -> Vec<String> {
        self.names.clone()
    }
}

/// Rewrites a book as a CBZ (all images plus ComicInfo.xml). Used by CBR→CBZ conversion and page removal.
pub fn write_cbz(
    dest: &Path,
    pages: &[(String, Vec<u8>)],
    comicinfo: Option<&str>,
) -> Result<(), String> {
    use std::io::Write;
    let tmp = dest.with_extension("cbz.partial");
    {
        let f = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut w = zip::ZipWriter::new(f);
        // Images are already compressed, so store them as-is.
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in pages {
            let n = name.rsplit('/').next().unwrap_or(name);
            w.start_file(n, stored).map_err(|e| e.to_string())?;
            w.write_all(data).map_err(|e| e.to_string())?;
        }
        if let Some(ci) = comicinfo {
            w.start_file("ComicInfo.xml", deflated)
                .map_err(|e| e.to_string())?;
            w.write_all(ci.as_bytes()).map_err(|e| e.to_string())?;
        }
        w.finish().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Reads every page of a book into memory with its name.
pub fn all_pages(src: &mut dyn BookSource) -> Result<Vec<(String, Vec<u8>)>, String> {
    let names: Vec<String> = src.pages().iter().map(|p| p.name.clone()).collect();
    let mut out = Vec::with_capacity(names.len());
    for (i, n) in names.into_iter().enumerate() {
        out.push((n, src.page(i)?));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort() {
        let mut v = vec!["p10.jpg", "p2.jpg", "P1.jpg", "p02b.jpg"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["P1.jpg", "p2.jpg", "p02b.jpg", "p10.jpg"]);
    }

    #[test]
    fn image_names() {
        assert!(is_image_name("a/b/001.JPG"));
        assert!(!is_image_name("__MACOSX/._001.jpg"));
        assert!(!is_image_name("ComicInfo.xml"));
        assert!(is_image_name("x.webp"));
    }

    #[test]
    fn cbz_round_trip_and_sniff() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("book.cbr"); // wrong extension on purpose
        let png = crate::imaging::encode_png(&image::RgbaImage::from_pixel(
            4,
            6,
            image::Rgba([200, 10, 10, 255]),
        ))
        .unwrap();
        write_cbz(
            &p,
            &[
                ("10.png".into(), png.clone()),
                ("2.png".into(), png.clone()),
            ],
            Some("<ComicInfo><Series>X</Series></ComicInfo>"),
        )
        .unwrap();
        assert_eq!(sniff(&p), Some(Format::Cbz));
        let mut b = open(&p).unwrap();
        assert_eq!(b.pages().len(), 2);
        assert_eq!(b.pages()[0].name, "2.png");
        assert_eq!(b.page(1).unwrap(), png);
        assert!(String::from_utf8(b.entry("comicinfo.xml").unwrap())
            .unwrap()
            .contains("<Series>X"));
    }
}
