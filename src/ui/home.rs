//! Home: a grid of 2 to 12 widgets the user picks, sizes and orders (Customize). The default
//! layout is the old Home page: Keep Reading, On Deck and the two Recently Added shelves.
//! Layouts, the grid packer and widget data live in `crate::home`, shared with the web page.

use super::widgets::*;
use super::{App, Page};
use crate::downloader::watch::PullRow;
use crate::home::{self as hm, Kind, Layout, PublisherStat, ReadingStats, Size as WSize, Widget};
use crate::i18n::t;
use crate::models::{BookCard, Issue, SeriesCard};
use crate::repo::{BookFilter, SeriesFilter};
use egui::{CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;

/// Height of one grid row: a cover card plus the widget's title and padding.
const ROW_H: f32 = CARD_H + 64.0;
const GAP: f32 = 16.0;
const MIN_CELL: f32 = 250.0;
const PAD: f32 = 14.0;

/// What one widget shows, loaded when the Home page is (re)built.
enum Data {
    Books {
        name: Option<String>,
        total: i64,
        items: Vec<BookCard>,
    },
    Series {
        name: Option<String>,
        total: i64,
        items: Vec<SeriesCard>,
    },
    Lists(Vec<(i64, String, i64)>),
    /// Totals, the user's reading, and whether the user may see library-wide numbers (admins).
    Stats(crate::repo::Stats, ReadingStats, bool),
    Publishers(Vec<PublisherStat>),
    Releases(chrono::NaiveDate, Vec<PullRow>),
    Wanted(i64, Vec<(Issue, String)>),
}

pub struct State {
    pub dirty: bool,
    layout: Layout,
    editing: bool,
    data: HashMap<(Kind, Option<i64>), Data>,
    stats: crate::repo::Stats,
    /// Collection and read-list choices for the "Show" menu while customizing.
    targets: HashMap<Kind, Vec<(i64, String, i64)>>,
}

impl Default for State {
    fn default() -> Self {
        State {
            dirty: true,
            layout: Layout::default(),
            editing: false,
            data: HashMap::new(),
            stats: Default::default(),
            targets: HashMap::new(),
        }
    }
}

pub fn book_info(c: &BookCard) -> CardInfo<'_> {
    let p = c.progress.as_ref();
    CardInfo {
        key: ThumbKey::Book(c.book.id),
        title: &c.series_name,
        subtitle: if c.book.title.is_empty() {
            ""
        } else {
            &c.book.title
        },
        progress: p
            .filter(|p| !p.completed && p.page > 0)
            .map(|p| (p.page + 1) as f32 / c.book.page_count.max(1) as f32),
        badge: (!c.book.number.is_empty()).then(|| {
            if c.book.is_annual {
                format!("Annual {}", c.book.number)
            } else {
                format!("#{}", c.book.number)
            }
        }),
        done: p.map(|p| p.completed).unwrap_or(false),
    }
}

pub fn series_info(c: &SeriesCard) -> CardInfo<'_> {
    let s = &c.series;
    CardInfo {
        key: match (c.cover_hidden, c.cover_book) {
            (true, Some(b)) => ThumbKey::Book(b),
            _ => ThumbKey::Series(s.id, c.cover_book),
        },
        title: &s.name,
        subtitle: "",
        progress: None,
        badge: (s.book_count > 0 && c.read_count < s.book_count)
            .then(|| format!("{}", s.book_count - c.read_count)),
        done: s.book_count > 0 && c.read_count >= s.book_count,
    }
}

