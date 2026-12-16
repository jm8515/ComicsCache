//! The comic reader (single page, double page, book, webtoon; fit modes; left-to-right or right-to-left)
//! and the text EPUB reader (scrolling or book pages). Both can go full screen. Pages decode on a
//! background thread and stay cached around the current position; progress is saved as you read.
//! Comic pages turn with a paper curl or a card flip (a reader setting), by click, key or dragging a page.

mod book;
mod curl;

use super::widgets::*;
use super::App;
use crate::auth::Access;
use crate::ctx::CoreRef;
use crate::formats::epub::{Block, Epub};
use crate::i18n::t;
use crate::models::Book;
use crossbeam_channel::{unbounded, Receiver, Sender};
use egui::{Pos2, Rect, RichText, Vec2};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Single,
    Double,
    /// Two pages side by side while the reading area is wider than tall, one page otherwise.
    Book,
    Webtoon,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Screen,
    Width,
    Height,
    Original,
}

/// A page turning over (or being pulled back) between two spreads.
struct Turn {
    /// First page of the spread whose leading page lifts.
    upper: usize,
    /// First page of the spread underneath, shown once the page is over.
    lower: usize,
    /// 0 lies flat on `upper`, 1 is turned over onto `lower`.
    progress: f32,
    /// Where an animated turn is heading; None while the pointer holds the page.
    target: Option<f32>,
    /// Height the page is held at, as a share of the page (near the bottom for clicks and keys).
    grab: f32,
    /// The pointer took hold of the flat page (true) or of the page already over (false), at this x.
    held: Option<(bool, f32)>,
    /// Width of the turning page last frame, for turning drags into progress.
    width: f32,
}

struct EpubView {
    epub: Epub,
    chapter: usize,
    blocks: Vec<Block>,
    font: f32,
    light: bool,
    images: HashMap<String, Option<egui::TextureHandle>>,
    reset_scroll: bool,
    /// Book pages instead of one scrolling column.
    book: bool,
    pages: book::BookView,
}

pub struct ReaderState {
    pub book: Book,
    series_name: String,
    count: usize,
    page: usize,
    mode: Mode,
    fit: Fit,
    rtl: bool,
    zoom: f32,
    show_bar: bool,
    req: Option<Sender<usize>>,
    res: Option<Receiver<(usize, Result<egui::ColorImage, String>)>>,
    tex: HashMap<usize, egui::TextureHandle>,
    pending: HashSet<usize>,
    errors: HashMap<usize, String>,
    saved: Option<usize>,
    finished: bool,
    next_book: Option<Book>,
    epub: Option<EpubView>,
    user_id: i64,
    opened: Instant,
    /// The reading area was wider than tall last frame (Book mode shows two pages then).
    landscape: bool,
    /// The reader switched the window to full screen, so it switches back on close.
    fs_entered: bool,
    turn_style: curl::Style,
    turn: Option<Turn>,
}

fn decode_page(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let mut img = crate::imaging::decode(bytes)?;
    // GPUs limit texture size; very tall webtoon strips are scaled to fit.
    let max = 8000u32;
    if img.width() > max || img.height() > max {
        let s = max as f32 / img.width().max(img.height()) as f32;
        img = img.resize(
            (img.width() as f32 * s) as u32,
            (img.height() as f32 * s) as u32,
            image::imageops::FilterType::Triangle,
        );
    }
    let rgba = img.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

fn pref(core: &CoreRef, user: i64, key: &str) -> Option<String> {
    core.db.setting(&format!("reader.{user}.{key}"))
}

/// The pages shown together starting at `page`: one page, or two side by side when `two` is on, except the
/// cover, the last page and wide (double-spread) pages, which stay alone.
fn spread_at(two: bool, page: usize, count: usize, wide: impl Fn(usize) -> bool) -> Vec<usize> {
    if !two || page == 0 || page + 1 >= count || wide(page) || wide(page + 1) {
        vec![page]
    } else {
        vec![page, page + 1]
    }
}

fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// Full screen on or off for the window the reader is in.
fn toggle_fullscreen(ctx: &egui::Context, entered: &mut bool) {
    let on = !is_fullscreen(ctx);
    *entered = on;
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
}

/// Leaves full screen when closing the book, if the reader turned it on.
fn leave_fullscreen(ctx: &egui::Context, entered: &mut bool) {
    if *entered && is_fullscreen(ctx) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
    }
    *entered = false;
}

fn fullscreen_button(ui: &mut egui::Ui, ctx: &egui::Context, entered: &mut bool) {
    let label = if is_fullscreen(ctx) {
        t("reader.exit_full_screen")
    } else {
        t("reader.full_screen")
    };
    if ui
        .button(format!("⛶ {label}"))
        .on_hover_text("F11")
        .clicked()
    {
        toggle_fullscreen(ctx, entered);
    }
}

