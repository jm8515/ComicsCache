# ComicCollect

Source code: https://github.com/jm8515/ComicCollect

One self-hosted program that is both a **comic / manga / eBook library server and reader** and an **automated
comic downloader and library manager**. It has one database, one user system and one API. Anything the downloader
post-processes shows up in the library straight away.

- Read CBZ, CBR (RAR4/RAR5), PDF and EPUB in a fast desktop reader, a phone-friendly web reader, or any
  OPDS / KOReader app. Both readers go full screen and have a book layout: a left and a right page side by side
  when the screen is wider than tall, for comics and for EPUB text.
- Organise libraries, series, collections and read lists; edit metadata; import ComicInfo.xml, EPUB details,
  series.json and ComicRack reading lists.
- Watch series on ComicVine, follow the weekly pull list and story arcs, search Newznab/Torznab indexers and
  send releases to SABnzbd, NZBGet, qBittorrent, Transmission, Deluge, rTorrent or a blackhole folder.
- Direct downloads (DDL) from MediaFire, Pixeldrain and other file hosts, in the host order you choose, fetched
  by ComicCollect itself or handed to JDownloader 2.
- Finished downloads are renamed, tagged, converted to CBZ and filed into the right series folder automatically.

| Home | Reader | Series |
|---|---|---|
| ![Home](docs/screenshots/home.png) | ![Reader](docs/screenshots/reader.png) | ![Book](docs/screenshots/book.png) |
| **Browse with filters** | **EPUB reader** | **Downloader** |
| ![Browse](docs/screenshots/browse.png) | ![EPUB](docs/screenshots/epub-reader.png) | ![Downloader](docs/screenshots/downloader.png) |

See [FEATURES.md](FEATURES.md) for the full checklist and [ARCHITECTURE.md](ARCHITECTURE.md) for the tech stack,
design, data model and build phases.

## Install

### Desktop (Windows, macOS, Linux)

1. Install Rust from <https://rustup.rs> (on Windows also install "Visual Studio Build Tools" with the C++ workload;
   on Linux install `build-essential pkg-config libgtk-3-dev`).
2. Build: `cargo build --release`
3. Run: `target/release/comiccollect` (`comiccollect.exe` on Windows).

On first start ComicCollect creates an **admin** account and a small generated **Sample Library**. The home page
shows the admin password once, for signing in from phones, e-readers and browsers. Add your own folders under
**Settings › Libraries**.

### Headless / Raspberry Pi / NAS (no window)

```sh
cargo build --release --no-default-features      # server only, no GUI libraries needed
COMICCOLLECT_ADMIN_PASSWORD=choose-one \
COMICCOLLECT_LIBRARIES="Comics=/srv/comics;Manga=/srv/manga" \
  target/release/comiccollect --server-only --data-dir /var/lib/comiccollect
```

The admin password is printed on first start if you don't set one. Run it as a service (systemd, NSSM on
Windows, launchd on macOS) to keep it running.

### Docker or Podman (amd64 and arm64)

Step-by-step instructions for Docker, Docker Compose, Podman and Podman as a systemd service are in
[deploy/README.md](deploy/README.md), and every environment variable is listed in
[deploy/ENVIRONMENT.md](deploy/ENVIRONMENT.md). The short version:

```sh
cd deploy
cp .env.example .env                 # set the admin password, time zone and your folders
mkdir -p config && sudo chown -R 1000:1000 config
docker compose up -d --build         # or: podman compose up -d --build
```

Data lives in `/config`. The older [docker-compose.yml](docker-compose.yml) in the repository root still works
for a quick start.

## Help & troubleshooting

ComicCollect has a built-in guide: **Help & troubleshooting** in the left-hand menu (and the ❓ button in the top
bar). It has step-by-step setup instructions with screenshots for SABnzbd, NZBGet, qBittorrent, Transmission,
Deluge, rTorrent, blackhole folders and JDownloader 2, plus indexers, Prowlarr, ComicVine and the watch folder. Each section ends
with common problems and fixes. **Settings › Download clients** shows a guide button for every client type, and the
client form links to the guide for the type you picked. The same guide is in the web app under **Help**.

## Using it

| From | How |
|---|---|
| The desktop window | Everything: reading, browsing, downloader, settings, maintenance. Books open in a reader window of their own, so the library window stays free to use while you read. |
| A phone or tablet browser | `http://<computer>:8585/`: browse, search, read and save progress. Admins also get **Settings** (every setting the desktop window has) and **Help**. In the desktop window, click **Open the web app** (bottom of the left-hand menu) to open it already signed in. |
| OPDS apps (Panels, Chunky, KyBook, Moon+…) | `http://<computer>:8585/opds/v1.2/catalog` or `/opds/v2/catalog`, with your username and password. Page streaming (OPDS-PSE) is supported. |
| KOReader | Progress sync → custom server `http://<computer>:8585/koreader/<API key>` (any username/password). |
| Scripts | REST API at `/api/v2`, documented at `/api/docs` and in [docs/openapi.json](docs/openapi.json). Send `X-Api-Key: <key>`. |

Create API keys under **Settings › Users › Edit**.

### Hiding comics from some readers