fn load_data(app: &App, w: &Widget) -> Data {
    use crate::repo;
    let db = &app.core.db;
    let a = &app.access;
    let lim = hm::ITEM_LIMIT;
    let books = |items: Vec<BookCard>| Data::Books {
        name: None,
        total: items.len() as i64,
        items,
    };
    if w.kind.admin_only() && !a.is_admin {
        return Data::Lists(vec![]);
    }
    match w.kind {
        Kind::KeepReading => books(repo::keep_reading(db, a, lim)),
        Kind::OnDeck => books(repo::on_deck(db, a, lim)),
        Kind::RecentBooks => books(repo::recently_added_books(db, a, lim)),
        Kind::RecentSeries => {
            let items = repo::recently_added_series(db, a, lim);
            Data::Series {
                name: None,
                total: items.len() as i64,
                items,
            }
        }
        Kind::Collections => match w
            .target
            .and_then(|t| repo::collections_for(db, a).into_iter().find(|c| c.id == t))
        {
            Some(c) => {
                let (items, total) = repo::list_series(
                    db,
                    a,
                    &SeriesFilter {
                        collection_id: Some(c.id),
                        ..Default::default()
                    },
                    0,
                    lim,
                )
                .unwrap_or_default();
                Data::Series {
                    name: Some(c.name),
                    total,
                    items,
                }
            }
            None => Data::Lists(hm::targets(db, a, Kind::Collections)),
        },
        Kind::ReadLists => match w
            .target
            .and_then(|t| repo::readlists_for(db, a).into_iter().find(|r| r.id == t))
        {
            Some(r) => {
                let (items, total) = repo::list_books(
                    db,
                    a,
                    &BookFilter {
                        readlist_id: Some(r.id),
                        ..Default::default()
                    },
                    0,
                    lim,
                )
                .unwrap_or_default();
                Data::Books {
                    name: Some(r.name),
                    total,
                    items,
                }
            }
            None => Data::Lists(hm::targets(db, a, Kind::ReadLists)),
        },
        Kind::LibraryStats => Data::Stats(
            hm::library_stats(db, a),
            hm::reading_stats(db, a.user_id),
            a.is_admin,
        ),
        Kind::Publishers => Data::Publishers(hm::publisher_stats(db, a)),
        Kind::ThisWeek | Kind::NextWeek => {
            let wk = hm::week(if w.kind == Kind::ThisWeek { 0 } else { 1 });
            Data::Releases(wk, crate::downloader::watch::pull_list(&app.core, wk))
        }
        Kind::Wanted => Data::Wanted(
            app.home.stats.wanted,
            repo::issues_with_status(db, "Wanted", lim),
        ),
    }
}

fn reload(app: &mut App) {
    app.home.layout = hm::load(&app.core.db, app.user.id);
    app.home.stats = crate::repo::stats(&app.core.db);
    let mut data = HashMap::new();
    for w in app.home.layout.widgets.clone() {
        data.entry((w.kind, w.target))
            .or_insert_with(|| load_data(app, &w));
    }
    app.home.data = data;
    app.home.targets = [Kind::Collections, Kind::ReadLists]
        .into_iter()
        .map(|k| (k, hm::targets(&app.core.db, &app.access, k)))
        .collect();
    app.home.dirty = false;
}

/// Saves the edited layout and loads data for any widget that's new.
fn commit(app: &mut App) {
    if let Err(e) = hm::save(&app.core.db, app.user.id, &app.home.layout) {
        app.toast_err(e);
        app.home.dirty = true;
        return;
    }
    for w in app.home.layout.widgets.clone() {
        if !app.home.data.contains_key(&(w.kind, w.target)) {
            let d = load_data(app, &w);
            app.home.data.insert((w.kind, w.target), d);
        }
    }
}

/// Something a widget asked for this frame.
enum Act {
    Read(i64),
    Book(i64),
    Series(i64),
    Collection(i64),
    ReadList(i64),
    Publisher(String),
    Downloader,
    FetchWeek(chrono::NaiveDate),
    Shift(usize, isize),
    Resize(usize, WSize),
    Target(usize, Option<i64>),
    Remove(usize),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if app.home.dirty {
        reload(app);
    }
    let ctx = ui.ctx().clone();
    let mut acts: Vec<Act> = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("home")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            header(app, ui);
            ui.add_space(6.0);
            if let Some(enc) = app
                .core
                .db
                .setting("first_run_password")
                .filter(|_| app.is_admin())
            {
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("home.first_password"))
                            .strong()
                            .color(pal().text),
                    );
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(crate::secrets::decrypt(&enc))
                                .monospace()
                                .size(18.0)
                                .color(pal().accent),
                        );
                        if dex_button(ui, t("action.ok")).clicked() {
                            let _ = app.core.db.with(|c| {
                                c.execute("DELETE FROM settings WHERE key='first_run_password'", [])
                            });
                        }
                    });
                    muted(ui, t("home.first_password_hint"));
                });
                ui.add_space(6.0);
            }
            if app.home.stats.libraries == 0 {
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("home.empty.title"))
                            .size(18.0)
                            .strong()
                            .color(pal().text),
                    );
                    muted(ui, t("home.empty.body"));
                    ui.horizontal(|ui| {
                        if app.is_admin() && primary_button(ui, t("home.empty.add")).clicked() {
                            app.settings_ui.tab = super::settings::Tab::Libraries;
                            app.go(Page::Settings);
                        }
                        if app.is_admin() && dex_button(ui, t("home.empty.sample")).clicked() {
                            let r = crate::create_sample_library(&app.core);
                            app.report(r);
                        }
                    });
                });
                return;
            }
            grid(app, ui, &mut acts);
        });
    for a in acts {
        run(app, &ctx, a);
    }
}

