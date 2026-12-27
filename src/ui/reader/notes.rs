//! Bookmarks and highlights in the reader: the bookmark button, selecting words with the pointer, the small menu
//! on a selection or highlight, and the side panel that lists what is marked in the open book.

use super::super::widgets::*;
use crate::annotations::{self, Annotation, Filter, Kind, New, Spot, COLORS};
use crate::ctx::CoreRef;
use crate::formats::epub::Block;
use crate::i18n::t;
use egui::{Color32, Galley, Pos2, Rect, RichText, Stroke, Vec2};
use std::ops::Range;
use std::sync::Arc;

/// A run of text on screen: a whole block when scrolling, one line of it in book pages.
pub struct Piece {
    pub block: usize,
    /// Characters of the block before this piece.
    pub from: usize,
    pub galley: Arc<Galley>,
    pub pos: Pos2,
    /// Width of the column, so a pointer beside a short line still finds it.
    pub width: f32,
}

impl Piece {
    pub fn len(&self) -> usize {
        self.galley.rows.iter().map(|r| r.char_count_including_newline().0).sum()
    }

    fn rect(&self) -> Rect {
        Rect::from_min_size(self.pos, Vec2::new(self.width, self.galley.size().y))
    }

    /// Where the characters `range` of the block are, a rectangle for each row they touch.
    pub fn rects(&self, range: &Range<usize>) -> Vec<Rect> {
        let mut at = self.from;
        let mut out = Vec::new();
        for row in &self.galley.rows {
            let n = row.char_count_excluding_newline().0;
            let (a, b) = (range.start.max(at), range.end.min(at + n));
            if a < b {
                let (first, last) = (&row.row.glyphs[a - at], &row.row.glyphs[b - 1 - at]);
                let r = row.rect().translate(self.pos.to_vec2());
                out.push(Rect::from_min_max(Pos2::new(r.left() + first.pos.x, r.top()), Pos2::new(r.left() + last.pos.x + last.advance_width, r.bottom())));
            }
            at += row.char_count_including_newline().0;
        }
        out
    }
}

/// The character nearest to a point on screen.
pub fn spot_at(pieces: &[Piece], p: Pos2) -> Option<Spot> {
    let piece = pieces.iter().min_by(|a, b| a.rect().distance_sq_to_pos(p).total_cmp(&b.rect().distance_sq_to_pos(p)))?;
    Some((piece.block, piece.from + piece.galley.cursor_from_pos(p - piece.pos).index.0))
}

/// What the reader should do about its notes.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Add { color: &'static str, note: String },
    Color(i64, &'static str),
    Note(i64, String),
    Delete(i64),
    Goto(i64),
    Copy,
    Close,
}

struct Menu {
    at: Pos2,
    /// The highlight it is about, or None for the selected words.
    id: Option<i64>,
}

/// A note being typed: which annotation it belongs to (None for the selected words), and its text.
pub type Editing = Option<(Option<i64>, String)>;

#[derive(Default)]
pub struct Notes {
    /// Everything marked in this book, in reading order.
    pub items: Vec<Annotation>,
    /// The open chapter's, with highlights where their words are now.
    here: Vec<Annotation>,
    loaded: Option<(u64, usize)>,
    pub panel: bool,
    menu: Option<Menu>,
    editing: Editing,
    /// The selected words of a text book.
    pub selection: Option<Range<Spot>>,
    drag_from: Option<Spot>,
    /// The text on screen last frame, first spot to last.
    visible: Option<Range<Spot>>,
    /// A place to bring into view.
    pub goto: Option<Spot>,
}

impl Notes {
    /// Reads the annotations again when anything changed (here, in the web reader or another window) or another
    /// chapter opened.
    pub fn sync(&mut self, core: &CoreRef, user: i64, book: i64, chapter: usize, blocks: Option<&[Block]>) {
        let key = (crate::db::data_version(), chapter);
        if self.loaded == Some(key) {
            return;
        }
        self.items = annotations::for_book(&core.db, user, book);
        let here = self.items.iter().filter(|a| a.page == chapter as i64).cloned().collect();
        self.here = blocks.map(|b| annotations::placed(b, here)).unwrap_or_default();
        self.loaded = Some(key);
    }

