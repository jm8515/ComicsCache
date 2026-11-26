//! The comic reader (single page, double page, book, webtoon; fit modes; left-to-right or right-to-left)
//! and the text EPUB reader (scrolling or book pages). Both can go full screen. Pages decode on a
//! background thread and stay cached around the current position; progress is saved as you read.

mod book;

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
}

fn decode_page(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let mut img = crate::imaging::decode(bytes)?;
    // GPUs limit texture size; very tall webtoon strips are scaled to fit.
    let max = 8000u32;
    if img.width() > max || img.height() > max {
        let s = max as f32 / img.width().max(img.height()) as f32;
        img = img.resize((img.width() as f32 * s) as u32, (img.height() as f32 * s) as u32, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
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
    let label = if is_fullscreen(ctx) { t("reader.exit_full_screen") } else { t("reader.full_screen") };
    if ui.button(format!("⛶ {label}")).on_hover_text("F11").clicked() {
        toggle_fullscreen(ctx, entered);
    }
}

impl ReaderState {
    pub fn open(ctx: &egui::Context, core: &CoreRef, access: &Access, book_id: i64) -> Result<ReaderState, String> {
        let card = crate::repo::book_card_by_id(&core.db, access, book_id).ok_or("That book isn't available")?;
        let book = card.book.clone();
        let series = crate::repo::series(&core.db, book.series_id).ok().flatten();
        let start = card.progress.as_ref().filter(|p| !p.completed).map(|p| p.page.max(0) as usize).unwrap_or(0);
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
            landscape: ctx.screen_rect().width() > ctx.screen_rect().height(),
            fs_entered: false,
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
            let mut epub = if st.book.format == "mobi" { crate::formats::mobi::open(path)? } else { Epub::open(path)? };
            let chapter = start.min(epub.chapter_count().saturating_sub(1));
            let blocks = epub.chapter(chapter);
            st.count = epub.chapter_count();
            st.page = chapter;
            let book = pref(core, access.user_id, "epub_layout").as_deref() == Some("book");
            st.epub = Some(EpubView { epub, chapter, blocks, font: 18.0, light: false, images: HashMap::new(), reset_scroll: true, book, pages: book::BookView::default() });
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
        if i < self.count && !self.tex.contains_key(&i) && !self.pending.contains(&i) && !self.errors.contains_key(&i) {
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
                    let tex = ctx.load_texture(format!("page-{}-{i}", self.book.id), ci, egui::TextureOptions::LINEAR);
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
            self.tex.retain(|i, _| *i + 4 >= keep_from && *i <= keep_to + 8);
        }
    }

    fn aspect(&self, i: usize) -> Option<f32> {
        self.tex.get(&i).map(|t| t.size()[0] as f32 / t.size()[1] as f32)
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

    fn step_forward(&mut self) {
        let shown = self.spread(self.page).len();
        if self.page + shown >= self.count {
            self.finished = true;
        } else {
            self.page += shown;
        }
    }

    fn step_back(&mut self) {
        self.finished = false;
        if self.page == 0 {
            return;
        }
        let prev = self.page - 1;
        // Land on the start of the previous spread.
        self.page = if self.two() && prev > 1 && self.spread(prev - 1).len() == 2 { prev - 1 } else { prev };
    }

    fn save_progress(&mut self, core: &CoreRef) {
        let last_shown = self.page + self.spread(self.page).len() - 1;
        if self.saved == Some(self.page) && !self.finished {
            return;
        }
        let completed = self.finished || last_shown + 1 >= self.count;
        let _ = crate::repo::set_progress(&core.db, self.user_id, self.book.id, self.page as i64, completed, "", "desktop");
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

pub fn show(app: &mut App, ctx: &egui::Context) {
    let core = app.core.clone();
    if app.reader.as_ref().map(|r| r.epub.is_some()).unwrap_or(false) {
        show_epub(app, ctx);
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
        (f || i.key_pressed(Space) || i.key_pressed(PageDown), b || i.key_pressed(PageUp), i.key_pressed(Home), i.key_pressed(End), i.key_pressed(M))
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
        r.page = 0;
        r.finished = false;
    }
    if last {
        r.page = r.count - 1;
    }
    if toggle {
        r.show_bar = !r.show_bar;
    }
    // Prefetch around the current page.
    let spread = r.spread(r.page);
    let around: Vec<usize> = spread.iter().copied().chain((1..=4).map(|d| r.page + d)).chain(r.page.checked_sub(1)).collect();
    for i in around {
        r.want(i);
    }
    let (p0, p1) = (r.page, r.page + 6);
    r.evict(p0, p1);

    let mut go_next_book = None;
    if r.show_bar {
        egui::TopBottomPanel::top("reader-top").frame(egui::Frame::NONE.fill(pal().reader_surface).inner_margin(egui::Margin::symmetric(12, 8))).show(ctx, |ui| {
        reader_chrome(ui);
            ui.horizontal(|ui| {
                if ui.button(format!("⬅ {}", t("action.close"))).clicked() {
                    close = true;
                }
                ui.label(RichText::new(format!("{}  {}", r.series_name, r.book.display_title())).strong().color(pal().reader_text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    fullscreen_button(ui, ctx, &mut r.fs_entered);
                    if ui.button("➕").clicked() {
                        r.zoom = (r.zoom * 1.2).min(5.0);
                    }
                    ui.label(format!("{:.0}%", r.zoom * 100.0));
                    if ui.button("➖").clicked() {
                        r.zoom = (r.zoom / 1.2).max(0.3);
                    }
                    let dir = if r.rtl { t("reader.rtl") } else { t("reader.ltr") };
                    if ui.button(format!("↔ {dir}")).clicked() {
                        r.rtl = !r.rtl;
                    }
                    let fits = [(Fit::Screen, t("reader.fit_screen")), (Fit::Width, t("reader.fit_width")), (Fit::Height, t("reader.fit_height")), (Fit::Original, t("reader.fit_original"))];
                    let before = r.fit;
                    egui::ComboBox::from_id_salt("fit").selected_text(fits.iter().find(|f| f.0 == r.fit).unwrap().1).show_ui(ui, |ui| {
                        for (v, l) in fits {
                            ui.selectable_value(&mut r.fit, v, l);
                        }
                    });
                    let modes = [(Mode::Single, t("reader.single")), (Mode::Double, t("reader.double")), (Mode::Book, t("reader.book")), (Mode::Webtoon, t("reader.webtoon"))];
                    let before_mode = r.mode;
                    egui::ComboBox::from_id_salt("mode").selected_text(modes.iter().find(|m| m.0 == r.mode).unwrap().1).show_ui(ui, |ui| {
                        for (v, l) in modes {
                            ui.selectable_value(&mut r.mode, v, l);
                        }
                    });
                    if before != r.fit {
                        let _ = core.db.set_setting(&format!("reader.{}.fit", r.user_id), &format!("{:?}", r.fit).to_lowercase());
                    }
                    if before_mode != r.mode {
                        let _ = core.db.set_setting(&format!("reader.{}.mode", r.user_id), &format!("{:?}", r.mode).to_lowercase());
                    }
                });
            });
        });
        egui::TopBottomPanel::bottom("reader-bottom").frame(egui::Frame::NONE.fill(pal().reader_surface).inner_margin(egui::Margin::symmetric(12, 8))).show(ctx, |ui| {
        reader_chrome(ui);
            ui.horizontal(|ui| {
                let shown = r.spread(r.page);
                let label = if shown.len() == 2 { format!("{}-{} / {}", r.page + 1, r.page + 2, r.count) } else { format!("{} / {}", r.page + 1, r.count) };
                ui.label(RichText::new(label).color(pal().reader_text).monospace());
                let mut p = r.page;
                let w = ui.available_width() - 20.0;
                ui.spacing_mut().slider_width = w.max(100.0);
                if ui.add(egui::Slider::new(&mut p, 0..=r.count.saturating_sub(1)).show_value(false)).changed() {
                    r.page = p;
                    r.finished = false;
                }
            });
        });
    }
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(pal().reader_bg)).show(ctx, |ui| {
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
                ui.label(RichText::new(t("reader.finished")).size(20.0).strong().color(pal().reader_text));
                ui.add_space(8.0);
                if let Some(nb) = &r.next_book {
                    ui.label(RichText::new(format!("{} {}", t("reader.up_next"), nb.display_title())).color(pal().reader_muted));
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
            egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size())).paint_at(ui, rect);
        }
        None => {
            ui.painter().rect_filled(rect, 4, pal().reader_surface2);
            let msg = r.errors.get(&i).cloned().unwrap_or_else(|| t("reader.loading").to_string());
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(15.0), pal().reader_muted);
        }
    }
}

fn draw_paged(ui: &mut egui::Ui, r: &mut ReaderState, full: Rect) {
    let pages = r.spread(r.page);
    let avail = full.size();
    let sizes: Vec<Vec2> = pages.iter().map(|&i| r.tex.get(&i).map(|t| Vec2::new(t.size()[0] as f32, t.size()[1] as f32)).unwrap_or(Vec2::new(avail.y * 0.66, avail.y))).collect();
    // Fit the whole spread as one picture.
    let total = Vec2::new(sizes.iter().map(|s| s.x / s.y).sum::<f32>(), 1.0);
    let spread_size = fitted_size(r.fit, total * 1000.0, avail, r.zoom);
    let scroll_needed = spread_size.x > avail.x + 1.0 || spread_size.y > avail.y + 1.0;
    let order: Vec<usize> = if r.rtl { pages.iter().rev().copied().collect() } else { pages.clone() };
    let mut clicked_at: Option<Pos2> = None;
    let paint = |ui: &mut egui::Ui, origin: Pos2| {
        let mut x = origin.x;
        for &i in &order {
            let idx = pages.iter().position(|p| *p == i).unwrap();
            let w = spread_size.y * sizes[idx].x / sizes[idx].y;
            let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(w, spread_size.y));
            draw_page(ui, r, i, rect);
            x += w;
        }
    };
    if scroll_needed {
        egui::ScrollArea::both().id_salt(("pg", r.page)).auto_shrink([false, false]).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(spread_size.max(avail), egui::Sense::click());
            let origin = Pos2::new(rect.left() + ((rect.width() - spread_size.x) / 2.0).max(0.0), rect.top() + ((rect.height() - spread_size.y) / 2.0).max(0.0));
            paint(ui, origin);
            if resp.clicked() {
                clicked_at = resp.interact_pointer_pos().map(|p| p - rect.min.to_vec2() + full.min.to_vec2());
            }
        });
    } else {
        let resp = ui.allocate_rect(full, egui::Sense::click());
        let origin = full.center() - spread_size / 2.0;
        paint(ui, origin);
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

fn draw_webtoon(ui: &mut egui::Ui, r: &mut ReaderState) {
    let avail = ui.available_size();
    let width = (avail.x.min(900.0) * r.zoom).min(avail.x * 2.0);
    let heights: Vec<f32> = (0..r.count).map(|i| r.aspect(i).map(|a| width / a).unwrap_or(width * 1.5)).collect();
    let total: f32 = heights.iter().sum();
    let mut offsets = Vec::with_capacity(r.count);
    let mut acc = 0.0;
    for h in &heights {
        offsets.push(acc);
        acc += h;
    }
    let mut sa = egui::ScrollArea::vertical().id_salt(("webtoon", r.book.id)).auto_shrink([false, false]);
    // Jump when the slider or keys moved the page.
    let jump_key = egui::Id::new(("webtoon-page", r.book.id));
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
                draw_page(ui, r, i, Rect::from_min_size(Pos2::new(left, top + y0), Vec2::new(width, heights[i])));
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

fn show_epub(app: &mut App, ctx: &egui::Context) {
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
    let (bg, fg) = if ev.light { (pal().epub_paper, pal().epub_ink) } else { (pal().reader_surface, pal().reader_text) };
    if !ev.book {
        r.show_bar = true;
    } else if ctx.input(|i| i.key_pressed(egui::Key::M)) {
        r.show_bar = !r.show_bar;
    }
    egui::TopBottomPanel::top("epub-top").frame(egui::Frame::NONE.fill(pal().reader_surface).inner_margin(egui::Margin::symmetric(12, 8))).show_animated(ctx, r.show_bar, |ui| {
        reader_chrome(ui);
        ui.horizontal(|ui| {
            if ui.button(format!("⬅ {}", t("action.close"))).clicked() {
                close = true;
            }
            ui.label(RichText::new(if r.book.title.is_empty() { &r.book.file_name } else { &r.book.title }).strong());
            if ev.book {
                ui.label(RichText::new(ev.pages.label()).color(pal().reader_muted));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                fullscreen_button(ui, ctx, &mut r.fs_entered);
                let layout = if ev.book { t("reader.book_pages") } else { t("reader.scroll") };
                egui::ComboBox::from_id_salt("epub-layout").selected_text(layout).show_ui(ui, |ui| {
                    if ui.selectable_label(!ev.book, t("reader.scroll")).clicked() && ev.book {
                        ev.book = false;
                        layout_changed = true;
                    }
                    if ui.selectable_label(ev.book, t("reader.book_pages")).clicked() && !ev.book {
                        ev.book = true;
                        layout_changed = true;
                    }
                })
                .response
                .on_hover_text(t("reader.page_layout"));
                if ui.button(if ev.light { "🌙" } else { "☀" }).on_hover_text(t("reader.theme")).clicked() {
                    ev.light = !ev.light;
                }
                if ui.button("A+").clicked() {
                    ev.font = (ev.font + 2.0).min(36.0);
                }
                if ui.button("A−").clicked() {
                    ev.font = (ev.font - 2.0).max(12.0);
                }
                let n = ev.epub.chapter_count();
                egui::ComboBox::from_id_salt("chapter").selected_text(format!("{} {} / {n}", t("reader.chapter"), ev.chapter + 1)).show_ui(ui, |ui| {
                    for i in 0..n {
                        if ui.selectable_label(i == ev.chapter, format!("{} {}", t("reader.chapter"), i + 1)).clicked() {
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
            (i.key_pressed(ArrowRight) || i.key_pressed(Space) || i.key_pressed(PageDown), i.key_pressed(ArrowLeft) || i.key_pressed(PageUp))
        });
        if fwd {
            turn = ev.pages.turn(true);
        } else if back {
            turn = ev.pages.turn(false);
        }
    } else {
        let (next, prev) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowLeft)));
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
                    let tex = ev.epub.read(path).and_then(|b| decode_page(&b).ok()).map(|ci| ctx.load_texture(format!("epub-{path}"), ci, egui::TextureOptions::LINEAR));
                    ev.images.insert(path.clone(), tex);
                }
            }
        }
    }
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(bg)).show(ctx, |ui| {
        if ev.book {
            let clicked = book::show(ui, &mut ev.pages, ev.chapter, &ev.blocks, ev.font, fg, pal().reader_muted, &ev.images);
            if clicked != book::Turn::Stay {
                turn = clicked;
            }
            return;
        }
        let mut sa = egui::ScrollArea::vertical().id_salt(("epub", r.book.id)).auto_shrink([false, false]);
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
                                ui.label(RichText::new(text).size(ev.font).color(fg).line_height(Some(ev.font * 1.6)));
                                ui.add_space(ev.font * 0.5);
                            }
                            Block::Rule => {
                                ui.separator();
                            }
                            Block::Image(path) => {
                                if !ev.images.contains_key(path) {
                                    let tex = ev.epub.read(path).and_then(|b| decode_page(&b).ok()).map(|ci| ui.ctx().load_texture(format!("epub-{path}"), ci, egui::TextureOptions::LINEAR));
                                    ev.images.insert(path.clone(), tex);
                                }
                                if let Some(Some(tex)) = ev.images.get(path) {
                                    let s = tex.size_vec2();
                                    let w = s.x.min(col);
                                    ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), Vec2::new(w, s.y * w / s.x))));
                                }
                            }
                        }
                    }
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        if ev.chapter > 0 && ui.button(format!("◀ {}", t("reader.prev_chapter"))).clicked() {
                            goto = Some(ev.chapter - 1);
                        }
                        if ev.chapter + 1 < ev.epub.chapter_count() {
                            if primary_button(ui, &format!("{} ▶", t("reader.next_chapter"))).clicked() {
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
        let _ = core.db.set_setting(&format!("reader.{}.epub_layout", r.user_id), if ev.book { "book" } else { "scroll" });
    }
    if r.saved != Some(ev.chapter) {
        let n = ev.epub.chapter_count();
        let _ = crate::repo::set_progress(&core.db, r.user_id, r.book.id, ev.chapter as i64, ev.chapter + 1 >= n, &format!("chapter:{}", ev.chapter), "desktop");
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
        assert_eq!(seen, vec![vec![0], vec![1, 2], vec![3, 4], vec![5], vec![6, 7], vec![8]]);
        // One page at a time when two pages aren't wanted (portrait in Book mode, or Single mode).
        assert_eq!(spread_at(false, 1, 9, wide), vec![1]);
    }
}