impl ReaderState {
    pub fn open(
        ctx: &egui::Context,
        core: &CoreRef,
        access: &Access,
        book_id: i64,
    ) -> Result<ReaderState, String> {
        let card = crate::repo::book_card_by_id(&core.db, access, book_id)
            .ok_or("That book isn't available")?;
        let book = card.book.clone();
        let series = crate::repo::series(&core.db, book.series_id).ok().flatten();
        let start = card
            .progress
            .as_ref()
            .filter(|p| !p.completed)
            .map(|p| p.page.max(0) as usize)
            .unwrap_or(0);
        let next_book = crate::repo::adjacent_book(&core.db, access, &book, true);
        let mut st = ReaderState {
            series_name: card.series_name.clone(),
            count: 0,
            page: start,
            mode: match pref(core, access.user_id, "mode").as_deref() {
                Some("double") => Mode::Double,
                Some("book") => Mode::Book,
                Some("webtoon") => Mode::Webtoon,
                _ => Mode::Single,
            },
            fit: match pref(core, access.user_id, "fit").as_deref() {
                Some("width") => Fit::Width,
                Some("height") => Fit::Height,
                Some("original") => Fit::Original,
                _ => Fit::Screen,
            },
            rtl: false,
            zoom: 1.0,
            show_bar: true,
            req: None,
            res: None,
            tex: HashMap::new(),
            pending: HashSet::new(),
            errors: HashMap::new(),
            saved: None,
            finished: false,
            next_book,
            epub: None,
            user_id: access.user_id,
            opened: Instant::now(),
            landscape: ctx.content_rect().width() > ctx.content_rect().height(),
            fs_entered: false,
            turn_style: curl::Style::from_setting(pref(core, access.user_id, "turn").as_deref()),
            turn: None,
            book,
        };
        if let Some(s) = &series {
            match s.reading_direction.as_str() {
                "rtl" => st.rtl = true,
                "webtoon" => st.mode = Mode::Webtoon,
                _ => {}
            }
        }
        if (st.book.format == "epub" || st.book.format == "mobi") && st.book.is_text {
            let path = std::path::Path::new(&st.book.path);
            let mut epub = if st.book.format == "mobi" {
                crate::formats::mobi::open(path)?
            } else {
                Epub::open(path)?
            };
            let chapter = start.min(epub.chapter_count().saturating_sub(1));
            let blocks = epub.chapter(chapter);
            st.count = epub.chapter_count();
            st.page = chapter;
            let book = pref(core, access.user_id, "epub_layout").as_deref() == Some("book");
            st.epub = Some(EpubView {
                epub,
                chapter,
                blocks,
                font: 18.0,
                light: false,
                images: HashMap::new(),
                reset_scroll: true,
                book,
                pages: book::BookView::default(),
            });
            return Ok(st);
        }
        let mut src = crate::formats::open(std::path::Path::new(&st.book.path))?;
        st.count = src.pages().len();
        if st.count == 0 {
            return Err("This book has no pages to show".into());
        }
        st.page = st.page.min(st.count - 1);
        let (req_tx, req_rx) = unbounded::<usize>();
        let (res_tx, res_rx) = unbounded();
        let ctx2 = ctx.clone();
        std::thread::Builder::new()
            .name("page-loader".into())
            .spawn(move || {
                while let Ok(i) = req_rx.recv() {
                    let r = src.page(i).and_then(|b| decode_page(&b));
                    if res_tx.send((i, r)).is_err() {
                        return;
                    }
                    ctx2.request_repaint();
                }
            })
            .map_err(|e| e.to_string())?;
        st.req = Some(req_tx);
        st.res = Some(res_rx);
        Ok(st)
    }

    /// The series and book title, for the reader window's title bar.
    pub fn title(&self) -> String {
        let book = self.book.display_title();
        if self.series_name.is_empty() {
            book
        } else {
            format!("{}  {book}", self.series_name)
        }
    }

    /// Moves to a page (used when opening a book at a specific page).
    pub fn jump(&mut self, page: usize) {
        self.page = page.min(self.count.saturating_sub(1));
        self.finished = false;
    }

    fn want(&mut self, i: usize) {
        if i < self.count
            && !self.tex.contains_key(&i)
            && !self.pending.contains(&i)
            && !self.errors.contains_key(&i)
        {
            if let Some(tx) = &self.req {
                let _ = tx.send(i);
                self.pending.insert(i);
            }
        }
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.res else { return };
        let got: Vec<_> = rx.try_iter().collect();
        for (i, r) in got {
            self.pending.remove(&i);
            match r {
                Ok(ci) => {
                    let tex = ctx.load_texture(
                        format!("page-{}-{i}", self.book.id),
                        ci,
                        egui::TextureOptions::LINEAR,
                    );
                    self.tex.insert(i, tex);
                }
                Err(e) => {
                    self.errors.insert(i, e);
                }
            }
        }
    }

    fn evict(&mut self, keep_from: usize, keep_to: usize) {
        if self.tex.len() > 24 {
            self.tex
                .retain(|i, _| *i + 4 >= keep_from && *i <= keep_to + 8);
        }
    }

    fn aspect(&self, i: usize) -> Option<f32> {
        self.tex
            .get(&i)
            .map(|t| t.resolution()[0] as f32 / t.resolution()[1] as f32)
    }

    fn is_wide(&self, i: usize) -> bool {
        self.aspect(i).map(|a| a > 1.0).unwrap_or(false)
    }

    /// Two pages side by side: always in Double mode, and in Book mode while the area is landscape.
    fn two(&self) -> bool {
        self.mode == Mode::Double || (self.mode == Mode::Book && self.landscape)
    }

    /// Pages shown together at `page` in double or book mode (the cover and wide pages stay alone).
    fn spread(&self, page: usize) -> Vec<usize> {
        spread_at(self.two(), page, self.count, |i| self.is_wide(i))
    }

    /// First page of the spread after the one at `page`, if there is one.
    fn next_start(&self, page: usize) -> Option<usize> {
        let next = page + self.spread(page).len();
        (next < self.count).then_some(next)
    }

    /// First page of the spread before the one at `page`, if there is one.
    fn prev_start(&self, page: usize) -> Option<usize> {
        let prev = page.checked_sub(1)?;
        // Land on the start of the previous spread.
        Some(
            if self.two() && prev > 1 && self.spread(prev - 1).len() == 2 {
                prev - 1
            } else {
                prev
            },
        )
    }

    fn step_forward(&mut self) {
        match self.next_start(self.page) {
            Some(next) => {
                self.animate_turn(self.page, next, true);
                self.page = next;
            }
            None => {
                self.turn = None;
                self.finished = true;
            }
        }
    }

    fn step_back(&mut self) {
        self.finished = false;
        if let Some(prev) = self.prev_start(self.page) {
            self.animate_turn(prev, self.page, false);
            self.page = prev;
        }
    }

    /// Starts the page-turn animation from the spread at `upper` to the one at `lower` (turning forward),
    /// or back from `lower` to `upper`. A turn still running is finished first.
    fn animate_turn(&mut self, upper: usize, lower: usize, forward: bool) {
        if self.turn_style == curl::Style::Off || self.mode == Mode::Webtoon {
            self.turn = None;
            return;
        }
        let width = self.turn.as_ref().map(|t| t.width).unwrap_or(0.0);
        let (progress, target) = if forward { (0.0, 1.0) } else { (1.0, 0.0) };
        self.turn = Some(Turn {
            upper,
            lower,
            progress,
            target: Some(target),
            grab: 0.92,
            held: None,
            width,
        });
    }

