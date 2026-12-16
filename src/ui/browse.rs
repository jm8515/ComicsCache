//! Browsing series with filters and pagination, and the search results page.

use super::home::{book_info, series_info};
use super::widgets::*;
use super::{App, Page};
use crate::i18n::t;
use crate::models::{BookCard, SeriesCard};
use crate::repo::{BookFilter, Facets, ReadStatus, SeriesFilter, SeriesSort};
use egui::RichText;

pub const PAGE_SIZE: i64 = 120;

pub struct State {
    pub dirty: bool,
    pub filter: SeriesFilter,
    pub page: i64,
    items: Vec<SeriesCard>,
    total: i64,
    books: Vec<BookCard>,
    books_total: i64,
    facets: Option<Facets>,
    last_filter: SeriesFilter,
}

impl Default for State {
    fn default() -> Self {
        State {
            dirty: true,
            filter: SeriesFilter::default(),
            page: 0,
            items: vec![],
            total: 0,
            books: vec![],
            books_total: 0,
            facets: None,
            last_filter: SeriesFilter::default(),
        }
    }
}

fn combo(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    value: &mut String,
    options: &[String],
    width: f32,
) -> bool {
    let mut changed = false;
    let shown = if value.is_empty() {
        label.to_string()
    } else {
        format!("{label}: {value}")
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(width)
        .height(400.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(value.is_empty(), t("filter.any"))
                .clicked()
            {
                value.clear();
                changed = true;
            }
            for o in options {
                if ui.selectable_label(value == o, o).clicked() {
                    *value = o.clone();
                    changed = true;
                }
            }
        });
    changed
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let searching = app.page == Page::Search;
    if app.browse.facets.is_none()
        || app.browse.dirty
            && app
                .browse
                .facets
                .as_ref()
                .map(|f| f.publishers.is_empty())
                .unwrap_or(true)
    {
        app.browse.facets = Some(crate::repo::facets(&app.core.db, &app.access));
    }
    if app.browse.filter != app.browse.last_filter {
        app.browse.page = 0;
        app.browse.dirty = true;
    }
    if app.browse.dirty {
        let st = &mut app.browse;
        st.last_filter = st.filter.clone();
        match crate::repo::list_series(
            &app.core.db,
            &app.access,
            &st.filter,
            st.page * PAGE_SIZE,
            PAGE_SIZE,
        ) {
            Ok((items, total)) => {
                st.items = items;
                st.total = total;
            }
            Err(e) => app.toasts_err_later(e.to_string()),
        }
        let st = &mut app.browse;
        if searching && !st.filter.query.trim().is_empty() {
            if let Ok((b, n)) = crate::repo::list_books(
                &app.core.db,
                &app.access,
                &BookFilter {
                    query: st.filter.query.clone(),
                    ..Default::default()
                },
                0,
                60,
            ) {
                st.books = b;
                st.books_total = n;
            }
        }
        st.dirty = false;
    }
    let title = if searching {
        format!("{} “{}”", t("search.results"), app.browse.filter.query)
    } else {
        match app
            .browse
            .filter
            .library_id
            .and_then(|id| crate::repo::library(&app.core.db, id))
        {
            Some(l) => l.name,
            None => t("browse.all").to_string(),
        }
    };
    ui.horizontal(|ui| {
        section_title(ui, &title);
        ui.label(
            RichText::new(format!("{} {}", app.browse.total, t("stats.series"))).color(pal().muted),
        );
        if let Some(lid) = app.browse.filter.library_id {
            if app.is_admin() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dex_button(ui, t("library.scan")).clicked() {
                        let id = crate::tasks::scan_library(&app.core, lid);
                        app.queued(id, "Library scan");
                    }
                });
            }
        }
    });
    // Filter bar
    let facets = app.browse.facets.clone().unwrap_or_default();
    let is_admin = app.is_admin();
    let f = &mut app.browse.filter;
    let sorts = [
        (SeriesSort::Name, t("sort.name")),
        (SeriesSort::RecentlyAdded, t("sort.added")),
        (SeriesSort::RecentlyUpdated, t("sort.updated")),
        (SeriesSort::Year, t("sort.year")),
        (SeriesSort::BookCount, t("sort.books")),
    ];
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut f.query)
                .hint_text(t("filter.text"))
                .desired_width(200.0),
        );
        for (rs, label) in [
            (ReadStatus::Any, t("filter.all")),
            (ReadStatus::Unread, t("filter.unread")),
            (ReadStatus::InProgress, t("filter.in_progress")),
            (ReadStatus::Read, t("filter.read")),
        ] {
            if chip(ui, label, f.read_status == rs).clicked() {
                f.read_status = rs;
            }
        }
        ui.separator();
        egui::ComboBox::from_id_salt("sort")
            .selected_text(format!(
                "↕ {}",
                sorts
                    .iter()
                    .find(|s| s.0 == f.sort)
                    .map(|s| s.1)
                    .unwrap_or("")
            ))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (v, l) in sorts {
                    ui.selectable_value(&mut f.sort, v, l);
                }
            });
        if is_admin {
            ui.checkbox(&mut f.monitored_only, t("filter.watched"));
        }
        if dex_button(ui, t("filter.clear")).clicked() {
            let lib = f.library_id;
            let q = if searching {
                f.query.clone()
            } else {
                String::new()
            };
            *f = SeriesFilter {
                library_id: lib,
                query: q,
                ..Default::default()
            };
        }
    });
    ui.horizontal(|ui| {
        let w = ((ui.available_width() - 60.0) / 7.0).clamp(90.0, 150.0);
        combo(
            ui,
            "pub",
            t("filter.publisher"),
            &mut f.publisher,
            &facets.publishers,
            w,
        );
        combo(
            ui,
            "genre",
            t("filter.genre"),
            &mut f.genre,
            &facets.genres,
            w,
        );
        combo(ui, "tag", t("filter.tag"), &mut f.tag, &facets.tags, w);
        combo(
            ui,
            "author",
            t("filter.author"),
            &mut f.author,
            &facets.authors,
            w,
        );
        combo(
            ui,
            "lang",
            t("filter.language"),
            &mut f.language,
            &facets.languages,
            w,
        );
        let ages = [
            (None, t("filter.any_age")),
            (Some(0), "Everyone"),
            (Some(10), "10+"),
            (Some(13), "Teen 13+"),
            (Some(17), "Mature 17+"),
        ];
        egui::ComboBox::from_id_salt("age")
            .selected_text(
                ages.iter()
                    .find(|a| a.0 == f.age_rating_max)
                    .map(|a| a.1)
                    .unwrap_or(""),
            )
            .width(w)
            .show_ui(ui, |ui| {
                for (v, l) in ages {
                    ui.selectable_value(&mut f.age_rating_max, v, l);
                }
            });
        let types = [
            ("", t("filter.any_type")),
            ("ongoing", "Issues"),
            ("tpb", "TPB"),
            ("gn", "GN"),
            ("oneshot", "One-shots"),
        ];
        egui::ComboBox::from_id_salt("type")
            .selected_text(
                types
                    .iter()
                    .find(|a| a.0 == f.series_type)
                    .map(|a| a.1)
                    .unwrap_or(""),
            )
            .width(w)
            .show_ui(ui, |ui| {
                for (v, l) in types {
                    if ui.selectable_label(f.series_type == v, l).clicked() {
                        f.series_type = v.to_string();
                    }
                }
            });
    });
    ui.add_space(6.0);
    let mut open_series = None;
    let mut open_book = None;
    if searching && !app.browse.books.is_empty() {
        ui.label(
            RichText::new(format!(
                "{} ({})",
                t("search.books"),
                app.browse.books_total
            ))
            .strong()
            .color(pal().text),
        );
        shelf(
            ui,
            "search-books",
            "",
            &app.browse.books,
            &mut app.thumbs,
            book_info,
            |c, r| {
                if r.clicked() {
                    open_book = Some(c.book.id);
                }
            },
        );
        ui.label(
            RichText::new(format!("{} ({})", t("search.series"), app.browse.total))
                .strong()
                .color(pal().text),
        );
    }
    let pages = (app.browse.total + PAGE_SIZE - 1) / PAGE_SIZE;
    if pages > 1 {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(app.browse.page > 0, DexButton::icon(Variant::Outline, "◀"))
                .clicked()
            {
                app.browse.page -= 1;
                app.browse.dirty = true;
            }
            ui.label(format!(
                "{} {} / {}",
                t("pager.page"),
                app.browse.page + 1,
                pages
            ));
            if ui
                .add_enabled(
                    app.browse.page + 1 < pages,
                    DexButton::icon(Variant::Outline, "▶"),
                )
                .clicked()
            {
                app.browse.page += 1;
                app.browse.dirty = true;
            }
        });
    }
    if app.browse.items.is_empty() {
        muted(ui, t("browse.none"));
    }
    let items = std::mem::take(&mut app.browse.items);
    card_grid(
        ui,
        "series-grid",
        &items,
        &mut app.thumbs,
        series_info,
        |c, r| {
            if r.clicked() {
                open_series = Some(c.series.id);
            }
        },
    );
    app.browse.items = items;
    if let Some(s) = open_series {
        app.go(Page::Series(s));
    }
    if let Some(b) = open_book {
        app.go(Page::Book(b));
    }
}

impl App {
    pub fn toasts_err_later(&mut self, e: String) {
        self.toast_err(e);
    }
}
