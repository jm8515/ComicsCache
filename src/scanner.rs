//! Library scanning: folder = series, file = book. Imports embedded metadata and local artwork,
//! makes thumbnails, marks vanished files as missing, and links books to watched issues.

use crate::ctx::Core;
use crate::db::{bump_version, now, DbResult};
use crate::formats::{self, BookSource, Format};
use crate::jobs::JobCtx;
use crate::metadata::comicinfo::ComicInfo;
use crate::models::{age_rating_from_text, join_list, Library, Series};
use crate::naming;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Extracted {
    pub format: String,
    pub page_count: i64,
    pub number: String,
    pub title: String,
    pub summary: String,
    pub release_date: String,
    pub writers: String,
    pub artists: String,
    pub publisher: String,
    pub genres: String,
    pub tags: String,
    pub age_rating: Option<i64>,
    pub isbn: String,
    pub story_arc: String,
    pub is_annual: bool,
    pub is_text: bool,
    pub series_name: String,
    pub language: String,
    pub manga_rtl: bool,
    pub comicvine_id: Option<String>,
    pub characters: String,
}

/// Reads page count and embedded metadata from an open book.
pub fn extract(src: &mut dyn BookSource, file_name: &str, lib: &Library) -> Extracted {
    let parsed = naming::parse_filename(file_name);
    let mut x = Extracted {
        format: src.format().as_str().to_string(),
        page_count: src.pages().len() as i64,
        number: parsed.number.clone(),
        is_annual: parsed.is_annual,
        ..Default::default()
    };
    if matches!(src.format(), Format::Epub | Format::Mobi) {
        if let Some(ep) = src.as_epub() {
            x.is_text = !ep.image_only;
            if x.is_text {
                x.page_count = ep.chapter_count() as i64;
            }
            if lib.settings.import_epub_metadata {
                let m = ep.meta.clone();
                x.title = m.title;
                x.writers = join_list(&m.creators);
                x.publisher = m.publisher;
                x.release_date = m.date.get(..10).unwrap_or(&m.date).to_string();
                x.summary = m.description;
                x.genres = join_list(&m.subjects);
                x.language = m.language;
                x.isbn = m.isbn;
                x.series_name = m.series;
                if !m.series_index.is_empty() {
                    x.number = m.series_index.trim_end_matches(".0").to_string();
                }
            }
        }
    }
    if src.format() == Format::Pdf {
        if let Some(v) = src.info("Title") {
            x.title = v;
        }
        if let Some(v) = src.info("Author") {
            x.writers = v;
        }
        if let Some(v) = src.info("Subject") {
            x.summary = v;
        }
        if let Some(v) = src.info("Keywords") {
            x.tags = v;
        }
    }
    if lib.settings.import_comicinfo && src.format() != Format::Pdf {
        if let Some(raw) = src.entry("ComicInfo.xml") {
            if let Ok(ci) = ComicInfo::parse(&String::from_utf8_lossy(&raw)) {
                apply_comicinfo(&mut x, &ci);
            }
        }
    }
    x
}

pub fn apply_comicinfo(x: &mut Extracted, ci: &ComicInfo) {
    let set = |dst: &mut String, v: &str| {
        if !v.is_empty() {
            *dst = v.to_string();
        }
    };
    set(&mut x.number, ci.get("Number"));
    set(&mut x.title, ci.get("Title"));
    set(&mut x.summary, ci.get("Summary"));
    set(&mut x.writers, ci.get("Writer"));
    let artists = ci.artists();
    set(&mut x.artists, &artists);
    set(&mut x.publisher, ci.get("Publisher"));
    set(&mut x.genres, ci.get("Genre"));
    set(&mut x.tags, ci.get("Tags"));
    set(&mut x.story_arc, ci.get("StoryArc"));
    set(&mut x.characters, ci.get("Characters"));
    set(&mut x.series_name, ci.get("Series"));
    set(&mut x.language, ci.get("LanguageISO"));
    let rd = ci.release_date();
    set(&mut x.release_date, &rd);
    if let Some(a) = age_rating_from_text(ci.get("AgeRating")) {
        x.age_rating = Some(a);
    }
    let gtin = ci.get("GTIN");
    if !gtin.is_empty() {
        x.isbn = gtin.chars().filter(|c| c.is_ascii_digit()).collect();
    }
    x.manga_rtl = ci.get("Manga").eq_ignore_ascii_case("YesAndRightToLeft");
    let fmt = ci.get("Format").to_ascii_lowercase();
    if fmt.contains("annual") {
        x.is_annual = true;
    }
    let notes = ci.get("Notes");
    if let Some(pos) = notes.find("Issue ID") {
        let id: String = notes[pos..]
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if !id.is_empty() {
            x.comicvine_id = Some(id);
        }
    }
}

