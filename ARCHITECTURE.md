# ComicsCache — Proposal, Architecture and Build Plan

ComicsCache is one program that combines a comic/manga/eBook **library server and reader** with an
**automated comic downloader and library manager**. It has one database, one user system, one API, and
two front doors: a native desktop window and a built-in network server (REST API, OPDS, KOReader sync,
and a small responsive web reader for phones and tablets).

## 1. Clarifying questions and the answers we settled on

| Question | Decision (change any of these and the plan adapts) |
|---|---|
| Web app or desktop app? | **Hybrid.** A native desktop window for the owner, plus a built-in HTTP server so phones, tablets, e-readers and other users can connect. The same binary also runs **headless** (`--server-only`) for Docker, NAS and Raspberry Pi. |
| Target hardware | Everything from a Raspberry Pi 4 (4 GB) to a desktop PC. Memory use must stay low and nothing may require a JVM or Python runtime. |
| Library size | 50,000+ books. Every list is paginated or virtualised, every filter column is indexed, and all heavy work runs in background jobs. |
| Single or multi-user | Multi-user. The first account is an admin. Admins manage downloads, indexers and settings; regular users read. Each user has library access, an age-rating cap and label rules. |
| Licence | **Apache 2.0** for this project (MIT up to release 0.1.1). All dependencies are MIT/Apache-2.0/BSD/Zlib/public domain, except the RAR decoder (see below). No GPL code is used, so nothing from Mylar3 is copied. |

**Licence note (please read):** RAR/CBR support uses the `unrar` crate, which compiles RARLAB's freeware
UnRAR source. Its licence allows free use and redistribution for *extraction*, but forbids using it to
build a RAR *compressor*. It does **not** turn this project into GPL, and the rest stays Apache 2.0. If you'd rather
avoid it, CBR support can be switched off at build time, and ComicsCache can convert CBR to CBZ once on a
machine that has it.

## 2. Tech stack

**Language and backend: Rust.** Rust compiles to one small native binary for Windows, Linux, macOS and
ARM (Raspberry Pi) with no runtime to install. It handles long background jobs on real threads, decodes
archives and images quickly, and keeps memory use low. That matters on a Pi with 50,000 books.

**User interface: egui (eframe) for the desktop, plus a small embedded web reader.** egui draws the
entire desktop interface itself, so it looks the same on every OS. It also scales to big lists because
only visible rows are drawn. The built-in server ships a single responsive HTML page (no build step, no
Node.js) for phones and tablets, and the full REST API lets other front ends (reader apps, scripts)
do everything the desktop can.

**Database: SQLite (bundled, WAL mode).** One file, no separate server, trivial to back up
(`VACUUM INTO`), and fast enough for hundreds of thousands of rows when indexed. WAL mode lets the
reader UI query while a scan job writes.

**Optional database: PostgreSQL 13+.** People who already run a server can keep the library there. `sql` is a thin
layer with rusqlite's shape: every statement is written once, in SQLite's dialect, and translated for PostgreSQL
(placeholders, upserts, collation, types). `storage` picks the database at startup (`COMICSCACHE_DATABASE_URL`, then
`database.json` in the data folder, then SQLite) and copies the library between the two. Jobs, the scheduler and the
"data changed" counter still live in one process, so an advisory lock allows one running copy per database. Backups
are SQLite files with either database.

**Search engine: SQLite FTS5.** Full-text search is built into the bundled SQLite. Series and books are
indexed into an FTS5 table with prefix matching. Structured filters (genre, publisher, age rating, read
status) are plain indexed SQL. On PostgreSQL the same index is a `tsvector`
column with a GIN index. That avoids running Elasticsearch or Meilisearch on a Pi.

**Job scheduler: an in-process job manager.** It's a priority queue served by a small pool of worker
threads, plus a scheduler thread for timed tasks (scan interval, RSS, watchlist refresh, folder monitor,
download polling). Every job has a cancel flag, progress and a log line, and shows on the Jobs dashboard.
Jobs are de-duplicated (two "scan library 1" requests become one).

