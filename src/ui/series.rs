//! Series and book detail pages, with metadata editing and per-item actions.

use super::home::book_info;
use super::widgets::*;
use super::{App, Confirm, ConfirmAction, Page};
use crate::i18n::t;
use crate::metadata::comicvine::CvVolume;
use crate::models::*;
use egui::{RichText, Vec2};

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Tab {
    #[default]
    Books,
    Issues,
    Edit,
}

#[derive(Default)]
pub struct State {
    pub dirty: bool,
    loaded: Option<i64>,
    series: Option<Series>,
    books: Vec<BookCard>,
    issues: Vec<Issue>,
    read_count: i64,
    tab: Tab,
    edit: Option<Series>,
    collection_pick: Option<i64>,
    new_collection: String,
    cv_query: String,
    cv_results: Vec<CvVolume>,
    cv_pending: Option<Pending<Vec<CvVolume>>>,
    cv_open: bool,
    book_loaded: Option<i64>,
    book: Option<BookCard>,
    book_edit: Option<Book>,
    readlist_pick: Option<i64>,
}

fn cover(ui: &mut egui::Ui, app: &mut App, key: ThumbKey, title: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(200.0, 300.0), egui::Sense::hover());
    match app.thumbs.get(key) {
        Some(tex) => paint_cover(ui, &tex, rect),
        None => {
            ui.painter().rect_filled(rect, 6, pal().card);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                title.chars().take(1).collect::<String>(),
                egui::FontId::proportional(60.0),
                pal().muted,
            );
        }
    }
}

fn text_row(ui: &mut egui::Ui, label: &str, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    ui.label(RichText::new(label).color(pal().muted));
    ui.label(value);
    ui.end_row();
}

fn edit_field(ui: &mut egui::Ui, label: &str, v: &mut String, multiline: bool) {
    ui.label(label);
    if multiline {
        ui.add(
            egui::TextEdit::multiline(v)
                .desired_rows(4)
                .desired_width(520.0),
        );
    } else {
        ui.add(egui::TextEdit::singleline(v).desired_width(520.0));
    }
    ui.end_row();
}

fn opt_num(ui: &mut egui::Ui, label: &str, v: &mut Option<i64>) {
    ui.label(label);
    let mut s = v.map(|x| x.to_string()).unwrap_or_default();
    if ui
        .add(egui::TextEdit::singleline(&mut s).desired_width(120.0))
        .changed()
    {
        *v = s.trim().parse().ok();
    }
    ui.end_row();
}

fn load_series(app: &mut App, id: i64) {
    let st = &mut app.series;
    // A series the user's limits or rules hide is treated as missing.
    st.series = crate::repo::series(&app.core.db, id)
        .ok()
        .flatten()
        .filter(|_| crate::repo::series_visible(&app.core.db, &app.access, id));
    st.books = crate::repo::list_books(
        &app.core.db,
        &app.access,
        &crate::repo::BookFilter {
            series_id: Some(id),
            ..Default::default()
        },
        0,
        100000,
    )
    .map(|x| x.0)
    .unwrap_or_default();
    st.read_count = st
        .books
        .iter()
        .filter(|b| b.progress.as_ref().map(|p| p.completed).unwrap_or(false))
        .count() as i64;
    st.issues = crate::repo::issues_for_series(&app.core.db, id);
    if st.loaded != Some(id) {
        st.tab = Tab::Books;
        st.edit = None;
        st.cv_open = false;
        st.cv_results.clear();
        st.cv_query = st
            .series
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default();
    }
    st.loaded = Some(id);
    st.dirty = false;
}