    /// Takes hold of a page with the pointer at `pos` (a share of the reading area's width, 0 left … 1
    /// right, and of its height): the leading half turns the page forward, the other half pulls the
    /// previous one back.
    fn take_hold(&mut self, x: f32, across: f32, down: f32) {
        if self.turn_style == curl::Style::Off || self.finished {
            return;
        }
        let ahead = if self.rtl { across < 0.5 } else { across > 0.5 };
        let grab = down.clamp(0.0, 1.0);
        let width = self.turn.as_ref().map(|t| t.width).unwrap_or(0.0);
        let turn = if ahead {
            self.next_start(self.page).map(|next| Turn {
                upper: self.page,
                lower: next,
                progress: 0.0,
                target: None,
                grab,
                held: Some((true, x)),
                width,
            })
        } else {
            self.prev_start(self.page).map(|prev| Turn {
                upper: prev,
                lower: self.page,
                progress: 1.0,
                target: None,
                grab,
                held: Some((false, x)),
                width,
            })
        };
        if turn.is_some() {
            self.turn = turn;
        }
    }

    /// Moves a held page to follow the pointer.
    fn drag_to(&mut self, x: f32, down: f32) {
        let rtl = self.rtl;
        if let Some(t) = self.turn.as_mut() {
            if let Some((forward, start)) = t.held {
                // Towards the spine is leftwards for left-to-right books.
                let along = if rtl { x - start } else { start - x };
                t.progress = curl::held_progress(along, t.width, forward);
                if forward {
                    t.grab = down.clamp(0.0, 1.0);
                }
            }
        }
    }

    /// Lets go of a held page: it settles over or back, and the reader lands on that spread.
    fn let_go(&mut self) {
        if let Some(t) = self.turn.as_mut() {
            if let Some((forward, _)) = t.held.take() {
                t.target = Some(curl::settle(t.progress, forward));
            }
        }
    }

    /// Moves an animated turn on by `dt` seconds; true while it's still moving.
    fn advance_turn(&mut self, dt: f32) -> bool {
        let Some(t) = self.turn.as_mut() else {
            return false;
        };
        let Some(target) = t.target else { return true };
        t.progress = curl::step_towards(t.progress, target, dt);
        if t.progress == target {
            let land = if target >= 0.5 { t.lower } else { t.upper };
            self.turn = None;
            if self.page != land {
                self.page = land;
                self.finished = false;
            }
            return false;
        }
        true
    }

    fn save_progress(&mut self, core: &CoreRef) {
        let last_shown = self.page + self.spread(self.page).len() - 1;
        if self.saved == Some(self.page) && !self.finished {
            return;
        }
        let completed = self.finished || last_shown + 1 >= self.count;
        let _ = crate::repo::set_progress(
            &core.db,
            self.user_id,
            self.book.id,
            self.page as i64,
            completed,
            "",
            "desktop",
        );
        self.saved = Some(self.page);
    }
}

fn fitted_size(fit: Fit, img: Vec2, avail: Vec2, zoom: f32) -> Vec2 {
    let s = match fit {
        Fit::Screen => (avail.x / img.x).min(avail.y / img.y),
        Fit::Width => avail.x / img.x,
        Fit::Height => avail.y / img.y,
        Fit::Original => 1.0,
    };
    img * s * zoom
}