fn header(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{}, {}", t("home.welcome"), app.user.username))
                .font(display_font(30.0))
                .color(pal().text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.home.editing {
                if primary_button(ui, t("home.done")).clicked() {
                    app.home.editing = false;
                }
                if dex_button(ui, t("home.reset")).clicked() {
                    match hm::reset(&app.core.db, app.user.id) {
                        Ok(()) => app.home.dirty = true,
                        Err(e) => app.toast_err(e),
                    }
                }
                let can_add = app.home.layout.can_add();
                let mut added = None;
                ui.add_enabled_ui(can_add, |ui| {
                    dex_menu(
                        ui,
                        DexButton::outline(format!("+ {}", t("home.add_widget"))),
                        |ui| {
                            for k in Kind::ALL
                                .into_iter()
                                .filter(|k| app.is_admin() || !k.admin_only())
                            {
                                if ui.button(t(&k.title_key())).clicked() {
                                    added = Some(k);
                                    ui.close();
                                }
                            }
                        },
                    );
                });
                if let Some(k) = added {
                    app.home.layout.widgets.push(Widget::new(k));
                    commit(app);
                }
                muted(
                    ui,
                    format!(
                        "{} / {} {}",
                        app.home.layout.widgets.len(),
                        hm::MAX_WIDGETS,
                        t("home.widgets_used")
                    ),
                );
                super::help::help_link(app, ui, "home-page", t("home.help"));
            } else {
                if app.home.stats.libraries > 0
                    && dex_button(ui, format!("⚙ {}", t("home.customize"))).clicked()
                {
                    app.home.editing = true;
                }
                let s = &app.home.stats;
                ui.label(
                    RichText::new(format!(
                        "{} {} · {} {} · {} {} · {}",
                        s.series,
                        t("stats.series"),
                        s.books,
                        t("stats.books"),
                        s.wanted,
                        t("stats.wanted"),
                        crate::repo::human_size(s.bytes)
                    ))
                    .color(pal().muted),
                );
            }
        });
    });
}

fn grid(app: &mut App, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let width = ui.available_width() - 8.0;
    let cols = hm::columns_for(width, MIN_CELL);
    let cell_w = (width - GAP * (cols as f32 - 1.0)) / cols as f32;
    let sizes: Vec<WSize> = app.home.layout.widgets.iter().map(|w| w.size).collect();
    let (cells, rows) = hm::pack(&sizes, cols);
    // Customizing adds a row of tools to each widget, so rows grow to keep covers whole.
    let row_h = if app.home.editing {
        ROW_H + 36.0
    } else {
        ROW_H
    };
    let height = rows as f32 * row_h + (rows.max(1) as f32 - 1.0) * GAP;
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height + 8.0), Sense::hover());
    let n = app.home.layout.widgets.len();
    for (i, cell) in cells.iter().enumerate() {
        let min = area.min
            + Vec2::new(
                cell.col as f32 * (cell_w + GAP),
                cell.row as f32 * (row_h + GAP),
            );
        let size = Vec2::new(
            cell.w as f32 * cell_w + (cell.w as f32 - 1.0) * GAP,
            cell.h as f32 * row_h + (cell.h as f32 - 1.0) * GAP,
        );
        let rect = Rect::from_min_size(min, size);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let w = app.home.layout.widgets[i].clone();
        panel(ui, rect, app.home.editing);
        let inner = rect.shrink(PAD);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .id_salt(("home-widget", i)),
            |ui| {
                ui.set_clip_rect(inner.intersect(ui.clip_rect()));
                widget_header(app, ui, i, n, &w, acts);
                ui.add_space(4.0);
                let span = (cell.w, cell.h);
                body(app, ui, &w, span, acts);
            },
        );
    }
}

/// The widget's card: ComiDex panel with the hard ink shadow; dashed-looking accent outline while customizing.
fn panel(ui: &egui::Ui, rect: Rect, editing: bool) {
    let p = pal();
    let r = CornerRadius::same(p.radius_sm);
    ui.painter()
        .rect_filled(rect.translate(Vec2::splat(p.shadow_offset)), r, p.shadow);
    ui.painter().rect_filled(rect, r, p.panel);
    let stroke = if editing {
        Stroke::new(p.border, p.accent)
    } else {
        Stroke::new(p.border, p.line)
    };
    ui.painter()
        .rect_stroke(rect, r, stroke, StrokeKind::Inside);
}

