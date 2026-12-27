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
5. Wait for **Actions › Release** to finish (about 20–30 minutes). It makes the draft release with every
   file attached.
6. Open **Releases**, check the draft (download a file or two), then press **Publish release**.
7. First release only: remove the "No release is out yet" note at the top of `site/content/download/index.md`
   so the website's Download page stops saying so.

The Windows installer (`ComicsCache-<version>-windows-x64-setup.exe`, the file the website's Download page
offers) is built by the separate **Windows installer** workflow, which attaches it to a release when the release
is published, a few minutes after you press Publish.

## The Android app and the Docker image

Both keep this program's version number and are released from their own repositories, after this one is published:

- **Android:** set the version, write the changelog and push the same tag in
  [ComicsCache-Android](https://github.com/jm8515/ComicsCache-Android/blob/main/RELEASING.md). It makes a draft release there. The website's Download page
  picks it up within a day, or straight away with **Actions › Website › Run workflow** here.
- **Docker:** push the same tag in [ComicsCache-docker](https://github.com/jm8515/ComicsCache-docker/blob/main/RELEASING.md). It publishes the image as that
  version and `latest`.

## Trying the workflow without releasing

Any pull request that changes `release.yml` or a file in `docs/releases/` runs every build as a dry run: no
release is made. The finished files are kept on the run (Actions › the run › Artifacts ›
`release-files`). **Actions › Release › Run workflow** does the same on demand.

## Version numbers

For the Linux packages, add the release at the top of `<releases>` in
`packaging/linux/app.comicscache.ComicsCache.metainfo.xml` (version and date). Flathub and the Snap Store show
it, and the **Linux packages** workflow fails until the newest entry matches `Cargo.toml`. See
[packaging/README.md](../packaging/README.md).

The tag also uploads the snaps (amd64, arm64) to the Snap Store's `edge` channel. After installing it with
`sudo snap install comicscache --edge` and checking it starts, move both revisions to `stable` on
https://snapcraft.io/comicscache/releases.
