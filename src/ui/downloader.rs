//! Downloader screens: watchlist, wanted, weekly pull list, story arcs, activity, adding series
//! from ComicVine, and manual post-processing.

use super::widgets::*;
use super::{App, Page};
use crate::downloader::watch::{self, PullRow, WantMode};
use crate::i18n::t;
use crate::metadata::comicvine::CvVolume;
use crate::models::*;
use egui::RichText;

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Tab {
    #[default]
    Watchlist,
    Wanted,
    PullList,
    Arcs,
    Activity,
    Add,
}

pub struct State {
    pub dirty: bool,
    pub tab: Tab,
    watch: Vec<(Series, i64, i64)>,
    wanted: Vec<(Issue, String)>,
    week: chrono::NaiveDate,
    pull: Vec<PullRow>,
    pull_filter: String,
    arcs: Vec<watch::Arc>,
    arc_sel: Option<i64>,
    arc_items: Vec<watch::ArcIssue>,
    arc_name: String,
    arc_query: String,
    arc_results: Vec<(String, String, String)>,
    arc_pending: Option<Pending<Vec<(String, String, String)>>>,
    downloads: serde_json::Value,
    history: Vec<crate::repo::HistoryRow>,
    query: String,
    results: Vec<CvVolume>,
    pending: Option<Pending<Vec<CvVolume>>>,
    want: usize,
    kind: usize,
    pp_path: String,
    torrent_link: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            dirty: true,
            tab: Tab::Watchlist,
            watch: vec![],
            wanted: vec![],
            week: chrono::Local::now().date_naive(),
            pull: vec![],
            pull_filter: String::new(),
            arcs: vec![],
            arc_sel: None,
            arc_items: vec![],
            arc_name: String::new(),
            arc_query: String::new(),
            arc_results: vec![],
            arc_pending: None,
            downloads: serde_json::Value::Null,
            history: vec![],
            query: String::new(),
            results: vec![],
            pending: None,
            want: 1,
            kind: 0,
            pp_path: String::new(),
            torrent_link: String::new(),
        }
    }
}

fn load(app: &mut App) {
    let core = app.core.clone();
    let db = &core.db;
    let st = &mut app.dl;
    st.watch = db
        .with(|c| {
            let mut s = c.prepare(&format!(
                "SELECT {}, (SELECT COUNT(*) FROM issues i WHERE i.series_id=s.id AND i.status='Wanted'), (SELECT COUNT(*) FROM issues i WHERE i.series_id=s.id AND i.book_id IS NOT NULL) FROM series s WHERE s.monitored=1 ORDER BY s.sort_name COLLATE NOCASE",
                Series::COLS
            ))?;
            let v = s.query_map([], |r| Ok((Series::from_row(r)?, r.get(27)?, r.get(28)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    st.wanted = crate::repo::issues_with_status(db, "Wanted", 2000);
    st.pull = watch::pull_list(&core, st.week);
    st.arcs = watch::arcs(&core);
    if let Some(a) = st.arc_sel {
        st.arc_items = watch::arc_issues(&core, a);
    }
    st.downloads = crate::maintenance::table_rows(&core, "SELECT id,title,indexer,kind,status,size,message,updated_at,client_ref FROM downloads ORDER BY id DESC LIMIT 300");
    st.history = crate::repo::history(db, 300);
    st.dirty = false;
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if !app.is_admin() {
        muted(ui, t("admin.only"));
        return;
    }
    if app.dl.dirty {
        load(app);
    }
    if let Some(r) = app.dl.pending.as_ref().and_then(|p| p.take()) {
        app.dl.pending = None;
        match r {
            Ok(v) => app.dl.results = v,
            Err(e) => app.toast_err(e),
        }
    }
    if let Some(r) = app.dl.arc_pending.as_ref().and_then(|p| p.take()) {
        app.dl.arc_pending = None;
        match r {
            Ok(v) => app.dl.arc_results = v,
            Err(e) => app.toast_err(e),
        }
    }
    ui.horizontal(|ui| {
        section_title(ui, t("nav.downloader"));
        super::help::help_link(app, ui, "downloading", t("help.dl_guide"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if dex_button(ui, t("dl.search_all")).clicked() {
                let id = crate::tasks::search_wanted(&app.core);
                app.queued(id, "Searching for wanted issues");
            }
            if dex_button(ui, t("dl.rss")).clicked() {
                let id = crate::tasks::rss_check(&app.core);
                app.queued(id, "RSS check");
            }
            if dex_button(ui, t("dl.refresh_all")).clicked() {
                let id = crate::tasks::refresh_watchlist(&app.core);
                app.queued(id, "Watchlist refresh");
            }
        });
    });
    if app.core.settings().comicvine_api_key.is_empty() {
        frame_panel().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t("dl.need_key")).color(pal().accent));
                if dex_button(ui, t("dl.open_settings")).clicked() {
                    app.settings_ui.tab = super::settings::Tab::Metadata;
                    app.go(Page::Settings);
                }
            });
        });
        ui.add_space(6.0);
    }
    ui.horizontal(|ui| {
        for (tab, label) in [
            (
                Tab::Watchlist,
                format!("{} ({})", t("dl.watchlist"), app.dl.watch.len()),
            ),
            (
                Tab::Wanted,
                format!("{} ({})", t("dl.wanted"), app.dl.wanted.len()),
            ),
            (Tab::PullList, t("dl.pull").to_string()),
            (Tab::Arcs, t("dl.arcs").to_string()),
            (Tab::Activity, t("dl.activity").to_string()),
            (Tab::Add, format!("➕ {}", t("dl.add"))),
        ] {
            if chip(ui, &label, app.dl.tab == tab).clicked() {
                app.dl.tab = tab;
                app.dl.dirty = true;
            }
        }
    });
    ui.add_space(8.0);
    match app.dl.tab {
        Tab::Watchlist => watchlist(app, ui),
        Tab::Wanted => wanted(app, ui),
        Tab::PullList => pull(app, ui),
        Tab::Arcs => arcs(app, ui),
        Tab::Activity => activity(app, ui),
        Tab::Add => add(app, ui),
    }
}

