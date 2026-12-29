"""Tests for site/build.py's release handling. Run with: python3 -m unittest discover -s site"""
import json
import re
import tempfile
import unittest
from pathlib import Path

import build

DL = build.REPO + "/releases/download/v0.1.1/"


def release_file(data: dict) -> Path:
    f = Path(tempfile.mkdtemp()) / "release.json"
    f.write_text(json.dumps(data), encoding="utf-8")
    return f


SAMPLE = {
    "tag_name": "v0.1.1", "draft": False, "prerelease": False,
    "html_url": build.REPO + "/releases/tag/v0.1.1",
    "assets": [
        {"name": "comicscache-0.1.1-android.apk", "browser_download_url": DL + "comicscache-0.1.1-android.apk"},
        {"name": "evil.exe", "browser_download_url": "https://example.com/evil.exe"},
    ],
}

PAGE = ("{{#release}}Latest: {{version}}{{/release}}{{^release}}None yet{{/release}} "
        "[apk]({{asset:comicscache-{version}-android.apk}}) [exe]({{asset:Setup-{version}.exe}})")


class LetteringTests(unittest.TestCase):
    def test_lettering_never_matches_its_shadow(self):
        """The logo and the home page headline draw --accent-primary letters on a --shadow-color shadow."""
        css = (build.DESIGN / "css/tokens.css").read_text(encoding="utf-8")
        site = (build.STATIC / "site.css").read_text(encoding="utf-8")
        themes = {}
        for selector, body in re.findall(r"([^{}]+)\{([^}]*)\}", css):
            tokens = dict(re.findall(r"--([\w-]+):\s*([^;]+)", body))
            for theme in re.findall(r'data-theme="(\w+)"', selector):
                themes.setdefault(theme, {}).update(tokens)

        def value(theme, token):
            v = themes[theme].get(token) or themes["light"][token]
            ref = re.fullmatch(r"var\(--([\w-]+)\)", v.strip())
            return value(theme, ref[1]) if ref else v.strip().upper()

        self.assertEqual({t for t, _ in build.THEMES}, set(themes))
        for theme in themes:
            own = re.search(rf'\[data-theme="{theme}"\] :is\(\.brand,\.hero h1 em\)\{{--shadow-color:var\(--([\w-]+)\)\}}', site)
            shadow = value(theme, own[1] if own else "shadow-color")
            self.assertNotEqual(value(theme, "accent-primary"), shadow, theme)


class ReleaseTests(unittest.TestCase):
    def test_reads_version_and_assets(self):
        rel = build.load_release(release_file(SAMPLE))
        self.assertEqual(rel.version, "0.1.1")
        self.assertEqual(rel.assets["comicscache-0.1.1-android.apk"], DL + "comicscache-0.1.1-android.apk")
        self.assertNotIn("evil.exe", rel.assets)  # only links on this repo's releases

    def test_page_with_a_release(self):
        out = build.expand_release(PAGE, build.load_release(release_file(SAMPLE)))
        self.assertIn("Latest: 0.1.1", out)
        self.assertNotIn("None yet", out)
        self.assertIn(f"[apk]({DL}comicscache-0.1.1-android.apk)", out)
        # A file that isn't attached (yet) falls back to the latest release page.
        self.assertIn(f"[exe]({build.REPO}/releases/latest)", out)

    def test_the_apk_comes_from_the_android_repository(self):
        dl = build.ANDROID_REPO + "/releases/download/v0.2.0/comicscache-0.2.0-android.apk"
        main = {**SAMPLE, "tag_name": "v0.2.0", "assets": []}
        android = {"tag_name": "v0.2.0", "assets": [{"name": "comicscache-0.2.0-android.apk", "browser_download_url": dl}]}
        rel = build.add_android(build.load_release(release_file(main)), release_file(android))
        self.assertIn(f"[apk]({dl})", build.expand_release(PAGE, rel))
        # Not released there yet: the Android repository's releases, not this one's.
        rel = build.add_android(build.load_release(release_file(main)), release_file({"message": "Not Found"}))
        self.assertIn(f"[apk]({build.ANDROID_REPO}/releases)", build.expand_release(PAGE, rel))

    def test_page_without_a_release(self):
        for rel in (build.load_release(None), build.load_release(release_file({"message": "Not Found"})),
                    build.load_release(release_file({**SAMPLE, "draft": True}))):
            out = build.expand_release(PAGE + " {{version}}", rel)
            self.assertIn("None yet", out)
            self.assertNotIn("Latest", out)
            self.assertIn("<version>", out)
            self.assertNotIn("{{", out)


class SlideshowTests(unittest.TestCase):
    """The pictures beside the headline on the home page (see "The home page's slideshow" in site/README.md)."""

    def setUp(self):
        page = (build.CONTENT / "index.html").read_text(encoding="utf-8")
        box = re.search(r'<div class="slides".*?</p>', page, flags=re.S)[0]
        self.pictures = [dict(re.findall(r'([\w-]+)="([^"]*)"', tag), hidden=" hidden" in tag)
                         for tag in re.findall(r"<img[^>]*>", box)]
        self.captions = re.findall(r"<span[^>]*>([^<]+)</span>", box)

    def test_only_the_first_picture_loads_with_the_page(self):
        self.assertGreater(len(self.pictures), 1)
        first, *rest = self.pictures
        self.assertFalse(first["hidden"] or "loading" in first)
        for pic in rest:
            self.assertTrue(pic["hidden"] and pic["loading"] == "lazy", pic["src"])

    def test_every_picture_has_its_words(self):
        self.assertEqual(len(self.captions), len(self.pictures))
        for pic in self.pictures:
            self.assertGreater(len(pic["alt"]), 20, pic["src"])

    def test_pictures_are_all_the_size_the_page_says(self):
        """Different shapes would make the page jump when the picture changes."""
        for pic in self.pictures:
            data = (build.STATIC / pic["src"].lstrip("/")).read_bytes()
            self.assertEqual(data[8:16], b"WEBPVP8 ", pic["src"])
            size = tuple(int.from_bytes(data[at:at + 2], "little") & 0x3FFF for at in (26, 28))
            self.assertEqual(size, (int(pic["width"]), int(pic["height"])), pic["src"])
            self.assertEqual(size, (1360, 860), pic["src"])


class FontTests(unittest.TestCase):
    def test_fonts_and_icons_come_from_the_site(self):
        css = build.localise_comidex_css((build.DESIGN / "css" / "comidex.css").read_text(encoding="utf-8"))
        self.assertNotIn("fonts.googleapis.com", css)
        self.assertNotIn("unpkg.com", css)
        self.assertIn('@import url("../fonts/fonts.css");', css)
        self.assertIn('@import url("../icons/lucide.css");', css)

    def test_every_font_file_named_exists(self):
        import re
        for folder, sheet in (("fonts", "fonts.css"), ("icons", "lucide.css")):
            text = (build.ASSETS / folder / sheet).read_text(encoding="utf-8")
            names = re.findall(r"url\(['\"]?([^'\")]+)['\"]?\)", text)
            self.assertTrue(names, sheet)
            for name in names:
                self.assertTrue((build.ASSETS / folder / name).is_file(), f"{folder}/{name}")


if __name__ == "__main__":
    unittest.main()
