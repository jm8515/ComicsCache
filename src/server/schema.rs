//! Describes every setting so the web app can show the same forms as the desktop window.
//! Labels come from the same English text file, so both read alike. A test checks that every
//! application and library setting appears here.

use crate::i18n::t;
use serde_json::{json, Value};

fn b(key: &str, label: &str, help: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "bool", "help": if help.is_empty() { "" } else { t(help) }})
}
fn txt(key: &str, label: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "text"})
}
fn folder(key: &str, label: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "text", "help": "A folder path on the computer running ComicsCache"})
}
fn secret(key: &str, label: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "secret"})
}
fn num(key: &str, label: &str, min: i64, max: i64, suffix: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "number", "min": min, "max": max, "suffix": suffix})
}
fn list(key: &str, label: &str) -> Value {
    json!({"key": key, "label": t(label), "kind": "list", "help": "Separate entries with commas"})
}

/// The light or the dark themes, as select options of (value, label, the heading they're listed under).
fn theme_options(dark: bool) -> Vec<Value> {
    let group = t(if dark { "set.themes_dark" } else { "set.themes_light" });
    crate::design::themes(dark).map(|(id, name)| json!([id, name, group])).collect()
}

/// Setting groups, one per Settings tab (same order and contents as the desktop window).
pub fn groups(core: &crate::ctx::Core) -> Value {
    let mut libs = vec![json!(["", t("set.first_lib")])];
    libs.extend(crate::repo::libraries(&core.db).into_iter().map(|l| json!([l.id.to_string(), l.name])));
    let langs: Vec<Value> = crate::i18n::available(&core.data_dir).into_iter().map(|l| json!([l, l])).collect();
    let mut all_themes = vec![json!([crate::design::AUTO, t("set.theme_auto")])];
    all_themes.extend(theme_options(false).into_iter().chain(theme_options(true)));
    let hours: Vec<Value> = (0..24).map(|h| json!([h, crate::design::hour_label(h)])).collect();
    json!([
        {"id": "server", "title": t("set.server"), "fields": [
            b("server_enabled", "set.server_on", "set.server_on_help"), txt("server_bind", "set.bind"), num("server_port", "set.port", 1, 65535, ""),
            txt("public_url", "set.public_url"), num("session_days", "set.session_days", 1, 365, "days"), num("remember_me_days", "set.remember_days", 1, 3650, "days"),
            b("oidc_enabled", "set.oidc", "set.oidc_help"), txt("oidc_issuer", "set.oidc_issuer"), txt("oidc_client_id", "set.oidc_client"),
            secret("oidc_client_secret", "set.oidc_secret"), b("oidc_auto_create_users", "set.oidc_create", "set.oidc_create_help")],
         "note": t("set.server_note")},
        {"id": "metadata", "title": t("set.metadata"), "help": "comicvine", "fields": [
            secret("comicvine_api_key", "set.cv_key"), num("comicvine_min_interval_ms", "set.cv_interval", 1000, 10000, "ms"),
            num("metadata_cache_hours", "set.cache_hours", 0, 720, "h"), b("gcd_enabled", "set.gcd", "set.gcd_help"), num("thumbnail_size", "set.thumb_size", 120, 600, "px")],
         "note": t("set.cv_note")},
        {"id": "downloader", "title": t("set.downloader"), "help": "downloading", "fields": [
            b("downloader_enabled", "set.dl_on", "set.dl_on_help"),
            {"key": "destination_library_id", "label": t("set.dest_lib"), "kind": "select", "nullable": true, "numeric": true, "options": libs},
            num("search_interval_minutes", "set.search_every", 60, 10080, "min"), b("rss_enabled", "set.rss", "set.rss_help"),
            num("rss_interval_minutes", "set.rss_every", 10, 1440, "min"), num("download_poll_seconds", "set.poll", 15, 3600, "s"),
            num("watchlist_refresh_hours", "set.watch_refresh", 1, 168, "h"), b("auto_want_new_issues", "set.auto_want", "set.auto_want_help"),
            b("retry_failed_downloads", "set.retry", "set.retry_help"), num("min_release_size_mb", "set.min_size", 0, 10000, "MB"),
            num("max_release_size_mb", "set.max_size", 0, 100000, "MB"), b("prefer_torrent", "set.prefer_torrent", "set.prefer_torrent_help"),
            json!({"key": "ddl_host_order", "label": t("set.ddl_hosts"), "kind": "text", "help": t("set.ddl_hosts_help")}),
            b("torrent_enabled", "set.torrent_on", "set.torrent_on_help"), b("torrent_builtin_first", "set.torrent_first", "set.torrent_first_help"),
            json!({"key": "torrent_download_dir", "label": t("set.torrent_dir"), "kind": "text", "help": t("set.torrent_dir_help")}),
            num("torrent_port", "set.torrent_port", 1024, 65535, ""), b("torrent_upnp", "set.torrent_upnp", "set.torrent_upnp_help"),
            num("torrent_seed_percent", "set.torrent_seed", 0, 1000, "%"), num("torrent_max_down_kbps", "set.torrent_down", 0, 1000000, "KB/s"),
            num("torrent_max_up_kbps", "set.torrent_up", 0, 1000000, "KB/s"),
            b("watch_folder_enabled", "set.watch_folder_on", "set.watch_folder_help"), folder("watch_folder", "set.watch_folder"),
            num("watch_folder_interval_seconds", "set.watch_every", 30, 86400, "s")]},
        {"id": "prowlarr", "title": "Prowlarr", "help": "prowlarr", "fields": [txt("prowlarr_url", "set.url"), secret("prowlarr_api_key", "set.api_key")]},
        {"id": "postprocessing", "title": t("set.pp"), "help": "watch-folder", "fields": [
            b("pp_rename_files", "set.rename_files", ""), txt("file_format", "set.file_format"), b("pp_rename_folders", "set.rename_folders", ""),
            txt("folder_format", "set.folder_format"), txt("tpb_folder_format", "set.tpb_format"), num("issue_zero_pad", "set.zero_pad", 0, 5, ""),
            b("pp_meta_tag", "set.pp_tag", "set.pp_tag_help"), b("pp_convert_cbr", "set.pp_convert", ""), b("pp_write_series_json", "set.pp_json", ""),
            b("annuals_in_series_folder", "set.annuals", "set.annuals_help"),
            {"key": "duplicate_rule", "label": t("set.dupes"), "kind": "select", "options": [["PreferCbz", "Prefer CBZ, then larger"], ["PreferLarger", "Prefer larger file"], ["KeepExisting", "Always keep what I have"], ["KeepNew", "Always take the new copy"]]},
            folder("arc_folder_root", "set.arc_root"), txt("arc_folder_format", "set.arc_format")],
         "note": t("set.tokens")},
        {"id": "safety", "title": t("set.safety"), "fields": [
            b("allow_file_changes", "set.allow_changes", "set.allow_changes_help"), b("use_trash", "set.use_trash", "set.use_trash_help")]},
        {"id": "interface", "title": t("set.interface"), "fields": [
            {"key": "language", "label": t("set.language"), "kind": "select", "options": langs},
            {"key": "ui_theme", "label": t("set.theme_desktop"), "kind": "select", "options": all_themes, "help": t("set.theme_help")},
            {"key": "ui_theme_day", "label": t("set.theme_day"), "kind": "select", "options": theme_options(false)},
            {"key": "ui_theme_night", "label": t("set.theme_night"), "kind": "select", "options": theme_options(true)},
            {"key": "ui_day_starts", "label": t("set.day_starts"), "kind": "select", "numeric": true, "options": hours},
            {"key": "ui_night_starts", "label": t("set.night_starts"), "kind": "select", "numeric": true, "options": hours},
            b("update_check", "set.update_check", ""), txt("update_url", "set.update_url"),
            b("start_at_login", "set.start_at_login", "set.start_at_login_help"), b("start_in_tray", "set.start_in_tray", "set.start_in_tray_help"),
            b("close_to_tray", "set.close_to_tray", "set.close_to_tray_help"),
            b("system_title_bar", "set.system_title_bar", "set.system_title_bar_help")]},
        {"id": "maintenance", "title": t("nav.maintenance"), "fields": [
            b("maintenance_mode", "maint.mode", "maint.mode_help"), b("page_hash_on_scan", "set.page_hash", "set.page_hash_help")]}
    ])
}

