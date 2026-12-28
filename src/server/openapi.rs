//! The OpenAPI 3 document for `/api/v2` and a plain HTML reference page at `/api/docs`.

use super::Reply;
use serde_json::{json, Map, Value};

/// (method, path, tag, summary, admin only)
pub const ROUTES: &[(&str, &str, &str, &str, bool)] = &[
    ("POST", "/api/v2/login", "Auth", "Sign in with username and password; body {username, password, remember}. Returns a session token and sets a cookie.", false),
    ("POST", "/api/v2/logout", "Auth", "End the current session.", false),
    ("GET", "/api/v2/me", "Auth", "The signed-in user.", false),
    ("GET", "/api/v2/me/api-keys", "Auth", "List your API keys.", false),
    ("POST", "/api/v2/me/api-keys", "Auth", "Create an API key; body {name}. The key is shown once.", false),
    ("DELETE", "/api/v2/me/api-keys/{id}", "Auth", "Delete one of your API keys.", false),
    ("GET", "/api/v2/libraries", "Libraries", "Libraries you can see.", false),
    ("POST", "/api/v2/libraries", "Libraries", "Add a library; body {name, root_path, settings?}.", true),
    ("PATCH", "/api/v2/libraries/{id}", "Libraries", "Change a library's name, folder or settings.", true),
    ("DELETE", "/api/v2/libraries/{id}", "Libraries", "Remove a library from ComicsCache (files are not touched).", true),
    ("POST", "/api/v2/libraries/{id}/scan", "Libraries", "Queue a scan.", true),
    ("POST", "/api/v2/libraries/{id}/match", "Libraries", "Match series to ComicVine; ?want_missing=true wants missing issues.", true),
    ("GET", "/api/v2/series", "Series", "List series. Query: q, library_id, publisher, genre, tag, author, language, age_rating_max, read_status (unread|in_progress|read), type, watched, collection_id, sort (name|added|updated|year|books), page, size.", false),
    ("GET", "/api/v2/series/{id}", "Series", "One series.", false),
    ("PATCH", "/api/v2/series/{id}", "Series", "Edit series metadata (any Series field).", true),
    ("GET", "/api/v2/series/{id}/books", "Series", "Books in a series with your progress.", false),
    ("GET", "/api/v2/series/{id}/thumbnail", "Series", "Series cover (JPEG).", false),
    ("GET", "/api/v2/series/{id}/download", "Series", "Download every book of the series as a ZIP.", false),
    ("POST", "/api/v2/series/{id}/read", "Series", "Mark the whole series read.", false),
    ("POST", "/api/v2/series/{id}/unread", "Series", "Mark the whole series unread.", false),
    ("GET", "/api/v2/series/{id}/issues", "Series", "Issues ComicVine lists for a watched series, with status.", false),
    ("POST", "/api/v2/series/{id}/watch", "Watchlist", "Watch the series.", true),
    ("POST", "/api/v2/series/{id}/unwatch", "Watchlist", "Stop watching.", true),
    ("POST", "/api/v2/series/{id}/pause", "Watchlist", "Pause automatic searching.", true),
    ("POST", "/api/v2/series/{id}/resume", "Watchlist", "Resume automatic searching.", true),
    ("POST", "/api/v2/series/{id}/refresh", "Watchlist", "Refresh issues from ComicVine.", true),
    ("POST", "/api/v2/series/{id}/series-json", "Metadata", "Write series.json into the series folder.", true),
    ("GET", "/api/v2/books", "Books", "List books. Query: q, series_id, library_id, readlist_id, read_status, format, sort (number|added|title|release), page, size.", false),
    ("GET", "/api/v2/books/{id}", "Books", "One book with your progress.", false),
    ("PATCH", "/api/v2/books/{id}", "Books", "Edit book metadata.", true),
    ("DELETE", "/api/v2/books/{id}", "Books", "Delete the book file (to the trash); requires ?confirm=true.", true),
    ("GET", "/api/v2/books/{id}/pages", "Reading", "Page list.", false),
    ("GET", "/api/v2/books/{id}/pages/{n}", "Reading", "One page image (0-based). WebP and other formats are converted for clients that don't accept them; ?convert=png|jpeg forces a format.", false),
    ("GET", "/api/v2/books/{id}/thumbnail", "Reading", "Book cover thumbnail.", false),
    ("GET", "/api/v2/books/{id}/file", "Reading", "Download the original file.", false),
    ("GET", "/api/v2/books/{id}/progress", "Reading", "Your progress.", false),
    ("PUT", "/api/v2/books/{id}/progress", "Reading", "Save progress; body {page, completed?, locator?, device?}.", false),
    ("DELETE", "/api/v2/books/{id}/progress", "Reading", "Clear progress (mark unread).", false),
    ("GET", "/api/v2/books/{id}/epub/chapters", "Reading", "Number of chapters in a text EPUB.", false),
    ("GET", "/api/v2/books/{id}/epub/chapters/{n}", "Reading", "A chapter as simple blocks (heading, paragraph, image, rule).", false),
    ("GET", "/api/v2/books/{id}/epub/resource", "Reading", "An image inside an EPUB; ?path=.", false),
    ("GET", "/api/v2/books/{id}/annotations", "Bookmarks", "Your bookmarks and highlights in one book, in reading order. Query: page, for one page or chapter only; highlights are then put where their words are now if the book has changed, and left out if the words are gone.", false),
    ("POST", "/api/v2/books/{id}/annotations", "Bookmarks", "Add a bookmark or highlight; body {kind: bookmark|highlight, page, note?, color? (yellow|blue|pink|green), start_block?, start_char?, end_block?, end_char?}. page is a comic page or a text book's chapter, from 0. In text books a place is a block of the chapter (as /epub/chapters/{n} lists them) and a character in it, counted in Unicode characters.", false),
    ("GET", "/api/v2/annotations", "Bookmarks", "Your bookmarks and highlights in every book, newest first. Query: kind, q (words, note, book or series), page, size.", false),
    ("PATCH", "/api/v2/annotations/{id}", "Bookmarks", "Change a bookmark's or highlight's note or a highlight's colour; body {note?, color?}.", false),
    ("DELETE", "/api/v2/annotations/{id}", "Bookmarks", "Delete a bookmark or highlight.", false),
    ("POST", "/api/v2/books/{id}/tag", "Metadata", "Write ComicInfo.xml into the file (manual post-processing).", true),
    ("POST", "/api/v2/books/{id}/convert", "Maintenance", "Convert a CBR to CBZ.", true),
    ("GET", "/api/v2/search", "Search", "Full-text search over series and books; ?q=.", false),
    ("GET", "/api/v2/shelves", "Search", "Keep Reading, On Deck and Recently Added shelves.", false),
    ("GET", "/api/v2/home", "Home", "Your Home page layout (2 to 12 widgets, each with a kind and size) and the widget catalog.", false),
    ("PUT", "/api/v2/home", "Home", "Save your layout; body {widgets: [{kind, size: small|medium|large|wide, target?}]}.", false),
    ("DELETE", "/api/v2/home", "Home", "Reset your layout to the default four shelves.", false),
    ("GET", "/api/v2/home/widgets/{kind}", "Home", "What one widget shows; ?target= picks one collection or read list.", false),
    ("GET", "/api/v2/home/widgets/{kind}/targets", "Home", "Collections or read lists a widget can be set to show.", false),
    ("GET", "/api/v2/facets", "Search", "Values for filter menus (publishers, genres, tags, languages, authors).", false),
    ("GET", "/api/v2/collections", "Collections", "All collections; cover_series holds up to 4 series whose covers make the mosaic.", false),
    ("POST", "/api/v2/collections", "Collections", "Create a collection; body {name}.", true),
    ("DELETE", "/api/v2/collections/{id}", "Collections", "Delete a collection.", true),
    ("GET", "/api/v2/collections/{id}/series", "Collections", "Series in a collection.", false),
    ("POST", "/api/v2/collections/{id}/series", "Collections", "Add a series; body {series_id}.", true),
    ("DELETE", "/api/v2/collections/{id}/series/{series_id}", "Collections", "Remove a series.", true),
    ("GET", "/api/v2/readlists", "Read lists", "All read lists; cover_books holds up to 4 books whose covers make the mosaic.", false),
    ("POST", "/api/v2/readlists", "Read lists", "Create a read list; body {name, summary?}.", true),
    ("POST", "/api/v2/readlists/import-cbl", "Read lists", "Import a ComicRack .cbl file (send the file as the body); keeps every issue, owned or not. Returns {id, message}.", true),
    ("DELETE", "/api/v2/readlists/{id}", "Read lists", "Delete a read list.", true),
    ("GET", "/api/v2/readlists/{id}/books", "Read lists", "Books in reading order.", false),
    ("GET", "/api/v2/readlists/{id}/entries", "Read lists", "Every issue of an imported .cbl list in order, with owned or missing, any download's status and the address of its cover (null when there is none).", false),
    ("GET", "/api/v2/readlists/{id}/entries/{entry_id}/cover", "Read lists", "ComicVine cover (JPEG) of an issue that isn't in the library.", false),
    ("POST", "/api/v2/readlists/{id}/entries/{entry_id}/search", "Read lists", "Search the indexers for a missing issue; returns results, best first.", true),
    ("POST", "/api/v2/readlists/{id}/entries/{entry_id}/download", "Read lists", "Download one result of the last search; body {index}.", true),
    ("POST", "/api/v2/readlists/{id}/books", "Read lists", "Append a book; body {book_id}.", true),
    ("DELETE", "/api/v2/readlists/{id}/books/{book_id}", "Read lists", "Remove a book.", true),
    ("GET", "/api/v2/readlists/{id}/download", "Read lists", "Download the read list as a ZIP.", false),
    ("GET", "/api/v2/wanted", "Downloader", "Issues with a status (default Wanted); ?status=.", true),
    ("PATCH", "/api/v2/issues/{id}", "Downloader", "Set an issue's status; body {status}.", true),
    ("POST", "/api/v2/issues/{id}/search", "Downloader", "Search indexers for one issue now.", true),
    ("POST", "/api/v2/search-wanted", "Downloader", "Search for every wanted issue.", true),
    ("GET", "/api/v2/history", "Downloader", "Snatch/download/failure history.", true),
    ("GET", "/api/v2/downloads", "Downloader", "Download queue and results.", true),
    ("GET", "/api/v2/indexers", "Downloader", "Indexers.", true),
    ("POST", "/api/v2/indexers", "Downloader", "Add an indexer; body {name, kind (newznab|torznab|rss|ddl), url, api_key, categories}.", true),
    ("DELETE", "/api/v2/indexers/{id}", "Downloader", "Delete an indexer.", true),
    ("POST", "/api/v2/indexers/{id}/test", "Downloader", "Test an indexer.", true),
    ("POST", "/api/v2/indexers/sync-prowlarr", "Downloader", "Copy indexers from Prowlarr.", true),
    ("GET", "/api/v2/clients", "Downloader", "Download clients.", true),
    ("POST", "/api/v2/clients", "Downloader", "Add a client; body {name, kind (sabnzbd|nzbget|qbittorrent|transmission|deluge|rtorrent|blackhole), url, username, password, api_key, category, directory}.", true),
    ("DELETE", "/api/v2/clients/{id}", "Downloader", "Delete a client.", true),
    ("POST", "/api/v2/clients/{id}/test", "Downloader", "Test a client.", true),
    ("GET", "/api/v2/pull-list", "Releases", "A week's releases; ?week=YYYY-MM-DD.", true),
    ("POST", "/api/v2/pull-list/refresh", "Releases", "Fetch a week's releases from ComicVine.", true),
    ("GET", "/api/v2/comicvine/search", "Releases", "Search ComicVine volumes; ?q=.", true),
    ("POST", "/api/v2/watchlist", "Watchlist", "Watch a ComicVine volume; body {comicvine_id, want (all|future|keep), type (ongoing|tpb|gn)}.", true),
    ("GET", "/api/v2/arcs", "Story arcs", "Story arcs.", true),
    ("POST", "/api/v2/arcs", "Story arcs", "Create an arc; body {name, publisher?, comicvine_id?}.", true),
    ("GET", "/api/v2/arcs/{id}", "Story arcs", "An arc's issues in reading order.", true),
    ("POST", "/api/v2/arcs/{id}/refresh", "Story arcs", "Reload an arc from ComicVine.", true),
    ("POST", "/api/v2/postprocess", "Downloader", "Post-process a file or folder; body {path}.", true),
    ("GET", "/api/v2/jobs", "Jobs", "Running, queued and finished background jobs.", false),
    ("POST", "/api/v2/jobs/{id}/cancel", "Jobs", "Cancel a job.", true),
    ("GET", "/api/v2/users", "Users", "All users.", true),
    ("POST", "/api/v2/users", "Users", "Create a user; body {username, password, is_admin}.", true),
    ("PATCH", "/api/v2/users/{id}", "Users", "Change roles, library access, age rating cap, label rules, groups (group_ids) or password.", true),
    ("DELETE", "/api/v2/users/{id}", "Users", "Delete a user.", true),
    ("GET", "/api/v2/settings", "Settings", "Settings (secrets shown as [set]).", true),
    ("GET", "/api/v2/settings/schema", "Settings", "Every setting with its label and type (used by the web app's settings pages).", true),
    ("PATCH", "/api/v2/indexers/{id}", "Downloader", "Change an indexer (the API key changes only when a new one is sent).", true),
    ("PATCH", "/api/v2/clients/{id}", "Downloader", "Change a download client (password/API key change only when sent; \"clear\" removes them).", true),
    ("PATCH", "/api/v2/notifications/{id}", "Notifications", "Change a notification target.", true),
    ("GET", "/api/v2/users/{id}/api-keys", "Users", "A user's API keys.", true),
    ("POST", "/api/v2/users/{id}/api-keys", "Users", "Create an API key for a user; body {name}.", true),
    ("DELETE", "/api/v2/users/{id}/api-keys/{key_id}", "Users", "Delete a user's API key.", true),
    ("POST", "/api/v2/users/{id}/rules", "Access", "Add a hide or allow rule to a user; body {effect: hide|allow, field, value}. Fields are listed by /access/options.", true),
    ("DELETE", "/api/v2/users/{id}/rules/{rule_id}", "Access", "Remove one of a user's own rules.", true),
    ("GET", "/api/v2/users/{id}/visible", "Access", "How many series and books a user can see once their limits and rules apply.", true),
    ("GET", "/api/v2/groups", "Access", "All user groups with their members and rules.", true),
    ("POST", "/api/v2/groups", "Access", "Create a group; body {name, description, member_ids}.", true),
    ("GET", "/api/v2/groups/{id}", "Access", "One group with its members and rules.", true),
    ("PATCH", "/api/v2/groups/{id}", "Access", "Rename a group or replace its members; body {name, description, member_ids}.", true),
    ("DELETE", "/api/v2/groups/{id}", "Access", "Delete a group and its rules.", true),
    ("POST", "/api/v2/groups/{id}/rules", "Access", "Add a hide or allow rule to a group; body {effect, field, value}.", true),
    ("DELETE", "/api/v2/groups/{id}/rules/{rule_id}", "Access", "Remove a group's rule.", true),
    ("GET", "/api/v2/access/options", "Access", "The fields a rule can use (series, book, library, collection, read list, publisher, genre, tag, label, author, language, age rating, type, file format) and the values to pick from.", true),
    ("POST", "/api/v2/libraries/{id}/isbn", "Libraries", "Read ISBN barcodes for books without one.", true),
    ("POST", "/api/v2/maintenance/action/{name}", "Maintenance", "Run a tool: update-check, thumbnails, hash-pages, reindex, convert-cbr or fix-extensions (the last two need ?confirm=true).", true),
    ("PATCH", "/api/v2/settings", "Settings", "Change settings (send only the fields to change).", true),
    ("GET", "/api/v2/notifications", "Notifications", "Notification targets.", true),
    ("POST", "/api/v2/notifications", "Notifications", "Add a target; body {kind, name, config{...}, on_snatch, on_download, on_fail}.", true),
    ("DELETE", "/api/v2/notifications/{id}", "Notifications", "Delete a target.", true),
    ("POST", "/api/v2/notifications/{id}/test", "Notifications", "Send a test notification.", true),
    ("GET", "/api/v2/database", "Maintenance", "Which database is in use (sqlite or postgresql), where it is, and any switch waiting for a restart.", true),
    ("POST", "/api/v2/database/test", "Maintenance", "Try a PostgreSQL server without changing anything; body {host, port, database, user, password, sslmode, certificate}.", true),
    ("POST", "/api/v2/database/postgresql", "Maintenance", "Use a PostgreSQL server from the next start, copying the library into it when it is empty; same body as the test.", true),
    ("POST", "/api/v2/database/sqlite", "Maintenance", "Copy the library back to SQLite at the next start and use that.", true),
    ("POST", "/api/v2/database/cancel", "Maintenance", "Forget a switch that is waiting for a restart.", true),
    ("POST", "/api/v2/maintenance/backup", "Maintenance", "Save a database backup in the data folder.", true),
    ("GET", "/api/v2/maintenance/backup", "Maintenance", "Download a database backup.", true),
    ("GET", "/api/v2/maintenance/export", "Maintenance", "Download a JSON export.", true),
    ("GET", "/api/v2/maintenance/diagnostics", "Maintenance", "Download a diagnostic bundle (sanitized).", true),
    ("GET", "/api/v2/maintenance/system", "Maintenance", "System information.", true),
    ("POST", "/api/v2/maintenance/mode", "Maintenance", "Turn maintenance mode on/off; body {on}.", true),
    ("GET", "/api/v2/maintenance/trash", "Maintenance", "Trash bin.", true),
    ("POST", "/api/v2/maintenance/trash/{id}/restore", "Maintenance", "Restore from the trash.", true),
    ("POST", "/api/v2/maintenance/trash/empty", "Maintenance", "Empty the trash; requires ?confirm=true.", true),
    ("GET", "/api/v2/stats", "Search", "Counts for the home page. Admins get libraries, series, books, pages, bytes, watched and wanted; other users get the series and books they can open.", false),
    ("GET", "/api/v2/books/{id}/adjacent", "Reading", "The previous and next book in the series (null at either end), for moving on from the reader.", false),
    ("GET", "/api/v2/series/{id}/collections", "Collections", "Collections that include this series.", false),
    ("POST", "/api/v2/series/{id}/gcd", "Metadata", "Fill in series details from comics.org (needs comics.org lookups turned on). Returns a job.", true),
    ("POST", "/api/v2/series/{id}/rollup", "Metadata", "Copy book details (publisher, genres, writers...) up to the series.", true),
    ("POST", "/api/v2/series/{id}/tag", "Metadata", "Write ComicInfo.xml into every CBZ/CBR file of the series; requires ?confirm=true and file changes turned on. Returns a job.", true),
    ("POST", "/api/v2/series/{id}/thumbnails", "Series", "Remake the series' thumbnails. Returns a job.", true),
    ("POST", "/api/v2/series/{id}/files", "Series", "Add a file to the series folder: send the file as the body with ?name=<file name> (cbz, cbr, zip, rar, pdf, epub, mobi; 64 MB at most). Renamed by the file-name template unless ?rename=false; an existing file is never replaced.", true),
    ("POST", "/api/v2/readlists/{id}/books/{book_id}/move", "Read lists", "Move a book one place; body {direction: up|down}.", true),
    ("PATCH", "/api/v2/arcs/{id}", "Story arcs", "Change an arc; body {name?, use_arc_folder?, want_missing?}. Turning on want_missing marks the arc's missing issues wanted.", true),
    ("DELETE", "/api/v2/arcs/{id}", "Story arcs", "Delete an arc (books are not touched).", true),
    ("POST", "/api/v2/arcs/{id}/readlist", "Story arcs", "Create a read list in arc order.", true),
    ("POST", "/api/v2/watchlist/refresh", "Watchlist", "Refresh every watched series from ComicVine. Returns a job.", true),
    ("POST", "/api/v2/rss-check", "Downloader", "Check indexer RSS feeds now. Returns a job.", true),
    ("POST", "/api/v2/downloads/poll", "Downloader", "Ask download clients about active downloads now. Returns a job.", true),
    ("POST", "/api/v2/downloads/{id}/fail", "Downloader", "Mark a download failed (it is searched for again if retries are on).", true),
    ("GET", "/api/v2/torrents", "Downloader", "The built-in torrent client: whether it runs, its port and folder, and each torrent with live progress, speeds and peers.", true),
    ("POST", "/api/v2/torrents", "Downloader", "Add a torrent to the built-in client: JSON {\"link\": \"magnet:?xt=…\"} (or a .torrent web address), or a .torrent file as the body with Content-Type application/x-bittorrent and ?name=. Returns the download's id and a job; finished comics are imported into the library.", true),
    ("POST", "/api/v2/torrents/{id}/pause", "Downloader", "Pause a built-in torrent (by download id).", true),
    ("POST", "/api/v2/torrents/{id}/resume", "Downloader", "Resume a paused built-in torrent.", true),
    ("POST", "/api/v2/torrents/{id}/remove", "Downloader", "Remove a built-in torrent; {\"delete_files\": true} also deletes its copy in the torrent folder (never the library's).", true),
    ("GET", "/api/v2/maintenance/logs", "Maintenance", "Recent log lines, newest first; ?limit= (default 200).", true),
    ("GET", "/api/v2/maintenance/missing", "Maintenance", "Books whose files are missing from disk.", true),
    ("POST", "/api/v2/maintenance/import", "Maintenance", "Import a JSON export (send it as the body): reading progress and read lists.", true),
    ("GET", "/api/v2/maintenance/backups", "Maintenance", "Database backups saved in the data folder, newest first.", true),
    ("POST", "/api/v2/maintenance/backups/{name}/restore", "Maintenance", "Restore a saved backup the next time ComicsCache starts; requires ?confirm=true.", true),
    ("POST", "/api/v2/maintenance/duplicates/files", "Maintenance", "Look for identical files. Returns a job; read the result with GET.", true),
    ("GET", "/api/v2/maintenance/duplicates/files", "Maintenance", "The last duplicate-file search: {finished_at, groups: [{hash, size, book_ids, paths}]}.", true),
    ("GET", "/api/v2/maintenance/duplicates/pages", "Maintenance", "Pages found in several books (after Hash pages); ?min_books= (default 3).", true),
    ("POST", "/api/v2/maintenance/duplicates/pages/{hash}/remove", "Maintenance", "Remove a page from every book that has it; requires ?confirm=true and file changes turned on. Returns a job.", true),
];