pub fn show(app: &mut App, root: &mut egui::Ui) {
    let ctx = &root.ctx().clone();
    let core = app.core.clone();
    if app
        .reader
        .as_ref()
        .map(|r| r.epub.is_some())
        .unwrap_or(false)
    {
        show_epub(app, root);
        return;
    }
    let Some(r) = app.reader.as_mut() else { return };
    r.receive(ctx);
    // Keyboard
    let mut close = false;
    let mut full_key = false;
    let (fwd, back, first, last, toggle) = ctx.input(|i| {
        use egui::Key::*;
        let right = i.key_pressed(ArrowRight) || i.key_pressed(D);
        let left = i.key_pressed(ArrowLeft) || i.key_pressed(A);
        let (f, b) = if r.rtl { (left, right) } else { (right, left) };
        close = i.key_pressed(Escape);
        full_key = i.key_pressed(F11) || i.key_pressed(F);
        (
            f || i.key_pressed(Space) || i.key_pressed(PageDown),
            b || i.key_pressed(PageUp),
            i.key_pressed(Home),
            i.key_pressed(End),
            i.key_pressed(M),
        )
    });
    // Escape leaves full screen first, then closes the book.
    if close && is_fullscreen(ctx) {
        close = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        r.fs_entered = false;
    }
    if full_key {
        toggle_fullscreen(ctx, &mut r.fs_entered);
    }
    if r.mode != Mode::Webtoon {
        if fwd {
            r.step_forward();
        }
        if back {
            r.step_back();
        }
    }
    if first {
        r.turn = None;
        r.page = 0;
        r.finished = false;
    }
    if last {
        r.turn = None;
        r.page = r.count - 1;
    }
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    if r.advance_turn(dt) {
        ctx.request_repaint();
    }
    if toggle {
        r.show_bar = !r.show_bar;
    }
    // Prefetch around the current page.
    let spread = r.spread(r.page);
    let around: Vec<usize> = spread
        .iter()
        .copied()
        .chain((1..=4).map(|d| r.page + d))
        .chain(r.page.checked_sub(1))
        .collect();
    let turning: Vec<usize> = r
        .turn
        .as_ref()
        .map(|t| {
            [t.upper, t.lower]
                .iter()
                .flat_map(|&s| r.spread(s))
                .collect()
        })
        .unwrap_or_default();
    for i in around.into_iter().chain(turning) {
        r.want(i);
    }
    let (p0, p1) = (r.page, r.page + 6);
    r.evict(p0, p1);

    let mut go_next_book = None;
    if r.show_bar {
        egui::Panel::top("reader-top")
            .frame(
                egui::Frame::NONE
                    .fill(pal().reader_surface)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(root, |ui| {
                reader_chrome(ui);
                super::window_frame::drag_area(ui, ui.max_rect().expand2(egui::vec2(12.0, 8.0)));
                ui.horizontal(|ui| {
                    if ui.button(format!("⬅ {}", t("action.close"))).clicked() {
                        close = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{}  {}", r.series_name, r.book.display_title()))
                                .strong()
                                .color(pal().reader_text),
                        )
                        .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::window_frame::controls(ui, pal().reader_text);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        fullscreen_button(ui, ctx, &mut r.fs_entered);
                        if ui.button("➕").clicked() {
                            r.zoom = (r.zoom * 1.2).min(5.0);
                        }
                        ui.label(format!("{:.0}%", r.zoom * 100.0));
                        if ui.button("➖").clicked() {
                            r.zoom = (r.zoom / 1.2).max(0.3);
                        }
                        let dir = if r.rtl {
                            t("reader.rtl")
                        } else {
                            t("reader.ltr")
                        };
                        if ui.button(format!("↔ {dir}")).clicked() {
                            r.rtl = !r.rtl;
                        }
                        let fits = [
                            (Fit::Screen, t("reader.fit_screen")),
                            (Fit::Width, t("reader.fit_width")),
                            (Fit::Height, t("reader.fit_height")),
                            (Fit::Original, t("reader.fit_original")),
                        ];
                        let before = r.fit;
                        egui::ComboBox::from_id_salt("fit")
                            .selected_text(fits.iter().find(|f| f.0 == r.fit).unwrap().1)
                            .show_ui(ui, |ui| {
                                for (v, l) in fits {
                                    ui.selectable_value(&mut r.fit, v, l);
                                }
                            });
                        let modes = [
                            (Mode::Single, t("reader.single")),
                            (Mode::Double, t("reader.double")),
                            (Mode::Book, t("reader.book")),
                            (Mode::Webtoon, t("reader.webtoon")),
                        ];
                        let before_mode = r.mode;
                        egui::ComboBox::from_id_salt("mode")
                            .selected_text(modes.iter().find(|m| m.0 == r.mode).unwrap().1)
                            .show_ui(ui, |ui| {
                                for (v, l) in modes {
                                    ui.selectable_value(&mut r.mode, v, l);
                                }
                            });
                        if before != r.fit {
                            let _ = core.db.set_setting(
                                &format!("reader.{}.fit", r.user_id),
                                &format!("{:?}", r.fit).to_lowercase(),
                            );
                        }
                        if before_mode != r.mode {
                            let _ = core.db.set_setting(
                                &format!("reader.{}.mode", r.user_id),
                                &format!("{:?}", r.mode).to_lowercase(),
                            );
                        }
                        if r.mode != Mode::Webtoon {
                            let turns = [
                                (curl::Style::Curl, t("reader.turn_curl")),
                                (curl::Style::Flip, t("reader.turn_flip")),
                                (curl::Style::Off, t("reader.turn_off")),
                            ];
                            let before_turn = r.turn_style;
                            egui::ComboBox::from_id_salt("turn")
                                .selected_text(
                                    turns.iter().find(|s| s.0 == r.turn_style).unwrap().1,
                                )
                                .show_ui(ui, |ui| {
                                    for (v, l) in turns {
                                        ui.selectable_value(&mut r.turn_style, v, l);
                                    }
                                })
                                .response
                                .on_hover_text(t("reader.page_turn"));
                            if before_turn != r.turn_style {
                                r.turn = None;
                                let _ = core.db.set_setting(
                                    &format!("reader.{}.turn", r.user_id),
                                    r.turn_style.setting(),
                                );
                            }
                        }
                    });
                });
            });
        egui::Panel::bottom("reader-bottom")
            .frame(
                egui::Frame::NONE
                    .fill(pal().reader_surface)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(root, |ui| {
                reader_chrome(ui);
                ui.horizontal(|ui| {
                    let shown = r.spread(r.page);
                    let label = if shown.len() == 2 {
                        format!("{}-{} / {}", r.page + 1, r.page + 2, r.count)
                    } else {
                        format!("{} / {}", r.page + 1, r.count)
                    };
                    ui.label(RichText::new(label).color(pal().reader_text).monospace());
                    let mut p = r.page;
                    let w = ui.available_width() - 20.0;
                    ui.spacing_mut().slider_width = w.max(100.0);
                    if ui
                        .add(
                            egui::Slider::new(&mut p, 0..=r.count.saturating_sub(1))
                                .show_value(false),
                        )
                        .changed()
                    {
                        r.turn = None;
                        r.page = p;
                        r.finished = false;
                    }
                });
            });
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal().reader_bg))
        .show(root, |ui| {
            let full = ui.max_rect();
            r.landscape = full.width() > full.height();
            match r.mode {
                Mode::Webtoon => draw_webtoon(ui, r),
                _ => draw_paged(ui, r, full),
            }
            if r.finished {
                let area = Rect::from_center_size(full.center(), Vec2::new(420.0, 170.0));
                ui.painter().rect_filled(area, 12, pal().reader_surface);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(18.0)));
                child.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(t("reader.finished"))
                            .size(20.0)
                            .strong()
                            .color(pal().reader_text),
                    );
                    ui.add_space(8.0);
                    if let Some(nb) = &r.next_book {
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                t("reader.up_next"),
                                nb.display_title()
                            ))
                            .color(pal().reader_muted),
                        );
                        ui.add_space(6.0);
                        if primary_button(ui, t("reader.read_next")).clicked() {
                            go_next_book = Some(nb.id);
                        }
                    }
                    if ui.button(t("reader.back_to_series")).clicked() {
                        close = true;
                    }
                });
            }
        });
    r.save_progress(&core);
    if close || go_next_book.is_some() {
        leave_fullscreen(ctx, &mut r.fs_entered);
    }
    if !r.tex.contains_key(&r.page) && r.opened.elapsed().as_secs() < 30 {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
    if let Some(nb) = go_next_book {
        app.open_reader(ctx, nb);
        return;
    }
    if close {
        app.close_reader(ctx);
    }
}