fn widget_title(app: &App, w: &Widget) -> String {
    let base = t(&w.kind.title_key()).to_string();
    match app.home.data.get(&(w.kind, w.target)) {
        Some(Data::Books { name: Some(n), .. }) | Some(Data::Series { name: Some(n), .. }) => {
            n.clone()
        }
        _ => base,
    }
}

fn count_of(app: &App, w: &Widget) -> Option<i64> {
    match app.home.data.get(&(w.kind, w.target))? {
        Data::Books { total, .. } | Data::Series { total, .. } => Some(*total),
        _ => None,
    }
}

fn widget_header(
    app: &App,
    ui: &mut egui::Ui,
    i: usize,
    n: usize,
    w: &Widget,
    acts: &mut Vec<Act>,
) {
    let mut title = widget_title(app, w);
    if let (Some(c), WSize::Small) = (count_of(app, w), w.size) {
        title = format!("{title} · {c}");
    }
    ui.add(egui::Label::new(RichText::new(title).size(17.0).strong().color(pal().text)).truncate());
    if !app.home.editing {
        return;
    }
    // While customizing, the widget's tools sit on their own row under the title (wrapping on Small).
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        if ui
            .add_enabled(i > 0, DexButton::outline("◀").small())
            .on_hover_text(t("home.move_earlier"))
            .clicked()
        {
            acts.push(Act::Shift(i, -1));
        }
        if ui
            .add_enabled(i + 1 < n, DexButton::outline("▶").small())
            .on_hover_text(t("home.move_later"))
            .clicked()
        {
            acts.push(Act::Shift(i, 1));
        }
        dex_menu(
            ui,
            DexButton::outline(t(&format!("widget.size.{}", w.size.id()))).small(),
            |ui| {
                for s in WSize::ALL {
                    if ui
                        .selectable_label(s == w.size, t(&format!("widget.size.{}", s.id())))
                        .clicked()
                    {
                        acts.push(Act::Resize(i, s));
                        ui.close();
                    }
                }
            },
        );
        if w.kind.has_target() {
            let all = if w.kind == Kind::Collections {
                t("home.all_collections")
            } else {
                t("home.all_readlists")
            };
            let opts = app.home.targets.get(&w.kind).cloned().unwrap_or_default();
            let cur = w
                .target
                .and_then(|id| opts.iter().find(|o| o.0 == id))
                .map(|o| o.1.clone())
                .unwrap_or_else(|| all.to_string());
            dex_menu(ui, DexButton::outline(cur).small(), |ui| {
                if ui.selectable_label(w.target.is_none(), all).clicked() {
                    acts.push(Act::Target(i, None));
                    ui.close();
                }
                for (id, name, count) in &opts {
                    if ui
                        .selectable_label(w.target == Some(*id), format!("{name} ({count})"))
                        .clicked()
                    {
                        acts.push(Act::Target(i, Some(*id)));
                        ui.close();
                    }
                }
            });
        }
        if ui
            .add_enabled(
                app.home.layout.can_remove(),
                DexButton::outline("🗑").small(),
            )
            .on_hover_text(t("home.remove"))
            .clicked()
        {
            acts.push(Act::Remove(i));
        }
    });
}

fn body(app: &mut App, ui: &mut egui::Ui, w: &Widget, span: (usize, usize), acts: &mut Vec<Act>) {
    let key = (w.kind, w.target);
    // Thumbnails need `&mut app.thumbs` while the data is borrowed, so take the data out for the frame.
    let Some(data) = app.home.data.remove(&key) else {
        return;
    };
    let id = format!("{}-{:?}-{:?}", w.kind.id(), w.target, w.size);
    match &data {
        Data::Books { items, .. } => {
            let read = matches!(w.kind, Kind::KeepReading | Kind::OnDeck | Kind::ReadLists);
            covers(
                ui,
                &id,
                items,
                &mut app.thumbs,
                book_info,
                w.size,
                |c| {
                    if read {
                        Act::Read(c.book.id)
                    } else {
                        Act::Book(c.book.id)
                    }
                },
                acts,
            );
        }
        Data::Series { items, .. } => covers(
            ui,
            &id,
            items,
            &mut app.thumbs,
            series_info,
            w.size,
            |c| Act::Series(c.series.id),
            acts,
        ),
        Data::Lists(v) => lists(ui, &id, w.kind, v, w.size, acts),
        Data::Stats(s, r, full) => stats(ui, s, r, *full, w.size),
        Data::Publishers(v) => publishers(ui, v, w.size, span, acts),
        Data::Releases(wk, rows) => {
            releases(ui, &id, *wk, rows, w.size, span, app.is_admin(), acts)
        }
        Data::Wanted(total, rows) => wanted(ui, &id, *total, rows, w.size, span, acts),
    }
    app.home.data.insert(key, data);
}

