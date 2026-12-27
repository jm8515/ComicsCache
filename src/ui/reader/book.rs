//! "Book pages" for text EPUBs: the chapter is split into pages you turn, shown two side by side
//! (a left and a right page) when the reading area is wider than it is tall, and one at a time otherwise.

use super::notes::{Notes, Piece};
use crate::annotations::Spot;
use crate::formats::epub::Block;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Pos2, Rect, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::ops::Range;

/// One laid-out piece of a chapter, already sized for the page width.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    /// One line of text, as the paragraph wrapped it, where it starts in the chapter and how many characters of
    /// the block it takes up (with the line break it ends in).
    Line { text: String, size: f32, line: f32, h: f32, at: Spot, len: usize },
    Image { path: String, size: Vec2, block: usize },
    Rule { h: f32 },
    /// Space between paragraphs; dropped at the top of a page.
    Gap(f32),
}

impl Item {
    fn height(&self) -> f32 {
        match self {
            Item::Line { h, .. } | Item::Rule { h } | Item::Gap(h) => *h,
            Item::Image { size, .. } => size.y,
        }
    }

    /// The part of the chapter this shows; None for space and rules.
    fn covers(&self) -> Option<Range<Spot>> {
        match self {
            Item::Line { at, len, .. } => Some(*at..(at.0, at.1 + len.max(&1))),
            Item::Image { block, .. } => Some((*block, 0)..(*block, 1)),
            Item::Rule { .. } | Item::Gap(_) => None,
        }
    }
}

/// What the book view asks the reader to do after a click or key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn {
    Stay,
    PrevChapter,
    NextChapter,
    ToggleBars,
}

#[derive(Default)]
pub struct BookView {
    /// Chapter, font size and page size the pages were made for.
    key: Option<(usize, u32, u32, u32)>,
    items: Vec<Item>,
    pages: Vec<Range<usize>>,
    /// The first page shown (the left page of a spread).
    pub page: usize,
    /// Open the chapter on its last spread (after turning back from the next chapter).
    pub start_at_end: bool,
    two: bool,
}

impl BookView {
    fn per_spread(&self) -> usize {
        if self.two {
            2
        } else {
            1
        }
    }

    /// Turns one spread forward or back, or asks for the next or previous chapter at the edges.
    pub fn turn(&mut self, forward: bool) -> Turn {
        let step = self.per_spread();
        if forward {
            if self.page + step < self.pages.len() {
                self.page += step;
                Turn::Stay
            } else {
                Turn::NextChapter
            }
        } else if self.page == 0 {
            Turn::PrevChapter
        } else {
            self.page = self.page.saturating_sub(step);
            Turn::Stay
        }
    }

    /// The page a spot of the chapter is on: the last one that starts at or before it.
    fn page_of(&self, spot: Spot) -> usize {
        let starts = |r: &Range<usize>| self.items[r.clone()].iter().find_map(Item::covers).map(|c| c.start);
        self.pages.iter().rposition(|r| starts(r).is_some_and(|s| s <= spot)).unwrap_or(0)
    }

    /// The part of the chapter on the pages shown.
    fn shown(&self) -> Option<Range<Spot>> {
        let mut parts = (self.page..self.page + self.per_spread()).filter_map(|p| self.pages.get(p)).flat_map(|r| self.items[r.clone()].iter().filter_map(Item::covers));
        let first = parts.next()?;
        let last = parts.last().map(|r| r.end).unwrap_or(first.end);
        Some(first.start..last)
    }

    /// Called when a new chapter opens.
    pub fn reset(&mut self, at_end: bool) {
        self.key = None;
        self.page = 0;
        self.start_at_end = at_end;
    }

    /// "Page 3–4 of 18" for the toolbar.
    pub fn label(&self) -> String {
        let n = self.pages.len().max(1);
        let last = (self.page + self.per_spread()).min(n);
        if last > self.page + 1 {
            format!("{}–{} / {n}", self.page + 1, last)
        } else {
            format!("{} / {n}", self.page + 1)
        }
    }
}

