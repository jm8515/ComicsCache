#!/usr/bin/env python3
"""Builds the ComicsCache website (https://comicscache.app) from site/content into site/public.

No dependencies beyond Python 3.9+. Run it from anywhere:

    python3 site/build.py                 # builds site/public for the real site
    python3 site/build.py --preview       # links end in index.html, so the pages open from disk
    python3 site/build.py --out /tmp/x    # build somewhere else

Pages are Markdown files with a small header (front matter). See site/README.md for how to add or edit a
page. The build fails if a page links to another page or picture that doesn't exist.
"""

from __future__ import annotations

import argparse
import html
import json
import os
import re
import shutil
import sys
from dataclasses import dataclass, field
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
CONTENT = SITE / "content"
STATIC = SITE / "static"
DESIGN = ROOT / "src" / "design-system"
ASSETS = ROOT / "assets"

SITE_URL = "https://comicscache.app"
REPO = "https://github.com/jm8515/ComicsCache"
ANDROID_REPO = "https://github.com/jm8515/ComicsCache-Android"
DOCKER_REPO = "https://github.com/jm8515/ComicsCache-docker"
# Wiki groups, in the order the sidebar shows them.
GROUPS = ["Install", "Start here", "Finding comics", "Download clients", "Other help"]
# The links in the top bar: (path, label).
NAV = [("/", "Home"), ("/download/", "Download"), ("/wiki/docker/", "Docker & Podman"), ("/wiki/", "Wiki")]
# Linux commands are shown for these three families, as tabs (see "Commands for each Linux" in site/README.md).
DISTROS = [
    ("debian", "Debian-based", "Debian, Ubuntu, Linux Mint, Pop!_OS, Raspberry Pi OS"),
    ("rhel", "RHEL-based", "RHEL, Fedora, Rocky Linux, AlmaLinux, CentOS Stream"),
    ("arch", "Arch-based", "Arch Linux, Manjaro, EndeavourOS, CachyOS"),
]
THEMES = [("light", "Light"), ("dark", "Noir"), ("steel", "Steel"), ("bolt", "Bolt"), ("knight", "Knight"),
          ("wildcard", "Wildcard"), ("tycoon", "Tycoon"),
          ("sovereign", "Sovereign"), ("quartet", "Quartet"), ("webslinger", "Webslinger"), ("snikt", "Snikt"),
          ("devourer", "Devourer"), ("sentinel", "Sentinel"), ("hardboiled", "Hardboiled")]


# ── Markdown ─────────────────────────────────────────────────────────────────────────────────────
# A small Markdown reader for the pages on this site: headings, paragraphs, numbered and bulleted lists
# (with indented pictures, paragraphs and code inside an item), fenced code, tables, quotes, pictures,
# links, **bold**, *italic*, `code`, raw HTML blocks (lines starting with "<"), and ":::distro" blocks that
# show a command for each Linux family as tabs.

def inline(text: str) -> str:
    codes: list[str] = []

    def keep_code(m: re.Match) -> str:
        codes.append(f"<code>{html.escape(m.group(1))}</code>")
        return f"\x00{len(codes) - 1}\x00"

    text = re.sub(r"`([^`]+)`", keep_code, text)
    text = html.escape(text, quote=False)
    text = re.sub(r"!\[([^\]]*)\]\(([^)\s]+)\)", lambda m: f'<img src="{m.group(2)}" alt="{html.escape(m.group(1))}" loading="lazy">', text)

    def link(m: re.Match) -> str:
        label, href = m.group(1), m.group(2)
        ext = href.startswith("http://") or href.startswith("https://")
        extra = ' rel="noopener"' if ext else ""
        return f'<a href="{href}"{extra}>{label}</a>'

    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link, text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", text)
    return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], text)


def slugify(text: str) -> str:
    text = re.sub(r"<[^>]+>", "", text).lower()
    return re.sub(r"[^a-z0-9]+", "-", text).strip("-")


LIST_RE = re.compile(r"^(\s*)(\d+\.|[-*])\s+(.*)$")


