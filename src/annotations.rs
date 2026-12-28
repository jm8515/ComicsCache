//! Bookmarks and highlights: places in a book each user marks for themselves, with an optional note.
//!
//! A bookmark is a page of a comic, or a spot in a text book. A highlight is a passage of a text book. Text
//! places are a chapter, a block of it ([`Block`], the pieces every reader shows) and a character within the
//! block, counted in Unicode characters, so the desktop window, the web page and other apps all agree. The words
//! are kept too: when a book's text has shifted since, [`anchor`] finds the passage again.

use crate::auth::Access;
use crate::db::{bump_version, now, Db};
use crate::formats::epub::Block;
use crate::sql::{params, params_from_iter, OptionalExtension, Row};
use rusqlite::types::Value as SqlValue;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Idempotent: runs on every start, like the home-layout schema.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS annotations(
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    page INTEGER NOT NULL,
    start_block INTEGER NOT NULL DEFAULT 0,
    start_char INTEGER NOT NULL DEFAULT 0,
    end_block INTEGER NOT NULL DEFAULT 0,
    end_char INTEGER NOT NULL DEFAULT 0,
    quote TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_annotations_user ON annotations(user_id, created_at);
CREATE INDEX IF NOT EXISTS ix_annotations_book ON annotations(book_id, user_id, page);";

/// Highlight colours, and the ComiDex token each one is drawn with. The tokens are read from the Light theme
/// everywhere, so a yellow highlight stays yellow in Noir, as the rest of the reader looks the same in every theme.
pub const COLORS: [(&str, &str); 4] = [("yellow", "zap-yellow-400"), ("blue", "process-cyan-400"), ("pink", "process-magenta-500"), ("green", "panel-green-500")];
/// The colour of each highlight, as the design system gives it.
pub fn color_values() -> Vec<(&'static str, String)> {
    let light = crate::design::tokens("light");
    COLORS.iter().map(|(id, token)| (*id, light.get(*token).cloned().unwrap_or_default())).collect()
}

/// The longest passage and note kept, in characters.
pub const MAX_TEXT: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bookmark,
    Highlight,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Bookmark => "bookmark",
            Kind::Highlight => "highlight",
        }
    }

    pub fn from_id(s: &str) -> Option<Kind> {
        [Kind::Bookmark, Kind::Highlight].into_iter().find(|k| k.id() == s)
    }
}

/// A character in a chapter: the block, and how many characters of it come before.
pub type Spot = (usize, usize);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Annotation {
    pub id: i64,
    pub book_id: i64,
    pub kind: Kind,
    /// The page of a comic or the chapter of a text book, from 0.
    pub page: i64,
    pub start_block: i64,
    pub start_char: i64,
    pub end_block: i64,
    pub end_char: i64,
    /// The highlighted words, or the first words at a bookmark in a text book.
    pub quote: String,
    pub note: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Annotation {
    pub fn start(&self) -> Spot {
        (self.start_block.max(0) as usize, self.start_char.max(0) as usize)
    }

    pub fn end(&self) -> Spot {
        (self.end_block.max(0) as usize, self.end_char.max(0) as usize)
    }
}

/// An annotation with what a list across books needs to show it.
#[derive(Clone, Debug, Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub annotation: Annotation,
    pub book_title: String,
    pub book_number: String,
    pub is_text: bool,
    pub series_id: i64,
    pub series_name: String,
}

/// What to save. The quote comes from the book itself (see [`quote`]), not from the caller.
#[derive(Clone, Debug)]
pub struct New {
    pub kind: Kind,
    pub page: usize,
    pub range: Range<Spot>,
    pub quote: String,
    pub note: String,
    pub color: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub kind: Option<Kind>,
    pub query: String,
}

const COLS: &str = "a.id,a.book_id,a.kind,a.page,a.start_block,a.start_char,a.end_block,a.end_char,a.quote,a.note,a.color,a.created_at,a.updated_at";
const COL_COUNT: usize = 13;