Each reader can be limited to some libraries, an age rating and labels (**Settings › Users › Edit**). On top of
that, you can **hide** or **allow only** anything the library filters offer: a series, a single book, a library,
a collection, a read list, a publisher, a genre, a tag, a label, an author, a language, an age rating, a type
(issues, TPB…) or a file format.

Rules can belong to one person (**Settings › Users › Edit › Hide or allow comics**) or to a group, for example
"Kids" (**Settings › Groups and hiding**). Everyone in a group gets its rules on top of their own. The user form
shows how many series and books that person can see with the saved settings.

- **Hide always wins.** A hidden series stays hidden even if an Allow rule also matches it.
- **Allow only turns everything else off.** As soon as someone (or a group they are in) has one Allow rule, they
  only see what Allow rules match.
- **Admins are never limited**, so nobody can lock themselves out.
- Hidden comics are hidden everywhere: browsing, search, the home shelves, covers, collections and read lists,
  downloads, OPDS apps, KOReader sync, the API and typed-in addresses (which answer "not found").

The rules are in the REST API too (`/api/v2/groups`, `/api/v2/users/{id}/rules`, `/api/v2/access/options`).

### Look and themes

Both the desktop window and the web app use the **ComiDex** design system (in `src/design-system/`):
newsprint paper, thick black ink borders, hard offset shadows and four-colour comic inks. It has 8 themes:
Light, Noir, Steel, Bolt, Knight, Wildcard, Tycoon and Carnival. Pick the desktop theme under
**Settings › Interface › Theme**. In the web app, use the **Theme** menu in the top bar (each browser
remembers its own choice). The reader stays dark in every theme.

## Configuration

Settings are edited in the window (**Settings**) or through `PATCH /api/v2/settings`. They're stored in the
database, and secrets (API keys, passwords) are encrypted with a key kept in `secret.key` beside it.

| Where | What |
|---|---|
| Data folder | Windows `%APPDATA%\ComicCollect`, macOS `~/Library/Application Support/ComicCollect`, Linux `~/.local/share/ComicCollect`; override with `--data-dir` or `COMICCOLLECT_DATA`. Holds `comiccollect.db`, `thumbnails/`, `logs/`, `backups/`, `i18n/`. |
| `COMICCOLLECT_ADMIN_PASSWORD` | Password for the first admin account. |
| `COMICCOLLECT_LIBRARIES` | First start: `Name=/path;Other=/path2` libraries to create. |
| `COMICCOLLECT_COMICVINE_KEY` | Your ComicVine API key (used until a key is saved in Settings). |
| `TZ` | Time zone in containers. Full details of every variable: [deploy/ENVIRONMENT.md](deploy/ENVIRONMENT.md). |
| `--port` | Network server port (default 8585). |

**Safety:** ComicCollect never renames, tags, converts or deletes files in your libraries unless **Settings ›
Safety › Allow ComicCollect to change my files** is on, or you confirm a delete. Deleted files go to a trash bin
you can restore from.

**Renaming tokens:** `$Series $Issue $Year $Volume $VolumeN $Publisher $Title $Month $Type $Arc`. For example
folder `$Series ($Year)` and file `$Series $Issue ($Year)` give `Saga (2012)/Saga 007 (2012).cbz`.

**Direct downloads:** a DDL provider (Settings › Indexers, type “ddl”) returns direct file links. When several
links match, **Settings › Downloader › Direct-download host order** decides which host is tried first (default
`pixeldrain, mediafire, direct`; hosts you leave out are used last). ComicCollect turns MediaFire and Pixeldrain
share pages into the file itself and refuses links that return a web page. To use a download manager instead,
add **JDownloader 2** (its local API, port 3128) or **JDownloader 2 (folder watch)** under Settings › Download
clients; the built-in guide shows the JDownloader settings to turn on.

**Translations:** copy `i18n/en.json` to `<data folder>/i18n/<code>.json`, translate the values, and pick the
language under **Settings › Interface**.

## Command line

```
comiccollect [--server-only] [--data-dir <folder>] [--port <n>] [--no-sample]
             [--screenshot <file.png>] [--page <name>] [--openapi <file>]
```

`--screenshot` draws about 120 frames, saves a picture of the window and exits. `--page` opens a screen at
start (`browse`, `series:<id>`, `read:<id>`, `downloader`, `settings`, …).

## Development

```sh
cargo test        # 87 tests: formats, scanner, downloader hand-off, HTTP server end to end, 50k-book performance…
cargo build       # desktop build
cargo build --no-default-features   # server-only build
```

Source layout: `src/formats` (CBZ/CBR/PDF/EPUB), `src/scanner.rs`, `src/metadata` (ComicInfo, series.json, .cbl,
ComicVine, GCD), `src/downloader` (indexers, clients, post-processing, watchlist, pull list, arcs),
`src/server` (REST, OPDS, KOReader, SSO, web reader), `src/ui` (desktop window),
`src/jobs.rs` + `src/tasks.rs` (background jobs and scheduler).

## Licence

MIT (see [LICENSE](LICENSE)). The code is original. CBR support compiles RARLAB's freeware **UnRAR** source
through the `unrar` crate. Its licence allows free use for extracting archives (not for creating RAR files) and
does not change ComicCollect's MIT licence. No code from Komga, Mylar3 or ComicTagger is included.