def markdown(src: str) -> str:
    lines = src.replace("\t", "    ").split("\n")
    out: list[str] = []
    i = 0
    n = len(lines)

    while i < n:
        line = lines[i]
        s = line.strip()
        if not s:
            i += 1
            continue
        if s == ":::distro":
            sections: dict[str, list[str]] = {}
            cur = None
            i += 1
            while i < n and lines[i].strip() != ":::":
                m = re.fullmatch(r"@([a-z]+)", lines[i].strip())
                if m:
                    cur = m.group(1)
                    if cur not in dict((d[0], d) for d in DISTROS) or cur in sections:
                        raise ValueError(f"unknown or repeated distro @{cur}")
                    sections[cur] = []
                elif cur:
                    sections[cur].append(lines[i])
                elif lines[i].strip():
                    raise ValueError(":::distro text must come after @debian, @rhel or @arch")
                i += 1
            if i >= n:
                raise ValueError(":::distro block has no closing :::")
            i += 1
            out.append(distro_tabs(sections))
            continue
        if s.startswith("```"):
            lang = s[3:].strip()
            body = []
            i += 1
            while i < n and not lines[i].strip().startswith("```"):
                body.append(lines[i])
                i += 1
            i += 1
            cls = f' class="lang-{html.escape(lang)}"' if lang else ""
            out.append(f"<pre><code{cls}>{html.escape(chr(10).join(body))}</code></pre>")
            continue
        m = re.match(r"^(#{1,4})\s+(.*)$", s)
        if m:
            level = len(m.group(1))
            raw, anchor = m.group(2), None
            a = re.search(r"\s*\{#([a-z0-9-]+)\}$", raw)  # "## Windows {#windows}" sets the anchor
            if a:
                raw, anchor = raw[: a.start()], a.group(1)
            text = inline(raw)
            out.append(f'<h{level} id="{anchor or slugify(text)}">{text}</h{level}>')
            i += 1
            continue
        if s.startswith("<"):
            block = []
            while i < n and lines[i].strip():
                block.append(lines[i])
                i += 1
            out.append("\n".join(block))
            continue
        if s.startswith("|"):
            rows = []
            while i < n and lines[i].strip().startswith("|"):
                rows.append([c.strip() for c in lines[i].strip().strip("|").split("|")])
                i += 1
            head, body = rows[0], [r for r in rows[1:] if not all(re.fullmatch(r":?-+:?", c) for c in r)]
            t = ["<div class=\"table\"><table><thead><tr>"] + [f"<th>{inline(c)}</th>" for c in head] + ["</tr></thead><tbody>"]
            for r in body:
                t.append("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>")
            t.append("</tbody></table></div>")
            out.append("".join(t))
            continue
        if s.startswith(">"):
            block = []
            while i < n and lines[i].strip().startswith(">"):
                block.append(lines[i].strip()[1:].lstrip())
                i += 1
            out.append(f'<aside class="note">{markdown(chr(10).join(block))}</aside>')
            continue
        if LIST_RE.match(line):
            ordered = LIST_RE.match(line).group(2)[0].isdigit()
            items: list[list[str]] = []
            while i < n:
                cur = lines[i]
                m = LIST_RE.match(cur)
                if m and len(m.group(1)) == 0 and m.group(2)[0].isdigit() == ordered:
                    items.append([m.group(3)])
                    i += 1
                elif not cur.strip() and i + 1 < n and (nm := LIST_RE.match(lines[i + 1])) and len(nm.group(1)) == 0 and nm.group(2)[0].isdigit() == ordered:
                    i += 1  # a blank line between two items of the same list
                elif cur.startswith("   ") or cur.startswith("  -") or (not cur.strip() and i + 1 < n and lines[i + 1].startswith("   ")):
                    items[-1].append(cur[3:] if cur.startswith("   ") else cur.strip())
                    i += 1
                else:
                    break
            tag = "ol" if ordered else "ul"
            cls = ' class="steps"' if ordered else ""
            parts = [f"<{tag}{cls}>"]
            for it in items:
                first, rest = it[0], "\n".join(it[1:]).strip("\n")
                inner = f"<p>{inline(first)}</p>" + (markdown(rest) if rest else "")
                parts.append(f"<li>{inner}</li>")
            parts.append(f"</{tag}>")
            out.append("".join(parts))
            continue
        para = []
        while i < n and lines[i].strip() and not re.match(r"^(#{1,4}\s|```|<|\||>|:::)", lines[i].strip()) and not LIST_RE.match(lines[i]):
            para.append(lines[i].strip())
            i += 1
        text = " ".join(para)
        if re.fullmatch(r"!\[[^\]]*\]\([^)\s]+\)", text):
            out.append(f'<figure>{inline(text)}</figure>')
        else:
            out.append(f"<p>{inline(text)}</p>")
    return "\n".join(out)


