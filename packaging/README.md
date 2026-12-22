# Linux packages: Flatpak and snap

The desktop app (window and built-in library server) packaged two ways. Both build the program from this
repository; neither is published anywhere yet.

| Path | What it is |
|---|---|
| `linux/app.comicscache.ComicsCache.desktop` | Menu entry. `StartupWMClass=ComicsCache` matches the window, so docks show the right icon. |
| `linux/app.comicscache.ComicsCache.metainfo.xml` | AppStream data: the name, description, screenshots and releases software centres show. |
| `linux/icons/<size>/` | The app icon at 64, 128, 256 and 512 px, made from the Android icon. |
| `flatpak/app.comicscache.ComicsCache.yml` | Flatpak manifest (freedesktop 26.08 runtime, Rust from the rust-stable extension). |
| `../snap/snapcraft.yaml` | Snap recipe (core24, strict confinement, GNOME extension for the window). |
| `../.github/workflows/linux-packages.yml` | Builds both on pull requests that touch them, on `main` and on version tags. |

The app ID is `app.comicscache.ComicsCache` (the comicscache.app domain, reversed). The snap's name is
`comicscache`.

## What the sandboxes allow

| Needs | Flatpak | Snap |
|---|---|---|
| Window and GPU | Wayland, X11 fallback, `dri` | GNOME extension (Wayland, X11, OpenGL) |
| Network: metadata, indexers, download clients, torrents, the server on port 8585 | `--share=network` | `network`, `network-bind` |
| Comic folders | `--filesystem=home`, `/media`, `/run/media`, `/mnt` | `home` (connected on install), `removable-media` (connect it yourself: `sudo snap connect comicscache:removable-media`) |

Libraries are whole folder trees the app scans, watches and files downloads into, so a per-file grant through
the file picker isn't enough. Folders outside those places (say `/srv/comics`) can't be used from the
packaged app; use the tarball, Docker or a bind mount instead.

Things that work differently in the packages:

- **Data folder.** The Flatpak keeps its database under `~/.var/app/app.comicscache.ComicsCache/data/ComicsCache`,
  the snap under `~/snap/comicscache/current/.local/share/ComicsCache`. A library set up with the tarball isn't
  picked up; copy the old `~/.local/share/ComicsCache` folder there to bring it across.
- **Update check.** The app doesn't point people at the GitHub release when it runs as a Flatpak or snap
  (`FLATPAK_ID` or `SNAP_NAME` is set): the store updates it.
- **Server.** The library server stops when the window closes, as it does in the tarball. For an always-on
  server use the server-only build or Docker.

## Building them yourself

### Flatpak

Install Flatpak and flatpak-builder:

- Debian, Ubuntu, Mint:
  ```sh
  sudo apt install flatpak flatpak-builder python3-aiohttp python3-tomlkit python3-yaml
  ```
- RHEL, Fedora, Rocky, Alma:
  ```sh
  sudo dnf install flatpak flatpak-builder python3-aiohttp python3-tomlkit python3-pyyaml
  ```
- Arch, Manjaro, EndeavourOS:
  ```sh
  sudo pacman -S --needed flatpak flatpak-builder python-aiohttp python-tomlkit python-yaml
  ```

Then, from the repository folder (the same on every distro):

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
curl -LO https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py
python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json
flatpak-builder --user --install --force-clean --install-deps-from=flathub build-flatpak \
  packaging/flatpak/app.comicscache.ComicsCache.yml
