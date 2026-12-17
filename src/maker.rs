//! "Create a CBZ": builds a new comic archive from a folder of images, images picked one by one, a PDF,
//! or an existing CBR/CBZ, with an optional ComicInfo.xml. The new file goes into the library's usual
//! folder layout (when the details name a series) or wherever the person chose to save it.
//!
//! Only CBZ is written: a CBR is a RAR archive, and RAR can only be written with RARLAB's licensed tool.
//! The source files are only read, never changed or removed.

use crate::ctx::Core;
use crate::formats::{self, Format};
use crate::jobs::JobCtx;
use crate::metadata::comicinfo::ComicInfo;
use crate::models::Series;
use crate::naming::{self, TokenValues};
use std::path::{Path, PathBuf};

/// Where the pages of the new book come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// Every image in a folder (and its subfolders), in natural name order.
    Folder(PathBuf),
    /// Images picked one by one, in the order given.
    Images(Vec<PathBuf>),
    /// A comic-style PDF: each page's picture becomes a page.
    Pdf(PathBuf),
    /// An existing CBR or CBZ, repacked as CBZ (CBR to CBZ conversion).
    Archive(PathBuf),
}

impl Source {
    pub fn is_empty(&self) -> bool {
        match self {
            Source::Images(v) => v.is_empty(),
            Source::Folder(p) | Source::Pdf(p) | Source::Archive(p) => p.as_os_str().is_empty(),
        }
    }

    /// A file name to suggest when the details don't give one: the folder's or file's own name.
    pub fn suggested_stem(&self) -> String {
        let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let name = match self {
            Source::Folder(p) => p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            Source::Pdf(p) | Source::Archive(p) => stem(p),
            Source::Images(v) => v.first().and_then(|p| p.parent()).and_then(|d| d.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        };
        if name.trim().is_empty() {
            "New comic".into()
        } else {
            naming::sanitize_path_component(&name)
        }
    }
}

/// Where the new file goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    /// The library's usual folder layout (Settings → Downloader → folder and file formats).
    Library(i64),
    /// A file the person chose.
    File(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Request {
    pub source: Source,
    /// The details to write as ComicInfo.xml. None keeps the ComicInfo.xml an archive already has.
    pub comicinfo: Option<ComicInfo>,
    pub dest: Destination,
}

/// The images of a folder, sorted the way a reader would page through them.
pub fn folder_images(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(String, PathBuf)> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/");
            formats::is_image_name(&rel).then(|| (rel, e.into_path()))
        })
        .collect();
    v.sort_by(|a, b| formats::natural_cmp(&a.0, &b.0));
    v.into_iter().map(|x| x.1).collect()
}

/// The file extension that fits an image's bytes, falling back to its name.
fn image_ext(data: &[u8], name: &str) -> String {
    let sniffed = match data {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'B', b'M', ..] => Some("bmp"),
        _ => None,
    };
    if let Some(e) = sniffed {
        return e.into();
    }
    let lower = name.to_ascii_lowercase();
    match lower.rsplit_once('.') {
        Some((_, e)) if formats::IMAGE_EXTS.contains(&e) => if e == "jpeg" { "jpg".into() } else { e.to_string() },
        _ => "jpg".into(),
    }
}

/// Gives pages tidy, zero-padded names (0001.jpg, 0002.png…) so every reader keeps their order.
pub fn number_pages(pages: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let width = pages.len().to_string().len().max(3);
    pages.into_iter().enumerate().map(|(i, (name, data))| (format!("{:0width$}.{}", i + 1, image_ext(&data, &name), width = width), data)).collect()
}

/// Named page images, in reading order.
pub type Pages = Vec<(String, Vec<u8>)>;

