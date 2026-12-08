# Getting the Android app on F-Droid

F-Droid builds apps itself, from this repository's source, and signs them with its own key (or ships ours, see
"Reproducible builds" below). Everything it reads is in this repository:

| What | Where |
|---|---|
| Store listing: name, summary, description, icon, feature graphic, screenshots, changelogs | `fastlane/metadata/android/en-US/` |
| Build recipe | `docs/fdroid/app.comicscache.android.yml` |
| Check that the two agree with the app's version | `docs/fdroid/check.py` (the **Android app** workflow runs it) |

## Why the app qualifies

- Free software: the app is Apache-2.0, and its one native library, libarchive (the CBR reader), is BSD and built from
  source as a git submodule. No prebuilt binaries are used; the Gradle wrapper jar is replaced by F-Droid's own.
- Every library comes from Maven Central or Google's Maven repository and is Apache-2.0: AndroidX, Jetpack
  Compose, Kotlin coroutines and serialization, OkHttp and Coil.
- No Google Play services, Firebase, ads, analytics or crash reporting.
- The APK leaves out the dependency block that Android's build tools encrypt with a Google key
  (`dependenciesInfo` in `android/app/build.gradle.kts`).
- The app talks only to the ComicsCache server the user signs in to, which is free software they run themselves.

## The recipe

`docs/fdroid/app.comicscache.android.yml` is the file that goes into fdroiddata as
`metadata/app.comicscache.android.yml`, copied as it is. It's kept in F-Droid's own format, with no comments,
because fdroiddata's CI fails on any file that F-Droid's formatter (`fdroid rewritemeta`) would change, and the
formatter drops comments. `check.py` checks this, and the **Android app** workflow installs F-Droid's tools
(`fdroidserver`) so the check also runs `fdroid lint` and `fdroid rewritemeta` on it. What it says:

- **Categories:** Ebook Reader and Reading, both F-Droid categories.
- **Build:** the `v0.1.1` tag, from `android/app`, with git submodules, because libarchive (the CBR reader, BSD)
  is a submodule built from source with the app. The app pins CMake 3.31.5 (an Android SDK package, installed
  by the `prebuild` line) and NDK r27d (`ndk: 27.3.13750724`); both come from the Android SDK.
- **Updates:** F-Droid looks for new `vX.Y.Z` tags and reads the version from `android/app/build.gradle.kts`.
- **Listing:** name, summary, description, icon, feature graphic, screenshots and changelogs come from
  `fastlane/metadata/android/` in this repository, so the recipe doesn't repeat them.

To try F-Droid's checks yourself, install pipx, then F-Droid's tools, then run the check.

```sh
# Debian, Ubuntu and their relatives
sudo apt install pipx
# Fedora, RHEL and their relatives
sudo dnf install pipx
# Arch and its relatives
sudo pacman -S python-pipx

pipx install fdroidserver
python3 docs/fdroid/check.py
```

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

The merge request goes from your own GitLab account. F-Droid asks that the app's author knows about and agrees
to the listing, which the author submitting it covers. Everything can be done in GitLab's web pages; fdroiddata is large, so there's no
need to clone it.

1. Publish the `v0.1.1` release on GitHub (the **Release** workflow makes it as a draft when the tag is pushed;
   see [RELEASING.md](../RELEASING.md)).
2. Sign in to gitlab.com and fork **fdroid/fdroiddata** (the **Fork** button on its project page).
3. In your fork, make a branch from `master` named `app.comicscache.android`.
4. On that branch, add the file `metadata/app.comicscache.android.yml` with exactly the contents of
   `docs/fdroid/app.comicscache.android.yml`, and commit it with the message `New App: app.comicscache.android`.
   The commit starts your fork's CI pipelines, which check the file and build the app; wait for them to pass.
5. Open a merge request from that branch to `fdroid/fdroiddata`'s `master`, titled `New App: ComicsCache`, and
   fill in its description and checklist. Reply to the reviewers' questions; they may ask for changes.

Once it's merged, F-Droid builds it in its next cycle and the app appears a day or two later. New `vX.Y.Z` tags
are picked up by themselves after that.

If you'd rather work from a clone, the same steps on the command line (after forking on GitLab):

```sh
git clone --depth 1 https://gitlab.com/<your-user>/fdroiddata.git
cd fdroiddata
git checkout -b app.comicscache.android
cp ../ComicsCache/docs/fdroid/app.comicscache.android.yml metadata/
git add metadata/app.comicscache.android.yml
git commit -m "New App: app.comicscache.android"
git push origin app.comicscache.android
```

F-Droid's contributor policy on generative AI (still a proposal) encourages, but doesn't require, saying when a
contribution was made with AI help, and expects the person who submits it to have reviewed it.

## Reproducible builds (later)

Once releases are signed with the project's own key ([RELEASING.md](../RELEASING.md), "The Android signing key"),
F-Droid can rebuild each version, check it matches the APK on the GitHub release byte for byte, and ship that
APK, so F-Droid and GitHub users get the same signature and can update from either. To turn that on, add these two
lines to the recipe, with the SHA-256 of the release signing certificate (lower case, no colons;
`apksigner verify --print-certs` shows it):

```yaml
Binaries: https://github.com/jm8515/ComicsCache/releases/download/v%v/comicscache-%v-android.apk
AllowedAPKSigningKeys: <sha-256 of the signing certificate>
```

Without them F-Droid signs the APK with its own key. The native library is built without a build ID or the build computer's folder names so that two
builds of the same source match.