fn is_excluded(lib: &Library, name: &str) -> bool {
    lib.settings
        .exclude_patterns
        .iter()
        .any(|p| !p.trim().is_empty() && naming::wildcard_match(p.trim(), name))
}

fn mtime_of(md: &std::fs::Metadata) -> i64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Quick content hash: size + first and last 64 KiB. Full hashes are computed by the duplicate finder.
pub fn quick_hash(path: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = vec![0u8; 65536];
    let mut data = len.to_le_bytes().to_vec();
    let n = f.read(&mut buf).unwrap_or(0);
    data.extend_from_slice(&buf[..n]);
    if len > 131072 && f.seek(SeekFrom::End(-65536)).is_ok() {
        let n = f.read(&mut buf).unwrap_or(0);
        data.extend_from_slice(&buf[..n]);
    }
    crate::auth::sha256_hex(&data)
}

pub fn full_hash(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Splits a folder name like "Saga (2012)" into ("Saga", Some(2012)).
pub fn series_name_from_folder(folder: &str) -> (String, Option<i64>, Option<i64>) {
    let p = naming::parse_filename(&format!("{folder}.x"));
    let re = regex::Regex::new(r"\s*\((\d{4})\)\s*$").unwrap();
    let year = re.captures(folder).and_then(|c| c[1].parse().ok());
    let name = re.replace(folder, "").trim().to_string();
    let name = if name.is_empty() {
        folder.to_string()
    } else {
        name
    };
    (name, year.or(p.year), p.volume)
}

struct FoundFile {
    path: PathBuf,
    size: i64,
    mtime: i64,
}

#[derive(Default)]
pub struct ScanReport {
    pub added: usize,
    pub updated: usize,
    pub missing: usize,
    pub errors: Vec<String>,
    pub series_touched: HashSet<i64>,
}

impl ScanReport {
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} added, {} updated, {} missing",
            self.added, self.updated, self.missing
        );
        if !self.errors.is_empty() {
            s.push_str(&format!(", {} unreadable", self.errors.len()));
        }
        s
    }
}