fn watchlist(app: &mut App, ui: &mut egui::Ui) {
    if app.dl.watch.is_empty() {
        muted(ui, t("dl.no_watch"));
        return;
    }
    let core = app.core.clone();
    let rows = app.dl.watch.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("watch")
                .striped(true)
                .num_columns(7)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    for h in [
                        t("col.series"),
                        t("col.year"),
                        t("col.publisher"),
                        t("col.have"),
                        t("col.wanted"),
                        t("col.status"),
                        "",
                    ] {
                        ui.label(RichText::new(h).color(pal().muted));
                    }
                    ui.end_row();
                    for (s, wanted, have) in rows {
                        ui.label(RichText::new(&s.name).strong().color(pal().text));
                        ui.label(s.year.map(|y| y.to_string()).unwrap_or_default());
                        ui.label(&s.publisher);
                        ui.label(format!("{have} / {}", s.total_issues.unwrap_or(0)));
                        ui.label(RichText::new(wanted.to_string()).color(if wanted > 0 {
                            pal().accent
                        } else {
                            pal().muted
                        }));
                        ui.label(
                            RichText::new(if s.paused {
                                t("series.paused")
                            } else {
                                t("series.active")
                            })
                            .color(if s.paused {
                                pal().muted
                            } else {
                                pal().good
                            }),
                        );
                        ui.horizontal(|ui| {
                            if small_dex_button(ui, t("action.open")).clicked() {
                                app.go(Page::Series(s.id));
                            }
                            if small_dex_button(
                                ui,
                                if s.paused {
                                    t("series.resume")
                                } else {
                                    t("series.pause")
                                },
                            )
                            .clicked()
                            {
                                let _ = core.db.with(|c| {
                                    c.execute(
                                        "UPDATE series SET paused=?2 WHERE id=?1",
                                        rusqlite::params![s.id, !s.paused],
                                    )
                                });
                                crate::db::bump_version();
                            }
                            if small_dex_button(ui, t("series.refresh")).clicked() {
                                let id = crate::tasks::refresh_series(&core, s.id);
                                app.queued(id, "Refresh");
                            }
                            if small_dex_button(ui, t("series.unwatch")).clicked() {
                                let _ = core.db.with(|c| {
                                    c.execute("UPDATE series SET monitored=0 WHERE id=?1", [s.id])
                                });
                                crate::db::bump_version();
                            }
                        });
                        ui.end_row();
                    }
                });
        });
}