fn draw_page(ui: &egui::Ui, r: &ReaderState, i: usize, rect: Rect) {
    match r.tex.get(&i) {
        Some(tex) => {
            egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
                .paint_at(ui, rect);
        }
        None => {
            ui.painter().rect_filled(rect, 4, pal().reader_surface2);
            let msg = r
                .errors
                .get(&i)
                .cloned()
                .unwrap_or_else(|| t("reader.loading").to_string());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                egui::FontId::proportional(15.0),
                pal().reader_muted,
            );
        }
    }
}

/// Where the pages of the spread starting at `start` go, left to right on screen, relative to the spread's
/// top-left corner, and the spread's size, for a reading area of `avail`.
fn layout(r: &ReaderState, start: usize, avail: Vec2) -> (Vec<(usize, Rect)>, Vec2) {
    let pages = r.spread(start);
    let sizes: Vec<Vec2> = pages
        .iter()
        .map(|&i| {
            r.tex
                .get(&i)
                .map(|t| Vec2::new(t.resolution()[0] as f32, t.resolution()[1] as f32))
                .unwrap_or(Vec2::new(avail.y * 0.66, avail.y))
        })
        .collect();
    // Fit the whole spread as one picture.
    let total = Vec2::new(sizes.iter().map(|s| s.x / s.y).sum::<f32>(), 1.0);
    let size = fitted_size(r.fit, total * 1000.0, avail, r.zoom);
    let order: Vec<usize> = if r.rtl {
        (0..pages.len()).rev().collect()
    } else {
        (0..pages.len()).collect()
    };
    let mut x = 0.0;
    let mut out = Vec::with_capacity(pages.len());
    for k in order {
        let w = size.y * sizes[k].x / sizes[k].y;
        out.push((
            pages[k],
            Rect::from_min_size(Pos2::new(x, 0.0), Vec2::new(w, size.y)),
        ));
        x += w;
    }
    (out, size)
}

/// The spread at `start`, centred in `full`, in screen coordinates.
fn placed(r: &ReaderState, start: usize, full: Rect) -> Vec<(usize, Rect)> {
    let (rel, size) = layout(r, start, full.size());
    let origin = full.center() - size / 2.0;
    rel.into_iter()
        .map(|(i, rect)| (i, rect.translate(origin.to_vec2())))
        .collect()
}

fn draw_paged(ui: &mut egui::Ui, r: &mut ReaderState, full: Rect) {
    let (rel, spread_size) = layout(r, r.page, full.size());
    let avail = full.size();
    let scroll_needed = spread_size.x > avail.x + 1.0 || spread_size.y > avail.y + 1.0;
    let mut clicked_at: Option<Pos2> = None;
    if scroll_needed {
        // Zoomed in: pages change at once, and dragging moves around the page.
        r.turn = None;
        egui::ScrollArea::both()
            .id_salt(("pg", r.page))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(spread_size.max(avail), egui::Sense::click());
                let origin = Pos2::new(
                    rect.left() + ((rect.width() - spread_size.x) / 2.0).max(0.0),
                    rect.top() + ((rect.height() - spread_size.y) / 2.0).max(0.0),
                );
                for &(i, rc) in &rel {
                    draw_page(ui, r, i, rc.translate(origin.to_vec2()));
                }
                if resp.clicked() {
                    clicked_at = resp
                        .interact_pointer_pos()
                        .map(|p| p - rect.min.to_vec2() + full.min.to_vec2());
                }
            });
    } else {
        let sense = if r.turn_style == curl::Style::Off {
            egui::Sense::click()
        } else {
            egui::Sense::click_and_drag()
        };
        let resp = ui.allocate_rect(full, sense);
        let origin = full.center() - spread_size / 2.0;
        if !draw_turn(ui, r, full) {
            for &(i, rc) in &rel {
                draw_page(ui, r, i, rc.translate(origin.to_vec2()));
            }
        }
        // Dragging a page turns it, following the pointer.
        let down = |p: Pos2| (p.y - origin.y) / spread_size.y.max(1.0);
        if resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                r.take_hold(p.x, (p.x - full.left()) / full.width().max(1.0), down(p));
            }
        }
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                r.drag_to(p.x, down(p));
            }
        }
        if resp.drag_stopped() {
            r.let_go();
            ui.ctx().request_repaint();
        }
        if resp.clicked() {
            clicked_at = resp.interact_pointer_pos();
        }
    }
    if let Some(p) = clicked_at {
        let third = full.width() / 3.0;
        let x = p.x - full.left();
        if x < third {
            if r.rtl {
                r.step_forward()
            } else {
                r.step_back()
            }
        } else if x > third * 2.0 {
            if r.rtl {
                r.step_back()
            } else {
                r.step_forward()
            }
        } else {
            r.show_bar = !r.show_bar;
        }
    }
}

/// Grid cells across a turning page; enough for a smooth bend at any window size.
const TURN_COLS: usize = 24;
const TURN_ROWS: usize = 32;

