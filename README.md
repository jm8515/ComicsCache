# ComicsCache

Website and help: https://comicscache.app · Source code: https://github.com/jm8515/ComicsCache

One self-hosted program that is both a **comic / manga / eBook library server and reader** and an **automated
comic downloader and library manager**. It has one database (SQLite, or PostgreSQL if you prefer), one user system
and one API. Anything the downloader
post-processes shows up in the library straight away.

- Read CBZ, CBR (RAR4/RAR5), PDF, EPUB and MOBI in a fast desktop reader, a phone-friendly web reader, or any
  OPDS / KOReader app. Both readers go full screen and have a book layout: a left and a right page side by side
  when the screen is wider than tall, for comics and for EPUB text.
- Comic pages turn like paper in the desktop reader and the Android app: the corner curls over as you drag it,
  and taps and arrow keys play the same curl. Flip (a page swinging on its spine) or no animation are in the
  reader's settings.
- Bookmark pages and places (B), highlight words in EPUB and MOBI books in four colours, and add notes, in the
  desktop and web readers. The Bookmarks page finds them again across every book. See
  [Bookmarks, highlights and notes](https://comicscache.app/wiki/bookmarks/).
- Organise libraries, series, collections and read lists; edit metadata; import ComicInfo.xml, EPUB details,
  series.json and ComicRack reading lists.
- An imported ComicRack (.cbl) reading list shows every issue it names, in order, in the window and the web page:
  issues you own are marked and open in the reader; for each missing one, Find searches your indexers and you
  pick a result to download. It's filed into the library and the list marks it owned by itself.
- Read lists and collections show a mosaic of their covers, and every issue in a list has its cover beside it;
  issues you don't own yet get theirs from ComicVine when the list names them. Covers can also be saved next to
  the books as `<book name>.jpg` (a library setting). See [Cover art](https://comicscache.app/wiki/cover-art/).
- Watch series on ComicVine, follow the weekly pull list and story arcs, search Newznab/Torznab indexers and
  send releases to SABnzbd, NZBGet, qBittorrent, Transmission, Deluge, rTorrent, a blackhole folder or the
  built-in torrent client.
- Direct downloads (DDL) from MediaFire, Pixeldrain and other file hosts, in the host order you choose, fetched
  by ComicsCache itself or handed to JDownloader 2.
- A built-in torrent client (rqbit's engine): paste a magnet link or pick a .torrent file in the window, the web
  page or the Android app, watch its progress, and the finished comics and books land in the library by
  themselves. No separate torrent program needed.
- Finished downloads are renamed, tagged, converted to CBZ and filed into the right series folder automatically.
- Make your own CBZ in the desktop app from a folder of images, images you pick, a scanned PDF or a CBR, with
  optional ComicInfo details (typed in or filled from ComicVine), filed straight into your library.
- The library is stored in a SQLite file, with nothing to set up, or on your own PostgreSQL server (13 or newer).
  Switching copies the library across, in either direction (see [PostgreSQL](#use-postgresql-instead-of-sqlite)).

| Home | Reader | Series |
|---|---|---|
| ![Home](docs/screenshots/home.png) | ![Reader](docs/screenshots/reader.png) | ![Book](docs/screenshots/book.png) |
| **Browse with filters** | **EPUB reader** | **Downloader** |
| ![Browse](docs/screenshots/browse.png) | ![EPUB](docs/screenshots/epub-reader.png) | ![Downloader](docs/screenshots/downloader.png) |

See [FEATURES.md](FEATURES.md) for the full checklist and [ARCHITECTURE.md](ARCHITECTURE.md) for the tech stack,
design, data model and build phases.

## Install

### Download a release

Each release on the [Releases page](https://github.com/jm8515/ComicsCache/releases) has ready-built files, so
you don't need Rust:

| File | For |
|---|---|
| `ComicsCache-<version>-windows-x64-setup.exe` | Windows 10/11 installer: Start menu shortcut and uninstaller. It isn't code-signed yet, so SmartScreen asks once ("More info" › "Run anyway"). |
| `comicscache-<version>-windows-x64.zip` | The same app without installing: unzip and run `comicscache.exe`. |
| `comicscache-<version>-linux-x64.tar.gz` | Linux desktop app (x86-64). |
| `comicscache-server-<version>-linux-x64.tar.gz` | Server only, no window (NAS boxes, servers). |
| `comicscache-server-<version>-linux-arm64.tar.gz` | Server only for Raspberry Pi 4/5 and other 64-bit ARM. |
| `comicscache-<version>-android.apk` | The Android app (Android 8.0+), installed from the file. |
| `ghcr.io/jm8515/comicscache:<version>` | Docker/Podman image for amd64 and arm64 (see [docker/README.md](docker/README.md)). |

`SHA256SUMS.txt` lists each file's checksum. To build from source instead, follow the steps below.

The Windows installer installs for just you without an admin prompt (or for all users if you pick that), adds a
Start menu shortcut, an optional desktop shortcut and an uninstaller (Settings › Apps). Your library, settings and
database stay in `%APPDATA%\ComicsCache`, so upgrading or uninstalling doesn't touch them.

### Use PostgreSQL instead of SQLite

SQLite is the default and needs no setup. To keep the library on a PostgreSQL server (13 or newer):

1. Make a user and an empty UTF-8 database that the user owns. In `psql`, as an administrator:
   `CREATE ROLE comicscache LOGIN PASSWORD 'choose-one';` then
   `CREATE DATABASE comicscache OWNER comicscache ENCODING 'UTF8' TEMPLATE template0;`
2. In ComicsCache open **Maintenance › Database › Use PostgreSQL…** (window or web page), fill in the server, press
   **Test connection**, then **Copy my library and switch**.
3. Restart ComicsCache. It copies everything into the empty database; `comicscache.db` stays as it was.

**Go back to SQLite** on the same page brings the library back. For Docker and servers, set `COMICSCACHE_DATABASE_URL`
instead (see [docker/ENVIRONMENT.md](docker/ENVIRONMENT.md)). Backups are SQLite files with either database, so a
backup made on one can be restored on the other. Only one running ComicsCache can use a database at a time. The
[PostgreSQL wiki page](https://comicscache.app/wiki/postgresql/) has install steps for each kind of Linux and for
encrypted connections.

### Keep it running in the background (Windows)

ComicsCache is the server for your other devices and runs your downloads, so it can keep going without its window.
Under **Settings › Interface**:

- **Start when I sign in** opens ComicsCache when you sign in to Windows (an entry under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; no admin needed). With **Start in the tray** (on by
  default) it starts as an icon in the notification area instead of opening the window.
- **Closing keeps it running** turns the window's close button into "hide": the window goes to the notification
  area and the server, downloads, torrents and scheduled jobs keep going.

Click the tray icon (or pick **Open ComicsCache** from its menu) to bring the window back, and use **Quit** in the
menu to stop everything. Starting ComicsCache again from the Start menu while it's running also brings its window
back instead of starting a second copy. Upgrading or uninstalling asks a running copy to quit first, and
uninstalling removes the sign-in entry. On Linux, **Start when I sign in** adds `~/.config/autostart/comicscache.desktop`
(there's no tray icon there, so the window opens).

### The window's title bar

The desktop window has no system title bar. Minimize, maximize/restore and close sit at the right end of the
ComicsCache top bar (and of the reader's toolbar), in the theme's colours. Drag an empty part of the top bar to move
the window (Windows snapping still works), double-click it to maximize or restore, and drag any edge or corner to
resize. The taskbar still shows the ComicsCache name. If you'd rather have the system's own title bar back, tick
**Settings › Interface › Use the system title bar**; it takes effect the next time ComicsCache starts.

### Desktop from source (Windows, macOS, Linux)

1. Install Rust from <https://rustup.rs> (on Windows also install "Visual Studio Build Tools" with the C++ workload;
   on Linux install a compiler and Git: Debian-based `sudo apt install build-essential pkg-config git`,
   RHEL-based `sudo dnf install gcc gcc-c++ make pkgconf-pkg-config git`, Arch-based
   `sudo pacman -S --needed base-devel git`).
2. Build: `cargo build --release`
3. Run: `target/release/comicscache` (`comicscache.exe` on Windows).

On first start ComicsCache creates an **admin** account and a small generated **Sample Library**. The home page
shows the admin password once, for signing in from phones, e-readers and browsers. Add your own folders under
**Settings › Libraries**.

The Home page is yours to arrange: click **Customize** to pick 2 to 12 widgets (reading shelves, your collections
and read lists, library stats, a chart of series per publisher, this week's and next week's releases, wanted
issues), move them, and make each Small, Medium, Large or Wide. Each user has their own layout, shared by the
desktop window and the web app. See the [Home page guide](https://comicscache.app/wiki/home-page/).

### Headless / Raspberry Pi / NAS (no window)

```sh
cargo build --release --no-default-features      # server only, no GUI libraries needed
COMICSCACHE_ADMIN_PASSWORD=choose-one \
COMICSCACHE_LIBRARIES="Comics=/srv/comics;Manga=/srv/manga" \
  target/release/comicscache --server-only --data-dir /var/lib/comicscache
```

The admin password is printed on first start if you don't set one. Run it as a service (systemd, NSSM on
Windows, launchd on macOS) to keep it running.

### Flatpak and snap (Linux desktop)

`packaging/flatpak/` and `snap/snapcraft.yaml` package the desktop app as a Flatpak and a snap, and the
**Linux packages** workflow builds both (Actions › Linux packages › Artifacts). Version tags upload the snap to the Snap
Store's edge channel (moved to stable by hand); neither is on Flathub or the Snap Store's stable channel yet. Building them yourself, the sandbox permissions, where each keeps its data, and the steps for the
stores: [packaging/README.md](packaging/README.md).

### Docker or Podman (amd64 and arm64)

Step-by-step instructions for Docker, Docker Compose, Podman and Podman as a systemd service are in
[docker/README.md](docker/README.md), and every environment variable is listed in
[docker/ENVIRONMENT.md](docker/ENVIRONMENT.md). The short version:

```sh
cd docker
cp .env.example .env                 # set the admin password, time zone and your folders
mkdir -p config && sudo chown -R 1000:1000 config
docker compose up -d --build         # or: podman compose up -d --build
```

Data lives in `/config`. The older [docker-compose.yml](docker-compose.yml) in the repository root still works
for a quick start.

## Help & troubleshooting

All of ComicsCache's help is on its website, <https://comicscache.app>: a wiki with step-by-step setup guides for
SABnzbd, NZBGet, qBittorrent, Transmission, Deluge, rTorrent, blackhole folders, JDownloader 2 and the built-in
torrent client, plus indexers, Prowlarr, ComicVine, the watch folder, installing, Docker and Podman, and the
Android app. Each guide ends with common problems and fixes. The site is also where the downloads live.

**Help** in the window's menu and top bar, the web app's **Help** link and the ❓ buttons in Settings open the
website in your browser, at the page for what you're setting up. To point them at your own copy of the site, set
`COMICSCACHE_HELP_URL` (for example `http://192.168.1.5:8080`).

The website's source is in [site/](site/README.md): Markdown pages turned into a static site by a small Python
script, styled with ComiDex, and published with GitHub Pages by the **Website** workflow. Its Download page links
to the newest release's files, and publishing a release rebuilds the site.

## Using it

| From | How |
|---|---|
| The desktop window | Everything: reading, browsing, downloader, settings, maintenance. Books open in a reader window of their own, so the library window stays free to use while you read. |
| The Android app | Reads CBZ, CBR, PDF, EPUB and MOBI from your server, saved offline, or straight from the phone, and has every management screen for admins. See [The Android app](#the-android-app). |
| A phone or tablet browser | `http://<computer>:8585/`: browse, search, read and save progress. Admins also get **Settings** (every setting the desktop window has) and **Help**. In the desktop window, click **Open the web app** (bottom of the left-hand menu) to open it already signed in. |
| OPDS apps (Panels, Chunky, KyBook, Moon+…) | `http://<computer>:8585/opds/v1.2/catalog` or `/opds/v2/catalog`, with your username and password. Page streaming (OPDS-PSE) is supported. |
| KOReader | Progress sync → custom server `http://<computer>:8585/koreader/<API key>` (any username/password). |
| Scripts and apps | REST API at `/api/v2`, documented at `/api/docs` and in [docs/openapi.json](docs/openapi.json). Send `X-Api-Key: <key>`, or sign in with `POST /api/v2/login` and send `Authorization: Bearer <token>`. Everything the desktop window can do has a route, including adding a file to a series (`POST /api/v2/series/{id}/files?name=<file>`, 64 MB at most). |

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

### Making your own CBZ

**Create CBZ** in the desktop window's left-hand menu (admins) builds a new CBZ:

1. **Pages** from a folder of images (natural name order, subfolders included), images you pick and put in order,
   a scanned PDF (each page's picture), or an existing CBR or CBZ (CBR to CBZ, keeping its ComicInfo.xml).
2. **Details** (optional): a ComicInfo.xml form with every field. **Find on ComicVine** searches for the series
   and fills in the issue with your issue number.
3. **Save**: when the details name a series, the file goes into your library's usual layout (the series' own
   folder, or one named with the folder and file formats in Settings › Downloader) and appears in the library at
   once. Otherwise you choose where to save it; a place inside a library is scanned too.

Only CBZ is written: CBR is a RAR archive, and RAR can only be written with WinRAR's licensed tool. Source files
are only read, and an existing file is never replaced. See the [Create your own CBZ](https://comicscache.app/wiki/create-cbz/) wiki page.

### Look and themes

The desktop window, the web app and the Android app all use the **ComiDex** design system (in `src/design-system/`):
newsprint paper, thick black ink borders, hard offset shadows and four-colour comic inks. It has 14 themes:
Light, Noir, Steel, Bolt, Knight, Wildcard, Tycoon, Sovereign, Quartet, Webslinger, Snikt, Devourer, Sentinel and
Hardboiled. Light is the plain comic-page look and Noir its dark twin; Hardboiled is stark black and white with one
spot of red, after Frank Miller's crime comics; the others take their colours from comic characters. Hardboiled
replaced Carnival, and anyone who had picked Carnival now gets Hardboiled. Pick the desktop theme under
**Settings › Interface › Theme**. In the web app, use the **Theme** menu in the top bar (each browser
remembers its own choice). The reader stays dark in every theme. Text on the ink sidebar and top bar uses
ComiDex `paper-50`, so it stays readable in the dark themes (Noir, Knight, Wildcard, Tycoon, Sovereign, Snikt, Devourer, Sentinel and Hardboiled) too. In an open
dropdown, the chosen option sits on the yellow highlight in ink text in every theme, on the desktop and on the web.

The ComiDex fonts (Bangers for headings and the logo, Archivo SemiBold for small button labels, Archivo for text, Space Mono
for numbers and paths) and the
Lucide icons are built into the program, so nothing needs installing. The desktop window draws with them directly
(on Windows and Linux alike), and the web app and the website serve their own copies instead of loading them from
Google Fonts, so they still show offline, in Docker without internet access, and in browsers that block Google
Fonts (uBlock Origin, Brave, Helium). The files and their licences (SIL OFL 1.1 and ISC) are in `assets/`.

Every action is a ComiDex button, never a bare text link: a chunky ink border, a hard ink shadow that grows
when you hover and drops when you press, and uppercase labels in Bangers. Small buttons (rows, toolbars, table cells) use Archivo SemiBold
instead, ComiDex's label style, because Bangers is hard to read that small. There are five kinds, the same on every
platform: **primary** (red, the one main action of a screen), **secondary** (yellow, also used while jobs are
running), **outline** (paper, the everyday button), **ink** (black) and **ghost** (no border). In the desktop
code they are `DexButton` in `src/ui/buttons.rs`; on Android, `DexButton` in `ui/theme/DexButton.kt`; the web
pages use the `button` / `.btn` styles.

## The Android app

`android/` holds a native Android app (Kotlin and Jetpack Compose, Android 8.0 or newer). Its main job is reading:

- **Reader:** CBZ, CBR, PDF, EPUB and MOBI. Comics turn by page (left to right or right to left, following the
  series) or scroll as a long strip for webtoons, with pinch and double-tap zoom and fit-to-screen or fit-to-width.
  EPUB and MOBI open in a text reader with a text size slider. Your place is saved to the server as you read, and
  the next book in the series is offered at the end. Reading is full screen: tap the middle of the page to hide
  the menus and the phone's bars. Pages curl over like paper as you swipe (Curl, Flip or Slide under **Page
  turn** in the reader's settings; phones short of memory slide unless you pick a turn).
- **Tablet mode:** on by itself on tablets, and a switch in the reader's settings (and under Your account) turns it
  on or off on any device. Turned sideways, comics show a left and a right page like an open book (the cover and
  double-page scans stay alone), and books show two pages of text side by side. Upright, books turn one page at a
  time instead of scrolling.
- **Offline:** save a book, a series or a whole read list to the phone. Reading offline keeps your place and sends
  it to the server the next time the app can reach it.
- **Files on the phone:** open a CBZ, CBR, PDF, EPUB or MOBI from the phone itself (or with "Open with" from another
  app), with no server at all. Phone CBR files are read by libarchive, which opens RAR4 and RAR5 archives (solid
  ones too); only password-protected CBRs can't be opened. CBR books from your server read normally and are saved
  offline as CBZ.
- **Browsing:** home shelves, libraries, search with filters, series and book pages, collections, read lists and
  story arcs, with all 8 ComiDex themes.
- **Management (admins):** everything the web app's Settings has: libraries (scan, ComicVine matching, ISBN,
  library settings), series and book editing, wanted issues and the download queue (with live progress for the built-in torrent client, and adding a magnet link), the pull list, history,
  download clients, indexers, notifications, users, API keys, jobs, every setting, maintenance (backups, export
  and import, diagnostics, duplicates, missing files), the trash and the logs.

Sign in with your server's address (for example `http://192.168.1.20:8585`), user name and password. The app keeps
only the server's sign-in token, never your password, and stays signed in until you sign out.

**Get the app:** each change to `android/` builds a debug APK on GitHub Actions (the **Android app** workflow). Open
a run, download **comicscache-android-debug** under Artifacts, unzip it and install the APK on your phone
(Android asks you to allow installs from your browser or file manager). The APK isn't in any app store yet.
Everything F-Droid needs (store listing, icon, screenshots, build recipe) is ready in the repository, and the recipe
passes F-Droid's own checks; see
[docs/fdroid/README.md](docs/fdroid/README.md).

**Build it yourself:** install Android Studio (or a JDK 17 and the Android SDK). The CBR reader, libarchive, is a
git submodule built from source with the app, so fetch it once (or clone with `--recursive`); the Android build
downloads the NDK (27.3.13750724) and CMake (3.31.5) it needs by itself. Then in `android/`:

```sh
git submodule update --init native/libarchive
./gradlew -p core test    # the reader, server client and offline store, on any JVM
./gradlew assembleDebug   # app/build/outputs/apk/debug/app-debug.apk
```

`core`'s tests build libarchive for your computer too, so they need CMake and a C compiler (on Windows, Visual
Studio's C++ tools; on macOS, the Xcode command line tools). On Linux:

```sh
sudo apt install cmake build-essential     # Debian, Ubuntu
sudo dnf install cmake gcc make            # Fedora, RHEL
sudo pacman -S --needed cmake base-devel   # Arch
```

## Configuration

Settings are edited in the window (**Settings**) or through `PATCH /api/v2/settings`. They're stored in the
database, and secrets (API keys, passwords) are encrypted with a key kept in `secret.key` beside it.
Key and password fields are masked; paste into them as usual (Ctrl+V, or long-press on Android) and use the eye
button (**Show** on Android) inside the field to check what you pasted.

| Where | What |
|---|---|
| Data folder | Windows `%APPDATA%\ComicsCache`, macOS `~/Library/Application Support/ComicsCache`, Linux `~/.local/share/ComicsCache`; override with `--data-dir` or `COMICSCACHE_DATA`. Holds `comicscache.db`, `thumbnails/`, `logs/`, `backups/`, `i18n/`. |
| `COMICSCACHE_ADMIN_PASSWORD` | Password for the first admin account. |
| `COMICSCACHE_LIBRARIES` | First start: `Name=/path;Other=/path2` libraries to create. |
| `COMICSCACHE_COMICVINE_KEY` | Your ComicVine API key (used until a key is saved in Settings). |
| `COMICSCACHE_HELP_URL` | Where the Help buttons go (default `https://comicscache.app`). |
| `COMICCOLLECT_*` | The names from before the rename still work when the new one isn't set, and an old `comiccollect.db` is renamed to `comicscache.db` on start. |
| `TZ` | Time zone in containers. Full details of every variable: [docker/ENVIRONMENT.md](docker/ENVIRONMENT.md). |
| `--port` | Network server port (default 8585). |

**Safety:** ComicsCache never renames, tags, converts or deletes files in your libraries unless **Settings ›
Safety › Allow ComicsCache to change my files** is on, or you confirm a delete. Deleted files go to a trash bin
you can restore from.

**Renaming tokens:** `$Series $Issue $Year $Volume $VolumeN $Publisher $Title $Month $Type $Arc`. For example
folder `$Series ($Year)` and file `$Series $Issue ($Year)` give `Saga (2012)/Saga 007 (2012).cbz`.

**Direct downloads:** a DDL provider (Settings › Indexers, type “ddl”) returns direct file links. When several
links match, **Settings › Downloader › Direct-download host order** decides which host is tried first (default
`pixeldrain, mediafire, direct`; hosts you leave out are used last). ComicsCache turns MediaFire and Pixeldrain
share pages into the file itself and refuses links that return a web page. To use a download manager instead,
add **JDownloader 2** (its local API, port 3128) or **JDownloader 2 (folder watch)** under Settings › Download
clients; the built-in guide shows the JDownloader settings to turn on.

**Built-in torrent client:** ComicsCache downloads torrents itself with rqbit's engine (Apache-2.0), so no
separate torrent program is needed. Paste a magnet link or pick a .torrent file under **Downloader › Activity**
(web: **Settings › Download clients**; Android: **Wanted and downloads › ⋮ › Add a torrent**), and torrent
releases found by your indexers go to it when no other torrent client is set up (or always, with **Use the
built-in client first**). Downloads land in the torrent folder (**Settings › Downloader**; empty means
`torrents/` in the data folder). When one finishes, its comics and books are copied out and filed like any
download: into a watched series' folder when the name matches, otherwise into the “Put new series in” library
in a folder named after the series. The torrent folder's copy keeps seeding until it has uploaded the share you
set (100% by default), then it's deleted; the library's copy is never touched. Torrents only download and seed
while ComicsCache is running, and pick up where they left off next time. Other settings: the port (4240; forward
it or tick UPnP for faster downloads, and publish it in Docker), and download and upload limits. The engine
needs the computer's IPv6 support switched on, even on an IPv4-only network.

**Translations:** copy `i18n/en.json` to `<data folder>/i18n/<code>.json`, translate the values, and pick the
language under **Settings › Interface**.

## Command line

```
comicscache [--server-only] [--data-dir <folder>] [--port <n>] [--no-sample]
             [--screenshot <file.png>] [--page <name>] [--openapi <file>] [--tray] [--quit]
```

`--tray` starts hidden in the notification area (Windows; the sign-in entry uses it). `--quit` asks a copy that's
already running on the same data folder to quit, waits for it, and exits.

`--screenshot` draws about 120 frames, saves a picture of the window and exits. `--page` opens a screen at
start (`browse`, `series:<id>`, `read:<id>`, `downloader`, `settings`, …).

## Development

```sh
cargo test        # 97 tests: formats, scanner, downloader hand-off, HTTP server end to end, 50k-book performance…
cargo build       # desktop build
cargo build --no-default-features   # server-only build
```

Every pull request and push to `main` runs the **Rust** workflow on GitHub Actions: it builds and tests the
desktop and server-only builds on Linux and builds the desktop window on Windows, so a change that stops the
program compiling (such as a breaking dependency update) shows up as a failed check before it is merged.

The **Windows installer** workflow builds the setup .exe from `installer/windows/comicscache.iss` (Inno Setup)
whenever the program changes, installs and uninstalls it once as a check, and keeps it under the run's Artifacts.
When a GitHub release is published it also attaches the installer to that release. The .exe links the C runtime
statically, so it doesn't need the Visual C++ Redistributable.

Releases are built by the **Release** workflow when a version tag such as `v0.1.0` is pushed: Windows and Linux
desktop builds, Linux server builds for x64 and arm64, the Android APK, a multi-arch Docker image on
`ghcr.io`, and a draft GitHub release with checksums, which is only public once someone presses **Publish**.
How to cut a release, and how to set up the Android signing key: [docs/RELEASING.md](docs/RELEASING.md).

The **Linux packages** workflow builds the Flatpak and the snap (x64 and arm64) when their files change, on
`main` and on version tags, and checks the desktop file and AppStream data. On version tags it also uploads the
snaps to the Snap Store's edge channel (`SNAPCRAFT_STORE_CREDENTIALS` secret). Nothing is uploaded to Flathub.

The Android app is in `android/`: `core` (server client, CBZ and CBR pages, EPUB and MOBI text, offline store,
settings forms, ComiDex tokens; plain Kotlin with its own tests), `app` (the Compose screens, and Android's own
PDF renderer) and `native` (libarchive, as a git submodule, and the small JNI layer that reads CBR files with it).

Source layout: `src/formats` (CBZ/CBR/PDF/EPUB), `src/scanner.rs`, `src/metadata` (ComicInfo, series.json, .cbl,
ComicVine, GCD), `src/downloader` (indexers, clients, post-processing, watchlist, pull list, arcs),
`src/server` (REST, OPDS, KOReader, SSO, web reader), `src/ui` (desktop window), `site/` (the website and wiki),
`src/jobs.rs` + `src/tasks.rs` (background jobs and scheduler).

### Website

The website at <https://comicscache.app> (home page, Download page and wiki) is built from `site/` by
`python3 site/build.py` and published with GitHub Pages by the **Website** workflow whenever `site/` changes on
`main`. See `site/README.md`.

## Licence

Apache License 2.0 (see [LICENSE](LICENSE) and [NOTICE](NOTICE)). Releases up to and including 0.1.1 were
published under the MIT licence, and stay MIT for anyone who has them. The code is original. CBR support compiles
RARLAB's freeware **UnRAR** source through the `unrar` crate. Its licence allows free use for extracting archives
(not for creating RAR files) and does not change ComicsCache's Apache 2.0 licence. No code from Komga, Mylar3 or ComicTagger is included.

The Android app uses Jetpack Compose, OkHttp, kotlinx.serialization, Coil (Apache 2.0) and libarchive (BSD) for
phone CBR files. libarchive's RAR readers are its own code, not RARLAB's, and are built from source with the app, so
the app has no UnRAR code and every part of it is free software.