pub fn show_series(app: &mut App, ui: &mut egui::Ui, id: i64) {
    if app.series.dirty || app.series.loaded != Some(id) {
        load_series(app, id);
    }
    let Some(s) = app.series.series.clone() else {
        muted(ui, t("series.gone"));
        return;
    };
    if let Some(p) = &app.series.cv_pending {
        if let Some(r) = p.take() {
            app.series.cv_pending = None;
            match r {
                Ok(v) => app.series.cv_results = v,
                Err(e) => app.toast_err(e),
            }
        }
    }
    let ctx = ui.ctx().clone();
    let core = app.core.clone();
    egui::ScrollArea::vertical()
        .id_salt("series-page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let cover_book = s
                    .cover_book_id
                    .or(app.series.books.first().map(|b| b.book.id));
                // When rules hide the book the series picture comes from, show the first visible book.
                let key = match (app.access.has_rules(), cover_book) {
                    (true, Some(c)) if !app.series.books.iter().any(|b| b.book.id == c) => app
                        .series
                        .books
                        .first()
                        .map(|b| ThumbKey::Book(b.book.id))
                        .unwrap_or(ThumbKey::Series(s.id, None)),
                    _ => ThumbKey::Series(s.id, cover_book),
                };
                cover(ui, app, key, &s.name);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&s.name)
                                .font(crate::ui::widgets::display_font(30.0))
                                .color(pal().text),
                        );
                        if let Some(y) = s.year {
                            ui.label(
                                RichText::new(format!("({y})"))
                                    .size(20.0)
                                    .color(pal().muted),
                            );
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if !s.publisher.is_empty() {
                            ui.label(RichText::new(&s.publisher).color(pal().accent));
                        }
                        let kind = match s.series_type.as_str() {
                            "tpb" => "TPB",
                            "gn" => "Graphic novel",
                            "oneshot" => "One-shot",
                            _ => "Issues",
                        };
                        ui.label(RichText::new(kind).color(pal().muted));
                        ui.label(
                            RichText::new(format!(
                                "· {} {} · {} {}",
                                s.book_count,
                                t("stats.books"),
                                app.series.read_count,
                                t("series.read")
                            ))
                            .color(pal().muted),
                        );
                        if s.monitored {
                            ui.label(
                                RichText::new(if s.paused {
                                    t("series.paused")
                                } else {
                                    t("series.watched")
                                })
                                .color(if s.paused {
                                    pal().muted
                                } else {
                                    pal().good
                                }),
                            );
                        }
                        if let Some(a) = s.age_rating {
                            ui.label(RichText::new(format!("{a}+")).color(pal().muted));
                        }
                        if s.reading_direction == "rtl" {
                            ui.label(RichText::new(t("series.rtl")).color(pal().muted));
                        }
                    });
                    if !s.summary.is_empty() {
                        ui.add_space(4.0);
                        ui.set_max_width(780.0);
                        ui.label(&s.summary);
                    }
                    ui.horizontal_wrapped(|ui| {
                        for g in split_list(&s.genres)
                            .iter()
                            .chain(split_list(&s.tags).iter())
                        {
                            if chip(ui, g, false).clicked() {
                                app.browse.filter = crate::repo::SeriesFilter {
                                    genre: if s.genres.contains(g.as_str()) {
                                        g.clone()
                                    } else {
                                        String::new()
                                    },
                                    tag: if s.genres.contains(g.as_str()) {
                                        String::new()
                                    } else {
                                        g.clone()
                                    },
                                    ..Default::default()
                                };
                                app.browse.dirty = true;
                                app.go(Page::Browse);
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if primary_button(ui, &format!("▶ {}", t("series.continue"))).clicked() {
                            if let Some(b) =
                                crate::repo::next_book_in_series(&core.db, &app.access, s.id)
                            {
                                app.open_reader(&ctx, b.book.id);
                            }
                        }
                        if dex_button(ui, t("series.mark_read")).clicked() {
                            let r = crate::repo::mark_series(&core.db, &app.access, s.id, true)
                                .map(|_| "Marked as read");
                            app.report(r);
                        }
                        if dex_button(ui, t("series.mark_unread")).clicked() {
                            let r = crate::repo::mark_series(&core.db, &app.access, s.id, false)
                                .map(|_| "Marked as unread");
                            app.report(r);
                        }
                        if dex_button(ui, t("series.download")).clicked() {
                            if let Some(dir) = rfd::FileDialog::new()
                                .set_title(t("series.download"))
                                .pick_folder()
                            {
                                let books: Vec<Book> =
                                    app.series.books.iter().map(|b| b.book.clone()).collect();
                                let id = copy_books_job(&core, &s.name, books, dir);
                                app.queued(id, "Copying the series");
                            }
                        }
                        // Collections
                        let cols = crate::repo::collections_for(&core.db, &app.access);
                        let mine = crate::repo::collections_of_series(&core.db, s.id);
                        dex_menu(
                            ui,
                            DexButton::outline(format!("⭐ {}", t("series.collections"))),
                            |ui| {
                                for c in &cols {
                                    let mut inside = mine.contains(&c.id);
                                    if ui.checkbox(&mut inside, &c.name).changed()
                                        && app.user.is_admin
                                    {
                                        let _ = if inside {
                                            crate::repo::add_to_collection(&core.db, c.id, s.id)
                                        } else {
                                            crate::repo::remove_from_collection(
                                                &core.db, c.id, s.id,
                                            )
                                        };
                                    }
                                }
                                if app.user.is_admin {
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut app.series.new_collection,
                                            )
                                            .hint_text(t("lists.new_collection"))
                                            .desired_width(150.0),
                                        );
                                        if dex_button(ui, "+").clicked() {
                                            match crate::repo::create_collection(
                                                &core.db,
                                                &app.series.new_collection,
                                            ) {
                                                Ok(cid) => {
                                                    let _ = crate::repo::add_to_collection(
                                                        &core.db, cid, s.id,
                                                    );
                                                    app.series.new_collection.clear();
                                                }
                                                Err(e) => app.toast_err(e),
                                            }
                                        }
                                    });
                                }
                            },
                        );
                        if app.user.is_admin {
                            admin_series_menu(app, ui, &s);
                        }
                    });
                });
            });
            if app.series.cv_open {
                ui.add_space(8.0);
                frame_panel().show(ui, |ui| cv_link_panel(app, ui, &s));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (Tab::Books, t("series.tab.books")),
                    (Tab::Issues, t("series.tab.issues")),
                    (Tab::Edit, t("series.tab.edit")),
                ] {
                    if tab == Tab::Issues
                        && s.comicvine_id.is_none()
                        && app.series.issues.is_empty()
                    {
                        continue;
                    }
                    if tab == Tab::Edit && !app.user.is_admin {
                        continue;
                    }
                    if chip(ui, label, app.series.tab == tab).clicked() {
                        app.series.tab = tab;
                        if tab == Tab::Edit {
                            app.series.edit = Some(s.clone());
                        }
                    }
                }
            });
            ui.add_space(6.0);
            match app.series.tab {
                Tab::Books => {
                    let books = std::mem::take(&mut app.series.books);
                    let (main, annuals): (Vec<&BookCard>, Vec<&BookCard>) =
                        books.iter().partition(|b| !b.book.is_annual);
                    let mut open = None;
                    let mut read = None;
                    book_wrap(ui, app, &main, &mut open, &mut read);
                    if !annuals.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(t("series.annuals"))
                                .size(17.0)
                                .strong()
                                .color(pal().text),
                        );
                        book_wrap(ui, app, &annuals, &mut open, &mut read);
                    }
                    app.series.books = books;
                    if let Some(b) = open {
                        app.go(Page::Book(b));
                    }
                    if let Some(b) = read {
                        app.open_reader(&ctx, b);
                    }
                }
                Tab::Issues => issues_table(app, ui),
                Tab::Edit => edit_series(app, ui),
            }
        });
}

