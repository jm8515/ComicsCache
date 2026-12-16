//! Settings: libraries, users, server and sign-in, metadata, downloader, indexers, download clients,
//! post-processing, notifications, safety and interface.

use super::widgets::*;
use super::{App, Confirm, ConfirmAction};
use crate::ctx::CoreRef;
use crate::downloader::{clients, indexers};
use crate::groups::{self, Owner, Rule, RuleEffect, RuleField};
use crate::i18n::t;
use crate::models::*;
use crate::settings::{AppSettings, DuplicateRule};
use egui::RichText;

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    #[default]
    Libraries,
    Users,
    Groups,
    Server,
    Metadata,
    Downloader,
    Indexers,
    Clients,
    PostProcessing,
    Notifications,
    Safety,
    Interface,
}

pub struct State {
    pub tab: Tab,
    draft: AppSettings,
    lib_edit: Option<Library>,
    user_edit: Option<User>,
    new_user: (String, String, bool),
    new_password: String,
    new_key_name: String,
    shown_key: Option<String>,
    ix_edit: Option<indexers::Indexer>,
    cl_edit: Option<clients::Client>,
    n_edit: Option<crate::notify::Notifier>,
    test: Option<Pending<String>>,
    group_edit: Option<groups::Group>,
    new_group: (String, String),
    rule: RuleDraft,
    /// Values offered when adding a rule, read once per editor so a big library isn't queried every frame.
    rule_choices: Option<groups::Choices>,
    /// (user id, series, books) the user being edited can see, worked out after each change.
    visible: Option<(i64, i64, i64)>,
}

/// The "add a rule" row while it is being filled in.
struct RuleDraft {
    effect: RuleEffect,
    field: RuleField,
    value: String,
    /// The series or book that was picked, by name.
    picked: String,
    query: String,
    hits_for: String,
    hits: Vec<(i64, String)>,
}

impl Default for RuleDraft {
    fn default() -> Self {
        RuleDraft {
            effect: RuleEffect::Hide,
            field: RuleField::Series,
            value: String::new(),
            picked: String::new(),
            query: String::new(),
            hits_for: String::new(),
            hits: Vec::new(),
        }
    }
}

impl State {
    /// Opens a group's editor (the `--page group-form:<id>` option, for pictures of it).
    pub fn open_group(&mut self, core: &CoreRef, id: i64) {
        self.tab = Tab::Groups;
        self.group_edit = groups::get_group(&core.db, id);
        self.reset_rule_editor();
    }

    /// Opens a user's editor (the `--page user-form:<id>` option).
    pub fn open_user(&mut self, core: &CoreRef, id: i64) {
        self.tab = Tab::Users;
        self.user_edit = crate::auth::get_user(&core.db, id);
        self.reset_rule_editor();
    }

    fn reset_rule_editor(&mut self) {
        self.rule = RuleDraft::default();
        self.rule_choices = None;
        self.visible = None;
    }

    /// Opens the download-client form filled with typical example values (used for the guide's pictures).
    pub fn open_client_example(&mut self, kind: &str) {
        let (url, user, cat, dir) = match kind {
            "sabnzbd" => ("http://localhost:8080", "", "comics", ""),
            "nzbget" => ("http://localhost:6789", "nzbget", "comics", ""),
            "qbittorrent" => ("http://localhost:8080", "admin", "comics", ""),
            "transmission" => ("http://localhost:9091", "transmission", "", ""),
            "deluge" => ("http://localhost:8112", "", "", ""),
            "rtorrent" => ("http://localhost/RPC2", "rtorrent", "", ""),
            "jdownloader" => ("http://localhost:3128", "", "", ""),
            "jdownloader_folder" => (
                "",
                "",
                "",
                "C:\\Users\\you\\AppData\\Local\\JDownloader 2\\folderwatch",
            ),
            _ => ("", "", "", "C:\\Downloads\\watch"),
        };
        let name = clients::KINDS
            .iter()
            .find(|k| k.0 == kind)
            .map(|k| k.1)
            .unwrap_or(kind);
        self.tab = Tab::Clients;
        self.cl_edit = Some(clients::Client {
            name: name.to_string(),
            kind: kind.to_string(),
            url: url.into(),
            username: user.into(),
            password: if user.is_empty() && kind != "deluge" {
                String::new()
            } else {
                "password".into()
            },
            api_key: if kind == "sabnzbd" {
                "0123456789abcdef0123456789abcdef".into()
            } else {
                String::new()
            },
            category: cat.into(),
            directory: dir.into(),
            enabled: true,
            ..Default::default()
        });
    }

    pub fn open_indexer_example(&mut self) {
        self.tab = Tab::Indexers;
        self.ix_edit = Some(indexers::Indexer {
            name: "My indexer".into(),
            kind: "newznab".into(),
            url: "https://indexer.example".into(),
            api_key: "0123456789abcdef".into(),
            categories: "7030".into(),
            enabled: true,
            ..Default::default()
        });
    }

    pub fn new(core: &CoreRef) -> State {
        State {
            tab: Tab::Libraries,
            draft: core.settings(),
            lib_edit: None,
            user_edit: None,
            new_user: (String::new(), String::new(), false),
            new_password: String::new(),
            new_key_name: String::new(),
            shown_key: None,
            ix_edit: None,
            cl_edit: None,
            n_edit: None,
            test: None,
            group_edit: None,
            new_group: (String::new(), String::new()),
            rule: RuleDraft::default(),
            rule_choices: None,
            visible: None,
        }
    }
}

fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(label);
    add(ui);
    ui.end_row();
}

fn text(ui: &mut egui::Ui, label: &str, v: &mut String) {
    row(ui, label, |ui| {
        ui.add(egui::TextEdit::singleline(v).desired_width(380.0));
    });
}

fn secret(ui: &mut egui::Ui, label: &str, v: &mut String) {
    row(ui, label, |ui| {
        secret_field(ui, label, v, 380.0);
    });
}

/// A masked text field with an eye button inside its right end that shows or hides what was typed.
/// Whether it is revealed lives in egui's memory for this field only, so every field starts hidden.
pub(crate) fn secret_field(
    ui: &mut egui::Ui,
    id_source: &str,
    v: &mut String,
    width: f32,
) -> egui::Response {
    let id = ui.scope_id().with(("secret_reveal", id_source));
    let mut shown = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    const EYE: f32 = 26.0;
    let edit = ui.add(
        egui::TextEdit::singleline(v)
            .id_salt(("secret_text", id_source))
            .password(!shown)
            .desired_width(width - EYE)
            .align(egui::Align2::LEFT_CENTER)
            .margin(egui::Margin {
                left: 4,
                right: EYE as i8 + 2,
                top: 2,
                bottom: 2,
            }),
    );
    let eye_rect = egui::Rect::from_min_max(
        egui::pos2(edit.rect.right() - EYE, edit.rect.top()),
        edit.rect.right_bottom(),
    )
    .shrink(2.0);
    let eye = ui.put(
        eye_rect,
        egui::Button::new(RichText::new("👁").size(16.0).color(if shown {
            pal().accent
        } else {
            pal().muted
        }))
        .frame(false),
    );
    let eye = eye.on_hover_text(t(if shown {
        "set.hide_secret"
    } else {
        "set.show_secret"
    }));
    if eye.clicked() {
        shown = !shown;
        ui.data_mut(|d| d.insert_temp(id, shown));
    }
    edit
}

fn folder(ui: &mut egui::Ui, label: &str, v: &mut String) {
    row(ui, label, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(v).desired_width(330.0));
            if dex_button(ui, "📁").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    *v = p.to_string_lossy().to_string();
                }
            }
        });
    });
}

fn num<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) {
    row(ui, label, |ui| {
        ui.add(egui::DragValue::new(v).range(range).suffix(suffix));
    });
}

fn check(ui: &mut egui::Ui, label: &str, v: &mut bool, help: &str) {
    row(ui, label, |ui| {
        ui.checkbox(v, RichText::new(help).color(pal().muted));
    });
}