**HTTP server and client: `tiny_http` + `ureq`.** Both are small and synchronous, so they fit the
thread-based design without an async runtime. `ureq` talks to ComicVine, GCD, indexers, download clients
and notification services. A per-host rate limiter with exponential back-off protects ComicVine
(≤ 1 request/second, plus a response cache).

**Formats:** `zip` (CBZ/EPUB), `unrar` (CBR, RAR4 and RAR5), `lopdf` (PDF page images), `image` (JPEG,
PNG, GIF, BMP, WebP decode; JPEG/PNG encode for on-the-fly conversion), `roxmltree` (ComicInfo.xml, OPF,
OPDS, Newznab RSS).

**Security:** `argon2` password hashing; API keys and remember-me tokens stored only as SHA-256 hashes;
third-party secrets (indexer API keys, client passwords) encrypted with ChaCha20-Poly1305 using a key file
kept beside the database. A log filter redacts anything that looks like a key, token or password.

**Packaging:** a multi-stage `Dockerfile` (distroless/Debian slim) built for `linux/amd64` and
`linux/arm64` with `docker buildx`, a sample `docker-compose.yml`, and plain binaries for bare-metal.

## 3. Architecture

```mermaid
flowchart LR
    subgraph Front doors
        UI[Desktop window<br/>egui]
        WEB[Web reader + REST API<br/>OPDS v1/v2 + PSE<br/>KOReader sync]
    end
    subgraph Core
        AUTH[Users & access]
        REPO[Library repository<br/>queries, shelves, search]
        JOBS[Job manager<br/>queue + workers + scheduler]
        SET[Settings & secrets]
    end
    subgraph Library side
        SCAN[Scanner]
        FMT[Formats<br/>CBZ CBR PDF EPUB MOBI]
        META[Metadata<br/>ComicInfo, OPF, series.json,<br/>ComicVine, GCD]
        THUMB[Thumbnails & images]
        MAINT[Maintenance<br/>trash, dupes, CBR→CBZ, backup]
    end
    subgraph Downloader side
        WATCH[Watchlist & wanted]
        PULL[Pull list & story arcs]
        IDX[Indexers<br/>Newznab Torznab RSS DDL]
        DL[Download clients<br/>SAB NZBGet qBit Transmission<br/>Deluge rTorrent Blackhole]
        PP[Post-processor<br/>rename, tag, convert, dupes]
        NOTIFY[Notifications]
    end
    DB[(SQLite + FTS5<br/>or PostgreSQL)]
    UI --> AUTH & REPO & JOBS
    WEB --> AUTH & REPO & JOBS
    JOBS --> SCAN & META & THUMB & MAINT & WATCH & PULL & IDX & PP
    SCAN --> FMT --> THUMB
    WATCH --> IDX --> DL --> PP
    PP -->|moves file into series folder,<br/>then queues a series scan| SCAN
    PP --> NOTIFY
    AUTH & REPO & SCAN & META & WATCH & PP --> DB
```

### Modules (source folders)

| Module | Responsibility |
|---|---|
| `sql`, `storage` | One SQL layer over SQLite and PostgreSQL; choosing the database, copying a library between them, backups. |
| `db`, `models`, `repo` | Schema and migrations, typed rows, all queries (paginated lists, shelves, search, filters). |
| `auth` | Users, roles, password hashing, API keys, sessions, access filters (library/age/labels). |
| `settings`, `secrets` | Typed settings stored in the database; encrypted secrets. |
| `jobs` | Job queue, workers, cancellation, scheduler and dashboard state. |
| `formats` | One interface (`BookSource`) for CBZ, CBR, PDF, EPUB and MOBI: list pages, read a page, read embedded metadata. MOBI books are unpacked into memory and read through the EPUB code. |
| `imaging` | Decode any supported image, make thumbnails, convert WebP and others to JPEG/PNG. |
| `scanner` | Walks library folders, detects series/books, imports metadata and artwork, fills the trash. |
| `metadata` | ComicInfo.xml read/write, EPUB OPF, series.json, ComicRack `.cbl`, ComicVine and GCD clients. |
| `naming` | Parses issue numbers and years from filenames; token-based renaming. |
| `downloader` | Watchlist refresh, wanted search, indexers, download clients, RSS, pull list, post-processing, failed and duplicate handling, folder monitoring. |
| `notify` | Discord, Slack, Telegram, Pushover, Gotify and e-mail. |
| `server` | REST API, OpenAPI document, OPDS v1/v2/PSE, KOReader sync, web reader. |
| `maintenance` | Backup/export/import, diagnostic bundle, update check, duplicates, CBR→CBZ, extension repair. |
| `ui` | Desktop screens. |