fn book_wrap(
    ui: &mut egui::Ui,
    app: &mut App,
    books: &[&BookCard],
    open: &mut Option<i64>,
    read: &mut Option<i64>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(18.0, 18.0);
        for b in books {
            let mut info = book_info(b);
            let sub = b.book.display_title();
            info.title = &sub;
            info.subtitle = "";
            let r = card(ui, &mut app.thumbs, &info);
            if r.clicked() {
                *open = Some(b.book.id);
            }
            if r.double_clicked() {
                *read = Some(b.book.id);
            }
            r.context_menu(|ui| {
                if ui.button(t("book.read")).clicked() {
                    *read = Some(b.book.id);
                    ui.close();
                }
                if ui.button(t("book.details")).clicked() {
                    *open = Some(b.book.id);
                    ui.close();
                }
            });
        }
    });
}

fn admin_series_menu(app: &mut App, ui: &mut egui::Ui, s: &Series) {
    let core = app.core.clone();
    dex_menu(
        ui,
        DexButton::outline(format!("⚙ {}", t("series.manage"))),
        |ui| {
            if s.monitored {
                if ui
                    .button(if s.paused {
                        t("series.resume")
                    } else {
                        t("series.pause")
                    })
                    .clicked()
                {
                    let _ = core.db.with(|c| {
                        c.execute(
                            "UPDATE series SET paused=?2 WHERE id=?1",
                            rusqlite::params![s.id, !s.paused],
                        )
                    });
                    crate::db::bump_version();
                    ui.close();
                }
                if ui.button(t("series.unwatch")).clicked() {
                    let _ = core
                        .db
                        .with(|c| c.execute("UPDATE series SET monitored=0 WHERE id=?1", [s.id]));
                    crate::db::bump_version();
                    ui.close();
                }
            } else if s.comicvine_id.is_some() && ui.button(t("series.watch")).clicked() {
                let _ = core.db.with(|c| {
                    c.execute(
                        "UPDATE series SET monitored=1, paused=0 WHERE id=?1",
                        [s.id],
                    )
                });
                crate::db::bump_version();
                ui.close();
            }
            if s.comicvine_id.is_some() && ui.button(t("series.refresh")).clicked() {
                let id = crate::tasks::refresh_series(&core, s.id);
                app.queued(id, "Refreshing from ComicVine");
                ui.close();
            }
            if ui.button(t("series.link_cv")).clicked() {
                app.series.cv_open = true;
                ui.close();
            }
            if core.settings().gcd_enabled && ui.button(t("series.gcd")).clicked() {
                let c = crate::tasks::core_arc(&core);
                let sid = s.id;
                let id = core.jobs.submit(
                    format!("gcd:{sid}"),
                    "Metadata",
                    "Look up comics.org",
                    crate::jobs::Priority::High,
                    move |_| crate::metadata::gcd::fill_series(&c, sid),
                );
                app.queued(id, "comics.org lookup");
                ui.close();
            }
            ui.separator();
            if ui.button(t("series.rollup")).clicked() {
                let r = crate::metadata::roll_up_series(&core.db, s.id, true)
                    .map(|_| "Copied book details up to the series");
                app.report(r);
                ui.close();
            }
            if ui.button(t("series.tag_all")).clicked() {
                let ids: Vec<i64> = app.series.books.iter().map(|b| b.book.id).collect();
                app.confirm = Some(Confirm {
                    title: t("series.tag_all").into(),
                    body: t("confirm.tag").into(),
                    button: t("action.write").into(),
                    action: ConfirmAction::MetaTag(ids),
                });
                ui.close();
            }
            if ui.button(t("series.write_json")).clicked() {
                let r = crate::maintenance::require_file_changes(&core)
                    .and_then(|_| {
                        crate::metadata::seriesjson::write(std::path::Path::new(&s.folder_path), s)
                    })
                    .map(|_| "Wrote series.json");
                app.report(r);
                ui.close();
            }
            if ui.button(t("series.import_files")).clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter(
                        "Comics",
                        &["cbz", "cbr", "zip", "rar", "pdf", "epub", "mobi"],
                    )
                    .pick_files()
                {
                    let r = crate::downloader::postprocess::import_into_series(
                        &core, &files, s.id, true, false,
                    );
                    app.report(r);
                }
                ui.close();
            }
            if ui.button(t("series.thumbs")).clicked() {
                let id = crate::tasks::regenerate_thumbnails(&core, Some(s.id));
                app.thumbs.invalidate();
                app.queued(id, "Thumbnails");
                ui.close();
            }
        },
    );
}