fn empty(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    muted(ui, t("widget.empty"));
}

/// Covers: one scrolling row, or a wrapped grid when the widget is Large (two rows tall).
#[allow(clippy::too_many_arguments)]
fn covers<T>(
    ui: &mut egui::Ui,
    id: &str,
    items: &[T],
    thumbs: &mut Thumbs,
    info: impl Fn(&T) -> CardInfo,
    size: WSize,
    act: impl Fn(&T) -> Act,
    acts: &mut Vec<Act>,
) {
    if items.is_empty() {
        return empty(ui);
    }
    let mut each = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = Vec2::new(16.0, 12.0);
        for it in items {
            if card(ui, thumbs, &info(it)).clicked() {
                acts.push(act(it));
            }
        }
    };
    if size == WSize::Large {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(ui, |ui| ui.horizontal_wrapped(|ui| each(ui)));
    } else {
        egui::ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(ui, |ui| ui.horizontal(|ui| each(ui)));
    }
}

fn big_number(ui: &mut egui::Ui, n: impl std::fmt::Display, caption: &str) {
    ui.label(
        RichText::new(n.to_string())
            .font(display_font(44.0))
            .color(pal().accent),
    );
    muted(ui, caption);
}

/// A row of a list widget: main text on the left, small text on the right. Returns clicked.
fn list_row(ui: &mut egui::Ui, left: &str, right: &str, right_color: egui::Color32) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let p = pal();
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(p.radius_sm), p.sunken);
    }
    let rg = truncated(ui, right, 12.5, right_color, w * 0.45);
    let lg = truncated(ui, left, 14.0, p.text, w - rg.size().x - 20.0);
    ui.painter().galley(
        Pos2::new(rect.left() + 4.0, rect.center().y - lg.size().y / 2.0),
        lg,
        p.text,
    );
    ui.painter().galley(
        Pos2::new(
            rect.right() - 4.0 - rg.size().x,
            rect.center().y - rg.size().y / 2.0,
        ),
        rg,
        right_color,
    );
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.soft));
    resp.clicked()
}

/// How many list rows a widget of this height has room for.
fn rows_fit(ui: &egui::Ui) -> usize {
    ((ui.available_height() - 24.0) / 26.0).floor().max(1.0) as usize
}

/// Puts list rows in `cols` side-by-side columns (Wide widgets use 2 or 3).
fn in_columns<T>(
    ui: &mut egui::Ui,
    items: &[T],
    cols: usize,
    mut row: impl FnMut(&mut egui::Ui, &T),
) {
    let per = items.len().div_ceil(cols.max(1)).max(1);
    ui.columns(cols.max(1), |c| {
        for (k, chunk) in items.chunks(per).enumerate() {
            for it in chunk {
                row(&mut c[k], it);
            }
        }
    });
}

fn list_cols(size: WSize, span: (usize, usize)) -> usize {
    if size == WSize::Wide {
        span.0.clamp(1, 3)
    } else {
        1
    }
}

fn lists(
    ui: &mut egui::Ui,
    id: &str,
    kind: Kind,
    v: &[(i64, String, i64)],
    size: WSize,
    acts: &mut Vec<Act>,
) {
    if v.is_empty() {
        return empty(ui);
    }
    let unit = if kind == Kind::Collections {
        t("widget.series")
    } else {
        t("widget.books")
    };
    let open = |id: i64| {
        if kind == Kind::Collections {
            Act::Collection(id)
        } else {
            Act::ReadList(id)
        }
    };
    if size == WSize::Small {
        big_number(ui, v.len(), &t(&kind.title_key()).to_lowercase());
        for (lid, name, count) in v.iter().take(3) {
            if list_row(ui, name, &format!("{count} {unit}"), pal().muted) {
                acts.push(open(*lid));
            }
        }
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            in_columns(
                ui,
                v,
                if size == WSize::Wide { 3 } else { 1 },
                |ui, (lid, name, count)| {
                    if list_row(ui, name, &format!("{count} {unit}"), pal().muted) {
                        acts.push(open(*lid));
                    }
                },
            );
        });
}

fn stat_tile(ui: &mut egui::Ui, value: String, caption: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(value)
                .font(display_font(30.0))
                .color(pal().accent),
        );
        muted(ui, caption);
    });
}