fn form(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([18.0, 9.0])
        .min_col_width(200.0)
        .show(ui, add);
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if !app.is_admin() {
        muted(ui, t("admin.only"));
        return;
    }
    if let Some(r) = app.settings_ui.test.as_ref().and_then(|p| p.take()) {
        app.settings_ui.test = None;
        app.report(r);
    }
    section_title(ui, t("nav.settings"));
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (Tab::Libraries, t("set.libraries")),
            (Tab::Users, t("set.users")),
            (Tab::Groups, t("set.groups")),
            (Tab::Server, t("set.server")),
            (Tab::Metadata, t("set.metadata")),
            (Tab::Downloader, t("set.downloader")),
            (Tab::Indexers, t("set.indexers")),
            (Tab::Clients, t("set.clients")),
            (Tab::PostProcessing, t("set.pp")),
            (Tab::Notifications, t("set.notifications")),
            (Tab::Safety, t("set.safety")),
            (Tab::Interface, t("set.interface")),
        ] {
            if chip(ui, label, app.settings_ui.tab == tab).clicked() {
                app.settings_ui.tab = tab;
                app.settings_ui.draft = app.core.settings();
            }
        }
    });
    ui.add_space(10.0);
    egui::ScrollArea::vertical().id_salt(("settings", app.settings_ui.tab as u8)).auto_shrink([false, false]).show(ui, |ui| match app.settings_ui.tab {
        Tab::Libraries => libraries(app, ui),
        Tab::Users => users(app, ui),
        Tab::Groups => groups_tab(app, ui),
        Tab::Server => {
            let d = &mut app.settings_ui.draft;
            form(ui, "server", |ui| {
                check(ui, t("set.server_on"), &mut d.server_enabled, t("set.server_on_help"));
                text(ui, t("set.bind"), &mut d.server_bind);
                num(ui, t("set.port"), &mut d.server_port, 1..=65535, "");
                text(ui, t("set.public_url"), &mut d.public_url);
                num(ui, t("set.session_days"), &mut d.session_days, 1..=365, " days");
                num(ui, t("set.remember_days"), &mut d.remember_me_days, 1..=3650, " days");
                check(ui, t("set.oidc"), &mut d.oidc_enabled, t("set.oidc_help"));
                text(ui, t("set.oidc_issuer"), &mut d.oidc_issuer);
                text(ui, t("set.oidc_client"), &mut d.oidc_client_id);
                secret(ui, t("set.oidc_secret"), &mut d.oidc_client_secret);
                check(ui, t("set.oidc_create"), &mut d.oidc_auto_create_users, t("set.oidc_create_help"));
            });
            muted(ui, t("set.server_note"));
            muted(ui, format!("OPDS: /opds/v1.2/catalog · /opds/v2/catalog   ·   API: /api/docs   ·   KOReader: /koreader/<API key>   ·   SSO callback: /auth/oidc/callback"));
            save_button(app, ui);
        }
        Tab::Metadata => {
            super::help::help_link(app, ui, "comicvine", t("help.cv_guide"));
            let d = &mut app.settings_ui.draft;
            form(ui, "meta", |ui| {
                secret(ui, t("set.cv_key"), &mut d.comicvine_api_key);
                num(ui, t("set.cv_interval"), &mut d.comicvine_min_interval_ms, 1000..=10000, " ms");
                num(ui, t("set.cache_hours"), &mut d.metadata_cache_hours, 0..=720, " h");
                check(ui, t("set.gcd"), &mut d.gcd_enabled, t("set.gcd_help"));
                num(ui, t("set.thumb_size"), &mut d.thumbnail_size, 120..=600, " px");
            });
            muted(ui, t("set.cv_note"));
            save_button(app, ui);
        }
        Tab::Downloader => {
            ui.horizontal(|ui| {
                super::help::help_link(app, ui, "downloading", t("help.dl_guide"));
                super::help::help_link(app, ui, "watch-folder", t("help.watch_guide"));
            });
            let libs = crate::repo::libraries(&app.core.db);
            let d = &mut app.settings_ui.draft;
            form(ui, "dl", |ui| {
                check(ui, t("set.dl_on"), &mut d.downloader_enabled, t("set.dl_on_help"));
                row(ui, t("set.dest_lib"), |ui| {
                    let name = d.destination_library_id.and_then(|id| libs.iter().find(|l| l.id == id)).map(|l| l.name.clone()).unwrap_or_else(|| t("set.first_lib").into());
                    egui::ComboBox::from_id_salt("destlib").selected_text(name).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.destination_library_id, None, t("set.first_lib"));
                        for l in &libs {
                            ui.selectable_value(&mut d.destination_library_id, Some(l.id), &l.name);
                        }
                    });
                });
                num(ui, t("set.search_every"), &mut d.search_interval_minutes, 60..=10080, " min");
                check(ui, t("set.rss"), &mut d.rss_enabled, t("set.rss_help"));
                num(ui, t("set.rss_every"), &mut d.rss_interval_minutes, 10..=1440, " min");
                num(ui, t("set.poll"), &mut d.download_poll_seconds, 15..=3600, " s");
                num(ui, t("set.watch_refresh"), &mut d.watchlist_refresh_hours, 1..=168, " h");
                check(ui, t("set.auto_want"), &mut d.auto_want_new_issues, t("set.auto_want_help"));
                check(ui, t("set.retry"), &mut d.retry_failed_downloads, t("set.retry_help"));
                num(ui, t("set.min_size"), &mut d.min_release_size_mb, 0..=10000, " MB");
                num(ui, t("set.max_size"), &mut d.max_release_size_mb, 0..=100000, " MB");
                check(ui, t("set.prefer_torrent"), &mut d.prefer_torrent, t("set.prefer_torrent_help"));
                text(ui, t("set.ddl_hosts"), &mut d.ddl_host_order);
                row(ui, "", |ui| {
                    ui.label(RichText::new(t("set.ddl_hosts_help")).color(pal().muted));
                });
                check(ui, t("set.torrent_on"), &mut d.torrent_enabled, t("set.torrent_on_help"));
                check(ui, t("set.torrent_first"), &mut d.torrent_builtin_first, t("set.torrent_first_help"));
                folder(ui, t("set.torrent_dir"), &mut d.torrent_download_dir);
                row(ui, "", |ui| {
                    ui.label(RichText::new(t("set.torrent_dir_help")).color(pal().muted));
                });
                num(ui, t("set.torrent_port"), &mut d.torrent_port, 1024..=65535, "");
                check(ui, t("set.torrent_upnp"), &mut d.torrent_upnp, t("set.torrent_upnp_help"));
                num(ui, t("set.torrent_seed"), &mut d.torrent_seed_percent, 0..=1000, " %");
                num(ui, t("set.torrent_down"), &mut d.torrent_max_down_kbps, 0..=1_000_000, " KB/s");
                num(ui, t("set.torrent_up"), &mut d.torrent_max_up_kbps, 0..=1_000_000, " KB/s");
                check(ui, t("set.watch_folder_on"), &mut d.watch_folder_enabled, t("set.watch_folder_help"));
                folder(ui, t("set.watch_folder"), &mut d.watch_folder);
                num(ui, t("set.watch_every"), &mut d.watch_folder_interval_seconds, 30..=86400, " s");
            });
            save_button(app, ui);
        }
        Tab::Indexers => indexers_tab(app, ui),
        Tab::Clients => clients_tab(app, ui),
        Tab::PostProcessing => {
            let d = &mut app.settings_ui.draft;
            form(ui, "pp", |ui| {
                check(ui, t("set.rename_files"), &mut d.pp_rename_files, "");
                text(ui, t("set.file_format"), &mut d.file_format);
                check(ui, t("set.rename_folders"), &mut d.pp_rename_folders, "");
                text(ui, t("set.folder_format"), &mut d.folder_format);
                text(ui, t("set.tpb_format"), &mut d.tpb_folder_format);
                num(ui, t("set.zero_pad"), &mut d.issue_zero_pad, 0..=5, "");
                check(ui, t("set.pp_tag"), &mut d.pp_meta_tag, t("set.pp_tag_help"));
                check(ui, t("set.pp_convert"), &mut d.pp_convert_cbr, "");
                check(ui, t("set.pp_json"), &mut d.pp_write_series_json, "");
                check(ui, t("set.annuals"), &mut d.annuals_in_series_folder, t("set.annuals_help"));
                row(ui, t("set.dupes"), |ui| {
                    egui::ComboBox::from_id_salt("dupes").selected_text(format!("{:?}", d.duplicate_rule)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.duplicate_rule, DuplicateRule::PreferCbz, "Prefer CBZ, then larger");
                        ui.selectable_value(&mut d.duplicate_rule, DuplicateRule::PreferLarger, "Prefer larger file");
                        ui.selectable_value(&mut d.duplicate_rule, DuplicateRule::KeepExisting, "Always keep what I have");
                        ui.selectable_value(&mut d.duplicate_rule, DuplicateRule::KeepNew, "Always take the new copy");
                    });
                });
                folder(ui, t("set.arc_root"), &mut d.arc_folder_root);
                text(ui, t("set.arc_format"), &mut d.arc_folder_format);
            });
            let example = crate::naming::apply_template(&d.file_format, &crate::naming::TokenValues { series: "Saga", issue: "7", year: Some(2012), volume: Some(1), publisher: "Image", title: "Chapter Seven", month: "11", kind: "", arc: "", zero_pad: d.issue_zero_pad });
            let fexample = crate::naming::apply_template(&d.folder_format, &crate::naming::TokenValues { series: "Saga", issue: "", year: Some(2012), volume: Some(1), publisher: "Image", title: "", month: "", kind: "", arc: "", zero_pad: 0 });
            ui.label(RichText::new(format!("{}: {fexample}/{example}.cbz", t("set.example"))).color(pal().accent));
            muted(ui, t("set.tokens"));
            save_button(app, ui);
        }
        Tab::Notifications => notifications_tab(app, ui),
        Tab::Safety => {
            let d = &mut app.settings_ui.draft;
            form(ui, "safety", |ui| {
                check(ui, t("set.allow_changes"), &mut d.allow_file_changes, t("set.allow_changes_help"));
                check(ui, t("set.use_trash"), &mut d.use_trash, t("set.use_trash_help"));
            });
            save_button(app, ui);
        }
        Tab::Interface => {
            let langs = crate::i18n::available(&app.core.data_dir);
            let d = &mut app.settings_ui.draft;
            form(ui, "ui", |ui| {
                row(ui, t("set.language"), |ui| {
                    egui::ComboBox::from_id_salt("lang").selected_text(d.language.clone()).show_ui(ui, |ui| {
                        for l in &langs {
                            ui.selectable_value(&mut d.language, l.clone(), l);
                        }
                    });
                });
                row(ui, "Theme", |ui| {
                    let name = crate::design::THEMES.iter().find(|x| x.0 == d.ui_theme).map(|x| x.1).unwrap_or("Light");
                    egui::ComboBox::from_id_salt("theme").selected_text(name).show_ui(ui, |ui| {
                        for (id, name, _) in crate::design::THEMES {
                            if ui.selectable_value(&mut d.ui_theme, id.to_string(), name).clicked() {
                                apply_theme(ui.ctx(), id);
                            }
                        }
                    });
                });
                check(ui, t("set.update_check"), &mut d.update_check, "");
                text(ui, t("set.update_url"), &mut d.update_url);
                if crate::autostart::SUPPORTED {
                    check(ui, t("set.start_at_login"), &mut d.start_at_login, t("set.start_at_login_help"));
                }
                if super::tray::AVAILABLE {
                    let on = d.start_at_login;
                    row(ui, t("set.start_in_tray"), |ui| {
                        ui.add_enabled(on, egui::Checkbox::new(&mut d.start_in_tray, RichText::new(t("set.start_in_tray_help")).color(pal().muted)));
                    });
                    check(ui, t("set.close_to_tray"), &mut d.close_to_tray, t("set.close_to_tray_help"));
                }
                check(ui, t("set.system_title_bar"), &mut d.system_title_bar, t("set.system_title_bar_help"));
            });
            muted(ui, format!("{} {}", t("set.translations"), app.core.data_dir.join("i18n").display()));
            if save_button(app, ui) {
                crate::i18n::set_language(&app.core.data_dir, &app.core.settings().language);
                if let Err(e) = crate::sync_autostart(&app.core) {
                    app.report(Err::<String, String>(e));
                }
            }
        }
    });
}