def distro_tabs(sections: dict[str, list[str]]) -> str:
    """A command (or a few steps) for each Linux family. Without JavaScript all three show one after another;
    site/static/site.js turns them into tabs and remembers the reader's pick."""
    missing = [d[0] for d in DISTROS if d[0] not in sections]
    if missing:
        raise ValueError(":::distro block is missing " + ", ".join("@" + m for m in missing))
    tabs = "".join(
        f'<button type="button" role="tab" id="tab-{{n}}-{key}" data-distro="{key}" title="{html.escape(examples)}">{label}</button>'
        for key, label, examples in DISTROS)
    panels = "".join(
        f'<section class="distro" role="tabpanel" data-distro="{key}" aria-labelledby="tab-{{n}}-{key}">'
        f'<p class="distro-for"><strong>{label}:</strong> {html.escape(examples)}</p>{markdown(chr(10).join(sections[key]))}</section>'
        for key, label, examples in DISTROS)
    return f'<div class="distros"><div class="distro-tabs" role="tablist" aria-label="Linux distribution" hidden>{tabs}</div>{panels}</div>'


PACKAGE_MANAGERS = re.compile(r"\b(apt|apt-get|dnf|yum|pacman|zypper)\s+(install|-S)")


def number_distro_blocks(doc: str) -> str:
    """Gives every tab group on a page its own ids, and fails the build if a package-manager command is shown
    outside one (a Linux command must be shown for Debian-, RHEL- and Arch-based systems)."""
    outside = re.sub(r'<div class="distros">.*?</section></div>', "", doc, flags=re.S)
    for code in re.findall(r"<pre>(.*?)</pre>", outside, flags=re.S):
        if PACKAGE_MANAGERS.search(html.unescape(code)):
            raise ValueError("a package install command is shown outside a :::distro block:\n" + html.unescape(code)[:200])
    count = iter(range(1, 10_000))
    return re.sub(r'<div class="distros">.*?</section></div>',
                  lambda m: m.group(0).replace("{n}", str(next(count))), doc, flags=re.S)


def troubleshooting_cards(body: str) -> str:
    """Puts every h3 under a "Troubleshooting" h2 into its own card."""
    m = re.search(r'<h2 id="troubleshooting">.*?</h2>', body)
    if not m:
        return body
    head, tail = body[: m.end()], body[m.end():]
    nxt = re.search(r"<h2 ", tail)
    section, after = (tail[: nxt.start()], tail[nxt.start():]) if nxt else (tail, "")
    chunks = re.split(r"(?=<h3 )", section)
    cards = [c if not c.startswith("<h3 ") else f'<div class="trouble">{c}</div>' for c in chunks]
    return head + "".join(cards) + after


# ── Pages ────────────────────────────────────────────────────────────────────────────────────────

@dataclass
class Page:
    src: Path
    url: str  # "/", "/download/", "/wiki/sabnzbd/"
    meta: dict = field(default_factory=dict)
    body: str = ""

    @property
    def title(self) -> str:
        return self.meta.get("title", "ComicsCache")

    @property
    def is_wiki(self) -> bool:
        return self.url.startswith("/wiki/") and self.url != "/wiki/"


def read_page(path: Path) -> Page:
    text = path.read_text(encoding="utf-8")
    meta: dict = {}
    if text.startswith("---\n"):
        head, text = text[4:].split("\n---\n", 1)
        for line in head.splitlines():
            if ":" in line:
                k, v = line.split(":", 1)
                meta[k.strip()] = v.strip()
    rel = path.relative_to(CONTENT).with_suffix("")
    parts = list(rel.parts)
    if parts[-1] == "index":
        parts = parts[:-1]
    url = "/" + "/".join(parts) + ("/" if parts else "")
    return Page(path, url, meta, text)