### Core data model

- **users**, **user_library_access**, **api_keys**, **sessions**
- **libraries**: root folder, scan settings (interval, excludes, file types, one-shots folder, force mtimes, auto-empty trash, auto-convert)
- **series**: belongs to a library folder; also carries the downloader state (ComicVine id, monitored, paused, type = ongoing/TPB/GN/one-shot)
- **books**: one file; embedded or edited metadata, page count, hash, annual flag, trash state
- **pages**: per-page hashes for duplicate-page detection
- **read_progress**: per user and book (page, completed, EPUB locator, device)
- **collections**/**collection_series**, **readlists**/**readlist_books**
- **issues**: issues ComicVine says exist for a watched series. `status` = Wanted/Snatched/Downloaded/…, and `book_id` links to the owned file. *This table is the bridge between the two halves.*
- **story_arcs**/**arc_issues**, **pull_list**
- **indexers**, **download_clients**, **downloads** (history and queue), **blocklist** (failed releases)
- **notifications**, **settings**, **cv_cache**, **trash**, **job_log**
- **search_fts**: FTS5 index of series and books

### How the downloader hands off to the library

1. A watched series has an **issue** marked *Wanted*. The search job queries the indexers, scores results,
   skips anything on the blocklist and sends the best one to a download client. The `downloads` row is
   *Snatched*.
2. The **download poller** asks each client for status. When a download completes (or a file shows up in
   the watch folder), the **post-processor** runs:
   identify issue → duplicate rules → optional CBR→CBZ → optional ComicInfo.xml tagging → rename with
   tokens → move into the series folder of the series' library.
3. The post-processor then queues a **scan of just that series folder**. The new book appears in the
   library, gets a thumbnail and is linked (`issues.book_id`) to its issue, which becomes *Downloaded*.
   A notification is sent.
4. If the client reports a failure, the release goes on the blocklist, the issue is set back to *Wanted*,
   and a replacement search is queued at once.

## 4. Phased build plan

| Phase | Contents | Status |
|---|---|---|
| 1. Foundation | Cargo project, SQLite schema + migrations, users/roles/auth, settings + secrets, job manager + dashboard, logging, Docker files | Built and tested (Docker image not built here) |
| 2. Library core | Libraries, scanner, CBZ/CBR/PDF/EPUB, series/book detection, thumbnails, local artwork, trash | Built and tested |
| 3. Reader & browsing | Desktop UI, comic reader (single/double/webtoon, fit, LTR/RTL), EPUB reader, progress, shelves, search + filters, collections, read lists, downloads | Built and checked on screen |
| 4. Metadata | ComicInfo/OPF/PDF import, editing, roll-up, cover choice, series.json, ComicVine/GCD lookups, meta-tagging, ISBN barcodes | Built; ComicVine/GCD not tried live |
| 5. Downloader | Watchlist, wanted, pull list, indexers, clients, RSS, post-processing, renaming, failed/duplicate handling, folder monitoring | Built; hand-off tested end to end; live indexers/clients not tried |
| 6. Arcs, annuals, TPB/GN | Story arcs, annual tracking, TPB/GN post-processing | Built |
| 7. Integrations | REST API + OpenAPI, OPDS v1/v2 + PSE, KOReader sync, notifications (Kobo and Mihon removed at your request) | Built; HTTP tested with simulated clients |
| 8. Maintenance & polish | Duplicates, CBR→CBZ, extension repair, diagnostics, update check, i18n, 50k-book performance | Built and tested |

Next phases: a full admin web UI for headless installs (today the web page reads; administration is through the
desktop window or the REST API), a tray icon, and trying the downloader against real services.

FEATURES.md tracks every requirement with ☐ / ☑.
