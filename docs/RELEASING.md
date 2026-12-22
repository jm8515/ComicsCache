# Making a release

Releases are built on GitHub Actions by `.github/workflows/release.yml`. Nothing becomes public by itself: the
workflow makes a **draft** release, and it's only visible to others after you press **Publish release**.

## Every release

1. Set the version in `Cargo.toml` (`version = "0.2.0"`) and run `cargo build` so `Cargo.lock` follows.
2. Write the notes in `docs/releases/v0.2.0.md` (the workflow stops if the file is missing). Copy the layout of
   the previous version's notes.
3. Merge both into `main`.
4. Tag and push from an up-to-date `main`:

   ```sh
   git switch main && git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

   The workflow checks that the tag matches `Cargo.toml` and stops if it doesn't.
5. Wait for **Actions › Release** to finish (about 20–30 minutes). It pushes the Docker image
   `ghcr.io/jm8515/comicscache:0.2.0` (and `:latest`) and makes the draft release with every file attached.
6. Open **Releases**, check the draft (download a file or two), then press **Publish release**.
7. First release only: remove the "No release is out yet" note at the top of `site/content/download/index.md`
   so the website's Download page stops saying so.

The Windows installer (`ComicsCache-<version>-windows-x64-setup.exe`, the file the website's Download page
offers) is built by the separate **Windows installer** workflow, which attaches it to a release when the release
is published, a few minutes after you press Publish.

After the first release, open the `comicscache` package on your GitHub profile (Packages) and set its
visibility to **Public** under Package settings, or people will need to sign in to pull the image. This is
needed only once.

## Trying the workflow without releasing

Any pull request that changes `release.yml` or a file in `docs/releases/` runs every build as a dry run: no
image is pushed and no release is made. The finished files are kept on the run (Actions › the run › Artifacts ›
`release-files`). **Actions › Release › Run workflow** does the same on demand.

## The Android signing key (once)

Android only installs an update over an app signed with the same key. Without a key the release gets the
debug build, which is signed with a throwaway key: it installs fine, but a later version signed differently
won't install over it (people would have to uninstall first, losing offline copies).

To set up a key, on your own computer (Java's `keytool` comes with Android Studio or any JDK):

```sh
keytool -genkeypair -v -keystore comicscache-release.keystore -alias comicscache \
  -keyalg RSA -keysize 4096 -validity 10000
```

Keep the `.keystore` file and its passwords somewhere safe (a password manager): if they are lost, no future
version can update the installed app. Then add four secrets under the repository's **Settings › Secrets and
variables › Actions › New repository secret**:

| Secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | the keystore file as base64: `base64 -w0 comicscache-release.keystore` (Linux), `base64 -i comicscache-release.keystore` (macOS), or `[Convert]::ToBase64String([IO.File]::ReadAllBytes("comicscache-release.keystore"))` (PowerShell) |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
| `ANDROID_KEY_ALIAS` | `comicscache` (the `-alias` above) |
| `ANDROID_KEY_PASSWORD` | the key password (the same as the keystore password unless you chose another) |

From then on the release workflow signs the APK with it.

## Version numbers

The Android app's version name is the release version, and its version code is worked out from it
(`1.2.3` becomes `10203`), so each release must have a higher version than the last.

When you change the version in `Cargo.toml`, also change the `versionCode` and `versionName` lines in
`android/app/build.gradle.kts` to match, and add the release's Android changelog as
`fastlane/metadata/android/en-US/changelogs/<versionCode>.txt` (500 characters at most). F-Droid reads both;
the Android app workflow fails until they agree. See [fdroid/README.md](fdroid/README.md).

For the Linux packages, add the release at the top of `<releases>` in
`packaging/linux/app.comicscache.ComicsCache.metainfo.xml` (version and date). Flathub and the Snap Store show
it, and the **Linux packages** workflow fails until the newest entry matches `Cargo.toml`. See
[packaging/README.md](../packaging/README.md).

The tag also uploads the snaps (amd64, arm64) to the Snap Store's `edge` channel. After installing it with
`sudo snap install comicscache --edge` and checking it starts, move both revisions to `stable` on
https://snapcraft.io/comicscache/releases.
