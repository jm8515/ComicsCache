//! Groups of users, and the hide / allow rules that decide which comics a user or a group sees.
//!
//! A rule is "hide" or "allow" plus one of the things the library can be filtered by (a series, a
//! book, a library, a publisher, a genre and so on). How rules combine:
//! - Hide always wins: anything matching a hide rule of the user or of any of their groups is hidden.
//! - Allow rules make an allow list. If the user or any of their groups has at least one allow rule,
//!   the user sees only what matches one of those allow rules (minus anything hidden).
//! - The older per-user limits (libraries, highest age rating, labels) still apply on top.
//! - Admins are never limited by rules, so nobody can lock themselves out of managing the library.
//!
//! The rules become SQL fragments in `auth::Access`, which every list, search, feed, page, file and
//! download query already goes through, so a hidden comic can't be reached by its address either.

use crate::db::{bump_version, now, Db, DbResult};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Created on every start (not tied to a schema version number) so it merges cleanly with any
/// other schema change; every statement is idempotent.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS user_groups(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS user_group_members(
    group_id INTEGER NOT NULL REFERENCES user_groups(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    PRIMARY KEY(group_id, user_id)
);
CREATE INDEX IF NOT EXISTS ix_group_members_user ON user_group_members(user_id);
CREATE TABLE IF NOT EXISTS access_rules(
    id INTEGER PRIMARY KEY,
    user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
    group_id INTEGER REFERENCES user_groups(id) ON DELETE CASCADE,
    effect TEXT NOT NULL CHECK(effect IN ('hide','allow')),
    field TEXT NOT NULL,
    value TEXT NOT NULL,
    created_at TEXT NOT NULL,
    CHECK((user_id IS NULL) <> (group_id IS NULL))
);
CREATE INDEX IF NOT EXISTS ix_access_rules_user ON access_rules(user_id);
CREATE INDEX IF NOT EXISTS ix_access_rules_group ON access_rules(group_id);
CREATE UNIQUE INDEX IF NOT EXISTS ux_access_rules ON access_rules(COALESCE(user_id,0), COALESCE(group_id,0), effect, field, value COLLATE NOCASE);
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleEffect {
    Hide,
    Allow,
}

impl RuleEffect {
    pub fn key(self) -> &'static str {
        match self {
            RuleEffect::Hide => "hide",
            RuleEffect::Allow => "allow",
        }
    }
    pub fn parse(s: &str) -> Option<RuleEffect> {
        match s.trim().to_ascii_lowercase().as_str() {
            "hide" => Some(RuleEffect::Hide),
            "allow" => Some(RuleEffect::Allow),
            _ => None,
        }
    }
}

/// Everything the library can be filtered by, and so everything a rule can hide or allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleField {
    Series,
    Book,
    Library,
    Collection,
    ReadList,
    Publisher,
    Genre,
    Tag,
    Label,
    Author,
    Language,
    AgeRating,
    SeriesType,
    Format,
}

/// What kind of value a rule of this field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// The id of a series, book, library, collection or read list.
    Id,
    /// A name, compared without regard to upper and lower case.
    Text,
    /// A whole number (the age rating).
    Number,
}

impl RuleField {
    pub const ALL: [RuleField; 14] = [
        RuleField::Series,
        RuleField::Book,
        RuleField::Library,
        RuleField::Collection,
        RuleField::ReadList,
        RuleField::Publisher,
        RuleField::Genre,
        RuleField::Tag,
        RuleField::Label,
        RuleField::Author,
        RuleField::Language,
        RuleField::AgeRating,
        RuleField::SeriesType,
        RuleField::Format,
    ];

