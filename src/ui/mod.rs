//! The desktop window: navigation, top bar, toasts, confirmations and the `--screenshot` mode.

mod admin;
mod browse;
pub mod buttons;
mod downloader;
mod help;
mod home;
mod lists;
mod reader;
mod series;
mod settings;
pub mod tray;
pub mod widgets;
pub mod window_frame;

use crate::auth::Access;
use crate::ctx::CoreRef;
use crate::i18n::t;
use crate::models::User;
use egui::{Color32, RichText};
use std::path::PathBuf;
use std::time::Instant;
use widgets::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Home,
    Browse,
    Series(i64),
    Book(i64),
    Reader(i64),
    Search,
    Collections,
    ReadLists,
    Downloader,
    Jobs,
    Settings,
    Maintenance,
    Help(String),
}

pub enum ConfirmAction {
    DeleteBook(i64),
    DeleteLibrary(i64),
    DeleteUser(i64),
    DeleteGroup(i64),
    DeleteCollection(i64),
    DeleteReadList(i64),
    EmptyTrash,
    RemoveDuplicatePage(String),
    ConvertCbr(Option<i64>),
    FixExtensions(Option<i64>),
    MetaTag(Vec<i64>),
    RestoreBackup(PathBuf),
}

/// The reader's own window. Books open in a separate window so the library window stays free to use while
/// you read. In `--screenshot` mode, or where a second window can't be made, the reader fills the library
/// window instead, as it used to.
#[derive(Default)]
struct ReaderWindow {
    /// The size the window opens at; set when it opens and kept until it closes.
    open_with: Option<WindowSize>,
    /// The window's size in the last frame, remembered when it closes.
    last: Option<WindowSize>,
    /// Bring the window to the front in the next frame (a book was opened while it was already open).
    focus: bool,
    /// No second window could be made here, so the reader uses the library window.
    embedded: bool,
}

/// The reader window's size and whether it was maximized, as kept in the `desktop_reader_window` setting
/// (`"980x860"` or `"980x860,max"`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSize {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl WindowSize {
    pub const DEFAULT: WindowSize = WindowSize {
        width: 980.0,
        height: 860.0,
        maximized: false,
    };
    pub const MIN: [f32; 2] = [480.0, 360.0];

    pub fn parse(s: &str) -> Option<WindowSize> {
        let (size, flag) = match s.trim().split_once(',') {
            Some((a, b)) => (a, Some(b.trim())),
            None => (s.trim(), None),
        };
        let maximized = match flag {
            None => false,
            Some("max") => true,
            Some(_) => return None,
        };
        let (w, h) = size.split_once('x')?;
        let (width, height) = (w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?);
        let ok = |v: f32, min: f32| v.is_finite() && (min..=16384.0).contains(&v);
        (ok(width, Self::MIN[0]) && ok(height, Self::MIN[1])).then_some(WindowSize {
            width,
            height,
            maximized,
        })
    }

    pub fn to_setting(self) -> String {
        format!(
            "{:.0}x{:.0}{}",
            self.width,
            self.height,
            if self.maximized { ",max" } else { "" }
        )
    }
}

fn reader_viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("comicscache-reader")
}

pub struct Confirm {
    pub title: String,
    pub body: String,
    pub button: String,
    pub action: ConfirmAction,
}

