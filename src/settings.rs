//! Application-wide settings, stored as JSON in the `settings` table. Secret fields are kept encrypted.

use crate::db::Db;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicateRule {
    /// Keep whichever copy is a CBZ; fall back to the larger file.
    PreferCbz,
    PreferLarger,
    KeepExisting,
    KeepNew,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // Network server
    pub server_enabled: bool,
    pub server_bind: String,
    pub server_port: u16,
    pub public_url: String,
    pub session_days: u32,
    pub remember_me_days: u32,

    // Single sign-on (OpenID Connect)
    pub oidc_enabled: bool,
    pub oidc_issuer: String,
    pub oidc_client_id: String,
    pub oidc_client_secret: String,
    pub oidc_auto_create_users: bool,

    // Metadata sources
    pub comicvine_api_key: String,
    pub comicvine_min_interval_ms: u64,
    pub metadata_cache_hours: u32,
    pub gcd_enabled: bool,

    // Safety
    /// Master switch: without it nothing in a user's library folders is renamed, tagged, converted or deleted.
    pub allow_file_changes: bool,
    pub use_trash: bool,

    // Downloader
    pub downloader_enabled: bool,
    pub search_interval_minutes: u32,
    pub rss_enabled: bool,
    pub rss_interval_minutes: u32,
    pub download_poll_seconds: u32,
    pub watchlist_refresh_hours: u32,
    pub watch_folder: String,
    pub watch_folder_enabled: bool,
    pub watch_folder_interval_seconds: u32,
    pub destination_library_id: Option<i64>,
    pub auto_want_new_issues: bool,
    pub retry_failed_downloads: bool,
    pub min_release_size_mb: u32,
    pub max_release_size_mb: u32,
    pub prefer_torrent: bool,
    /// The built-in torrent client (rqbit's engine) is on.
    pub torrent_enabled: bool,
    /// Send torrents to the built-in client even when another torrent client is set up.
    pub torrent_builtin_first: bool,
    /// Where the built-in client downloads to; empty means `torrents` in the data folder.
    pub torrent_download_dir: String,
    /// The port other peers connect to.
    pub torrent_port: u16,
    /// Ask the router to open the port (UPnP).
    pub torrent_upnp: bool,
    /// Keep seeding a finished torrent until it has uploaded this share of its size (100 = as much as
    /// it downloaded); 0 seeds until removed.
    pub torrent_seed_percent: u32,
    /// Speed limits in KB/s; 0 is no limit.
    pub torrent_max_down_kbps: u32,
    pub torrent_max_up_kbps: u32,
    /// Direct-download file hosts, most preferred first ("pixeldrain, mediafire, direct").
    pub ddl_host_order: String,
    pub prowlarr_url: String,
    pub prowlarr_api_key: String,

    // Post-processing
    pub pp_rename_files: bool,
    pub pp_rename_folders: bool,
    pub folder_format: String,
    pub file_format: String,
    pub issue_zero_pad: u8,
    pub pp_meta_tag: bool,
    pub pp_convert_cbr: bool,
    pub pp_write_series_json: bool,
    pub duplicate_rule: DuplicateRule,
    pub tpb_folder_format: String,
    pub annuals_in_series_folder: bool,

    // Story arcs
    pub arc_folder_root: String,
    pub arc_folder_format: String,

    // Interface and maintenance
    pub language: String,
    /// The desktop window's theme: a ComiDex theme id picked by hand (`light`, `dark`, `steel`, ...), which stays,
    /// or `auto` for `ui_theme_day` in daylight and `ui_theme_night` in the evening and overnight.
    pub ui_theme: String,
    pub ui_theme_day: String,
    pub ui_theme_night: String,
    /// The hours (0 to 23, this computer's clock) when `auto` changes to the day and the night theme.
    pub ui_day_starts: u8,
    pub ui_night_starts: u8,
    pub update_check: bool,
    pub update_url: String,
    /// Open ComicsCache when you sign in to the computer (Windows registry Run entry, Linux autostart file).
    pub start_at_login: bool,
    /// When started at sign-in, stay in the notification area instead of opening the window (Windows).
    pub start_in_tray: bool,
    /// Closing the window hides it to the notification area; the server and downloads keep running (Windows).
    pub close_to_tray: bool,
    /// Use the system's own title bar instead of ComicsCache's window buttons in the top bar (read at start).
    pub system_title_bar: bool,
    pub maintenance_mode: bool,
    pub thumbnail_size: u32,
    pub page_hash_on_scan: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            server_enabled: true,
            server_bind: "0.0.0.0".into(),
            server_port: 8585,
            public_url: String::new(),
            session_days: 1,
            remember_me_days: 30,
            oidc_enabled: false,
            oidc_issuer: String::new(),
            oidc_client_id: String::new(),
            oidc_client_secret: String::new(),
            oidc_auto_create_users: true,
            comicvine_api_key: String::new(),
            comicvine_min_interval_ms: 1100,
            metadata_cache_hours: 24,
            gcd_enabled: true,
            allow_file_changes: false,
            use_trash: true,
            downloader_enabled: true,
            search_interval_minutes: 360,
            rss_enabled: true,
            rss_interval_minutes: 20,
            download_poll_seconds: 60,
            watchlist_refresh_hours: 24,
            watch_folder: String::new(),
            watch_folder_enabled: false,
            watch_folder_interval_seconds: 120,
            destination_library_id: None,
            auto_want_new_issues: true,
            retry_failed_downloads: true,
            min_release_size_mb: 0,
            max_release_size_mb: 0,
            prefer_torrent: false,
            torrent_enabled: true,
            torrent_builtin_first: false,
            torrent_download_dir: String::new(),
            torrent_port: 4240,
            torrent_upnp: false,
            torrent_seed_percent: 100,
            torrent_max_down_kbps: 0,
            torrent_max_up_kbps: 0,
            ddl_host_order: crate::downloader::ddl::DEFAULT_ORDER.into(),
            prowlarr_url: String::new(),
            prowlarr_api_key: String::new(),
            pp_rename_files: true,
            pp_rename_folders: true,
            folder_format: "$Series ($Year)".into(),
            file_format: "$Series $Issue ($Year)".into(),
            issue_zero_pad: 3,
            pp_meta_tag: true,
            pp_convert_cbr: true,
            pp_write_series_json: true,
            duplicate_rule: DuplicateRule::PreferCbz,
            tpb_folder_format: "$Series ($Year) [$Type]".into(),
            annuals_in_series_folder: true,
            arc_folder_root: String::new(),
            arc_folder_format: "$Arc ($Year)".into(),
            ui_theme: crate::design::AUTO.into(),
            ui_theme_day: "light".into(),
            ui_theme_night: "dark".into(),
            ui_day_starts: 7,
            ui_night_starts: 19,
            language: "en".into(),
            update_check: true,
            update_url: UPDATE_URL.into(),
            start_at_login: false,
            start_in_tray: true,
            close_to_tray: false,
            system_title_bar: false,
            maintenance_mode: false,
            thumbnail_size: 300,
            page_hash_on_scan: false,
        }
    }
}

