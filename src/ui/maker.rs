//! "Create a CBZ": pick where the pages come from, optionally fill in the details (ComicInfo.xml, with a
//! ComicVine look-up), then file the new CBZ in the library or save it where you choose.

use super::widgets::*;
use super::App;
use crate::i18n::t;
use crate::maker::{Destination, Request, Source};
use crate::metadata::comicinfo::ComicInfo;
use crate::metadata::comicvine::CvVolume;
use egui::RichText;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Kind {
    #[default]
    Folder,
    Images,
    Pdf,
    Archive,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SaveTo {
    Library,
    Elsewhere,
}

#[derive(Default)]
pub struct State {
    pub kind: Kind,
    pub folder: Option<PathBuf>,
    pub folder_count: usize,
    pub images: Vec<PathBuf>,
    pub pdf: Option<PathBuf>,
    pub archive: Option<PathBuf>,
    pub with_details: bool,
    pub form: BTreeMap<String, String>,
    pub more: bool,
    /// The person picked where to save; until then it follows whether the details name a series.
    pub save_to: Option<SaveTo>,
    pub library_id: Option<i64>,
    cv_pending: Option<Pending<Vec<CvVolume>>>,
    cv_results: Vec<CvVolume>,
    fill_pending: Option<Pending<ComicInfo>>,
    existing_pending: Option<Pending<Option<ComicInfo>>>,
    /// The library path the details give, kept until the details change.
    preview: Option<(String, Result<PathBuf, String>)>,
}

/// The main details, in the order shown.
const MAIN: [(&str, &str); 9] = [
    ("Series", "make.f.series"),
    ("Number", "make.f.number"),
    ("Title", "make.f.title"),
    ("Year", "make.f.year"),
    ("Month", "make.f.month"),
    ("Publisher", "make.f.publisher"),
    ("Writer", "make.f.writer"),
    ("Penciller", "make.f.penciller"),
    ("CoverArtist", "make.f.cover_artist"),
];

/// The rest of ComicInfo, behind "More details".
const MORE: [(&str, &str); 17] = [
    ("Volume", "make.f.volume"),
    ("Day", "make.f.day"),
    ("Count", "make.f.count"),
    ("Imprint", "make.f.imprint"),
    ("Inker", "make.f.inker"),
    ("Colorist", "make.f.colorist"),
    ("Letterer", "make.f.letterer"),
    ("Editor", "make.f.editor"),
    ("StoryArc", "make.f.arc"),
    ("Genre", "make.f.genre"),
    ("Tags", "make.f.tags"),
    ("Characters", "make.f.characters"),
    ("Teams", "make.f.teams"),
    ("Locations", "make.f.locations"),
    ("LanguageISO", "make.f.language"),
    ("Web", "make.f.web"),
    ("Notes", "make.f.notes"),
];

const FORMATS: [&str; 6] = ["", "Annual", "One-Shot", "TPB", "Graphic Novel", "Digital"];
const MANGA: [&str; 3] = ["", "Yes", "YesAndRightToLeft"];

impl State {
    pub fn source(&self) -> Option<Source> {
        let s = match self.kind {
            Kind::Folder => Source::Folder(self.folder.clone()?),
            Kind::Images if !self.images.is_empty() => Source::Images(self.images.clone()),
            Kind::Images => return None,
            Kind::Pdf => Source::Pdf(self.pdf.clone()?),
            Kind::Archive => Source::Archive(self.archive.clone()?),
        };
        Some(s)
    }

    pub fn comicinfo(&self) -> Option<ComicInfo> {
        if !self.with_details {
            return None;
        }
        let mut ci = ComicInfo::default();
        for (k, v) in &self.form {
            ci.set(k, v.as_str());
        }
        Some(ci)
    }

    fn field(&self, k: &str) -> &str {
        self.form.get(k).map(|s| s.trim()).unwrap_or("")
    }

    fn load(&mut self, ci: &ComicInfo) {
        self.form = ci.fields.clone();
        self.form.remove("PageCount");
        self.with_details = true;
        self.preview = None;
    }

    /// Where Create will put the file: the library when the details name a series (unless the person
    /// chose otherwise), else a place they pick.
    pub fn save_to(&self, have_library: bool) -> SaveTo {
        let can_library = have_library && self.with_details && !self.field("Series").is_empty();
        match self.save_to {
            Some(SaveTo::Library) if can_library => SaveTo::Library,
            Some(SaveTo::Elsewhere) => SaveTo::Elsewhere,
            _ if can_library => SaveTo::Library,
            _ => SaveTo::Elsewhere,
        }
    }

    /// The file name to suggest in the save dialog.
    pub fn suggested_file_name(&self, src: &Source) -> String {
        let series = self.field("Series");
        let name = if self.with_details && !series.is_empty() {
            let mut n = series.to_string();
            if !self.field("Number").is_empty() {
                n.push_str(&format!(" {}", self.field("Number")));
            }
            if !self.field("Year").is_empty() {
                n.push_str(&format!(" ({})", self.field("Year")));
            }
            crate::naming::sanitize_path_component(&n)
        } else {
            src.suggested_stem()
        };
        format!("{name}.cbz")
    }
}

fn step(ui: &mut egui::Ui, n: &str, title: &str) {
    ui.label(RichText::new(format!("{n}  {title}")).size(17.0).strong().color(pal().text));
    ui.add_space(4.0);
}

fn path_label(ui: &mut egui::Ui, p: &Option<PathBuf>) {
    match p {
        Some(p) => {
            ui.label(RichText::new(p.display().to_string()).color(pal().text));
        }
        None => muted(ui, t("make.nothing_chosen")),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if !app.is_admin() {
        muted(ui, t("admin.only"));
        return;
    }
    poll(app);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        section_title(ui, t("make.title"));
        muted(ui, t("make.intro"));
        ui.add_space(10.0);
        frame_panel().show(ui, |ui| {
            ui.set_width(ui.available_width().min(860.0));
            pages_step(app, ui);
        });
        ui.add_space(12.0);
        frame_panel().show(ui, |ui| {
            ui.set_width(ui.available_width().min(860.0));
            details_step(app, ui);
        });
        ui.add_space(12.0);
        frame_panel().show(ui, |ui| {
            ui.set_width(ui.available_width().min(860.0));
            save_step(app, ui);
        });
        ui.add_space(20.0);
    });
}

