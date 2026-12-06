//! Collections (groups of series) and read lists (ordered books), including .cbl import.

use super::home::series_info;
use super::widgets::*;
use super::{App, Confirm, ConfirmAction, Page};
use crate::i18n::t;
use crate::models::*;
use egui::RichText;

#[derive(Default)]
pub struct State {
    pub dirty: bool,
    pub selected_collection: Option<i64>,
    pub selected_readlist: Option<i64>,
    collections: Vec<Collection>,
    readlists: Vec<ReadList>,
    col_series: Vec<SeriesCard>,
    rl_books: Vec<BookCard>,
    new_name: String,
    loaded_for: (Option<i64>, Option<i64>),
}

fn refresh(app: &mut App) {
    let db = &app.core.db;
    let st = &mut app.lists;
    st.collections = crate::repo::collections_for(db, &app.access);
    st.readlists = crate::repo::readlists_for(db, &app.access);
    if let Some(c) = st.selected_collection {
        st.col_series = crate::repo::list_series(db, &app.access, &crate::repo::SeriesFilter { collection_id: Some(c), ..Default::default() }, 0, 10000).map(|x| x.0).unwrap_or_default();
    }
    if let Some(r) = st.selected_readlist {
        st.rl_books = crate::repo::list_books(db, &app.access, &crate::repo::BookFilter { readlist_id: Some(r), ..Default::default() }, 0, 10000).map(|x| x.0).unwrap_or_default();
    }
    st.loaded_for = (st.selected_collection, st.selected_readlist);
    st.dirty = false;
}

pub fn show_collections(app: &mut App, ui: &mut egui::Ui) {
    if app.lists.dirty || app.lists.loaded_for.0 != app.lists.selected_collection || app.lists.collections.is_empty() && app.lists.loaded_for == (None, None) {
        refresh(app);
    }
    if app.lists.selected_collection.is_none() {
        app.lists.selected_collection = app.lists.collections.first().map(|c| c.id);
        if app.lists.selected_collection.is_some() {
            refresh(app);
        }
    }
    section_title(ui, t("nav.collections"));
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(230.0);
            for c in app.lists.collections.clone() {
                let sel = app.lists.selected_collection == Some(c.id);
                if ui.add(egui::Button::new(format!("{}  ({})", c.name, c.series_count)).fill(if sel { pal().accent_dim } else { pal().card }).min_size(egui::vec2(220.0, 30.0))).clicked() {
                    app.lists.selected_collection = Some(c.id);
                }
            }
            if app.lists.collections.is_empty() {
                muted(ui, t("lists.no_collections"));
            }
            if app.is_admin() {
                ui.add_space(8.0);
                ui.add(egui::TextEdit::singleline(&mut app.lists.new_name).hint_text(t("lists.new_collection")).desired_width(220.0));
                if dex_button(ui, t("lists.create")).clicked() {
                    let r = crate::repo::create_collection(&app.core.db, &app.lists.new_name);
                    match r {
                        Ok(id) => {
                            app.lists.selected_collection = Some(id);
                            app.lists.new_name.clear();
                        }
                        Err(e) => app.toast_err(e),
                    }
                }
                muted(ui, t("lists.collection_help"));
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            if let Some(cid) = app.lists.selected_collection {
                if let Some(c) = app.lists.collections.iter().find(|c| c.id == cid).cloned() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&c.name).size(18.0).strong().color(pal().text));
                        if app.is_admin() && dex_button(ui, t("action.delete")).clicked() {
                            app.confirm = Some(Confirm { title: t("lists.delete_collection").into(), body: c.name.clone(), button: t("action.delete").into(), action: ConfirmAction::DeleteCollection(cid) });
                        }
                    });
                    let items = std::mem::take(&mut app.lists.col_series);
                    let mut open = None;
                    card_grid(ui, "col-grid", &items, &mut app.thumbs, series_info, |s, r| {
                        if r.clicked() {
                            open = Some(s.series.id);
                        }
                    });
                    app.lists.col_series = items;
                    if let Some(s) = open {
                        app.go(Page::Series(s));
                    }
                }
            }
        });
    });
}