    /// Letters go to the note being typed, not to the reader's shortcuts.
    pub fn typing(&self) -> bool {
        self.editing.is_some()
    }

    /// Closes the menu, note or selection, then the panel. False when nothing was open.
    pub fn escape(&mut self) -> bool {
        if self.menu.is_some() || self.selection.is_some() || self.editing.is_some() {
            self.clear();
            return true;
        }
        std::mem::take(&mut self.panel)
    }

    fn clear(&mut self) {
        self.menu = None;
        self.selection = None;
        self.editing = None;
        self.drag_from = None;
    }

    /// Called when another chapter opens.
    pub fn new_chapter(&mut self) {
        self.clear();
        self.visible = None;
        self.goto = None;
    }

    /// Notes which part of the chapter shows. The toolbar is drawn before the text, so it catches up in one more frame.
    pub fn set_visible(&mut self, ctx: &egui::Context, visible: Option<Range<Spot>>) {
        if self.visible != visible {
            self.visible = visible;
            ctx.request_repaint();
        }
    }

    /// The bookmark in the text on screen, if there is one.
    pub fn bookmark_in_view(&self) -> Option<&Annotation> {
        let v = self.visible.clone()?;
        self.here.iter().find(|a| a.kind == Kind::Bookmark && v.contains(&a.start()))
    }

    pub fn bookmark_on(&self, pages: &[usize]) -> Option<&Annotation> {
        self.items.iter().find(|a| a.kind == Kind::Bookmark && pages.contains(&(a.page.max(0) as usize)))
    }

    /// Where an annotation of the open chapter is now.
    pub fn place_of(&self, id: i64) -> Option<Spot> {
        self.here.iter().find(|a| a.id == id).map(Annotation::start)
    }

    fn highlight_at(&self, spot: Spot) -> Option<&Annotation> {
        self.here.iter().rev().find(|a| a.kind == Kind::Highlight && (a.start()..a.end()).contains(&spot))
    }

    /// Draws a piece of text with its highlights and the selection behind it, and a ribbon beside a bookmark.
    pub fn paint(&self, painter: &egui::Painter, piece: &Piece, fg: Color32) {
        let end = piece.from + piece.len();
        for a in self.here.iter().filter(|a| a.kind == Kind::Highlight) {
            let color = mark_color(&a.color);
            for r in piece.rects(&annotations::within(&(a.start()..a.end()), piece.block, end)) {
                painter.rect_filled(r, 0, color.gamma_multiply(0.3));
                let line = [r.left_bottom() - Vec2::Y, r.right_bottom() - Vec2::Y];
                if a.note.is_empty() {
                    painter.line_segment(line, Stroke::new(2.0_f32, color));
                } else {
                    painter.extend(egui::Shape::dashed_line(&line, Stroke::new(2.0_f32, color), 5.0, 3.0));
                }
            }
        }
        if let Some(s) = &self.selection {
            for r in piece.rects(&annotations::within(s, piece.block, end)) {
                painter.rect_filled(r, 0, pal().info.gamma_multiply(0.45));
            }
        }
        for a in self.here.iter().filter(|a| a.kind == Kind::Bookmark && a.start().0 == piece.block) {
            let c = a.start().1;
            if (piece.from..end.max(piece.from + 1)).contains(&c) {
                let y = piece.rects(&(c..c + 1)).first().map(|r| r.top()).unwrap_or(piece.pos.y);
                ribbon(painter, Pos2::new(piece.pos.x - 14.0, y + 2.0));
            }
        }
        painter.galley(piece.pos, piece.galley.clone(), fg);
    }

