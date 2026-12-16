//! PDF support for comic-style PDFs: each page's largest embedded image becomes the page.
//! Text-only PDF pages can't be drawn without a full PDF renderer and report a clear error.

use super::{BookSource, Format, PageInfo};
use lopdf::{Document, Object, ObjectId};
use std::path::Path;

pub struct PdfBook {
    doc: Document,
    page_ids: Vec<ObjectId>,
    pages: Vec<PageInfo>,
}

impl PdfBook {
    pub fn open(path: &Path) -> Result<PdfBook, String> {
        let doc = Document::load(path).map_err(|e| format!("Not a readable PDF ({e})"))?;
        if doc.is_encrypted() {
            return Err("This PDF is password-protected".into());
        }
        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let pages = (0..page_ids.len())
            .map(|i| PageInfo {
                name: format!("page-{:04}", i + 1),
                size: 0,
            })
            .collect();
        Ok(PdfBook {
            doc,
            page_ids,
            pages,
        })
    }

    fn info_value(&self, key: &str) -> Option<String> {
        let info_ref = self.doc.trailer.get(b"Info").ok()?.as_reference().ok()?;
        let dict = self.doc.get_dictionary(info_ref).ok()?;
        match dict.get(key.as_bytes()).ok()? {
            Object::String(bytes, _) => Some(decode_pdf_string(bytes)),
            _ => None,
        }
    }
}

fn decode_pdf_string(b: &[u8]) -> String {
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..]
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

impl BookSource for PdfBook {
    fn format(&self) -> Format {
        Format::Pdf
    }
    fn pages(&self) -> &[PageInfo] {
        &self.pages
    }
    fn page(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let pid = *self.page_ids.get(index).ok_or("Page out of range")?;
        let images = self
            .doc
            .get_page_images(pid)
            .map_err(|_| "This PDF page has no picture to show".to_string())?;
        let img = images
            .iter()
            .max_by_key(|i| i.width * i.height)
            .ok_or("This PDF page has no picture to show (text PDFs aren't drawn yet)")?;
        let filters = img.filters.clone().unwrap_or_default();
        if filters.iter().any(|f| f == "DCTDecode") {
            return Ok(img.content.to_vec());
        }
        if filters
            .iter()
            .any(|f| f == "JPXDecode" || f == "JBIG2Decode" || f == "CCITTFaxDecode")
        {
            return Err(format!(
                "This PDF uses an image type that isn't supported yet ({})",
                filters.join(", ")
            ));
        }
        let stream = self
            .doc
            .get_object(img.id)
            .and_then(|o| o.as_stream())
            .map_err(|e| e.to_string())?;
        let raw = if filters.is_empty() {
            stream.content.clone()
        } else {
            stream.decompressed_content().map_err(|e| e.to_string())?
        };
        let (w, h) = (img.width.max(1) as u32, img.height.max(1) as u32);
        let bpc = img.bits_per_component.unwrap_or(8);
        if bpc != 8 {
            return Err("This PDF page uses an unusual image depth".into());
        }
        let cs = img.color_space.clone().unwrap_or_default();
        let px = (w * h) as usize;
        let rgb: Vec<u8> = if cs.contains("Gray") || raw.len() == px {
            raw.iter().take(px).flat_map(|&g| [g, g, g]).collect()
        } else if cs.contains("CMYK") || raw.len() == px * 4 {
            raw.chunks(4)
                .take(px)
                .flat_map(|c| {
                    let k = c[3] as f32 / 255.0;
                    let f = |v: u8| ((1.0 - v as f32 / 255.0) * (1.0 - k) * 255.0) as u8;
                    [f(c[0]), f(c[1]), f(c[2])]
                })
                .collect()
        } else {
            raw.into_iter().take(px * 3).collect()
        };
        let buf = image::RgbImage::from_raw(w, h, rgb).ok_or("Couldn't decode this PDF page")?;
        crate::imaging::encode_jpeg(&image::DynamicImage::ImageRgb8(buf), 90)
    }
    fn entry(&mut self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn entry_names(&self) -> Vec<String> {
        vec![]
    }
    fn info(&self, key: &str) -> Option<String> {
        self.info_value(key)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    /// Builds a one-page scanned-comic style PDF (a JPEG drawn full page) with a title.
    pub fn sample_pdf(path: &Path) {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let jpg = crate::imaging::encode_jpeg(
            &image::DynamicImage::ImageRgba8(crate::imaging::generated_page(40, 60, 0.5, 1, true)),
            85,
        )
        .unwrap();
        let img_id = doc.add_object(Stream::new(dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => 40, "Height" => 60, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode"}, jpg));
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            b"q 40 0 0 60 0 0 cm /Im0 Do Q".to_vec(),
        ));
        let page_id = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages_id, "Contents" => content_id, "Resources" => dictionary! {"XObject" => dictionary! {"Im0" => img_id}}, "MediaBox" => vec![0.into(), 0.into(), 40.into(), 60.into()]});
        doc.objects.insert(
            pages_id,
            Object::Dictionary(
                dictionary! {"Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1},
            ),
        );
        let catalog_id = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", catalog_id);
        let info_id = doc.add_object(dictionary! {"Title" => Object::string_literal("Scanned Sample"), "Author" => Object::string_literal("A. Artist")});
        doc.trailer.set("Info", info_id);
        doc.save(path).unwrap();
    }

    #[test]
    fn reads_image_pages_and_info() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.pdf");
        sample_pdf(&p);
        assert_eq!(crate::formats::sniff(&p), Some(Format::Pdf));
        let mut b = crate::formats::open(&p).unwrap();
        assert_eq!(b.pages().len(), 1);
        let page = b.page(0).unwrap();
        assert_eq!(crate::imaging::mime_of(&page), "image/jpeg");
        assert_eq!(b.info("Title").as_deref(), Some("Scanned Sample"));
        assert_eq!(b.info("Author").as_deref(), Some("A. Artist"));
    }
}
