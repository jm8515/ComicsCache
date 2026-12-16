//! EPUB reading: OPF metadata, spine, chapters as simple text blocks, and image-only detection
//! (picture-book EPUBs are shown in the page-based comic reader instead).
//!
//! The same `Epub` type also carries MOBI books: `formats::mobi` unpacks a MOBI file into memory
//! (chapters as HTML, images, metadata) and hands it over with `Epub::from_memory`, so chapters,
//! covers, thumbnails and the text readers work the same way for both formats.

use super::{natural_cmp, BookSource, Format, PageInfo};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct EpubMeta {
    pub title: String,
    pub creators: Vec<String>,
    pub publisher: String,
    pub date: String,
    pub description: String,
    pub subjects: Vec<String>,
    pub language: String,
    pub isbn: String,
    pub series: String,
    pub series_index: String,
}

#[derive(Clone, Debug)]
pub enum Block {
    Heading(u8, String),
    Para(String),
    Image(String),
    Rule,
}

#[derive(Clone, Debug)]
pub struct SpineItem {
    pub href: String,
    pub media_type: String,
}

/// Where the book's files live: a real EPUB zip, or files unpacked into memory (MOBI).
enum Store {
    Zip(zip::ZipArchive<File>),
    Memory(HashMap<String, Vec<u8>>),
}

impl Store {
    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        match self {
            Store::Zip(z) => read_entry(z, name),
            Store::Memory(m) => m.get(name).cloned(),
        }
    }
}

pub struct Epub {
    store: Store,
    format: Format,
    pub meta: EpubMeta,
    pub spine: Vec<SpineItem>,
    pub cover_href: Option<String>,
    pub image_only: bool,
    pages: Vec<PageInfo>,
    page_paths: Vec<String>,
    names_lower: HashMap<String, String>,
}