/// Scans a whole library, or only one series folder when `only` is set (used after post-processing).
pub fn scan_library(
    core: &Core,
    job: &JobCtx,
    library_id: i64,
    only: Option<&Path>,
) -> Result<ScanReport, String> {
    let db = &core.db;
    let lib = crate::repo::library(db, library_id).ok_or("That library no longer exists")?;
    let root = PathBuf::from(&lib.root_path);
    if !root.is_dir() {
        // Never mark a whole library missing because a drive is unplugged.
        return Err(format!(
            "The library folder {} can't be reached (is the drive connected?)",
            root.display()
        ));
    }
    let settings = core.settings();
    let exts: HashSet<String> = lib
        .settings
        .file_types
        .iter()
        .map(|e| e.to_ascii_lowercase())
        .collect();
    let walk_root = only
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| root.clone());
    job.message(format!("Looking through {}", walk_root.display()));

    // 1. Find files, grouped by series folder.
    let mut groups: BTreeMap<String, Vec<FoundFile>> = BTreeMap::new();
    let oneshots = lib.settings.oneshots_folder.trim().to_ascii_lowercase();
    let walker = walkdir::WalkDir::new(&walk_root)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            e.depth() == 0 || !is_excluded(&lib, &name) && !crate::legacy::is_trash_folder(&name)
        });
    let mut seen_files = 0usize;
    for entry in walker {
        job.check()?;
        let Ok(e) = entry else { continue };
        if !e.file_type().is_file() {
            continue;
        }
        let path = e.path().to_path_buf();
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !exts.contains(&ext) {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        let parent = path.parent().unwrap_or(&root).to_path_buf();
        let parent_name = parent
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        // Files at the library root and in the one-shots folder each become their own series.
        let key = if parent == root || (!oneshots.is_empty() && parent_name == oneshots) {
            format!("oneshot:{}", path.to_string_lossy())
        } else {
            parent.to_string_lossy().to_string()
        };
        groups.entry(key).or_default().push(FoundFile {
            path,
            size: md.len() as i64,
            mtime: mtime_of(&md),
        });
        seen_files += 1;
        if seen_files % 500 == 0 {
            job.message(format!("Found {seen_files} files…"));
        }
    }

    // 2. Existing books for change detection.
    let scope_prefix = walk_root.to_string_lossy().to_string();
    let existing: HashMap<String, (i64, i64, i64, bool)> = db
        .with(|c| {
            let mut st = c.prepare("SELECT path,id,size,mtime,missing FROM books WHERE library_id=?1 AND deleted_at IS NULL")?;
            let v = st
                .query_map([library_id], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))?
                .collect::<Result<HashMap<_, _>, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;

    let mut report = ScanReport::default();
    let total = groups.len();
    let mut seen_paths: HashSet<String> = HashSet::new();
    for (i, (key, files)) in groups.iter().enumerate() {
        job.check()?;
        job.progress(i, total);
        let series_id = match upsert_series(core, &lib, &root, key, files) {
            Ok(id) => id,
            Err(e) => {
                report.errors.push(e);
                continue;
            }
        };
        report.series_touched.insert(series_id);
        for f in files {
            let p = f.path.to_string_lossy().to_string();
            seen_paths.insert(p.clone());
            let changed = match existing.get(&p) {
                Some((_, size, mtime, missing)) => {
                    *size != f.size
                        || *mtime != f.mtime
                        || *missing
                        || lib.settings.force_directory_mtime
                }
                None => true,
            };
            if !changed {
                continue;
            }
            job.message(format!(
                "Reading {}",
                f.path.file_name().unwrap_or_default().to_string_lossy()
            ));
            match import_book(core, &lib, series_id, f, existing.get(&p).map(|x| x.0)) {
                Ok(true) => report.added += 1,
                Ok(false) => report.updated += 1,
                Err(e) => {
                    log::warn!(target: "comicscache::scanner", "{e}");
                    report.errors.push(e);
                }
            }
        }
        finish_series(core, &lib, series_id, settings.allow_file_changes);
    }

    // 3. Mark vanished files as missing (only inside the scanned scope).
    let gone: Vec<i64> = existing
        .iter()
        .filter(|(p, v)| !v.3 && p.starts_with(&scope_prefix) && !seen_paths.contains(*p))
        .map(|(_, v)| v.0)
        .collect();
    if !gone.is_empty() {
        db.tx(|c| {
            for id in &gone {
                c.execute(
                    "UPDATE books SET missing=1, updated_at=?2 WHERE id=?1",
                    params![id, now()],
                )?;
                c.execute(
                    "DELETE FROM search_fts WHERE entity='b' AND entity_id=?1",
                    [id],
                )?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        report.missing = gone.len();
    }
    db.with(|c| {
        c.execute(
            "UPDATE series SET book_count=(SELECT COUNT(*) FROM books b WHERE b.series_id=series.id AND b.deleted_at IS NULL AND b.missing=0) WHERE library_id=?1",
            [library_id],
        )?;
        c.execute("UPDATE series SET missing = (book_count = 0) WHERE library_id=?1", [library_id])?;
        if only.is_none() {
            c.execute("UPDATE libraries SET last_scan=?2 WHERE id=?1", params![library_id, now()])?;
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    if lib.settings.empty_trash_after_scan {
        forget_missing(core, Some(library_id)).map_err(|e| e.to_string())?;
    }
    link_issues(core).map_err(|e| e.to_string())?;
    bump_version();
    Ok(report)
}

fn upsert_series(
    core: &Core,
    lib: &Library,
    root: &Path,
    key: &str,
    files: &[FoundFile],
) -> Result<i64, String> {
    let db = &core.db;
    let (folder_path, name, year, volume, kind) = if let Some(file) = key.strip_prefix("oneshot:") {
        let stem = Path::new(file)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let p = naming::parse_filename(&format!("{stem}.x"));
        (
            file.to_string(),
            if p.series.is_empty() { stem } else { p.series },
            p.year,
            p.volume,
            "oneshot",
        )
    } else {
        let folder = Path::new(key);
        let fname = folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let (n, y, v) = series_name_from_folder(&fname);
        // Detect collected editions from the folder or file names.
        let kind = if files.iter().all(|f| {
            let p =
                naming::parse_filename(&f.path.file_name().unwrap_or_default().to_string_lossy());
            p.kind == "TPB" || p.kind == "HC"
        }) {
            "tpb"
        } else if files.iter().all(|f| {
            naming::parse_filename(&f.path.file_name().unwrap_or_default().to_string_lossy())
                .kind
                .ends_with("GN")
        }) {
            "gn"
        } else {
            "ongoing"
        };
        (key.to_string(), n, y, v, kind)
    };
    let _ = root;
    let existing: Option<i64> = db
        .with(|c| {
            c.query_row(
                "SELECT id FROM series WHERE library_id=?1 AND folder_path=?2",
                params![lib.id, folder_path],
                |r| r.get(0),
            )
            .optional()
        })
        .map_err(|e| e.to_string())?;
    if let Some(id) = existing {
        return Ok(id);
    }
    // A watched series without a folder yet (added from ComicVine) adopts this folder when names match.
    let key_name = naming::match_key(&name);
    let adopt: Option<i64> = db
        .with(|c| {
            let mut st = c.prepare("SELECT id,name,year FROM series WHERE (library_id IS NULL OR library_id=?1) AND folder_path='' AND monitored=1")?;
            let rows: Vec<(i64, String, Option<i64>)> = st.query_map([lib.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(rows.into_iter().find(|(_, n, y)| naming::match_key(n) == key_name && (year.is_none() || y.is_none() || *y == year)).map(|r| r.0))
        })
        .map_err(|e| e.to_string())?;
    if let Some(id) = adopt {
        db.with(|c| {
            c.execute(
                "UPDATE series SET library_id=?2, folder_path=?3, updated_at=?4 WHERE id=?1",
                params![id, lib.id, folder_path, now()],
            )
        })
        .map_err(|e| e.to_string())?;
        return Ok(id);
    }
    let mut s = Series {
        name: name.clone(),
        sort_name: naming::sort_name(&name),
        year,
        volume,
        series_type: kind.into(),
        ..Default::default()
    };
    if lib.settings.import_series_json && kind != "oneshot" {
        if let Some(sj) = crate::metadata::seriesjson::read(Path::new(&folder_path)) {
            crate::metadata::seriesjson::apply(&sj, &mut s);
        }
    }
    let id = db
        .with(|c| {
            c.execute(
                "INSERT INTO series(library_id,folder_path,name,sort_name,year,volume,publisher,status,summary,age_rating,total_issues,comicvine_id,series_type,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?14)",
                params![lib.id, folder_path, s.name, s.sort_name, s.year, s.volume, s.publisher, s.status, s.summary, s.age_rating, s.total_issues, s.comicvine_id, s.series_type, now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    Ok(id)
}

/// Adds or refreshes one book. Returns Ok(true) when the book is new.
fn import_book(
    core: &Core,
    lib: &Library,
    series_id: i64,
    f: &FoundFile,
    existing_id: Option<i64>,
) -> Result<bool, String> {
    let db = &core.db;
    let settings = core.settings();
    let mut path = f.path.clone();
    let real = formats::sniff(&path);
    let by_ext = Format::from_extension(&path);
    // Fix a wrong extension (e.g. a ZIP named .cbr) when the library and the global switch allow it.
    if let (Some(r), Some(e)) = (real, by_ext) {
        if r != e && lib.settings.fix_wrong_extensions && settings.allow_file_changes {
            let new_path = path.with_extension(r.proper_extension());
            if !new_path.exists() && std::fs::rename(&path, &new_path).is_ok() {
                log::info!(target: "comicscache::scanner", "Fixed extension: {} → {}", path.display(), new_path.display());
                if let Some(id) = existing_id {
                    let _ = db.with(|c| {
                        c.execute(
                            "UPDATE books SET path=?2, file_name=?3 WHERE id=?1",
                            params![
                                id,
                                new_path.to_string_lossy(),
                                new_path.file_name().unwrap_or_default().to_string_lossy()
                            ],
                        )
                    });
                }
                path = new_path;
            }
        }
    }
    let fmt = real
        .or(by_ext)
        .ok_or_else(|| format!("{}: unknown format", path.display()))?;
    let mut src = formats::open_as(&path, fmt).map_err(|e| format!("{}: {e}", path.display()))?;
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let x = extract(src.as_mut(), &file_name, lib);
    let hash = if lib.settings.hash_files {
        quick_hash(&path)
    } else {
        String::new()
    };
    let path_s = path.to_string_lossy().to_string();
    let ns = naming::number_sort(&x.number);
    let (id, is_new) = db
        .tx(|c| {
            let current: Option<(i64, bool)> = c
                .query_row("SELECT id, locked FROM books WHERE path=?1", [&path_s], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            match current {
                Some((id, locked)) => {
                    c.execute(
                        "UPDATE books SET series_id=?2, format=?3, size=?4, mtime=?5, file_hash=?6, page_count=?7, is_text=?8, missing=0, updated_at=?9 WHERE id=?1",
                        params![id, series_id, x.format, f.size, f.mtime, hash, x.page_count, x.is_text, now()],
                    )?;
                    if !locked {
                        write_extracted(c, id, &x, ns)?;
                    }
                    Ok((id, false))
                }
                None => {
                    c.execute(
                        "INSERT INTO books(series_id,library_id,path,file_name,format,size,mtime,file_hash,page_count,is_text,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
                        params![series_id, lib.id, path_s, file_name, x.format, f.size, f.mtime, hash, x.page_count, x.is_text, now()],
                    )?;
                    let id = c.last_insert_rowid();
                    write_extracted(c, id, &x, ns)?;
                    Ok((id, true))
                }
            }
        })
        .map_err(|e| e.to_string())?;
    // Series-level hints from the first book: reading direction for manga and language.
    if x.manga_rtl || !x.language.is_empty() {
        let _ = db.with(|c| {
            c.execute(
                "UPDATE series SET reading_direction = CASE WHEN reading_direction='' AND ?2 THEN 'rtl' ELSE reading_direction END, language = CASE WHEN language='' THEN ?3 ELSE language END WHERE id=?1 AND locked=0",
                params![series_id, x.manga_rtl, x.language],
            )
        });
    }
    if let Some(kh) = crate::server::koreader::partial_md5(&path) {
        let _ = db.with(|c| {
            c.execute(
                "UPDATE books SET koreader_hash=?2 WHERE id=?1",
                params![id, kh],
            )
        });
    }
    let _ = crate::repo::index_book(db, id);
    make_book_thumbnail(core, lib, id, &path, src.as_mut(), true);
    if lib.settings.read_isbn_barcodes && x.isbn.is_empty() && !x.is_text {
        if let Some(isbn) = crate::barcode::find_isbn_in_book(src.as_mut()) {
            let _ = db.with(|c| {
                c.execute(
                    "UPDATE books SET isbn=?2 WHERE id=?1 AND locked=0",
                    params![id, isbn],
                )
            });
        }
    }
    Ok(is_new)
}

fn write_extracted(c: &Connection, id: i64, x: &Extracted, ns: f64) -> DbResult<()> {
    c.execute(
        "UPDATE books SET number=?2, number_sort=?3, title=?4, summary=?5, release_date=?6, writers=?7, artists=?8, publisher=?9, genres=?10, tags=?11, age_rating=?12, isbn=?13, story_arc=?14, is_annual=?15, comicvine_id=COALESCE(?16, comicvine_id), characters=?17 WHERE id=?1",
        params![id, x.number, ns, x.title, x.summary, x.release_date, x.writers, x.artists, x.publisher, x.genres, x.tags, x.age_rating, x.isbn, x.story_arc, x.is_annual, x.comicvine_id, x.characters],
    )?;
    Ok(())
}

/// Looks for a sidecar image next to the book: "<name>.jpg", "<name>-cover.png", etc.
pub fn local_book_artwork(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let dir = path.parent()?;
    for suffix in ["", "-cover", ".cover"] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let p = dir.join(format!("{stem}{suffix}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn local_series_artwork(folder: &Path) -> Option<PathBuf> {
    for name in ["cover", "folder", "poster", "series"] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let p = folder.join(format!("{name}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn make_book_thumbnail(
    core: &Core,
    lib: &Library,
    book_id: i64,
    path: &Path,
    src: &mut dyn BookSource,
    force: bool,
) {
    let out = crate::imaging::book_thumb_path(&core.data_dir, book_id);
    if out.exists() && !force {
        return;
    }
    let size = core.settings().thumbnail_size.clamp(120, 600);
    let bytes = lib
        .settings
        .import_local_artwork
        .then(|| local_book_artwork(path))
        .flatten()
        .and_then(|p| std::fs::read(p).ok())
        .or_else(|| {
            if src.pages().is_empty() {
                None
            } else {
                src.page(0).ok()
            }
        });
    let Some(bytes) = bytes else { return };
    match crate::imaging::thumbnail(&bytes, size) {
        Ok(t) => {
            let _ = std::fs::create_dir_all(out.parent().unwrap());
            let _ = std::fs::write(&out, t);
        }
        Err(e) => {
            log::debug!(target: "comicscache::scanner", "No thumbnail for book {book_id}: {e}")
        }
    }
}

fn finish_series(core: &Core, lib: &Library, series_id: i64, allow_changes: bool) {
    let db = &core.db;
    let _ = db.with(|c| {
        c.execute("UPDATE series SET book_count=(SELECT COUNT(*) FROM books b WHERE b.series_id=?1 AND b.deleted_at IS NULL AND b.missing=0), missing=0, updated_at=?2 WHERE id=?1", params![series_id, now()])
    });
    let _ = crate::metadata::roll_up_series(db, series_id, false);
    let Ok(Some(s)) = crate::repo::series(db, series_id) else {
        return;
    };
    // Series thumbnail from local artwork (cover.jpg / folder.jpg) when present.
    if lib.settings.import_local_artwork && s.series_type != "oneshot" {
        if let Some(art) = local_series_artwork(Path::new(&s.folder_path)) {
            if let Ok(bytes) = std::fs::read(art) {
                if let Ok(t) = crate::imaging::thumbnail(
                    &bytes,
                    core.settings().thumbnail_size.clamp(120, 600),
                ) {
                    let out = crate::imaging::series_thumb_path(&core.data_dir, series_id);
                    let _ = std::fs::create_dir_all(out.parent().unwrap());
                    let _ = std::fs::write(out, t);
                }
            }
        }
    }
    if lib.settings.write_series_json
        && allow_changes
        && s.series_type != "oneshot"
        && Path::new(&s.folder_path).is_dir()
    {
        if let Err(e) = crate::metadata::seriesjson::write(Path::new(&s.folder_path), &s) {
            log::warn!(target: "comicscache::scanner", "{e}");
        }
    }
    let _ = crate::repo::index_series(db, series_id);
}

/// Links owned books to the issues of watched series (the downloader → library hand-off).
pub fn link_issues(core: &Core) -> DbResult<usize> {
    core.db.tx(|c| {
        let n = c.execute(
            "UPDATE issues SET book_id = (SELECT b.id FROM books b WHERE b.series_id=issues.series_id AND b.deleted_at IS NULL AND b.missing=0 AND ABS(b.number_sort - issues.number_sort) < 0.0001 AND b.is_annual = issues.is_annual ORDER BY b.size DESC LIMIT 1),
                    status = 'Downloaded', updated_at = ?1
             WHERE book_id IS NULL AND EXISTS (SELECT 1 FROM books b WHERE b.series_id=issues.series_id AND b.deleted_at IS NULL AND b.missing=0 AND ABS(b.number_sort - issues.number_sort) < 0.0001 AND b.is_annual = issues.is_annual)",
            [now()],
        )?;
        // Issues whose book disappeared go back to Wanted if the series is still watched.
        c.execute(
            "UPDATE issues SET status = CASE WHEN (SELECT monitored FROM series WHERE id=issues.series_id)=1 THEN 'Wanted' ELSE 'Skipped' END, book_id=NULL
             WHERE book_id IN (SELECT id FROM books WHERE missing=1 OR deleted_at IS NOT NULL)",
            [],
        )?;
        Ok(n)
    })
}

/// Removes missing books from the database (their files are already gone). Files are never touched.
pub fn forget_missing(core: &Core, library_id: Option<i64>) -> DbResult<usize> {
    let n = core.db.tx(|c| {
        let n = match library_id {
            Some(l) => c.execute("DELETE FROM books WHERE missing=1 AND library_id=?1", [l])?,
            None => c.execute("DELETE FROM books WHERE missing=1", [])?,
        };
        c.execute("UPDATE series SET book_count=(SELECT COUNT(*) FROM books b WHERE b.series_id=series.id AND b.deleted_at IS NULL AND b.missing=0)", [])?;
        c.execute("DELETE FROM series WHERE book_count=0 AND monitored=0 AND library_id IS NOT NULL AND id NOT IN (SELECT series_id FROM issues)", [])?;
        Ok(n)
    })?;
    bump_version();
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        assert_eq!(
            series_name_from_folder("Saga (2012)"),
            ("Saga".to_string(), Some(2012), None)
        );
        assert_eq!(series_name_from_folder("Hellboy").0, "Hellboy");
    }

    #[test]
    fn scans_folders_into_series() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let root = dir.path().join("lib");
        let s1 = root.join("Saga (2012)");
        std::fs::create_dir_all(&s1).unwrap();
        let png = crate::imaging::encode_png(&crate::imaging::generated_page(60, 90, 0.1, 1, true))
            .unwrap();
        let ci = ComicInfo::parse("<ComicInfo><Series>Saga</Series><Number>2</Number><Title>Two</Title><Writer>BKV</Writer><Characters>Alana, Marko, Hazel</Characters><Genre>Sci-Fi</Genre><Publisher>Image</Publisher><Year>2012</Year></ComicInfo>").unwrap();
        formats::write_cbz(
            &s1.join("Saga 001 (2012).cbz"),
            &[("1.png".into(), png.clone())],
            None,
        )
        .unwrap();
        formats::write_cbz(
            &s1.join("Saga 002 (2012).cbz"),
            &[("1.png".into(), png.clone()), ("2.png".into(), png.clone())],
            Some(&ci.to_xml()),
        )
        .unwrap();
        formats::write_cbz(
            &root.join("Standalone Special (2020).cbz"),
            &[("1.png".into(), png.clone())],
            None,
        )
        .unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Comics",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        let r = scan_library(&core, &JobCtx::detached(), lib, None).unwrap();
        assert_eq!(r.added, 3);
        let access = crate::auth::Access {
            user_id: 1,
            is_admin: true,
            ..Default::default()
        };
        let (series, total) =
            crate::repo::list_series(&core.db, &access, &Default::default(), 0, 50).unwrap();
        assert_eq!(total, 2);
        let saga = series.iter().find(|s| s.series.name == "Saga").unwrap();
        assert_eq!(saga.series.book_count, 2);
        assert_eq!(
            saga.series.publisher, "Image",
            "rolled up from book metadata"
        );
        let books = crate::repo::books_in_series(&core.db, saga.series.id).unwrap();
        assert_eq!(books[1].title, "Two");
        assert_eq!(
            books[1].characters, "Alana, Marko, Hazel",
            "characters come from ComicInfo.xml"
        );
        assert_eq!(books[0].characters, "");
        assert_eq!(books[1].page_count, 2);
        assert!(crate::imaging::book_thumb_path(&core.data_dir, books[0].id).exists());
        let oneshot = series
            .iter()
            .find(|s| s.series.series_type == "oneshot")
            .unwrap();
        assert_eq!(oneshot.series.name, "Standalone Special");
        // Search finds the writer.
        let f = crate::repo::SeriesFilter {
            query: "bkv".into(),
            ..Default::default()
        };
        assert_eq!(
            crate::repo::list_series(&core.db, &access, &f, 0, 10)
                .unwrap()
                .1,
            1
        );
        // ...and a character.
        let f = crate::repo::BookFilter {
            query: "marko".into(),
            ..Default::default()
        };
        assert_eq!(
            crate::repo::list_books(&core.db, &access, &f, 0, 10)
                .unwrap()
                .1,
            1
        );
        // Books scanned before characters were read get them from the one-time backfill.
        core.db
            .with(|c| c.execute("UPDATE books SET characters=''", []))
            .unwrap();
        crate::maintenance::read_characters(&core, &JobCtx::detached()).unwrap();
        assert_eq!(
            crate::repo::books_in_series(&core.db, saga.series.id).unwrap()[1].characters,
            "Alana, Marko, Hazel"
        );
        assert_eq!(
            core.db.setting("characters_backfilled").as_deref(),
            Some("1")
        );
        // Removing a file marks it missing; rescanning unchanged files does nothing.
        std::fs::remove_file(s1.join("Saga 001 (2012).cbz")).unwrap();
        let r = scan_library(&core, &JobCtx::detached(), lib, None).unwrap();
        assert_eq!((r.added, r.updated, r.missing), (0, 0, 1));
        assert_eq!(forget_missing(&core, Some(lib)).unwrap(), 1);
    }
}