    /// Handles the pointer on the text: dragging selects words, and a click on a highlight opens its menu.
    /// Returns true when a click was used, so that it doesn't also turn the page.
    pub fn pointer(&mut self, resp: &egui::Response, pieces: &[Piece]) -> bool {
        let ctx = &resp.ctx;
        if let Some(p) = resp.hover_pos() {
            if pieces.iter().any(|x| x.rect().contains(p)) {
                ctx.set_cursor_icon(egui::CursorIcon::Text);
            }
        }
        if resp.drag_started() {
            self.clear();
            self.drag_from = ctx.input(|i| i.pointer.press_origin()).and_then(|p| spot_at(pieces, p));
        }
        if let (Some(a), Some(p)) = (self.drag_from, resp.interact_pointer_pos()) {
            if let Some(b) = spot_at(pieces, p) {
                self.selection = (a != b).then(|| a.min(b)..a.max(b));
            }
            if resp.drag_stopped() {
                self.drag_from = None;
                if self.selection.is_some() {
                    self.menu = Some(Menu { at: p + Vec2::new(-90.0, 18.0), id: None });
                }
            }
        }
        if resp.clicked() {
            let open = self.menu.is_some() || self.selection.is_some();
            self.clear();
            if let Some(p) = resp.interact_pointer_pos() {
                let on_text = |s: Spot| pieces.iter().any(|x| x.block == s.0 && x.rects(&(s.1.saturating_sub(1)..s.1 + 1)).iter().any(|r| r.contains(p)));
                let hit = spot_at(pieces, p).filter(|s| on_text(*s));
                // The nearest gap between characters may be just past the highlight's last one.
                let found = hit.and_then(|s| self.highlight_at(s).or_else(|| self.highlight_at((s.0, s.1.saturating_sub(1)))));
                if let Some(id) = found.map(|a| a.id) {
                    self.menu = Some(Menu { at: p + Vec2::new(-90.0, 18.0), id: Some(id) });
                    return true;
                }
            }
            return open;
        }
        false
    }