fn from_row(r: &Row) -> crate::db::DbResult<Annotation> {
    let kind: String = r.get(2)?;
    Ok(Annotation {
        id: r.get(0)?,
        book_id: r.get(1)?,
        kind: Kind::from_id(&kind).unwrap_or(Kind::Bookmark),
        page: r.get(3)?,
        start_block: r.get(4)?,
        start_char: r.get(5)?,
        end_block: r.get(6)?,
        end_char: r.get(7)?,
        quote: r.get(8)?,
        note: r.get(9)?,
        color: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
    })
}

/// A user's bookmarks and highlights in one book, in reading order.
pub fn for_book(db: &Db, user_id: i64, book_id: i64) -> Vec<Annotation> {
    db.with(|c| {
        let mut st = c.prepare(&format!("SELECT {COLS} FROM annotations a WHERE a.user_id=?1 AND a.book_id=?2 ORDER BY a.page, a.start_block, a.start_char, a.id"))?;
        let v = st.query_map([user_id, book_id], from_row)?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

/// A user's bookmarks and highlights in every book they may open, newest first, and how many there are.
pub fn list(db: &Db, access: &Access, f: &Filter, offset: i64, limit: i64) -> crate::db::DbResult<(Vec<Listed>, i64)> {
    let mut wh = vec!["a.user_id=?1".to_string(), access.book_sql()];
    let mut p: Vec<SqlValue> = vec![SqlValue::Integer(access.user_id)];
    if let Some(k) = f.kind {
        p.push(k.id().to_string().into());
        wh.push(format!("a.kind=?{}", p.len()));
    }
    let q = f.query.trim();
    if !q.is_empty() {
        // What was typed is looked for as it is: % and _ aren't wildcards here.
        p.push(format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")).into());
        let n = p.len();
        wh.push(format!("(a.quote LIKE ?{n} ESCAPE '\\' OR a.note LIKE ?{n} ESCAPE '\\' OR b.title LIKE ?{n} ESCAPE '\\' OR s.name LIKE ?{n} ESCAPE '\\')"));
    }
    let from = format!("FROM annotations a JOIN books b ON b.id=a.book_id JOIN series s ON s.id=b.series_id WHERE {}", wh.join(" AND "));
    db.with(|c| {
        let total: i64 = c.query_row(&format!("SELECT COUNT(*) {from}"), params_from_iter(p.iter()), |r| r.get(0))?;
        let mut st = c.prepare(&format!("SELECT {COLS}, b.title, b.file_name, b.number, b.is_text, s.id, s.name {from} ORDER BY a.created_at DESC, a.id DESC LIMIT {limit} OFFSET {offset}"))?;
        let rows = st
            .query_map(params_from_iter(p.iter()), |r| {
                let (title, file): (String, String) = (r.get(COL_COUNT)?, r.get(COL_COUNT + 1)?);
                Ok(Listed {
                    annotation: from_row(r)?,
                    book_title: if title.is_empty() { file } else { title },
                    book_number: r.get(COL_COUNT + 2)?,
                    is_text: r.get(COL_COUNT + 3)?,
                    series_id: r.get(COL_COUNT + 4)?,
                    series_name: r.get(COL_COUNT + 5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((rows, total))
    })
}

pub fn get(db: &Db, user_id: i64, id: i64) -> Option<Annotation> {
    db.with(|c| c.query_row(&format!("SELECT {COLS} FROM annotations a WHERE a.id=?1 AND a.user_id=?2"), [id, user_id], from_row).optional()).ok().flatten()
}

fn check_note(note: &str) -> Result<(), String> {
    if note.chars().count() > MAX_TEXT {
        return Err(format!("A note can have {MAX_TEXT} characters at most"));
    }
    Ok(())
}

fn check_color(color: &str) -> Result<(), String> {
    if COLORS.iter().any(|(id, _)| *id == color) {
        Ok(())
    } else {
        Err(format!("Highlight colours are {}", COLORS.map(|c| c.0).join(", ")))
    }
}

/// Saves a bookmark or highlight. Bookmarking the same spot twice keeps the one that is there.
pub fn add(db: &Db, user_id: i64, book_id: i64, n: &New) -> Result<Annotation, String> {
    check_note(&n.note)?;
    if n.kind == Kind::Highlight {
        check_color(&n.color)?;
        if n.range.start >= n.range.end || n.quote.trim().is_empty() {
            return Err("There is no text in that selection".into());
        }
        if n.quote.chars().count() > MAX_TEXT {
            return Err(format!("A highlight can have {MAX_TEXT} characters at most"));
        }
    }
    let color = if n.kind == Kind::Highlight { n.color.as_str() } else { "" };
    let ((sb, sc), (eb, ec)) = (n.range.start, n.range.end);
    let id = db
        .tx(|c| {
            if n.kind == Kind::Bookmark {
                let there: Option<i64> = c
                    .query_row(
                        "SELECT id FROM annotations WHERE user_id=?1 AND book_id=?2 AND kind='bookmark' AND page=?3 AND start_block=?4 AND start_char=?5",
                        params![user_id, book_id, n.page as i64, sb as i64, sc as i64],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(id) = there {
                    return Ok(id);
                }
            }
            let at = now();
            c.execute(
                "INSERT INTO annotations(user_id,book_id,kind,page,start_block,start_char,end_block,end_char,quote,note,color,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![user_id, book_id, n.kind.id(), n.page as i64, sb as i64, sc as i64, eb as i64, ec as i64, n.quote, n.note.trim(), color, at, at],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    bump_version();
    get(db, user_id, id).ok_or_else(|| "It couldn't be saved".into())
}

/// Changes the note, the colour or both. Returns None when the user has no such annotation.
pub fn update(db: &Db, user_id: i64, id: i64, note: Option<&str>, color: Option<&str>) -> Result<Option<Annotation>, String> {
    let Some(a) = get(db, user_id, id) else { return Ok(None) };
    let note = note.map(str::trim).unwrap_or(&a.note);
    let color = color.unwrap_or(&a.color);
    check_note(note)?;
    if a.kind == Kind::Highlight {
        check_color(color)?;
    } else if !color.is_empty() {
        return Err("Only highlights have a colour".into());
    }
    db.with(|c| c.execute("UPDATE annotations SET note=?3, color=?4, updated_at=?5 WHERE id=?1 AND user_id=?2", params![id, user_id, note, color, now()])).map_err(|e| e.to_string())?;
    bump_version();
    Ok(get(db, user_id, id))
}

/// Deletes one of the user's annotations; false when they have no such annotation.
pub fn delete(db: &Db, user_id: i64, id: i64) -> Result<bool, String> {
    let n = db.with(|c| c.execute("DELETE FROM annotations WHERE id=?1 AND user_id=?2", [id, user_id])).map_err(|e| e.to_string())?;
    if n > 0 {
        bump_version();
    }
    Ok(n > 0)
}

// ------------------------------------------------------------------ places in the text

/// The words of a block; pictures and rules have none.
pub fn block_text(b: &Block) -> &str {
    match b {
        Block::Heading(_, t) | Block::Para(t) => t,
        Block::Image(_) | Block::Rule => "",
    }
}

fn slice(s: &str, from: usize, to: usize) -> String {
    s.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// The words between two spots of a chapter, blocks separated by a line break. None when the range isn't in it.
pub fn quote(blocks: &[Block], range: &Range<Spot>) -> Option<String> {
    let ((sb, sc), (eb, ec)) = (range.start, range.end);
    if range.start >= range.end || eb >= blocks.len() {
        return None;
    }
    let len = |b: usize| block_text(&blocks[b]).chars().count();
    if sc > len(sb) || ec > len(eb) {
        return None;
    }
    let mut parts = Vec::new();
    for (b, block) in blocks.iter().enumerate().take(eb + 1).skip(sb) {
        let part = slice(block_text(block), if b == sb { sc } else { 0 }, if b == eb { ec } else { usize::MAX });
        if !part.is_empty() {
            parts.push(part);
        }
    }
    Some(parts.join("\n"))
}

/// The first words from a spot on, to show beside a bookmark. A picture borrows the words that follow it.
pub fn snippet(blocks: &[Block], at: Spot) -> String {
    for (b, block) in blocks.iter().enumerate().skip(at.0) {
        let from = if b == at.0 { at.1 } else { 0 };
        let text: String = block_text(block).chars().skip(from).take(121).collect();
        if !text.trim().is_empty() {
            let short: String = text.chars().take(120).collect();
            return if short.len() < text.len() { format!("{}…", short.trim()) } else { short.trim().to_string() };
        }
    }
    String::new()
}

/// Where a highlight is in the chapter now: where it was saved, or the nearest block that has the same words
/// when the text has shifted. None when the words are gone.
pub fn anchor(blocks: &[Block], a: &Annotation) -> Option<Range<Spot>> {
    let saved = a.start()..a.end();
    if quote(blocks, &saved).as_deref() == Some(a.quote.as_str()) {
        return Some(saved);
    }
    if a.quote.is_empty() || a.start_block != a.end_block {
        return None;
    }
    let len = a.quote.chars().count();
    blocks
        .iter()
        .enumerate()
        .filter_map(|(b, block)| {
            let text = block_text(block);
            text.find(&a.quote).map(|byte| (b, text[..byte].chars().count()))
        })
        .min_by_key(|(b, _)| b.abs_diff(saved.start.0))
        .map(|(b, c)| (b, c)..(b, c + len))
}

/// A chapter's annotations with every highlight where its words are now; highlights whose words are gone, which
/// can't be drawn, are left out (they stay in the list of the whole book).
pub fn placed(blocks: &[Block], items: Vec<Annotation>) -> Vec<Annotation> {
    items
        .into_iter()
        .filter_map(|mut a| {
            if a.kind == Kind::Highlight {
                let r = anchor(blocks, &a)?;
                (a.start_block, a.start_char, a.end_block, a.end_char) = (r.start.0 as i64, r.start.1 as i64, r.end.0 as i64, r.end.1 as i64);
            }
            Some(a)
        })
        .collect()
}

/// The part of `range` that lies in one block of `len` characters.
pub fn within(range: &Range<Spot>, block: usize, len: usize) -> Range<usize> {
    if block < range.start.0 || block > range.end.0 {
        return 0..0;
    }
    let from = if block == range.start.0 { range.start.1.min(len) } else { 0 };
    let to = if block == range.end.0 { range.end.1.min(len) } else { len };
    from..to.max(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(db: &Db) {
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO libraries(id,name,root_path,created_at) VALUES(1,'L','/x','t');
                 INSERT INTO series(id,library_id,folder_path,name,created_at,updated_at) VALUES(1,1,'/x/a','Harbor','t','t');
                 INSERT INTO books(id,series_id,library_id,path,file_name,format,title,created_at,updated_at) VALUES(1,1,1,'/x/a/1','one.cbz','cbz','','t','t'),(2,1,1,'/x/a/2','two.epub','epub','Two','t','t');",
            )
        })
        .unwrap();
    }

    fn user(db: &Db, name: &str) -> Access {
        let id = crate::auth::create_user(db, name, &crate::auth::random_token(16), false).unwrap();
        Access::for_user(&crate::auth::get_user(db, id).unwrap())
    }

    fn bookmark(page: usize) -> New {
        New { kind: Kind::Bookmark, page, range: (0, 0)..(0, 0), quote: String::new(), note: String::new(), color: String::new() }
    }

    fn highlight(quote: &str, color: &str) -> New {
        New { kind: Kind::Highlight, page: 1, range: (2, 4)..(2, 4 + quote.chars().count()), quote: quote.into(), note: " mine ".into(), color: color.into() }
    }

    #[test]
    fn each_user_keeps_their_own() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        library(&db);
        let (a, b) = (user(&db, "a"), user(&db, "b"));
        let first = add(&db, a.user_id, 1, &bookmark(4)).unwrap();
        assert_eq!(add(&db, a.user_id, 1, &bookmark(4)).unwrap().id, first.id, "the same page is bookmarked once");
        add(&db, a.user_id, 1, &bookmark(2)).unwrap();
        let h = add(&db, a.user_id, 2, &highlight("100% sure", "blue")).unwrap();
        assert_eq!((h.note.as_str(), h.color.as_str()), ("mine", "blue"));
        assert_eq!(for_book(&db, a.user_id, 1).iter().map(|x| x.page).collect::<Vec<_>>(), vec![2, 4]);
        assert!(for_book(&db, b.user_id, 1).is_empty());
        assert!(!delete(&db, b.user_id, h.id).unwrap() && update(&db, b.user_id, h.id, Some("x"), None).unwrap().is_none(), "nobody else can touch it");

        let count = |q: &str, kind| list(&db, &a, &Filter { kind, query: q.into() }, 0, 10).unwrap().1;
        assert_eq!((count("", None), count("", Some(Kind::Highlight)), count("SURE", None), count("harbor", None), count("0%", None), count("_", None)), (3, 1, 1, 3, 1, 0));
        let (rows, total) = list(&db, &a, &Filter::default(), 0, 2).unwrap();
        assert_eq!((rows.len(), total), (2, 3));
        assert_eq!(list(&db, &a, &Filter { kind: Some(Kind::Bookmark), ..Default::default() }, 0, 9).unwrap().0[0].book_title, "one.cbz");

        assert_eq!(update(&db, a.user_id, h.id, None, Some("green")).unwrap().unwrap().color, "green");
        assert_eq!(update(&db, a.user_id, h.id, Some(""), None).unwrap().unwrap().note, "");
        assert!(delete(&db, a.user_id, h.id).unwrap());
        // A book in the trash takes its bookmarks out of the list, and they come back with it.
        db.with(|c| c.execute("UPDATE books SET deleted_at='t' WHERE id=1", [])).unwrap();
        assert_eq!(count("", None), 0);
    }

    #[test]
    fn refuses_what_cannot_be_shown() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        library(&db);
        let a = user(&db, "a").user_id;
        assert!(add(&db, a, 2, &highlight("words", "mauve")).is_err());
        assert!(add(&db, a, 2, &highlight("  ", "blue")).is_err());
        assert!(add(&db, a, 2, &highlight(&"x".repeat(MAX_TEXT + 1), "blue")).is_err());
        let b = add(&db, a, 1, &bookmark(0)).unwrap();
        assert!(update(&db, a, b.id, None, Some("blue")).is_err());
        assert!(update(&db, a, b.id, Some(&"x".repeat(MAX_TEXT + 1)), None).is_err());
    }

    fn chapter() -> Vec<Block> {
        vec![Block::Heading(1, "Één".into()), Block::Rule, Block::Para("The café was “closed”.".into()), Block::Para("Rain fell.".into())]
    }

    #[test]
    fn quotes_count_characters_not_bytes() {
        let ch = chapter();
        assert_eq!(quote(&ch, &((2, 4)..(2, 8))).as_deref(), Some("café"));
        assert_eq!(quote(&ch, &((0, 1)..(3, 4))).as_deref(), Some("én\nThe café was “closed”.\nRain"));
        for bad in [(2, 8)..(2, 8), (3, 0)..(2, 0), (0, 0)..(9, 0), (0, 0)..(0, 4)] {
            assert_eq!(quote(&ch, &bad), None, "{bad:?}");
        }
        assert_eq!(snippet(&ch, (1, 0)), "The café was “closed”.");
        assert_eq!(snippet(&ch, (3, 5)), "fell.");
        assert_eq!(within(&((0, 1)..(3, 4)), 2, 22), 0..22);
        assert_eq!(within(&((0, 1)..(3, 4)), 3, 10), 0..4);
        assert!(within(&((2, 1)..(3, 4)), 0, 3).is_empty());
    }

    #[test]
    fn a_highlight_follows_its_words() {
        let mut a = Annotation { id: 1, book_id: 1, kind: Kind::Highlight, page: 0, start_block: 2, start_char: 4, end_block: 2, end_char: 8, quote: "café".into(), note: String::new(), color: "blue".into(), created_at: String::new(), updated_at: String::new() };
        let mut ch = chapter();
        assert_eq!(anchor(&ch, &a), Some((2, 4)..(2, 8)));
        ch.insert(0, Block::Para("New words, café too.".into()));
        assert_eq!(anchor(&ch, &a), Some((3, 4)..(3, 8)), "the nearest match wins");
        assert_eq!(placed(&ch, vec![a.clone()])[0].start(), (3, 4));
        a.quote = "gone".into();
        assert_eq!(anchor(&ch, &a), None);
        assert!(placed(&ch, vec![a.clone()]).is_empty());
        a.kind = Kind::Bookmark;
        assert_eq!(placed(&ch, vec![a]).len(), 1, "a bookmark stays where it was put");
    }
}
