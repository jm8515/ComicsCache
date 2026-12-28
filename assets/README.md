# Fonts and icons

ComicsCache builds the ComiDex design system's fonts and icons into the program, so they show without an internet
connection and when a browser blocks Google Fonts or unpkg (uBlock Origin, Brave Shields, Helium, Edge's Strict
tracking prevention). Nothing is installed into Windows or Linux.

- `fonts/` – Bangers, Archivo, Comic Neue and Space Mono as woff2, with `fonts.css`. The built-in web pages serve
  them at `/design-system/fonts/`, and `site/build.py` copies them into the website.
- `icons/` – the Lucide icon font (`lucide.css`, `lucide.woff2`), served at `/design-system/icons/`.
- `desktop-fonts/` – TrueType copies of Archivo (Regular, and SemiBold for small button labels), Bangers and Space Mono for
  the desktop window (egui reads TTF, not woff2, and never uses the fonts installed in the system). The Android app
  carries the same Archivo SemiBold as `app/src/main/res/font/archivo_semibold.ttf` in its own repository.
- `FONT-LICENSES.txt` – every licence, shipped next to the program by the installer and the release archives.

`src/design-system/css/comidex.css` still names Google Fonts and unpkg; it isn't edited here (see CLAUDE.md).
Instead the server (`localise_comidex_css` in `src/server/web.rs`) and the site builder point its two `@import`s at
these copies, and tests fail if the design system changes those lines.

## Updating

The woff2 files and `fonts.css` come from the same Google Fonts address `comidex.css` imports, fetched with a
current Chrome user agent, with each `url()` renamed to a local file. The TTFs come from that address fetched
with an old user agent (`Mozilla/4.0`), which makes Google return TrueType. The Lucide files are
`lucide-static@0.460.0/font/` from unpkg, with the `@font-face` reduced to the woff2 file.

All fonts are under the SIL Open Font License 1.1 and Lucide under the ISC License; both allow bundling them with
an MIT program.