fn cv_link_panel(app: &mut App, ui: &mut egui::Ui, s: &Series) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("series.link_cv"))
                .strong()
                .color(pal().text),
        );
        ui.add(egui::TextEdit::singleline(&mut app.series.cv_query).desired_width(260.0));
        if dex_button(ui, t("action.search")).clicked() && app.series.cv_pending.is_none() {
            let core = app.core.clone();
            let q = app.series.cv_query.clone();
            app.series.cv_pending = Some(Pending::spawn(ui.ctx(), move || {
                crate::metadata::comicvine::ComicVine::from_settings(&core.db, &core.settings())?
                    .search_volumes(&q)
            }));
        }
        if app.series.cv_pending.is_some() {
            ui.spinner();
        }
        if dex_button(ui, t("action.close")).clicked() {
            app.series.cv_open = false;
        }
    });
    let mut chosen = None;
    egui::Grid::new("cvres")
        .striped(true)
        .num_columns(5)
        .show(ui, |ui| {
            for v in &app.series.cv_results {
                ui.label(&v.name);
                ui.label(v.start_year.map(|y| y.to_string()).unwrap_or_default());
                ui.label(&v.publisher);
                ui.label(format!("{} issues", v.count_of_issues.unwrap_or(0)));
                if dex_button(ui, t("series.link_watch")).clicked() {
                    chosen = Some(v.clone());
                }
                ui.end_row();
            }
        });
    if let Some(v) = chosen {
        let core = app.core.clone();
        let sid = s.id;
        let _ = core.db.with(|c| {
            c.execute(
                "UPDATE series SET comicvine_id=?2 WHERE id=?1",
                rusqlite::params![sid, v.id],
            )
        });
        let id = core.jobs.submit(
            format!("watch:{}", v.id),
            "Watchlist",
            format!("Watch {}", v.name),
            crate::jobs::Priority::High,
            {
                let core = crate::tasks::core_arc(&core);
                move |_| {
                    crate::downloader::watch::watch_volume(
                        &core,
                        &v,
                        "ongoing",
                        crate::downloader::watch::WantMode::Keep,
                    )
                    .map(|_| format!("Now watching {}", v.name))
                }
            },
        );
        app.series.cv_open = false;
        app.queued(id, "Linking to ComicVine");
    }
}