    /// The menu on the selected words or on a highlight.
    pub fn menu(&mut self, ctx: &egui::Context, last_color: &'static str) -> Option<Act> {
        let menu = self.menu.as_ref()?;
        let on = menu.id.and_then(|id| self.items.iter().find(|a| a.id == id)).cloned();
        if menu.id.is_some() && on.is_none() {
            self.menu = None;
            return None;
        }
        let (id, mut act) = (menu.id, None);
        let mut edit = None;
        egui::Area::new(egui::Id::unique("mark-menu")).order(egui::Order::Foreground).fixed_pos(menu.at).constrain_to(ctx.content_rect().shrink(8.0)).show(ctx, |ui| {
            egui::Frame::NONE.fill(pal().reader_surface2).stroke(Stroke::new(pal().border_thin, pal().reader_muted)).corner_radius(pal().radius_md).inner_margin(10).show(ui, |ui| {
                reader_chrome(ui);
                if let Some((_, text)) = self.editing.as_mut().filter(|e| e.0 == id) {
                    act = match note_field(ui, text) {
                        Some(true) => Some(match id {
                            Some(id) => Act::Note(id, text.clone()),
                            None => Act::Add { color: last_color, note: text.clone() },
                        }),
                        Some(false) => Some(Act::Close),
                        None => None,
                    };
                    return;
                }
                if let Some(a) = on.as_ref().filter(|a| !a.note.is_empty()) {
                    ui.set_max_width(320.0);
                    ui.label(&a.note);
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    for (color, _) in COLORS {
                        if color_dot(ui, color, on.as_ref().is_some_and(|a| a.color == color)).clicked() {
                            act = Some(match id {
                                Some(id) => Act::Color(id, color),
                                None => Act::Add { color, note: String::new() },
                            });
                        }
                    }
                    let note = on.as_ref().map(|a| a.note.clone()).unwrap_or_default();
                    if ui.button(if note.is_empty() { t("notes.add_note") } else { t("notes.edit_note") }).clicked() {
                        edit = Some((id, note));
                    }
                    match id {
                        Some(id) => {
                            if ui.button(t("action.delete")).clicked() {
                                act = Some(Act::Delete(id));
                            }
                        }
                        None => {
                            if ui.button(t("notes.copy")).clicked() {
                                act = Some(Act::Copy);
                            }
                        }
                    }
                });
            });
        });
        if edit.is_some() {
            self.editing = edit;
        }
        act
    }

    /// The panel at the right with everything marked in this book.
    pub fn side_panel(&mut self, root: &mut egui::Ui, is_text: bool) -> Option<Act> {
        if !self.panel {
            return None;
        }
        let mut act = None;
        egui::Panel::right("reader-notes").exact_size(320.0).resizable(false).frame(egui::Frame::NONE.fill(pal().reader_surface).inner_margin(14)).show(root, |ui| {
            reader_chrome(ui);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t("notes.title")).strong().size(16.0).color(pal().reader_text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✖").on_hover_text(t("action.close")).clicked() {
                        self.panel = false;
                    }
                });
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().id_salt("notes-list").auto_shrink([false, false]).show(ui, |ui| {
                if self.items.is_empty() {
                    ui.label(RichText::new(if is_text { t("notes.none_text") } else { t("notes.none_comic") }).color(pal().reader_muted));
                }
                for a in &self.items {
                    // The menu on the page and the panel never type the same note at once.
                    let mut editing = if self.menu.is_none() { self.editing.take() } else { None };
                    let had = editing.is_some();
                    if let Some(x) = item(ui, a, is_text, pal().reader_muted, &mut editing) {
                        act = Some(x);
                    }
                    if self.menu.is_none() && (had || editing.is_some()) {
                        self.editing = editing;
                    } else if editing.is_some() {
                        self.menu = None;
                        self.editing = editing;
                    }
                    ui.separator();
                }
            });
        });
        act
    }

    /// Closes the menu after its action was carried out.
    pub fn done(&mut self) {
        self.clear();
    }
}

/// One annotation in a list: where it is, its words and note, and what can be done with it.
pub fn item(ui: &mut egui::Ui, a: &Annotation, is_text: bool, muted: Color32, editing: &mut Editing) -> Option<Act> {
    let mut act = None;
    let kind = if a.kind == Kind::Bookmark { format!("★ {}", t("notes.bookmark")) } else { t("notes.highlight").to_string() };
    let place = if is_text { t("reader.chapter") } else { t("notes.page") };
    let date = a.created_at.get(..10).unwrap_or("");
    ui.label(RichText::new(format!("{kind} · {place} {} · {date}", a.page + 1)).size(12.5).color(muted));
    if !a.quote.is_empty() {
        let bar = if a.kind == Kind::Highlight { mark_color(&a.color) } else { muted };
        let r = egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 0, top: 4, bottom: 4 }).show(ui, |ui| ui.add(egui::Label::new(&a.quote).wrap()));
        let r = r.response.rect;
        ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(4.0, r.height())), 0, bar);
    }
    let typing = editing.as_ref().is_some_and(|e| e.0 == Some(a.id));
    if typing {
        let text = &mut editing.as_mut().unwrap().1;
        match note_field(ui, text) {
            Some(true) => act = Some(Act::Note(a.id, text.clone())),
            Some(false) => *editing = None,
            None => {}
        }
    } else if !a.note.is_empty() {
        ui.add(egui::Label::new(RichText::new(&a.note).italics()).wrap());
    }
    ui.horizontal(|ui| {
        if ui.button(t("notes.go")).clicked() {
            act = Some(Act::Goto(a.id));
        }
        if !typing && ui.button(if a.note.is_empty() { t("notes.add_note") } else { t("notes.edit_note") }).clicked() {
            *editing = Some((Some(a.id), a.note.clone()));
        }
        if ui.button(t("action.delete")).clicked() {
            act = Some(Act::Delete(a.id));
        }
    });
    act
}

