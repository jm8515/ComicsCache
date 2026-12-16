//! Post-processing: the hand-off from the downloader to the library.
//! identify issue → duplicate rules → CBR→CBZ → ComicInfo tagging → rename → move into the
//! series folder → scan that folder so the book shows up in the library.

use crate::ctx::Core;
use crate::db::now;
use crate::formats::{self, Format};
use crate::jobs::JobCtx;
use crate::metadata::comicinfo::ComicInfo;
use crate::models::{Issue, Series};
use crate::naming::{self, TokenValues};
use crate::settings::DuplicateRule;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};

fn comic_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .map(|x| Format::from_str(x).is_some())
                .unwrap_or(false)
        })
        .collect()
}

/// Finds the watched series and issue a file belongs to, from its name.
pub fn identify(core: &Core, file_name: &str) -> Option<(Series, Option<Issue>)> {
    let p = naming::parse_filename(file_name);
    let key = naming::match_key(&p.series);
    let candidates: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare(
                "SELECT id, name, year FROM series WHERE monitored=1 OR comicvine_id IS NOT NULL",
            )?;
            let rows: Vec<(i64, String, Option<i64>)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            let mut v: Vec<(i64, i64)> = rows
                .into_iter()
                .filter(|(_, n, _)| naming::match_key(n) == key)
                .map(|(id, _, y)| {
                    (
                        id,
                        match (y, p.year) {
                            (Some(a), Some(b)) => (a - b).abs(),
                            _ => 50,
                        },
                    )
                })
                .collect();
            v.sort_by_key(|x| x.1);
            Ok(v.into_iter().map(|x| x.0).collect())
        })
        .ok()?;
    let ns = naming::number_sort(&p.number);
    for sid in candidates {
        let series = crate::repo::series(&core.db, sid).ok()??;
        let issue = core
            .db
            .with(|c| {
                c.query_row(
                    &format!("SELECT {} FROM issues i WHERE i.series_id=?1 AND ABS(i.number_sort-?2)<0.0001 AND i.is_annual=?3", Issue::COLS),
                    params![sid, ns, p.is_annual],
                    Issue::from_row,
                )
                .optional()
            })
            .ok()
            .flatten();
        if issue.is_some() || series.series_type != "ongoing" {
            return Some((series, issue));
        }
    }
    None
}

/// Where a watched series lives in the library; creates the folder (and records it) when needed.
pub fn series_folder(core: &Core, series: &Series) -> Result<PathBuf, String> {
    if !series.folder_path.is_empty() && series.series_type != "oneshot" {
        let p = PathBuf::from(&series.folder_path);
        std::fs::create_dir_all(&p).map_err(|e| format!("Can't create {}: {e}", p.display()))?;
        return Ok(p);
    }
    let st = core.settings();
    let lib_id = series
        .library_id
        .or(st.destination_library_id)
        .or_else(|| crate::repo::libraries(&core.db).first().map(|l| l.id))
        .ok_or("Add a library first (post-processed files need somewhere to go)")?;
    let lib =
        crate::repo::library(&core.db, lib_id).ok_or("The destination library no longer exists")?;
    let fmt = if matches!(series.series_type.as_str(), "tpb" | "gn") {
        &st.tpb_folder_format
    } else {
        &st.folder_format
    };
    let kind = match series.series_type.as_str() {
        "tpb" => "TPB",
        "gn" => "GN",
        _ => "",
    };
    let name = naming::apply_template(
        fmt,
        &TokenValues {
            series: &series.name,
            issue: "",
            year: series.year,
            volume: series.volume,
            publisher: &series.publisher,
            title: "",
            month: "",
            kind,
            arc: "",
            zero_pad: 0,
        },
    );
    let folder = PathBuf::from(&lib.root_path).join(name);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("Can't create {}: {e}", folder.display()))?;
    core.db
        .with(|c| {
            c.execute(
                "UPDATE series SET library_id=?2, folder_path=?3, updated_at=?4 WHERE id=?1",
                params![series.id, lib.id, folder.to_string_lossy(), now()],
            )
        })
        .map_err(|e| e.to_string())?;
    Ok(folder)
}