pub fn spec() -> Value {
    let mut paths = Map::new();
    for (method, path, tag, summary, admin) in ROUTES {
        let params: Vec<Value> = path
            .split('/')
            .filter(|s| s.starts_with('{'))
            .map(|s| json!({"name": s.trim_matches(|c| c == '{' || c == '}'), "in": "path", "required": true, "schema": {"type": "string"}}))
            .collect();
        let mut op = json!({
            "tags": [tag],
            "summary": summary,
            "parameters": params,
            "responses": {"200": {"description": "OK"}, "401": {"description": "Not signed in"}, "404": {"description": "Not found"}}
        });
        if *admin {
            op["responses"]["403"] = json!({"description": "Admins only"});
            op["description"] = json!("Admin only.");
        }
        if matches!(*method, "POST" | "PUT" | "PATCH") {
            op["requestBody"] = json!({"required": false, "content": {"application/json": {"schema": {"type": "object"}}}});
        }
        let entry = paths.entry(path.to_string()).or_insert_with(|| json!({}));
        entry[method.to_lowercase()] = op;
    }
    json!({
        "openapi": "3.0.3",
        "info": {"title": "ComicsCache API", "version": env!("CARGO_PKG_VERSION"), "description": "REST API for the ComicsCache library server, reader and downloader. Authenticate with an API key (X-Api-Key header or api_key query), a session (cookie or Bearer token from /api/v2/login), or HTTP Basic auth. Also available: OPDS at /opds/v1.2/catalog and /opds/v2/catalog, and KOReader sync at /koreader/{api_key}."},
        "servers": [{"url": "/"}],
        "components": {"securitySchemes": {
            "apiKey": {"type": "apiKey", "in": "header", "name": "X-Api-Key"},
            "basic": {"type": "http", "scheme": "basic"},
            "bearer": {"type": "http", "scheme": "bearer"}
        }},
        "security": [{"apiKey": []}, {"basic": []}, {"bearer": []}],
        "paths": paths
    })
}