pub fn library_fields() -> Value {
    json!([
        b("scan_on_startup", "set.scan_startup", ""), num("scan_interval_minutes", "set.scan_every", 0, 10080, "min (0 = off)"),
        list("exclude_patterns", "set.exclude"), list("file_types", "set.file_types"), txt("oneshots_folder", "set.oneshots"),
        b("force_directory_mtime", "set.force_mtime", "set.force_mtime_help"), b("import_comicinfo", "set.import_ci", ""),
        b("import_epub_metadata", "set.import_epub", ""), b("import_local_artwork", "set.import_art", "set.import_art_help"), b("save_covers", "set.save_covers", "set.save_covers_help"),
        b("import_series_json", "set.import_json", ""), b("write_series_json", "set.write_json", "set.needs_changes"),
        b("read_isbn_barcodes", "set.isbn", "set.isbn_help"), b("hash_files", "set.hash", ""),
        b("empty_trash_after_scan", "set.empty_trash", "set.empty_trash_help"), b("convert_cbr_to_cbz", "set.auto_convert", "set.needs_changes"),
        b("fix_wrong_extensions", "set.fix_ext", "set.needs_changes")
    ])
}

/// Which client fields apply to each kind (mirrors the desktop form).
pub fn client_kinds() -> Value {
    Value::Array(
        crate::downloader::clients::KINDS
            .iter()
            .map(|(k, label, proto)| {
                let has = |list: &[&str]| list.contains(k);
                json!({
                    "kind": k, "label": label, "protocol": proto,
                    "url": !crate::downloader::clients::is_folder_kind(k),
                    "username": has(&["nzbget", "qbittorrent", "transmission", "rtorrent"]),
                    "password": has(&["nzbget", "qbittorrent", "transmission", "deluge", "rtorrent"]),
                    "api_key": has(&["sabnzbd", "qbittorrent", "transmission", "deluge", "rtorrent"]),
                    "category": has(&["sabnzbd", "nzbget", "qbittorrent"]),
                    "directory_label": match *k { "blackhole" => t("set.blackhole"), "jdownloader_folder" => t("set.jd_folderwatch"), _ => t("set.save_path") },
                    "key_help": if has(&["qbittorrent", "transmission", "deluge", "rtorrent"]) { t("set.client_key_help") } else { "" },
                    "note": if has(&["jdownloader", "jdownloader_folder"]) { t("set.jd_help") } else { "" },
                })
            })
            .collect(),
    )
}