fn issues_table(app: &mut App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    if app.series.issues.is_empty() {
        muted(ui, t("series.no_issues"));
        return;
    }
    let have = app
        .series
        .issues
        .iter()
        .filter(|i| i.book_id.is_some())
        .count();
    ui.label(
        RichText::new(format!(
            "{have} / {} {}",
            app.series.issues.len(),
            t("series.issues_owned")
        ))
        .color(pal().muted),
    );
    let issues = app.series.issues.clone();
    egui::Grid::new("issues")
        .striped(true)
        .num_columns(6)
        .min_col_width(60.0)
        .show(ui, |ui| {
            for h in ["#", t("col.title"), t("col.date"), t("col.status"), "", ""] {
                ui.label(RichText::new(h).color(pal().muted));
            }
            ui.end_row();
            for i in &issues {
                ui.label(if i.is_annual {
                    format!("Annual {}", i.number)
                } else {
                    i.number.clone()
                });
                ui.label(&i.title);
                ui.label(if i.store_date.is_empty() {
                    &i.cover_date
                } else {
                    &i.store_date
                });
                ui.label(RichText::new(&i.status).color(status_color(&i.status)));
                ui.horizontal(|ui| {
                    if i.book_id.is_none()
                        && i.status != "Wanted"
                        && small_dex_button(ui, t("issue.want")).clicked()
                    {
                        let _ = crate::repo::set_issue_status(&core.db, i.id, "Wanted");
                    }
                    if i.status == "Wanted" && small_dex_button(ui, t("issue.skip")).clicked() {
                        let _ = crate::repo::set_issue_status(&core.db, i.id, "Skipped");
                    }
                    if i.book_id.is_none() && small_dex_button(ui, t("issue.search")).clicked() {
                        let id = crate::tasks::search_issue(&core, i.id);
                        app.queued(id, "Search");
                    }
                });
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
}

fn edit_series(app: &mut App, ui: &mut egui::Ui) {
    let Some(e) = app.series.edit.as_mut() else {
        return;
    };
    egui::Grid::new("edit-series")
        .num_columns(2)
        .spacing([14.0, 8.0])
        .show(ui, |ui| {
            edit_field(ui, t("field.name"), &mut e.name, false);
            edit_field(ui, t("field.sort_name"), &mut e.sort_name, false);
            opt_num(ui, t("field.year"), &mut e.year);
            opt_num(ui, t("field.volume"), &mut e.volume);
            edit_field(ui, t("field.publisher"), &mut e.publisher, false);
            edit_field(ui, t("field.status"), &mut e.status, false);
            edit_field(ui, t("field.summary"), &mut e.summary, true);
            edit_field(ui, t("field.genres"), &mut e.genres, false);
            edit_field(ui, t("field.tags"), &mut e.tags, false);
            edit_field(ui, t("field.labels"), &mut e.labels, false);
            edit_field(ui, t("field.language"), &mut e.language, false);
            opt_num(ui, t("field.age_rating"), &mut e.age_rating);
            opt_num(ui, t("field.total"), &mut e.total_issues);
            ui.label(t("field.direction"));
            egui::ComboBox::from_id_salt("dir")
                .selected_text(match e.reading_direction.as_str() {
                    "rtl" => "Right to left",
                    "ltr" => "Left to right",
                    "webtoon" => "Webtoon",
                    _ => "Automatic",
                })
                .show_ui(ui, |ui| {
                    for (v, l) in [
                        ("", "Automatic"),
                        ("ltr", "Left to right"),
                        ("rtl", "Right to left"),
                        ("webtoon", "Webtoon"),
                    ] {
                        if ui.selectable_label(e.reading_direction == v, l).clicked() {
                            e.reading_direction = v.into();
                        }
                    }
                });
            ui.end_row();
            ui.label(t("field.type"));
            egui::ComboBox::from_id_salt("stype")
                .selected_text(e.series_type.clone())
                .show_ui(ui, |ui| {
                    for v in ["ongoing", "tpb", "gn", "oneshot"] {
                        if ui.selectable_label(e.series_type == v, v).clicked() {
                            e.series_type = v.into();
                        }
                    }
                });
            ui.end_row();
            let mut cv = e.comicvine_id.clone().unwrap_or_default();
            ui.label("ComicVine ID");
            if ui
                .add(egui::TextEdit::singleline(&mut cv).desired_width(160.0))
                .changed()
            {
                e.comicvine_id = Some(cv.trim().to_string()).filter(|s| !s.is_empty());
            }
            ui.end_row();
            ui.label(t("field.lock"));
            ui.checkbox(&mut e.locked, t("field.lock_help"));
            ui.end_row();
        });
    ui.horizontal(|ui| {
        if primary_button(ui, t("action.save")).clicked() {
            let e = app.series.edit.clone().unwrap();
            let r = crate::metadata::save_series_metadata(&app.core.db, &e).map(|_| "Saved");
            app.report(r);
            app.series.tab = Tab::Books;
        }
        if dex_button(ui, t("action.cancel")).clicked() {
            app.series.tab = Tab::Books;
        }
    });
}

pub fn copy_books_job(
    core: &crate::ctx::CoreRef,
    name: &str,
    books: Vec<Book>,
    dir: std::path::PathBuf,
) -> Option<u64> {
    let title = format!("Copy {name}");
    core.jobs.submit(
        format!("copy:{name}:{}", dir.display()),
        "Download",
        title,
        crate::jobs::Priority::Normal,
        move |job| {
            for (i, b) in books.iter().enumerate() {
                job.check()?;
                job.progress(i, books.len());
                std::fs::copy(&b.path, dir.join(&b.file_name))
                    .map_err(|e| format!("Couldn't copy {}: {e}", b.file_name))?;
            }
            Ok(format!("Copied {} books to {}", books.len(), dir.display()))
        },
    )
}

// ------------------------------------------------------------------ book page

pub fn show_book(app: &mut App, ui: &mut egui::Ui, id: i64) {
    if app.series.book_loaded != Some(id) || app.series.dirty {
        app.series.book = crate::repo::book_card_by_id(&app.core.db, &app.access, id);
        app.series.book_loaded = Some(id);
        app.series.book_edit = None;
    }
    let Some(c) = app.series.book.clone() else {
        muted(ui, t("book.gone"));
        return;
    };
    let b = &c.book;
    let core = app.core.clone();
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical()
        .id_salt("book-page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                cover(ui, app, ThumbKey::Book(b.id), &c.series_name);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    if ui
                        .add(DexButton::outline(format!("‹ {}", c.series_name)).small())
                        .on_hover_text(t("book.open_series"))
                        .clicked()
                    {
                        app.go(Page::Series(b.series_id));
                    }
                    ui.label(
                        RichText::new(b.display_title())
                            .size(24.0)
                            .strong()
                            .color(pal().text),
                    );
                    if let Some(p) = &c.progress {
                        let txt = if p.completed {
                            t("book.finished").to_string()
                        } else {
                            format!("{} {} / {}", t("book.on_page"), p.page + 1, b.page_count)
                        };
                        ui.label(RichText::new(txt).color(if p.completed {
                            pal().good
                        } else {
                            pal().accent
                        }));
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        let label = if c
                            .progress
                            .as_ref()
                            .map(|p| p.page > 0 && !p.completed)
                            .unwrap_or(false)
                        {
                            t("book.continue")
                        } else {
                            t("book.read")
                        };
                        if primary_button(ui, &format!("▶ {label}")).clicked() {
                            app.open_reader(&ctx, b.id);
                        }
                        let done = c.progress.as_ref().map(|p| p.completed).unwrap_or(false);
                        if dex_button(
                            ui,
                            if done {
                                t("book.mark_unread")
                            } else {
                                t("book.mark_read")
                            },
                        )
                        .clicked()
                        {
                            let r = if done {
                                crate::repo::clear_progress(&core.db, app.user.id, b.id)
                            } else {
                                crate::repo::set_progress(
                                    &core.db,
                                    app.user.id,
                                    b.id,
                                    b.page_count - 1,
                                    true,
                                    "",
                                    "desktop",
                                )
                            };
                            app.report(r.map(|_| "Updated"));
                        }
                        if dex_button(ui, t("book.save_copy")).clicked() {
                            if let Some(dest) = rfd::FileDialog::new()
                                .set_file_name(&b.file_name)
                                .save_file()
                            {
                                let r = std::fs::copy(&b.path, &dest)
                                    .map(|_| format!("Saved a copy to {}", dest.display()));
                                app.report(r);
                            }
                        }
                        let lists = crate::repo::readlists_for(&core.db, &app.access);
                        dex_menu(
                            ui,
                            DexButton::outline(format!("📑 {}", t("book.add_readlist"))),
                            |ui| {
                                for l in &lists {
                                    if ui.button(&l.name).clicked() {
                                        let r = crate::repo::add_to_readlist(&core.db, l.id, b.id)
                                            .map(|_| format!("Added to {}", l.name));
                                        app.report(r);
                                        ui.close();
                                    }
                                }
                                if lists.is_empty() {
                                    ui.label(t("lists.none"));
                                }
                            },
                        );
                        if let Some(prev) =
                            crate::repo::adjacent_book(&core.db, &app.access, b, false)
                        {
                            if dex_button(ui, format!("◀ {}", t("book.previous"))).clicked() {
                                app.page = Page::Book(prev.id);
                            }
                        }
                        if let Some(next) =
                            crate::repo::adjacent_book(&core.db, &app.access, b, true)
                        {
                            if dex_button(ui, format!("{} ▶", t("book.next"))).clicked() {
                                app.page = Page::Book(next.id);
                            }
                        }
                    });
                    if app.user.is_admin {
                        ui.horizontal_wrapped(|ui| {
                            if dex_button(ui, t("book.edit")).clicked() {
                                app.series.book_edit = Some(b.clone());
                            }
                            if dex_button(ui, t("book.use_cover")).clicked() {
                                let _ = core.db.with(|db| {
                                    db.execute(
                                        "UPDATE series SET cover_book_id=?2 WHERE id=?1",
                                        [b.series_id, b.id],
                                    )
                                });
                                let _ = std::fs::remove_file(crate::imaging::series_thumb_path(
                                    &core.data_dir,
                                    b.series_id,
                                ));
                                app.thumbs.invalidate();
                                crate::db::bump_version();
                                app.toast("This book's cover now represents the series");
                            }
                            if matches!(b.format.as_str(), "cbz" | "cbr")
                                && dex_button(ui, t("book.tag")).clicked()
                            {
                                app.confirm = Some(Confirm {
                                    title: t("book.tag").into(),
                                    body: t("confirm.tag").into(),
                                    button: t("action.write").into(),
                                    action: ConfirmAction::MetaTag(vec![b.id]),
                                });
                            }
                            if b.format == "cbr" && dex_button(ui, t("book.convert")).clicked() {
                                let r = crate::maintenance::convert_book_to_cbz(&core, b.id);
                                app.report(r);
                            }
                            if dex_button(ui, t("book.isbn")).clicked() {
                                let r = crate::formats::open(std::path::Path::new(&b.path))
                                    .and_then(|mut src| {
                                        crate::barcode::find_isbn_in_book(src.as_mut()).ok_or_else(
                                            || {
                                                "No barcode found on the first or last pages"
                                                    .to_string()
                                            },
                                        )
                                    });
                                match r {
                                    Ok(code) => {
                                        let _ = core.db.with(|db| {
                                            db.execute(
                                                "UPDATE books SET isbn=?2 WHERE id=?1",
                                                rusqlite::params![b.id, code],
                                            )
                                        });
                                        crate::db::bump_version();
                                        app.toast(format!("Found ISBN {code}"));
                                    }
                                    Err(e) => app.toast_err(e),
                                }
                            }
                            if ui
                                .add(DexButton::outline(t("book.delete")).text_color(pal().bad))
                                .clicked()
                            {
                                app.confirm = Some(Confirm {
                                    title: t("book.delete").into(),
                                    body: format!(
                                        "{}\n\n{}",
                                        b.file_name,
                                        t("confirm.delete_book")
                                    ),
                                    button: t("action.delete").into(),
                                    action: ConfirmAction::DeleteBook(b.id),
                                });
                            }
                        });
                    }
                    ui.add_space(8.0);
                    if !b.summary.is_empty() {
                        ui.set_max_width(780.0);
                        ui.label(&b.summary);
                        ui.add_space(6.0);
                    }
                    egui::Grid::new("bookmeta")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            text_row(ui, t("field.writers"), &b.writers);
                            text_row(ui, t("field.artists"), &b.artists);
                            text_row(ui, t("field.publisher"), &b.publisher);
                            text_row(ui, t("field.release"), &b.release_date);
                            text_row(ui, t("field.genres"), &b.genres);
                            text_row(ui, t("field.tags"), &b.tags);
                            text_row(ui, t("field.arc"), &b.story_arc);
                            text_row(ui, t("field.characters"), &b.characters);
                            text_row(ui, "ISBN", &b.isbn);
                            text_row(
                                ui,
                                t("field.age_rating"),
                                &b.age_rating.map(|a| format!("{a}+")).unwrap_or_default(),
                            );
                            text_row(
                                ui,
                                t("field.format"),
                                &format!(
                                    "{}{}",
                                    b.format.to_uppercase(),
                                    if b.is_text { " (text)" } else { "" }
                                ),
                            );
                            text_row(ui, t("field.pages"), &b.page_count.to_string());
                            text_row(ui, t("field.size"), &crate::repo::human_size(b.size));
                            if app.user.is_admin {
                                text_row(ui, t("field.file"), &b.path);
                            }
                        });
                });
            });
            if app.series.book_edit.is_some() {
                ui.add_space(10.0);
                frame_panel().show(ui, |ui| edit_book(app, ui));
            }
        });
}