# ── Release ──────────────────────────────────────────────────────────────────────────────────────
# The Download page names the newest release and links straight to its files. The website workflow saves
# GitHub's "latest release" answer as JSON and passes it with --release; without it (or with no release
# published yet) the page says so and points at the Releases page instead. The Android app is released from its own
# repository with the same version; --android-release passes that repository's answer.
#   {{version}}              the newest version, like 0.1.1 ("<version>" when there's no release)
#   {{asset:NAME}}           the download link of the file NAME (NAME may use {version}); the latest
#                            release page when that file isn't attached (yet)
#   {{#release}}…{{/release}}  kept only when a release is out; {{^release}}…{{/release}} only when none is

@dataclass
class Release:
    version: str = ""
    url: str = ""
    assets: dict[str, str] = field(default_factory=dict)


RELEASE = Release()


def load_release(path: Path | None, repo: str = REPO) -> Release:
    if not path or not path.exists():
        return Release()
    try:
        data = json.loads(path.read_text(encoding="utf-8") or "{}")
    except json.JSONDecodeError:
        return Release()
    tag = data.get("tag_name") or ""
    if not tag or data.get("draft") or data.get("prerelease"):
        return Release()
    assets = {a["name"]: a["browser_download_url"] for a in data.get("assets", [])
              if a.get("name") and str(a.get("browser_download_url", "")).startswith(repo + "/releases/download/")}
    return Release(tag.removeprefix("v"), data.get("html_url") or f"{repo}/releases/latest", assets)


def add_android(rel: Release, path: Path | None) -> Release:
    """Adds the files of the Android repository's latest release to the main one's."""
    rel.assets.update(load_release(path, ANDROID_REPO).assets)
    return rel


def expand_release(text: str, rel: Release) -> str:
    out = rel.version != ""
    text = re.sub(r"\{\{#release\}\}(.*?)\{\{/release\}\}", lambda m: m.group(1) if out else "", text, flags=re.S)
    text = re.sub(r"\{\{\^release\}\}(.*?)\{\{/release\}\}", lambda m: "" if out else m.group(1), text, flags=re.S)

    def asset(m: re.Match) -> str:
        name = m.group(1).replace("{version}", rel.version)
        page = f"{ANDROID_REPO}/releases" if name.endswith("-android.apk") else f"{REPO}/releases/latest"
        return rel.assets.get(name, page)

    text = re.sub(r"\{\{asset:(.+?)\}\}(?!\})", asset, text)
    return text.replace("{{version}}", rel.version or "<version>")


def expand(text: str) -> str:
    text = expand_release(text, RELEASE)
    return text.replace("{{site_url}}", SITE_URL).replace("{{repo}}", REPO)\
        .replace("{{android_repo}}", ANDROID_REPO).replace("{{docker_repo}}", DOCKER_REPO)


def wiki_pages(pages: list[Page]) -> list[Page]:
    wiki = [p for p in pages if p.is_wiki]
    for p in wiki:
        if p.meta.get("group") not in GROUPS:
            sys.exit(f"{p.src}: group must be one of {GROUPS}")
    return sorted(wiki, key=lambda p: (GROUPS.index(p.meta["group"]), float(p.meta.get("order", 99)), p.title))


def wiki_sidebar(wiki: list[Page], current: str) -> str:
    out = ['<nav class="toc" aria-label="Wiki pages"><a class="toc-home" href="/wiki/">All wiki pages</a>']
    group = None
    for p in wiki:
        if p.meta["group"] != group:
            if group is not None:
                out.append("</ul>")
            group = p.meta["group"]
            out.append(f"<h4>{html.escape(group)}</h4><ul>")
        on = ' class="on" aria-current="page"' if p.url == current else ""
        out.append(f'<li><a{on} href="{p.url}">{html.escape(p.title)}</a></li>')
    out.append("</ul></nav>")
    return "".join(out)


def wiki_index(wiki: list[Page]) -> str:
    out = []
    group = None
    for p in wiki:
        if p.meta["group"] != group:
            if group is not None:
                out.append("</div>")
            group = p.meta["group"]
            out.append(f'<h2 id="{slugify(group)}">{html.escape(group)}</h2><div class="cards">')
        out.append(f'<a class="card" href="{p.url}"><b>{html.escape(p.title)}</b><span>{inline(p.meta.get("summary", ""))}</span></a>')
    out.append("</div>")
    return "".join(out)