fn save_button(app: &mut App, ui: &mut egui::Ui) -> bool {
    ui.add_space(10.0);
    let mut saved = false;
    ui.horizontal(|ui| {
        if primary_button(ui, t("action.save")).clicked() {
            let r = app
                .core
                .save_settings(app.settings_ui.draft.clone())
                .map(|_| t("set.saved"));
            saved = r.is_ok();
            app.report(r);
        }
        if dex_button(ui, t("set.revert")).clicked() {
            app.settings_ui.draft = app.core.settings();
        }
    });
    saved
}

fn library_form(ui: &mut egui::Ui, l: &mut Library) {
    let s = &mut l.settings;
    form(ui, "libform", |ui| {
        text(ui, t("field.name"), &mut l.name);
        folder(ui, t("set.lib_folder"), &mut l.root_path);
        check(ui, t("set.scan_startup"), &mut s.scan_on_startup, "");
        num(
            ui,
            t("set.scan_every"),
            &mut s.scan_interval_minutes,
            0..=10080,
            " min (0 = off)",
        );
        let mut ex = s.exclude_patterns.join(", ");
        text(ui, t("set.exclude"), &mut ex);
        s.exclude_patterns = split_list(&ex);
        let mut ft = s.file_types.join(", ");
        text(ui, t("set.file_types"), &mut ft);
        s.file_types = split_list(&ft)
            .into_iter()
            .map(|x| x.trim_start_matches('.').to_lowercase())
            .collect();
        text(ui, t("set.oneshots"), &mut s.oneshots_folder);
        check(
            ui,
            t("set.force_mtime"),
            &mut s.force_directory_mtime,
            t("set.force_mtime_help"),
        );
        check(ui, t("set.import_ci"), &mut s.import_comicinfo, "");
        check(ui, t("set.import_epub"), &mut s.import_epub_metadata, "");
        check(
            ui,
            t("set.import_art"),
            &mut s.import_local_artwork,
            t("set.import_art_help"),
        );
        check(ui, t("set.import_json"), &mut s.import_series_json, "");
        check(
            ui,
            t("set.write_json"),
            &mut s.write_series_json,
            t("set.needs_changes"),
        );
        check(
            ui,
            t("set.isbn"),
            &mut s.read_isbn_barcodes,
            t("set.isbn_help"),
        );
        check(ui, t("set.hash"), &mut s.hash_files, "");
        check(
            ui,
            t("set.empty_trash"),
            &mut s.empty_trash_after_scan,
            t("set.empty_trash_help"),
        );
        check(
            ui,
            t("set.auto_convert"),
            &mut s.convert_cbr_to_cbz,
            t("set.needs_changes"),
        );
        check(
            ui,
            t("set.fix_ext"),
            &mut s.fix_wrong_extensions,
            t("set.needs_changes"),
        );
    });
}