/// Builds ComicInfo for a file from what the database knows (and ComicVine, when configured).
pub fn build_comicinfo(
    core: &Core,
    series: &Series,
    issue: Option<&Issue>,
    existing: Option<ComicInfo>,
) -> ComicInfo {
    let mut ci = existing.unwrap_or_default();
    ci.set("Series", &series.name);
    if let Some(i) = issue {
        ci.set("Number", &i.number);
        if !i.title.is_empty() {
            ci.set("Title", &i.title);
        }
        if i.cover_date.len() >= 7 {
            ci.set("Year", &i.cover_date[..4]);
            ci.set("Month", i.cover_date[5..7].trim_start_matches('0'));
        }
        if i.is_annual {
            ci.set("Format", "Annual");
        }
        if let (Some(cvid), Ok(cv)) = (
            &i.comicvine_id,
            crate::metadata::comicvine::ComicVine::from_settings(&core.db, &core.settings()),
        ) {
            if let Ok((_, raw)) = cv.issue(cvid) {
                crate::metadata::comicvine::issue_to_comicinfo(
                    &mut ci,
                    &series.name,
                    series.year,
                    &series.publisher,
                    &raw,
                );
            }
        }
    }
    if let Some(y) = series.year {
        ci.set("Volume", y.to_string());
    }
    if !series.publisher.is_empty() {
        ci.set("Publisher", &series.publisher);
    }
    ci
}

