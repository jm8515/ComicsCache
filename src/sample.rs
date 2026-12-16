//! A small generated sample library so a fresh install has something to browse and read.
//! All pictures are drawn in code (no third-party artwork).

use crate::formats;
use crate::imaging::{encode_jpeg, generated_page};
use crate::metadata::comicinfo::ComicInfo;
use std::path::{Path, PathBuf};

struct SampleSeries {
    folder: &'static str,
    name: &'static str,
    hue: f32,
    issues: &'static [&'static str],
    year: i32,
    writer: &'static str,
    artist: &'static str,
    genre: &'static str,
    rating: &'static str,
    manga: bool,
    tall: bool,
    summary: &'static str,
}

const SERIES: [SampleSeries; 5] = [
    SampleSeries {
        folder: "Starlight Rangers (2021)",
        name: "Starlight Rangers",
        hue: 0.58,
        issues: &["1", "2", "3", "4", "5", "6"],
        year: 2021,
        writer: "Mara Quill",
        artist: "Dev Okafor",
        genre: "Science Fiction, Adventure",
        rating: "Teen",
        manga: false,
        tall: false,
        summary: "Five cadets patrol the edge of a collapsing nebula.",
    },
    SampleSeries {
        folder: "Moonlit Garden (2019)",
        name: "Moonlit Garden",
        hue: 0.83,
        issues: &["1", "2", "3", "4"],
        year: 2019,
        writer: "Aiko Hanabusa",
        artist: "Aiko Hanabusa",
        genre: "Fantasy, Slice of Life",
        rating: "Everyone",
        manga: true,
        tall: false,
        summary: "A gardener tends flowers that only bloom under the moon.",
    },
    SampleSeries {
        folder: "Iron Harbor (2015)",
        name: "Iron Harbor",
        hue: 0.05,
        issues: &["1", "2", "3", "Annual 1"],
        year: 2015,
        writer: "R. T. Vance",
        artist: "Lena Brook",
        genre: "Crime, Drama",
        rating: "Mature 17+",
        manga: false,
        tall: false,
        summary: "Dock workers, smugglers and one stubborn detective.",
    },
    SampleSeries {
        folder: "Long Road (2022)",
        name: "Long Road",
        hue: 0.33,
        issues: &["1", "2"],
        year: 2022,
        writer: "Sol Park",
        artist: "Sol Park",
        genre: "Adventure",
        rating: "Everyone 10+",
        manga: false,
        tall: true,
        summary: "A vertical-scroll journey across a painted continent.",
    },
    SampleSeries {
        folder: "Paper Lanterns (2018)",
        name: "Paper Lanterns",
        hue: 0.12,
        issues: &["TPB 1"],
        year: 2018,
        writer: "Ines Moreau",
        artist: "Kai Linden",
        genre: "Mystery",
        rating: "Teen",
        manga: false,
        tall: false,
        summary: "A collected edition of the first lantern mysteries.",
    },
];

fn pages_for(s: &SampleSeries, seed: u32, count: u32) -> Vec<(String, Vec<u8>)> {
    let (w, h) = if s.tall { (480, 1800) } else { (420, 640) };
    let mut out = Vec::new();
    for p in 0..count {
        let img = generated_page(
            w,
            if p == 0 { 640 } else { h },
            (s.hue + seed as f32 * 0.03) % 1.0,
            seed * 7 + p,
            p == 0,
        );
        let jpg = encode_jpeg(&image::DynamicImage::ImageRgba8(img), 80).unwrap_or_default();
        out.push((format!("{:03}.jpg", p + 1), jpg));
    }
    out
}