pub fn show_readlists(app: &mut App, ui: &mut egui::Ui) {
    if app.lists.dirty || app.lists.loaded_for.1 != app.lists.selected_readlist || app.lists.readlists.is_empty() && app.lists.loaded_for == (None, None) {
        refresh(app);
    }
    if app.lists.selected_readlist.is_none() {
        app.lists.selected_readlist = app.lists.readlists.first().map(|c| c.id);
        if app.lists.selected_readlist.is_some() {
            refresh(app);
        }
    }
    let ctx = ui.ctx().clone();
    section_title(ui, t("nav.readlists"));
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(230.0);
            for l in app.lists.readlists.clone() {
                let sel = app.lists.selected_readlist == Some(l.id);
                if ui.add(egui::Button::new(format!("{}  ({})", l.name, l.book_count)).fill(if sel { pal().accent_dim } else { pal().card }).min_size(egui::vec2(220.0, 30.0))).clicked() {
                    app.lists.selected_readlist = Some(l.id);
                }
            }
            if app.lists.readlists.is_empty() {
                muted(ui, t("lists.none"));
            }
            if app.is_admin() {
                ui.add_space(8.0);
                ui.add(egui::TextEdit::singleline(&mut app.lists.new_name).hint_text(t("lists.new_readlist")).desired_width(220.0));
                if dex_button(ui, t("lists.create")).clicked() {
                    match crate::repo::create_readlist(&app.core.db, &app.lists.new_name, "") {
                        Ok(id) => {
                            app.lists.selected_readlist = Some(id);
                            app.lists.new_name.clear();
                        }
                        Err(e) => app.toast_err(e),
                    }
                }
                if dex_button(ui, t("lists.import_cbl")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("ComicRack reading list", &["cbl"]).pick_file() {
                        let r = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|raw| crate::tasks::import_cbl_text(&app.core, &raw));
                        app.report(r);
                    }
                }
                muted(ui, t("lists.readlist_help"));
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            let Some(rid) = app.lists.selected_readlist else { return };
            let Some(l) = app.lists.readlists.iter().find(|c| c.id == rid).cloned() else { return };
            ui.horizontal(|ui| {
                ui.label(RichText::new(&l.name).size(18.0).strong().color(pal().text));
                if primary_button(ui, &format!("▶ {}", t("lists.read"))).clicked() {
                    let next = app.lists.rl_books.iter().find(|b| !b.progress.as_ref().map(|p| p.completed).unwrap_or(false)).or(app.lists.rl_books.first());
                    if let Some(b) = next.map(|b| b.book.id) {
                        app.open_reader(&ctx, b);
                    }
                }
                if dex_button(ui, t("series.download")).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        let books: Vec<Book> = app.lists.rl_books.iter().map(|b| b.book.clone()).collect();
                        let id = super::series::copy_books_job(&app.core, &l.name, books, dir);
                        app.queued(id, "Copying the read list");
                    }
                }
                if app.is_admin() && dex_button(ui, t("action.delete")).clicked() {
                    app.confirm = Some(Confirm { title: t("lists.delete_readlist").into(), body: l.name.clone(), button: t("action.delete").into(), action: ConfirmAction::DeleteReadList(rid) });
                }
            });
            if !l.summary.is_empty() {
                muted(ui, &l.summary);
            }
            ui.add_space(6.0);
            let books = app.lists.rl_books.clone();
            let mut action: Option<(i64, &str)> = None;
            egui::ScrollArea::vertical().id_salt("rl-books").auto_shrink([false, false]).show(ui, |ui| {
                for (n, b) in books.iter().enumerate() {
                    egui::Frame::NONE.fill(pal().card).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:>3}", n + 1)).monospace().color(pal().muted));
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 60.0), egui::Sense::click());
                            if let Some(tex) = app.thumbs.get(ThumbKey::Book(b.book.id)) {
                                paint_cover(ui, &tex, rect);
                            } else {
                                ui.painter().rect_filled(rect, 4, pal().panel);
                            }
                            if resp.clicked() {
                                action = Some((b.book.id, "read"));
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("{} {}", b.series_name, b.book.display_title())).strong().color(pal().text));
                                let status = match &b.progress {
                                    Some(p) if p.completed => t("book.finished").to_string(),
                                    Some(p) if p.page > 0 => format!("{} {}", t("book.on_page"), p.page + 1),
                                    _ => t("filter.unread").to_string(),
                                };
                                ui.label(RichText::new(status).color(pal().muted));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if app.user.is_admin {
                                    if small_dex_button(ui, "🗑").on_hover_text(t("lists.remove")).clicked() {
                                        action = Some((b.book.id, "remove"));
                                    }
                                    if small_dex_button(ui, "⬇").clicked() {
                                        action = Some((b.book.id, "down"));
                                    }
                                    if small_dex_button(ui, "⬆").clicked() {
                                        action = Some((b.book.id, "up"));
                                    }
                                }
                                if small_dex_button(ui, t("book.read")).clicked() {
                                    action = Some((b.book.id, "read"));
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            });
            if let Some((bid, what)) = action {
                let db = &app.core.db;
                match what {
                    "read" => app.open_reader(&ctx, bid),
                    "remove" => {
                        let _ = crate::repo::remove_from_readlist(db, rid, bid);
                    }
                    "up" => {
                        let _ = crate::repo::move_in_readlist(db, rid, bid, true);
                    }
                    _ => {
                        let _ = crate::repo::move_in_readlist(db, rid, bid, false);
                    }
                }
            }
        });
    });
}