/// The box a note is typed in: Some(true) to save, Some(false) to cancel.
fn note_field(ui: &mut egui::Ui, text: &mut String) -> Option<bool> {
    let fresh = egui::Id::unique("note-field-open");
    let frame = ui.ctx().cumulative_frame_nr();
    let r = ui.scope(|ui| {
        // The box is a light card in the dark reader, so its text is the card's.
        ui.visuals_mut().override_text_color = Some(pal().text);
        ui.visuals_mut().text_edit_bg_color = Some(pal().panel);
        ui.add(egui::TextEdit::multiline(text).hint_text(t("notes.your_note")).desired_rows(3).desired_width(ui.available_width().min(290.0)).char_limit(annotations::MAX_TEXT))
    });
    // Take the keyboard when the box opens, not on every frame.
    let last: Option<u64> = ui.ctx().data(|d| d.get_temp(fresh));
    if last.is_none_or(|l| l + 1 < frame) {
        r.inner.request_focus();
    }
    ui.ctx().data_mut(|d| d.insert_temp(fresh, frame));
    ui.horizontal(|ui| {
        let save = ui.button(t("action.save")).clicked() || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. } if modifiers.command)));
        let cancel = ui.button(t("action.cancel")).clicked();
        save.then_some(true).or(cancel.then_some(false))
    })
    .inner
}

pub fn mark_color(id: &str) -> Color32 {
    let i = COLORS.iter().position(|c| c.0 == id).unwrap_or(0);
    pal().marks[i]
}

fn color_dot(ui: &mut egui::Ui, color: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
    ui.painter().circle_filled(rect.center(), 11.0, mark_color(color));
    if on || resp.hovered() || resp.has_focus() {
        ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(2.0_f32, pal().reader_text));
    }
    let name = match color {
        "blue" => t("notes.blue"),
        "pink" => t("notes.pink"),
        "green" => t("notes.green"),
        _ => t("notes.yellow"),
    };
    resp.on_hover_text(name)
}

fn ribbon(painter: &egui::Painter, at: Pos2) {
    let (w, h) = (8.0, 18.0);
    let c = pal().highlight;
    // Two halves, because the notched shape isn't convex.
    for (outer, inner) in [(0.0, w / 2.0), (w, w / 2.0)] {
        painter.add(egui::Shape::convex_polygon(vec![at + Vec2::new(outer, 0.0), at + Vec2::new(inner, 0.0), at + Vec2::new(inner, h * 0.7), at + Vec2::new(outer, h)], c, Stroke::NONE));
    }
}

/// The bookmark and list buttons of the toolbar; the first returns true when pressed.
pub fn buttons(ui: &mut egui::Ui, notes: &mut Notes, on: bool) -> bool {
    let (icon, tip) = if on { ("★", t("notes.remove_bookmark")) } else { ("☆", t("notes.add_bookmark")) };
    let pressed = ui.button(icon).on_hover_text(format!("{tip} (B)")).clicked();
    let n = notes.items.len();
    let label = if n == 0 { t("notes.notes").to_string() } else { format!("{} {n}", t("notes.notes")) };
    if ui.button(label).on_hover_text(t("notes.title")).clicked() {
        notes.panel = !notes.panel;
    }
    pressed
}

/// The user's last highlight colour, which "Add note" uses.
pub fn last_color(core: &CoreRef, user: i64) -> &'static str {
    let saved = core.db.setting(&format!("reader.{user}.mark_color")).unwrap_or_default();
    COLORS.iter().map(|c| c.0).find(|c| *c == saved).unwrap_or(COLORS[0].0)
}

/// Everything about an open book that saving an annotation needs.
pub struct Target<'a> {
    pub core: &'a CoreRef,
    pub user: i64,
    pub book: i64,
    /// The page of a comic, or the chapter of a text book.
    pub page: usize,
    pub blocks: Option<&'a [Block]>,
}