/// Writes the sample library under `dir` and returns its root folder.
pub fn create(dir: &Path) -> Result<PathBuf, String> {
    let root = dir.join("Sample Library");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for (si, s) in SERIES.iter().enumerate() {
        let folder = root.join(s.folder);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        for (ii, num) in s.issues.iter().enumerate() {
            let annual = num.starts_with("Annual");
            let tpb = num.starts_with("TPB");
            let n = num.trim_start_matches("Annual ").trim_start_matches("TPB ");
            let file = if annual {
                format!("{} Annual {:0>3} ({}).cbz", s.name, n, s.year)
            } else if tpb {
                format!("{} TPB ({}).cbz", s.name, s.year)
            } else {
                format!("{} {:0>3} ({}).cbz", s.name, n, s.year + ii as i32 / 12)
            };
            let path = folder.join(&file);
            if path.exists() {
                continue;
            }
            let mut ci = ComicInfo::default();
            ci.set("Series", s.name);
            ci.set("Number", n);
            ci.set("Title", format!("Chapter {}", ii + 1));
            ci.set("Summary", s.summary);
            ci.set("Year", s.year.to_string());
            ci.set("Month", (ii % 12 + 1).to_string());
            ci.set("Writer", s.writer);
            ci.set("Penciller", s.artist);
            ci.set("Publisher", "Sample Press");
            ci.set("Genre", s.genre);
            ci.set("AgeRating", s.rating);
            ci.set("Tags", "sample");
            if s.manga {
                ci.set("Manga", "YesAndRightToLeft");
            }
            if annual {
                ci.set("Format", "Annual");
            }
            if s.name == "Iron Harbor" {
                ci.set("StoryArc", "Harbor Lights");
            }
            let count = if s.tall {
                6
            } else if tpb {
                16
            } else {
                10
            };
            let mut pages = pages_for(s, (si * 10 + ii) as u32, count);
            if tpb {
                // A back cover with an ISBN barcode, to show barcode reading.
                let bc = crate::barcode::render_ean13("9780306406157", 3, 90);
                let mut back =
                    image::RgbaImage::from_pixel(420, 640, image::Rgba([245, 240, 230, 255]));
                image::imageops::overlay(
                    &mut back,
                    &image::DynamicImage::ImageLuma8(bc).to_rgba8(),
                    60,
                    480,
                );
                pages.push(("999.png".into(), crate::imaging::encode_png(&back)?));
            }
            ci.set("PageCount", pages.len().to_string());
            formats::write_cbz(&path, &pages, Some(&ci.to_xml()))?;
        }
    }
    let oneshots = root.join("_oneshots");
    std::fs::create_dir_all(&oneshots).map_err(|e| e.to_string())?;
    let os = oneshots.join("The Lantern Keeper (2018).cbz");
    if !os.exists() {
        let pages = pages_for(&SERIES[4], 42, 8);
        formats::write_cbz(&os, &pages, None)?;
    }
    let novels = root.join("Novels");
    std::fs::create_dir_all(&novels).map_err(|e| e.to_string())?;
    let ep = novels.join("The Quiet Orbit (2020).epub");
    if !ep.exists() {
        let cover = crate::imaging::encode_png(&generated_page(300, 450, 0.66, 9, true))?;
        let chapters: Vec<(&str, &[&str])> = vec![
            ("Chapter One: Departure", &[
                "The station lights dimmed one by one as the shuttle pulled away. Ilse pressed her palm to the cold glass and watched home shrink to a single silver thread.",
                "Nobody spoke for the first hour. There was nothing to say that the silence did not already say better.",
                "When the engines finally settled into their long, low hum, the pilot turned around and smiled. \"Twelve days,\" she said. \"Get some sleep.\"",
            ]),
            ("Chapter Two: The Quiet", &[
                "Space was not black. That was the first thing Ilse learned. It was a deep, patient blue, full of faint smudges of light that might have been galaxies or might have been dust on the window.",
                "On the third day the radio stopped working. On the fourth day nobody minded.",
            ]),
            ("Chapter Three: Arrival", &[
                "The outpost was smaller than the pictures. A ring of white modules around a garden dome, glowing green against the dark.",
                "Ilse stepped out of the airlock and breathed air that smelled, impossibly, of rain.",
            ]),
        ];
        formats::epub::write_sample_epub(
            &ep,
            "The Quiet Orbit",
            "Ilse Varga",
            &chapters,
            &[("cover.png".to_string(), cover)],
        )?;
    }
    let mobi = novels.join("The Lighthouse Letters (2021).mobi");
    if !mobi.exists() {
        let cover = crate::imaging::encode_png(&generated_page(300, 450, 0.12, 11, true))?;
        let html = concat!(
            "<html><head><guide><reference type=\"toc\" title=\"Contents\" filepos=\"0\"/></guide></head><body>",
            "<h2>Letter One</h2><p>Dear Tomas, the lamp burned all night again. The ships stayed far out, as if they knew.</p>",
            "<p>I counted gulls instead of hours. There were eleven, then twelve, then none at all.</p>",
            "<mbp:pagebreak/><h2>Letter Two</h2><p>The storm came in sideways. I wrote your name on the window and the rain wrote over it.</p>",
            "<p>Come home before the fog does. Yours, M.</p></body></html>"
        );
        formats::mobi::write_sample_mobi(
            &mobi,
            "The Lighthouse Letters",
            "Mara Kestrel",
            html,
            &[cover],
            true,
        )?;
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sample_library_is_readable() {
        let dir = tempfile::tempdir().unwrap();
        let root = super::create(dir.path()).unwrap();
        let p = root
            .join("Moonlit Garden (2019)")
            .join("Moonlit Garden 001 (2019).cbz");
        let mut b = crate::formats::open(&p).unwrap();
        assert_eq!(b.pages().len(), 10);
        assert!(b.entry("ComicInfo.xml").is_some());
        let mut tpb = crate::formats::open(
            &root
                .join("Paper Lanterns (2018)")
                .join("Paper Lanterns TPB (2018).cbz"),
        )
        .unwrap();
        assert_eq!(
            crate::barcode::find_isbn_in_book(tpb.as_mut()).as_deref(),
            Some("9780306406157")
        );
    }
}