fn wanted(app: &mut App, ui: &mut egui::Ui) {
    if app.dl.wanted.is_empty() {
        muted(ui, t("dl.no_wanted"));
        return;
    }
    let core = app.core.clone();
    let rows = app.dl.wanted.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, 30.0, rows.len(), |ui, range| {
            for (i, name) in &rows[range] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [280.0, 22.0],
                        egui::Label::new(RichText::new(name).strong().color(pal().text)).truncate(),
                    );
                    ui.add_sized(
                        [90.0, 22.0],
                        egui::Label::new(if i.is_annual {
                            format!("Annual {}", i.number)
                        } else {
                            format!("#{}", i.number)
                        }),
                    );
                    ui.add_sized(
                        [110.0, 22.0],
                        egui::Label::new(
                            RichText::new(if i.store_date.is_empty() {
                                &i.cover_date
                            } else {
                                &i.store_date
                            })
                            .color(pal().muted),
                        ),
                    );
                    ui.add_sized([220.0, 22.0], egui::Label::new(&i.title).truncate());
                    if small_dex_button(ui, t("issue.search")).clicked() {
                        let id = crate::tasks::search_issue(&core, i.id);
                        app.queued(id, "Search");
                    }
                    if small_dex_button(ui, t("issue.skip")).clicked() {
                        let _ = crate::repo::set_issue_status(&core.db, i.id, "Skipped");
                    }
                    if small_dex_button(ui, t("issue.archived"))
                        .on_hover_text(t("issue.archived_help"))
                        .clicked()
                    {
                        let _ = crate::repo::set_issue_status(&core.db, i.id, "Archived");
                    }
                });
            }
        });
}

fn pull(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    let today = chrono::Local::now().date_naive();
    let start = watch::week_start(app.dl.week);
    ui.horizontal(|ui| {
        let min = watch::week_start(today) - chrono::Duration::weeks(26);
        let max = watch::week_start(today) + chrono::Duration::weeks(4);
        if ui
            .add_enabled(start > min, DexButton::icon(Variant::Outline, "◀").small())
            .clicked()
        {
            app.dl.week = start - chrono::Duration::weeks(1);
            app.dl.dirty = true;
        }
        ui.label(
            RichText::new(format!("{} {}", t("dl.week_of"), start.format("%d %b %Y")))
                .strong()
                .color(pal().text),
        );
        if ui
            .add_enabled(start < max, DexButton::icon(Variant::Outline, "▶").small())
            .clicked()
        {
            app.dl.week = start + chrono::Duration::weeks(1);
            app.dl.dirty = true;
        }
        if dex_button(ui, t("dl.this_week")).clicked() {
            app.dl.week = today;
            app.dl.dirty = true;
        }
        if dex_button(ui, t("dl.fetch_week")).clicked() {
            let id = crate::tasks::pull_list(&core, start);
            app.queued(id, "Fetching releases");
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.dl.pull_filter)
                .hint_text(t("filter.text"))
                .desired_width(180.0),
        );
        muted(ui, t("dl.pull_range"));
    });
    if app.dl.pull.is_empty() {
        muted(ui, t("dl.pull_empty"));
        return;
    }
    let f = app.dl.pull_filter.to_lowercase();
    let rows: Vec<PullRow> = app
        .dl
        .pull
        .iter()
        .filter(|r| f.is_empty() || r.series_name.to_lowercase().contains(&f))
        .cloned()
        .collect();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, 30.0, rows.len(), |ui, range| {
            for r in &rows[range] {
                ui.horizontal(|ui| {
                    let watched = r.series_id.is_some();
                    ui.add_sized(
                        [320.0, 22.0],
                        egui::Label::new(RichText::new(&r.series_name).color(if watched {
                            pal().accent
                        } else {
                            pal().text
                        }))
                        .truncate(),
                    );
                    ui.add_sized([60.0, 22.0], egui::Label::new(format!("#{}", r.number)));
                    ui.add_sized(
                        [100.0, 22.0],
                        egui::Label::new(RichText::new(&r.store_date).color(pal().muted)),
                    );
                    let status = r.issue_status.clone().unwrap_or_else(|| {
                        if watched {
                            "—".into()
                        } else {
                            t("dl.not_watched").into()
                        }
                    });
                    ui.add_sized(
                        [110.0, 22.0],
                        egui::Label::new(RichText::new(&status).color(status_color(&status))),
                    );
                    if !watched
                        && r.cv_volume.is_some()
                        && small_dex_button(ui, t("dl.watch_series")).clicked()
                    {
                        let core2 = crate::tasks::core_arc(&core);
                        let vol = r.cv_volume.clone().unwrap();
                        let id = core.jobs.submit(
                            format!("watch:{vol}"),
                            "Watchlist",
                            format!("Watch {}", r.series_name),
                            crate::jobs::Priority::High,
                            move |_| {
                                let cv = crate::metadata::comicvine::ComicVine::from_settings(
                                    &core2.db,
                                    &core2.settings(),
                                )?;
                                let v = cv.volume(&vol)?;
                                watch::watch_volume(&core2, &v, "ongoing", WantMode::FutureOnly)
                                    .map(|_| format!("Now watching {}", v.name))
                            },
                        );
                        app.queued(id, "Adding to the watchlist");
                    }
                    if r.issue_status.as_deref() != Some("Wanted")
                        && r.issue_status.as_deref() != Some("Downloaded")
                        && small_dex_button(ui, t("issue.want")).clicked()
                    {
                        let res = watch::want_pull_issue(&core, r).map(|_| "Marked as wanted");
                        app.report(res);
                    }
                    if small_dex_button(ui, t("dl.search_now")).clicked() {
                        match watch::want_pull_issue(&core, r) {
                            Ok(iid) => {
                                let id = crate::tasks::search_issue(&core, iid);
                                app.queued(id, "Search");
                            }
                            Err(e) => app.toast_err(e),
                        }
                    }
                });
            }
        });
}