def layout(page: Page, content: str, wide: bool = False) -> str:
    title = page.title if page.url == "/" else f"{page.title} · ComicsCache"
    desc = html.escape(page.meta.get("summary") or page.meta.get("description") or "ComicsCache: a self-hosted comic, manga and eBook library, reader and downloader.")
    nav = []
    for href, label in NAV:
        on = page.url == href or (href != "/" and page.url.startswith(href) and not (href == "/wiki/" and page.url == "/wiki/docker/"))
        nav.append(f'<a{" class=on aria-current=page" if on else ""} href="{href}">{label}</a>')
    nav.append(f'<a href="{REPO}" rel="noopener">GitHub</a>')
    themes = "".join(f'<option value="{i}">{n}</option>' for i, n in THEMES)
    canonical = SITE_URL + page.url
    return f"""<!doctype html>
<html lang="en" data-theme="light"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{html.escape(title)}</title>
<meta name="description" content="{desc}">
<link rel="canonical" href="{canonical}">
<meta property="og:title" content="{html.escape(title)}"><meta property="og:description" content="{desc}"><meta property="og:url" content="{canonical}"><meta property="og:type" content="website">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="/design-system/css/index.css">
<link rel="stylesheet" href="/site.css">
<script>try{{document.documentElement.setAttribute('data-theme',localStorage.getItem('comidex-theme')||'light')}}catch(e){{}}</script>
</head><body>
<a class="skip" href="#main">Skip to the page</a>
<header class="top"><a class="brand" href="/">ComicsCache</a>
<nav class="main" aria-label="Site">{"".join(nav)}</nav>
<label class="theme">Theme <select id="theme" aria-label="Theme">{themes}</select></label></header>
<main id="main" class="{"wide" if wide else ""}">{content}</main>
<footer class="foot"><p>ComicsCache is free and open source under the Apache 2.0 licence. <a href="{REPO}" rel="noopener">Source code on GitHub</a> · <a href="{REPO}/issues" rel="noopener">Report a problem</a> · <a href="{REPO}/edit/main/site/content/{page.src.relative_to(CONTENT).as_posix()}" rel="noopener">Edit this page</a></p></footer>
<script type="module">
import {{initTheme,setTheme,getTheme}} from '/design-system/theme.js';
initTheme();const s=document.getElementById('theme');s.value=getTheme();s.onchange=()=>setTheme(s.value);
</script>
<script src="/site.js" defer></script>
</body></html>
"""


def render(page: Page, wiki: list[Page]) -> str:
    body = expand(page.body)
    if page.src.suffix == ".html":
        return layout(page, body, wide=True)
    content = number_distro_blocks(troubleshooting_cards(markdown(body)))
    head = f"<h1>{inline(page.title)}</h1>"
    if page.meta.get("summary"):
        head += f'<p class="lede">{inline(page.meta["summary"])}</p>'
    if page.is_wiki:
        idx = wiki.index(page)
        prev_p = wiki[idx - 1] if idx > 0 else None
        next_p = wiki[idx + 1] if idx + 1 < len(wiki) else None
        pager = '<nav class="pager" aria-label="Previous and next page">'
        pager += f'<a href="{prev_p.url}">‹ {html.escape(prev_p.title)}</a>' if prev_p else "<span></span>"
        pager += f'<a href="{next_p.url}">{html.escape(next_p.title)} ›</a>' if next_p else "<span></span>"
        pager += "</nav>"
        crumbs = f'<p class="crumbs"><a href="/wiki/">Wiki</a> › {html.escape(page.meta["group"])}</p>'
        article = f'<article class="doc">{crumbs}{head}{content}{pager}</article>'
        return layout(page, f'<div class="wiki">{wiki_sidebar(wiki, page.url)}{article}</div>')
    if page.url == "/wiki/":
        content += wiki_index(wiki)
    return layout(page, f'<article class="doc">{head}{content}</article>')


# ── Links ────────────────────────────────────────────────────────────────────────────────────────

def relink(doc: str, url: str, preview: bool) -> str:
    """Turns "/path" links into relative ones, so the site works at any address (and from disk with --preview)."""
    depth = url.count("/") - 1 if url != "/" else 0
    if url.endswith(".html"):
        depth = url.count("/") - 1
    up = "../" * depth

    def fix(m: re.Match) -> str:
        attr, target = m.group(1), m.group(2)
        if target.startswith("//"):
            return m.group(0)
        path, frag = (target.split("#", 1) + [""])[:2]
        if preview and path.endswith("/"):
            path += "index.html"
        rel = (up + path.lstrip("/")) or "./"
        return f'{attr}="{rel}{"#" + frag if frag else ""}"'

    doc = re.sub(r'\b(href|src)="(/[^"]*)"', fix, doc)
    # Module imports in inline scripts
    return doc.replace("from '/design-system/", f"from '{up or './'}design-system/")


