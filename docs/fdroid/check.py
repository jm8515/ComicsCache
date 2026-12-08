#!/usr/bin/env python3
"""Checks that what F-Droid reads about the Android app is complete and agrees with itself.

Run from anywhere: python3 docs/fdroid/check.py   (the Android app workflow runs it on every change)

It checks that:
- android/app/build.gradle.kts has plain versionCode and versionName lines (F-Droid reads them to find
  new versions), that they match the version in Cargo.toml (1.2.3 -> 10203, as the release workflow
  works it out), and that the recipe's UpdateCheckData patterns find them;
- the draft recipe (docs/fdroid/app.comicscache.android.yml) builds a release's tag with that release's
  versionCode, and uses the same NDK and CMake as the build files;
- the store listing in fastlane/metadata/android/en-US/ has every required file within F-Droid's limits,
  a changelog for the current versionCode, PNG/JPEG images, and only the HTML F-Droid allows;
- the recipe can be copied into fdroiddata as it is: it has no comments (F-Droid's formatter drops them, and
  fdroiddata's CI fails on any file the formatter would change), and, when F-Droid's own tools are installed
  (`fdroid` on the PATH, from the fdroidserver package), `fdroid rewritemeta` leaves it unchanged and
  `fdroid lint` finds nothing.
Exits 1 with a list of problems, or prints "F-Droid metadata OK".
"""
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
GRADLE = ROOT / "android/app/build.gradle.kts"
RECIPE = ROOT / "docs/fdroid/app.comicscache.android.yml"
LISTING = ROOT / "fastlane/metadata/android/en-US"

# From https://f-droid.org/docs/All_About_Descriptions_Graphics_and_Screenshots/
LIMITS = {"title.txt": 50, "short_description.txt": 80, "full_description.txt": 4000}
CHANGELOG_LIMIT = 500
ALLOWED_TAGS = {"a", "b", "big", "blockquote", "br", "cite", "em", "i", "li", "ol", "small", "strike",
                "strong", "sub", "sup", "tt", "u", "ul"}
SCREENSHOT_DIRS = ["phoneScreenshots", "sevenInchScreenshots", "tenInchScreenshots"]

problems = []


def problem(msg):
    problems.append(msg)


def recipe_value(text, key):
    m = re.search(rf"^\s*-?\s*{key}:\s*(.+?)\s*$", text, re.M)
    return m.group(1).strip().strip("'\"") if m else None


def image_kind(path):
    head = path.read_bytes()[:8]
    if head.startswith(b"\x89PNG\r\n\x1a\n"):
        return "png"
    if head.startswith(b"\xff\xd8\xff"):
        return "jpeg"
    return None


def png_size(path):
    data = path.read_bytes()
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


def check_version():
    gradle = GRADLE.read_text()
    recipe = RECIPE.read_text()
    cargo = (ROOT / "Cargo.toml").read_text()
    cargo_v = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.M).group(1)
    major, minor, patch = (int(x) for x in cargo_v.split("-")[0].split("."))
    want_code = major * 10000 + minor * 100 + patch

    code = re.search(r"^\s*versionCode\s*=\s*(\d+)\s*$", gradle, re.M)
    name = re.search(r'^\s*versionName\s*=\s*"([^"]+)"\s*$', gradle, re.M)
    if not code or not name:
        problem(f"{GRADLE.relative_to(ROOT)}: needs plain `versionCode = <n>` and `versionName = \"<v>\"` lines")
        return None
    code, name = int(code.group(1)), name.group(1)
    if (code, name) != (want_code, cargo_v):
        problem(f"{GRADLE.relative_to(ROOT)}: versionCode {code} / versionName {name} don't match Cargo.toml "
                f"{cargo_v} (expected {want_code} / {cargo_v})")

    # F-Droid finds new versions with UpdateCheckData: <file>|<code regex>|<file or .>|<name regex>.
    ucd = recipe_value(recipe, "UpdateCheckData")
    if not ucd:
        problem("recipe: UpdateCheckData is missing")
    else:
        file_code, ex_code, file_ver, ex_ver = ucd.split("|")
        src_code = (ROOT / file_code).read_text()
        src_ver = src_code if file_ver == "." else (ROOT / file_ver).read_text()
        mc, mv = re.search(ex_code, src_code), re.search(ex_ver, src_ver)
        if not mc or int(mc.group(1)) != code:
            problem(f"recipe: UpdateCheckData's versionCode pattern finds {mc and mc.group(1)}, not {code}")
        if not mv or mv.group(1) != name:
            problem(f"recipe: UpdateCheckData's versionName pattern finds {mv and mv.group(1)}, not {name}")

    # The recipe's build entry must describe a real release: the tag for its versionName, and the
    # versionCode the release workflow gives that version. (It may name an older release than the
    # one in the build files: F-Droid adds new versions to its own copy by itself.)
    r_name, r_code = recipe_value(recipe, "versionName"), recipe_value(recipe, "versionCode")
    if r_name and r_code:
        rmaj, rmin, rpat = (int(x) for x in r_name.split("-")[0].split("."))
        if int(r_code) != rmaj * 10000 + rmin * 100 + rpat:
            problem(f"recipe: versionCode {r_code} doesn't match versionName {r_name}")
        for key, want in [("commit", f"v{r_name}"), ("CurrentVersion", r_name), ("CurrentVersionCode", r_code)]:
            if recipe_value(recipe, key) != want:
                problem(f"recipe: {key} is {recipe_value(recipe, key)}, expected {want}")
    else:
        problem("recipe: the build entry needs versionName and versionCode")

    ndk = re.search(r'ndkVersion\s*=\s*"([^"]+)"', gradle).group(1)
    if recipe_value(recipe, "ndk") != ndk:
        problem(f"recipe: ndk is {recipe_value(recipe, 'ndk')}, but the app builds with {ndk}")
    cmake = re.search(r'version\s*=\s*"(\d+\.\d+\.\d+)"\s*$', gradle, re.M)
    if cmake and f"cmake;{cmake.group(1)}" not in recipe:
        problem(f"recipe: prebuild should install the app's CMake (cmake;{cmake.group(1)})")
    if "includeInApk = false" not in gradle:
        problem(f"{GRADLE.relative_to(ROOT)}: dependenciesInfo.includeInApk must be false (F-Droid rejects the block)")
    return code