flatpak run app.comicscache.ComicsCache
```

`cargo-sources.json` lists every crate in `Cargo.lock`, so flatpak-builder can download them before the build,
which runs without network. It isn't kept in git because it changes with every dependency update; make it again
after `Cargo.lock` changes.

### Snap

Snapcraft builds inside an LXD container. Install snapd first:

- Debian, Ubuntu, Mint (Ubuntu already has it):
  ```sh
  sudo apt install snapd
  ```
- RHEL, Fedora, Rocky, Alma (on RHEL, Rocky and Alma, turn on EPEL first):
  ```sh
  sudo dnf install snapd
  sudo systemctl enable --now snapd.socket
  sudo ln -s /var/lib/snapd/snap /snap
  ```
- Arch, Manjaro, EndeavourOS (snapd is in the AUR):
  ```sh
  git clone https://aur.archlinux.org/snapd.git && cd snapd && makepkg -si
  sudo systemctl enable --now snapd.socket
  sudo ln -s /var/lib/snapd/snap /snap
  ```

Then, on every distro:

```sh
sudo snap install snapcraft --classic
sudo snap install lxd && sudo lxd init --auto && sudo usermod -aG lxd "$USER"   # log out and in once
snapcraft pack
sudo snap install --dangerous ./comicscache_*.snap
```

The CI builds both packages too: open **Actions › Linux packages**, pick a run and download
`comicscache.flatpak` or `comicscache-snap-amd64` from **Artifacts**.

## Putting it in the Snap Store

1. Sign in at https://snapcraft.io with an Ubuntu One account (create one if needed) and accept the developer
   terms.
2. Register the name, once: `snapcraft login`, then `snapcraft register comicscache` (done: the name is
   registered).
3. Give CI upload rights, once: on any machine with snapcraft, run
   `snapcraft export-login --snaps=comicscache --acls package_access,package_push,package_update,package_release creds.txt`,
   paste the file's contents into a repository secret named `SNAPCRAFT_STORE_CREDENTIALS` (Settings › Secrets
   and variables › Actions), then delete `creds.txt`. The login expires (pick the date with `--expires`); make a
   new one the same way when uploads start failing with an authentication error.
4. Each version tag (`v1.2.3`) makes the **Linux packages** workflow build both snaps (amd64, arm64) and upload
   them to the `edge` channel. New snaps are reviewed before they become public. Try it with
   `sudo snap install comicscache --edge`.
5. When it works, move it to `stable` on the snap's **Releases** page, or
   `snapcraft release comicscache <revision> stable` (one revision per architecture).
6. Optional: ask on https://forum.snapcraft.io (category *store-requests*) for `removable-media` to be connected
   automatically, so people don't need the `snap connect` command.

## Flathub

Flathub's [requirements](https://docs.flathub.org/docs/for-app-authors/requirements) (checked December 2026)
change what can be sent from this folder:

- **The manifest sent to Flathub must not be AI-generated or AI-assisted, even if disclosed.** The manifest here
  was written with Claude, so it can be used to build Flatpaks for the Releases page or your own repo, but not
  as the Flathub submission. The Flathub manifest has to be written by a person.
- **AI-generated code in the app has to be disclosed** (which parts and roughly how much), and reviewers decide
  whether to accept it. ComicsCache is largely written with AI, so a rejection is possible.
- **The submission pull request** (to `flathub/flathub`, from your GitHub account) and its description and
  replies must not be made with AI tools.
- **The app ID's domain must be verified**: Flathub gives a token to put at
  `https://comicscache.app/.well-known/org.flathub.VerifiedApps.txt`.

Other points a reviewer is likely to raise:

- **`--filesystem=home` and the mount folders.** Allowed with a reason; the reason is the library folders above.
- **UnRAR.** The `unrar` crate builds RARLAB's UnRAR source in, under its own freeware licence (it may be used
  and shared freely, but not to re-create the RAR compression format). That isn't an open-source licence, so the
  AppStream metadata declares `Apache-2.0 AND LicenseRef-proprietary=…` and the snap `Apache-2.0 AND Proprietary` (the
  Snap Store accepts only plain SPDX names), and Flathub and the Snap Store will show the app as
  containing non-free code. Dropping CBR support from the Linux packages, or reading CBR with libarchive as the
  Android app now does, would make both packages fully open source.
- **The downloader.** Flathub carries torrent clients such as qBittorrent and Transmission, but refuses apps
  that encourage unlawful activity. The store text describes following series
  and handing releases from your own indexers to your download client, not getting free comics.