/// Rewrites an archive as CBZ with a new ComicInfo.xml. Returns the new path.
pub fn rewrite_with_comicinfo(
    path: &Path,
    ci: Option<&ComicInfo>,
    convert: bool,
) -> Result<PathBuf, String> {
    let fmt = formats::sniff(path).ok_or("Unknown file format")?;
    if !matches!(fmt, Format::Cbz | Format::Cbr) {
        return Ok(path.to_path_buf());
    }
    if fmt == Format::Cbr && !convert {
        return Ok(path.to_path_buf());
    }
    let mut src = formats::open_as(path, fmt)?;
    let existing = src
        .entry("ComicInfo.xml")
        .and_then(|b| ComicInfo::parse(&String::from_utf8_lossy(&b)).ok());
    let pages = formats::all_pages(src.as_mut())?;
    drop(src);
    let xml = ci
        .map(|c| c.to_xml())
        .or_else(|| existing.map(|e| e.to_xml()));
    let dest = path.with_extension("cbz");
    let tmp = path.with_extension("cc-tmp.cbz");
    formats::write_cbz(&tmp, &pages, xml.as_deref())?;
    if dest != path {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Different drives: copy, then remove the original.
    std::fs::copy(from, to)
        .map_err(|e| format!("Couldn't copy {} to {}: {e}", from.display(), to.display()))?;
    std::fs::remove_file(from).map_err(|e| e.to_string())
}

/// Decides which copy to keep. Returns true when the new file should replace the old one.
pub fn new_wins(rule: &DuplicateRule, old: &Path, new: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let is_cbz = |p: &Path| formats::sniff(p) == Some(Format::Cbz);
    match rule {
        DuplicateRule::KeepExisting => false,
        DuplicateRule::KeepNew => true,
        DuplicateRule::PreferLarger => size(new) > size(old),
        DuplicateRule::PreferCbz => match (is_cbz(old), is_cbz(new)) {
            (true, false) => false,
            (false, true) => true,
            _ => size(new) > size(old),
        },
    }
}

/// Post-processes a downloaded file or folder. `issue_hint` comes from the download record.
pub fn process_path(
    core: &Core,
    job: &JobCtx,
    path: &Path,
    issue_hint: Option<i64>,
    download_id: Option<i64>,
) -> Result<String, String> {
    process_path_with(core, job, path, issue_hint, download_id, false)
}

/// Like [`process_path`]; with `file_unmatched`, files that match no watched series still go into the
/// library (used for torrents someone added by hand), in a folder named after their series.
pub fn process_path_with(
    core: &Core,
    job: &JobCtx,
    path: &Path,
    issue_hint: Option<i64>,
    download_id: Option<i64>,
    file_unmatched: bool,
) -> Result<String, String> {
    let st = core.settings();
    let files = comic_files(path);
    if files.is_empty() {
        return Err(format!("No comic files found in {}", path.display()));
    }
    let mut done = Vec::new();
    let mut skipped = Vec::new();
    for (n, file) in files.iter().enumerate() {
        job.check()?;
        job.progress(n, files.len());
        let fname = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let found = if files.len() == 1 && issue_hint.is_some() {
            super::issue_with_series(core, issue_hint.unwrap()).map(|(i, s)| (s, Some(i)))
        } else {
            identify(core, &fname)
        };
        let Some((series, issue)) = found else {
            if file_unmatched {
                match file_unwatched(core, file) {
                    Ok(dest) => {
                        let msg = format!(
                            "Added {} to the library",
                            dest.file_name().unwrap_or_default().to_string_lossy()
                        );
                        crate::repo::add_history(&core.db, "Downloaded", None, None, &msg);
                        crate::notify::send(core, crate::notify::Event::Download, &msg);
                        done.push(msg);
                    }
                    Err(e) => skipped.push(format!("{fname}: {e}")),
                }
                continue;
            }
            skipped.push(format!("{fname}: no watched series matches"));
            continue;
        };
        match place_file(core, &st, file, &series, issue.as_ref()) {
            Ok(dest) => {
                let msg = format!(
                    "Added {} to {}",
                    dest.file_name().unwrap_or_default().to_string_lossy(),
                    series.name
                );
                crate::repo::add_history(
                    &core.db,
                    "Downloaded",
                    Some(series.id),
                    issue.as_ref().map(|i| i.id),
                    &msg,
                );
                crate::notify::send(core, crate::notify::Event::Download, &msg);
                done.push(msg);
            }
            Err(e) => skipped.push(format!("{fname}: {e}")),
        }
    }
    if let Some(did) = download_id {
        let status = if done.is_empty() {
            "Failed"
        } else {
            "PostProcessed"
        };
        let _ = core.db.with(|c| {
            c.execute(
                "UPDATE downloads SET status=?2, message=?3, updated_at=?4 WHERE id=?1",
                params![did, status, skipped.join("; "), now()],
            )
        });
    }
    // Remove the emptied download folder (only folders we were handed, never library folders).
    if path.is_dir() && comic_files(path).is_empty() && !done.is_empty() {
        let _ = std::fs::remove_dir_all(path);
    }
    crate::db::bump_version();
    let mut msg = format!("Post-processed {} file(s)", done.len());
    if !skipped.is_empty() {
        msg.push_str(&format!(
            "; skipped {}: {}",
            skipped.len(),
            skipped.join("; ")
        ));
    }
    Ok(msg)
}

/// Files a book that belongs to no watched series: into the destination library (or the first one), in
/// a folder named after the series its file name gives, then scans that folder. Never replaces a file.
pub fn file_unwatched(core: &Core, file: &Path) -> Result<PathBuf, String> {
    let st = core.settings();
    let lib_id = st
        .destination_library_id
        .filter(|id| crate::repo::library(&core.db, *id).is_some())
        .or_else(|| crate::repo::libraries(&core.db).first().map(|l| l.id))
        .ok_or("Add a library first (downloads need somewhere to go)")?;
    let lib =
        crate::repo::library(&core.db, lib_id).ok_or("The destination library no longer exists")?;
    let fname = file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let parsed = naming::parse_filename(&fname);
    let folder_name = naming::sanitize_path_component(parsed.series.trim());
    let folder = if folder_name.is_empty() {
        PathBuf::from(&lib.root_path)
    } else {
        PathBuf::from(&lib.root_path).join(folder_name)
    };
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("Can't create {}: {e}", folder.display()))?;
    let dest = folder.join(&fname);
    if dest.exists() {
        return Err(format!("{} already exists", dest.display()));
    }
    move_file(file, &dest)?;
    let r = crate::scanner::scan_library(core, &JobCtx::detached(), lib.id, Some(&folder))?;
    log::info!(target: "comicscache::postprocess", "Scanned {}: {}", folder.display(), r.summary());
    Ok(dest)
}