fn poll(app: &mut App) {
    let m = &mut app.make;
    if let Some(r) = m.cv_pending.as_ref().and_then(|p| p.take()) {
        m.cv_pending = None;
        match r {
            Ok(v) if v.is_empty() => app.toast_err(t("make.cv_none")),
            Ok(v) => app.make.cv_results = v,
            Err(e) => app.toast_err(e),
        }
    }
    let m = &mut app.make;
    if let Some(r) = m.fill_pending.as_ref().and_then(|p| p.take()) {
        m.fill_pending = None;
        match r {
            Ok(ci) => {
                app.make.load(&ci);
                app.make.cv_results.clear();
                app.toast(t("make.cv_filled"));
            }
            Err(e) => app.toast_err(e),
        }
    }
    let m = &mut app.make;
    if let Some(r) = m.existing_pending.as_ref().and_then(|p| p.take()) {
        m.existing_pending = None;
        if let Ok(Some(ci)) = r {
            app.make.load(&ci);
            app.toast(t("make.kept_details"));
        }
    }
}

fn pages_step(app: &mut App, ui: &mut egui::Ui) {
    step(ui, "1", t("make.pages"));
    ui.horizontal_wrapped(|ui| {
        for (k, label) in [(Kind::Folder, "make.src.folder"), (Kind::Images, "make.src.images"), (Kind::Pdf, "make.src.pdf"), (Kind::Archive, "make.src.archive")] {
            if chip(ui, t(label), app.make.kind == k).clicked() {
                app.make.kind = k;
            }
        }
    });
    ui.add_space(6.0);
    let m = &mut app.make;
    match m.kind {
        Kind::Folder => {
            ui.horizontal(|ui| {
                if dex_button(ui, format!("📁 {}", t("make.choose_folder"))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        m.folder_count = crate::maker::folder_images(&p).len();
                        m.folder = Some(p);
                    }
                }
                path_label(ui, &m.folder);
            });
            if m.folder.is_some() {
                muted(ui, t("make.found_images").replace("{n}", &m.folder_count.to_string()));
            }
            muted(ui, t("make.folder_help"));
        }
        Kind::Images => {
            ui.horizontal(|ui| {
                if dex_button(ui, format!("➕ {}", t("make.add_images"))).clicked() {
                    if let Some(files) = rfd::FileDialog::new().add_filter(t("make.images_filter"), &crate::formats::IMAGE_EXTS).pick_files() {
                        m.images.extend(files);
                    }
                }
                if !m.images.is_empty() {
                    if small_dex_button(ui, t("make.sort_name")).clicked() {
                        m.images.sort_by(|a, b| crate::formats::natural_cmp(&a.file_name().unwrap_or_default().to_string_lossy(), &b.file_name().unwrap_or_default().to_string_lossy()));
                    }
                    if small_dex_button(ui, t("make.clear")).clicked() {
                        m.images.clear();
                    }
                }
            });
            if m.images.is_empty() {
                muted(ui, t("make.images_help"));
            } else {
                muted(ui, t("make.order_help").replace("{n}", &m.images.len().to_string()));
                let mut act: Option<(usize, i32)> = None;
                egui::ScrollArea::vertical().id_salt("make-images").max_height(260.0).show(ui, |ui| {
                    egui::Grid::new("make-images-grid").striped(true).num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
                        let last = m.images.len() - 1;
                        for (i, p) in m.images.iter().enumerate() {
                            ui.label(RichText::new(format!("{}", i + 1)).color(pal().muted));
                            ui.label(p.file_name().unwrap_or_default().to_string_lossy());
                            ui.horizontal(|ui| {
                                if ui.add_enabled(i > 0, egui::Button::new("⬆").small()).on_hover_text(t("make.up")).clicked() {
                                    act = Some((i, -1));
                                }
                                if ui.add_enabled(i < last, egui::Button::new("⬇").small()).on_hover_text(t("make.down")).clicked() {
                                    act = Some((i, 1));
                                }
                                if ui.add(egui::Button::new("✖").small()).on_hover_text(t("action.remove")).clicked() {
                                    act = Some((i, 0));
                                }
                            });
                            ui.end_row();
                        }
                    });
                });
                match act {
                    Some((i, 0)) => {
                        m.images.remove(i);
                    }
                    Some((i, d)) => m.images.swap(i, (i as i32 + d) as usize),
                    None => {}
                }
            }
        }
        Kind::Pdf => {
            ui.horizontal(|ui| {
                if dex_button(ui, format!("📄 {}", t("make.choose_pdf"))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        m.pdf = Some(p);
                    }
                }
                path_label(ui, &m.pdf);
            });
            muted(ui, t("make.pdf_help"));
        }
        Kind::Archive => {
            ui.horizontal(|ui| {
                if dex_button(ui, format!("🗄 {}", t("make.choose_archive"))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("CBR / CBZ", &["cbr", "cbz", "rar", "zip"]).pick_file() {
                        // Bring the details the file already has into the form.
                        let path = p.clone();
                        m.existing_pending = Some(Pending::spawn(ui.ctx(), move || {
                            let mut b = crate::formats::open(&path)?;
                            Ok(b.entry("ComicInfo.xml").and_then(|x| ComicInfo::parse(&String::from_utf8_lossy(&x)).ok()))
                        }));
                        m.archive = Some(p);
                    }
                }
                path_label(ui, &m.archive);
            });
            muted(ui, t("make.archive_help"));
        }
    }
}