/// Reads every page of the source, plus the ComicInfo.xml an archive already carries.
pub fn collect_pages(src: &Source, job: &JobCtx) -> Result<(Pages, Option<ComicInfo>), String> {
    let read_files = |files: &[PathBuf]| -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut out = Vec::with_capacity(files.len());
        for (i, f) in files.iter().enumerate() {
            job.check()?;
            job.progress(i, files.len());
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            if !formats::is_image_name(&name) {
                return Err(format!("{name} isn't an image ({} are supported)", formats::IMAGE_EXTS.join(", ")));
            }
            out.push((name, std::fs::read(f).map_err(|e| format!("Couldn't read {}: {e}", f.display()))?));
        }
        Ok(out)
    };
    let book_pages = |path: &Path, want: &[Format]| -> Result<(Pages, Option<ComicInfo>), String> {
        let fmt = formats::sniff(path).or_else(|| Format::from_extension(path)).ok_or_else(|| format!("{} isn't a file ComicsCache can read", path.display()))?;
        if !want.contains(&fmt) {
            return Err(format!("{} is a {} file, not a {}", path.file_name().unwrap_or_default().to_string_lossy(), fmt.as_str().to_uppercase(), want.iter().map(|f| f.as_str().to_uppercase()).collect::<Vec<_>>().join(" or ")));
        }
        let mut book = formats::open_as(path, fmt)?;
        let existing = book.entry("ComicInfo.xml").and_then(|b| ComicInfo::parse(&String::from_utf8_lossy(&b)).ok());
        let total = book.pages().len();
        let mut out = Vec::with_capacity(total);
        for i in 0..total {
            job.check()?;
            job.progress(i, total);
            let name = book.pages()[i].name.clone();
            let data = book.page(i).map_err(|e| format!("Page {}: {e}", i + 1))?;
            out.push((name, data));
        }
        Ok((out, existing))
    };
    let (pages, existing) = match src {
        Source::Folder(dir) => {
            if !dir.is_dir() {
                return Err(format!("{} isn't a folder", dir.display()));
            }
            (read_files(&folder_images(dir))?, None)
        }
        Source::Images(files) => (read_files(files)?, None),
        Source::Pdf(p) => book_pages(p, &[Format::Pdf])?,
        Source::Archive(p) => book_pages(p, &[Format::Cbr, Format::Cbz])?,
    };
    if pages.is_empty() {
        return Err("There are no pages to put in the file (no images found)".into());
    }
    Ok((number_pages(pages), existing))
}

/// A whole number from a ComicInfo field.
fn num(ci: &ComicInfo, k: &str) -> Option<i64> {
    ci.get(k).trim().parse().ok()
}

/// The series type ComicInfo's Format implies, for the folder format and the $Type token.
fn kind(ci: &ComicInfo) -> &'static str {
    match ci.get("Format").to_ascii_lowercase().as_str() {
        "tpb" | "trade paperback" => "TPB",
        "gn" | "graphic novel" | "ogn" => "GN",
        _ => "",
    }
}