/// Draws a page turn in progress: the spread underneath, then the turning page curled or flipped over it.
/// In a two-page spread only the leading page turns, on the spine, and its back is the facing page of the
/// next spread, as in a printed book. Returns false (drawing nothing) when there's no turn to show or its
/// pages haven't loaded yet.
fn draw_turn(ui: &egui::Ui, r: &mut ReaderState, full: Rect) -> bool {
    let Some(t) = r.turn.as_ref() else {
        return false;
    };
    let (upper, lower, progress, grab) = (t.upper, t.lower, t.progress, t.grab);
    let up = placed(r, upper, full);
    let low = placed(r, lower, full);
    if up.is_empty()
        || low.is_empty()
        || up
            .iter()
            .chain(low.iter())
            .any(|(i, _)| !r.tex.contains_key(i))
    {
        return false;
    }
    let rtl = r.rtl;
    let dir = if rtl { -1.0 } else { 1.0 };
    // Screen order is left to right; reading leads with the right page left to right, the left one right to left.
    let lead = |v: &[(usize, Rect)]| if rtl { v[0] } else { v[v.len() - 1] };
    let trail = |v: &[(usize, Rect)]| if rtl { v[v.len() - 1] } else { v[0] };
    let book = up.len() == 2 && low.len() == 2;
    let (sheet_parts, back_page) = if book {
        let (lead_page, lead_rect) = lead(&up);
        let (trail_page, trail_rect) = trail(&up);
        draw_page(ui, r, trail_page, trail_rect);
        draw_page(ui, r, lead(&low).0, lead_rect);
        (
            vec![(lead_page, lead_rect)],
            Some((trail(&low).0, trail_rect)),
        )
    } else {
        for &(i, rc) in &low {
            draw_page(ui, r, i, rc);
        }
        (up.clone(), None)
    };
    let sheet = sheet_parts
        .iter()
        .fold(Rect::NOTHING, |a, (_, rc)| a.union(*rc));
    let (w, h) = (sheet.width(), sheet.height());
    if let Some(t) = r.turn.as_mut() {
        t.width = w;
    }
    let spine = if rtl { sheet.right() } else { sheet.left() };
    let x_range = if book {
        up.iter()
            .fold(Rect::NOTHING, |a, (_, rc)| a.union(*rc))
            .x_range()
    } else {
        sheet.x_range()
    };
    let painter = ui
        .painter()
        .with_clip_rect(Rect::from_x_y_ranges(x_range, full.y_range()).intersect(ui.clip_rect()));
    let to_screen = |x: f32, y: f32| Pos2::new(spine + dir * x, sheet.top() + y);
    let fold = curl::fold(progress, w, h, grab * h);
    let style = r.turn_style;
    let geom = |x: f32, y: f32| match (style, &fold) {
        (curl::Style::Curl, Some(f)) => curl::curl_point(f, x, y),
        (curl::Style::Flip, _) => curl::flip_point(progress, w, h, x, y),
        _ => curl::Point {
            x,
            y,
            z: 0.0,
            back: false,
            light: 1.0,
        },
    };

    // A soft shadow on the page underneath, just past the turning paper.
    let fade = (4.0 * progress).min(4.0 * (1.0 - progress)).min(1.0);
    let under = painter.with_clip_rect(sheet.intersect(painter.clip_rect()));
    match (style, &fold) {
        (curl::Style::Curl, Some(f)) => {
            let reach = w * 0.16 * fade;
            let (ex, ey) = (-f.dy * (w + h), f.dx * (w + h));
            let (qx, qy) = (f.px + f.dx * f.r, f.py + f.dy * f.r);
            let (ox, oy) = (qx + f.dx * reach, qy + f.dy * reach);
            let dark = pal().shadow.gamma_multiply(0.45 * fade);
            let clear = pal().shadow.gamma_multiply(0.0);
            let mut m = egui::Mesh::default();
            m.colored_vertex(to_screen(qx - ex, qy - ey), dark);
            m.colored_vertex(to_screen(qx + ex, qy + ey), dark);
            m.colored_vertex(to_screen(ox + ex, oy + ey), clear);
            m.colored_vertex(to_screen(ox - ex, oy - ey), clear);
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            under.add(egui::Shape::mesh(m));
        }
        (curl::Style::Flip, _) => {
            under.rect_filled(
                sheet,
                0,
                pal()
                    .shadow
                    .gamma_multiply(0.3 * (std::f32::consts::PI * progress).sin()),
            );
        }
        _ => {}
    }

    // The turning page: textured grid cells, the front first and then the back, which always lies on top.
    let paper = pal().reader_text;
    let mut fronts = Vec::new();
    let mut backs = Vec::new();
    let mut wash = egui::Mesh::default();
    for &(page, rc) in &sheet_parts {
        let mut front = egui::Mesh::with_texture(r.tex[&page].id());
        let back_tex = back_page
            .map(|(p, _)| r.tex[&p].id())
            .unwrap_or(r.tex[&page].id());
        let mut back = egui::Mesh::with_texture(back_tex);
        let mut pts = Vec::with_capacity((TURN_COLS + 1) * (TURN_ROWS + 1));
        for j in 0..=TURN_ROWS {
            for i in 0..=TURN_COLS {
                let sx = rc.left() + rc.width() * i as f32 / TURN_COLS as f32;
                let sy = rc.top() + rc.height() * j as f32 / TURN_ROWS as f32;
                pts.push((sx, sy, geom(dir * (sx - spine), sy - sheet.top())));
            }
        }
        let at = |i: usize, j: usize| pts[j * (TURN_COLS + 1) + i];
        for j in 0..TURN_ROWS {
            for i in 0..TURN_COLS {
                let cell = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                let is_back = cell.iter().filter(|c| c.2.back).count() >= 2;
                let mesh = if is_back { &mut back } else { &mut front };
                let base = mesh.vertices.len() as u32;
                for &(sx, sy, pt) in &cell {
                    let uv = match (is_back, back_page) {
                        // The facing page of the next spread, the right way round once the page is over.
                        (true, Some((_, br))) => {
                            let mx = 2.0 * spine - sx;
                            egui::pos2(
                                ((mx - br.left()) / br.width()).clamp(0.0, 1.0),
                                ((sy - br.top()) / br.height()).clamp(0.0, 1.0),
                            )
                        }
                        _ => {
                            egui::pos2((sx - rc.left()) / rc.width(), (sy - rc.top()) / rc.height())
                        }
                    };
                    // A grey tint darkens the picture where the paper bends away from the light.
                    let tint = egui::Color32::from_gray((pt.light * 255.0) as u8);
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: to_screen(pt.x, pt.y),
                        uv,
                        color: tint,
                    });
                    if is_back && back_page.is_none() {
                        // A single page's back: the picture shows faintly through the paper.
                        wash.colored_vertex(
                            to_screen(pt.x, pt.y),
                            paper.gamma_multiply(0.82 * pt.light),
                        );
                    }
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
                if is_back && back_page.is_none() {
                    let wb = wash.vertices.len() as u32 - 4;
                    wash.add_triangle(wb, wb + 1, wb + 2);
                    wash.add_triangle(wb, wb + 2, wb + 3);
                }
            }
        }
        fronts.push(front);
        backs.push(back);
    }
    for m in fronts.into_iter().chain(backs) {
        if !m.is_empty() {
            painter.add(egui::Shape::mesh(m));
        }
    }
    if !wash.is_empty() {
        painter.add(egui::Shape::mesh(wash));
    }
    true
}