/// Where the update check looks for the newest release.
pub const UPDATE_URL: &str = "https://api.github.com/repos/jm8515/ComicsCache/releases/latest";
/// Addresses older versions saved as their default: one that never existed, and the repository's
/// name before it was renamed. They are swapped for UPDATE_URL when settings load; an address
/// someone typed themselves is left alone.
const OLD_UPDATE_URLS: [&str; 2] = [
    "https://api.github.com/repos/comicscache/comicscache/releases/latest",
    "https://api.github.com/repos/jm8515/ComicCollect/releases/latest",
];

const SECRET_FIELDS: [&str; 3] = ["comicvine_api_key", "oidc_client_secret", "prowlarr_api_key"];

impl AppSettings {
    pub fn load(db: &Db) -> AppSettings {
        let Some(raw) = db.setting("app") else { return AppSettings::default() };
        let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
        for f in SECRET_FIELDS {
            if let Some(s) = v.get(f).and_then(|x| x.as_str()) {
                let plain = crate::secrets::decrypt(s);
                v[f] = serde_json::Value::String(plain);
            }
        }
        let mut s: AppSettings = serde_json::from_value(v).unwrap_or_default();
        if OLD_UPDATE_URLS.contains(&s.update_url.as_str()) {
            s.update_url = UPDATE_URL.into();
        }
        // A theme that was renamed or replaced (Carnival became Hardboiled) opens its successor.
        s.ui_theme = crate::design::theme_choice(&s.ui_theme).to_string();
        s.ui_theme_day = crate::design::theme_id(&s.ui_theme_day).to_string();
        s.ui_theme_night = crate::design::theme_id(&s.ui_theme_night).to_string();
        s
    }

