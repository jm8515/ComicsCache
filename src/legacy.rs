//! Compatibility with installs made before the program was renamed from ComicCollect to ComicsCache.
//!
//! The old names are only read, never written: environment variables fall back to their `COMICCOLLECT_*`
//! spelling, and a data folder that still holds `comiccollect.db` and `comiccollect*.log` is renamed in place
//! on start-up, before the database opens. Old trash folders inside libraries are still skipped by the
//! scanner ([`is_trash_folder`]); the trash table stores full paths, so items in them can still be restored.

use std::ffi::OsString;
use std::path::Path;

/// The program's name before the rename, in the forms it was written.
const OLD: &str = "comiccollect";
const OLD_ENV_PREFIX: &str = "COMICCOLLECT_";
const ENV_PREFIX: &str = "COMICSCACHE_";

/// The database file name in the data folder.
pub const DB_FILE: &str = "comicscache.db";
/// The trash folder made inside each library.
pub const TRASH_DIR: &str = ".comicscache-trash";
const OLD_TRASH_DIR: &str = ".comiccollect-trash";

/// Reads `COMICSCACHE_<name>`, or the old `COMICCOLLECT_<name>` when only that one is set.
pub fn env_var(name: &str) -> Option<String> {
    env_var_os(name).and_then(|v| v.into_string().ok())
}

/// Like [`env_var`], for paths.
pub fn env_var_os(name: &str) -> Option<OsString> {
    pick(
        std::env::var_os(format!("{ENV_PREFIX}{name}")),
        std::env::var_os(format!("{OLD_ENV_PREFIX}{name}")),
    )
}

fn pick(new: Option<OsString>, old: Option<OsString>) -> Option<OsString> {
    new.filter(|v| !v.is_empty()).or(old)
}

/// True for the trash folder ComicsCache makes inside a library, under its current or old name.
pub fn is_trash_folder(name: &str) -> bool {
    name == TRASH_DIR || name == OLD_TRASH_DIR
}

/// Renames the old database (with its `-wal` and `-shm` files) and log files in a data folder to the new
/// names. Does nothing when the new database already exists, so an old file is never put over a new one.
/// Returns a message for the log when something was renamed.
pub fn migrate_data_dir(dir: &Path) -> Option<String> {
    let old_db = dir.join(format!("{OLD}.db"));
    if !old_db.exists() || dir.join(DB_FILE).exists() {
        return None;
    }
    for suffix in ["-wal", "-shm"] {
        let old = dir.join(format!("{OLD}.db{suffix}"));
        if old.exists() {
            let _ = std::fs::rename(&old, dir.join(format!("{DB_FILE}{suffix}")));
        }
    }
    if let Err(e) = std::fs::rename(&old_db, dir.join(DB_FILE)) {
        return Some(format!(
            "Couldn't rename {} to {DB_FILE}: {e}",
            old_db.display()
        ));
    }
    let logs = dir.join("logs");
    for i in ["", ".1", ".2", ".3", ".4", ".5"] {
        let old = logs.join(format!("{OLD}{i}.log"));
        let new = logs.join(format!("comicscache{i}.log"));
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
    Some(format!("Renamed the database from {OLD}.db to {DB_FILE} (the program used to be called ComicCollect)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_env_name_wins_and_old_one_is_the_fallback() {
        let s = |v: &str| Some(OsString::from(v));
        assert_eq!(pick(s("new"), s("old")), s("new"));
        assert_eq!(pick(None, s("old")), s("old"));
        assert_eq!(pick(s(""), s("old")), s("old"));
        assert_eq!(pick(None, None), None);
    }

    #[test]
    fn env_var_reads_the_old_prefix() {
        // A name no other test uses, so the process-wide environment can't clash.
        std::env::set_var("COMICCOLLECT_LEGACY_TEST_ONLY", "/old");
        assert_eq!(env_var("LEGACY_TEST_ONLY").as_deref(), Some("/old"));
        std::env::set_var("COMICSCACHE_LEGACY_TEST_ONLY", "/new");
        assert_eq!(env_var("LEGACY_TEST_ONLY").as_deref(), Some("/new"));
        std::env::remove_var("COMICCOLLECT_LEGACY_TEST_ONLY");
        std::env::remove_var("COMICSCACHE_LEGACY_TEST_ONLY");
    }

    #[test]
    fn both_trash_folder_names_are_recognised() {
        assert!(is_trash_folder(".comicscache-trash"));
        assert!(is_trash_folder(".comiccollect-trash"));
        assert!(!is_trash_folder("Batman"));
    }

    #[test]
    fn old_database_and_logs_are_renamed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("comiccollect.db"), b"db").unwrap();
        std::fs::write(d.join("comiccollect.db-wal"), b"wal").unwrap();
        std::fs::create_dir(d.join("logs")).unwrap();
        std::fs::write(d.join("logs/comiccollect.log"), b"log").unwrap();
        std::fs::write(d.join("logs/comiccollect.1.log"), b"log1").unwrap();
        assert!(migrate_data_dir(d).unwrap().starts_with("Renamed"));
        assert_eq!(std::fs::read(d.join("comicscache.db")).unwrap(), b"db");
        assert_eq!(std::fs::read(d.join("comicscache.db-wal")).unwrap(), b"wal");
        assert!(!d.join("comiccollect.db").exists());
        assert_eq!(
            std::fs::read(d.join("logs/comicscache.1.log")).unwrap(),
            b"log1"
        );
        assert!(migrate_data_dir(d).is_none(), "second start does nothing");
    }

    #[test]
    fn existing_new_database_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("comiccollect.db"), b"old").unwrap();
        std::fs::write(d.join("comicscache.db"), b"new").unwrap();
        assert!(migrate_data_dir(d).is_none());
        assert_eq!(std::fs::read(d.join("comicscache.db")).unwrap(), b"new");
        assert!(d.join("comiccollect.db").exists());
    }

    #[test]
    fn fresh_folder_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        assert!(migrate_data_dir(dir.path()).is_none());
    }
}