impl Target<'_> {
    /// Adds a bookmark here, or removes the one that is here. One with a note is shown in the list instead.
    pub fn toggle_bookmark(&self, notes: &mut Notes, there: Option<Annotation>) -> Result<(), String> {
        match there {
            Some(a) if !a.note.is_empty() => notes.panel = true,
            Some(a) => {
                annotations::delete(&self.core.db, self.user, a.id)?;
            }
            None => {
                let at = notes.visible.as_ref().filter(|_| self.blocks.is_some()).map(|v| v.start).unwrap_or((0, 0));
                let quote = self.blocks.map(|b| annotations::snippet(b, at)).unwrap_or_default();
                annotations::add(&self.core.db, self.user, self.book, &New { kind: Kind::Bookmark, page: self.page, range: at..at, quote, note: String::new(), color: String::new() })?;
            }
        }
        Ok(())
    }

    pub fn selected_text(&self, notes: &Notes) -> Option<String> {
        annotations::quote(self.blocks?, notes.selection.as_ref()?)
    }

    /// Carries out everything but [`Act::Goto`], which is the reader's own.
    pub fn act(&self, ctx: &egui::Context, notes: &mut Notes, act: Act) -> Result<(), String> {
        let db = &self.core.db;
        match act {
            Act::Add { color, note } => {
                if let (Some(range), Some(quote)) = (notes.selection.clone(), self.selected_text(notes)) {
                    annotations::add(db, self.user, self.book, &New { kind: Kind::Highlight, page: self.page, range, quote, note, color: color.into() })?;
                    let _ = db.set_setting(&format!("reader.{}.mark_color", self.user), color);
                }
            }
            Act::Color(id, color) => {
                annotations::update(db, self.user, id, None, Some(color))?;
            }
            Act::Note(id, note) => {
                annotations::update(db, self.user, id, Some(&note), None)?;
            }
            Act::Delete(id) => {
                annotations::delete(db, self.user, id)?;
            }
            Act::Copy => {
                if let Some(text) = self.selected_text(notes) {
                    ctx.copy_text(text);
                }
            }
            Act::Goto(_) | Act::Close => {}
        }
        notes.done();
        Ok(())
    }
}

/// The "Bookmarks" page of the library window: every bookmark and highlight, newest first.
#[derive(Default)]
pub struct Library {
    pub dirty: bool,
    loaded: bool,
    filter: Filter,
    page: i64,
    rows: Vec<annotations::Listed>,
    total: i64,
    editing: Editing,
}

const LIBRARY_PAGE: i64 = 40;