fn arcs(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            for a in app.dl.arcs.clone() {
                let sel = app.dl.arc_sel == Some(a.id);
                if ui
                    .add(
                        egui::Button::new(format!("{}  {}/{}", a.name, a.owned, a.total))
                            .fill(if sel { pal().accent_dim } else { pal().card })
                            .min_size(egui::vec2(290.0, 30.0)),
                    )
                    .clicked()
                {
                    app.dl.arc_sel = Some(a.id);
                    app.dl.dirty = true;
                }
            }
            if app.dl.arcs.is_empty() {
                muted(ui, t("dl.no_arcs"));
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t("dl.find_arc")).strong().color(pal().text));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.dl.arc_query).desired_width(200.0));
                if dex_button(ui, t("action.search")).clicked() && app.dl.arc_pending.is_none() {
                    let c = core.clone();
                    let q = app.dl.arc_query.clone();
                    app.dl.arc_pending = Some(Pending::spawn(ui.ctx(), move || {
                        crate::metadata::comicvine::ComicVine::from_settings(&c.db, &c.settings())?
                            .search_arcs(&q)
                    }));
                }
                if app.dl.arc_pending.is_some() {
                    ui.spinner();
                }
            });
            for (id, name, publisher) in app.dl.arc_results.clone() {
                ui.horizontal(|ui| {
                    ui.label(format!("{name} ({publisher})"));
                    if small_dex_button(ui, t("dl.add_arc")).clicked() {
                        match watch::create_arc(&core, &name, &publisher, Some(&id)) {
                            Ok(aid) => {
                                app.dl.arc_sel = Some(aid);
                                let j = crate::tasks::refresh_arc(&core, aid);
                                app.queued(j, "Loading the story arc");
                            }
                            Err(e) => app.toast_err(e),
                        }
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t("dl.manual_arc")).strong().color(pal().text));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.dl.arc_name).desired_width(200.0));
                if dex_button(ui, t("lists.create")).clicked() && !app.dl.arc_name.trim().is_empty()
                {
                    let r = watch::create_arc(&core, app.dl.arc_name.trim(), "", None)
                        .map(|_| "Arc created");
                    app.dl.arc_name.clear();
                    app.report(r);
                }
            });
        });
        ui.separator();
        ui.vertical(|ui| {
            let Some(aid) = app.dl.arc_sel else { return };
            let Some(a) = app.dl.arcs.iter().find(|x| x.id == aid).cloned() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(&a.name).size(18.0).strong().color(pal().text));
                ui.label(
                    RichText::new(format!(
                        "{} · {}/{} {}",
                        a.publisher,
                        a.owned,
                        a.total,
                        t("series.issues_owned")
                    ))
                    .color(pal().muted),
                );
            });
            ui.horizontal_wrapped(|ui| {
                let mut want = a.want_missing;
                if ui.checkbox(&mut want, t("dl.arc_want")).changed() {
                    let _ = core.db.with(|c| {
                        c.execute(
                            "UPDATE story_arcs SET want_missing=?2 WHERE id=?1",
                            rusqlite::params![aid, want],
                        )
                    });
                    let _ = watch::link_arc(&core, aid);
                }
                let mut folder = a.use_arc_folder;
                if ui
                    .checkbox(&mut folder, t("dl.arc_folder"))
                    .on_hover_text(t("dl.arc_folder_help"))
                    .changed()
                {
                    let _ = core.db.with(|c| {
                        c.execute(
                            "UPDATE story_arcs SET use_arc_folder=?2 WHERE id=?1",
                            rusqlite::params![aid, folder],
                        )
                    });
                    crate::db::bump_version();
                }
                if a.comicvine_id.is_some() && dex_button(ui, t("series.refresh")).clicked() {
                    let j = crate::tasks::refresh_arc(&core, aid);
                    app.queued(j, "Refreshing the arc");
                }
                if dex_button(ui, t("dl.arc_readlist")).clicked() {
                    let r = watch::arc_to_readlist(&core, aid)
                        .map(|_| "Created a read list in arc order");
                    app.report(r);
                }
                if dex_button(ui, t("action.delete")).clicked() {
                    let _ = core
                        .db
                        .with(|c| c.execute("DELETE FROM story_arcs WHERE id=?1", [aid]));
                    app.dl.arc_sel = None;
                    crate::db::bump_version();
                }
            });
            if !a.folder_path.is_empty() {
                muted(ui, format!("{}: {}", t("dl.arc_folder"), a.folder_path));
            }
            let items = app.dl.arc_items.clone();
            egui::ScrollArea::vertical()
                .id_salt("arc-items")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("arcitems")
                        .striped(true)
                        .num_columns(5)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            for i in &items {
                                ui.label(
                                    RichText::new(format!("{:>3}", i.position))
                                        .monospace()
                                        .color(pal().muted),
                                );
                                ui.label(&i.series_name);
                                ui.label(format!("#{}", i.number));
                                ui.label(RichText::new(&i.status).color(status_color(&i.status)));
                                if let Some(b) = i.book_id {
                                    if small_dex_button(ui, t("book.read")).clicked() {
                                        let ctx = ui.ctx().clone();
                                        app.open_reader(&ctx, b);
                                    }
                                } else {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    });
}