/// Splits items of the given heights into pages no taller than `page_h`. Gaps are dropped at the top of a
/// page, and an item marked `keep` (a heading line) moves to the next page rather than end a page alone.
pub fn paginate(heights: &[f32], gap: &[bool], keep: &[bool], page_h: f32) -> Vec<Range<usize>> {
    let n = heights.len();
    let mut pages = Vec::new();
    let (mut start, mut y, mut i) = (0, 0.0f32, 0);
    while i < n {
        if y == 0.0 && gap[i] {
            if start == i {
                start += 1;
            }
            i += 1;
            continue;
        }
        let mut need = heights[i];
        if keep[i] {
            let mut j = i + 1;
            while j < n && (keep[j] || gap[j]) {
                need += heights[j];
                j += 1;
            }
            if j < n {
                need += heights[j];
            }
        }
        if y > 0.0 && y + need > page_h {
            pages.push(start..i);
            start = i;
            y = 0.0;
            continue;
        }
        y += heights[i];
        i += 1;
    }
    if start < n || pages.is_empty() {
        pages.push(start..n);
    }
    pages
}

/// Whether a reading area this size shows two pages side by side.
pub fn shows_two(area: Vec2, font: f32) -> bool {
    area.x > area.y && area.x >= font * 34.0
}

fn layout_items(ui: &egui::Ui, blocks: &[Block], font: f32, width: f32, page_h: f32, images: &HashMap<String, Option<TextureHandle>>) -> (Vec<Item>, Vec<bool>) {
    let mut items = Vec::new();
    let mut keep = Vec::new();
    let lines = |block: usize, text: &str, size: f32, line: f32, heading: bool, items: &mut Vec<Item>, keep: &mut Vec<bool>| {
        let mut job = LayoutJob::single_section(text.to_string(), TextFormat { font_id: FontId::proportional(size), line_height: Some(line), ..Default::default() });
        job.wrap.max_width = width;
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let mut from = 0;
        for row in &galley.rows {
            let t: String = row.glyphs.iter().map(|g| g.chr).collect();
            let len = row.char_count_including_newline().0;
            items.push(Item::Line { text: t, size, line, h: row.rect().height().max(1.0), at: (block, from), len });
            from += len;
            keep.push(heading);
        }
    };
    for (n, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading(level, text) => {
                let size = font * (1.9 - *level as f32 * 0.15).max(1.1);
                items.push(Item::Gap(font * 0.6));
                keep.push(false);
                lines(n, text, size, size * 1.3, true, &mut items, &mut keep);
                items.push(Item::Gap(font * 0.3));
                keep.push(true);
            }
            Block::Para(text) => {
                lines(n, text, font, font * 1.6, false, &mut items, &mut keep);
                items.push(Item::Gap(font * 0.5));
                keep.push(false);
            }
            Block::Rule => {
                items.push(Item::Rule { h: font * 1.2 });
                keep.push(false);
            }
            Block::Image(path) => {
                if let Some(Some(tex)) = images.get(path) {
                    let s = tex.resolution_vec2();
                    let mut size = s * (width / s.x).min(1.0);
                    if size.y > page_h {
                        size *= page_h / size.y;
                    }
                    items.push(Item::Image { path: path.clone(), size, block: n });
                    keep.push(false);
                    items.push(Item::Gap(font * 0.5));
                    keep.push(false);
                }
            }
        }
    }
    (items, keep)
}

