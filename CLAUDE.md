# CLAUDE.md — ComicCollect

Guidance for Claude Code when working on this project. Read this first, then `ARCHITECTURE.md`
(proposal, stack, data model, phases) and `FEATURES.md` (feature checklist with ☐ / ☑).

## What this is
ComicCollect is one Rust program that combines a comic/manga/eBook library server and reader
(Komga-like) with an automated comic downloader and library manager (Mylar3-like). It has one SQLite
database, one user system and one API, and two front ends: a native egui desktop window and a
built-in HTTP server (REST API, OPDS v1/v2 + PSE, KOReader sync, and a small web reader/admin page).

## Build, run, test
- Build: `cargo build` (run in this folder; `Cargo.toml` lives here, not in a subfolder).
- Headless build for Docker/NAS/Pi: `cargo build --no-default-features` (drops the `desktop` feature).
- Tests: `cargo test` (every module has tests; keep them passing).
- Run: `cargo run` opens the window. Useful flags: `--server-only`, `--data-dir <dir>`, `--port <n>`,
  `--no-sample`, `--page <name>`, `--openapi` (prints the spec), `--help`.
- Screenshot check: `cargo run -- --screenshot shots/now.png` draws ~120 frames, saves a PNG and exits.
  Craft Anything uses this after every build; it must keep working and must not take focus.
- If `target/debug/comiccollect.exe` is locked by a running copy, build with
  `--target-dir target/verify` instead of killing the person's window.

## Layout
- `src/main.rs` – argument parsing, startup, window or headless mode.
- `src/db.rs`, `models.rs`, `repo.rs` – schema, migrations, queries (paginate everything; index filters).
- `src/auth.rs`, `secrets.rs`, `settings.rs` – users, sessions, API keys, encrypted third-party secrets.
- `src/jobs.rs`, `tasks.rs` – background job queue, workers, scheduler, cancel flags.
- `src/scanner.rs`, `formats/`, `imaging.rs`, `barcode.rs` – scanning, CBZ/CBR/PDF/EPUB, thumbnails.
- `src/metadata/` – ComicInfo.xml, ComicVine, GCD, series.json, ComicRack .cbl.
- `src/downloader/` – indexers, download clients, post-processing, folder watch.
- `src/server/` – REST API, OpenAPI, OPDS, KOReader, OIDC, web pages.
- `src/ui/` – egui screens (home, browse, series, reader, lists, downloader, settings, admin, help).
- `src/maintenance.rs`, `logging.rs`, `notify.rs`, `i18n.rs` + `i18n/` – backups, diagnostics,
  redacted logs, notifications, translations.

## Rules
- Licence is MIT. Never copy code from Mylar3 (GPL-3.0). Ask the owner before adding any dependency
  that would change the licence. `unrar` (RARLAB freeware, extraction only) is the one exception, already
  agreed.
- Never delete or modify the user's comic files without a setting that allows it or explicit confirmation;
  deletions go to the trash bin.
- Never log secrets. API keys and tokens are stored hashed; indexer/client passwords are encrypted.
- Long work runs as a cancellable job, never on the UI thread.
- Respect ComicVine rate limits (≤ 1 request/second, cache plus back-off).
- Kobo Sync and the Mihon (Komga-style) API were removed at the owner's request. Don't add them back
  unless asked.
- With every change, update `README.md` and `FEATURES.md`, and add tests.
- Visual design reference (optional, not yet applied): `../reference/comidex-design-system/`
  (newsprint/comic-ink look). Read it before restyling the UI.
- The owner doesn't code. Explain results in plain words.