fn read_entry(zip: &mut zip::ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let mut e = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Resolves `href` relative to the directory of `base` (both zip paths).
pub fn resolve(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or("");
    let href = urlencoding::decode(href)
        .map(|c| c.to_string())
        .unwrap_or_else(|_| href.to_string());
    let mut parts: Vec<&str> = if href.starts_with('/') {
        vec![]
    } else {
        base.rsplit_once('/')
            .map(|(d, _)| d.split('/').collect())
            .unwrap_or_default()
    };
    for seg in href.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Makes typical XHTML parse as XML: replaces named HTML entities XML doesn't know.
fn xmlish(s: &str) -> String {
    let mut out = s.to_string();
    for (from, to) in [
        ("&nbsp;", "&#160;"),
        ("&mdash;", "&#8212;"),
        ("&ndash;", "&#8211;"),
        ("&hellip;", "&#8230;"),
        ("&rsquo;", "&#8217;"),
        ("&lsquo;", "&#8216;"),
        ("&rdquo;", "&#8221;"),
        ("&ldquo;", "&#8220;"),
        ("&copy;", "&#169;"),
        ("&eacute;", "&#233;"),
    ] {
        out = out.replace(from, to);
    }
    // Drop a DOCTYPE, which may declare entities roxmltree refuses.
    if let Some(start) = out.find("<!DOCTYPE") {
        if let Some(end) = out[start..].find('>') {
            out.replace_range(start..start + end + 1, "");
        }
    }
    out
}

fn strip_tags(s: &str) -> String {
    let re = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
    re.replace_all(s, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Epub {
    pub fn open(path: &Path) -> Result<Epub, String> {
        let f = File::open(path).map_err(|e| format!("Can't open {}: {e}", path.display()))?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Not a readable EPUB ({e})"))?;
        let names_lower: HashMap<String, String> = zip
            .file_names()
            .filter_map(Result::ok)
            .map(|n| (n.to_ascii_lowercase(), n.to_string()))
            .collect();
        let container = read_entry(&mut zip, "META-INF/container.xml")
            .ok_or("This EPUB has no META-INF/container.xml")?;
        let container = String::from_utf8_lossy(&container).to_string();
        let opf_path = {
            let text = xmlish(&container);
            let doc = roxmltree::Document::parse(&text)
                .map_err(|e| format!("Broken container.xml: {e}"))?;
            doc.descendants()
                .find(|n| n.has_tag_name("rootfile"))
                .and_then(|n| n.attribute("full-path"))
                .ok_or("container.xml doesn't point to a package file")?
                .to_string()
        };
        let opf = read_entry(&mut zip, &opf_path).ok_or("The EPUB package file is missing")?;
        let opf = String::from_utf8_lossy(&opf).to_string();
        let opf_text = xmlish(&opf);
        let doc = roxmltree::Document::parse(&opf_text)
            .map_err(|e| format!("Broken package file: {e}"))?;

        let mut meta = EpubMeta::default();
        let mut cover_id = None;
        for n in doc.descendants().filter(|n| n.is_element()) {
            let text = n.text().unwrap_or("").trim().to_string();
            match n.tag_name().name() {
                "title" if meta.title.is_empty() => meta.title = text,
                "creator" => meta.creators.push(text),
                "publisher" => meta.publisher = text,
                "date" if meta.date.is_empty() => meta.date = text,
                "description" => meta.description = strip_tags(&text),
                "subject" => meta.subjects.push(text),
                "language" => meta.language = text,
                "identifier" => {
                    let digits: String = text
                        .chars()
                        .filter(|c| c.is_ascii_digit() || *c == 'X')
                        .collect();
                    if text.to_ascii_lowercase().contains("isbn")
                        || digits.len() == 13
                        || digits.len() == 10
                    {
                        meta.isbn = digits;
                    }
                }
                "meta" => {
                    let name = n.attribute("name").unwrap_or("");
                    let content = n.attribute("content").unwrap_or("").to_string();
                    let prop = n.attribute("property").unwrap_or("");
                    if name == "cover" {
                        cover_id = Some(content.clone());
                    }
                    if name == "calibre:series" || prop == "belongs-to-collection" {
                        meta.series = if content.is_empty() {
                            text.clone()
                        } else {
                            content.clone()
                        };
                    }
                    if name == "calibre:series_index" || prop == "group-position" {
                        meta.series_index = if content.is_empty() {
                            text.clone()
                        } else {
                            content.clone()
                        };
                    }
                }
                _ => {}
            }
        }
        let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
        let mut cover_href = None;
        for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
            let id = item.attribute("id").unwrap_or("").to_string();
            let href = resolve(&opf_path, item.attribute("href").unwrap_or(""));
            let mt = item.attribute("media-type").unwrap_or("").to_string();
            let props = item.attribute("properties").unwrap_or("").to_string();
            if props.contains("cover-image") || cover_id.as_deref() == Some(id.as_str()) {
                cover_href = Some(href.clone());
            }
            manifest.insert(id, (href, mt, props));
        }
        let spine: Vec<SpineItem> = doc
            .descendants()
            .filter(|n| n.has_tag_name("itemref"))
            .filter_map(|n| manifest.get(n.attribute("idref")?))
            .map(|(href, mt, _)| SpineItem {
                href: href.clone(),
                media_type: mt.clone(),
            })
            .collect();

        let mut ep = Epub {
            store: Store::Zip(zip),
            format: Format::Epub,
            meta,
            spine,
            cover_href,
            image_only: false,
            pages: vec![],
            page_paths: vec![],
            names_lower,
        };
        ep.detect_image_only();
        Ok(ep)
    }

    /// A book whose files are already in memory (used for MOBI). `spine` lists the chapter files in
    /// reading order; every name in `spine` and `cover_href` must be a key of `files`.
    pub fn from_memory(
        format: Format,
        meta: EpubMeta,
        files: HashMap<String, Vec<u8>>,
        spine: Vec<SpineItem>,
        cover_href: Option<String>,
    ) -> Epub {
        let names_lower = files
            .keys()
            .map(|n| (n.to_ascii_lowercase(), n.clone()))
            .collect();
        let mut ep = Epub {
            store: Store::Memory(files),
            format,
            meta,
            spine,
            cover_href,
            image_only: false,
            pages: vec![],
            page_paths: vec![],
            names_lower,
        };
        ep.detect_image_only();
        ep
    }

    fn real_name(&self, path: &str) -> Option<String> {
        self.names_lower.get(&path.to_ascii_lowercase()).cloned()
    }

    pub fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let real = self.real_name(path)?;
        self.store.read(&real)
    }

    /// A book is image-only when every spine document carries pictures and almost no text.
    fn detect_image_only(&mut self) {
        let img_re = regex::Regex::new(
            r#"(?i)<(?:img[^>]+src|image[^>]+(?:xlink:)?href)\s*=\s*["']([^"']+)["']"#,
        )
        .unwrap();
        let mut paths = Vec::new();
        let mut text_chars = 0usize;
        let spine = self.spine.clone();
        for item in &spine {
            if item.media_type.starts_with("image/") {
                paths.push(item.href.clone());
                continue;
            }
            let Some(raw) = self.read(&item.href) else {
                continue;
            };
            let html = String::from_utf8_lossy(&raw).to_string();
            let body = html.split_once("<body").map(|x| x.1).unwrap_or(&html);
            text_chars += strip_tags(body)
                .chars()
                .filter(|c| c.is_alphanumeric())
                .count();
            for cap in img_re.captures_iter(body) {
                paths.push(resolve(&item.href, &cap[1]));
            }
        }
        let n = spine.len().max(1);
        self.image_only =
            !paths.is_empty() && text_chars / n < 40 && paths.len() + 1 >= spine.len();
        if self.image_only {
            paths.dedup();
            self.pages = paths
                .iter()
                .map(|p| PageInfo {
                    name: p.clone(),
                    size: 0,
                })
                .collect();
            self.page_paths = paths;
        } else {
            // Text books expose their images (for cover/thumbnail) but read through chapters.
            let mut imgs: Vec<String> = self
                .names_lower
                .values()
                .filter(|n| super::is_image_name(n))
                .cloned()
                .collect();
            imgs.sort_by(|a, b| natural_cmp(a, b));
            if let Some(c) = &self.cover_href {
                imgs.retain(|x| x != c);
                imgs.insert(0, c.clone());
            }
            self.pages = imgs
                .iter()
                .take(1)
                .map(|p| PageInfo {
                    name: p.clone(),
                    size: 0,
                })
                .collect();
            self.page_paths = imgs.into_iter().take(1).collect();
        }
    }

    pub fn chapter_count(&self) -> usize {
        self.spine.len()
    }

    /// Converts one spine document into simple blocks the text reader can lay out.
    pub fn chapter(&mut self, index: usize) -> Vec<Block> {
        let Some(item) = self.spine.get(index).cloned() else {
            return vec![];
        };
        let Some(raw) = self.read(&item.href) else {
            return vec![Block::Para(
                "(This chapter is missing from the file.)".into(),
            )];
        };
        let html = String::from_utf8_lossy(&raw).to_string();
        let mut blocks = Vec::new();
        match roxmltree::Document::parse(&xmlish(&html)) {
            Ok(doc) => {
                let body = doc
                    .descendants()
                    .find(|n| n.has_tag_name("body"))
                    .unwrap_or(doc.root_element());
                collect_blocks(body, &item.href, &mut blocks);
            }
            // Not well-formed XML (old EPUBs, every MOBI): read it as loose HTML instead.
            Err(_) => blocks = loose_html_blocks(&html, &item.href),
        }
        blocks
    }
}

/// Turns tag soup into blocks without needing well-formed XML: paragraphs, headings, line breaks,
/// images and rules survive; everything else becomes plain text.
pub fn loose_html_blocks(html: &str, base: &str) -> Vec<Block> {
    let body = match html.to_ascii_lowercase().find("<body") {
        Some(i) => html[i..].split_once('>').map(|x| x.1).unwrap_or(""),
        None => html,
    };
    let tag_re = regex::Regex::new(r"(?s)<!--.*?-->|<(/?)([A-Za-z][A-Za-z0-9:]*)([^>]*)>").unwrap();
    let src_re = regex::Regex::new(r#"(?i)\b(?:src|href)\s*=\s*["']([^"']+)["']"#).unwrap();
    let mut out = Vec::new();
    let mut text = String::new();
    let mut heading: Option<u8> = None;
    let mut skip = 0usize;
    let flush = |text: &mut String, heading: Option<u8>, out: &mut Vec<Block>| {
        let t = decode_entities(text)
            .split('\n')
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
        if !t.is_empty() {
            out.push(match heading {
                Some(l) => Block::Heading(l, t.replace('\n', " ")),
                None => Block::Para(t),
            });
        }
        text.clear();
    };
    let mut last = 0;
    for cap in tag_re.captures_iter(body) {
        let m = cap.get(0).unwrap();
        if skip == 0 {
            // Raw newlines in HTML are just spaces; only <br> makes a real line break.
            text.push_str(&body[last..m.start()].replace(['\r', '\n'], " "));
        }
        last = m.end();
        let Some(name) = cap.get(2) else { continue };
        let name = name.as_str().to_ascii_lowercase();
        let closing = !cap[1].is_empty();
        match name.as_str() {
            "script" | "style" | "head" => {
                if closing {
                    skip = skip.saturating_sub(1);
                } else if !cap[3].trim_end().ends_with('/') {
                    skip += 1;
                }
            }
            _ if skip > 0 => {}
            "br" => text.push('\n'),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                flush(&mut text, heading, &mut out);
                heading = if closing {
                    None
                } else {
                    name[1..].parse().ok()
                };
            }
            "p" | "div" | "li" | "blockquote" | "pre" | "dt" | "dd" | "tr" | "section"
            | "figcaption" | "mbp:pagebreak" | "table" | "ul" | "ol" => {
                flush(&mut text, heading, &mut out);
            }
            "hr" => {
                flush(&mut text, heading, &mut out);
                out.push(Block::Rule);
            }
            "img" | "image" if !closing => {
                if let Some(src) = src_re.captures(&cap[3]) {
                    flush(&mut text, heading, &mut out);
                    out.push(Block::Image(resolve(base, &src[1])));
                }
            }
            _ => {}
        }
    }
    if skip == 0 {
        text.push_str(&body[last..].replace(['\r', '\n'], " "));
    }
    flush(&mut text, heading, &mut out);
    out
}

/// Decodes the common named entities and every numeric one (`&#8217;`, `&#x2019;`).
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let re = regex::Regex::new(r"&(#[xX][0-9A-Fa-f]+|#[0-9]+|[A-Za-z]+);").unwrap();
    re.replace_all(s, |c: &regex::Captures| {
        let e = &c[1];
        let ch = if let Some(h) = e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")) {
            u32::from_str_radix(h, 16).ok().and_then(char::from_u32)
        } else if let Some(d) = e.strip_prefix('#') {
            d.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            match e {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('\u{2014}'),
                "ndash" => Some('\u{2013}'),
                "hellip" => Some('\u{2026}'),
                "rsquo" => Some('\u{2019}'),
                "lsquo" => Some('\u{2018}'),
                "rdquo" => Some('\u{201D}'),
                "ldquo" => Some('\u{201C}'),
                "copy" => Some('\u{a9}'),
                "eacute" => Some('\u{e9}'),
                _ => None,
            }
        };
        ch.map(|c| c.to_string())
            .unwrap_or_else(|| c[0].to_string())
    })
    .to_string()
}

