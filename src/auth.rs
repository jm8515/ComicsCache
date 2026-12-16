//! Users, roles, passwords, API keys, sessions and per-user content restrictions.

use crate::db::{now, Db, DbResult};
use crate::groups::{self, Rule, RuleEffect, RuleField};
use crate::models::{split_list, User};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use rand::distr::Alphanumeric;
use rand::RngExt;
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

pub fn hash_password(pw: &str) -> String {
    // argon2 picks a fresh random 16-byte salt from the OS for each hash.
    Argon2::default()
        .hash_password(pw.as_bytes())
        .expect("hash")
        .to_string()
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(pw.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn random_token(len: usize) -> String {
    rand::rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

fn load_user(db: &Db, id: i64) -> DbResult<Option<User>> {
    db.with(|c| {
        let u = c
            .query_row(
                "SELECT id,username,email,is_admin,all_libraries,age_rating_max,labels_allow,labels_exclude,locale FROM users WHERE id=?1",
                [id],
                |r| {
                    Ok(User {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        email: r.get(2)?,
                        is_admin: r.get(3)?,
                        all_libraries: r.get(4)?,
                        library_ids: vec![],
                        age_rating_max: r.get(5)?,
                        labels_allow: r.get(6)?,
                        labels_exclude: r.get(7)?,
                        locale: r.get(8)?,
                        group_ids: vec![],
                        rules: vec![],
                    })
                },
            )
            .optional()?;
        let Some(mut u) = u else { return Ok(None) };
        let mut st = c.prepare("SELECT library_id FROM user_library_access WHERE user_id=?1")?;
        u.library_ids = st.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        u.group_ids = crate::groups::groups_of_user(c, id)?;
        u.rules = crate::groups::effective_rules(c, id)?;
        Ok(Some(u))
    })
}

pub fn get_user(db: &Db, id: i64) -> Option<User> {
    load_user(db, id).ok().flatten()
}

pub fn list_users(db: &Db) -> Vec<User> {
    let ids: Vec<i64> = db
        .with(|c| {
            let mut st = c.prepare("SELECT id FROM users ORDER BY username")?;
            let v = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    ids.into_iter().filter_map(|id| get_user(db, id)).collect()
}

pub fn user_count(db: &Db) -> i64 {
    db.with(|c| c.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0)))
        .unwrap_or(0)
}

pub fn create_user(db: &Db, username: &str, password: &str, is_admin: bool) -> Result<i64, String> {
    let username = username.trim();
    if username.is_empty() {
        return Err("Username can't be empty".into());
    }
    if password.len() < 6 {
        return Err("Password must be at least 6 characters".into());
    }
    let hash = hash_password(password);
    db.with(|c| {
        c.execute(
            "INSERT INTO users(username,password_hash,is_admin,created_at) VALUES(?1,?2,?3,?4)",
            params![username, hash, is_admin, now()],
        )?;
        Ok(c.last_insert_rowid())
    })
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            format!("A user called \"{username}\" already exists")
        } else {
            e.to_string()
        }
    })
}

pub fn update_user(db: &Db, u: &User) -> DbResult<()> {
    db.tx(|c| {
        c.execute(
            "UPDATE users SET email=?2,is_admin=?3,all_libraries=?4,age_rating_max=?5,labels_allow=?6,labels_exclude=?7,locale=?8 WHERE id=?1",
            params![u.id, u.email, u.is_admin, u.all_libraries, u.age_rating_max, u.labels_allow, u.labels_exclude, u.locale],
        )?;
        c.execute("DELETE FROM user_library_access WHERE user_id=?1", [u.id])?;
        for l in &u.library_ids {
            c.execute("INSERT OR IGNORE INTO user_library_access(user_id,library_id) VALUES(?1,?2)", [u.id, *l])?;
        }
        Ok(())
    })
}

