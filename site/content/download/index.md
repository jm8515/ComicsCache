---
title: Download
summary: Get ComicsCache for Windows, Linux, Docker or Podman, and the Android app for your phone or tablet.
---

{{#release}}
> **The latest version is {{version}}.** See [what's new]({{repo}}/releases/latest) and every earlier version on the [GitHub Releases page]({{repo}}/releases).
{{/release}}{{^release}}
> **No release is out yet.** Downloads appear on the [GitHub Releases page]({{repo}}/releases) when the first version is published. Until then you can build ComicsCache yourself or run it with [Docker or Podman](/wiki/docker/).
{{/release}}

## Windows {#windows}

<p class="btns"><a class="btn primary" href="{{asset:ComicsCache-{version}-windows-x64-setup.exe}}"><i class="icon-download"></i> Windows installer</a></p>

The installer is called `ComicsCache-{{version}}-windows-x64-setup.exe`. It needs 64-bit Windows 10 or 11.

1. Download the setup file with the button above and open it.
2. Windows SmartScreen may warn you, because the installer isn't code-signed yet. Choose **More info**, then **Run anyway**.
3. Pick "only for me" (no admin prompt) or "for all users", and tick the desktop shortcut if you want one.
4. Start ComicsCache from the Start menu. On first start it makes an **admin** account and a small Sample Library. Add your own folders under **Settings › Libraries**.

Your library, settings and database live in `%APPDATA%\ComicsCache`. Installing a new version or uninstalling never touches them.

## Linux {#linux}

<p class="btns"><a class="btn primary" href="{{repo}}/releases/latest"><i class="icon-download"></i> Linux downloads</a></p>

Each release has three Linux files:

- [`comicscache-{{version}}-linux-x64.tar.gz`]({{asset:comicscache-{version}-linux-x64.tar.gz}}): the desktop program for 64-bit PCs.
- [`comicscache-server-{{version}}-linux-x64.tar.gz`]({{asset:comicscache-server-{version}-linux-x64.tar.gz}}): the server with no window, for a home server or NAS.
- [`comicscache-server-{{version}}-linux-arm64.tar.gz`]({{asset:comicscache-server-{version}-linux-arm64.tar.gz}}): the server for a Raspberry Pi 4 or 5 and other 64-bit ARM boards.

Unpack one and start it, for example:

```sh
tar xzf comicscache-server-{{version}}-linux-arm64.tar.gz
cd comicscache-server-{{version}}-linux-arm64
COMICSCACHE_ADMIN_PASSWORD=choose-one ./comicscache --server-only --data-dir ~/comicscache
```

You can also run the server in a container with [Docker or Podman](/wiki/docker/).

### Build it yourself

To build the desktop window, first install a compiler and Git:

:::distro
@debian
```sh
sudo apt update
sudo apt install build-essential pkg-config git curl
```
@rhel
```sh
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config git
```
@arch
```sh
sudo pacman -S --needed base-devel git
```
:::

Then install Rust and build it. These steps are the same on every Linux:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
git clone {{repo}}.git
cd ComicsCache
cargo build --release
./target/release/comicscache
```

For a server with no window (a home server or a Raspberry Pi), build it without the desktop parts and start it in server-only mode:

```sh
cargo build --release --no-default-features
COMICSCACHE_ADMIN_PASSWORD=choose-one \
COMICSCACHE_LIBRARIES="Comics=/srv/comics;Manga=/srv/manga" \
  ./target/release/comicscache --server-only --data-dir /var/lib/comicscache
```

Then open `http://<this computer>:8585/` in a browser. See [Install the desktop program](/wiki/install/) for more.

## Docker and Podman {#docker}

The server runs in a container on amd64 and arm64, with Docker Compose, Podman Compose or as a Podman systemd service.

<p class="btns"><a class="btn" href="/wiki/docker/"><i class="icon-container"></i> Docker &amp; Podman guide</a></p>

## Android {#android}

The Android app reads from your ComicsCache server or offline, and admins can manage everything from it. It needs Android 8 or newer.

<div class="platforms">
<div class="platform"><h3>Google Play</h3><p>The app isn't on Google Play yet.</p><span class="btn soon" aria-disabled="true">Coming soon</span></div>
<div class="platform"><h3>F-Droid</h3><p>The app isn't on F-Droid yet.</p><span class="btn soon" aria-disabled="true">Coming soon</span></div>
<div class="platform"><h3>Aurora Store</h3><p>Aurora Store installs apps from Google Play without a Google account, so ComicsCache appears there once it's on Google Play.</p><span class="btn soon" aria-disabled="true">Coming soon</span></div>
</div>

Until then, each release has the app as `comicscache-{{version}}-android.apk`: [download the APK]({{asset:comicscache-{version}-android.apk}}) on your phone and open it. Android asks you to allow installs from your browser or file manager. Releases are signed with the same key, so a newer APK installs over the older one and keeps your offline books.

Every change to the app also builds a test APK on GitHub. Open the [Android app workflow]({{android_repo}}/actions/workflows/android.yml), pick the latest successful run, and download **comicscache-android-debug** under Artifacts (you need to be signed in to GitHub). Unzip it and open the APK on your phone. A test APK can't update a release APK (or the other way round) because they are signed differently; uninstall the other one first. See [The Android app](/wiki/android/) for signing in.

## Source code

ComicsCache is free and open source under the Apache 2.0 licence. The source code, the issue tracker and every release are on [GitHub]({{repo}}). The [Android app]({{android_repo}}) and the [Docker and Podman files]({{docker_repo}}) have their own repositories.