fn inline_text(n: roxmltree::Node) -> String {
    let mut s = String::new();
    for d in n.descendants() {
        if d.is_text() {
            s.push_str(d.text().unwrap_or(""));
        } else if d.has_tag_name("br") {
            s.push('\n');
        }
    }
    s.split('\n')
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn collect_blocks(node: roxmltree::Node, base: &str, out: &mut Vec<Block>) {
    for child in node.children().filter(|c| c.is_element()) {
        let tag = child.tag_name().name().to_ascii_lowercase();
        match tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let t = inline_text(child);
                if !t.is_empty() {
                    out.push(Block::Heading(tag[1..].parse().unwrap_or(2), t));
                }
            }
            "p" | "li" | "blockquote" | "pre" | "dt" | "dd" | "figcaption" => {
                for img in child.descendants().filter(|d| d.has_tag_name("img")) {
                    if let Some(src) = img.attribute("src") {
                        out.push(Block::Image(resolve(base, src)));
                    }
                }
                let t = inline_text(child);
                if !t.is_empty() {
                    out.push(Block::Para(t));
                }
            }
            "img" => {
                if let Some(src) = child.attribute("src") {
                    out.push(Block::Image(resolve(base, src)));
                }
            }
            "image" => {
                let href = child
                    .attributes()
                    .find(|a| a.name() == "href")
                    .map(|a| a.value().to_string());
                if let Some(h) = href {
                    out.push(Block::Image(resolve(base, &h)));
                }
            }
            "hr" => out.push(Block::Rule),
            "script" | "style" | "head" => {}
            _ => {
                let has_block_children = child.children().any(|c| {
                    c.is_element()
                        && matches!(
                            c.tag_name().name(),
                            "p" | "div"
                                | "h1"
                                | "h2"
                                | "h3"
                                | "h4"
                                | "ul"
                                | "ol"
                                | "section"
                                | "img"
                                | "figure"
                                | "svg"
                                | "table"
                                | "blockquote"
                                | "hr"
                                | "image"
                        )
                });
                if has_block_children {
                    collect_blocks(child, base, out);
                } else {
                    let t = inline_text(child);
                    if !t.is_empty() {
                        out.push(Block::Para(t));
                    }
                }
            }
        }
    }
}

