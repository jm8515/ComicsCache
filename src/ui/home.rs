//! Home: Keep Reading, On Deck and Recently Added shelves.

use super::widgets::*;
use super::{App, Page};
use crate::i18n::t;
use crate::models::{BookCard, SeriesCard};
use egui::RichText;

pub struct State {
    pub dirty: bool,
    keep: Vec<BookCard>,
    deck: Vec<BookCard>,
    recent_books: Vec<BookCard>,
    recent_series: Vec<SeriesCard>,
    stats: crate::repo::Stats,
}

impl Default for State {
    fn default() -> Self {
        State { dirty: true, keep: vec![], deck: vec![], recent_books: vec![], recent_series: vec![], stats: Default::default() }
    }
}

pub fn book_info(c: &BookCard) -> CardInfo<'_> {
    let p = c.progress.as_ref();
    CardInfo {
        key: ThumbKey::Book(c.book.id),
        title: &c.series_name,
        subtitle: if c.book.title.is_empty() { "" } else { &c.book.title },
        progress: p.filter(|p| !p.completed && p.page > 0).map(|p| (p.page + 1) as f32 / c.book.page_count.max(1) as f32),
        badge: (!c.book.number.is_empty()).then(|| if c.book.is_annual { format!("Annual {}", c.book.number) } else { format!("#{}", c.book.number) }),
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
        badge: (s.book_count > 0 && c.read_count < s.book_count).then(|| format!("{}", s.book_count - c.read_count)),
        done: s.book_count > 0 && c.read_count >= s.book_count,
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    if app.home.dirty {
        let db = &app.core.db;
        app.home.keep = crate::repo::keep_reading(db, &app.access, 24);
        app.home.deck = crate::repo::on_deck(db, &app.access, 24);
        app.home.recent_books = crate::repo::recently_added_books(db, &app.access, 24);
        app.home.recent_series = crate::repo::recently_added_series(db, &app.access, 24);
        app.home.stats = crate::repo::stats(db);
        app.home.dirty = false;
    }
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}, {}", t("home.welcome"), app.user.username)).font(crate::ui::widgets::display_font(30.0)).color(pal().text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let s = &app.home.stats;
                ui.label(RichText::new(format!("{} {} · {} {} · {} {} · {}", s.series, t("stats.series"), s.books, t("stats.books"), s.wanted, t("stats.wanted"), crate::repo::human_size(s.bytes))).color(pal().muted));
            });
        });
        ui.add_space(6.0);
        if let Some(enc) = app.core.db.setting("first_run_password").filter(|_| app.is_admin()) {
            frame_panel().show(ui, |ui| {
                ui.label(RichText::new(t("home.first_password")).strong().color(pal().text));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::secrets::decrypt(&enc)).monospace().size(18.0).color(pal().accent));
                    if dex_button(ui, t("action.ok")).clicked() {
                        let _ = app.core.db.with(|c| c.execute("DELETE FROM settings WHERE key='first_run_password'", []));
                    }
                });
                muted(ui, t("home.first_password_hint"));
            });
            ui.add_space(6.0);
        }
        if app.home.stats.libraries == 0 {
            frame_panel().show(ui, |ui| {
                ui.label(RichText::new(t("home.empty.title")).size(18.0).strong().color(pal().text));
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
        let mut open_book = None;
        let mut open_series = None;
        let mut read_book = None;
        shelf(ui, "keep", t("home.keep_reading"), &app.home.keep, &mut app.thumbs, book_info, |c, r| {
            if r.clicked() {
                read_book = Some(c.book.id);
            }
        });
        shelf(ui, "deck", t("home.on_deck"), &app.home.deck, &mut app.thumbs, book_info, |c, r| {
            if r.clicked() {
                read_book = Some(c.book.id);
            }
        });
        shelf(ui, "rseries", t("home.recent_series"), &app.home.recent_series, &mut app.thumbs, series_info, |c, r| {
            if r.clicked() {
                open_series = Some(c.series.id);
            }
        });
        shelf(ui, "rbooks", t("home.recent_books"), &app.home.recent_books, &mut app.thumbs, book_info, |c, r| {
            if r.clicked() {
                open_book = Some(c.book.id);
            }
        });
        if let Some(b) = read_book {
            app.open_reader(&ctx, b);
        }
        if let Some(s) = open_series {
            app.go(Page::Series(s));
        }
        if let Some(b) = open_book {
            app.go(Page::Book(b));
        }
    });
}