fn libraries(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    for l in crate::repo::libraries(&core.db) {
        frame_panel().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&l.name).strong().color(pal().text).size(16.0));
                    muted(ui, &l.root_path);
                    muted(
                        ui,
                        format!(
                            "{}: {}",
                            t("set.last_scan"),
                            l.last_scan.clone().unwrap_or_else(|| "—".into())
                        ),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(DexButton::outline(t("action.remove")).text_color(pal().bad))
                        .clicked()
                    {
                        app.confirm = Some(Confirm {
                            title: t("set.remove_lib").into(),
                            body: format!("{}\n{}", l.name, t("confirm.remove_lib")),
                            button: t("action.remove").into(),
                            action: ConfirmAction::DeleteLibrary(l.id),
                        });
                    }
                    if dex_button(ui, t("action.edit")).clicked() {
                        app.settings_ui.lib_edit = Some(l.clone());
                    }
                    if dex_button(ui, t("set.match_cv"))
                        .on_hover_text(t("set.match_cv_help"))
                        .clicked()
                    {
                        let id = crate::tasks::match_library(&core, l.id, true);
                        app.queued(id, "Matching to ComicVine");
                    }
                    if dex_button(ui, t("set.read_isbn")).clicked() {
                        let id = crate::tasks::isbn_scan(&core, l.id);
                        app.queued(id, "Reading ISBN barcodes");
                    }
                    if primary_button(ui, t("library.scan")).clicked() {
                        let id = crate::tasks::scan_library(&core, l.id);
                        app.queued(id, "Library scan");
                    }
                });
            });
        });
        ui.add_space(6.0);
    }
    ui.add_space(6.0);
    if app.settings_ui.lib_edit.is_none()
        && primary_button(ui, &format!("➕ {}", t("set.add_lib"))).clicked()
    {
        app.settings_ui.lib_edit = Some(Library {
            id: 0,
            name: String::new(),
            root_path: String::new(),
            settings: LibrarySettings::default(),
            last_scan: None,
        });
    }
    if let Some(mut l) = app.settings_ui.lib_edit.take() {
        frame_panel().show(ui, |ui| {
            ui.label(
                RichText::new(if l.id == 0 {
                    t("set.add_lib")
                } else {
                    t("action.edit")
                })
                .strong()
                .color(pal().text),
            );
            library_form(ui, &mut l);
            ui.horizontal(|ui| {
                let mut keep = true;
                if primary_button(ui, t("action.save")).clicked() {
                    let r = if l.id == 0 {
                        crate::repo::create_library(&core.db, &l.name, &l.root_path, &l.settings)
                            .map(|id| {
                                crate::tasks::scan_library(&core, id);
                                "Library added; scanning now".to_string()
                            })
                    } else {
                        crate::repo::update_library(&core.db, &l)
                            .map(|_| "Saved".to_string())
                            .map_err(|e| e.to_string())
                    };
                    keep = r.is_err();
                    app.report(r);
                }
                if dex_button(ui, t("action.cancel")).clicked() {
                    keep = false;
                }
                if keep {
                    app.settings_ui.lib_edit = Some(l.clone());
                }
            });
        });
    }
}

fn users(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    let libs = crate::repo::libraries(&core.db);
    let all_groups = groups::list_groups(&core.db);
    for u in crate::auth::list_users(&core.db) {
        frame_panel().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&u.username)
                        .strong()
                        .color(pal().text)
                        .size(16.0),
                );
                ui.label(
                    RichText::new(if u.is_admin {
                        t("user.admin")
                    } else {
                        t("user.reader")
                    })
                    .color(if u.is_admin {
                        pal().accent
                    } else {
                        pal().muted
                    }),
                );
                let mut limits = Vec::new();
                if !u.all_libraries {
                    limits.push(format!("{} {}", u.library_ids.len(), t("set.libs_allowed")));
                }
                if let Some(a) = u.age_rating_max {
                    limits.push(format!("≤ {a}+"));
                }
                if !u.labels_allow.is_empty() {
                    limits.push(format!("only: {}", u.labels_allow));
                }
                if !u.labels_exclude.is_empty() {
                    limits.push(format!("not: {}", u.labels_exclude));
                }
                let in_groups: Vec<&str> = all_groups
                    .iter()
                    .filter(|g| u.group_ids.contains(&g.id))
                    .map(|g| g.name.as_str())
                    .collect();
                if !in_groups.is_empty() {
                    limits.push(in_groups.join(", "));
                }
                if !u.is_admin && !u.rules.is_empty() {
                    limits.push(format!("{} {}", u.rules.len(), t("rule.count")));
                }
                muted(ui, limits.join(" · "));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if u.id != app.user.id
                        && ui
                            .add(DexButton::outline(t("action.delete")).text_color(pal().bad))
                            .clicked()
                    {
                        app.confirm = Some(Confirm {
                            title: t("set.delete_user").into(),
                            body: u.username.clone(),
                            button: t("action.delete").into(),
                            action: ConfirmAction::DeleteUser(u.id),
                        });
                    }
                    if dex_button(ui, t("action.edit")).clicked() {
                        app.settings_ui.user_edit = Some(u.clone());
                        app.settings_ui.shown_key = None;
                        app.settings_ui.reset_rule_editor();
                    }
                });
            });
        });
        ui.add_space(4.0);
    }
    if let Some(mut u) = app.settings_ui.user_edit.take() {
        let mut keep = true;
        frame_panel().show(ui, |ui| {
            ui.label(
                RichText::new(format!("{} {}", t("action.edit"), u.username))
                    .strong()
                    .color(pal().text),
            );
            form(ui, "useredit", |ui| {
                check(ui, t("user.admin"), &mut u.is_admin, t("set.admin_help"));
                text(ui, "E-mail", &mut u.email);
                check(ui, t("set.all_libs"), &mut u.all_libraries, "");
                if !u.all_libraries {
                    row(ui, t("set.libs_allowed"), |ui| {
                        ui.vertical(|ui| {
                            for l in &libs {
                                let mut on = u.library_ids.contains(&l.id);
                                if ui.checkbox(&mut on, &l.name).changed() {
                                    if on {
                                        u.library_ids.push(l.id);
                                    } else {
                                        u.library_ids.retain(|x| *x != l.id);
                                    }
                                }
                            }
                        });
                    });
                }
                row(ui, t("set.age_cap"), |ui| {
                    let ages = [
                        (None, "No limit"),
                        (Some(0), "Everyone"),
                        (Some(10), "10+"),
                        (Some(13), "Teen (13+)"),
                        (Some(15), "15+"),
                        (Some(17), "Mature (17+)"),
                    ];
                    egui::ComboBox::from_id_salt("agecap")
                        .selected_text(
                            ages.iter()
                                .find(|a| a.0 == u.age_rating_max)
                                .map(|a| a.1)
                                .unwrap_or("Custom"),
                        )
                        .show_ui(ui, |ui| {
                            for (v, l) in ages {
                                ui.selectable_value(&mut u.age_rating_max, v, l);
                            }
                        });
                });
                text(ui, t("set.labels_allow"), &mut u.labels_allow);
                text(ui, t("set.labels_exclude"), &mut u.labels_exclude);
                row(ui, t("set.groups"), |ui| {
                    ui.vertical(|ui| {
                        if all_groups.is_empty() {
                            muted(ui, t("group.none_yet"));
                        }
                        for g in &all_groups {
                            let mut on = u.group_ids.contains(&g.id);
                            if ui.checkbox(&mut on, &g.name).changed() {
                                if on {
                                    u.group_ids.push(g.id);
                                } else {
                                    u.group_ids.retain(|x| *x != g.id);
                                }
                            }
                        }
                    });
                });
                secret(ui, t("set.new_password"), &mut app.settings_ui.new_password);
            });
            ui.horizontal(|ui| {
                if primary_button(ui, t("action.save")).clicked() {
                    let mut r = crate::auth::update_user(&core.db, &u)
                        .and_then(|_| groups::set_user_groups(&core.db, u.id, &u.group_ids))
                        .map(|_| "Saved".to_string())
                        .map_err(|e| e.to_string());
                    app.settings_ui.visible = None;
                    if r.is_ok() && !app.settings_ui.new_password.is_empty() {
                        r = crate::auth::set_password(
                            &core.db,
                            u.id,
                            &app.settings_ui.new_password,
                        )
                        .map(|_| "Saved with the new password".into());
                        app.settings_ui.new_password.clear();
                    }
                    keep = r.is_err();
                    if u.id == app.user.id {
                        if let Some(me) = crate::auth::get_user(&core.db, u.id) {
                            app.access = crate::auth::Access::for_user(&me);
                            app.user = me;
                        }
                    }
                    app.report(r);
                }
                if dex_button(ui, t("action.close")).clicked() {
                    keep = false;
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new(t("rule.title")).strong().color(pal().text));
            if u.is_admin {
                muted(ui, t("rule.admin_exempt"));
            } else {
                if app.settings_ui.visible.map(|v| v.0) != Some(u.id) {
                    app.settings_ui.visible =
                        visible_counts(&core, u.id).map(|(s, b)| (u.id, s, b));
                }
                if let Some((_, s, b)) = app.settings_ui.visible {
                    muted(
                        ui,
                        t("rule.can_see")
                            .replace("{name}", &u.username)
                            .replace("{series}", &s.to_string())
                            .replace("{books}", &b.to_string()),
                    );
                }
            }
            let rules = core
                .db
                .with(|c| groups::effective_rules(c, u.id))
                .unwrap_or_default();
            if rule_editor(app, ui, Owner::User(u.id), &rules, &all_groups) {
                app.settings_ui.visible = None;
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t("set.api_keys")).strong().color(pal().text));
            for k in crate::auth::list_api_keys(&core.db, u.id) {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}  {}…  {}",
                        k.name,
                        k.prefix,
                        k.last_used
                            .clone()
                            .map(|l| format!("used {l}"))
                            .unwrap_or_else(|| "never used".into())
                    ));
                    if small_dex_button(ui, t("action.delete")).clicked() {
                        crate::auth::delete_api_key(&core.db, k.id);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.settings_ui.new_key_name)
                        .hint_text(t("set.key_name"))
                        .desired_width(200.0),
                );
                if dex_button(ui, t("set.new_key")).clicked() {
                    let name = if app.settings_ui.new_key_name.is_empty() {
                        "API key".to_string()
                    } else {
                        app.settings_ui.new_key_name.clone()
                    };
                    match crate::auth::create_api_key(&core.db, u.id, &name) {
                        Ok(k) => app.settings_ui.shown_key = Some(k),
                        Err(e) => app.toast_err(e),
                    }
                }
            });
            if let Some(k) = app.settings_ui.shown_key.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&k).monospace().color(pal().accent));
                    if dex_button(ui, t("set.copy")).clicked() {
                        ui.ctx().copy_text(k.clone());
                    }
                });
                muted(ui, t("set.key_once"));
            }
        });
        if keep {
            app.settings_ui.user_edit = Some(u);
        }
    }
    ui.add_space(8.0);
    frame_panel().show(ui, |ui| {
        ui.label(RichText::new(t("set.add_user")).strong().color(pal().text));
        ui.horizontal(|ui| {
            let nu = &mut app.settings_ui.new_user;
            ui.add(
                egui::TextEdit::singleline(&mut nu.0)
                    .hint_text(t("user.username"))
                    .desired_width(160.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut nu.1)
                    .password(true)
                    .hint_text(t("user.password"))
                    .desired_width(160.0),
            );
            ui.checkbox(&mut nu.2, t("user.admin"));
            if primary_button(ui, t("lists.create")).clicked() {
                let (n, p, a) = nu.clone();
                let r =
                    crate::auth::create_user(&core.db, &n, &p, a).map(|_| format!("Created {n}"));
                if r.is_ok() {
                    *nu = (String::new(), String::new(), false);
                }
                app.report(r);
            }
        });
    });
}