pub struct App {
    pub core: CoreRef,
    pub user: User,
    pub access: Access,
    pub page: Page,
    pub back: Vec<Page>,
    pub thumbs: Thumbs,
    toasts: Vec<(String, Instant, bool)>,
    pub search: String,
    pub confirm: Option<Confirm>,
    pub seen_version: u64,
    pub home: home::State,
    pub browse: browse::State,
    pub series: series::State,
    pub reader: Option<reader::ReaderState>,
    pub lists: lists::State,
    pub dl: downloader::State,
    pub settings_ui: settings::State,
    pub admin: admin::State,
    pub help: help::State,
    pub switch_user: Option<(String, String, String)>,
    reader_win: ReaderWindow,
    screenshot: Option<(PathBuf, u32)>,
    /// Where the `--screenshot` capture lands once egui hands it back.
    screenshot_image: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    frames: u32,
    server_status: String,
    /// The notification-area icon (Windows); kept here so it stays while the window runs.
    _tray: Option<tray::Tray>,
    /// Started with `--tray`: hide the window once eframe has shown it (it always shows after the first frame).
    start_hidden: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext,
        core: CoreRef,
        screenshot: Option<PathBuf>,
        server_status: String,
        start_hidden: bool,
    ) -> App {
        widgets::install_fonts(&cc.egui_ctx);
        tray::remember_window(cc);
        let tray_icon = if screenshot.is_none() {
            tray::create(&cc.egui_ctx, &core)
        } else {
            None
        };
        // Another copy started on this data folder brings this window back (or quits it, for the installer).
        {
            let (ctx, core) = (cc.egui_ctx.clone(), core.clone());
            crate::instance::on_request(move |r| match r {
                crate::instance::Request::Show => tray::show(&ctx),
                crate::instance::Request::Quit => tray::quit(&ctx, &core),
            });
        }
        let start_hidden = start_hidden && tray_icon.is_some();
        apply_theme(&cc.egui_ctx, &core.settings().ui_theme);
        let users = crate::auth::list_users(&core.db);
        let wanted: Option<i64> = core
            .db
            .setting("desktop_user_id")
            .and_then(|v| v.parse().ok());
        let user = wanted
            .and_then(|id| users.iter().find(|u| u.id == id).cloned())
            .or_else(|| users.iter().find(|u| u.is_admin).cloned())
            .or_else(|| users.first().cloned())
            .expect("an admin user exists");
        let access = Access::for_user(&user);
        let thumbs = Thumbs::new(core.clone(), cc.egui_ctx.clone());
        App {
            settings_ui: settings::State::new(&core),
            core,
            user,
            access,
            page: Page::Home,
            back: vec![],
            thumbs,
            toasts: vec![],
            search: String::new(),
            confirm: None,
            seen_version: 0,
            home: Default::default(),
            browse: Default::default(),
            series: Default::default(),
            reader: None,
            lists: Default::default(),
            dl: Default::default(),
            admin: Default::default(),
            help: Default::default(),
            switch_user: None,
            reader_win: Default::default(),
            screenshot: screenshot.map(|p| (p, 0)),
            screenshot_image: Default::default(),
            frames: 0,
            server_status,
            _tray: tray_icon,
            start_hidden,
        }
    }

    /// Opens a page by name (the `--page` option).
    pub fn start_on(&mut self, ctx: &egui::Context, name: &str) {
        let (kind, id) = name
            .split_once(':')
            .map(|(k, v)| (k, v.parse::<i64>().ok()))
            .unwrap_or((name, None));
        match (kind, id) {
            ("browse", _) => self.page = Page::Browse,
            ("series", Some(i)) => self.page = Page::Series(i),
            ("book", Some(i)) => self.page = Page::Book(i),
            ("read", Some(i)) => self.open_reader(ctx, i),
            ("collections", _) => self.page = Page::Collections,
            ("readlists", _) => self.page = Page::ReadLists,
            ("downloader", _) => self.page = Page::Downloader,
            ("jobs", _) => self.page = Page::Jobs,
            ("settings", _) => {
                if name == "settings:interface" {
                    self.settings_ui.tab = settings::Tab::Interface;
                }
                self.page = Page::Settings;
            }
            ("maintenance", _) => self.page = Page::Maintenance,
            ("help", _) => {
                self.page = Page::Help(
                    name.split_once(':')
                        .map(|x| x.1)
                        .unwrap_or("overview")
                        .to_string(),
                )
            }
            ("client-form", _) => {
                self.settings_ui
                    .open_client_example(name.split_once(':').map(|x| x.1).unwrap_or("sabnzbd"));
                self.page = Page::Settings;
            }
            ("indexer-form", _) => {
                self.settings_ui.open_indexer_example();
                self.page = Page::Settings;
            }
            ("group-form", Some(i)) => {
                self.settings_ui.open_group(&self.core, i);
                self.page = Page::Settings;
            }
            ("user-form", Some(i)) => {
                self.settings_ui.open_user(&self.core, i);
                self.page = Page::Settings;
            }
            _ => self.page = Page::Home,
        }
    }

    pub fn go(&mut self, p: Page) {
        if self.page != p {
            let prev = std::mem::replace(&mut self.page, p);
            if !matches!(prev, Page::Reader(_)) {
                self.back.push(prev);
                if self.back.len() > 50 {
                    self.back.remove(0);
                }
            }
        }
    }

    pub fn go_back(&mut self) {
        if let Some(p) = self.back.pop() {
            self.page = p;
        } else {
            self.page = Page::Home;
        }
    }

    /// Whether books open in the reader's own window (see [`ReaderWindow`]).
    pub fn reader_in_window(&self, ctx: &egui::Context) -> bool {
        self.screenshot.is_none() && !self.reader_win.embedded && !ctx.embed_viewports()
    }

    pub fn open_reader(&mut self, ctx: &egui::Context, book_id: i64) {
        match reader::ReaderState::open(ctx, &self.core, &self.access, book_id) {
            Ok(r) => {
                let was_open = self.reader.is_some();
                self.reader = Some(r);
                if self.reader_in_window(ctx) {
                    // The book shows in the reader window; the library window stays where it is.
                    self.reader_win.focus = was_open;
                    return;
                }
                if !matches!(self.page, Page::Reader(_)) {
                    self.back.push(self.page.clone());
                }
                self.page = Page::Reader(book_id);
            }
            Err(e) => self.toast_err(e),
        }
    }

    /// Closes the book. With the reader in its own window, that window closes and the library window comes
    /// to the front; otherwise the library window goes back to where you were.
    pub fn close_reader(&mut self, ctx: &egui::Context) {
        self.reader = None;
        if self.reader_in_window(ctx) {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
            return;
        }
        self.go_back();
        if matches!(self.page, Page::Reader(_)) {
            self.page = Page::Home;
        }
    }

    fn saved_reader_size(&self) -> WindowSize {
        self.core
            .db
            .setting("desktop_reader_window")
            .and_then(|s| WindowSize::parse(&s))
            .unwrap_or(WindowSize::DEFAULT)
    }

    fn remember_reader_size(&mut self) {
        if let Some(size) = self.reader_win.last.take() {
            let _ = self
                .core
                .db
                .set_setting("desktop_reader_window", &size.to_setting());
        }
    }

    /// Shows the open book in the reader's own window.
    fn reader_window(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.reader else { return };
        let title = format!("{} · ComicsCache", r.title());
        let size = match self.reader_win.open_with {
            Some(s) => s,
            None => {
                let s = self.saved_reader_size();
                self.reader_win.open_with = Some(s);
                s
            }
        };
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([size.width, size.height])
            .with_min_inner_size(WindowSize::MIN)
            .with_maximized(size.maximized)
            .with_decorations(window_frame::decorations());
        if std::mem::take(&mut self.reader_win.focus) {
            ctx.send_viewport_cmd_to(reader_viewport(), egui::ViewportCommand::Focus);
        }
        ctx.show_viewport_immediate(reader_viewport(), builder, |rui, class| {
            if class == egui::ViewportClass::EmbeddedWindow {
                self.reader_win.embedded = true;
                return;
            }
            let rctx = rui.ctx().clone();
            let (rect, maximized, close) = rctx.input(|i| {
                (
                    i.viewport().inner_rect,
                    i.viewport().maximized.unwrap_or(false),
                    i.viewport().close_requested(),
                )
            });
            if let Some(rect) = rect {
                if rect.width() >= WindowSize::MIN[0] && rect.height() >= WindowSize::MIN[1] {
                    self.reader_win.last = Some(WindowSize {
                        width: rect.width(),
                        height: rect.height(),
                        maximized,
                    });
                }
            }
            if close {
                self.close_reader(&rctx);
            } else {
                reader::show(self, rui);
                window_frame::edge_resize(&rctx);
            }
        });
        if self.reader_win.embedded {
            // No second window here: read in the library window instead.
            if let Some(id) = self.reader.as_ref().map(|r| r.book.id) {
                self.back.push(self.page.clone());
                self.page = Page::Reader(id);
            }
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toasts.push((msg.into(), Instant::now(), false));
    }

    pub fn toast_err(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        log::warn!(target: "comicscache::ui", "{m}");
        self.toasts.push((m, Instant::now(), true));
    }

    /// Shows a result message from an action.
    pub fn report<T: std::fmt::Display, E: std::fmt::Display>(&mut self, r: Result<T, E>) {
        match r {
            Ok(m) => self.toast(m.to_string()),
            Err(e) => self.toast_err(e.to_string()),
        }
    }

    pub fn queued(&mut self, id: Option<u64>, what: &str) {
        match id {
            Some(_) => self.toast(format!("{what} started; follow it under Jobs")),
            None => self.toast(format!("{what} is already running")),
        }
    }

    /// Opens the web app in the browser at `page`, already signed in as the desktop user.
    pub fn open_web(&mut self, page: &str) {
        match crate::server::signed_in_link(&self.core, self.user.id, page) {
            Some(url) => {
                if let Err(e) = open_in_browser(&url) {
                    self.toast_err(e);
                }
            }
            None => self.toast_err("The network server is off (Settings › Server & sign-in)"),
        }
    }

    pub fn is_admin(&self) -> bool {
        self.user.is_admin
    }

    pub fn set_user(&mut self, u: User) {
        let _ = self
            .core
            .db
            .set_setting("desktop_user_id", &u.id.to_string());
        self.access = Access::for_user(&u);
        // A book open in the reader window belongs to the previous user.
        self.reader = None;
        self.user = u;
        self.seen_version = 0;
        self.page = Page::Home;
        self.back.clear();
    }

    fn run_confirm(&mut self, ctx: &egui::Context, a: ConfirmAction) {
        let core = self.core.clone();
        match a {
            ConfirmAction::DeleteBook(id) => {
                if self.reader.as_ref().map(|r| r.book.id) == Some(id) {
                    self.close_reader(ctx);
                }
                let r = crate::maintenance::delete_book(&core, id);
                if r.is_ok() && self.page == Page::Book(id) {
                    self.go_back();
                }
                self.report(r);
            }
            ConfirmAction::DeleteLibrary(id) => {
                let r = crate::repo::delete_library(&core.db, id)
                    .map(|_| "Library removed (your files were not touched)");
                self.report(r);
            }
            ConfirmAction::DeleteUser(id) => {
                let r = crate::auth::delete_user(&core.db, id).map(|_| "User deleted");
                self.report(r);
            }
            ConfirmAction::DeleteGroup(id) => {
                let r = crate::groups::delete_group(&core.db, id).map(|_| "Group deleted");
                self.report(r);
            }
            ConfirmAction::DeleteCollection(id) => {
                let r = crate::repo::delete_collection(&core.db, id).map(|_| "Collection deleted");
                self.lists.selected_collection = None;
                self.report(r);
            }
            ConfirmAction::DeleteReadList(id) => {
                let r = crate::repo::delete_readlist(&core.db, id).map(|_| "Read list deleted");
                self.lists.selected_readlist = None;
                self.report(r);
            }
            ConfirmAction::EmptyTrash => {
                let r = crate::maintenance::empty_trash(&core);
                self.report(r);
            }
            ConfirmAction::RemoveDuplicatePage(h) => {
                let id = crate::tasks::remove_duplicate_page(&core, h);
                self.queued(id, "Removing the duplicate page");
            }
            ConfirmAction::ConvertCbr(lib) => {
                let id = crate::tasks::convert_cbr(&core, lib);
                self.queued(id, "CBR to CBZ conversion");
            }
            ConfirmAction::FixExtensions(lib) => {
                let id = crate::tasks::fix_extensions(&core, lib);
                self.queued(id, "Fixing file extensions");
            }
            ConfirmAction::MetaTag(ids) => {
                let id = crate::tasks::meta_tag(&core, ids);
                self.queued(id, "Meta-tagging");
            }
            ConfirmAction::RestoreBackup(p) => {
                let r = crate::maintenance::stage_restore(&core, &p);
                self.report(r);
            }
        }
        self.thumbs.begin_frame(ctx);
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::top("top")
            .exact_size(54.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal().panel)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(egui::Stroke::new(pal().border, pal().line)),
            )
            .show(root, |ui| {
                // With ComicsCache's own frame, the bar's empty space moves the window.
                window_frame::drag_area(ui, ui.max_rect().expand2(egui::vec2(14.0, 8.0)));
                ui.horizontal_centered(|ui| {
                    let back = ui.add_enabled(
                        !self.back.is_empty(),
                        DexButton::icon(Variant::Outline, "⬅").small(),
                    );
                    if back.on_hover_text(t("action.back")).clicked() {
                        self.go_back();
                    }
                    // Not selectable, so dragging the logo moves the window instead of selecting its text.
                    ui.add(
                        egui::Label::new(RichText::new("📖").color(pal().accent).size(20.0))
                            .selectable(false),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new("COMICSCACHE")
                                .font(widgets::display_font(24.0))
                                .color(pal().accent),
                        )
                        .selectable(false),
                    );
                    ui.add_space(24.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text(t("search.hint"))
                            .desired_width(360.0)
                            .margin(egui::vec2(10.0, 6.0)),
                    );
                    if resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && !self.search.trim().is_empty()
                    {
                        self.browse.filter.query = self.search.clone();
                        self.browse.dirty = true;
                        self.go(Page::Search);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        window_frame::controls(ui, pal().text);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let label = format!("👤 {}", self.user.username);
                        dex_menu(ui, DexButton::outline(label).small(), |ui| {
                            ui.label(
                                RichText::new(if self.user.is_admin {
                                    t("user.admin")
                                } else {
                                    t("user.reader")
                                })
                                .color(pal().muted),
                            );
                            if ui.button(t("user.switch")).clicked() {
                                self.switch_user =
                                    Some((String::new(), String::new(), String::new()));
                                ui.close();
                            }
                        });
                        if ui
                            .add(DexButton::outline(format!("❓ {}", t("nav.help"))).small())
                            .clicked()
                        {
                            self.open_help("overview");
                        }
                        let snap = self.core.jobs.snapshot();
                        let busy = snap.running.len() + snap.queued.len();
                        let txt = if busy > 0 {
                            format!("⟳ {busy} {}", t("jobs.active"))
                        } else {
                            format!("✔ {}", t("jobs.idle"))
                        };
                        if ui
                            .add(
                                DexButton::new(
                                    if busy > 0 {
                                        Variant::Secondary
                                    } else {
                                        Variant::Outline
                                    },
                                    txt,
                                )
                                .small(),
                            )
                            .clicked()
                        {
                            self.go(Page::Jobs);
                        }
                        if self.reader.is_some() && self.reader_in_window(ctx) {
                            let title = self
                                .reader
                                .as_ref()
                                .map(|r| r.book.display_title())
                                .unwrap_or_default();
                            let b = DexButton::outline(format!("📖 {title}")).small();
                            if ui.add(b).on_hover_text(t("reader.show_window")).clicked() {
                                ctx.send_viewport_cmd_to(
                                    reader_viewport(),
                                    egui::ViewportCommand::Focus,
                                );
                            }
                        }
                        if let Some(v) = self.core.update_available.lock().unwrap().clone() {
                            ui.label(
                                RichText::new(format!("⬆ {} {v}", t("update.available")))
                                    .color(pal().good),
                            );
                        }
                    });
                });
            });
    }

    fn nav(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("nav")
            .exact_size(212.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(pal().chrome)
                    .inner_margin(egui::Margin::symmetric(10, 12))
                    .stroke(egui::Stroke::new(pal().border, pal().line)),
            )
            .show(root, |ui| {
                // The ComiDex ink sidebar: inverse text, the active item in highlight yellow.
                ui.visuals_mut().override_text_color = Some(pal().on_chrome);
                ui.visuals_mut().widgets.hovered.weak_bg_fill =
                    pal().on_chrome.gamma_multiply(0.12);
                let item = |ui: &mut egui::Ui, icon: &str, label: &str, active: bool| -> bool {
                    let text =
                        RichText::new(format!("{icon}   {label}"))
                            .size(14.5)
                            .color(if active {
                                pal().on_highlight
                            } else {
                                pal().on_chrome
                            });
                    let b = egui::Button::new(text)
                        .fill(if active {
                            pal().highlight
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(egui::Stroke::NONE)
                        .min_size(egui::vec2(190.0, 34.0));
                    ui.add(b).clicked()
                };
                let p = self.page.clone();
                ui.label(
                    RichText::new(t("nav.section.read"))
                        .size(11.5)
                        .color(pal().muted),
                );
                if item(ui, "🏠", t("nav.home"), p == Page::Home) {
                    self.go(Page::Home);
                }
                if item(
                    ui,
                    "📚",
                    t("nav.browse"),
                    p == Page::Browse && self.browse.filter.library_id.is_none(),
                ) {
                    self.browse.filter.library_id = None;
                    self.browse.dirty = true;
                    self.go(Page::Browse);
                }
                let libs: Vec<_> = crate::repo::libraries(&self.core.db)
                    .into_iter()
                    .filter(|l| self.access.can_see_library(l.id))
                    .collect();
                for lib in libs {
                    let active = p == Page::Browse && self.browse.filter.library_id == Some(lib.id);
                    if item(ui, "   ›", &lib.name, active) {
                        self.browse.filter.library_id = Some(lib.id);
                        self.browse.page = 0;
                        self.browse.dirty = true;
                        self.go(Page::Browse);
                    }
                }
                if item(ui, "⭐", t("nav.collections"), p == Page::Collections) {
                    self.go(Page::Collections);
                }
                if item(ui, "📑", t("nav.readlists"), p == Page::ReadLists) {
                    self.go(Page::ReadLists);
                }
                if self.is_admin() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(t("nav.section.get"))
                            .size(11.5)
                            .color(pal().muted),
                    );
                    if item(ui, "📡", t("nav.downloader"), p == Page::Downloader) {
                        self.go(Page::Downloader);
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(t("nav.section.manage"))
                            .size(11.5)
                            .color(pal().muted),
                    );
                    if item(ui, "⚙", t("nav.settings"), p == Page::Settings) {
                        self.go(Page::Settings);
                    }
                    if item(ui, "🛠", t("nav.maintenance"), p == Page::Maintenance) {
                        self.go(Page::Maintenance);
                    }
                }
                if item(ui, "⏱", t("nav.jobs"), p == Page::Jobs) {
                    self.go(Page::Jobs);
                }
                if item(ui, "❓", t("nav.help"), matches!(p, Page::Help(_))) {
                    self.open_help("overview");
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let server_url = self.core.server_url.lock().unwrap().clone();
                    match server_url {
                        Some(url) => {
                            ui.label(
                                RichText::new(&self.server_status)
                                    .size(11.5)
                                    .color(pal().muted),
                            )
                            .on_hover_text(url);
                            if ui
                                .add(
                                    DexButton::outline(format!("🌐 {}", t("nav.open_web")))
                                        .small()
                                        .min_width(186.0),
                                )
                                .clicked()
                            {
                                self.open_web("#/");
                            }
                        }
                        None => {
                            ui.label(
                                RichText::new(&self.server_status)
                                    .size(11.0)
                                    .color(pal().muted),
                            );
                        }
                    }
                    let s = crate::repo::stats(&self.core.db);
                    ui.label(
                        RichText::new(format!(
                            "{} {} · {} {}",
                            s.series,
                            t("stats.series"),
                            s.books,
                            t("stats.books")
                        ))
                        .size(11.5)
                        .color(pal().muted),
                    );
                });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts
            .retain(|t| t.1.elapsed().as_secs() < if t.2 { 9 } else { 5 });
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (msg, _, err) in self.toasts.iter().rev().take(4) {
                    egui::Frame::NONE
                        .fill(if *err {
                            pal().err_container
                        } else {
                            pal().ok_container
                        })
                        .stroke(egui::Stroke::new(pal().border_thin, pal().line))
                        .corner_radius(pal().radius_sm)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(420.0);
                            ui.label(RichText::new(msg).color(pal().text));
                        });
                    ui.add_space(6.0);
                }
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    fn modals(&mut self, ctx: &egui::Context) {
        if let Some(c) = &self.confirm {
            let mut decided = None;
            let resp = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.heading(&c.title);
                ui.add_space(6.0);
                ui.label(&c.body);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, &c.button).clicked() {
                        decided = Some(true);
                    }
                    if dex_button(ui, t("action.cancel")).clicked() {
                        decided = Some(false);
                    }
                });
            });
            if resp.should_close() && decided.is_none() {
                decided = Some(false);
            }
            if let Some(yes) = decided {
                let c = self.confirm.take().unwrap();
                if yes {
                    self.run_confirm(ctx, c.action);
                }
            }
        }
        if self.switch_user.is_some() {
            let mut close = false;
            let mut chosen = None;
            let (user, pass, err) = self.switch_user.as_mut().unwrap();
            let resp = egui::Modal::new(egui::Id::unique("switch")).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.heading(t("user.switch"));
                ui.add_space(6.0);
                ui.add(egui::TextEdit::singleline(user).hint_text(t("user.username")));
                let pw = ui.add(
                    egui::TextEdit::singleline(pass)
                        .password(true)
                        .hint_text(t("user.password")),
                );
                if !err.is_empty() {
                    ui.label(RichText::new(err.as_str()).color(pal().bad));
                }
                ui.horizontal(|ui| {
                    if primary_button(ui, t("user.signin")).clicked()
                        || (pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        match crate::auth::login(&self.core.db, user, pass) {
                            Some(u) => chosen = Some(u),
                            None => *err = t("user.wrong").to_string(),
                        }
                    }
                    if dex_button(ui, t("action.cancel")).clicked() {
                        close = true;
                    }
                });
            });
            if resp.should_close() {
                close = true;
            }
            if let Some(u) = chosen {
                self.switch_user = None;
                let name = u.username.clone();
                self.set_user(u);
                self.toast(format!("Signed in as {name}"));
            } else if close {
                self.switch_user = None;
            }
        }
    }

    /// Start hidden (`--tray`), and turn closing the window into hiding it when "close to the tray" is on.
    fn tray_step(&mut self, ctx: &egui::Context) {
        if self.start_hidden {
            // eframe shows the window after painting the first frame, so hide it on the second.
            if self.frames >= 2 {
                self.start_hidden = false;
                tray::hide();
            } else {
                ctx.request_repaint();
            }
        }
        let close = ctx.input(|i| i.viewport().close_requested());
        if close && self._tray.is_some() && self.core.settings().close_to_tray && !tray::quitting()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.reader.is_some() && self.reader_in_window(ctx) {
                // The reader window would otherwise stay on screen by itself.
                self.reader = None;
                self.remember_reader_size();
            }
            tray::hide();
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some((path, state)) = self.screenshot.clone() else {
            return;
        };
        ctx.request_repaint();
        if state == 0 && self.frames >= 120 {
            let slot = self.screenshot_image.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(img);
                }),
            ));
            self.screenshot = Some((path, 1));
            return;
        }
        if state == 1 {
            let shot = self
                .screenshot_image
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(img) = shot {
                let [w, h] = img.resolution();
                let mut buf = image::RgbaImage::new(w as u32, h as u32);
                for (i, px) in img.pixels().iter().enumerate() {
                    buf.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba(px.to_array()));
                }
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match buf.save(&path) {
                    Ok(_) => {
                        log::info!(target: "comicscache::ui", "Saved screenshot to {}", path.display())
                    }
                    Err(e) => eprintln!("Couldn't save the screenshot: {e}"),
                }
                self.screenshot = Some((path, 2));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.remember_reader_size();
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        self.frames += 1;
        self.tray_step(ctx);
        self.thumbs.begin_frame(ctx);
        let v = crate::db::data_version();
        let changed = v != self.seen_version;
        if changed {
            self.seen_version = v;
            self.home.dirty = true;
            self.browse.dirty = true;
            self.series.dirty = true;
            self.lists.dirty = true;
            self.dl.dirty = true;
        }
        if self.core.jobs.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }

        if let Page::Reader(_) = self.page {
            if self.reader.is_some() {
                reader::show(self, root);
                self.toasts(ctx);
                self.modals(ctx);
                window_frame::edge_resize(ctx);
                self.screenshot_step(ctx);
                return;
            }
            self.page = Page::Home;
        }
        self.top_bar(root);
        self.nav(root);
        if self.core.settings().maintenance_mode {
            egui::Panel::top("maint")
                .frame(egui::Frame::NONE.fill(pal().highlight).inner_margin(8))
                .show(root, |ui| {
                    ui.label(RichText::new(t("maintenance.banner")).color(pal().text));
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal().bg)
                    .inner_margin(egui::Margin::symmetric(22, 16)),
            )
            .show(root, |ui| match self.page.clone() {
                Page::Home => home::show(self, ui),
                Page::Browse | Page::Search => browse::show(self, ui),
                Page::Series(id) => series::show_series(self, ui, id),
                Page::Book(id) => series::show_book(self, ui, id),
                Page::Collections => lists::show_collections(self, ui),
                Page::ReadLists => lists::show_readlists(self, ui),
                Page::Downloader => downloader::show(self, ui),
                Page::Jobs => admin::show_jobs(self, ui),
                Page::Settings => settings::show(self, ui),
                Page::Maintenance => admin::show_maintenance(self, ui),
                Page::Help(id) => help::show(self, ui, &id),
                Page::Reader(_) => {}
            });
        if self.reader.is_some() && self.reader_in_window(ctx) {
            self.reader_window(ctx);
        }
        if self.reader.is_none() && self.reader_win.open_with.take().is_some() {
            // The reader window closed (by any route): keep its size for next time.
            self.remember_reader_size();
        }
        self.toasts(ctx);
        self.modals(ctx);
        window_frame::edge_resize(ctx);
        self.screenshot_step(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::WindowSize;

    #[test]
    fn reader_window_size_round_trips() {
        let s = WindowSize {
            width: 1200.0,
            height: 900.0,
            maximized: false,
        };
        assert_eq!(s.to_setting(), "1200x900");
        assert_eq!(WindowSize::parse(&s.to_setting()), Some(s));
        let m = WindowSize {
            width: 1920.0,
            height: 1040.0,
            maximized: true,
        };
        assert_eq!(m.to_setting(), "1920x1040,max");
        assert_eq!(WindowSize::parse(&m.to_setting()), Some(m));
        assert_eq!(
            WindowSize::parse(" 1000 x 800 "),
            Some(WindowSize {
                width: 1000.0,
                height: 800.0,
                maximized: false
            })
        );
    }

    #[test]
    fn bad_reader_window_sizes_are_ignored() {
        for bad in [
            "",
            "1000",
            "x800",
            "abcxdef",
            "100x100",
            "1000x800,full",
            "NaNx800",
            "1000x99999",
            "-5x800",
        ] {
            assert_eq!(WindowSize::parse(bad), None, "{bad}");
        }
        assert!(WindowSize::parse(&WindowSize::DEFAULT.to_setting()).is_some());
    }
}