fn stats(ui: &mut egui::Ui, s: &crate::repo::Stats, r: &ReadingStats, full: bool, size: WSize) {
    let mut tiles: Vec<(String, &str)> = vec![
        (s.books.to_string(), t("widget.books")),
        (s.series.to_string(), t("widget.series")),
        (r.read.to_string(), t("widget.read")),
        (r.in_progress.to_string(), t("widget.in_progress")),
        (s.wanted.to_string(), t("stats.wanted")),
        (crate::repo::human_size(s.bytes), ""),
        (s.pages.to_string(), t("widget.pages")),
        (s.watched.to_string(), t("widget.watched")),
        (s.libraries.to_string(), t("widget.libraries")),
    ];
    if !full {
        // Other users see only what they can open and their own reading.
        tiles.truncate(4);
    }
    match size {
        WSize::Small => {
            big_number(
                ui,
                s.books,
                &format!(
                    "{} · {} {}",
                    t("widget.books"),
                    s.series,
                    t("widget.series")
                ),
            );
            ui.add_space(6.0);
            muted(
                ui,
                format!(
                    "{} {} · {} {}",
                    r.read,
                    t("widget.read"),
                    r.in_progress,
                    t("widget.in_progress")
                ),
            );
        }
        WSize::Medium => {
            ui.columns(3, |c| {
                for (k, (v, cap)) in tiles.iter().take(6).enumerate() {
                    stat_tile(&mut c[k % 3], v.clone(), cap);
                }
            });
        }
        WSize::Large => {
            ui.columns(3, |c| {
                for (k, (v, cap)) in tiles.iter().enumerate() {
                    stat_tile(&mut c[k % 3], v.clone(), cap);
                    c[k % 3].add_space(10.0);
                }
            });
        }
        WSize::Wide => {
            ui.columns(tiles.len(), |c| {
                for (k, (v, cap)) in tiles.iter().enumerate() {
                    stat_tile(&mut c[k], v.clone(), cap);
                }
            });
        }
    }
}

fn pub_name(p: &PublisherStat) -> &str {
    if p.name.is_empty() {
        t("widget.unknown_publisher")
    } else {
        &p.name
    }
}