pub fn set_password(db: &Db, user_id: i64, password: &str) -> Result<(), String> {
    if password.len() < 6 {
        return Err("Password must be at least 6 characters".into());
    }
    let hash = hash_password(password);
    db.with(|c| {
        c.execute(
            "UPDATE users SET password_hash=?2 WHERE id=?1",
            params![user_id, hash],
        )
    })
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_user(db: &Db, user_id: i64) -> Result<(), String> {
    let admins: i64 = db
        .with(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM users WHERE is_admin=1 AND id<>?1",
                [user_id],
                |r| r.get(0),
            )
        })
        .unwrap_or(0);
    let is_admin = get_user(db, user_id).map(|u| u.is_admin).unwrap_or(false);
    if is_admin && admins == 0 {
        return Err("You can't delete the last admin".into());
    }
    db.with(|c| c.execute("DELETE FROM users WHERE id=?1", [user_id]))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn login(db: &Db, username: &str, password: &str) -> Option<User> {
    let row: Option<(i64, Option<String>)> = db
        .with(|c| {
            c.query_row(
                "SELECT id,password_hash FROM users WHERE username=?1",
                [username.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
        })
        .ok()
        .flatten();
    let (id, hash) = row?;
    if verify_password(password, hash.as_deref()?) {
        get_user(db, id)
    } else {
        None
    }
}

/// Creates an API key and returns the plain key. Only its hash is stored.
pub fn create_api_key(db: &Db, user_id: i64, name: &str) -> Result<String, String> {
    let key = format!("cc_{}", random_token(40));
    let prefix: String = key.chars().take(7).collect();
    db.with(|c| {
        c.execute(
            "INSERT INTO api_keys(user_id,name,key_hash,prefix,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![user_id, name, sha256_hex(key.as_bytes()), prefix, now()],
        )
    })
    .map_err(|e| e.to_string())?;
    Ok(key)
}

#[derive(Clone, Debug)]
pub struct ApiKeyInfo {
    pub id: i64,
    pub name: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used: Option<String>,
}

pub fn list_api_keys(db: &Db, user_id: i64) -> Vec<ApiKeyInfo> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT id,name,prefix,created_at,last_used FROM api_keys WHERE user_id=?1 ORDER BY id",
        )?;
        let v = st
            .query_map([user_id], |r| {
                Ok(ApiKeyInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    prefix: r.get(2)?,
                    created_at: r.get(3)?,
                    last_used: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn delete_api_key(db: &Db, id: i64) {
    let _ = db.with(|c| c.execute("DELETE FROM api_keys WHERE id=?1", [id]));
}

pub fn user_for_api_key(db: &Db, key: &str) -> Option<User> {
    let h = sha256_hex(key.trim().as_bytes());
    let uid: Option<i64> = db
        .with(|c| {
            let uid = c
                .query_row(
                    "SELECT user_id FROM api_keys WHERE key_hash=?1",
                    [&h],
                    |r| r.get(0),
                )
                .optional()?;
            if uid.is_some() {
                c.execute(
                    "UPDATE api_keys SET last_used=?2 WHERE key_hash=?1",
                    params![h, now()],
                )?;
            }
            Ok(uid)
        })
        .ok()
        .flatten();
    get_user(db, uid?)
}

/// Starts a session; "remember me" sessions last `remember_days`, others `days`.
pub fn create_session(
    db: &Db,
    user_id: i64,
    remember: bool,
    days: u32,
    remember_days: u32,
) -> String {
    let token = random_token(48);
    let d = if remember { remember_days } else { days }.max(1) as i64;
    let exp = (chrono::Utc::now() + chrono::Duration::days(d)).to_rfc3339();
    let _ = db.with(|c| {
        c.execute(
            "INSERT INTO sessions(token_hash,user_id,created_at,expires_at,remember) VALUES(?1,?2,?3,?4,?5)",
            params![sha256_hex(token.as_bytes()), user_id, now(), exp, remember],
        )
    });
    token
}

pub fn user_for_session(db: &Db, token: &str) -> Option<User> {
    let uid: Option<i64> = db
        .with(|c| {
            c.query_row(
                "SELECT user_id FROM sessions WHERE token_hash=?1 AND expires_at > ?2",
                params![
                    sha256_hex(token.as_bytes()),
                    chrono::Utc::now().to_rfc3339()
                ],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten();
    get_user(db, uid?)
}

pub fn end_session(db: &Db, token: &str) {
    let _ = db.with(|c| {
        c.execute(
            "DELETE FROM sessions WHERE token_hash=?1",
            [sha256_hex(token.as_bytes())],
        )
    });
}

/// Finds or creates the user for a single sign-on identity.
pub fn user_for_oidc(
    db: &Db,
    subject: &str,
    preferred_name: &str,
    email: &str,
    auto_create: bool,
) -> Option<User> {
    let id: Option<i64> = db
        .with(|c| {
            c.query_row(
                "SELECT id FROM users WHERE oidc_subject=?1",
                [subject],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten();
    if let Some(id) = id {
        return get_user(db, id);
    }
    if !auto_create {
        return None;
    }
    let mut name = if preferred_name.is_empty() {
        email.split('@').next().unwrap_or("user").to_string()
    } else {
        preferred_name.to_string()
    };
    let base = name.clone();
    let mut n = 1;
    loop {
        let res = db.with(|c| {
            c.execute(
                "INSERT INTO users(username,password_hash,email,is_admin,oidc_subject,created_at) VALUES(?1,NULL,?2,0,?3,?4)",
                params![name, email, subject, now()],
            )?;
            Ok(c.last_insert_rowid())
        });
        match res {
            Ok(id) => return get_user(db, id),
            Err(_) if n < 50 => {
                n += 1;
                name = format!("{base}{n}");
            }
            Err(_) => return None,
        }
    }
}

/// SQL restrictions that hide content a user may not see.
#[derive(Clone, Debug, Default)]
pub struct Access {
    pub user_id: i64,
    pub is_admin: bool,
    pub library_ids: Option<Vec<i64>>,
    pub age_max: Option<i64>,
    pub labels_allow: Vec<String>,
    pub labels_exclude: Vec<String>,
    /// Hide rules from the user and their groups. Always empty for admins.
    pub hide: Vec<Rule>,
    /// Allow rules from the user and their groups. When any exist, only matching content shows.
    pub allow: Vec<Rule>,
}

impl Access {
    pub fn for_user(u: &User) -> Access {
        // Admins are never limited by hide/allow rules, so nobody can lock themselves out.
        let rules: &[Rule] = if u.is_admin { &[] } else { &u.rules };
        Access {
            user_id: u.id,
            is_admin: u.is_admin,
            library_ids: if u.all_libraries {
                None
            } else {
                Some(u.library_ids.clone())
            },
            age_max: u.age_rating_max,
            labels_allow: split_list(&u.labels_allow)
                .into_iter()
                .map(|l| l.to_lowercase())
                .collect(),
            labels_exclude: split_list(&u.labels_exclude)
                .into_iter()
                .map(|l| l.to_lowercase())
                .collect(),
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
        }
    }

    pub fn has_rules(&self) -> bool {
        !self.hide.is_empty() || !self.allow.is_empty()
    }

    /// The rule-based condition for a book alias `b` in series alias `s`: no hide rule matches it,
    /// and (when there are allow rules) at least one allow rule does.
    pub fn book_rules_sql(&self, b: &str, s: &str) -> String {
        let mut parts: Vec<String> = self
            .hide
            .iter()
            .map(|r| format!("NOT {}", groups::book_match(r, b, s)))
            .collect();
        if !self.allow.is_empty() {
            let any = self
                .allow
                .iter()
                .map(|r| groups::book_match(r, b, s))
                .collect::<Vec<_>>()
                .join(" OR ");
            parts.push(format!("({any})"));
        }
        if parts.is_empty() {
            "1=1".into()
        } else {
            parts.join(" AND ")
        }
    }

    /// A WHERE fragment over series alias `s`.
    pub fn series_sql(&self) -> String {
        let mut parts = vec!["1=1".to_string()];
        if let Some(ids) = &self.library_ids {
            if ids.is_empty() {
                parts.push("0=1".into());
            } else {
                parts.push(format!(
                    "s.library_id IN ({})",
                    ids.iter()
                        .map(|i| i.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
        }
        if let Some(max) = self.age_max {
            parts.push(format!("(s.age_rating IS NULL OR s.age_rating <= {max})"));
        }
        let norm = "(',' || LOWER(REPLACE(s.labels,', ',',')) || ',')";
        if !self.labels_allow.is_empty() {
            let any = self
                .labels_allow
                .iter()
                .map(|l| format!("{norm} LIKE '%,{},%'", sql_escape(l)))
                .collect::<Vec<_>>()
                .join(" OR ");
            parts.push(format!("({any})"));
        }
        for l in &self.labels_exclude {
            parts.push(format!("{norm} NOT LIKE '%,{},%'", sql_escape(l)));
        }
        // Hide rules on whole series.
        for r in &self.hide {
            if let Some(m) = groups::series_match(r, "s") {
                parts.push(format!("NOT {m}"));
            }
        }
        // A series shows only while at least one of its books does. A series with no books yet
        // (a wanted or monitored one) shows when an allow rule names it, or when there are none.
        let book_level_hide = self.hide.iter().any(|r| r.field.checks_books());
        if !self.allow.is_empty() || book_level_hide {
            let empty_ok = if self.allow.is_empty() {
                "1".to_string()
            } else {
                let any: Vec<String> = self
                    .allow
                    .iter()
                    .filter_map(|r| groups::series_match(r, "s"))
                    .collect();
                if any.is_empty() {
                    "0".into()
                } else {
                    format!("({})", any.join(" OR "))
                }
            };
            parts.push(format!(
                "(EXISTS (SELECT 1 FROM books ab WHERE ab.series_id = s.id AND ab.deleted_at IS NULL AND {}) OR (s.book_count = 0 AND {empty_ok}))",
                self.book_rules_sql("ab", "s")
            ));
        }
        parts.join(" AND ")
    }

    /// A WHERE fragment for a book alias `b` joined to series alias `s`.
    pub fn book_sql(&self) -> String {
        let mut s = self.series_sql();
        s.push_str(" AND b.deleted_at IS NULL AND b.missing = 0");
        if let Some(max) = self.age_max {
            s.push_str(&format!(
                " AND (b.age_rating IS NULL OR b.age_rating <= {max})"
            ));
        }
        if self.has_rules() {
            s.push_str(" AND ");
            s.push_str(&self.book_rules_sql("b", "s"));
        }
        s
    }

    pub fn can_see_library(&self, id: i64) -> bool {
        let hidden = self
            .hide
            .iter()
            .any(|r| r.field == RuleField::Library && r.value.parse::<i64>().ok() == Some(id));
        !hidden
            && self
                .library_ids
                .as_ref()
                .map(|v| v.contains(&id))
                .unwrap_or(true)
    }

    /// A WHERE fragment over collection alias `col`: the collection holds at least one series the user can see.
    pub fn collection_sql(&self) -> String {
        if self.is_admin {
            return "1=1".into();
        }
        let hidden: Vec<String> = self
            .hide
            .iter()
            .filter(|r| r.field == RuleField::Collection)
            .map(|r| r.value.parse::<i64>().unwrap_or(-1).to_string())
            .collect();
        let mut s = format!("EXISTS (SELECT 1 FROM collection_series cs JOIN series s ON s.id = cs.series_id WHERE cs.collection_id = col.id AND {})", self.series_sql());
        if !hidden.is_empty() {
            s.push_str(&format!(" AND col.id NOT IN ({})", hidden.join(",")));
        }
        s
    }

    /// A WHERE fragment over read list alias `rl`: the list holds at least one book the user can see.
    pub fn readlist_sql(&self) -> String {
        if self.is_admin {
            return "1=1".into();
        }
        format!("EXISTS (SELECT 1 FROM readlist_books rb JOIN books b ON b.id = rb.book_id JOIN series s ON s.id = b.series_id WHERE rb.readlist_id = rl.id AND {})", self.book_sql())
    }
}

fn sql_escape(s: &str) -> String {
    s.replace('\'', "''").replace('%', "").replace('_', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_and_keys() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let id = create_user(&db, "admin", "secret123", true).unwrap();
        assert!(create_user(&db, "ADMIN", "secret123", false).is_err());
        assert!(login(&db, "admin", "secret123").is_some());
        assert!(login(&db, "admin", "wrong").is_none());
        let key = create_api_key(&db, id, "test").unwrap();
        assert_eq!(user_for_api_key(&db, &key).unwrap().id, id);
        assert!(user_for_api_key(&db, "cc_nope").is_none());
        let tok = create_session(&db, id, true, 1, 30);
        assert_eq!(user_for_session(&db, &tok).unwrap().username, "admin");
        end_session(&db, &tok);
        assert!(user_for_session(&db, &tok).is_none());
        assert!(delete_user(&db, id).is_err(), "last admin is protected");
    }

    #[test]
    fn hashes_from_older_versions_still_verify() {
        // Made by argon2 0.5 (the version before this update), so existing
        // users' stored passwords keep working.
        let old = "$argon2id$v=19$m=19456,t=2,p=1$BwcHBwcHBwcHBwcHBwcHBw$H8LdKlfKYVbp7XSJtZbag3DBMlaOdfSCwXV4oOvnYZY";
        assert!(verify_password("old-password-0.5", old));
        assert!(!verify_password("wrong", old));
        let a = hash_password("same");
        let b = hash_password("same");
        assert_ne!(a, b, "each hash gets its own salt");
        assert!(a.starts_with("$argon2id$v=19$"));
        assert!(verify_password("same", &a) && verify_password("same", &b));
    }

    #[test]
    fn access_sql() {
        let a = Access {
            library_ids: Some(vec![1, 2]),
            age_max: Some(13),
            labels_exclude: vec!["adult".into()],
            ..Default::default()
        };
        let s = a.series_sql();
        assert!(s.contains("s.library_id IN (1,2)"));
        assert!(s.contains("s.age_rating <= 13"));
        assert!(s.contains("NOT LIKE '%,adult,%'"));
        let allow = Access {
            labels_allow: vec!["kids".into()],
            ..Default::default()
        };
        assert!(allow.series_sql().contains("LIKE '%,kids,%'"));
    }
}
