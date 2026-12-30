# ComicsCache feature checklist

☑ = built and covered by an automated test or checked on screen · ◐ = built, but not yet tried against the real
outside service or device (no account, hardware or network was available) · ☐ = not built yet

## 1. Supported formats & reading
- ☑ CBZ/ZIP, CBR/RAR (RAR4 and RAR5 via UnRAR), PDF, EPUB, MOBI. PDF pages are the page's embedded picture (scanned
  comics); pure-text PDF pages show a clear "can't draw this page yet" message.
- ☑ MOBI (Mobipocket / older Kindle books, `.mobi`, `.prc`, `.azw`): title, author, publisher, ISBN, language and cover
  from the EXTH header; uncompressed or PalmDOC-compressed text in UTF-8 or Windows-1252, including the MOBI part of
  dual MOBI/KF8 files; chapters split at page breaks. Picture-only MOBIs (e.g. from Kindle Comic Converter) open in
  the comic reader. DRM-protected books, Huffman-compressed books and KF8-only `.azw3` files show a clear error.
  Libraries that still use the default file-type list pick up `.mobi` automatically (tested on generated files; no
  retail MOBI was available to try).
- ☑ Responsive browsing on desktop, tablet and phone. The desktop window has everything; the built-in web reader
  (`http://<host>:8585/`) covers browse, search, series, reading and progress on phones and tablets.
- ☑ Reader modes: single page, double page (wide spreads shown alone), book (a left and a right page while the
  screen is wider than tall, one page in portrait; the cover and wide spreads stay alone), continuous webtoon
  scroll; fit screen / width / height / original size, zoom. The web reader picks Book by default on tablets.
- ☑ Full screen in the desktop window (button, F or F11; Escape leaves full screen first) and in the web reader
  (button or F; tap the middle of the page to hide the toolbar). Web full screen was checked in headless Chrome;
  the desktop window was checked on screen.
- ☑ The desktop reader opens in its own window, so the library window stays usable while you read. Opening
  another book switches the reader window to it and brings it to the front; the top bar's 📖 button does the
  same. The window remembers its size (and whether it was maximized). `--screenshot` keeps drawing the reader
  inside the main window so screenshots still show it.
- ☑ Left-to-right and right-to-left (automatic for manga tagged in ComicInfo.xml; switchable per series).
- ☑ Page turns that look like paper in the desktop reader: dragging a page curls its corner over (shaded, with
  the back of the paper showing and a shadow on the page below), and letting go finishes the turn or lays it back.
  Clicks, arrow keys and the page buttons play the same curl. A "How pages turn" menu in the reader's top bar
  picks Page curl (the default), Page flip (the page swings on its spine in perspective) or No page animation,
  remembered per user. Works in Single, Double and Book layouts (in a spread only the leading page turns, with the
  next spread's facing page on its back) and right to left. Checked in screenshots; EPUB Book pages and webtoon
  scroll don't animate.
- ☑ Dedicated EPUB/MOBI reader for text books (chapters, font size, light/dark page); image-only EPUBs and MOBIs open
  in the comic reader. Old or sloppy HTML that isn't valid XML is still read as paragraphs, headings and pictures.
  Two layouts: Scroll (one column per chapter) or Book pages (the chapter split into pages you turn
  with the arrow keys, a tap or a swipe, two side by side in landscape like an open book, one in portrait;
  turning past the last page opens the next chapter). The choice is remembered per user on the desktop and per
  browser on the web, and the web reader starts in Book pages on tablets.
- ☑ Bookmarks, highlights and notes, per user (desktop, web, and the Android app from 0.2.0). B or the star bookmarks a
  comic page or the exact spot in a text book. Selecting words in an EPUB or MOBI offers four highlight colours and
  a note; clicking a highlight changes or deletes it. The reader's Notes panel lists the open book's, and the
  Bookmarks page every book's, with search. Highlights are kept by chapter, block and character with their words, so
  they show at the same place in both readers, both layouts and any text size, and find their words again when a
  book's text has shifted. In the API (`/api/v2/annotations`) and the JSON export; hidden books hide theirs.
- ☑ On-the-fly conversion of WebP/BMP/other images to JPEG/PNG for clients that can't show them (`Accept`
  header aware; `?convert=png|jpeg`).