impl BookSource for Epub {
    fn format(&self) -> Format {
        self.format
    }
    fn pages(&self) -> &[PageInfo] {
        &self.pages
    }
    fn page(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let p = self
            .page_paths
            .get(index)
            .cloned()
            .ok_or("Page out of range")?;
        self.read(&p).ok_or_else(|| format!("Missing image {p}"))
    }
    fn entry(&mut self, name: &str) -> Option<Vec<u8>> {
        let lower = name.to_ascii_lowercase();
        let real = self
            .names_lower
            .iter()
            .find(|(k, _)| **k == lower || k.ends_with(&format!("/{lower}")))
            .map(|x| x.1.clone())?;
        self.store.read(&real)
    }
    fn entry_names(&self) -> Vec<String> {
        self.names_lower.values().cloned().collect()
    }
    fn as_epub(&mut self) -> Option<&mut Epub> {
        Some(self)
    }
}

/// Builds a small EPUB (used for the sample library and tests).
pub fn write_sample_epub(
    path: &Path,
    title: &str,
    author: &str,
    chapters: &[(&str, &[&str])],
    images: &[(String, Vec<u8>)],
) -> Result<(), String> {
    use std::io::Write;
    let f = File::create(path).map_err(|e| e.to_string())?;
    let mut w = zip::ZipWriter::new(f);
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let put = |w: &mut zip::ZipWriter<File>, name: &str, data: &[u8], o| -> Result<(), String> {
        w.start_file(name, o).map_err(|e| e.to_string())?;
        w.write_all(data).map_err(|e| e.to_string())
    };
    put(&mut w, "mimetype", b"application/epub+zip", stored)?;
    put(&mut w, "META-INF/container.xml", br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#, opt)?;
    let mut manifest = String::new();
    let mut spine = String::new();
    for (i, (heading, paras)) in chapters.iter().enumerate() {
        let body: String = paras
            .iter()
            .map(|p| format!("<p>{}</p>", crate::metadata::comicinfo::xml_escape(p)))
            .collect();
        let html = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>{h}</title></head><body><h1>{h}</h1>{body}</body></html>"#,
            h = crate::metadata::comicinfo::xml_escape(heading)
        );
        put(&mut w, &format!("OEBPS/ch{i}.xhtml"), html.as_bytes(), opt)?;
        manifest.push_str(&format!(
            r#"<item id="ch{i}" href="ch{i}.xhtml" media-type="application/xhtml+xml"/>"#
        ));
        spine.push_str(&format!(r#"<itemref idref="ch{i}"/>"#));
    }
    for (i, (name, data)) in images.iter().enumerate() {
        put(&mut w, &format!("OEBPS/{name}"), data, stored)?;
        let props = if i == 0 {
            r#" properties="cover-image""#
        } else {
            ""
        };
        manifest.push_str(&format!(
            r#"<item id="img{i}" href="{name}" media-type="image/png"{props}/>"#
        ));
    }
    let opf = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:isbn:9780000000002</dc:identifier><dc:title>{t}</dc:title><dc:creator>{a}</dc:creator><dc:publisher>Sample Press</dc:publisher><dc:language>en</dc:language><dc:subject>Adventure</dc:subject><dc:description>A short sample novel used to show the text reader.</dc:description></metadata><manifest>{manifest}</manifest><spine>{spine}</spine></package>"#,
        t = crate::metadata::comicinfo::xml_escape(title),
        a = crate::metadata::comicinfo::xml_escape(author)
    );
    put(&mut w, "OEBPS/content.opf", opf.as_bytes(), opt)?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(
            resolve("OEBPS/text/ch1.xhtml", "../img/a.png"),
            "OEBPS/img/a.png"
        );
        assert_eq!(
            resolve("OEBPS/content.opf", "ch%201.xhtml#x"),
            "OEBPS/ch 1.xhtml"
        );
    }

    #[test]
    fn reads_text_epub() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.epub");
        let png = crate::imaging::encode_png(&image::RgbaImage::from_pixel(
            3,
            3,
            image::Rgba([1, 2, 3, 255]),
        ))
        .unwrap();
        write_sample_epub(
            &p,
            "Tale & Co",
            "Ann Writer",
            &[
                (
                    "One",
                    &["Hello world, this is a reasonably long paragraph of text."],
                ),
                ("Two", &["More text here for the second chapter."]),
            ],
            &[("cover.png".into(), png)],
        )
        .unwrap();
        assert_eq!(super::super::sniff(&p), Some(Format::Epub));
        let mut e = Epub::open(&p).unwrap();
        assert_eq!(e.meta.title, "Tale & Co");
        assert_eq!(e.meta.creators, vec!["Ann Writer"]);
        assert_eq!(e.meta.isbn, "9780000000002");
        assert!(!e.image_only);
        assert_eq!(e.chapter_count(), 2);
        let blocks = e.chapter(0);
        assert!(matches!(&blocks[0], Block::Heading(1, t) if t == "One"));
        assert_eq!(e.pages().len(), 1, "cover is exposed for thumbnails");
    }

    #[test]
    fn loose_html_keeps_paragraphs_images_and_headings() {
        let html = "<html><head><style>p{x:y}</style></head><body><h2>Chapter <b>One</b></h2><p>It was a <i>dark</i>\nnight &amp; cold.<br>Next line &#8217;s</p><p><img recindex=\"1\" src=\"img/0001.jpg\"></p><mbp:pagebreak/>After<hr>end</body></html>";
        let b = loose_html_blocks(html, "text/part0001.html");
        assert!(matches!(&b[0], Block::Heading(2, t) if t == "Chapter One"));
        assert!(
            matches!(&b[1], Block::Para(t) if t == "It was a dark night & cold.\nNext line \u{2019}s"),
            "{:?}",
            b[1]
        );
        assert!(matches!(&b[2], Block::Image(p) if p == "text/img/0001.jpg"));
        assert!(matches!(&b[3], Block::Para(t) if t == "After"));
        assert!(matches!(b[4], Block::Rule));
        assert!(matches!(&b[5], Block::Para(t) if t == "end"));
    }
}