fn edit_book(app: &mut App, ui: &mut egui::Ui) {
    let Some(e) = app.series.book_edit.as_mut() else {
        return;
    };
    ui.label(RichText::new(t("book.edit")).strong().color(pal().text));
    egui::Grid::new("edit-book")
        .num_columns(2)
        .spacing([14.0, 8.0])
        .show(ui, |ui| {
            edit_field(ui, t("field.number"), &mut e.number, false);
            edit_field(ui, t("col.title"), &mut e.title, false);
            edit_field(ui, t("field.summary"), &mut e.summary, true);
            edit_field(ui, t("field.release"), &mut e.release_date, false);
            edit_field(ui, t("field.writers"), &mut e.writers, false);
            edit_field(ui, t("field.artists"), &mut e.artists, false);
            edit_field(ui, t("field.publisher"), &mut e.publisher, false);
            edit_field(ui, t("field.genres"), &mut e.genres, false);
            edit_field(ui, t("field.tags"), &mut e.tags, false);
            edit_field(ui, t("field.arc"), &mut e.story_arc, false);
            edit_field(ui, t("field.characters"), &mut e.characters, false);
            edit_field(ui, "ISBN", &mut e.isbn, false);
            opt_num(ui, t("field.age_rating"), &mut e.age_rating);
            ui.label(t("field.annual"));
            ui.checkbox(&mut e.is_annual, "");
            ui.end_row();
            ui.label(t("field.lock"));
            ui.checkbox(&mut e.locked, t("field.lock_help"));
            ui.end_row();
        });
    ui.horizontal(|ui| {
        if primary_button(ui, t("action.save")).clicked() {
            let e = app.series.book_edit.take().unwrap();
            let r = crate::metadata::save_book_metadata(&app.core.db, &e).map(|_| "Saved");
            app.series.book_loaded = None;
            app.report(r);
        }
        if dex_button(ui, t("action.cancel")).clicked() {
            app.series.book_edit = None;
        }
    });
}