def check_listing(code):
    for fname, limit in LIMITS.items():
        f = LISTING / fname
        if not f.exists():
            problem(f"listing: {fname} is missing")
            continue
        text = f.read_text(encoding="utf-8").strip()
        if not text:
            problem(f"listing: {fname} is empty")
        if len(text) > limit:
            problem(f"listing: {fname} is {len(text)} characters (F-Droid's limit is {limit})")

    desc = (LISTING / "full_description.txt")
    if desc.exists():
        for tag in re.findall(r"</?\s*([A-Za-z][A-Za-z0-9]*)", desc.read_text(encoding="utf-8")):
            if tag.lower() not in ALLOWED_TAGS:
                problem(f"listing: full_description.txt uses <{tag}>, which F-Droid doesn't allow")

    if code is not None:
        log = LISTING / "changelogs" / f"{code}.txt"
        if not log.exists():
            problem(f"listing: changelogs/{code}.txt (the current versionCode) is missing")
        elif len(log.read_text(encoding="utf-8").strip()) > CHANGELOG_LIMIT:
            problem(f"listing: changelogs/{code}.txt is over {CHANGELOG_LIMIT} characters")

    images = LISTING / "images"
    icon = images / "icon.png"
    if not icon.exists() or image_kind(icon) != "png":
        problem("listing: images/icon.png is missing or isn't a PNG")
    elif png_size(icon) != (512, 512):
        problem(f"listing: images/icon.png is {png_size(icon)}, expected 512x512")
    feature = images / "featureGraphic.png"
    if feature.exists() and image_kind(feature) == "png" and png_size(feature) != (1024, 500):
        problem(f"listing: images/featureGraphic.png is {png_size(feature)}, expected 1024x500")
    for d in SCREENSHOT_DIRS:
        for f in sorted((images / d).glob("*")) if (images / d).is_dir() else []:
            if f.suffix.lower() not in (".png", ".jpg", ".jpeg") or image_kind(f) is None:
                problem(f"listing: images/{d}/{f.name} isn't a PNG or JPEG")


APP_ID = RECIPE.stem


def check_recipe_format():
    """The recipe must go into fdroiddata unchanged, so it has to be in F-Droid's own format."""
    recipe = RECIPE.read_text()
    for n, line in enumerate(recipe.splitlines(), 1):
        if line.lstrip().startswith("#"):
            problem(f"recipe line {n}: comments aren't allowed (F-Droid's formatter removes them); "
                    "put notes in docs/fdroid/README.md")
    fdroid = shutil.which("fdroid")
    if not fdroid:
        print("(fdroid not installed: skipping F-Droid's own lint and formatter)")
        return
    with tempfile.TemporaryDirectory() as tmp:
        repo = pathlib.Path(tmp)
        (repo / "metadata").mkdir()
        (repo / "config").mkdir()
        copy = repo / "metadata" / RECIPE.name
        copy.write_text(recipe)
        # fdroiddata keeps its list of categories in config/categories.yml; list the recipe's own here so
        # lint judges everything else. (Both categories it uses are on f-droid.org.)
        cats = re.findall(r"^\s+-\s+(.+?)\s*$", recipe.split("Categories:", 1)[1].split("\n\n", 1)[0], re.M)
        (repo / "config" / "categories.yml").write_text("".join(f"{c}:\n  name: {c}\n" for c in cats))
        (repo / "config.yml").write_text("repo_url: https://example.invalid/repo\n")
        lint = subprocess.run([fdroid, "lint", "-f", APP_ID], cwd=repo, capture_output=True, text=True)
        for line in (lint.stdout + lint.stderr).splitlines():
            if line.startswith(APP_ID + ":"):
                problem(f"fdroid lint: {line[len(APP_ID) + 1:].strip()}")
        if lint.returncode and not any(p.startswith("fdroid lint") for p in problems):
            problem(f"fdroid lint failed: {(lint.stderr or lint.stdout).strip()[-300:]}")
        subprocess.run([fdroid, "rewritemeta", APP_ID], cwd=repo, capture_output=True, text=True)
        if copy.read_text() != recipe:
            problem("recipe: `fdroid rewritemeta` would reformat it; copy the formatter's output back")


def main():
    code = check_version()
    check_listing(code)
    check_recipe_format()
    if problems:
        print("F-Droid metadata problems:")
        for p in problems:
            print(f"  - {p}")
        return 1
    shots = sum(len(list((LISTING / "images" / d).glob("*"))) for d in SCREENSHOT_DIRS
                if (LISTING / "images" / d).is_dir())
    print(f"F-Droid metadata OK (versionCode {code}, {shots} screenshot(s))")
    return 0


if __name__ == "__main__":
    sys.exit(main())