/// Draws the current spread and handles clicks on it (left third back, right third forward, middle
/// shows or hides the bars). Dragging selects words, and highlights open their menu (see [`Notes`]).
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut egui::Ui, bv: &mut BookView, chapter: usize, blocks: &[Block], font: f32, fg: Color32, muted: Color32, images: &HashMap<String, Option<TextureHandle>>, notes: &mut Notes) -> Turn {
    let full = ui.max_rect();
    let margin = Vec2::new((full.width() * 0.04).clamp(16.0, 56.0), (full.height() * 0.05).clamp(16.0, 48.0));
    let footer = font * 1.6;
    let two = shows_two(full.size(), font);
    let gap = margin.x * 1.5;
    let page_w = if two { ((full.width() - margin.x * 2.0 - gap) / 2.0).min(font * 40.0) } else { (full.width() - margin.x * 2.0).min(font * 40.0) };
    let page_h = (full.height() - margin.y * 2.0 - footer).max(font * 3.0);
    let key = (chapter, font.to_bits(), page_w.round() as u32, page_h.round() as u32);
    if bv.key != Some(key) {
        // Keep the reading place when the window or font changes: same share of the chapter.
        let share = if bv.key.map(|k| k.0) == Some(chapter) && !bv.pages.is_empty() { bv.page as f32 / bv.pages.len() as f32 } else { 0.0 };
        let (items, keep) = layout_items(ui, blocks, font, page_w, page_h, images);
        let heights: Vec<f32> = items.iter().map(Item::height).collect();
        let gaps: Vec<bool> = items.iter().map(|i| matches!(i, Item::Gap(_))).collect();
        bv.pages = paginate(&heights, &gaps, &keep, page_h);
        bv.items = items;
        bv.page = if bv.start_at_end { bv.pages.len().saturating_sub(1) } else { (share * bv.pages.len() as f32).round() as usize };
        bv.start_at_end = false;
        bv.key = Some(key);
    }
    bv.two = two;
    if let Some(spot) = notes.goto.take() {
        bv.page = bv.page_of(spot);
    }
    bv.page = bv.page.min(bv.pages.len().saturating_sub(1));
    if two {
        bv.page -= bv.page % 2;
    }
    let spread_w = if two { page_w * 2.0 + gap } else { page_w };
    let left = full.center().x - spread_w / 2.0;
    let top = full.top() + margin.y;
    notes.set_visible(ui.ctx(), bv.shown());
    let mut pieces = Vec::new();
    let painter = ui.painter();
    for s in 0..bv.per_spread() {
        let p = bv.page + s;
        let Some(range) = bv.pages.get(p).cloned() else { continue };
        let x = left + s as f32 * (page_w + gap);
        let mut y = top;
        for item in &bv.items[range] {
            match item {
                Item::Line { text, size, line, h, at, .. } => {
                    let job = LayoutJob::single_section(text.clone(), TextFormat { font_id: FontId::proportional(*size), line_height: Some(*line), color: fg, ..Default::default() });
                    let galley = painter.fonts_mut(|f| f.layout_job(job));
                    let piece = Piece { block: at.0, from: at.1, galley, pos: Pos2::new(x, y), width: page_w };
                    notes.paint(painter, &piece, fg);
                    pieces.push(piece);
                    y += h;
                }
                Item::Image { path, size, .. } => {
                    if let Some(Some(tex)) = images.get(path) {
                        let r = Rect::from_min_size(Pos2::new(x + (page_w - size.x) / 2.0, y), *size);
                        egui::Image::new(egui::load::SizedTexture::new(tex.id(), *size)).paint_at(ui, r);
                    }
                    y += size.y;
                }
                Item::Rule { h } => {
                    let mid = y + h / 2.0;
                    painter.line_segment([Pos2::new(x + page_w * 0.3, mid), Pos2::new(x + page_w * 0.7, mid)], Stroke::new(1.0_f32, muted));
                    y += h;
                }
                Item::Gap(h) => y += h,
            }
        }
        painter.text(Pos2::new(x + page_w / 2.0, full.bottom() - margin.y), egui::Align2::CENTER_BOTTOM, format!("{}", p + 1), FontId::proportional(font * 0.75), muted);
    }
    if two {
        let spine = left + page_w + gap / 2.0;
        painter.line_segment([Pos2::new(spine, top), Pos2::new(spine, top + page_h)], Stroke::new(1.0_f32, muted.gamma_multiply(0.35)));
    }
    let resp = ui.allocate_rect(full, egui::Sense::click_and_drag());
    if !notes.pointer(&resp, &pieces) && resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let third = full.width() / 3.0;
            let x = p.x - full.left();
            return if x < third {
                bv.turn(false)
            } else if x > third * 2.0 {
                bv.turn(true)
            } else {
                Turn::ToggleBars
            };
        }
    }
    Turn::Stay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_fill_up_and_drop_gaps_at_the_top() {
        // Three 40-high lines and gaps of 10 on 100-high pages.
        let h = [40.0, 10.0, 40.0, 10.0, 40.0, 10.0];
        let gap = [false, true, false, true, false, true];
        let keep = [false; 6];
        let pages = paginate(&h, &gap, &keep, 100.0);
        assert_eq!(pages, vec![0..4, 4..6]);
    }

    #[test]
    fn a_heading_moves_to_the_next_page_with_its_first_line() {
        let h = [60.0, 20.0, 30.0];
        let gap = [false, false, false];
        let keep = [false, true, false];
        assert_eq!(paginate(&h, &gap, &keep, 100.0), vec![0..1, 1..3]);
    }

    #[test]
    fn tall_items_get_a_page_of_their_own_and_empty_chapters_one_page() {
        assert_eq!(paginate(&[150.0, 20.0], &[false, false], &[false, false], 100.0), vec![0..1, 1..2]);
        assert_eq!(paginate(&[], &[], &[], 100.0), vec![0..0]);
    }

    #[test]
    fn turning_moves_a_whole_spread_and_asks_for_chapters_at_the_edges() {
        let mut bv = BookView { pages: vec![0..1, 1..2, 2..3, 3..4, 4..5], two: true, ..Default::default() };
        assert_eq!(bv.label(), "1–2 / 5");
        assert_eq!(bv.turn(true), Turn::Stay);
        assert_eq!(bv.page, 2);
        assert_eq!(bv.turn(true), Turn::Stay);
        assert_eq!(bv.label(), "5 / 5");
        assert_eq!(bv.turn(true), Turn::NextChapter);
        assert_eq!(bv.turn(false), Turn::Stay);
        assert_eq!(bv.page, 2);
        bv.page = 0;
        assert_eq!(bv.turn(false), Turn::PrevChapter);
        bv.two = false;
        assert_eq!(bv.turn(true), Turn::Stay);
        assert_eq!(bv.page, 1);
    }

    #[test]
    fn a_spot_is_found_on_its_page() {
        let line = |block: usize, from: usize, len: usize| Item::Line { text: String::new(), size: 1.0, line: 1.0, h: 1.0, at: (block, from), len };
        let items = vec![line(0, 0, 40), line(2, 0, 50), line(2, 50, 50), Item::Gap(1.0), Item::Image { path: String::new(), size: Vec2::ZERO, block: 3 }];
        let mut bv = BookView { items, pages: vec![0..2, 2..4, 4..5], ..Default::default() };
        assert_eq!([(0, 7), (1, 0), (2, 49), (2, 50), (2, 99), (3, 0), (9, 0)].map(|s| bv.page_of(s)), [0, 0, 0, 1, 1, 2, 2]);
        bv.page = 1;
        assert_eq!(bv.shown(), Some((2, 50)..(2, 100)));
        bv.two = true;
        assert_eq!(bv.shown(), Some((2, 50)..(3, 1)));
        bv.items.clear();
        bv.pages = vec![0..0];
        bv.page = 0;
        assert_eq!((bv.shown(), bv.page_of((1, 1))), (None, 0));
    }

    #[test]
    fn two_pages_only_when_wider_than_tall() {
        assert!(shows_two(Vec2::new(1400.0, 800.0), 18.0));
        assert!(!shows_two(Vec2::new(800.0, 1200.0), 18.0));
        assert!(!shows_two(Vec2::new(500.0, 400.0), 18.0));
    }
}