fn draw_webtoon(ui: &mut egui::Ui, r: &mut ReaderState) {
    let avail = ui.available_size();
    let width = (avail.x.min(900.0) * r.zoom).min(avail.x * 2.0);
    let heights: Vec<f32> = (0..r.count)
        .map(|i| r.aspect(i).map(|a| width / a).unwrap_or(width * 1.5))
        .collect();
    let total: f32 = heights.iter().sum();
    let mut offsets = Vec::with_capacity(r.count);
    let mut acc = 0.0;
    for h in &heights {
        offsets.push(acc);
        acc += h;
    }
    let mut sa = egui::ScrollArea::vertical()
        .id_salt(("webtoon", r.book.id))
        .auto_shrink([false, false]);
    // Jump when the slider or keys moved the page.
    let jump_key = egui::Id::unique(("webtoon-page", r.book.id));
    let last: Option<usize> = ui.ctx().data(|d| d.get_temp(jump_key));
    if last != Some(r.page) {
        sa = sa.vertical_scroll_offset(offsets[r.page.min(r.count - 1)]);
    }
    let mut current = r.page;
    sa.show_viewport(ui, |ui, vp| {
        ui.set_height(total);
        let left = ui.min_rect().left() + ((avail.x - width) / 2.0).max(0.0);
        let top = ui.min_rect().top();
        let mid = vp.center().y;
        for i in 0..r.count {
            let (y0, y1) = (offsets[i], offsets[i] + heights[i]);
            if y1 >= vp.top() - 2000.0 && y0 <= vp.bottom() + 3000.0 {
                r.want(i);
            }
            if y1 >= vp.top() && y0 <= vp.bottom() {
                draw_page(
                    ui,
                    r,
                    i,
                    Rect::from_min_size(Pos2::new(left, top + y0), Vec2::new(width, heights[i])),
                );
            }
            if y0 <= mid && mid < y1 {
                current = i;
            }
        }
        if vp.bottom() >= total - 2.0 && r.count > 0 {
            current = r.count - 1;
        }
    });
    r.page = current;
    ui.ctx().data_mut(|d| d.insert_temp(jump_key, r.page));
    let vis_from = current.saturating_sub(6);
    r.evict(vis_from, current + 10);
}

// ------------------------------------------------------------------ text EPUB reader

