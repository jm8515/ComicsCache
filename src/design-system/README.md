# ComicCollect Design System

**ComicCollect** is a self-hosted, Docker-containerized web app for organizing and reading your comic book collection. Point the container at a mounted folder (`-v ~/Comics:/comics`), it scans CBZ/CBR/PDF files, builds a browsable library (series → issues), tracks reading progress, and serves a full-screen in-browser reader.

**Sources:** none. The brief was a one-line description ("docker containerized app… web based front end… organizing and reading your comic book collection… comic book like aesthetic"). No codebase, Figma, logo, fonts or screenshots were provided — everything here is an original from-scratch system. When a real codebase exists, re-sync tokens and the UI kit against it.

**Products / surfaces:** one — the ComicCollect web app (library, series detail, reader, settings).

---
## CONTENT FUNDAMENTALS
- **Voice:** a friendly comic-shop clerk who knows the filesystem. Plain, helpful, specific; comic flavor lives at the edges (empty states, celebrations, headlines), never in errors or settings help.
- **Person:** address the user as **you** ("your longbox", "your library folders"). The app refers to itself as **ComicCollect** in third person, never "I" — except inside SpeechBubble moments, where a character voice is allowed.
- **Casing:** Display headlines, buttons, tabs, toast titles → UPPERCASE (Bangers renders all caps anyway). Body, hints, labels-in-sentences → sentence case. Micro-labels (form labels, badges) → uppercase with wide tracking.
- **Numbers & paths:** always concrete. "38 new issues", "Page 14 of 22", "/comics/Halftone/Night Courier/004.cbz". Issue numbers use `#` ("Night Courier #4"). Use Space Mono for these.
- **Punctuation:** exclamation marks allowed in celebrations only ("Scan complete!", "Series complete!"). Ellipsis for in-progress ("Scanning…"). Em dashes for clarifications.
- **Emoji:** never. Onomatopoeia (POW, ZAP) only as rare decorative badges — not in functional copy.
- **Vocabulary:** library = *longbox* in headlines is fine; *issue*, *series*, *collection*, *want list*, *scan*, *spread*. Avoid tech jargon in UI except Docker-specific hints in Settings.
- **Examples:** "CONTINUE READING" · "SCAN LIBRARY" · "Your longbox is empty! Point ComicCollect at a folder." · "Can’t open mothwing-03.cbr — the file looks damaged." · "Mount it as a Docker volume first, e.g. -v ~/Comics:/comics".