pub fn docs_page() -> Reply {
    let mut rows = String::new();
    let mut last_tag = "";
    for (method, path, tag, summary, admin) in ROUTES {
        if *tag != last_tag {
            rows.push_str(&format!("<tr><th colspan=3>{tag}</th></tr>"));
            last_tag = tag;
        }
        rows.push_str(&format!(
            "<tr><td class=m>{method}</td><td><code>{}</code></td><td>{}{}</td></tr>",
            crate::metadata::comicinfo::xml_escape(path),
            crate::metadata::comicinfo::xml_escape(summary),
            if *admin { " <b>(admin)</b>" } else { "" }
        ));
    }
    Reply::text(
        200,
        "text/html; charset=utf-8",
        format!(
            "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>ComicsCache API</title><style>body{{font-family:system-ui;background:#14161c;color:#e8e8ee;margin:2em}}table{{border-collapse:collapse;width:100%}}td,th{{padding:6px;border-bottom:1px solid #333;text-align:left}}th{{color:#f0a33a;padding-top:18px}}.m{{font-weight:bold;width:70px}}code{{color:#9fd3ff}}a{{color:#f0a33a}}</style><h1>ComicsCache API</h1><p>Machine-readable spec: <a href='/api/v2/openapi.json'>/api/v2/openapi.json</a></p><table>{rows}</table>"
        ),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn spec_has_every_route() {
        let s = super::spec();
        assert_eq!(s["openapi"], "3.0.3");
        assert!(s["paths"]["/api/v2/books/{id}/pages/{n}"]["get"].is_object());
        assert!(s["paths"]["/api/v2/series"]["get"]["summary"].as_str().unwrap().contains("read_status"));
    }
}