def check_links(out: Path) -> list[str]:
    bad = []
    for f in out.rglob("*.html"):
        doc = f.read_text(encoding="utf-8")
        for m in re.finditer(r'\b(?:href|src)="([^"#:]+)(?:#[^"]*)?"', doc):
            target = m.group(1)
            if not target or target.startswith("//"):
                continue
            p = (out / target.lstrip("/")) if target.startswith("/") else (f.parent / target).resolve()
            if p.is_dir():
                p = p / "index.html"
            if not p.exists():
                bad.append(f"{f.relative_to(out)} → {target}")
    return bad


def localise_comidex_css(css: str) -> str:
    """comidex.css loads its fonts from Google Fonts and its icons from unpkg, which ad and tracker blockers and
    offline use drop. Point those two @imports at the copies in assets/ instead (same as src/server/web.rs)."""
    lines = []
    for line in css.split("\n"):
        found = re.fullmatch(r'\s*@import url\("([^"]+)"\);\s*', line)
        url = found.group(1) if found else ""
        if url.startswith("https://fonts.googleapis.com/"):
            line = '@import url("../fonts/fonts.css");'
        elif url.startswith("https://unpkg.com/lucide-static@"):
            line = '@import url("../icons/lucide.css");'
        lines.append(line)
    return "\n".join(lines)


def build(out: Path, preview: bool, release: Path | None = None, android: Path | None = None) -> None:
    global RELEASE
    RELEASE = add_android(load_release(release), android)
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    shutil.copytree(STATIC, out, dirs_exist_ok=True)
    ds = out / "design-system"
    (ds / "css").mkdir(parents=True)
    for name in ("index.css", "tokens.css"):
        shutil.copy2(DESIGN / "css" / name, ds / "css" / name)
    # Fonts and icons are served from the site itself (see localise_comidex_css).
    (ds / "css" / "comidex.css").write_text(localise_comidex_css((DESIGN / "css" / "comidex.css").read_text(encoding="utf-8")), encoding="utf-8")
    for folder in ("fonts", "icons"):
        shutil.copytree(ASSETS / folder, ds / folder)
    shutil.copy2(DESIGN / "theme.js", ds / "theme.js")

    pages = [read_page(p) for p in sorted(CONTENT.rglob("*")) if p.suffix in (".md", ".html")]
    wiki = wiki_pages(pages)
    for page in pages:
        doc = render(page, wiki)
        if page.meta.get("file"):
            dest = out / page.meta["file"]
            page.url = "/" + page.meta["file"]
        else:
            dest = out / page.url.lstrip("/") / "index.html"
        dest.parent.mkdir(parents=True, exist_ok=True)
        # The 404 page is served at any address, so it keeps its links from the site's root.
        dest.write_text(doc if page.meta.get("file") else relink(doc, page.url, preview), encoding="utf-8")

    sitemap = ['<?xml version="1.0" encoding="UTF-8"?>', '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    sitemap += [f"<url><loc>{SITE_URL}{p.url}</loc></url>" for p in pages if not p.meta.get("file")]
    sitemap.append("</urlset>")
    (out / "sitemap.xml").write_text("\n".join(sitemap) + "\n", encoding="utf-8")

    bad = check_links(out)
    if bad:
        sys.exit("Broken links:\n  " + "\n  ".join(bad))
    print(f"Built {len(pages)} pages into {out}" + (f" (release {RELEASE.version})" if RELEASE.version else " (no release)"))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", type=Path, default=SITE / "public", help="where to write the site (default: site/public)")
    ap.add_argument("--preview", action="store_true", help="end links in index.html so the pages open straight from disk")
    ap.add_argument("--release", type=Path, help="GitHub's latest-release JSON, for the Download page's links")
    ap.add_argument("--android-release", type=Path, help="the same for the Android repository")
    args = ap.parse_args()
    build(args.out.resolve(), args.preview, args.release, args.android_release)


if __name__ == "__main__":
    main()