pub fn schema(core: &crate::ctx::Core) -> Value {
    json!({
        "groups": groups(core),
        "library_fields": library_fields(),
        "client_kinds": client_kinds(),
        "indexer_kinds": crate::downloader::indexers::KINDS.iter().map(|(k, l)| json!([k, l])).collect::<Vec<_>>(),
        "notification_kinds": crate::notify::KINDS.iter().map(|(k, l, fields)| json!({"kind": k, "label": l, "fields": fields.iter().map(|(fk, fl, s)| json!({"key": fk, "label": fl, "secret": s})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "client_help_note": t("set.client_help"),
        "indexer_help_note": t("set.indexer_help"),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    fn keys(v: &serde_json::Value) -> BTreeSet<String> {
        v.as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap().to_string()).collect()
    }

    /// Every desktop setting must be editable in the web app.
    #[test]
    fn web_forms_cover_every_setting() {
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let mut in_web = BTreeSet::new();
        for g in super::groups(&core).as_array().unwrap() {
            in_web.extend(keys(&g["fields"]));
        }
        let all: BTreeSet<String> = serde_json::to_value(crate::settings::AppSettings::default()).unwrap().as_object().unwrap().keys().cloned().collect();
        assert_eq!(all.difference(&in_web).collect::<Vec<_>>(), Vec::<&String>::new(), "app settings missing from the web forms");
        let lib: BTreeSet<String> = serde_json::to_value(crate::models::LibrarySettings::default()).unwrap().as_object().unwrap().keys().cloned().collect();
        assert_eq!(lib, keys(&super::library_fields()), "library settings missing from the web forms");
    }

    /// The web form reads every option as [value, label]. Plain strings showed as blank choices, and saving the
    /// Interface tab then put the desktop back on Light.
    #[test]
    fn select_options_are_value_and_label() {
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let saved = serde_json::to_value(core.settings()).unwrap();
        for g in super::groups(&core).as_array().unwrap() {
            for f in g["fields"].as_array().unwrap().iter().filter(|f| f["kind"] == "select") {
                let options = f["options"].as_array().unwrap();
                assert!(options.iter().all(|o| o.as_array().is_some_and(|o| o.len() >= 2 && o[1].is_string())), "{}: {options:?}", f["key"]);
                let v = &saved[f["key"].as_str().unwrap()];
                assert!(v.is_null() || options.iter().any(|o| o[0] == *v), "{}: {v} isn't one of its choices", f["key"]);
            }
        }
    }
}