    pub fn key(self) -> &'static str {
        match self {
            RuleField::Series => "series",
            RuleField::Book => "book",
            RuleField::Library => "library",
            RuleField::Collection => "collection",
            RuleField::ReadList => "read_list",
            RuleField::Publisher => "publisher",
            RuleField::Genre => "genre",
            RuleField::Tag => "tag",
            RuleField::Label => "label",
            RuleField::Author => "author",
            RuleField::Language => "language",
            RuleField::AgeRating => "age_rating",
            RuleField::SeriesType => "series_type",
            RuleField::Format => "format",
        }
    }

    pub fn parse(s: &str) -> Option<RuleField> {
        let s = s.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        let s = match s.as_str() {
            "readlist" => "read_list",
            "type" => "series_type",
            "age" => "age_rating",
            "writer" | "artist" => "author",
            other => other,
        }
        .to_string();
        RuleField::ALL.into_iter().find(|f| f.key() == s)
    }

    /// English name, as shown in the web app and the API.
    pub fn label(self) -> &'static str {
        match self {
            RuleField::Series => "Series",
            RuleField::Book => "Book",
            RuleField::Library => "Library",
            RuleField::Collection => "Collection",
            RuleField::ReadList => "Read list",
            RuleField::Publisher => "Publisher",
            RuleField::Genre => "Genre",
            RuleField::Tag => "Tag",
            RuleField::Label => "Label",
            RuleField::Author => "Author",
            RuleField::Language => "Language",
            RuleField::AgeRating => "Age rating above",
            RuleField::SeriesType => "Type",
            RuleField::Format => "File format",
        }
    }

    /// Translation key for the desktop window.
    pub fn i18n_key(self) -> &'static str {
        match self {
            RuleField::Series => "rule.series",
            RuleField::Book => "rule.book",
            RuleField::Library => "rule.library",
            RuleField::Collection => "rule.collection",
            RuleField::ReadList => "rule.read_list",
            RuleField::Publisher => "rule.publisher",
            RuleField::Genre => "rule.genre",
            RuleField::Tag => "rule.tag",
            RuleField::Label => "rule.label",
            RuleField::Author => "rule.author",
            RuleField::Language => "rule.language",
            RuleField::AgeRating => "rule.age_rating",
            RuleField::SeriesType => "rule.series_type",
            RuleField::Format => "rule.format",
        }
    }

    pub fn value_kind(self) -> ValueKind {
        match self {
            RuleField::Series
            | RuleField::Book
            | RuleField::Library
            | RuleField::Collection
            | RuleField::ReadList => ValueKind::Id,
            RuleField::AgeRating => ValueKind::Number,
            _ => ValueKind::Text,
        }
    }

    /// "Allow only rated above N" makes no sense, so the age rating can only hide.
    pub fn can(self, effect: RuleEffect) -> bool {
        !(self == RuleField::AgeRating && effect == RuleEffect::Allow)
    }

    /// True when a rule on this field can cover a whole series. False for rules that pick out
    /// single books: a book, a read list, a file format, or an author (their own books only, so
    /// hiding a writer doesn't hide an anthology they wrote one issue of).
    pub fn is_series_level(self) -> bool {
        !matches!(
            self,
            RuleField::Book | RuleField::ReadList | RuleField::Format | RuleField::Author
        )
    }

    /// True when a rule on this field also looks at each book's own details, so it can hide some
    /// books of a series that it doesn't hide as a whole.
    pub fn checks_books(self) -> bool {
        matches!(
            self,
            RuleField::Book
                | RuleField::ReadList
                | RuleField::Format
                | RuleField::Author
                | RuleField::Publisher
                | RuleField::Genre
                | RuleField::Tag
                | RuleField::AgeRating
        )
    }
}

/// One hide or allow rule, owned by a user or by a group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    pub effect: RuleEffect,
    pub field: RuleField,
    pub value: String,
    pub user_id: Option<i64>,
    pub group_id: Option<i64>,
}

impl Rule {
    /// A rule that isn't stored anywhere (tests and previews).
    pub fn new(effect: RuleEffect, field: RuleField, value: &str) -> Rule {
        Rule {
            id: 0,
            effect,
            field,
            value: value.to_string(),
            user_id: None,
            group_id: None,
        }
    }
}

/// Who a rule belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    User(i64),
    Group(i64),
}

#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub member_ids: Vec<i64>,
    pub rules: Vec<Rule>,
}

// ------------------------------------------------------------------ storage

fn rule_from_row(r: &rusqlite::Row) -> rusqlite::Result<Option<Rule>> {
    let effect: String = r.get(1)?;
    let field: String = r.get(2)?;
    let (Some(effect), Some(field)) = (RuleEffect::parse(&effect), RuleField::parse(&field)) else {
        return Ok(None);
    };
    Ok(Some(Rule {
        id: r.get(0)?,
        effect,
        field,
        value: r.get(3)?,
        user_id: r.get(4)?,
        group_id: r.get(5)?,
    }))
}

const RULE_COLS: &str = "id,effect,field,value,user_id,group_id";