/// How many series and books a user can see once their limits and rules apply.
fn visible_counts(core: &CoreRef, user_id: i64) -> Option<(i64, i64)> {
    let u = crate::auth::get_user(&core.db, user_id)?;
    let access = crate::auth::Access::for_user(&u);
    let (_, series) = crate::repo::list_series(
        &core.db,
        &access,
        &crate::repo::SeriesFilter::default(),
        0,
        1,
    )
    .ok()?;
    let (_, books) =
        crate::repo::list_books(&core.db, &access, &crate::repo::BookFilter::default(), 0, 1)
            .ok()?;
    Some((series, books))
}

fn groups_tab(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    let users = crate::auth::list_users(&core.db);
    let all_groups = groups::list_groups(&core.db);
    muted(ui, t("group.intro"));
    muted(ui, t("rule.help"));
    ui.add_space(6.0);
    if all_groups.is_empty() {
        muted(ui, t("group.none_yet"));
    }
    for g in &all_groups {
        frame_panel().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&g.name).strong().color(pal().text).size(16.0));
                let members: Vec<&str> = users
                    .iter()
                    .filter(|u| g.member_ids.contains(&u.id))
                    .map(|u| u.username.as_str())
                    .collect();
                let mut info = vec![
                    if members.is_empty() {
                        t("group.no_members").to_string()
                    } else {
                        members.join(", ")
                    },
                    format!("{} {}", g.rules.len(), t("rule.count")),
                ];
                if !g.description.is_empty() {
                    info.push(g.description.clone());
                }
                muted(ui, info.join(" · "));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(DexButton::outline(t("action.delete")).text_color(pal().bad))
                        .clicked()
                    {
                        app.confirm = Some(Confirm {
                            title: t("group.delete").into(),
                            body: format!("{}\n{}", g.name, t("group.delete_body")),
                            button: t("action.delete").into(),
                            action: ConfirmAction::DeleteGroup(g.id),
                        });
                    }
                    if dex_button(ui, t("action.edit")).clicked() {
                        app.settings_ui.group_edit = Some(g.clone());
                        app.settings_ui.reset_rule_editor();
                    }
                });
            });
        });
        ui.add_space(4.0);
    }
    if let Some(mut g) = app.settings_ui.group_edit.take() {
        let mut keep = groups::get_group(&core.db, g.id).is_some();
        if keep {
            ui.add_space(4.0);
            frame_panel().show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{} {}", t("action.edit"), g.name))
                        .strong()
                        .color(pal().text),
                );
                form(ui, "groupedit", |ui| {
                    text(ui, t("field.name"), &mut g.name);
                    text(ui, t("group.description"), &mut g.description);
                    row(ui, t("group.members"), |ui| {
                        ui.vertical(|ui| {
                            for u in &users {
                                let mut on = g.member_ids.contains(&u.id);
                                let label = if u.is_admin {
                                    format!("{}  ({})", u.username, t("group.admin_not_limited"))
                                } else {
                                    u.username.clone()
                                };
                                if ui.checkbox(&mut on, label).changed() {
                                    if on {
                                        g.member_ids.push(u.id);
                                    } else {
                                        g.member_ids.retain(|x| *x != u.id);
                                    }
                                }
                            }
                        });
                    });
                });
                ui.horizontal(|ui| {
                    if primary_button(ui, t("action.save")).clicked() {
                        let r = groups::update_group(&core.db, g.id, &g.name, &g.description)
                            .and_then(|_| {
                                groups::set_members(&core.db, g.id, &g.member_ids)
                                    .map_err(|e| e.to_string())
                            })
                            .map(|_| "Saved");
                        app.report(r);
                    }
                    if dex_button(ui, t("action.close")).clicked() {
                        keep = false;
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} {}", t("group.rules_for"), g.name))
                        .strong()
                        .color(pal().text),
                );
                let rules = groups::group_rules(&core.db, g.id);
                rule_editor(app, ui, Owner::Group(g.id), &rules, &all_groups);
            });
        }
        if keep {
            app.settings_ui.group_edit = Some(g);
        }
    }
    ui.add_space(8.0);
    frame_panel().show(ui, |ui| {
        ui.label(RichText::new(t("group.add")).strong().color(pal().text));
        ui.horizontal(|ui| {
            let ng = &mut app.settings_ui.new_group;
            ui.add(
                egui::TextEdit::singleline(&mut ng.0)
                    .hint_text(t("field.name"))
                    .desired_width(180.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut ng.1)
                    .hint_text(t("group.description"))
                    .desired_width(260.0),
            );
            if primary_button(ui, t("lists.create")).clicked() {
                let (n, d) = ng.clone();
                match groups::create_group(&core.db, &n, &d) {
                    Ok(id) => {
                        app.settings_ui.new_group = (String::new(), String::new());
                        app.settings_ui.group_edit = groups::get_group(&core.db, id);
                        app.settings_ui.reset_rule_editor();
                        app.toast(format!("Created {}", n.trim()));
                    }
                    Err(e) => app.toast_err(e),
                }
            }
        });
    });
    muted(ui, t("group.user_note"));
}