/// Horizontal bar chart (Medium, Large) or a column chart across the row (Wide).
fn publishers(
    ui: &mut egui::Ui,
    v: &[PublisherStat],
    size: WSize,
    span: (usize, usize),
    acts: &mut Vec<Act>,
) {
    if v.is_empty() {
        return empty(ui);
    }
    let p = pal();
    let max = v.iter().map(|x| x.series).max().unwrap_or(1).max(1) as f32;
    let open = |x: &PublisherStat| Act::Publisher(x.name.clone());
    match size {
        WSize::Small => {
            big_number(ui, v.len(), t("widget.publishers").to_lowercase().as_str());
            ui.add_space(4.0);
            muted(
                ui,
                format!(
                    "{}: {} ({} {})",
                    t("widget.top"),
                    pub_name(&v[0]),
                    v[0].series,
                    t("widget.series")
                ),
            );
            muted(
                ui,
                format!(
                    "{} {} · {} {}",
                    v[0].books,
                    t("widget.issues"),
                    v[0].characters,
                    t("widget.characters")
                ),
            );
        }
        WSize::Medium | WSize::Large => {
            let detail = size == WSize::Large;
            let row_h = if detail { 40.0 } else { 26.0 };
            let n = (((ui.available_height() - 10.0) / row_h).floor() as usize).max(1);
            let label_w = 110.0f32.min(ui.available_width() * 0.35);
            for x in v.iter().take(n) {
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(p.radius_sm), p.sunken);
                }
                let name = truncated(ui, pub_name(x), 13.5, p.text, label_w - 6.0);
                let top = rect.top() + 4.0;
                ui.painter()
                    .galley(Pos2::new(rect.left() + 2.0, top), name, p.text);
                let num = truncated(ui, &x.series.to_string(), 13.0, p.text, 60.0);
                let bar_max = (w - label_w - num.size().x - 12.0).max(10.0);
                let bar = Rect::from_min_size(
                    Pos2::new(rect.left() + label_w, top + 2.0),
                    Vec2::new((bar_max * x.series as f32 / max).max(3.0), 14.0),
                );
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(p.radius_sm), p.accent);
                ui.painter().rect_stroke(
                    bar,
                    CornerRadius::same(p.radius_sm),
                    Stroke::new(p.border_thin, p.line),
                    StrokeKind::Outside,
                );
                ui.painter()
                    .galley(Pos2::new(bar.right() + 6.0, top), num, p.text);
                if detail {
                    let d = truncated(
                        ui,
                        &format!(
                            "{} {} · {} {} · {} {}",
                            x.series,
                            t("widget.series"),
                            x.books,
                            t("widget.issues"),
                            x.characters,
                            t("widget.characters")
                        ),
                        12.0,
                        p.muted,
                        w - label_w,
                    );
                    ui.painter()
                        .galley(Pos2::new(rect.left() + label_w, top + 19.0), d, p.muted);
                }
                if resp
                    .on_hover_text(format!(
                        "{} {} · {} {} · {} {}",
                        x.series,
                        t("widget.series"),
                        x.books,
                        t("widget.issues"),
                        x.characters,
                        t("widget.characters")
                    ))
                    .clicked()
                {
                    acts.push(open(x));
                }
            }
        }
        WSize::Wide => {
            // Columns: series (bar), with issues and characters written under each name.
            let n = (span.0 * 4).clamp(4, 14).min(v.len());
            let w = ui.available_width();
            let h = ui.available_height() - 4.0;
            let (area, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let col_w = w / n as f32;
            let chart_h = h - 70.0;
            for (k, x) in v.iter().take(n).enumerate() {
                let cx = area.left() + col_w * (k as f32 + 0.5);
                let bh = (chart_h - 20.0) * x.series as f32 / max;
                let bar = Rect::from_min_max(
                    Pos2::new(cx - col_w * 0.3, area.top() + chart_h - bh),
                    Pos2::new(cx + col_w * 0.3, area.top() + chart_h),
                );
                let hit = ui.interact(
                    Rect::from_min_max(
                        Pos2::new(cx - col_w / 2.0, area.top()),
                        Pos2::new(cx + col_w / 2.0, area.bottom()),
                    ),
                    ui.scope_id().with(("pubcol", k)),
                    Sense::click(),
                );
                let fill = if hit.hovered() { p.highlight } else { p.accent };
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(p.radius_sm), fill);
                ui.painter().rect_stroke(
                    bar,
                    CornerRadius::same(p.radius_sm),
                    Stroke::new(p.border_thin, p.line),
                    StrokeKind::Outside,
                );
                let num = truncated(ui, &x.series.to_string(), 13.0, p.text, col_w);
                ui.painter().galley(
                    Pos2::new(cx - num.size().x / 2.0, bar.top() - 18.0),
                    num,
                    p.text,
                );
                let name = truncated(ui, pub_name(x), 12.5, p.text, col_w - 4.0);
                ui.painter().galley(
                    Pos2::new(cx - name.size().x / 2.0, area.top() + chart_h + 6.0),
                    name,
                    p.text,
                );
                for (line, txt) in [
                    (24.0, format!("{} {}", x.books, t("widget.issues"))),
                    (40.0, format!("{} {}", x.characters, t("widget.characters"))),
                ] {
                    let g = truncated(ui, &txt, 11.0, p.muted, col_w - 4.0);
                    ui.painter().galley(
                        Pos2::new(cx - g.size().x / 2.0, area.top() + chart_h + 6.0 + line),
                        g,
                        p.muted,
                    );
                }
                if hit
                    .on_hover_text(format!(
                        "{}: {} {} · {} {} · {} {}",
                        pub_name(x),
                        x.series,
                        t("widget.series"),
                        x.books,
                        t("widget.issues"),
                        x.characters,
                        t("widget.characters")
                    ))
                    .clicked()
                {
                    acts.push(open(x));
                }
            }
        }
    }
}

fn status_text(s: &Option<String>) -> (String, egui::Color32) {
    match s {
        Some(st) => (st.clone(), status_color(st)),
        None => (String::new(), pal().muted),
    }
}

