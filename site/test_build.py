"""Tests for site/build.py's release handling. Run with: python3 -m unittest discover -s site"""
import json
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

    def test_page_without_a_release(self):
        for rel in (build.load_release(None), build.load_release(release_file({"message": "Not Found"})),
                    build.load_release(release_file({**SAMPLE, "draft": True}))):
            out = build.expand_release(PAGE + " {{version}}", rel)
            self.assertIn("None yet", out)
            self.assertNotIn("Latest", out)
            self.assertIn("<version>", out)
            self.assertNotIn("{{", out)


if __name__ == "__main__":
    unittest.main()