fn rules_where(c: &Connection, sql: &str, id: i64) -> DbResult<Vec<Rule>> {
    let mut st = c.prepare(&format!("SELECT {RULE_COLS} FROM access_rules WHERE {sql} ORDER BY effect DESC, field, value COLLATE NOCASE"))?;
    let v = st
        .query_map([id], rule_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(v.into_iter().flatten().collect())
}

/// The user's own rules (not those of their groups).
pub fn user_rules(db: &Db, user_id: i64) -> Vec<Rule> {
    db.with(|c| rules_where(c, "user_id=?1", user_id))
        .unwrap_or_default()
}

pub fn group_rules(db: &Db, group_id: i64) -> Vec<Rule> {
    db.with(|c| rules_where(c, "group_id=?1", group_id))
        .unwrap_or_default()
}

/// Every rule that applies to a user: their own plus those of each group they are in.
pub fn effective_rules(c: &Connection, user_id: i64) -> DbResult<Vec<Rule>> {
    rules_where(
        c,
        "user_id=?1 OR group_id IN (SELECT group_id FROM user_group_members WHERE user_id=?1)",
        user_id,
    )
}

pub fn groups_of_user(c: &Connection, user_id: i64) -> DbResult<Vec<i64>> {
    let mut st =
        c.prepare("SELECT group_id FROM user_group_members WHERE user_id=?1 ORDER BY group_id")?;
    let v = st
        .query_map([user_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn list_groups(db: &Db) -> Vec<Group> {
    let ids: Vec<i64> = db
        .with(|c| {
            let mut st = c.prepare("SELECT id FROM user_groups ORDER BY name COLLATE NOCASE")?;
            let v = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    ids.into_iter().filter_map(|id| get_group(db, id)).collect()
}

pub fn get_group(db: &Db, id: i64) -> Option<Group> {
    db.with(|c| {
        let g = c
            .query_row(
                "SELECT id,name,description FROM user_groups WHERE id=?1",
                [id],
                |r| {
                    Ok(Group {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        description: r.get(2)?,
                        member_ids: vec![],
                        rules: vec![],
                    })
                },
            )
            .optional()?;
        let Some(mut g) = g else { return Ok(None) };
        let mut st =
            c.prepare("SELECT user_id FROM user_group_members WHERE group_id=?1 ORDER BY user_id")?;
        g.member_ids = st
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        g.rules = rules_where(c, "group_id=?1", id)?;
        Ok(Some(g))
    })
    .ok()
    .flatten()
}

fn unique_err(e: impl std::fmt::Display, what: &str) -> String {
    let s = e.to_string();
    if s.contains("UNIQUE") {
        what.to_string()
    } else {
        s
    }
}

pub fn create_group(db: &Db, name: &str, description: &str) -> Result<i64, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the group a name".into());
    }
    let id = db
        .with(|c| {
            c.execute(
                "INSERT INTO user_groups(name,description,created_at) VALUES(?1,?2,?3)",
                params![name, description.trim(), now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| unique_err(e, &format!("A group called \"{name}\" already exists")))?;
    bump_version();
    Ok(id)
}

pub fn update_group(db: &Db, id: i64, name: &str, description: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the group a name".into());
    }
    let n = db
        .with(|c| {
            c.execute(
                "UPDATE user_groups SET name=?2, description=?3 WHERE id=?1",
                params![id, name, description.trim()],
            )
        })
        .map_err(|e| unique_err(e, &format!("A group called \"{name}\" already exists")))?;
    if n == 0 {
        return Err("That group doesn't exist".into());
    }
    bump_version();
    Ok(())
}

pub fn delete_group(db: &Db, id: i64) -> DbResult<()> {
    db.tx(|c| {
        c.execute("DELETE FROM access_rules WHERE group_id=?1", [id])?;
        c.execute("DELETE FROM user_group_members WHERE group_id=?1", [id])?;
        c.execute("DELETE FROM user_groups WHERE id=?1", [id])?;
        Ok(())
    })?;
    bump_version();
    Ok(())
}

/// Replaces a group's members.
pub fn set_members(db: &Db, group_id: i64, user_ids: &[i64]) -> DbResult<()> {
    db.tx(|c| {
        c.execute("DELETE FROM user_group_members WHERE group_id=?1", [group_id])?;
        for u in user_ids {
            c.execute("INSERT OR IGNORE INTO user_group_members(group_id,user_id) SELECT ?1, id FROM users WHERE id=?2", [group_id, *u])?;
        }
        Ok(())
    })?;
    bump_version();
    Ok(())
}

/// Replaces the groups a user is in.
pub fn set_user_groups(db: &Db, user_id: i64, group_ids: &[i64]) -> DbResult<()> {
    db.tx(|c| {
        c.execute("DELETE FROM user_group_members WHERE user_id=?1", [user_id])?;
        for g in group_ids {
            c.execute("INSERT OR IGNORE INTO user_group_members(group_id,user_id) SELECT id, ?2 FROM user_groups WHERE id=?1", [*g, user_id])?;
        }
        Ok(())
    })?;
    bump_version();
    Ok(())
}

/// Checks and tidies a rule's value; returns the value to store.
pub fn validate(effect: RuleEffect, field: RuleField, value: &str) -> Result<String, String> {
    if !field.can(effect) {
        return Err(
            "An age rating can only be hidden (for example: hide anything rated above 13+)".into(),
        );
    }
    let v = value.trim();
    if v.is_empty() {
        return Err(format!(
            "Pick a {} for the rule",
            field.label().to_lowercase()
        ));
    }
    match field.value_kind() {
        ValueKind::Id => v.parse::<i64>().map(|n| n.to_string()).map_err(|_| {
            format!(
                "The {} must be picked from the list",
                field.label().to_lowercase()
            )
        }),
        ValueKind::Number => match v.trim_end_matches('+').parse::<i64>() {
            Ok(n) if (0..=99).contains(&n) => Ok(n.to_string()),
            _ => Err("The age rating must be a number from 0 to 99".into()),
        },
        ValueKind::Text => Ok(
            if field == RuleField::Format || field == RuleField::SeriesType {
                v.to_lowercase()
            } else {
                v.to_string()
            },
        ),
    }
}

/// Adds a rule to a user or a group. Adding a rule that already exists returns the existing one.
pub fn add_rule(
    db: &Db,
    owner: Owner,
    effect: RuleEffect,
    field: RuleField,
    value: &str,
) -> Result<i64, String> {
    let value = validate(effect, field, value)?;
    let (uid, gid) = match owner {
        Owner::User(u) => (Some(u), None),
        Owner::Group(g) => (None, Some(g)),
    };
    let id = db
        .with(|c| {
            let exists = match owner {
                Owner::User(u) => c.query_row("SELECT COUNT(*) FROM users WHERE id=?1", [u], |r| r.get::<_, i64>(0))?,
                Owner::Group(g) => c.query_row("SELECT COUNT(*) FROM user_groups WHERE id=?1", [g], |r| r.get::<_, i64>(0))?,
            };
            if exists == 0 {
                return Ok(None);
            }
            let found: Option<i64> = c
                .query_row(
                    "SELECT id FROM access_rules WHERE COALESCE(user_id,0)=COALESCE(?1,0) AND COALESCE(group_id,0)=COALESCE(?2,0) AND effect=?3 AND field=?4 AND value=?5 COLLATE NOCASE",
                    params![uid, gid, effect.key(), field.key(), value],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = found {
                return Ok(Some(id));
            }
            c.execute(
                "INSERT INTO access_rules(user_id,group_id,effect,field,value,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
                params![uid, gid, effect.key(), field.key(), value, now()],
            )?;
            Ok(Some(c.last_insert_rowid()))
        })
        .map_err(|e| e.to_string())?
        .ok_or_else(|| match owner {
            Owner::User(_) => "That user doesn't exist".to_string(),
            Owner::Group(_) => "That group doesn't exist".to_string(),
        })?;
    bump_version();
    Ok(id)
}

pub fn get_rule(db: &Db, id: i64) -> Option<Rule> {
    db.with(|c| {
        c.query_row(
            &format!("SELECT {RULE_COLS} FROM access_rules WHERE id=?1"),
            [id],
            rule_from_row,
        )
        .optional()
    })
    .ok()
    .flatten()
    .flatten()
}

/// Removes one rule if it belongs to `owner`; returns whether it did.
pub fn delete_rule(db: &Db, owner: Owner, rule_id: i64) -> DbResult<bool> {
    let n = db.with(|c| match owner {
        Owner::User(u) => c.execute(
            "DELETE FROM access_rules WHERE id=?1 AND user_id=?2",
            [rule_id, u],
        ),
        Owner::Group(g) => c.execute(
            "DELETE FROM access_rules WHERE id=?1 AND group_id=?2",
            [rule_id, g],
        ),
    })?;
    bump_version();
    Ok(n > 0)
}

/// A short readable description of what a rule matches, such as "Series: Saga" or "Age rating above 13+".
pub fn describe(db: &Db, r: &Rule) -> String {
    format!("{}: {}", r.field.label(), describe_value(db, r))
}

/// The value part of [`describe`]: a series, book or list name instead of its id, "13+" for an age.
pub fn describe_value(db: &Db, r: &Rule) -> String {
    let id = r.value.parse::<i64>().unwrap_or(-1);
    let name = |sql: &str| {
        db.with(|c| {
            c.query_row(sql, [id], |row| row.get::<_, String>(0))
                .optional()
        })
        .ok()
        .flatten()
    };
    let what = match r.field {
        RuleField::Series => name("SELECT name || COALESCE(' (' || year || ')', '') FROM series WHERE id=?1"),
        RuleField::Book => name("SELECT s.name || CASE WHEN b.number<>'' THEN ' #' || b.number ELSE '' END || CASE WHEN b.title<>'' THEN ' - ' || b.title ELSE '' END FROM books b JOIN series s ON s.id=b.series_id WHERE b.id=?1"),
        RuleField::Library => name("SELECT name FROM libraries WHERE id=?1"),
        RuleField::Collection => name("SELECT name FROM collections WHERE id=?1"),
        RuleField::ReadList => name("SELECT name FROM readlists WHERE id=?1"),
        RuleField::AgeRating => Some(format!("{}+", r.value)),
        RuleField::SeriesType => Some(series_type_label(&r.value).to_string()),
        RuleField::Format => Some(r.value.to_uppercase()),
        _ => Some(r.value.clone()),
    };
    what.unwrap_or_else(|| format!("(removed, #{})", r.value))
}

pub fn series_type_label(v: &str) -> &str {
    match v {
        "ongoing" => "Issues",
        "tpb" => "TPB",
        "gn" => "GN",
        "oneshot" => "One-shots",
        other => other,
    }
}

/// Choices for each field's value, for the rule editors. Series and books are searched instead.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Choices {
    pub libraries: Vec<(i64, String)>,
    pub collections: Vec<(i64, String)>,
    pub read_lists: Vec<(i64, String)>,
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub labels: Vec<String>,
    pub authors: Vec<String>,
    pub languages: Vec<String>,
    pub series_types: Vec<(String, String)>,
    pub formats: Vec<String>,
    pub age_ratings: Vec<(i64, String)>,
}

pub fn choices(db: &Db) -> Choices {
    let pairs = |sql: &str| -> Vec<(i64, String)> {
        db.with(|c| {
            let mut st = c.prepare(sql)?;
            let v = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
    };
    let strings = |sql: &str| -> Vec<String> {
        db.with(|c| {
            let mut st = c.prepare(sql)?;
            let v = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
    };
    let split = |rows: Vec<String>| {
        let mut set: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        for r in rows {
            for x in crate::models::split_list(&r) {
                set.entry(x.to_lowercase()).or_insert(x);
            }
        }
        set.into_values().collect::<Vec<_>>()
    };
    let mut authors = split(strings(
        "SELECT DISTINCT writers FROM books WHERE deleted_at IS NULL AND writers<>'' LIMIT 5000",
    ));
    authors.extend(split(strings(
        "SELECT DISTINCT artists FROM books WHERE deleted_at IS NULL AND artists<>'' LIMIT 5000",
    )));
    authors.sort_by_key(|a| a.to_lowercase());
    authors.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let mut publishers = strings("SELECT DISTINCT publisher FROM series WHERE publisher<>'' UNION SELECT DISTINCT publisher FROM books WHERE publisher<>'' AND deleted_at IS NULL");
    publishers.sort_by_key(|a| a.to_lowercase());
    publishers.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let mut genres = strings("SELECT DISTINCT genres FROM series WHERE genres<>''");
    genres.extend(strings(
        "SELECT DISTINCT genres FROM books WHERE genres<>'' AND deleted_at IS NULL LIMIT 5000",
    ));
    let mut tags = strings("SELECT DISTINCT tags FROM series WHERE tags<>''");
    tags.extend(strings(
        "SELECT DISTINCT tags FROM books WHERE tags<>'' AND deleted_at IS NULL LIMIT 5000",
    ));
    Choices {
        libraries: pairs("SELECT id,name FROM libraries ORDER BY name COLLATE NOCASE"),
        collections: pairs("SELECT id,name FROM collections ORDER BY name COLLATE NOCASE"),
        read_lists: pairs("SELECT id,name FROM readlists ORDER BY name COLLATE NOCASE"),
        publishers,
        genres: split(genres),
        tags: split(tags),
        labels: split(strings(
            "SELECT DISTINCT labels FROM series WHERE labels<>''",
        )),
        authors,
        languages: strings("SELECT DISTINCT language FROM series WHERE language<>'' ORDER BY 1"),
        series_types: ["ongoing", "tpb", "gn", "oneshot"]
            .iter()
            .map(|t| (t.to_string(), series_type_label(t).to_string()))
            .collect(),
        formats: strings(
            "SELECT DISTINCT LOWER(format) FROM books WHERE deleted_at IS NULL ORDER BY 1",
        ),
        age_ratings: vec![
            (0, "Everyone (0+)".into()),
            (10, "10+".into()),
            (12, "12+".into()),
            (13, "Teen (13+)".into()),
            (15, "15+".into()),
            (16, "16+".into()),
            (17, "Mature (17+)".into()),
        ],
    }
}

// ------------------------------------------------------------------ SQL

fn lit(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn num(s: &str) -> i64 {
    s.trim().parse().unwrap_or(-1)
}

/// True when the comma- or semicolon-separated list in `col` holds `value` (any case, no wildcards).
fn list_has(col: &str, value: &str) -> String {
    format!(
        "instr(',' || LOWER(REPLACE(REPLACE(REPLACE(REPLACE({col}, ', ', ','), '; ', ','), ';', ','), ' ,', ',')) || ',', {}) > 0",
        lit(&format!(",{},", value.trim().to_lowercase()))
    )
}

/// Wraps a condition so NULL columns count as "doesn't match" (and NOT keeps working).
fn safe(cond: String) -> String {
    format!("IFNULL(({cond}), 0)")
}

/// The condition "this whole series matches the rule", over series alias `s`.
/// None for rules that pick out single books (a book, a read list, a file format, an author).
pub fn series_match(r: &Rule, s: &str) -> Option<String> {
    let v = &r.value;
    let c = match r.field {
        RuleField::Series => format!("{s}.id = {}", num(v)),
        RuleField::Library => format!("{s}.library_id = {}", num(v)),
        RuleField::Collection => format!(
            "{s}.id IN (SELECT series_id FROM collection_series WHERE collection_id = {})",
            num(v)
        ),
        RuleField::Publisher => format!("{s}.publisher = {} COLLATE NOCASE", lit(v)),
        RuleField::Genre => list_has(&format!("{s}.genres"), v),
        RuleField::Tag => list_has(&format!("{s}.tags"), v),
        RuleField::Label => list_has(&format!("{s}.labels"), v),
        RuleField::Language => format!("{s}.language = {} COLLATE NOCASE", lit(v)),
        RuleField::SeriesType => format!("{s}.series_type = {} COLLATE NOCASE", lit(v)),
        RuleField::AgeRating => format!("{s}.age_rating > {}", num(v)),
        RuleField::Book | RuleField::ReadList | RuleField::Format | RuleField::Author => {
            return None
        }
    };
    Some(safe(c))
}

/// The condition "this book matches the rule", over book alias `b` whose series is alias `s`.
/// A book matches when its series does, or when its own details do.
pub fn book_match(r: &Rule, b: &str, s: &str) -> String {
    let v = &r.value;
    let own = match r.field {
        RuleField::Book => Some(format!("{b}.id = {}", num(v))),
        RuleField::ReadList => Some(format!(
            "{b}.id IN (SELECT book_id FROM readlist_books WHERE readlist_id = {})",
            num(v)
        )),
        RuleField::Format => Some(format!("{b}.format = {} COLLATE NOCASE", lit(v))),
        RuleField::Author => Some(format!(
            "({} OR {})",
            list_has(&format!("{b}.writers"), v),
            list_has(&format!("{b}.artists"), v)
        )),
        RuleField::Publisher => Some(format!("{b}.publisher = {} COLLATE NOCASE", lit(v))),
        RuleField::Genre => Some(list_has(&format!("{b}.genres"), v)),
        RuleField::Tag => Some(list_has(&format!("{b}.tags"), v)),
        RuleField::AgeRating => Some(format!("{b}.age_rating > {}", num(v))),
        _ => None,
    };
    match (series_match(r, s), own) {
        (Some(sm), Some(o)) => format!("({sm} OR {})", safe(o)),
        (Some(sm), None) => sm,
        (None, Some(o)) => safe(o),
        (None, None) => "0".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small library where each rule field has something to match, and what each rule leaves visible.
    #[test]
    fn every_field_hides_and_allows_the_right_things() {
        use crate::repo::{list_books, list_series, BookFilter, SeriesFilter};
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        db.tx(|c| {
            let t = now();
            c.execute_batch(&format!(
                "INSERT INTO libraries(id,name,root_path,created_at) VALUES(1,'Kids shelf','/k','{t}'),(2,'Grown-ups','/g','{t}');
                 INSERT INTO series(id,library_id,folder_path,name,sort_name,publisher,genres,tags,labels,language,series_type,age_rating,book_count,created_at,updated_at) VALUES
                   (1,1,'/k/a','Alpha','Alpha','Acme','Humor','funny','kids','en','ongoing',0,2,'{t}','{t}'),
                   (2,2,'/g/b','Beta','Beta','Dark Horse','Horror; Crime','scary','adult, late','fr','tpb',17,2,'{t}','{t}'),
                   (3,1,'/k/c','Gamma','Gamma','Acme','Adventure','','','en','gn',NULL,0,'{t}','{t}');
                 INSERT INTO books(id,series_id,library_id,path,file_name,format,number,number_sort,writers,artists,genres,age_rating,created_at,updated_at) VALUES
                   (11,1,1,'/k/a/1.cbz','1.cbz','cbz','1',1,'Ann','Zed','',0,'{t}','{t}'),
                   (12,1,1,'/k/a/2.pdf','2.pdf','pdf','2',2,'Bob','','Romance',NULL,'{t}','{t}'),
                   (21,2,2,'/g/b/1.cbz','1.cbz','cbz','1',1,'Cid','','',17,'{t}','{t}'),
                   (22,2,2,'/g/b/2.epub','2.epub','epub','2',2,'Ann','','',17,'{t}','{t}');
                 INSERT INTO collections(id,name,created_at) VALUES(1,'Spooky','{t}');
                 INSERT INTO collection_series(collection_id,series_id) VALUES(1,2);
                 INSERT INTO readlists(id,name,created_at) VALUES(1,'Bob picks','{t}');
                 INSERT INTO readlist_books(readlist_id,book_id) VALUES(1,12);"
            ))?;
            Ok(())
        })
        .unwrap();
        use RuleEffect::{Allow as A, Hide as H};
        use RuleField::*;
        let cases: Vec<(Vec<(RuleEffect, RuleField, &str)>, Vec<i64>, Vec<i64>)> = vec![
            (vec![], vec![1, 2, 3], vec![11, 12, 21, 22]),
            (vec![(H, Series, "2")], vec![1, 3], vec![11, 12]),
            (vec![(H, Book, "12")], vec![1, 2, 3], vec![11, 21, 22]),
            (vec![(H, Library, "2")], vec![1, 3], vec![11, 12]),
            (vec![(H, Collection, "1")], vec![1, 3], vec![11, 12]),
            (vec![(H, ReadList, "1")], vec![1, 2, 3], vec![11, 21, 22]),
            (vec![(H, Publisher, "dark horse")], vec![1, 3], vec![11, 12]),
            (vec![(H, Genre, "horror")], vec![1, 3], vec![11, 12]),
            (vec![(H, Genre, "romance")], vec![1, 2, 3], vec![11, 21, 22]),
            (vec![(H, Genre, "Hor")], vec![1, 2, 3], vec![11, 12, 21, 22]),
            (vec![(H, Tag, "scary")], vec![1, 3], vec![11, 12]),
            (vec![(H, Label, "late")], vec![1, 3], vec![11, 12]),
            (vec![(H, Author, "ann")], vec![1, 2, 3], vec![12, 21]),
            (vec![(H, Author, "zed")], vec![1, 2, 3], vec![12, 21, 22]),
            (vec![(H, Language, "FR")], vec![1, 3], vec![11, 12]),
            (vec![(H, AgeRating, "13")], vec![1, 3], vec![11, 12]),
            (vec![(H, SeriesType, "tpb")], vec![1, 3], vec![11, 12]),
            (vec![(H, Format, "pdf")], vec![1, 2, 3], vec![11, 21, 22]),
            (
                vec![(H, Format, "cbz"), (H, Format, "pdf")],
                vec![2, 3],
                vec![22],
            ),
            (vec![(A, Series, "1")], vec![1], vec![11, 12]),
            (vec![(A, Library, "1")], vec![1, 3], vec![11, 12]),
            (vec![(A, Genre, "adventure")], vec![3], vec![]),
            (vec![(A, Format, "epub")], vec![2], vec![22]),
            (vec![(A, Author, "bob")], vec![1], vec![12]),
            (vec![(A, ReadList, "1")], vec![1], vec![12]),
            (vec![(A, Collection, "1")], vec![2], vec![21, 22]),
            (
                vec![(A, Series, "1"), (A, Series, "2")],
                vec![1, 2],
                vec![11, 12, 21, 22],
            ),
            (vec![(A, Series, "1"), (H, Series, "1")], vec![], vec![]),
            (vec![(A, Series, "2"), (H, Book, "21")], vec![2], vec![22]),
            (
                vec![(A, Publisher, "acme"), (H, AgeRating, "10")],
                vec![1, 3],
                vec![11, 12],
            ),
        ];
        for (rules, want_series, want_books) in cases {
            let rules: Vec<Rule> = rules
                .into_iter()
                .map(|(e, f, v)| Rule::new(e, f, &validate(e, f, v).unwrap()))
                .collect();
            let a = crate::auth::Access {
                user_id: 1,
                hide: rules
                    .iter()
                    .filter(|r| r.effect == RuleEffect::Hide)
                    .cloned()
                    .collect(),
                allow: rules
                    .iter()
                    .filter(|r| r.effect == RuleEffect::Allow)
                    .cloned()
                    .collect(),
                ..Default::default()
            };
            let mut series: Vec<i64> = list_series(
                &db,
                &a,
                &SeriesFilter {
                    include_missing: true,
                    ..Default::default()
                },
                0,
                100,
            )
            .unwrap()
            .0
            .iter()
            .map(|c| c.series.id)
            .collect();
            series.sort();
            let mut books: Vec<i64> = list_books(&db, &a, &BookFilter::default(), 0, 100)
                .unwrap()
                .0
                .iter()
                .map(|c| c.book.id)
                .collect();
            books.sort();
            assert_eq!(
                (&series, &books),
                (&want_series, &want_books),
                "rules {rules:?}"
            );
            // Everything else that filters by access runs with these rules too.
            for sid in [1, 2] {
                let visible = crate::repo::visible_books_in_series(&db, &a, sid).unwrap();
                assert!(visible.iter().all(|b| want_books.contains(&b.id)));
            }
            let cols = crate::repo::collections_for(&db, &a);
            assert_eq!(
                cols.iter().any(|c| c.id == 1),
                want_series.contains(&2),
                "collection follows its series, rules {rules:?}"
            );
            let lists = crate::repo::readlists_for(&db, &a);
            assert_eq!(
                lists.iter().any(|l| l.id == 1),
                want_books.contains(&12),
                "read list follows its books, rules {rules:?}"
            );
            let f = crate::repo::facets(&db, &a);
            assert_eq!(
                f.publishers.iter().any(|p| p == "Dark Horse"),
                want_series.contains(&2)
            );
            crate::repo::keep_reading(&db, &a, 10);
            crate::repo::on_deck(&db, &a, 10);
            for b in [11, 12, 21, 22] {
                assert_eq!(
                    crate::repo::book_card_by_id(&db, &a, b).is_some(),
                    want_books.contains(&b)
                );
            }
        }
        // A series whose usual cover is hidden shows a visible book's cover instead.
        let a = crate::auth::Access {
            user_id: 1,
            hide: vec![Rule::new(RuleEffect::Hide, RuleField::Book, "11")],
            ..Default::default()
        };
        let alpha = list_series(&db, &a, &SeriesFilter::default(), 0, 10)
            .unwrap()
            .0
            .into_iter()
            .find(|c| c.series.id == 1)
            .unwrap();
        assert_eq!((alpha.cover_book, alpha.cover_hidden), (Some(12), true));
    }

    #[test]
    fn fields_round_trip_and_validate() {
        for f in RuleField::ALL {
            assert_eq!(RuleField::parse(f.key()), Some(f));
        }
        assert_eq!(RuleField::parse("Read list"), Some(RuleField::ReadList));
        assert_eq!(RuleField::parse("type"), Some(RuleField::SeriesType));
        assert!(validate(RuleEffect::Allow, RuleField::AgeRating, "13").is_err());
        assert_eq!(
            validate(RuleEffect::Hide, RuleField::AgeRating, "13+").unwrap(),
            "13"
        );
        assert!(
            validate(RuleEffect::Hide, RuleField::Series, "Saga").is_err(),
            "series are picked by id"
        );
        assert!(validate(RuleEffect::Hide, RuleField::Publisher, "  ").is_err());
        assert_eq!(
            validate(RuleEffect::Hide, RuleField::Format, " PDF ").unwrap(),
            "pdf"
        );
    }

    #[test]
    fn sql_is_quoted_and_null_safe() {
        let r = Rule::new(
            RuleEffect::Hide,
            RuleField::Publisher,
            "O'Reilly');DROP TABLE users;--",
        );
        let s = series_match(&r, "s").unwrap();
        assert!(s.contains("'O''Reilly'');DROP TABLE users;--'"));
        assert!(s.starts_with("IFNULL("));
        let g = series_match(
            &Rule::new(RuleEffect::Hide, RuleField::Genre, "Horror%"),
            "s",
        )
        .unwrap();
        assert!(
            g.contains("instr(") && g.contains("',horror%,'"),
            "no LIKE wildcards: {g}"
        );
        assert!(series_match(&Rule::new(RuleEffect::Hide, RuleField::Book, "4"), "s").is_none());
        assert!(
            book_match(&Rule::new(RuleEffect::Hide, RuleField::Book, "4"), "b", "s")
                .contains("b.id = 4")
        );
        assert!(
            book_match(
                &Rule::new(RuleEffect::Hide, RuleField::Series, "x"),
                "b",
                "s"
            )
            .contains("s.id = -1"),
            "a bad id matches nothing"
        );
    }

    #[test]
    fn groups_members_and_rules() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let kid = crate::auth::create_user(&db, "kid", "secret123", false).unwrap();
        let g = create_group(&db, "Kids", "Under 13").unwrap();
        assert!(create_group(&db, "kids", "").is_err(), "names are unique");
        set_members(&db, g, &[kid, 999]).unwrap();
        assert_eq!(get_group(&db, g).unwrap().member_ids, vec![kid]);
        let r1 = add_rule(
            &db,
            Owner::Group(g),
            RuleEffect::Hide,
            RuleField::Publisher,
            "Image",
        )
        .unwrap();
        assert_eq!(
            add_rule(
                &db,
                Owner::Group(g),
                RuleEffect::Hide,
                RuleField::Publisher,
                "image"
            )
            .unwrap(),
            r1,
            "no duplicates"
        );
        add_rule(
            &db,
            Owner::User(kid),
            RuleEffect::Allow,
            RuleField::Genre,
            "Humor",
        )
        .unwrap();
        assert!(add_rule(
            &db,
            Owner::User(424242),
            RuleEffect::Hide,
            RuleField::Genre,
            "Horror"
        )
        .is_err());
        let eff = db.with(|c| effective_rules(c, kid)).unwrap();
        assert_eq!(eff.len(), 2);
        assert_eq!(describe(&db, &eff[0]), "Publisher: Image");
        assert!(
            !delete_rule(&db, Owner::User(kid), r1).unwrap(),
            "a user can't delete a group's rule"
        );
        set_user_groups(&db, kid, &[]).unwrap();
        assert_eq!(db.with(|c| effective_rules(c, kid)).unwrap().len(), 1);
        delete_group(&db, g).unwrap();
        assert!(get_group(&db, g).is_none());
        assert!(get_rule(&db, r1).is_none());
    }
}