/// Moves one file into its series folder, applying all post-processing options, then scans the folder.
pub fn place_file(
    core: &Core,
    st: &crate::settings::AppSettings,
    file: &Path,
    series: &Series,
    issue: Option<&Issue>,
) -> Result<PathBuf, String> {
    let folder = series_folder(core, series)?;
    let mut work = file.to_path_buf();
    // Fix the extension to match the real format.
    if let Some(real) = formats::sniff(&work) {
        if Format::from_extension(&work) != Some(real) {
            let fixed = work.with_extension(real.proper_extension());
            if std::fs::rename(&work, &fixed).is_ok() {
                work = fixed;
            }
        }
    }
    let ci = if st.pp_meta_tag {
        Some(build_comicinfo(core, series, issue, None))
    } else {
        None
    };
    if st.pp_meta_tag || st.pp_convert_cbr {
        work = rewrite_with_comicinfo(&work, ci.as_ref(), st.pp_convert_cbr)?;
    }
    let parsed = naming::parse_filename(&work.file_name().unwrap_or_default().to_string_lossy());
    let number = issue
        .map(|i| i.number.clone())
        .unwrap_or(parsed.number.clone());
    let ext = work
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("cbz")
        .to_string();
    let year = issue
        .and_then(|i| i.cover_date.get(..4).and_then(|y| y.parse().ok()))
        .or(parsed.year)
        .or(series.year);
    let base_name = if st.pp_rename_files {
        let mut issue_label = number.clone();
        if issue.map(|i| i.is_annual).unwrap_or(parsed.is_annual) {
            issue_label = format!("Annual {issue_label}");
        }
        let month = issue.and_then(|i| i.cover_date.get(5..7)).unwrap_or("");
        naming::apply_template(
            &st.file_format,
            &TokenValues {
                series: &series.name,
                issue: &issue_label,
                year,
                volume: series.volume,
                publisher: &series.publisher,
                title: issue.map(|i| i.title.as_str()).unwrap_or(""),
                month,
                kind: "",
                arc: "",
                zero_pad: st.issue_zero_pad,
            },
        )
    } else {
        work.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    };
    let dest = folder.join(format!("{base_name}.{ext}"));
    // Duplicate handling against the copy we already own.
    let owned: Option<String> = issue.and_then(|i| i.book_id).and_then(|bid| crate::repo::book(&core.db, bid)).map(|b| b.path).or_else(|| {
        let ns = naming::number_sort(&number);
        core.db
            .with(|c| c.query_row("SELECT path FROM books WHERE series_id=?1 AND ABS(number_sort-?2)<0.0001 AND deleted_at IS NULL AND missing=0 LIMIT 1", params![series.id, ns], |r| r.get(0)).optional())
            .ok()
            .flatten()
    });
    if let Some(old) = owned.map(PathBuf::from).filter(|p| p.exists()) {
        if !new_wins(&st.duplicate_rule, &old, &work) {
            return Err(format!(
                "you already have a better copy ({})",
                old.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        if !st.allow_file_changes {
            return Err("a better copy arrived, but replacing library files is switched off (Settings → Safety)".into());
        }
        crate::maintenance::trash_file(core, &old, None)?;
    }
    if dest.exists() && dest != work {
        return Err(format!("{} already exists", dest.display()));
    }
    move_file(&work, &dest)?;
    if st.pp_write_series_json {
        if let Ok(Some(s)) = crate::repo::series(&core.db, series.id) {
            let _ = crate::metadata::seriesjson::write(&folder, &s);
        }
    }
    // Hand-off: scan just this series folder so the new book appears in the library at once.
    if let Ok(Some(s)) = crate::repo::series(&core.db, series.id) {
        if let Some(lib) = s.library_id {
            let r = crate::scanner::scan_library(core, &JobCtx::detached(), lib, Some(&folder))?;
            log::info!(target: "comicscache::postprocess", "Scanned {}: {}", folder.display(), r.summary());
        }
    }
    copy_to_arc_folders(core, &dest, issue);
    Ok(dest)
}

/// Copies an issue into the folders of story arcs that use arc folders.
fn copy_to_arc_folders(core: &Core, file: &Path, issue: Option<&Issue>) {
    let Some(issue) = issue else { return };
    let arcs: Vec<(String, i64, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT a.folder_path, ai.position, a.name FROM arc_issues ai JOIN story_arcs a ON a.id=ai.arc_id WHERE a.use_arc_folder=1 AND (ai.issue_id=?1 OR (ai.comicvine_issue_id IS NOT NULL AND ai.comicvine_issue_id=?2))")?;
            let v = st.query_map(params![issue.id, issue.comicvine_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    for (folder, pos, _) in arcs {
        if folder.is_empty() {
            continue;
        }
        let dir = PathBuf::from(folder);
        if std::fs::create_dir_all(&dir).is_ok() {
            let name = format!(
                "{:03} - {}",
                pos,
                file.file_name().unwrap_or_default().to_string_lossy()
            );
            let _ = std::fs::copy(file, dir.join(name));
        }
    }
}

/// "Import into series": copies outside files into a chosen series folder, then scans it.
pub fn import_into_series(
    core: &Core,
    files: &[PathBuf],
    series_id: i64,
    rename: bool,
    move_files: bool,
) -> Result<String, String> {
    let series = crate::repo::series(&core.db, series_id)
        .map_err(|e| e.to_string())?
        .ok_or("That series no longer exists")?;
    let folder = series_folder(core, &series)?;
    let st = core.settings();
    let mut n = 0;
    for f in files {
        let fname = f
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let p = naming::parse_filename(&fname);
        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("cbz");
        let name = if rename {
            let label = if p.is_annual {
                format!("Annual {}", p.number)
            } else {
                p.number.clone()
            };
            format!(
                "{}.{ext}",
                naming::apply_template(
                    &st.file_format,
                    &TokenValues {
                        series: &series.name,
                        issue: &label,
                        year: p.year.or(series.year),
                        volume: series.volume,
                        publisher: &series.publisher,
                        title: "",
                        month: "",
                        kind: "",
                        arc: "",
                        zero_pad: st.issue_zero_pad
                    }
                )
            )
        } else {
            fname.clone()
        };
        let dest = folder.join(&name);
        if dest.exists() {
            return Err(format!("{} already exists in the series folder", name));
        }
        if move_files {
            move_file(f, &dest)?;
        } else {
            std::fs::copy(f, &dest).map_err(|e| e.to_string())?;
        }
        n += 1;
    }
    let s = crate::repo::series(&core.db, series_id)
        .map_err(|e| e.to_string())?
        .ok_or("Series vanished")?;
    if let Some(lib) = s.library_id {
        crate::scanner::scan_library(core, &JobCtx::detached(), lib, Some(&folder))?;
    }
    Ok(format!("Imported {n} file(s) into {}", series.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_rules() {
        let dir = tempfile::tempdir().unwrap();
        let png = crate::imaging::encode_png(&image::RgbaImage::from_pixel(
            8,
            8,
            image::Rgba([9, 9, 9, 255]),
        ))
        .unwrap();
        let small = dir.path().join("a.cbz");
        formats::write_cbz(&small, &[("1.png".into(), png.clone())], None).unwrap();
        let big = dir.path().join("b.cbz");
        formats::write_cbz(
            &big,
            &[("1.png".into(), png.clone()), ("2.png".into(), png.clone())],
            None,
        )
        .unwrap();
        assert!(new_wins(&DuplicateRule::PreferLarger, &small, &big));
        assert!(!new_wins(&DuplicateRule::PreferLarger, &big, &small));
        assert!(!new_wins(&DuplicateRule::KeepExisting, &small, &big));
        assert!(new_wins(&DuplicateRule::PreferCbz, &small, &big));
    }

    #[test]
    fn download_lands_in_library() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let root = dir.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Comics",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        let mut st = core.settings();
        st.destination_library_id = Some(lib);
        st.pp_meta_tag = true;
        core.save_settings(st).unwrap();
        // A watched series with one wanted issue, not yet in the library.
        let sid = core.db.with(|c| {
            c.execute("INSERT INTO series(library_id,name,sort_name,year,publisher,monitored,created_at,updated_at) VALUES(NULL,'Saga','Saga',2012,'Image',1,?1,?1)", [now()])?;
            let sid = c.last_insert_rowid();
            c.execute("INSERT INTO issues(series_id,number,number_sort,status,cover_date,updated_at) VALUES(?1,'54',54,'Wanted','2018-07-01',?2)", params![sid, now()])?;
            Ok(sid)
        }).unwrap();
        let dl = dir.path().join("downloads").join("Saga.054.2018.Digital");
        std::fs::create_dir_all(&dl).unwrap();
        let png = crate::imaging::encode_png(&crate::imaging::generated_page(40, 60, 0.2, 3, true))
            .unwrap();
        formats::write_cbz(
            &dl.join("Saga 054 (2018) (Digital).cbr"),
            &[("01.png".into(), png)],
            None,
        )
        .unwrap();
        let msg = process_path(&core, &JobCtx::detached(), &dl, None, None).unwrap();
        assert!(msg.starts_with("Post-processed 1"), "{msg}");
        let dest = root.join("Saga (2012)").join("Saga 054 (2018).cbz");
        assert!(dest.exists(), "renamed and moved into the series folder");
        let mut src = formats::open(&dest).unwrap();
        let ci = ComicInfo::parse(&String::from_utf8_lossy(
            &src.entry("ComicInfo.xml").unwrap(),
        ))
        .unwrap();
        assert_eq!(ci.get("Number"), "54");
        let issues = crate::repo::issues_for_series(&core.db, sid);
        assert_eq!(issues[0].status, "Downloaded");
        assert!(issues[0].book_id.is_some(), "linked to the scanned book");
    }
}