pub fn show_library(app: &mut super::App, ui: &mut egui::Ui) {
    let core = app.core.clone();
    let st = &mut app.bookmarks;
    if st.dirty || !st.loaded {
        match annotations::list(&core.db, &app.access, &st.filter, st.page * LIBRARY_PAGE, LIBRARY_PAGE) {
            Ok((rows, total)) => (st.rows, st.total) = (rows, total),
            Err(e) => app.toasts.push((e.to_string(), std::time::Instant::now(), true)),
        }
        (st.dirty, st.loaded) = (false, true);
        if st.rows.is_empty() && st.page > 0 {
            // The last one on this page was deleted.
            st.page = (st.total - 1).max(0) / LIBRARY_PAGE;
            st.dirty = true;
        }
    }
    section_title(ui, t("notes.title"));
    ui.horizontal(|ui| {
        for (kind, label) in [(None, t("notes.all")), (Some(Kind::Bookmark), t("notes.bookmarks")), (Some(Kind::Highlight), t("notes.highlights"))] {
            if chip(ui, label, st.filter.kind == kind).clicked() {
                st.filter.kind = kind;
                (st.page, st.dirty) = (0, true);
            }
        }
        if ui.add(egui::TextEdit::singleline(&mut st.filter.query).hint_text(t("notes.search")).desired_width(280.0)).changed() {
            (st.page, st.dirty) = (0, true);
        }
    });
    ui.add_space(10.0);
    let mut act = None;
    egui::ScrollArea::vertical().id_salt("bookmarks").auto_shrink([false, false]).show(ui, |ui| {
        if st.rows.is_empty() {
            muted(ui, if st.filter == Filter::default() { t("notes.none") } else { t("notes.no_match") });
        }
        for l in &st.rows {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(56.0, 84.0), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    cover_or_placeholder(ui, &mut app.thumbs, Some(ThumbKey::Book(l.annotation.book_id)), &l.book_title, rect);
                }
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_max_width(760.0);
                    let number = if l.book_number.is_empty() { String::new() } else { format!(" #{}", l.book_number) };
                    ui.label(RichText::new(format!("{}{number}  {}", l.series_name, l.book_title)).strong().color(pal().text));
                    if let Some(a) = item(ui, &l.annotation, l.is_text, pal().muted, &mut st.editing) {
                        act = Some(a);
                    }
                });
            });
            ui.separator();
        }
        let pages = (st.total + LIBRARY_PAGE - 1) / LIBRARY_PAGE;
        if pages > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(st.page > 0, egui::Button::new("◀")).clicked() {
                    (st.page, st.dirty) = (st.page - 1, true);
                }
                ui.label(format!("{} / {pages}", st.page + 1));
                if ui.add_enabled(st.page + 1 < pages, egui::Button::new("▶")).clicked() {
                    (st.page, st.dirty) = (st.page + 1, true);
                }
            });
        }
    });
    let r = match act {
        Some(Act::Goto(id)) => {
            if let Some(a) = st.rows.iter().find(|l| l.annotation.id == id).map(|l| l.annotation.clone()) {
                let ctx = ui.ctx().clone();
                app.open_reader(&ctx, a.book_id);
                if let Some(r) = app.reader.as_mut().filter(|r| r.book.id == a.book_id) {
                    r.show_note(&core, &a);
                }
            }
            return;
        }
        Some(Act::Note(id, note)) => {
            st.editing = None;
            annotations::update(&core.db, app.user.id, id, Some(&note), None).map(|_| ())
        }
        Some(Act::Delete(id)) => annotations::delete(&core.db, app.user.id, id).map(|_| ()),
        _ => Ok(()),
    };
    if let Err(e) = r {
        app.toast_err(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::text::{LayoutJob, TextFormat};

    fn piece(ctx: &egui::Context, text: &str, from: usize, pos: Pos2, width: f32) -> Piece {
        let mut job = LayoutJob::single_section(text.to_string(), TextFormat::default());
        job.wrap.max_width = width;
        Piece { block: 3, from, galley: ctx.fonts_mut(|f| f.layout_job(job)), pos, width }
    }

    #[test]
    fn the_pointer_and_the_drawing_agree_on_characters() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            // Wrapped rows, a line break and letters of more than one byte.
            let text = "Één café by the harbour,\nand 😀 the lamp swung over quiet water";
            let p = piece(ui.ctx(), text, 10, Pos2::new(50.0, 100.0), 120.0);
            assert_eq!(p.len(), text.chars().count());
            assert!(p.galley.rows.len() > 2);
            for i in (0..text.chars().count()).filter(|&i| text.chars().nth(i) != Some('\n')) {
                let r = p.rects(&(10 + i..11 + i));
                assert_eq!(r.len(), 1, "character {i}");
                if r[0].width() > 2.0 {
                    let left = Pos2::new(r[0].left() + 0.5, r[0].center().y);
                    assert_eq!(spot_at(std::slice::from_ref(&p), left), Some((3, 10 + i)), "character {i}");
                }
            }
            assert!(p.rects(&(0..10)).is_empty(), "characters before this piece aren't in it");
        });
        out.textures_delta.clear();
    }
}