#[allow(clippy::too_many_arguments)]
fn releases(
    ui: &mut egui::Ui,
    id: &str,
    wk: chrono::NaiveDate,
    rows: &[PullRow],
    size: WSize,
    span: (usize, usize),
    admin: bool,
    acts: &mut Vec<Act>,
) {
    let watched = rows.iter().filter(|r| r.series_id.is_some()).count();
    if rows.is_empty() {
        muted(
            ui,
            format!("{} {}", t("widget.no_releases"), wk.format("%b %-d")),
        );
        if admin && small_dex_button(ui, t("widget.fetch")).clicked() {
            acts.push(Act::FetchWeek(wk));
        }
        return;
    }
    let row = |ui: &mut egui::Ui, r: &PullRow, acts: &mut Vec<Act>| {
        let (st, color) = status_text(&r.issue_status);
        let right = if st.is_empty() {
            r.store_date.clone()
        } else {
            st
        };
        let title = if r.number.is_empty() {
            r.series_name.clone()
        } else {
            format!("{} #{}", r.series_name, r.number)
        };
        if list_row(ui, &title, &right, color) {
            acts.push(r.series_id.map(Act::Series).unwrap_or(Act::Downloader));
        }
    };
    if size == WSize::Small {
        big_number(ui, rows.len(), t("widget.releases"));
        muted(ui, format!("{watched} {}", t("widget.on_watchlist")));
        for r in rows.iter().filter(|r| r.series_id.is_some()).take(2) {
            row(ui, r, acts);
        }
        return;
    }
    muted(
        ui,
        format!(
            "{} {} · {watched} {} · {}",
            rows.len(),
            t("widget.releases"),
            t("widget.on_watchlist"),
            wk.format("%b %-d")
        ),
    );
    let cols = list_cols(size, span);
    let fit = rows_fit(ui) * cols;
    let shown = &rows[..rows.len().min(fit.saturating_sub(1).max(1))];
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            in_columns(ui, shown, cols, |ui, r| row(ui, r, acts));
            if rows.len() > shown.len()
                && list_row(
                    ui,
                    &format!("+ {} {}", rows.len() - shown.len(), t("widget.more")),
                    "",
                    pal().muted,
                )
            {
                acts.push(Act::Downloader);
            }
        });
}

fn wanted(
    ui: &mut egui::Ui,
    id: &str,
    total: i64,
    rows: &[(Issue, String)],
    size: WSize,
    span: (usize, usize),
    acts: &mut Vec<Act>,
) {
    if rows.is_empty() {
        return empty(ui);
    }
    let row = |ui: &mut egui::Ui, (i, series): &(Issue, String), acts: &mut Vec<Act>| {
        let title = format!("{series} #{}", i.number);
        if list_row(
            ui,
            &title,
            if i.store_date.is_empty() {
                &i.cover_date
            } else {
                &i.store_date
            },
            pal().muted,
        ) {
            acts.push(Act::Series(i.series_id));
        }
    };
    if size == WSize::Small {
        big_number(ui, total, t("stats.wanted"));
        for r in rows.iter().take(2) {
            row(ui, r, acts);
        }
        return;
    }
    let cols = list_cols(size, span);
    let fit = rows_fit(ui) * cols;
    let shown = &rows[..rows.len().min(fit.saturating_sub(1).max(1))];
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            in_columns(ui, shown, cols, |ui, r| row(ui, r, acts));
            if total > shown.len() as i64
                && list_row(
                    ui,
                    &format!("+ {} {}", total - shown.len() as i64, t("widget.more")),
                    "",
                    pal().muted,
                )
            {
                acts.push(Act::Downloader);
            }
        });
}

fn run(app: &mut App, ctx: &egui::Context, a: Act) {
    match a {
        Act::Read(b) => app.open_reader(ctx, b),
        Act::Book(b) => app.go(Page::Book(b)),
        Act::Series(s) => app.go(Page::Series(s)),
        Act::Collection(c) => {
            app.lists.selected_collection = Some(c);
            app.lists.dirty = true;
            app.go(Page::Collections);
        }
        Act::ReadList(r) => {
            app.lists.selected_readlist = Some(r);
            app.lists.dirty = true;
            app.go(Page::ReadLists);
        }
        Act::Publisher(p) => {
            app.browse.filter = SeriesFilter {
                publisher: p,
                ..Default::default()
            };
            app.browse.page = 0;
            app.browse.dirty = true;
            app.go(Page::Browse);
        }
        Act::Downloader => app.go(Page::Downloader),
        Act::FetchWeek(wk) => {
            let id = crate::tasks::pull_list(&app.core, wk);
            app.queued(id, t("widget.fetch"));
        }
        Act::Shift(i, by) => {
            if app.home.layout.shift(i, by) {
                commit(app);
            }
        }
        Act::Resize(i, s) => {
            if let Some(w) = app.home.layout.widgets.get_mut(i) {
                w.size = s;
                commit(app);
            }
        }
        Act::Target(i, target) => {
            if let Some(w) = app.home.layout.widgets.get_mut(i) {
                w.target = target;
                commit(app);
            }
        }
        Act::Remove(i) => {
            if app.home.layout.can_remove() && i < app.home.layout.widgets.len() {
                app.home.layout.widgets.remove(i);
                commit(app);
            }
        }
    }
}