    /// The theme to show at `hour` (0 to 23): the one picked by hand, or the day or night theme on automatic.
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))]
    pub fn theme_at(&self, hour: u32) -> &'static str {
        if self.ui_theme != crate::design::AUTO {
            return crate::design::theme_id(&self.ui_theme);
        }
        let day = crate::design::is_daytime(hour, self.ui_day_starts, self.ui_night_starts);
        crate::design::theme_id(if day { &self.ui_theme_day } else { &self.ui_theme_night })
    }

    pub fn save(&self, db: &Db) -> Result<(), String> {
        let mut v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        for f in SECRET_FIELDS {
            if let Some(s) = v.get(f).and_then(|x| x.as_str()) {
                let enc = crate::secrets::encrypt(s);
                v[f] = serde_json::Value::String(enc);
            }
        }
        db.set_setting("app", &v.to_string()).map_err(|e| e.to_string())
    }

    /// A copy safe to show or export: all secrets replaced with a marker.
    pub fn sanitized(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        for f in SECRET_FIELDS {
            if v.get(f).and_then(|x| x.as_str()).map(|s| !s.is_empty()).unwrap_or(false) {
                v[f] = serde_json::Value::String("[set]".into());
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_update_address_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        assert_eq!(AppSettings::default().update_url, UPDATE_URL);
        let mut s = AppSettings::default();
        for old in OLD_UPDATE_URLS {
            s.update_url = old.into();
            s.save(&db).unwrap();
            assert_eq!(AppSettings::load(&db).update_url, UPDATE_URL, "the old default {old} moves to the new one");
        }
        s.update_url = "https://example.com/my-feed".into();
        s.save(&db).unwrap();
        assert_eq!(AppSettings::load(&db).update_url, "https://example.com/my-feed", "a typed address stays");
        s.update_url = String::new();
        s.save(&db).unwrap();
        assert_eq!(AppSettings::load(&db).update_url, "", "an empty field keeps checks off");
    }

    #[test]
    fn startup_settings_default_and_load_from_older_saves() {
        let d = AppSettings::default();
        assert!(!d.start_at_login && d.start_in_tray && !d.close_to_tray);
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        // Settings saved before these fields existed still load, with the defaults filled in.
        db.set_setting("app", r#"{"server_port": 9000}"#).unwrap();
        let s = AppSettings::load(&db);
        assert_eq!(s.server_port, 9000);
        assert!(!s.start_at_login && s.start_in_tray && !s.close_to_tray);
        let mut s = s;
        s.start_at_login = true;
        s.close_to_tray = true;
        s.save(&db).unwrap();
        let back = AppSettings::load(&db);
        assert!(back.start_at_login && back.close_to_tray);
    }

    #[test]
    fn a_saved_carnival_theme_moves_to_hardboiled() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        db.set_setting("app", r#"{"ui_theme": "carnival"}"#).unwrap();
        assert_eq!(AppSettings::load(&db).ui_theme, "hardboiled");
        db.set_setting("app", r#"{"ui_theme": "snikt"}"#).unwrap();
        assert_eq!(AppSettings::load(&db).ui_theme, "snikt", "a current theme stays");
    }

    #[test]
    fn automatic_follows_the_clock_until_a_theme_is_picked() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        // Nobody has picked a theme: light by day, Noir in the evening and overnight.
        let mut s = AppSettings::load(&db);
        assert_eq!(s.ui_theme, "auto");
        assert_eq!([0, 6, 7, 12, 18, 19, 23].map(|h| s.theme_at(h)), ["dark", "dark", "light", "light", "light", "dark", "dark"]);
        // The two themes and the hours are the person's to set.
        (s.ui_theme_day, s.ui_theme_night, s.ui_day_starts, s.ui_night_starts) = ("steel".into(), "knight".into(), 6, 21);
        assert_eq!([5, 6, 20, 21].map(|h| s.theme_at(h)), ["knight", "steel", "steel", "knight"]);
        // A theme picked by hand stays, at every hour and after a restart, until automatic is chosen again.
        s.ui_theme = "bolt".into();
        s.save(&db).unwrap();
        let mut s = AppSettings::load(&db);
        assert!((0..24).all(|h| s.theme_at(h) == "bolt"));
        s.ui_theme = "auto".into();
        s.save(&db).unwrap();
        let s = AppSettings::load(&db);
        assert_eq!((s.theme_at(12), s.theme_at(22)), ("steel", "knight"));
    }

    #[test]
    fn a_theme_saved_by_an_older_version_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        for id in ["light", "sovereign"] {
            db.set_setting("app", &format!(r#"{{"ui_theme": "{id}"}}"#)).unwrap();
            let s = AppSettings::load(&db);
            assert!((0..24).all(|h| s.theme_at(h) == id), "{id}");
        }
    }

    #[test]
    fn secrets_are_encrypted_at_rest() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let mut s = AppSettings::default();
        s.comicvine_api_key = "cv-secret-123".into();
        s.server_port = 9999;
        s.save(&db).unwrap();
        let raw = db.setting("app").unwrap();
        assert!(!raw.contains("cv-secret-123"));
        let back = AppSettings::load(&db);
        assert_eq!(back.comicvine_api_key, "cv-secret-123");
        assert_eq!(back.server_port, 9999);
        assert_eq!(back.sanitized()["comicvine_api_key"], "[set]");
    }
}
