# CLAUDE.md — ComicsCache

Guidance for Claude Code when working on this project. Read this first, then `ARCHITECTURE.md`
(proposal, stack, data model, phases) and `FEATURES.md` (feature checklist with ☐ / ☑).

## What this is
ComicsCache is one Rust program that combines a comic/manga/eBook library server and reader
(Komga-like) with an automated comic downloader and library manager (Mylar3-like). It has one
database (SQLite by default, PostgreSQL as an option), one user system and one API, and two front ends: a native egui desktop window and a
built-in HTTP server (REST API, OPDS v1/v2 + PSE, KOReader sync, and a small web reader/admin page).

## Repository
- GitHub: https://github.com/jm8515/ComicsCache (remote `origin`, branch `main`). Push only when the
  owner asks. The licence is Apache 2.0 (the owner moved from MIT after release 0.1.1; GitHub's starter
  GPL-3.0 file was replaced long before). Keep `LICENSE`, `NOTICE` and `Cargo.toml` in step.

## Build, run, test
- Build: `cargo build` (run in this folder; `Cargo.toml` lives here, not in a subfolder).
- Headless build for Docker/NAS/Pi: `cargo build --no-default-features` (drops the `desktop` feature).
- Tests: `cargo test` (every module has tests; keep them passing).
- The same tests on PostgreSQL: set `COMICSCACHE_TEST_DATABASE_URL=postgres://user:password@host/empty_db` (each test
  gets its own schema; CI does this too).
- Run: `cargo run` opens the window. Useful flags: `--server-only`, `--data-dir <dir>`, `--port <n>`,
  `--no-sample`, `--page <name>`, `--openapi` (prints the spec), `--help`.
- Screenshot check: `cargo run -- --screenshot shots/now.png` draws ~120 frames, saves a PNG and exits.
  Craft Anything uses this after every build; it must keep working and must not take focus.
- If `target/debug/comicscache.exe` is locked by a running copy, build with
  `--target-dir target/verify` instead of killing the person's window.

## Layout
- `src/main.rs` – argument parsing, startup, window or headless mode.
- `src/sql.rs`, `storage.rs` – SQL layer over SQLite and PostgreSQL (translates one dialect), choosing and copying databases.
- `src/db.rs`, `models.rs`, `repo.rs` – schema, migrations, queries (paginate everything; index filters).
- `src/auth.rs`, `secrets.rs`, `settings.rs` – users, sessions, API keys, encrypted third-party secrets.
- `src/annotations.rs` – bookmarks, highlights and notes, and finding a highlight's words in a chapter (drawn by
  `ui/reader/notes.rs` and `server/web_notes.js`).
- `src/jobs.rs`, `tasks.rs` – background job queue, workers, scheduler, cancel flags.
- `src/scanner.rs`, `formats/`, `imaging.rs`, `barcode.rs` – scanning, CBZ/CBR/PDF/EPUB, thumbnails.
- `src/metadata/` – ComicInfo.xml, ComicVine, GCD, series.json, ComicRack .cbl.
- `src/downloader/` – indexers, download clients, post-processing, folder watch.
- `src/server/` – REST API, OpenAPI, OPDS, KOReader, OIDC, web pages.
- `src/ui/` – egui screens (home, browse, series, reader, lists, downloader, settings, admin, help).
- Other repositories: `ComicsCache-Android` (the app), `ComicsCache-docker` (Dockerfile, compose, Podman; builds this
  repository's source) and `ComicsCache-iOS` (no code yet). They keep this program's version numbers. When
  `src/design-system/tokens.json` changes, the Android copy needs `python3 design/sync.py` there.
- `src/maintenance.rs`, `logging.rs`, `notify.rs`, `i18n.rs` + `i18n/` – backups, diagnostics,
  redacted logs, notifications, translations.
- `src/help.rs` + `site/` – Help opens the website (https://comicscache.app); `site/` is its source (wiki,
  downloads), built by `python3 site/build.py`. See `site/README.md`.

## Rules
- Licence is Apache 2.0. Never copy code from Mylar3 (GPL-3.0). Ask the owner before adding any dependency
  that would change the licence. `unrar` (RARLAB freeware, extraction only) is the one exception, already
  agreed.
- Never delete or modify the user's comic files without a setting that allows it or explicit confirmation;
  deletions go to the trash bin.
- Never log secrets. API keys and tokens are stored hashed; indexer/client passwords are encrypted.
- SQL must work on SQLite and PostgreSQL. Use `crate::sql`, never `rusqlite` directly, and write SQLite's dialect with:
  real conditions (`1=1`, not `1`), `COALESCE` not `IFNULL`, a `CAST` around a parameter only tested for NULL, every
  selected column in `GROUP BY`, and `ON CONFLICT` instead of `INSERT OR REPLACE`.
- Long work runs as a cancellable job, never on the UI thread.
- Respect ComicVine rate limits (≤ 1 request/second, cache plus back-off).
- Kobo Sync and the Mihon (Komga-style) API were removed at the owner's request. Don't add them back
  unless asked.
- With every change, update `README.md` and `FEATURES.md`, and add tests.
- Any Linux command shown to people (website, README, docs) is given for Debian-based, RHEL-based and
  Arch-based distros. On the website use a `:::distro` block (see `site/README.md`); the build fails on a
  package install command outside one.

## Design system
All styling uses ComiDex (src/design-system/README.md; start with USING.md there).
Use --md-sys-* or semantic tokens only; no hard-coded colors, fonts, radii or shadows.
Themes switch via data-theme on <html>.
- Web pages (`src/server/web.rs`, `web_admin.js`): load `/design-system/css/index.css`; `web_theme.js`
  draws the header's theme picker (light and dark groups, Automatic) on top of the design system's `theme.js`. The server serves those files from `src/design-system/`.
- Desktop window: `src/design.rs` reads `design-system/css/tokens.css` for all 8 themes;
  `ui/widgets.rs` turns the active theme into `pal()` colours. Use `pal().<role>` everywhere in
  `src/ui/`, never `Color32::from_rgb`. The theme is the `ui_theme` setting (Settings → Interface).
- The reader stays dark in every theme (`reader-*` tokens, `reader_chrome()`).
- Don't edit files inside `src/design-system/`; changes go to the design system itself.