/// Lists the hide and allow rules that apply to `owner` (for a user that includes the rules of
/// their groups, which are changed on the group) and a row to add one. Returns true when a rule
/// was added or removed.
fn rule_editor(
    app: &mut App,
    ui: &mut egui::Ui,
    owner: Owner,
    rules: &[Rule],
    all_groups: &[groups::Group],
) -> bool {
    let core = app.core.clone();
    let db = &core.db;
    let mut changed = false;
    if rules.is_empty() {
        muted(ui, t("rule.none"));
    }
    for r in rules {
        let own = match owner {
            Owner::User(id) => r.user_id == Some(id),
            Owner::Group(id) => r.group_id == Some(id),
        };
        ui.horizontal(|ui| {
            let (word, colour) = if r.effect == RuleEffect::Hide {
                (t("rule.hide"), pal().bad)
            } else {
                (t("rule.allow"), pal().good)
            };
            ui.label(RichText::new(word).strong().color(colour));
            ui.label(format!(
                "{}: {}",
                t(r.field.i18n_key()),
                groups::describe_value(db, r)
            ));
            if own {
                if small_dex_button(ui, t("action.remove")).clicked() {
                    match groups::delete_rule(db, owner, r.id) {
                        Ok(_) => changed = true,
                        Err(e) => app.toast_err(e.to_string()),
                    }
                }
            } else if let Some(g) = r
                .group_id
                .and_then(|gid| all_groups.iter().find(|g| g.id == gid))
            {
                muted(ui, format!("{} {}", t("rule.from_group"), g.name));
            }
        });
    }
    ui.add_space(4.0);
    let mut d = std::mem::take(&mut app.settings_ui.rule);
    let c = app
        .settings_ui
        .rule_choices
        .take()
        .unwrap_or_else(|| groups::choices(db));
    let salt = match owner {
        Owner::User(id) => ("user", id),
        Owner::Group(id) => ("group", id),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(t("rule.add"));
        egui::ComboBox::from_id_salt(("r_effect", salt))
            .selected_text(if d.effect == RuleEffect::Hide {
                t("rule.hide")
            } else {
                t("rule.allow")
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.effect, RuleEffect::Hide, t("rule.hide"));
                ui.add_enabled_ui(d.field.can(RuleEffect::Allow), |ui| {
                    ui.selectable_value(&mut d.effect, RuleEffect::Allow, t("rule.allow"));
                });
            });
        let before = d.field;
        egui::ComboBox::from_id_salt(("r_field", salt))
            .selected_text(t(d.field.i18n_key()))
            .show_ui(ui, |ui| {
                for f in RuleField::ALL {
                    ui.selectable_value(&mut d.field, f, t(f.i18n_key()));
                }
            });
        if d.field != before {
            d = RuleDraft {
                effect: d.effect,
                field: d.field,
                ..Default::default()
            };
        }
        if !d.field.can(d.effect) {
            d.effect = RuleEffect::Hide;
        }
        let ids = |v: &[(i64, String)]| {
            v.iter()
                .map(|(i, n)| (i.to_string(), n.clone()))
                .collect::<Vec<_>>()
        };
        match d.field {
            RuleField::Series | RuleField::Book => {
                ui.add(
                    egui::TextEdit::singleline(&mut d.query)
                        .hint_text(t(if d.field == RuleField::Series {
                            "rule.search_series"
                        } else {
                            "rule.search_books"
                        }))
                        .desired_width(220.0),
                );
                if !d.picked.is_empty() {
                    ui.label(RichText::new(&d.picked).color(pal().accent));
                }
            }
            RuleField::Library => pick_value(ui, ("r_lib", salt), &mut d.value, &ids(&c.libraries)),
            RuleField::Collection => {
                pick_value(ui, ("r_col", salt), &mut d.value, &ids(&c.collections))
            }
            RuleField::ReadList => {
                pick_value(ui, ("r_rl", salt), &mut d.value, &ids(&c.read_lists))
            }
            RuleField::AgeRating => {
                let ages: Vec<(String, String)> = c
                    .age_ratings
                    .iter()
                    .map(|(a, n)| (a.to_string(), format!("{} {n}", t("rule.rated_above"))))
                    .collect();
                pick_value(ui, ("r_age", salt), &mut d.value, &ages)
            }
            RuleField::SeriesType => {
                pick_value(ui, ("r_type", salt), &mut d.value, &c.series_types)
            }
            _ => {
                ui.add(
                    egui::TextEdit::singleline(&mut d.value)
                        .hint_text(t(d.field.i18n_key()))
                        .desired_width(220.0),
                );
            }
        }
        if primary_button(ui, t("rule.add_button")).clicked() {
            if d.value.trim().is_empty() {
                app.toast_err(t(
                    if matches!(d.field, RuleField::Series | RuleField::Book) {
                        "rule.pick_first"
                    } else {
                        "rule.need_value"
                    },
                ));
            } else {
                match groups::add_rule(db, owner, d.effect, d.field, &d.value) {
                    Ok(_) => {
                        changed = true;
                        app.toast(t("rule.added"));
                        d = RuleDraft {
                            effect: d.effect,
                            field: d.field,
                            ..Default::default()
                        };
                    }
                    Err(e) => app.toast_err(e),
                }
            }
        }
    });
    // Suggestions under the row: search results to pick a series or book, or the values the
    // library already has for a text field.
    match d.field {
        RuleField::Series | RuleField::Book => {
            let q = d.query.trim().to_string();
            if q != d.hits_for {
                d.hits = if q.chars().count() < 2 {
                    Vec::new()
                } else if d.field == RuleField::Series {
                    let f = crate::repo::SeriesFilter {
                        query: q.clone(),
                        ..Default::default()
                    };
                    crate::repo::list_series(db, &app.access, &f, 0, 8)
                        .map(|(v, _)| {
                            v.into_iter()
                                .map(|s| {
                                    (
                                        s.series.id,
                                        s.series.name.clone()
                                            + &s.series
                                                .year
                                                .map(|y| format!(" ({y})"))
                                                .unwrap_or_default(),
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    let f = crate::repo::BookFilter {
                        query: q.clone(),
                        ..Default::default()
                    };
                    crate::repo::list_books(db, &app.access, &f, 0, 8)
                        .map(|(v, _)| v.into_iter().map(|b| (b.book.id, book_name(&b))).collect())
                        .unwrap_or_default()
                };
                d.hits_for = q.clone();
            }
            if q.chars().count() >= 2 && d.hits.is_empty() {
                muted(ui, t("rule.nothing_found"));
            }
            let mut picked = None;
            for (id, name) in &d.hits {
                ui.horizontal(|ui| {
                    if small_dex_button(ui, t("rule.pick")).clicked() {
                        picked = Some((*id, name.clone()));
                    }
                    ui.label(name);
                });
            }
            if let Some((id, name)) = picked {
                d.value = id.to_string();
                d.picked = name;
                d.query.clear();
                d.hits.clear();
                d.hits_for.clear();
            }
        }
        f @ (RuleField::Publisher
        | RuleField::Genre
        | RuleField::Tag
        | RuleField::Label
        | RuleField::Author
        | RuleField::Language
        | RuleField::Format) => {
            let known = match f {
                RuleField::Publisher => &c.publishers,
                RuleField::Genre => &c.genres,
                RuleField::Tag => &c.tags,
                RuleField::Label => &c.labels,
                RuleField::Author => &c.authors,
                RuleField::Language => &c.languages,
                _ => &c.formats,
            };
            let typed = d.value.trim().to_lowercase();
            let matches: Vec<&String> = known
                .iter()
                .filter(|k| {
                    k.to_lowercase() != typed
                        && (typed.is_empty() || k.to_lowercase().contains(&typed))
                })
                .take(12)
                .collect();
            if !matches.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    muted(ui, t("rule.in_library"));
                    for k in matches {
                        if small_dex_button(ui, k.as_str()).clicked() {
                            d.value = k.clone();
                        }
                    }
                });
            }
        }
        _ => {}
    }
    app.settings_ui.rule = d;
    app.settings_ui.rule_choices = Some(c);
    changed
}

/// A drop-down that stores the id (or key) of the chosen entry in `value`.
fn pick_value(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    options: &[(String, String)],
) {
    let shown = options
        .iter()
        .find(|o| &o.0 == value)
        .map(|o| o.1.clone())
        .unwrap_or_else(|| {
            t(if options.is_empty() {
                "rule.nothing_to_pick"
            } else {
                "rule.choose"
            })
            .to_string()
        });
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (k, label) in options {
                ui.selectable_value(value, k.clone(), label);
            }
        });
}