fn text_field(ui: &mut egui::Ui, form: &mut BTreeMap<String, String>, key: &str, label: &str, changed: &mut bool) {
    ui.label(label);
    let v = form.entry(key.to_string()).or_default();
    let width = if matches!(key, "Number" | "Year" | "Month" | "Day" | "Volume" | "Count" | "LanguageISO") { 120.0 } else { 460.0 };
    *changed |= ui.add(egui::TextEdit::singleline(v).desired_width(width)).changed();
    ui.end_row();
}

fn choice_field(ui: &mut egui::Ui, form: &mut BTreeMap<String, String>, key: &str, label: &str, options: &[&str], changed: &mut bool) {
    ui.label(label);
    let v = form.entry(key.to_string()).or_default();
    let shown = if v.is_empty() { t("make.none").to_string() } else { v.clone() };
    egui::ComboBox::from_id_salt(format!("make-{key}")).selected_text(shown).width(200.0).show_ui(ui, |ui| {
        for o in options {
            let text = if o.is_empty() { t("make.none") } else { o };
            if ui.selectable_label(v == o, text).clicked() {
                *v = o.to_string();
                *changed = true;
            }
        }
    });
    ui.end_row();
}

fn details_step(app: &mut App, ui: &mut egui::Ui) {
    step(ui, "2", t("make.details"));
    ui.checkbox(&mut app.make.with_details, RichText::new(t("make.with_details")).color(pal().text));
    if !app.make.with_details {
        muted(ui, t("make.details_help"));
        return;
    }
    // ComicVine look-up: search with the series, then fill from the chosen volume's issue.
    ui.horizontal(|ui| {
        let busy = app.make.cv_pending.is_some() || app.make.fill_pending.is_some();
        let series = app.make.field("Series").to_string();
        if ui.add_enabled(!busy && !series.is_empty(), DexButton::outline(format!("🔎 {}", t("make.cv_find")))).clicked() {
            let core = app.core.clone();
            app.make.cv_pending = Some(Pending::spawn(ui.ctx(), move || crate::metadata::comicvine::ComicVine::from_settings(&core.db, &core.settings())?.search_volumes(&series)));
        }
        if busy {
            ui.spinner();
        }
        muted(ui, t("make.cv_help"));
    });
    if !app.make.cv_results.is_empty() {
        let mut chosen = None;
        egui::ScrollArea::vertical().id_salt("make-cv").max_height(220.0).show(ui, |ui| {
            egui::Grid::new("make-cv-grid").striped(true).num_columns(5).show(ui, |ui| {
                for v in &app.make.cv_results {
                    ui.label(RichText::new(&v.name).color(pal().text));
                    ui.label(v.start_year.map(|y| y.to_string()).unwrap_or_default());
                    ui.label(&v.publisher);
                    ui.label(t("make.cv_issues").replace("{n}", &v.count_of_issues.unwrap_or(0).to_string()));
                    if small_dex_button(ui, t("make.cv_use")).clicked() {
                        chosen = Some(v.clone());
                    }
                    ui.end_row();
                }
            });
        });
        if small_dex_button(ui, t("action.close")).clicked() {
            app.make.cv_results.clear();
        }
        if let Some(v) = chosen {
            let core = app.core.clone();
            let base = app.make.comicinfo().unwrap_or_default();
            let number = app.make.field("Number").to_string();
            app.make.fill_pending = Some(Pending::spawn(ui.ctx(), move || crate::maker::comicvine_details(&core, &v, &number, &base)));
        }
        ui.add_space(6.0);
    }
    let m = &mut app.make;
    let mut changed = false;
    egui::Grid::new("make-form").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
        for (k, label) in MAIN {
            text_field(ui, &mut m.form, k, t(label), &mut changed);
        }
        choice_field(ui, &mut m.form, "Format", t("make.f.format"), &FORMATS, &mut changed);
        ui.label(t("make.f.summary"));
        let v = m.form.entry("Summary".to_string()).or_default();
        ui.add(egui::TextEdit::multiline(v).desired_rows(3).desired_width(460.0));
        ui.end_row();
    });
    ui.add_space(4.0);
    let more = if m.more { t("make.fewer") } else { t("make.more") };
    if small_dex_button(ui, more).clicked() {
        m.more = !m.more;
    }
    if m.more {
        egui::Grid::new("make-form-more").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            for (k, label) in MORE {
                text_field(ui, &mut m.form, k, t(label), &mut changed);
            }
            choice_field(ui, &mut m.form, "Manga", t("make.f.manga"), &MANGA, &mut changed);
            choice_field(ui, &mut m.form, "AgeRating", t("make.f.age"), &["", "Everyone", "Everyone 10+", "Teen", "Mature 17+", "Adults Only 18+"], &mut changed);
        });
    }
    if changed {
        m.preview = None;
    }
}