fn activity(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    ui.horizontal(|ui| {
        ui.label(RichText::new(t("dl.manual_pp")).strong().color(pal().text));
        ui.add(
            egui::TextEdit::singleline(&mut app.dl.pp_path)
                .hint_text(t("dl.pp_hint"))
                .desired_width(360.0),
        );
        if dex_button(ui, "📁").clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                app.dl.pp_path = p.to_string_lossy().to_string();
            }
        }
        if dex_button(ui, t("dl.pp_run")).clicked() && !app.dl.pp_path.is_empty() {
            let id = crate::tasks::post_process(&core, std::path::PathBuf::from(&app.dl.pp_path));
            app.queued(id, "Post-processing");
        }
        if dex_button(ui, t("dl.check_clients")).clicked() {
            let id = crate::tasks::poll_downloads(&core);
            app.queued(id, "Checking download clients");
        }
    });
    // The built-in torrent client: a magnet link or a .torrent file.
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("dl.torrent_add"))
                .strong()
                .color(pal().text),
        );
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.dl.torrent_link)
                .hint_text(t("dl.torrent_hint"))
                .desired_width(360.0),
        );
        let go = dex_button(ui, t("dl.torrent_add_btn")).clicked()
            || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if go && !app.dl.torrent_link.trim().is_empty() {
            let link = app.dl.torrent_link.trim().to_string();
            match crate::tasks::add_torrent(
                &core,
                crate::downloader::torrent::Source::Link(link),
                "",
            ) {
                Ok((_, id)) => {
                    app.dl.torrent_link.clear();
                    app.queued(id, "Adding the torrent");
                }
                Err(e) => app.toast_err(e),
            }
        }
        if dex_button(ui, t("dl.torrent_file")).clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Torrent", &["torrent"])
                .pick_file()
            {
                let label = p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| {
                    crate::tasks::add_torrent(
                        &core,
                        crate::downloader::torrent::Source::File(b),
                        &label,
                    )
                }) {
                    Ok((_, id)) => app.queued(id, "Adding the torrent"),
                    Err(e) => app.toast_err(e),
                }
            }
        }
    });
    if core.settings().torrent_enabled {
        muted(
            ui,
            &t("dl.torrent_note").replace(
                "{folder}",
                &crate::downloader::torrent::download_dir(&core).to_string_lossy(),
            ),
        );
    }
    ui.add_space(8.0);
    let mut live = false;
    ui.columns(2, |cols| {
        cols[0].label(RichText::new(t("dl.queue")).strong().color(pal().text));
        egui::ScrollArea::vertical()
            .id_salt("dlq")
            .auto_shrink([false, false])
            .show(&mut cols[0], |ui| {
                for d in app.dl.downloads.as_array().cloned().unwrap_or_default() {
                    let status = d["status"].as_str().unwrap_or("").to_string();
                    egui::Frame::NONE
                        .fill(pal().card)
                        .corner_radius(6)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&status).color(status_color(&status)).strong(),
                                );
                                ui.label(
                                    RichText::new(d["title"].as_str().unwrap_or(""))
                                        .strong()
                                        .color(pal().text),
                                );
                            });
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {} · {}",
                                    d["indexer"].as_str().unwrap_or(""),
                                    d["kind"].as_str().unwrap_or(""),
                                    crate::repo::human_size(d["size"].as_i64().unwrap_or(0)),
                                    d["updated_at"].as_str().unwrap_or("")
                                ))
                                .color(pal().muted)
                                .size(12.0),
                            );
                            let msg = d["message"].as_str().unwrap_or("");
                            if !msg.is_empty() {
                                ui.label(RichText::new(msg).size(12.0).color(pal().muted));
                            }
                            let did = d["id"].as_i64().unwrap_or(0);
                            let reference = d["client_ref"].as_str().unwrap_or("");
                            let builtin = crate::downloader::torrent::hash_of(reference).is_some()
                                || (reference.is_empty()
                                    && status == "Snatched"
                                    && d["indexer"].as_str()
                                        == Some(crate::downloader::torrent::MANUAL));
                            if let Some(tor) =
                                crate::downloader::torrent::info_for_reference(reference)
                            {
                                if matches!(status.as_str(), "Snatched" | "Downloading" | "Seeding")
                                {
                                    live = true;
                                    ui.add(
                                        egui::ProgressBar::new(tor.progress)
                                            .fill(pal().accent)
                                            .desired_height(10.0),
                                    );
                                    ui.label(
                                        RichText::new(crate::downloader::torrent::summary(&tor))
                                            .size(12.0)
                                            .color(pal().muted),
                                    );
                                }
                                if matches!(status.as_str(), "Snatched" | "Downloading") {
                                    let paused = tor.state == "paused";
                                    if small_dex_button(
                                        ui,
                                        if paused {
                                            t("dl.torrent_resume")
                                        } else {
                                            t("dl.torrent_pause")
                                        },
                                    )
                                    .clicked()
                                    {
                                        match crate::downloader::torrent::set_paused(
                                            &core, did, !paused,
                                        ) {
                                            Ok(_) => {}
                                            Err(e) => app.toast_err(e),
                                        }
                                    }
                                }
                            } else if builtin && status == "Snatched" {
                                live = true;
                            }
                            if builtin
                                && matches!(status.as_str(), "Snatched" | "Downloading" | "Seeding")
                            {
                                if small_dex_button(ui, t("dl.torrent_remove"))
                                    .on_hover_text(t("dl.torrent_remove_help"))
                                    .clicked()
                                {
                                    match crate::downloader::torrent::remove_download(
                                        &core, did, true,
                                    ) {
                                        Ok(m) => app.toast(m),
                                        Err(e) => app.toast_err(e),
                                    }
                                }
                            } else if status == "Snatched" || status == "Downloading" {
                                if small_dex_button(ui, t("dl.mark_failed")).clicked() {
                                    crate::downloader::handle_failure(
                                        &core,
                                        did,
                                        "Marked as failed by you",
                                    );
                                }
                            }
                        });
                    ui.add_space(4.0);
                }
                if app
                    .dl
                    .downloads
                    .as_array()
                    .map(|a| a.is_empty())
                    .unwrap_or(true)
                {
                    muted(ui, t("dl.no_downloads"));
                }
            });
        cols[1].label(RichText::new(t("dl.history")).strong().color(pal().text));
        egui::ScrollArea::vertical()
            .id_salt("dlh")
            .auto_shrink([false, false])
            .show(&mut cols[1], |ui| {
                for h in &app.dl.history {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(h.at.get(..16).unwrap_or(&h.at).replace('T', " "))
                                .monospace()
                                .size(12.0)
                                .color(pal().muted),
                        );
                        ui.label(RichText::new(&h.event).color(status_color(&h.event)));
                        ui.label(&h.message);
                    });
                }
            });
    });
    if live {
        // Keep the progress bars moving.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
    }
}