fn book_name(b: &BookCard) -> String {
    let mut s = b.series_name.clone();
    if !b.book.number.is_empty() {
        s.push_str(&format!(" #{}", b.book.number));
    }
    if !b.book.title.is_empty() {
        s.push_str(&format!(" · {}", b.book.title));
    }
    s
}

fn indexers_tab(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    for ix in indexers::list(&core.db) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if ix.enabled { "✔" } else { "○" }).color(if ix.enabled {
                    pal().good
                } else {
                    pal().muted
                }),
            );
            ui.label(RichText::new(&ix.name).strong().color(pal().text));
            muted(
                ui,
                format!(
                    "{} · {} · priority {}{}",
                    ix.kind,
                    ix.url,
                    ix.priority,
                    if ix.source == "prowlarr" {
                        " · from Prowlarr"
                    } else {
                        ""
                    }
                ),
            );
            if small_dex_button(ui, t("action.test")).clicked() && app.settings_ui.test.is_none() {
                let ix2 = ix.clone();
                app.settings_ui.test = Some(Pending::spawn(ui.ctx(), move || indexers::test(&ix2)));
            }
            if small_dex_button(ui, t("action.edit")).clicked() {
                app.settings_ui.ix_edit = Some(ix.clone());
            }
            if small_dex_button(ui, t("action.delete")).clicked() {
                indexers::delete(&core.db, ix.id);
            }
        });
    }
    if app.settings_ui.test.is_some() {
        ui.spinner();
    }
    ui.horizontal(|ui| {
        super::help::help_link(app, ui, "indexers", t("help.indexer_guide"));
        super::help::help_link(app, ui, "prowlarr", t("help.prowlarr_guide"));
    });
    ui.horizontal(|ui| {
        if primary_button(ui, &format!("➕ {}", t("set.add_indexer"))).clicked() {
            app.settings_ui.ix_edit = Some(indexers::Indexer {
                kind: "newznab".into(),
                categories: "7030".into(),
                enabled: true,
                ..Default::default()
            });
        }
    });
    if let Some(mut ix) = app.settings_ui.ix_edit.take() {
        let mut keep = true;
        frame_panel().show(ui, |ui| {
            form(ui, "ixform", |ui| {
                text(ui, t("field.name"), &mut ix.name);
                row(ui, t("field.type"), |ui| {
                    egui::ComboBox::from_id_salt("ixkind")
                        .selected_text(
                            indexers::KINDS
                                .iter()
                                .find(|k| k.0 == ix.kind)
                                .map(|k| k.1)
                                .unwrap_or(""),
                        )
                        .show_ui(ui, |ui| {
                            for (k, l) in indexers::KINDS {
                                if ui.selectable_label(ix.kind == k, l).clicked() {
                                    ix.kind = k.into();
                                }
                            }
                        });
                });
                text(ui, t("set.url"), &mut ix.url);
                secret(ui, "API key", &mut ix.api_key);
                text(ui, t("set.categories"), &mut ix.categories);
                num(ui, t("set.priority"), &mut ix.priority, -100..=100, "");
                check(ui, t("set.enabled"), &mut ix.enabled, "");
            });
            muted(ui, t("set.indexer_help"));
            ui.horizontal(|ui| {
                if primary_button(ui, t("action.save")).clicked() {
                    let r = indexers::save(&core.db, &ix).map(|_| "Saved");
                    keep = r.is_err();
                    app.report(r);
                }
                if dex_button(ui, t("action.cancel")).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.settings_ui.ix_edit = Some(ix);
        }
    }
    ui.add_space(12.0);
    frame_panel().show(ui, |ui| {
        ui.label(RichText::new("Prowlarr").strong().color(pal().text));
        {
            let d = &mut app.settings_ui.draft;
            form(ui, "prowlarr", |ui| {
                text(ui, t("set.url"), &mut d.prowlarr_url);
                secret(ui, "API key", &mut d.prowlarr_api_key);
            });
        }
        ui.horizontal(|ui| {
            if dex_button(ui, t("action.save")).clicked() {
                let r = core
                    .save_settings(app.settings_ui.draft.clone())
                    .map(|_| "Saved");
                app.report(r);
            }
            if dex_button(ui, t("set.sync_prowlarr")).clicked() {
                let _ = core.save_settings(app.settings_ui.draft.clone());
                let id = crate::tasks::prowlarr_sync(&core);
                app.queued(id, "Prowlarr sync");
            }
        });
    });
}

fn clients_tab(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    for cl in clients::list(&core.db) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if cl.enabled { "✔" } else { "○" }).color(if cl.enabled {
                    pal().good
                } else {
                    pal().muted
                }),
            );
            ui.label(RichText::new(&cl.name).strong().color(pal().text));
            muted(
                ui,
                format!(
                    "{} · {}",
                    clients::KINDS
                        .iter()
                        .find(|k| k.0 == cl.kind)
                        .map(|k| k.1)
                        .unwrap_or(""),
                    if clients::is_folder_kind(&cl.kind) {
                        &cl.directory
                    } else {
                        &cl.url
                    }
                ),
            );
            if small_dex_button(ui, t("action.test")).clicked() && app.settings_ui.test.is_none() {
                let c2 = cl.clone();
                app.settings_ui.test = Some(Pending::spawn(ui.ctx(), move || clients::test(&c2)));
            }
            if small_dex_button(ui, t("action.edit")).clicked() {
                app.settings_ui.cl_edit = Some(cl.clone());
            }
            if ui
                .add(DexButton::outline(format!("❓ {}", t("help.setup_guide"))).small())
                .clicked()
            {
                app.open_help(&cl.kind);
            }
            if small_dex_button(ui, t("action.delete")).clicked() {
                clients::delete(&core.db, cl.id);
            }
        });
    }
    if app.settings_ui.test.is_some() {
        ui.spinner();
    }
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, &format!("➕ {}", t("set.add_client"))).clicked() {
            app.settings_ui.cl_edit = Some(clients::Client {
                kind: "sabnzbd".into(),
                category: "comics".into(),
                enabled: true,
                ..Default::default()
            });
        }
        ui.label(RichText::new(t("help.guides_for")).color(pal().muted));
        for (kind, label, _) in clients::KINDS {
            if ui
                .add(DexButton::outline(format!("❓ {label}")).small())
                .clicked()
            {
                app.open_help(kind);
            }
        }
    });
    if let Some(mut cl) = app.settings_ui.cl_edit.take() {
        let mut keep = true;
        let label = clients::KINDS
            .iter()
            .find(|k| k.0 == cl.kind)
            .map(|k| k.1)
            .unwrap_or("");
        super::help::help_link(
            app,
            ui,
            &cl.kind,
            &format!("{} {label}", t("help.how_to_setup")),
        );
        ui.add_space(4.0);
        frame_panel().show(ui, |ui| {
            form(ui, "clform", |ui| {
                text(ui, t("field.name"), &mut cl.name);
                row(ui, t("field.type"), |ui| {
                    egui::ComboBox::from_id_salt("clkind")
                        .selected_text(
                            clients::KINDS
                                .iter()
                                .find(|k| k.0 == cl.kind)
                                .map(|k| k.1)
                                .unwrap_or(""),
                        )
                        .show_ui(ui, |ui| {
                            for (k, l, _) in clients::KINDS {
                                if ui.selectable_label(cl.kind == k, l).clicked() {
                                    cl.kind = k.into();
                                }
                            }
                        });
                });
                if !clients::is_folder_kind(&cl.kind) {
                    text(ui, t("set.url"), &mut cl.url);
                }
                if matches!(
                    cl.kind.as_str(),
                    "nzbget" | "qbittorrent" | "transmission" | "rtorrent"
                ) {
                    text(ui, t("user.username"), &mut cl.username);
                }
                if matches!(
                    cl.kind.as_str(),
                    "nzbget" | "qbittorrent" | "transmission" | "deluge" | "rtorrent"
                ) {
                    secret(ui, t("user.password"), &mut cl.password);
                }
                if matches!(
                    cl.kind.as_str(),
                    "sabnzbd" | "qbittorrent" | "transmission" | "deluge" | "rtorrent"
                ) {
                    secret(ui, "API key", &mut cl.api_key);
                }
                if matches!(cl.kind.as_str(), "sabnzbd" | "nzbget" | "qbittorrent") {
                    text(ui, t("set.category"), &mut cl.category);
                }
                let dir_label = match cl.kind.as_str() {
                    "blackhole" => t("set.blackhole"),
                    "jdownloader_folder" => t("set.jd_folderwatch"),
                    _ => t("set.save_path"),
                };
                folder(ui, dir_label, &mut cl.directory);
                num(ui, t("set.priority"), &mut cl.priority, -100..=100, "");
                check(ui, t("set.enabled"), &mut cl.enabled, "");
            });
            if matches!(
                cl.kind.as_str(),
                "qbittorrent" | "transmission" | "deluge" | "rtorrent"
            ) {
                muted(ui, t("set.client_key_help"));
            }
            if matches!(cl.kind.as_str(), "jdownloader" | "jdownloader_folder") {
                muted(ui, t("set.jd_help"));
            }
            ui.horizontal(|ui| {
                if primary_button(ui, t("action.save")).clicked() {
                    let r = clients::save(&core.db, &cl).map(|_| "Saved");
                    keep = r.is_err();
                    app.report(r);
                }
                if dex_button(ui, t("action.cancel")).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.settings_ui.cl_edit = Some(cl);
        }
    }
    muted(ui, t("set.client_help"));
}

fn notifications_tab(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    for n in crate::notify::list(&core) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if n.enabled { "✔" } else { "○" }).color(if n.enabled {
                    pal().good
                } else {
                    pal().muted
                }),
            );
            ui.label(RichText::new(&n.name).strong().color(pal().text));
            let evs: Vec<&str> = [
                (n.on_snatch, "snatches"),
                (n.on_download, "downloads"),
                (n.on_fail, "failures"),
            ]
            .iter()
            .filter(|x| x.0)
            .map(|x| x.1)
            .collect();
            muted(ui, format!("{} · {}", n.kind, evs.join(", ")));
            if small_dex_button(ui, t("action.test")).clicked() && app.settings_ui.test.is_none() {
                let n2 = n.clone();
                app.settings_ui.test = Some(Pending::spawn(ui.ctx(), move || {
                    crate::notify::deliver(
                        &n2,
                        crate::notify::Event::Test,
                        "This is a test notification from ComicsCache",
                    )
                    .map(|_| "Test sent".to_string())
                }));
            }
            if small_dex_button(ui, t("action.edit")).clicked() {
                app.settings_ui.n_edit = Some(n.clone());
            }
            if small_dex_button(ui, t("action.delete")).clicked() {
                crate::notify::delete(&core, n.id);
            }
        });
    }
    if primary_button(ui, &format!("➕ {}", t("set.add_notification"))).clicked() {
        app.settings_ui.n_edit = Some(crate::notify::Notifier {
            kind: "discord".into(),
            name: "Discord".into(),
            on_snatch: true,
            on_download: true,
            on_fail: true,
            enabled: true,
            ..Default::default()
        });
    }
    if let Some(mut n) = app.settings_ui.n_edit.take() {
        let mut keep = true;
        frame_panel().show(ui, |ui| {
            form(ui, "nform", |ui| {
                text(ui, t("field.name"), &mut n.name);
                row(ui, t("field.type"), |ui| {
                    egui::ComboBox::from_id_salt("nkind")
                        .selected_text(
                            crate::notify::KINDS
                                .iter()
                                .find(|k| k.0 == n.kind)
                                .map(|k| k.1)
                                .unwrap_or(""),
                        )
                        .show_ui(ui, |ui| {
                            for (k, l, _) in crate::notify::KINDS {
                                if ui.selectable_label(n.kind == k, l).clicked() {
                                    n.kind = k.into();
                                }
                            }
                        });
                });
                if let Some((_, _, fields)) = crate::notify::KINDS.iter().find(|k| k.0 == n.kind) {
                    for (key, label, is_secret) in fields.iter() {
                        let mut v = n
                            .config
                            .get(*key)
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        if *is_secret {
                            secret(ui, label, &mut v);
                        } else {
                            text(ui, label, &mut v);
                        }
                        n.config
                            .insert(key.to_string(), serde_json::Value::String(v));
                    }
                }
                check(ui, t("set.on_snatch"), &mut n.on_snatch, "");
                check(ui, t("set.on_download"), &mut n.on_download, "");
                check(ui, t("set.on_fail"), &mut n.on_fail, "");
                check(ui, t("set.enabled"), &mut n.enabled, "");
            });
            ui.horizontal(|ui| {
                if primary_button(ui, t("action.save")).clicked() {
                    let r = crate::notify::save(&core, &n).map(|_| "Saved");
                    keep = r.is_err();
                    app.report(r);
                }
                if dex_button(ui, t("action.cancel")).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.settings_ui.n_edit = Some(n);
        }
    }
}

#[cfg(test)]
mod secret_field_tests {
    /// Without eframe's "clipboard" feature the window never reads the system clipboard, so Ctrl+V
    /// did nothing in any field (the ComicVine API key field was where people noticed).
    #[test]
    fn the_window_is_built_with_clipboard_support() {
        let cargo = include_str!("../../Cargo.toml");
        let eframe = cargo.lines().find(|l| l.starts_with("eframe =")).unwrap();
        assert!(eframe.contains("\"clipboard\""), "{eframe}");
    }

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, key: &mut String) -> egui::Response {
        let mut resp = None;
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            resp = Some(super::secret_field(ui, "cv", key, 380.0));
        });
        out.textures_delta.clear();
        resp.unwrap()
    }

    #[test]
    fn a_pasted_key_lands_in_the_masked_field_and_the_eye_reveals_it() {
        let ctx = egui::Context::default();
        let mut key = String::new();
        let r = frame(&ctx, vec![], &mut key);
        ctx.memory_mut(|m| m.request_focus(r.id));
        frame(&ctx, vec![], &mut key);
        frame(&ctx, vec![egui::Event::Paste("abc123\n".into())], &mut key);
        assert_eq!(
            key, "abc123 ",
            "single-line fields turn the newline into a space"
        );

        // The eye sits inside the field's right end; clicking it flips the field to plain text.
        let r = frame(&ctx, vec![], &mut key);
        let eye = egui::pos2(r.rect.right() - 13.0, r.rect.center().y);
        let press = |pressed| egui::Event::PointerButton {
            pos: eye,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&ctx, vec![egui::Event::PointerMoved(eye)], &mut key);
        frame(&ctx, vec![press(true)], &mut key);
        frame(&ctx, vec![press(false)], &mut key);
        let mut shown = false;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            shown = ui
                .data(|d| d.get_temp::<bool>(ui.scope_id().with(("secret_reveal", "cv"))))
                .unwrap_or(false);
        });
        out.textures_delta.clear();
        assert!(shown, "the eye button should reveal the key");
        assert_eq!(key, "abc123 ", "clicking the eye leaves the key alone");
    }
}
