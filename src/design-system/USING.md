# Using ComiDex in your app

Start here (people and Claude Code alike). `README.md` is the full brand book: voice, visual rules, themes, Material 3 map.

## What's in this folder

| Path | What it is |
| --- | --- |
| `css/index.css` | **Load this one file.** It imports the two below. |
| `css/tokens.css` | Every token as a CSS variable, all 8 themes (compiled from `tokens.json`). |
| `css/comidex.css` | Fonts (Google Fonts), Lucide icon font, halftones, motion, type shorthands, Material 3 type and motion bridge. |
| `tokens.json` | Source of truth for the tokens (for tools; edit the design system, not this copy). |
| `theme.js` | `initTheme()`, `setTheme(id)`, `getTheme()`, `THEMES` list. Remembers the choice. |
| `components/src/` | React component sources (`.jsx`): Button, IconButton, Icon, Badge, ComicCover, ProgressBar, SpeechBubble, Tag, Dialog, Toast, Tooltip, Checkbox, Input, Select, Switch, Tabs. |
| `components/docs/` | One usage note per component. |
| `components/index.d.ts` | Props for every component (TypeScript types, also good docs). |
| `components/comidex.umd.js` | Prebuilt components for a no-build page: needs React 18 on `window`; exposes `window.ComiDexDesignSystem_31e905`. |
| `preview/themes.html` | Open through a local server (`npx serve .`) to see all 8 themes. |

Note: `README.md` was written for the hosted design system, so its INDEX mentions `styles.css` and `tokens/`. In this folder those are `css/index.css` and `css/tokens.css`.

## Setup in 3 steps

1. Copy this folder into the app, e.g. `src/design-system/`.
2. Load the CSS once, globally:
   - Plain HTML: `<link rel="stylesheet" href="design-system/css/index.css">`
   - React / Vite / Next: `import './design-system/css/index.css';` in the entry file
3. Call `initTheme()` at startup and give the user a picker that calls `setTheme(id)`.

## Themes

`light`, `dark` (Noir), `steel`, `bolt`, `knight`, `wildcard`, `tycoon`, `sovereign`, `quartet`, `webslinger`, `snikt`, `devourer`, `sentinel`, `hardboiled` (`carnival` was replaced by `hardboiled`; `theme.js` moves a saved choice over). Set on `<html data-theme="…">`, or on any wrapper element to theme one region.

## Rules for styling (in priority order)

1. Material 3 roles: `--md-sys-color-*`, `--md-sys-shape-corner-*`, `--md-sys-elevation-level0…5`, `--md-sys-typescale-*`.
2. ComiDex semantics: `--surface-page`, `--surface-card`, `--text-primary`, `--accent-primary`, `--border-ink`, `--shadow-pop`, `--space-*`, `--font-display` / `--font-body` / `--font-mono`.
3. Never raw hex values, and never the ramp names (`--pow-red-500`, `--ink-900`), which change meaning per theme.

Look: thick ink borders (`--border-base`, 3px), hard offset shadows (no blur), near-square corners, Bangers uppercase for headlines and buttons, Archivo for body text, Space Mono for numbers and paths.

## Paste into the app's CLAUDE.md

```
## Design system
All styling uses ComiDex, in src/design-system/ (read USING.md, then README.md).
- Load css/index.css globally; call initTheme() from theme.js at startup.
- Use --md-sys-* roles first, then ComiDex semantic tokens. No hard-coded colors,
  fonts, radii or shadows; never the ramp tokens (--pow-red-*, --ink-*).
- Prefer the components in components/src/ (React) and match their look elsewhere.
- Themes switch via data-theme on <html>; every screen must work in all 8.
- Don't edit files inside src/design-system/; changes go to the design system itself.
```

## Prompt for Claude Code

```
I added my design system at src/design-system/. Read USING.md and README.md there.
Restyle this app to use it: load css/index.css globally, replace hard-coded colors,
fonts, radii and shadows with its tokens, use its components where they fit, and add
a theme picker (theme.js) offering all 8 themes. Don't change what the app does,
only how it looks. Add the CLAUDE.md section from USING.md. Show me the plan first.
```