fn add(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.dl.query)
                .hint_text(t("dl.add_hint"))
                .desired_width(320.0),
        );
        let go = dex_button(ui, t("action.search")).clicked()
            || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if go && app.dl.pending.is_none() && !app.dl.query.trim().is_empty() {
            let q = app.dl.query.clone();
            let c = core.clone();
            app.dl.pending = Some(Pending::spawn(ui.ctx(), move || {
                crate::metadata::comicvine::ComicVine::from_settings(&c.db, &c.settings())?
                    .search_volumes(&q)
            }));
        }
        if app.dl.pending.is_some() {
            ui.spinner();
        }
    });
    ui.horizontal(|ui| {
        ui.label(t("dl.want_mode"));
        let modes = [t("dl.want_all"), t("dl.want_future"), t("dl.want_none")];
        egui::ComboBox::from_id_salt("want")
            .selected_text(modes[app.dl.want])
            .show_ui(ui, |ui| {
                for (i, m) in modes.iter().enumerate() {
                    ui.selectable_value(&mut app.dl.want, i, *m);
                }
            });
        ui.label(t("dl.type"));
        let kinds = ["Issues", "TPB / trade paperback", "GN / graphic novel"];
        egui::ComboBox::from_id_salt("kind")
            .selected_text(kinds[app.dl.kind])
            .show_ui(ui, |ui| {
                for (i, m) in kinds.iter().enumerate() {
                    ui.selectable_value(&mut app.dl.kind, i, *m);
                }
            });
    });
    ui.add_space(6.0);
    let results = app.dl.results.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for v in results {
                egui::Frame::NONE
                    .fill(pal().card)
                    .corner_radius(8)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        v.name,
                                        v.start_year
                                            .map(|y| y.to_string())
                                            .unwrap_or_else(|| "?".into())
                                    ))
                                    .strong()
                                    .color(pal().text)
                                    .size(16.0),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} issues · ComicVine {}",
                                        v.publisher,
                                        v.count_of_issues.unwrap_or(0),
                                        v.id
                                    ))
                                    .color(pal().muted),
                                );
                                if !v.description.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            v.description.chars().take(260).collect::<String>(),
                                        )
                                        .size(12.5),
                                    );
                                }
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if primary_button(ui, t("dl.watch_series")).clicked() {
                                        let want = [
                                            WantMode::AllMissing,
                                            WantMode::FutureOnly,
                                            WantMode::Keep,
                                        ][app.dl.want];
                                        let kind = ["ongoing", "tpb", "gn"][app.dl.kind];
                                        let c2 = crate::tasks::core_arc(&core);
                                        let vol = v.clone();
                                        let id = core.jobs.submit(
                                            format!("watch:{}", v.id),
                                            "Watchlist",
                                            format!("Watch {}", v.name),
                                            crate::jobs::Priority::High,
                                            move |_| {
                                                watch::watch_volume(&c2, &vol, kind, want)
                                                    .map(|_| format!("Now watching {}", vol.name))
                                            },
                                        );
                                        app.queued(id, "Adding to the watchlist");
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(6.0);
            }
        });
}