- ☑ Per-user read progress; Keep Reading and On Deck shelves on the home page (desktop, web, OPDS, API).
- ☑ Customizable Home page (desktop and web, per user): 2 to 12 widgets in a 4-column grid, each Small, Medium,
  Large or Wide (bigger shows more). Widgets: Keep Reading, On Deck, Recently Added series and books,
  Collections and Read Lists (all, or one you pick), Library stats, Publishers chart (series, issues and
  characters per publisher; click to browse), This Week's Releases and Coming Next Week (pull list) and Wanted
  Issues (those three for admins). Customize adds, moves, resizes and removes; Reset brings back the old four
  shelves. API: `/api/v2/home`, `/api/v2/home/widgets/{kind}`.
- ☑ Full-text search (SQLite FTS5, or PostgreSQL's own) plus filters: genre, author, publisher, tag, language, age rating, read
  status, kind (issues/TPB/GN/one-shot), watched, collection; several sort orders.
- ☑ Download single books, whole series and read lists (desktop: copy to a folder; API/web: file or ZIP).

## 2. Library organisation
- ☑ Multiple libraries, each with its own folder and settings.
- ☑ Folder-based series detection (subfolder = series, file = book; files at the root are one-shots).
- ☑ Collections (groups of series) and read lists (ordered books, reorderable).
- ☑ Import ComicRack `.cbl` read lists (matched by ComicVine id, or series name, number and year; annuals too;
  UTF-8 or UTF-16 files). Every issue is kept in order, owned or not: a table in the window and the web page
  (Read lists) marks what you own, and for each missing issue Find searches the indexers and Download sends the
  result you pick to a download client (filed into the library when done). New books link in by themselves.
- ☑ Cover mosaics: every read list and collection shows its first four covers (the first cover alone when there
  are fewer), in the window and on the web's Read lists and Collections pages. Each issue of a list has its cover
  beside it.
- ◐ Issues of an imported list that you don't own get their cover from ComicVine, when the `.cbl` names the
  ComicVine issue: 100 are looked up per request and pictures are fetched at most one a second, then kept in the
  data folder. Tested against a stand-in server, not the live site. Without a cover, the row shows a placeholder.
- ☑ One-shots folder option.
- ☑ Import books from outside the libraries straight into a chosen series folder (Series › Manage).

## 3. Metadata
- ☑ Embedded metadata: ComicInfo.xml (archives), EPUB OPF (title, authors, series, ISBN…), PDF document info.
- ☑ Characters per book (ComicInfo.xml `Characters`, filled by ComicVine tagging): shown and editable on the book
  page, searchable, written back when tagging, and counted per publisher on the Home page. Books scanned before
  this get their characters once, in a background job, from their ComicInfo.xml.
- ☑ Manual editing of series and book details, with a lock so scans don't overwrite edits.
- ☑ Roll book metadata up into the series (automatic for empty fields; on demand to overwrite).
- ☑ Choose which book's cover represents the series; thumbnails generated automatically (background loading).
- ☑ Local artwork: `cover.jpg`/`folder.jpg` for series and `<book name>.jpg` for books.
- ☑ Save covers next to books (per library, off by default; needs "Allow ComicsCache to change my files"): the next
  scan writes each book's first page beside it as `<book name>.jpg`, full size. Pictures you put there yourself are
  never written over; a saved cover is renewed when its book changes and removed when ComicsCache deletes the book.
- ☑ ISBN barcodes (EAN-13) read from the first and last pages (own decoder; tested on generated barcodes).
- ◐ ComicVine (your API key; ≥1.1 s between requests, cached, back-off on 420/429): parsing is tested, but no
  key was available for live calls.
- ☑ comics.org (Grand Comics Database) lookups fill missing publisher, year and issue count (Series › Manage).
  Checked against the live API.
- ☑ Meta-tagging: ComicInfo.xml written during post-processing, or on demand for a book or whole series
  ("manual post-processing"). CBR becomes CBZ when tagged.
- ☑ series.json (Mylar schema) written per series folder and imported when present.
- ☑ Annuals: detected from file names/ComicInfo, shown in their own section of the series, and ComicVine
  "<Series> Annual" volumes are tracked under the main series.

## 4. Watchlist, releases & story arcs
- ◐ Watchlist of followed series, refreshed from ComicVine on a schedule.
- ☑ Wanted list, download history, per-series pause / resume / refresh.
- ◐ Weekly pull list: a week's releases with Watch / Want / Search now; 4 weeks ahead to 6 months back.
- ◐ Story arcs: reading order, optional arc folder (issues copied in, numbered), want missing issues, make a
  read list from an arc.
- ☑ TPBs and GNs tracked as their own series kind, with their own folder naming in post-processing.
- ◐ Scan an existing library, match series to ComicVine and want the missing issues (Settings › Libraries ›
  Match to ComicVine).

## 5. Searching & downloading
- ◐ Download clients: SABnzbd, NZBGet, qBittorrent, Transmission, Deluge, rTorrent, Blackhole folder,
  JDownloader 2 (local API) and JDownloader 2 folder watch (blackhole and the folder-watch .crawljob file are
  tested; the others follow each client's public API but weren't run against real clients).
- ☑ Built-in torrent client (rqbit's engine, librqbit, Apache-2.0): magnet links and .torrent files from the
  window (Downloader › Activity), the web page (Settings › Download clients) and the Android app; live progress,
  speed and peers with pause, resume and remove; finished comics and books are copied out and imported into the
  library (watched series' folders, or the “Put new series in” library for anything else) while the torrent
  keeps seeding to a set share; indexer torrents use it when no other torrent client is set up. Settings: on/off,
  use it first, folder, port, UPnP, seed share, speed limits. API: `/api/v2/torrents`. Seeds only while
  ComicsCache runs. (The import path is tested end to end; downloading from real peers wasn't run here.)
- ◐ Indexers: several Newznab and Torznab indexers, raw/custom RSS feeds, and syncing indexers from Prowlarr
  (feed parsing is tested).
- ◐ Direct-download (DDL) providers: a search URL template returning direct file links. A host order setting
  (Pixeldrain, MediaFire, other links) picks which link wins; MediaFire and Pixeldrain share pages are resolved
  to the file, and web pages are refused instead of filed (link parsing is tested; not run against the live
  hosts). DDL releases go to JDownloader 2 when one is set up, otherwise ComicsCache downloads and
  post-processes the file itself.
- ☑ RSS checks, scheduled searches and manual "search now".
- ☑ Failed downloads: the release is blocklisted and a replacement search starts automatically.
- ☑ Duplicate rules: prefer CBZ, prefer the larger file, keep existing or take the new copy.
- ☑ Folder monitoring: files dropped in the watch folder are post-processed into the library.
- ☑ The hand-off: post-processing renames, tags, converts and moves the file into the series folder, then scans
  that folder, so the book appears in the library and the issue becomes "Downloaded" (end-to-end test).

## 6. File management & maintenance
- ☑ Token renaming (`$Series $Issue ($Year)`, `$Series ($Year)`, `$Volume`, `$Publisher`, `$Title`, `$Month`,
  `$Type`, `$Arc`) with zero-padding and safe file names.
- ☑ CBR→CBZ conversion: in the background after library scans (setting) and during post-processing.
- ☑ Wrong extensions fixed automatically (a ZIP named .cbr becomes .cbz).
- ☑ Create your own CBZ (desktop, **Create CBZ**): pages from a folder of images, picked images (reorder, remove,
  sort), a scanned PDF or a CBR/CBZ; optional ComicInfo.xml form with a ComicVine fill; saved into the library's
  folder and file formats (and scanned at once) when the details name a series, otherwise where you choose. Runs
  as a job, never replaces a file, never touches the sources. CBZ only: writing RAR needs WinRAR's licensed tool.
- ☑ Duplicate files (by size, then SHA-256) and duplicate pages (page hashes) with page removal across books.
- ☑ Trash bin with restore; optional "forget missing books after each scan".
- ☑ Scanning on start-up, on an interval or manually; exclude patterns; file-type list; "ignore modified times"
  for cloud drives.

## 7. Users, access & security
- ☑ Multiple users with per-library access, age-rating caps and label allow/deny rules.
- ☑ User groups (for example Kids) and hide or allow-only rules per user and per group, on everything the
  library filters offer: series, single books, libraries, collections, read lists, publishers, genres, tags,
  labels, authors, languages, age ratings, type and file format. Hide always wins, any Allow rule turns
  everything else off, group rules add to a person's own, and admins are never limited. Hidden comics stay
  hidden in browsing, search, home shelves, covers, lists, downloads, OPDS, KOReader, the API and typed-in
  addresses. Checked on a 50,000-book library: list pages stay under half a second with rules on.
- ◐ Managing groups and rules under Settings › Groups and hiding and Settings › Users › Edit, in the desktop
  window and the web app (built and tested through the API; not yet clicked through in a window or browser).
- ☑ Username/password (Argon2), API keys (stored hashed), "remember me" sessions.
- ◐ OAuth2 / OpenID Connect single sign-on (authorization-code flow; not tried against a live provider).
- ☑ Admin vs. reader roles; only admins manage downloads, indexers and settings (window and API).

## 8. Sync, integrations & API
- ☑ REST API for every feature, OpenAPI 3 document (`/api/v2/openapi.json`, `docs/openapi.json`), API-key auth.
  Every action in the desktop window has a route, so phone and tablet apps can manage the library too: series
  tools (comics.org lookup, copy details up, tag every file, remake thumbnails, pick the cover), adding a file to a
  series (`POST /api/v2/series/{id}/files`, 64 MB at most, never replaces a file), read-list order, story-arc
  options, RSS / watchlist / download checks, marking a download failed, logs, missing files, duplicate files and
  pages, JSON import and restoring a saved backup. A test exercises each of them.
- ☑ OPDS 1.2 and OPDS 2 catalogs with OPDS-PSE page streaming and a reading-progression endpoint.
- ☐ Kobo sync: removed at your request.
- ☑ KOReader progress sync (kosync protocol, partial-MD5 and file-name matching).
- ☐ Mihon (Tachiyomi) compatibility: removed at your request.
- ◐ Notifications on snatch / download / failure: Discord, Telegram, Pushover, Slack, Gotify, e-mail (SMTP over
  TLS 1.2/1.3 through rustls with the aws-lc-rs provider, which adds post-quantum key exchange), an Apprise API server, or any JSON webhook. Apprise itself is a Python program, so it's supported
  through its HTTP API instead of being built in.

## 9. Platform & administration
- ◐ Android app (in its own repository, [ComicsCache-Android](https://github.com/jm8515/ComicsCache-Android), Android 8.0+): reader for CBZ, CBR (RAR4 and RAR5, through libarchive), PDF, EPUB and MOBI
  with paged, right-to-left and long-strip modes, zoom, fit options and a text reader; a tablet mode (automatic on
  tablets, switchable anywhere) with two-page spreads for comics and two pages of text side by side when the
  screen is sideways, and text turned page by page when upright; page turns that curl like paper (or flip, or
  slide, under Page turn in the reader's settings) for single pages, two-page spreads and text book pages, right
  to left too, with phones short of memory sliding unless a turn is picked; reading progress synced
  with the server; offline copies of books, series and read lists with progress sent later; files opened from
  the phone with no server; browsing, search and filters, collections, read lists and story arcs; and every
  admin screen the web app has (libraries, series and book editing, wanted, downloads, pull list, history,
  clients, indexers, notifications, users, API keys, jobs, settings, maintenance, trash, logs). The shared code
  (server client, formats, offline store, settings forms, themes, page-turn maths) has 55 tests, RAR4 and RAR5 reading among them; the app itself is built on
  GitHub Actions and hasn't been tried on a phone yet.
- ☑ Help website (`site/`, for https://comicscache.app): a wiki with step-by-step setup guides and screenshots for
  every download client, indexers, Prowlarr, ComicVine, the watch folder, installing, Docker and Podman, and the
  Android app, plus a Download page. The window's Help buttons and the web app's Help link open the matching wiki
  page in the browser (`COMICSCACHE_HELP_URL` changes the address); the guide built into the program was removed.
  Every Linux command is shown for Debian-based, RHEL-based and Arch-based distros, as tabs that remember the
  reader's pick. Every command has a one-click Copy button.
- ☑ Publishing the website: the **Website** workflow builds it on every pull request (with a preview to download)
  and publishes it with GitHub Pages from `main`. Live at https://comicscache.app over HTTPS (www redirects there).
- ☑ Home page slideshow on the website: six pictures of the desktop window, readers, downloader and Android app that
  change by themselves, with pause, buttons, arrow keys and swipes (still for people who ask for less motion).
- ☑ Downloads on the website: the Download page names the newest release and links straight to its Windows
  installer, Linux files and Android APK. It's read from GitHub when the site is built, and publishing a release
  rebuilds the site.
- ☐ The Android app isn't on Google Play, F-Droid or Aurora Store yet (the Download page says "coming soon").
- ◐ F-Droid: the store listing (`fastlane/metadata/android/en-US/`: name, summary, description, icon, feature
  graphic, changelog) and the build recipe (`fdroid/`) are in the Android repository, and the Android app
  workflow checks they agree with the app's version. The APK leaves out Google's encrypted dependency block and
  its native library builds reproducibly. The first release is 0.1.1 (the 0.1.0 tag predates the
  libarchive switch and was never published). The **Store screenshots** workflow takes phone, 7 inch and 10 inch tablet
  screenshots in emulators against the generated sample library; its 12 pictures are in the listing (home, a
  series, a comic and a book on each). v0.1.1 is tagged. The recipe is in F-Droid's own format, listed under Ebook Reader and Reading, and the Android app workflow runs F-Droid's `fdroid lint` and `fdroid rewritemeta` on it. Still to do: publishing the v0.1.1 release and the merge request to F-Droid's fdroiddata.
- ☑ Every setting in the desktop window is also editable in the web app (Settings), including libraries, users and
  API keys, indexers, download clients, notifications and maintenance. A test checks no setting is missing.
- ☑ “Open the web app” link in the desktop window, which opens the browser already signed in.
- ◐ Windows (built and run), Linux, macOS, Raspberry Pi/ARM (portable Rust). GitHub Actions builds and tests it on
  Linux and builds it on Windows for every change; macOS and ARM not yet built.
- ☑ Windows installer (Inno Setup): GitHub Actions builds a setup .exe with a Start menu shortcut, optional desktop
  shortcut and uninstaller, tests installing and uninstalling it, and attaches it to published releases. Not
  code-signed yet; the library in `%APPDATA%\ComicsCache` is never touched by install or uninstall.
- ◐ Run in the background on Windows (Settings › Interface): "Start when I sign in" (a Run entry in the user's
  registry, optionally starting hidden in the tray), and "Closing keeps it running", which hides the window to a
  notification-area icon (Open, Quit) while the server and downloads carry on. A second start shows the running
  copy's window instead of starting another; the installer asks a running copy to quit (`--quit`) before
  upgrading or uninstalling and removes the sign-in entry on uninstall. Linux gets the sign-in option as an XDG
  autostart file (no tray). Built and cross-compiled for Windows but not yet tried on a Windows desktop.
- ◐ Docker image (amd64 + arm64 via `docker buildx`) built from this repository's source by the
  [ComicsCache-docker](https://github.com/jm8515/ComicsCache-docker) repository, whose workflow starts it and checks it answers.
- ◐ Release workflow (`.github/workflows/release.yml`): pushing a `v*` tag builds the Windows and Linux desktop
  apps and Linux server builds for x64 and arm64, then makes a draft GitHub release with the notes from
  `docs/releases/` and SHA-256 checksums. Pull requests that change it run the same builds as a dry run (all
  green on PR 63); a real tagged release hasn't run yet. The Android APK and the Docker image are released
  from their own repositories by pushing the same tag there. Steps in `docs/RELEASING.md`.
- ◐ Flatpak and snap of the desktop app (`packaging/`, `snap/snapcraft.yaml`, `.github/workflows/linux-packages.yml`):
  desktop file, AppStream metadata and icons; Flatpak on the freedesktop 26.08 runtime, snap on core24 with the
  GNOME extension, strict confinement (home, removable media, network). Copies run from a store skip the GitHub
  update check. Built only in CI (not tried on a desktop yet). Version tags upload the snaps to the Snap Store's edge channel
  (name `comicscache` registered; not yet uploaded or on stable); not submitted to Flathub.
- ☑ Docker and Podman files (in [ComicsCache-docker](https://github.com/jm8515/ComicsCache-docker), once `docker/` here): step-by-step Docker, Docker Compose, Podman and
  Podman Quadlet (systemd) instructions, a compose file driven by `.env`, the full list of environment variables
  (`ENVIRONMENT.md`), and how to move an older setup across.
- ☐ iOS app: not started. [ComicsCache-iOS](https://github.com/jm8515/ComicsCache-iOS) is where it will be.
- ☐ (optional) Tray app. The desktop window already runs the server while open; a tray icon isn't built.
- ☑ Ready for translation: interface text comes from `i18n/en.json`; drop `<code>.json` files into the data
  folder's `i18n` folder. A test checks every key has English text.
- ☑ ComiDex design system: one set of tokens styles the desktop window, the web app and the Android app, with 14
  switchable themes (added December 2026: Sovereign, Quartet, Webslinger, Snikt, Devourer, Sentinel, and Hardboiled,
  which replaced Carnival; a saved Carnival choice opens Hardboiled on the desktop, web and Android). A test checks that text on buttons, highlights, pages and cards passes WCAG AA in every theme. Sidebar and top-bar text uses `paper-50`, so it reads in Noir and the other dark themes
  (a test checks the contrast in all 14). Dropdown options, including the chosen one on the yellow highlight, pass
  WCAG AA contrast in all 14 themes on the desktop (tested) and use themed colours on the web. The window, web app and Android sign-in show the ComicsCache name.
- ☑ Light by day, dark in the evening: the theme menus list light and dark themes under separate headings, and
  Automatic (the start value of a new install) switches between a day and a night theme by the device's own clock, on
  the desktop, in the web app and on Android. Both themes and both hours can be set; a theme picked by hand stays, over
  restarts too, until Automatic is chosen again, and a theme saved by an older version is kept.
- ☑ ComiDex buttons everywhere: actions in the desktop window and the Android app use one shared button
  (primary, secondary, outline, ink, ghost; ink border, hard shadow, uppercase) instead of text links.
- ☑ Crisp button labels (December 2026): the desktop window paints a button's words once. It used to paint the larger
  ones twice, half a pixel apart, which smeared the letters together like a shadow. Tested for every kind and size.
- ☑ Lighter small button labels (December 2026): small buttons (rows, toolbars, table cells) on the desktop and in
  the Android app use Archivo SemiBold, uppercase with ComiDex's label tracking, instead of heavy display text, which
  was hard to read that small. Regular buttons, the web app's buttons, headings, big numbers and the logo keep
  Bangers. Android bundles the font in
  `res/font`. The ComiDex design system's own `Button` component still names `--font-display`; that change belongs
  in the design system itself.
- ◐ Own title bar on the desktop (December 2026): no system title bar; minimize, maximize/restore and close are
  ComiDex-styled buttons at the right end of the top bar and the reader's toolbar. Dragging the bar moves the
  window, double-clicking maximizes/restores, and the outer 6 px (14 px at corners) resize it. Settings › Interface
  › "Use the system title bar" brings the native frame back on the next start. Checked in screenshots on Linux;
  not yet tried by hand on Windows.
- ☑ ComiDex fonts built in: the desktop window draws with Bangers, Archivo (Regular and SemiBold) and Space Mono (not egui's default
  font), and the web app, Docker image and website serve the fonts and Lucide icons themselves instead of from
  Google Fonts and unpkg, so blockers and offline use don't drop them. Licences ship as `FONT-LICENSES.txt`.
- ☑ One name everywhere: the program, binary, Android app (`app.comicscache.android`), Docker image and user,
  Podman unit, log files, OPDS ids and environment variables are all ComicsCache. Installs from before the rename
  keep working: `COMICCOLLECT_*` variables are still read, an old `comiccollect.db` (and its logs) is renamed on
  start, and old `.comiccollect-trash` folders are still skipped by scans (tested in `src/legacy.rs`).
- ☑ Update check (daily, configurable feed) with a notice in the top bar. Saved defaults from before the repository rename move to the ComicsCache address.
- ☑ Maintenance mode, database backup / restore, JSON export / import.
- ☑ PostgreSQL (13+) as an option, SQLite as the default: Maintenance › Database in the window and the web page,
  `/api/v2/database`, or `COMICSCACHE_DATABASE_URL`. A connection test, the whole library copied in either
  direction at the next start, encrypted connections with certificate checks, backups that restore on either
  database, and a lock that keeps two running copies off one database. The full test suite runs on both.
- ☑ One-click diagnostic bundle (sanitised settings, system info, job log, redacted logs).
- ☑ Background job dashboard (running, queued, finished; progress; cancel).

## Non-functional requirements
- ☑ 50,000+ books: paginated, virtualised grids and indexed queries. Test with 50,000 books / 2,500 series:
  series page 167 ms, filtered list 5 ms, search 6 ms, On Deck 34 ms (debug build).
- ☑ Long jobs run on worker threads, never block the window, and can be cancelled.
- ☑ ComicVine rate limiting, caching (with stale fallback) and back-off.
- ☑ Files are never changed without "Allow ComicsCache to change my files" (Settings › Safety) or an explicit
  confirmation; removals go to the trash.
- ☑ Secrets encrypted at rest (ChaCha20-Poly1305; a known-answer test pins the stored format so values saved by older versions keep decrypting, and short or damaged values come back empty instead of crashing), passwords and API keys hashed, logs redacted (URLs in logs and errors lose their query string and any `user:password@`).
- ☑ Key and password fields accept paste (the desktop window is built with clipboard support) and have a show/hide
  button inside the field in the desktop window, the web app and the Android app.
- ☑ Clear error messages and structured JSON-lines logs with rotation.
- ☑ Licence: Apache 2.0 (`LICENSE`, with `NOTICE` shipped in every release archive and the Windows installer).
  Releases up to 0.1.1 were MIT. A test keeps `LICENSE`, `Cargo.toml` and the F-Droid recipe in step.

## Deliverables
- ☑ Source in a Git repository · ☑ README with install steps and screenshots · ☑ this checklist ·
  ☑ automated tests (96 server, 55 Android) · ☑ OpenAPI documentation (`docs/openapi.json`, `/api/docs`).