## VISUAL FOUNDATIONS
- **Concept:** a printed comic page — newsprint paper, black ink linework, four-color process inks (red, yellow, cyan, magenta), halftone dots.
- **Color:** paper neutrals for surfaces (`--paper-50/100/200`), ink black for text and every border. Pow Red = primary action (one per view). Zap Yellow = selection/active/highlight (active nav, active tab, focused input tint, progress fill, dialog title strip). Process Cyan = info + placeholder art. Magenta/green are supporting. Reader is the only dark surface (`--reader-*`).
- **Type:** Bangers (display: headlines, buttons, tabs, toast titles — uppercase, +.03em). Archivo (body/UI, 400–800). Space Mono (meta: issue #, page counts, paths). Comic Neue bold uppercase (lettering: bubbles, captions, tooltips only).
- **Spacing:** 4px base with a 2px half-step (`--space-1…12`). Page padding 28px; cover grid gaps 24–28px; panel gutters 8px.
- **Borders:** thick and black — 3px default, 2px on small chips/rows, 4px on dialogs. Borders are the primary separator; hairline gray dividers only inside lists (`--border-soft`).
- **Corners:** near-square. 3px default, 6px for folder-tab tops, pills for tags/switches, 28px only for speech bubbles. Covers are 0-radius.
- **Shadows:** hard offset, zero blur, ink colored (`--shadow-pop*`: 2/4/6/10px). No soft drop shadows anywhere except the dark reader page (`--shadow-reader`). No inner shadows.
- **Backgrounds:** flat paper. Halftone dot pattern (CSS radial-gradient, `--halftone-*`) on feature areas: Continue Reading banner, dialog overlay, placeholder covers. Speed-lines (`--speed-lines`) for celebratory moments. No gradients as fills, no full-bleed photos, no blur.
- **Imagery:** the user's own cover art is the hero — full color, unfiltered, 2:3, framed with a 3px ink border and pop shadow. Placeholders are flat process-ink blocks with halftone + Bangers title.
- **Hover:** elements "lift" — translate(-2px,-2px) and shadow grows (4→6px); covers also tilt −1°. Ghost items get an 8% ink wash. Nav items invert to yellow.
- **Press:** elements "slam" into the page — translate(+3px) and shadow collapses to 1px.
- **Focus:** inputs tint yellow-100 and gain a 2px pop shadow.
- **Motion:** quick and springy — `--ease-pop` overshoot, 120ms (press/hover), 200ms (toggles), 320ms max (progress). No long fades, no parallax.
- **Transparency/blur:** only the modal overlay (72% ink + halftone) and reader chrome bars (92% reader-bg). No backdrop-blur.
- **Layout:** fixed 240px ink sidebar + 64px paper top bar; content scrolls. Reader is a fixed full-screen layer with auto-hide chrome (tap page to toggle).
- **Cards/panels:** paper-50 fill, 3px ink border, `--shadow-pop`, 22px padding, radius 0. Section headings sit on a 3px ink underline.
- **Dark theme (Noir):** set `data-theme="dark"` (or `"noir"`) on `<html>` (`tokens/theme-dark.css`). Black-and-white film-noir treatment: near-black surfaces, stark white text + borders, grey hard shadows. Blood red (`--accent-primary`) is the ONLY hue left — yellow becomes bone white (selection reads as a stark inversion), cyan/magenta/green collapse to greys, so placeholder covers render monochrome. Yellow fills always take `--text-on-yellow` (ink). Speech bubbles stay paper + ink. Components must use semantic tokens (`--text-primary`, `--surface-inverse`, `--shadow-color`), never raw `--ink-900`/`--paper-50` for themeable surfaces.

## ICONOGRAPHY
- **System:** [Lucide](https://lucide.dev) via the `lucide-static` icon font (CDN, pinned 0.460.0; imported in `tokens/icons.css`). Usage: `<i class="icon-book-open"></i>` or `<Icon name="book-open" />`. **Substitution flag:** no brand icon set was provided; Lucide's 2px rounded stroke pairs with the thick ink linework.
- **Sizes:** 16 (meta/chips), 18–20 (buttons, inputs), 24–28 (nav, reader).
- **Color:** always `currentColor` — icons inherit ink/paper; never multicolor.
- **Common glyphs:** library, book-open, book-marked, layers, bookmark, search, scan-line, folder-open, settings, layout-grid, list, chevron-left/right, maximize, refresh-cw, check, x.
- **No emoji, no unicode-as-icon** (except ← → in keyboard hints). No PNG icons.
- **Logo:** none provided. The wordmark is plain type — "COMICCOLLECT" in Bangers, yellow on ink with a red offset shadow (or ink on yellow halftone). No drawn mark; replace if a real logo arrives.

## THEMES
Fourteen themes, all driven by the same tokens: set `data-theme` on `<html>` (or any wrapper) and every component and `--md-sys-color-*` role recolors.

| id | name | mode | primary action | selection (secondary-container) | tertiary |
| --- | --- | --- | --- | --- | --- |
| `light` | Light | paper | Pow Red | Zap Yellow | Process Cyan |
| `dark` | Noir | ink | Blood red | Bone white | Grey |
| `steel` | Steel | paper | Crest red `#C8102E` | Crest yellow `#FFCC00` | Sky blue `#0B4EA2`; navy ink and sidebar |
| `bolt` | Bolt | paper | Scarlet `#B3121B` | Lightning gold `#FFC20E` | Maroon `#7A0A10`; red sidebar |
| `knight` | Knight | ink | Signal gold `#F2C230` (ink text) | Cowl grey `#BFC7D2` | Slate blue `#7D8DA6` |
| `wildcard` | Wildcard | ink | Suit purple `#8E3FD6` | Acid green `#8EE05F` | Flower orange `#F7931E` |
| `tycoon` | Tycoon | ink | Armor green `#1F7A33` | Armor violet `#C9A8E8` | Royal purple `#8A5CC7` |
| `sovereign` | Sovereign | ink | Cloak green `#4CAF5C` (ink text) | Armor steel `#AEB8C2` | Clasp gold `#C9A227`; green-black page |
| `quartet` | Quartet | paper | Team blue `#1E5BB8` | Cosmic sky `#A9D2FF` | Flame orange `#B8501A`; cool white page, navy sidebar |
| `webslinger` | Webslinger | paper | Suit blue `#1A47A8` | Suit red `#FF7A7A` | Web red `#C8102E`; navy sidebar |
| `snikt` | Snikt | ink | Mask yellow `#FFC72C` (ink text) | Suit blue `#6FA0FF` | Claw silver `#B8BFC8`; blue-black page |
| `devourer` | Devourer | ink | Cosmic blue `#5B8CFF` (ink text) | Helmet magenta `#E58CE5` | Armor violet `#A47BE0`; deep-space page |
| `sentinel` | Sentinel | ink | Shield red `#FF5A5F` (ink text) | Star white `#E9EEF5` | Shield blue `#6F9BFF`; navy page |
| `hardboiled` | Hardboiled | ink | Stark white `#FFFFFF` (black text) | Spot red `#E10600` (white text) | Grey `#BDBDBD`; pure black page, white ink and white hard shadows |

- The `pow-red-*`, `zap-yellow-*` and `process-cyan-*` ramps are re-filled per theme from that theme's primary, secondary and tertiary, so the names mean *role ramps* outside Light. New code should use the semantic or M3 tokens, never the ramp names.
- Text on primary flips per theme (`text-on-accent`: white, or ink in Knight); text on selection is `text-on-yellow` (ink in every theme).
- Every on-role pair passes 4.5:1 in every theme. Known gap, shared with Noir: in the ink themes `text-inverse` is for `surface-inverse` only; text on the sidebar uses `paper-50`.
- Paper themes keep ink hard shadows; ink themes use a muted light shadow, like Noir.

## MATERIAL 3
ComiDex fits inside Material Design 3: every M3 system token is defined with brand values, so M3 components (Material Web, or anything that reads `--md-sys-*`) render as ComiDex without per-component styling. See `components/Material3/` for the full map and its live card.
- **Colour roles** (`--md-sys-color-*`, Light and Noir): primary = Pow Red; secondary-container = Zap Yellow (M3 puts it on the active nav indicator, selected chips and tonal buttons, exactly where ComiDex uses yellow); tertiary = Process Cyan (700 step so white text passes); error = Pow Red; surface = the page; surface-container-low = cards; surface-container-highest = sunken wells and filled fields; outline = the ink line. Every on-role pair passes 4.5:1 in both themes.
- **Shape** (`--md-sys-shape-corner-*`): none 0 · extra-small 3px · small 6px · medium 12px · large 12px · extra-large 28px · full 999px. Cards and dialogs stay at `none`.
- **Elevation** (`--md-sys-elevation-level0…5`): the hard offset shadows, 0 / 2 / 4 / 6 / 8 / 10px. No surface tint.
- **State layers** (`--md-sys-state-*`): hover .08, focus .10, pressed .10, dragged .16; disabled .12 container / .38 content. Lift and slam motions stay on top.
- **Type** (styles `display-large` … `label-small`, and `--md-sys-typescale-*` in `components/bundle.css`): display, headline and label-large are Bangers uppercase; title, body and label-medium/small are Archivo. Display sizes run larger than stock M3.
- **Motion** (`--md-sys-motion-*` in `components/bundle.css`): M3 names, brand timing: nothing over 320ms, emphasized easing = `--ease-pop`.
- **Rule:** in new code, reach for the M3 role first (`--md-sys-color-on-surface-variant`), then the brand semantic (`--text-secondary`), never the raw ramp (`--ink-600`).

---
## INDEX
- `styles.css` — entry point (@imports only)
- `tokens.json` — every color (Light and Noir themes), type style, spacing, radius, shadow, border and size token; `tokens.css` is compiled from it, and `components/bundle.css` holds the rest (halftones, speed-lines, motion, `--type-*` shorthands, fonts and icon-font imports)
- `tokens/` — `fonts.css`, `colors.css`, `typography.css`, `spacing.css`, `effects.css`, `icons.css`, `theme-dark.css`
- `guidelines/` — foundation specimen cards (Colors, Type, Spacing); the Brand cards are now `components/Wordmark/preview.html` and `components/Icon/preview.html`
- `components/` — React primitives: each in `components/<Comp>/` (`README.md` usage note, `<Comp>.d.ts`, `preview.html`); sources in `components/<group>/<Comp>.jsx`; compiled `components/bundle.js`, types `components/index.d.ts`
- `ui_kits/web-app/` — click-through ComicCollect web app (`index.html`; `dark.html` = dark theme; moon/sun toggle in top bar)
- `components/Cover/preview.html` — homepage tile · `assets/notes/SKILL.from-standalone.md` — agent skill entry
- `assets/` — none yet (no logo or imagery supplied)

## Components
- **core:** Icon
- **actions:** Button, IconButton
- **forms:** Input, Select, Checkbox, Switch
- **display:** Badge, Tag, ProgressBar, SpeechBubble, ComicCover
- **navigation:** Tabs
- **feedback:** Dialog, Toast, Tooltip
- **foundations:** Material3 (M3 token map, showcase card), Themes (all of them side by side)

### Intentional additions
- **Icon** — wrapper over the Lucide font so components share one glyph API.
- **ComicCover** — the core library unit; every screen uses it.
- **SpeechBubble** — brand lettering element for empty states/onboarding.
- **ProgressBar** — reading/scan progress is central to the product.

## UI kits
- **ComicCollect web app** — `ui_kits/web-app/index.html`: Library, Series, Reader, Settings.

## Font substitutions
All fonts load from Google Fonts (no files supplied): Bangers, Archivo, Comic Neue, Space Mono.