/// The library series these details belong to, if the library already has it.
fn existing_series(core: &Core, library_id: i64, ci: &ComicInfo) -> Option<Series> {
    let key = naming::match_key(ci.get("Series"));
    let year = ci.year();
    let all: Vec<Series> = core
        .db
        .with(|c| {
            let mut st = c.prepare(&format!("SELECT {} FROM series s WHERE s.library_id=?1 AND s.folder_path<>''", Series::COLS))?;
            let v = st.query_map([library_id], Series::from_row)?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    let mut matches: Vec<Series> = all.into_iter().filter(|s| naming::match_key(&s.name) == key).collect();
    // With a year, prefer the run that started closest to it.
    matches.sort_by_key(|s| match (s.year, year) {
        (Some(a), Some(b)) if b >= a => b - a,
        (Some(a), Some(b)) => 1000 + a - b,
        _ => 500,
    });
    matches.into_iter().next()
}

/// The full path the library's folder and file formats give these details, or why they can't be used.
pub fn library_path(core: &Core, library_id: i64, ci: &ComicInfo) -> Result<PathBuf, String> {
    let series = ci.get("Series").trim();
    if series.is_empty() {
        return Err("Fill in the series to file it in the library".into());
    }
    let lib = crate::repo::library(&core.db, library_id).ok_or("That library no longer exists")?;
    let st = core.settings();
    let year = ci.year();
    let volume = num(ci, "Volume").filter(|v| *v < 1000); // ComicInfo's Volume is often the start year.
    let kind = kind(ci);
    let folder = match existing_series(core, library_id, ci) {
        Some(s) => PathBuf::from(s.folder_path),
        None => {
            let fmt = if kind.is_empty() { &st.folder_format } else { &st.tpb_folder_format };
            let name = naming::apply_template(fmt, &TokenValues { series, issue: "", year, volume, publisher: ci.get("Publisher"), title: "", month: "", kind, arc: "", zero_pad: 0 });
            PathBuf::from(&lib.root_path).join(name)
        }
    };
    let mut issue = ci.get("Number").trim().to_string();
    if ci.get("Format").eq_ignore_ascii_case("annual") && !issue.is_empty() {
        issue = format!("Annual {issue}");
    }
    let month = format!("{:0>2}", ci.get("Month").trim());
    let month = if ci.get("Month").trim().is_empty() { "" } else { month.as_str() };
    let file = naming::apply_template(
        &st.file_format,
        &TokenValues { series, issue: &issue, year, volume, publisher: ci.get("Publisher"), title: ci.get("Title"), month, kind, arc: ci.get("StoryArc"), zero_pad: st.issue_zero_pad },
    );
    Ok(folder.join(format!("{file}.cbz")))
}

/// The library (if any) whose folder holds `path`.
fn library_holding(core: &Core, path: &Path) -> Option<i64> {
    crate::repo::libraries(&core.db).into_iter().filter(|l| !l.root_path.is_empty() && path.starts_with(&l.root_path)).max_by_key(|l| l.root_path.len()).map(|l| l.id)
}

/// Builds the CBZ. Returns where it was written.
pub fn make(core: &Core, job: &JobCtx, req: &Request) -> Result<PathBuf, String> {
    if req.source.is_empty() {
        return Err("Choose where the pages come from first".into());
    }
    let dest = match &req.dest {
        Destination::Library(id) => library_path(core, *id, req.comicinfo.as_ref().ok_or("Fill in the details to file it in the library")?)?,
        Destination::File(p) => {
            let mut p = p.clone();
            if !p.extension().map(|e| e.eq_ignore_ascii_case("cbz")).unwrap_or(false) {
                let mut s = p.into_os_string();
                s.push(".cbz");
                p = PathBuf::from(s);
            }
            p
        }
    };
    if dest.exists() {
        return Err(format!("{} already exists. Pick another name; ComicsCache won't replace a file.", dest.display()));
    }
    job.message("Reading pages");
    let (pages, existing) = collect_pages(&req.source, job)?;
    let mut ci = req.comicinfo.clone().or(existing);
    if let Some(c) = ci.as_mut() {
        c.set("PageCount", pages.len().to_string());
    }
    job.check()?;
    job.message("Writing the CBZ");
    let folder = dest.parent().ok_or("That isn't a file path")?.to_path_buf();
    std::fs::create_dir_all(&folder).map_err(|e| format!("Can't create {}: {e}", folder.display()))?;
    formats::write_cbz(&dest, &pages, ci.as_ref().map(|c| c.to_xml()).as_deref())?;
    // In a library folder: scan just that folder so the book shows up at once.
    let lib = match &req.dest {
        Destination::Library(id) => Some(*id),
        Destination::File(_) => library_holding(core, &dest),
    };
    if let Some(lib) = lib {
        let r = crate::scanner::scan_library(core, job, lib, Some(&folder))?;
        log::info!(target: "comicscache::maker", "Scanned {}: {}", folder.display(), r.summary());
    }
    crate::repo::add_history(&core.db, "Created", None, None, &format!("Created {} ({} pages)", dest.file_name().unwrap_or_default().to_string_lossy(), pages.len()));
    crate::db::bump_version();
    Ok(dest)
}

/// Fills details from a ComicVine volume: finds the issue with `number` in it and copies its credits,
/// dates, summary and so on. Fields the issue doesn't give keep what `base` has.
pub fn comicvine_details(core: &Core, volume: &crate::metadata::comicvine::CvVolume, number: &str, base: &ComicInfo) -> Result<ComicInfo, String> {
    let cv = crate::metadata::comicvine::ComicVine::from_settings(&core.db, &core.settings())?;
    let mut ci = base.clone();
    let number = number.trim().trim_start_matches('#');
    if number.is_empty() {
        // No issue number: take what the volume itself says.
        ci.set("Series", &volume.name);
        ci.set("Publisher", &volume.publisher);
        if let Some(y) = volume.start_year {
            ci.set("Volume", y.to_string());
            if ci.get("Year").is_empty() {
                ci.set("Year", y.to_string());
            }
        }
        if ci.get("Summary").is_empty() {
            ci.set("Summary", &volume.description);
        }
        return Ok(ci);
    }
    let issues = cv.volume_issues(&volume.id)?;
    let want = naming::number_sort(number);
    let hit = issues.iter().find(|i| i.number.trim() == number).or_else(|| issues.iter().find(|i| (naming::number_sort(&i.number) - want).abs() < 0.0001)).ok_or_else(|| format!("{} has no issue #{number} on ComicVine", volume.name))?;
    let (_, raw) = cv.issue(&hit.id)?;
    crate::metadata::comicvine::issue_to_comicinfo(&mut ci, &volume.name, volume.start_year, &volume.publisher, &raw);
    Ok(ci)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Core;

    fn png(shade: u8) -> Vec<u8> {
        crate::imaging::encode_png(&image::RgbaImage::from_pixel(4, 6, image::Rgba([shade, shade, shade, 255]))).unwrap()
    }

    fn entries(path: &Path) -> Vec<String> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect::<Vec<_>>()
    }

    #[test]
    fn folder_pages_are_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("My Comic");
        std::fs::create_dir_all(src.join("extras")).unwrap();
        for n in ["p10.png", "p2.png", "p1.png", "notes.txt", ".hidden.png"] {
            std::fs::write(src.join(n), png(1)).unwrap();
        }
        std::fs::write(src.join("extras").join("z1.png"), png(2)).unwrap();
        let names: Vec<String> = folder_images(&src).iter().map(|p| p.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["extras/z1.png", "p1.png", "p2.png", "p10.png"]);
        assert_eq!(Source::Folder(src).suggested_stem(), "My Comic");
    }

    #[test]
    fn pages_get_tidy_names_from_their_bytes() {
        let pages = number_pages(vec![("cover.jpeg".into(), vec![0xFF, 0xD8, 0xFF, 0]), ("page-0002".into(), png(3)), ("x.webp".into(), vec![0])]);
        let names: Vec<&str> = pages.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(names, ["001.jpg", "002.png", "003.webp"]);
    }

    #[test]
    fn picked_images_keep_their_order_and_reject_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("b-first.png");
        let b = dir.path().join("a-second.png");
        std::fs::write(&a, png(10)).unwrap();
        std::fs::write(&b, png(20)).unwrap();
        let (pages, ci) = collect_pages(&Source::Images(vec![a.clone(), b.clone()]), &JobCtx::detached()).unwrap();
        assert_eq!(pages[0].1, png(10));
        assert_eq!(pages[1].0, "002.png");
        assert!(ci.is_none());
        let txt = dir.path().join("readme.txt");
        std::fs::write(&txt, "hi").unwrap();
        assert!(collect_pages(&Source::Images(vec![a, txt]), &JobCtx::detached()).unwrap_err().contains("isn't an image"));
    }

    #[test]
    fn saves_where_asked_with_details_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let src = dir.path().join("scans");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("1.png"), png(1)).unwrap();
        std::fs::write(src.join("2.png"), png(2)).unwrap();
        let mut ci = ComicInfo::default();
        ci.set("Title", "Home made");
        let dest = dir.path().join("out").join("mine"); // no extension: .cbz is added
        let req = Request { source: Source::Folder(src.clone()), comicinfo: Some(ci), dest: Destination::File(dest) };
        let out = make(&core, &JobCtx::detached(), &req).unwrap();
        assert_eq!(out, dir.path().join("out").join("mine.cbz"));
        assert_eq!(entries(&out), ["001.png", "002.png", "ComicInfo.xml"]);
        let mut book = formats::open(&out).unwrap();
        let ci = ComicInfo::parse(&String::from_utf8(book.entry("ComicInfo.xml").unwrap()).unwrap()).unwrap();
        assert_eq!(ci.get("Title"), "Home made");
        assert_eq!(ci.get("PageCount"), "2");
        // A second run must not replace the file.
        assert!(make(&core, &JobCtx::detached(), &req).unwrap_err().contains("already exists"));
        // Without details, no ComicInfo.xml is written.
        let plain = Request { source: Source::Folder(src), comicinfo: None, dest: Destination::File(dir.path().join("plain.cbz")) };
        assert_eq!(entries(&make(&core, &JobCtx::detached(), &plain).unwrap()), ["001.png", "002.png"]);
    }

    #[test]
    fn files_into_the_library_layout_and_scans_it() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let root = dir.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        let lib = crate::repo::create_library(&core.db, "Comics", root.to_str().unwrap(), &Default::default()).unwrap();
        let img = dir.path().join("cover.png");
        std::fs::write(&img, png(5)).unwrap();
        let mut ci = ComicInfo::default();
        assert!(library_path(&core, lib, &ci).unwrap_err().contains("series"));
        ci.set("Series", "Night Owl");
        ci.set("Number", "3");
        ci.set("Year", "2024");
        let expect = root.join("Night Owl (2024)").join("Night Owl 003 (2024).cbz");
        assert_eq!(core.settings().issue_zero_pad, 3, "the default pads issue numbers to 3 digits");
        assert_eq!(library_path(&core, lib, &ci).unwrap(), expect);
        let out = make(&core, &JobCtx::detached(), &Request { source: Source::Images(vec![img]), comicinfo: Some(ci.clone()), dest: Destination::Library(lib) }).unwrap();
        assert_eq!(out, expect);
        let count: i64 = core.db.with(|c| c.query_row("SELECT COUNT(*) FROM books WHERE path=?1", [out.to_string_lossy()], |r| r.get(0))).unwrap();
        assert_eq!(count, 1, "the new book is in the library straight away");
        // The next issue goes into the folder the series already has.
        ci.set("Number", "4");
        assert_eq!(library_path(&core, lib, &ci).unwrap().parent().unwrap(), root.join("Night Owl (2024)"));
    }

    #[test]
    fn converts_an_archive_and_keeps_its_details() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let old = dir.path().join("old.cbz");
        let mut ci = ComicInfo::default();
        ci.set("Series", "Kept");
        formats::write_cbz(&old, &[("b.png".into(), png(1)), ("a.png".into(), png(2))], Some(&ci.to_xml())).unwrap();
        let out = make(&core, &JobCtx::detached(), &Request { source: Source::Archive(old.clone()), comicinfo: None, dest: Destination::File(dir.path().join("new.cbz")) }).unwrap();
        let mut book = formats::open(&out).unwrap();
        assert_eq!(book.pages().len(), 2);
        assert!(String::from_utf8(book.entry("ComicInfo.xml").unwrap()).unwrap().contains("<Series>Kept</Series>"));
        assert!(old.exists(), "the source is left alone");
        // A PDF isn't an archive.
        let pdf = dir.path().join("x.pdf");
        crate::formats::pdf::tests::sample_pdf(&pdf);
        let e = make(&core, &JobCtx::detached(), &Request { source: Source::Archive(pdf), comicinfo: None, dest: Destination::File(dir.path().join("n2.cbz")) }).unwrap_err();
        assert!(e.contains("not a CBR or CBZ"), "{e}");
    }

    #[test]
    fn makes_a_cbz_from_a_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let pdf = dir.path().join("scan.pdf");
        crate::formats::pdf::tests::sample_pdf(&pdf);
        let out = make(&core, &JobCtx::detached(), &Request { source: Source::Pdf(pdf.clone()), comicinfo: None, dest: Destination::File(dir.path().join("scan.cbz")) }).unwrap();
        assert_eq!(entries(&out), ["001.jpg"]);
        assert_eq!(Source::Pdf(pdf).suggested_stem(), "scan");
    }
}