fn show_epub(app: &mut App, root: &mut egui::Ui) {
    let ctx = &root.ctx().clone();
    let core = app.core.clone();
    let r = app.reader.as_mut().unwrap();
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if close && is_fullscreen(ctx) {
        close = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        r.fs_entered = false;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::F11) || i.key_pressed(egui::Key::F)) {
        toggle_fullscreen(ctx, &mut r.fs_entered);
    }
    let ev = r.epub.as_mut().unwrap();
    let mut goto: Option<usize> = None;
    let mut goto_end = false;
    let mut layout_changed = false;
    let (bg, fg) = if ev.light {
        (pal().epub_paper, pal().epub_ink)
    } else {
        (pal().reader_surface, pal().reader_text)
    };
    if !ev.book {
        r.show_bar = true;
    } else if ctx.input(|i| i.key_pressed(egui::Key::M)) {
        r.show_bar = !r.show_bar;
    }
    let mut show_bar = r.show_bar;
    egui::Panel::top("epub-top")
        .frame(
            egui::Frame::NONE
                .fill(pal().reader_surface)
                .inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show_collapsible(root, &mut show_bar, |ui| {
            reader_chrome(ui);
            super::window_frame::drag_area(ui, ui.max_rect().expand2(egui::vec2(12.0, 8.0)));
            ui.horizontal(|ui| {
                if ui.button(format!("⬅ {}", t("action.close"))).clicked() {
                    close = true;
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(if r.book.title.is_empty() {
                            &r.book.file_name
                        } else {
                            &r.book.title
                        })
                        .strong(),
                    )
                    .selectable(false),
                );
                if ev.book {
                    ui.label(RichText::new(ev.pages.label()).color(pal().reader_muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    super::window_frame::controls(ui, pal().reader_text);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    fullscreen_button(ui, ctx, &mut r.fs_entered);
                    let layout = if ev.book {
                        t("reader.book_pages")
                    } else {
                        t("reader.scroll")
                    };
                    egui::ComboBox::from_id_salt("epub-layout")
                        .selected_text(layout)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(!ev.book, t("reader.scroll")).clicked()
                                && ev.book
                            {
                                ev.book = false;
                                layout_changed = true;
                            }
                            if ui
                                .selectable_label(ev.book, t("reader.book_pages"))
                                .clicked()
                                && !ev.book
                            {
                                ev.book = true;
                                layout_changed = true;
                            }
                        })
                        .response
                        .on_hover_text(t("reader.page_layout"));
                    if ui
                        .button(if ev.light { "🌙" } else { "☀" })
                        .on_hover_text(t("reader.theme"))
                        .clicked()
                    {
                        ev.light = !ev.light;
                    }
                    if ui.button("A+").clicked() {
                        ev.font = (ev.font + 2.0).min(36.0);
                    }
                    if ui.button("A−").clicked() {
                        ev.font = (ev.font - 2.0).max(12.0);
                    }
                    let n = ev.epub.chapter_count();
                    egui::ComboBox::from_id_salt("chapter")
                        .selected_text(format!("{} {} / {n}", t("reader.chapter"), ev.chapter + 1))
                        .show_ui(ui, |ui| {
                            for i in 0..n {
                                if ui
                                    .selectable_label(
                                        i == ev.chapter,
                                        format!("{} {}", t("reader.chapter"), i + 1),
                                    )
                                    .clicked()
                                {
                                    goto = Some(i);
                                }
                            }
                        });
                });
            });
        });
    let n = ev.epub.chapter_count();
    let mut turn = book::Turn::Stay;
    if ev.book {
        // Book pages: the arrows, space and page keys turn pages; chapters follow at the edges.
        let (fwd, back) = ctx.input(|i| {
            use egui::Key::*;
            (
                i.key_pressed(ArrowRight) || i.key_pressed(Space) || i.key_pressed(PageDown),
                i.key_pressed(ArrowLeft) || i.key_pressed(PageUp),
            )
        });
        if fwd {
            turn = ev.pages.turn(true);
        } else if back {
            turn = ev.pages.turn(false);
        }
    } else {
        let (next, prev) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
            )
        });
        if next && ev.chapter + 1 < n {
            goto = Some(ev.chapter + 1);
        }
        if prev && ev.chapter > 0 {
            goto = Some(ev.chapter - 1);
        }
    }
    if ev.book {
        // Pictures have to be loaded before the chapter can be split into pages.
        for b in &ev.blocks {
            if let Block::Image(path) = b {
                if !ev.images.contains_key(path) {
                    let tex = ev
                        .epub
                        .read(path)
                        .and_then(|b| decode_page(&b).ok())
                        .map(|ci| {
                            ctx.load_texture(
                                format!("epub-{path}"),
                                ci,
                                egui::TextureOptions::LINEAR,
                            )
                        });
                    ev.images.insert(path.clone(), tex);
                }
            }
        }
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(bg))
        .show(root, |ui| {
            if ev.book {
                let clicked = book::show(
                    ui,
                    &mut ev.pages,
                    ev.chapter,
                    &ev.blocks,
                    ev.font,
                    fg,
                    pal().reader_muted,
                    &ev.images,
                );
                if clicked != book::Turn::Stay {
                    turn = clicked;
                }
                return;
            }
            let mut sa = egui::ScrollArea::vertical()
                .id_salt(("epub", r.book.id))
                .auto_shrink([false, false]);
            if ev.reset_scroll {
                sa = sa.vertical_scroll_offset(0.0);
                ev.reset_scroll = false;
            }
            sa.show(ui, |ui| {
                let avail = ui.available_width();
                let col = (avail - 48.0).min(ev.font * 40.0);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - col) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(col);
                        ui.add_space(28.0);
                        let blocks = ev.blocks.clone();
                        for b in &blocks {
                            match b {
                                Block::Heading(level, text) => {
                                    let size = ev.font * (1.9 - *level as f32 * 0.15).max(1.1);
                                    ui.add_space(ev.font * 0.6);
                                    ui.label(RichText::new(text).size(size).strong().color(fg));
                                    ui.add_space(ev.font * 0.3);
                                }
                                Block::Para(text) => {
                                    ui.label(
                                        RichText::new(text)
                                            .size(ev.font)
                                            .color(fg)
                                            .line_height(Some(ev.font * 1.6)),
                                    );
                                    ui.add_space(ev.font * 0.5);
                                }
                                Block::Rule => {
                                    ui.separator();
                                }
                                Block::Image(path) => {
                                    if !ev.images.contains_key(path) {
                                        let tex = ev
                                            .epub
                                            .read(path)
                                            .and_then(|b| decode_page(&b).ok())
                                            .map(|ci| {
                                                ui.ctx().load_texture(
                                                    format!("epub-{path}"),
                                                    ci,
                                                    egui::TextureOptions::LINEAR,
                                                )
                                            });
                                        ev.images.insert(path.clone(), tex);
                                    }
                                    if let Some(Some(tex)) = ev.images.get(path) {
                                        let s = tex.resolution_vec2();
                                        let w = s.x.min(col);
                                        ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                            tex.id(),
                                            Vec2::new(w, s.y * w / s.x),
                                        )));
                                    }
                                }
                            }
                        }
                        ui.add_space(20.0);
                        ui.horizontal(|ui| {
                            if ev.chapter > 0
                                && ui
                                    .button(format!("◀ {}", t("reader.prev_chapter")))
                                    .clicked()
                            {
                                goto = Some(ev.chapter - 1);
                            }
                            if ev.chapter + 1 < ev.epub.chapter_count() {
                                if primary_button(ui, &format!("{} ▶", t("reader.next_chapter")))
                                    .clicked()
                                {
                                    goto = Some(ev.chapter + 1);
                                }
                            } else {
                                ui.label(RichText::new(t("reader.the_end")).color(fg));
                            }
                        });
                        ui.add_space(40.0);
                    });
                });
            });
        });
    match turn {
        book::Turn::NextChapter if ev.chapter + 1 < n => goto = Some(ev.chapter + 1),
        book::Turn::PrevChapter if ev.chapter > 0 => {
            goto = Some(ev.chapter - 1);
            goto_end = true;
        }
        book::Turn::ToggleBars => r.show_bar = !r.show_bar,
        _ => {}
    }
    if let Some(c) = goto {
        ev.chapter = c;
        ev.blocks = ev.epub.chapter(c);
        ev.reset_scroll = true;
        ev.pages.reset(goto_end);
    }
    if layout_changed {
        ev.pages.reset(false);
        ev.reset_scroll = true;
        let _ = core.db.set_setting(
            &format!("reader.{}.epub_layout", r.user_id),
            if ev.book { "book" } else { "scroll" },
        );
    }
    if r.saved != Some(ev.chapter) {
        let n = ev.epub.chapter_count();
        let _ = crate::repo::set_progress(
            &core.db,
            r.user_id,
            r.book.id,
            ev.chapter as i64,
            ev.chapter + 1 >= n,
            &format!("chapter:{}", ev.chapter),
            "desktop",
        );
        r.saved = Some(ev.chapter);
        r.page = ev.chapter;
    }
    if close {
        leave_fullscreen(ctx, &mut r.fs_entered);
        app.close_reader(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::spread_at;

    #[test]
    fn book_spreads_keep_the_cover_and_wide_pages_alone() {
        let wide = |i: usize| i == 5;
        let mut page = 0;
        let mut seen = Vec::new();
        while page < 9 {
            let s = spread_at(true, page, 9, wide);
            page += s.len();
            seen.push(s);
        }
        assert_eq!(
            seen,
            vec![
                vec![0],
                vec![1, 2],
                vec![3, 4],
                vec![5],
                vec![6, 7],
                vec![8]
            ]
        );
        // One page at a time when two pages aren't wanted (portrait in Book mode, or Single mode).
        assert_eq!(spread_at(false, 1, 9, wide), vec![1]);
    }
}