fn save_step(app: &mut App, ui: &mut egui::Ui) {
    step(ui, "3", t("make.save"));
    let libs = crate::repo::libraries(&app.core.db);
    if app.make.library_id.is_none_or(|id| !libs.iter().any(|l| l.id == id)) {
        app.make.library_id = app.core.settings().destination_library_id.filter(|id| libs.iter().any(|l| l.id == *id)).or_else(|| libs.first().map(|l| l.id));
    }
    let mode = app.make.save_to(!libs.is_empty());
    let can_library = !libs.is_empty() && app.make.with_details && !app.make.field("Series").is_empty();
    ui.horizontal(|ui| {
        if ui.add_enabled(can_library, egui::RadioButton::new(mode == SaveTo::Library, t("make.to_library"))).clicked() {
            app.make.save_to = Some(SaveTo::Library);
        }
        if ui.radio(mode == SaveTo::Elsewhere, t("make.to_file")).clicked() {
            app.make.save_to = Some(SaveTo::Elsewhere);
        }
    });
    if !can_library {
        muted(ui, if libs.is_empty() { t("make.no_library") } else { t("make.library_needs_series") });
    }
    if mode == SaveTo::Library {
        if libs.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(t("make.library"));
                let cur = app.make.library_id;
                let shown = libs.iter().find(|l| Some(l.id) == cur).map(|l| l.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("make-lib").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    for l in &libs {
                        if ui.selectable_label(cur == Some(l.id), &l.name).clicked() {
                            app.make.library_id = Some(l.id);
                            app.make.preview = None;
                        }
                    }
                });
            });
        }
        // The path the library's folder and file formats give (Settings, Downloader).
        let ci = app.make.comicinfo().unwrap_or_default();
        let key = format!("{:?}|{}", app.make.library_id, ci.to_xml());
        if app.make.preview.as_ref().map(|p| p.0 != key).unwrap_or(true) {
            let r = app.make.library_id.ok_or_else(|| t("make.no_library").to_string()).and_then(|id| crate::maker::library_path(&app.core, id, &ci));
            app.make.preview = Some((key, r));
        }
        match &app.make.preview.as_ref().unwrap().1 {
            Ok(p) => {
                ui.horizontal_wrapped(|ui| {
                    muted(ui, t("make.will_save"));
                    ui.label(RichText::new(p.display().to_string()).monospace().color(pal().text));
                });
                if p.exists() {
                    ui.label(RichText::new(t("make.exists")).color(pal().bad));
                }
            }
            Err(e) => {
                ui.label(RichText::new(e).color(pal().bad));
            }
        }
    } else {
        muted(ui, t("make.ask_where"));
    }
    ui.add_space(8.0);
    let src = app.make.source();
    let ready = src.is_some();
    ui.horizontal(|ui| {
        if ui.add_enabled(ready, DexButton::primary(format!("📦 {}", t("make.create")))).clicked() {
            let src = src.clone().unwrap();
            let dest = match mode {
                SaveTo::Library => app.make.library_id.map(Destination::Library),
                SaveTo::Elsewhere => rfd::FileDialog::new().set_title(t("make.create")).add_filter("CBZ", &["cbz"]).set_file_name(app.make.suggested_file_name(&src)).save_file().map(Destination::File),
            };
            if let Some(dest) = dest {
                let id = crate::tasks::make_cbz(&app.core, Request { source: src, comicinfo: app.make.comicinfo(), dest });
                app.make.preview = None;
                app.queued(id, t("make.creating"));
            }
        }
        if !ready {
            muted(ui, t("make.pick_pages_first"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_to_the_library_only_when_the_details_name_a_series() {
        let mut s = State::default();
        assert_eq!(s.save_to(true), SaveTo::Elsewhere);
        s.with_details = true;
        s.form.insert("Series".into(), "  ".into());
        assert_eq!(s.save_to(true), SaveTo::Elsewhere);
        s.form.insert("Series".into(), "Night Owl".into());
        assert_eq!(s.save_to(true), SaveTo::Library);
        assert_eq!(s.save_to(false), SaveTo::Elsewhere, "no library to file it in");
        s.save_to = Some(SaveTo::Elsewhere);
        assert_eq!(s.save_to(true), SaveTo::Elsewhere, "the person's choice wins");
        s.with_details = false;
        s.save_to = Some(SaveTo::Library);
        assert_eq!(s.save_to(true), SaveTo::Elsewhere, "the library needs the details");
    }

    #[test]
    fn suggests_a_file_name() {
        let mut s = State::default();
        let src = Source::Folder(PathBuf::from("/scans/My Scans"));
        assert_eq!(s.suggested_file_name(&src), "My Scans.cbz");
        s.with_details = true;
        s.form.insert("Series".into(), "Night Owl".into());
        s.form.insert("Number".into(), "3".into());
        s.form.insert("Year".into(), "2024".into());
        assert_eq!(s.suggested_file_name(&src), "Night Owl 3 (2024).cbz");
        assert_eq!(s.comicinfo().unwrap().get("Number"), "3");
    }

    #[test]
    fn needs_a_source_before_creating() {
        let mut s = State::default();
        assert!(s.source().is_none());
        s.kind = Kind::Images;
        assert!(s.source().is_none());
        s.images.push(PathBuf::from("a.png"));
        assert_eq!(s.source(), Some(Source::Images(vec![PathBuf::from("a.png")])));
    }
}
