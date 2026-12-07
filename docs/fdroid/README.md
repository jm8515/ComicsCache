# Getting the Android app on F-Droid

F-Droid builds apps itself, from this repository's source, and signs them with its own key (or ships ours, see
"Reproducible builds" below). Everything it reads is in this repository:

| What | Where |
|---|---|
| Store listing: name, summary, description, icon, feature graphic, screenshots, changelogs | `fastlane/metadata/android/en-US/` |
| Build recipe (draft) | `docs/fdroid/app.comicscache.android.yml` |
| Check that the two agree with the app's version | `docs/fdroid/check.py` (the **Android app** workflow runs it) |

## Why the app qualifies

- Free software: the app is MIT, and its one native library, libarchive (the CBR reader), is BSD and built from
  source as a git submodule. No prebuilt binaries are used; the Gradle wrapper jar is replaced by F-Droid's own.
- Every library comes from Maven Central or Google's Maven repository and is Apache-2.0: AndroidX, Jetpack
  Compose, Kotlin coroutines and serialization, OkHttp and Coil.
- No Google Play services, Firebase, ads, analytics or crash reporting.
- The APK leaves out the dependency block that Android's build tools encrypt with a Google key
  (`dependenciesInfo` in `android/app/build.gradle.kts`).
- The app talks only to the ComicsCache server the user signs in to, which is free software they run themselves.

**Anti-features:** none apply, so the recipe declares none. The app's admin screens can manage the server's
downloader (indexers, download clients, the built-in torrent client), but the app itself only talks to the
user's own server. If F-Droid's reviewers see it differently, they add the tag in the merge request.

## Screenshots

Put PNG or JPEG screenshots in these folders, named so they sort in order (`1.png`, `2.png`, ...):

- `fastlane/metadata/android/en-US/images/phoneScreenshots/` (from a phone)
- `fastlane/metadata/android/en-US/images/sevenInchScreenshots/` (from a 7 to 8 inch tablet)
- `fastlane/metadata/android/en-US/images/tenInchScreenshots/` (from a 10 inch or larger tablet)

The **Store screenshots** workflow (`.github/workflows/screenshots.yml`, run from Actions or by a pull
request that changes it) takes them for you: it starts a ComicsCache server with the generated sample library,
whose pictures are all drawn in code, runs the app in a phone, a 7 inch and a 10 inch tablet emulator, and
keeps home, a series, a comic in the reader and a book in the text reader for each, under the run's
Artifacts. On a pull request it also commits every size that came out whole into the folders above, on that
pull request's branch, so you can look them over before merging. `docs/fdroid/screenshots.py` is the part
that drives the app.

Good ones: the home shelves, a series page, a comic open in the reader (sideways on a tablet, showing two
pages), a book in the text reader, and the reader's settings. Use your own library or the sample library the
server makes on first start, and don't show covers you aren't allowed to share.

## Version numbers

F-Droid finds new versions from the git tags (`v1.2.3`) and reads the version from the plain `versionCode` and
`versionName` lines in `android/app/build.gradle.kts`. Keep those two lines in step with `Cargo.toml`
(`1.2.3` becomes `10203`); the check fails if they differ. Each release also needs a changelog file named after
its versionCode, for example `fastlane/metadata/android/en-US/changelogs/10203.txt` (500 characters at most).

## Submitting (once)

1. Tag and publish the release the recipe names (`v0.1.1`, see [RELEASING.md](../RELEASING.md)).
2. Make an account on GitLab (gitlab.com) and fork **fdroid/fdroiddata**.
3. Copy `docs/fdroid/app.comicscache.android.yml` to `metadata/app.comicscache.android.yml` in the fork, on a new
   branch, and push it. fdroiddata's own CI builds the app with F-Droid's tools and reports any problem.
4. Open a merge request to fdroiddata and fill in its checklist. A reviewer may ask for changes; once it's merged
   the app appears on F-Droid within a few days, and new tags are picked up by themselves after that.

## Reproducible builds (later)

Once releases are signed with the project's own key ([RELEASING.md](../RELEASING.md), "The Android signing key"),
F-Droid can rebuild each version, check it matches the APK on the GitHub release byte for byte, and ship that
APK, so F-Droid and GitHub users get the same signature and can update from either. The recipe has the two lines
to add for that. The native library is built without a build ID or the build computer's folder names so that two
builds of the same source match.
