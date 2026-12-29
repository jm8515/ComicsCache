# The ComicsCache website

This folder is the website at <https://comicscache.app>: the home page, the Download page and the wiki, which is
where all of ComicsCache's help lives. The program's Help buttons open pages here (see `src/help.rs`).

It's built by `build.py`, a small Python 3 script with no dependencies, and styled with the ComiDex design system
from `src/design-system/` (copied in at build time, never edited here).

```sh
python3 site/build.py              # builds site/public, the real site
python3 site/build.py --preview    # links end in index.html, so you can open site/public/index.html from disk
gh api repos/jm8515/ComicsCache/releases/latest > release.json
python3 site/build.py --release release.json   # the Download page names that release and links to its files
python3 -m unittest discover -s site           # tests for the builder
python3 site/check_slideshow.py --out shots    # tries the home page's slideshow in Chrome (after a build)
```

The build stops with a list if any page links to a page or picture that doesn't exist.

### The latest release on the Download page

The Download page is built with the newest published release, read from GitHub when the site is built. In a page:

- `{{version}}` is its version, like `0.1.1` (`<version>` when none is published yet).
- `{{asset:comicscache-{version}-android.apk}}` is the download link of that file; while the file isn't attached
  yet it falls back to the latest release page. The APK comes from the Android repository's release.
- `{{#release}}…{{/release}}` shows only when a release is out, and `{{^release}}…{{/release}}` only when none is.

## Publishing

`.github/workflows/site.yml` builds the site on every pull request that changes it (and uploads a preview you can
download), and publishes it with GitHub Pages when the change is merged into `main`. One-time setup on GitHub:
**Settings › Pages › Source: GitHub Actions**, then set the custom domain to `comicscache.app` and tick
**Enforce HTTPS** once the certificate is ready.

Publishing a release also rebuilds the site from `main` (and so does the Windows installer workflow once it has
attached the setup file), so the Download page names the new version without anything else to do. A new release in
the Android repository is picked up by the daily rebuild. To rebuild by
hand: **Actions › Website › Run workflow** on `main`.

## Adding or editing a page

Pages are in `content/`. A file's place in the folder is its address: `content/wiki/sabnzbd.md` is
`/wiki/sabnzbd/`, and `content/download/index.md` is `/download/`. Each page starts with a small header:

```
---
title: SABnzbd
group: Download clients
order: 5
summary: One sentence that shows under the title and in search results.
---
```

`group` and `order` are only for wiki pages: they decide where the page goes in the wiki's sidebar and on the wiki
front page. The groups are listed in `GROUPS` at the top of `build.py`.

What you can write in a page:

- Headings (`##`, `###`), paragraphs, **bold**, *italic*, `code`, [links](/wiki/) and pictures (`![what it shows](/img/wiki/x.png)`).
- Numbered lists become yellow numbered steps. Indent a picture, a paragraph or a code block by 3 spaces to keep
  it inside a step.
- Code blocks with three backticks, tables with `|`, and notes with `>`. Every code block gets a Copy button (`static/site.js`).
- A `## Troubleshooting` section turns each `###` under it into a card.
- `## Windows {#windows}` gives a heading its own anchor.
- `{{repo}}` is the GitHub address, `{{site_url}}` the site's.
- Lines that start with `<` are kept as HTML, for buttons (`class="btn"`) and the like.

### Commands for each Linux

Any Linux command whose steps differ between distros goes in a `:::distro` block, with one section for each
family: `@debian` (Debian, Ubuntu, Mint), `@rhel` (RHEL, Fedora, Rocky, Alma) and `@arch` (Arch, Manjaro,
EndeavourOS). The page shows them as tabs; the reader's pick switches every block on the page and is remembered.
A section can hold text and code. Indent the whole block by 3 spaces to keep it inside a step:

````
:::distro
@debian
```sh
sudo apt install podman git
```
@rhel
```sh
sudo dnf install podman git
```
@arch
```sh
sudo pacman -S --needed podman git
```
:::
````

The build fails if a block is missing one of the three, or if an `apt`, `dnf`, `yum`, `pacman` or `zypper` install
command is shown outside a block. Commands that are the same everywhere (`docker compose`, `systemctl`, `git`) stay
in an ordinary code block.

Pictures go in `static/img/`. Links to other pages start with `/`; the build makes them relative.

### The home page's slideshow

The pictures beside the headline are in `static/img/slides/`, and `content/index.html` lists them, with a caption for
each in the same order. To change one, or add one:

- Every picture is a WebP of 1360 × 860, so nothing on the page moves when the picture changes. That's the size of the
  picture `cargo run -- --screenshot shots/now.png` takes. Use the sample library, whose covers are drawn in code.
- Only the first one loads with the page. The others need `loading="lazy" hidden`.
- Give each its own `alt` text and a caption (`<span>`) in `.slides-text`.

`static/site.js` changes the picture every 6 seconds. Visitors can stop it, and move with the buttons, the arrow keys or
a swipe. It stays still on devices that ask for less motion, and without JavaScript the first picture shows. The Website
workflow checks all of that in Chrome (`check_slideshow.py`) and keeps pictures of the result in every theme.

If you add a page that the program links to, add its name to `PAGES` in `src/help.rs` too. A test checks that
every name there has a page here.
