---
title: Install the desktop program
group: Install
order: 1
summary: Install ComicsCache on Windows, or build it on Windows, macOS or Linux, with the window or as a server only.
---

The desktop program is a window with the whole server built in. While it runs, your phone, e-reader and other computers can read from it too.

## Windows

Use the installer from the [Download page](/download/#windows). It installs for you alone without an admin prompt (or for everyone on the computer if you pick that), adds a Start menu entry and an uninstaller, and keeps your library in `%APPDATA%\ComicsCache` when you upgrade or uninstall.

> Until the first release is published there's no installer to download yet, so build it as below.

### Keep it running in the background

Downloads, torrents and the server for your other devices only run while ComicsCache does. In **Settings › Interface**:

- **Start when I sign in** starts ComicsCache when you sign in to Windows. With **Start in the tray** it starts as an icon in the notification area (by the clock) instead of opening the window.
- **Closing keeps it running** makes the window's close button hide the window to that icon; everything keeps going.

Click the icon, or right-click it and pick **Open ComicsCache**, to bring the window back. Right-click › **Quit** stops ComicsCache. Starting it from the Start menu while it's already running opens the running copy's window.

### The title bar

ComicsCache draws its own title bar: minimize, maximize and close are at the right end of the top bar. Drag an empty part of the top bar to move the window, double-click it to maximize or restore, and drag an edge or corner to resize. To get the system's own title bar back, tick **Use the system title bar** in **Settings › Interface** and start ComicsCache again.

## Build it yourself

1. Install Rust from [rustup.rs](https://rustup.rs). On Windows, also install "Visual Studio Build Tools" with the C++ workload. On Linux, install a compiler and Git:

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
2. Get the code and build it:

   ```sh
   git clone {{repo}}.git
   cd ComicsCache
   cargo build --release
   ```

3. Start it: `target/release/comicscache` (`comicscache.exe` on Windows).

## The first start

ComicsCache makes an **admin** account and a small Sample Library. The home page shows the admin password once, so you can sign in from phones, e-readers and browsers. Add your own folders under **Settings › Libraries**, then set up [ComicVine](/wiki/comicvine/) and the [downloader](/wiki/downloading/) when you're ready.

## Server only (a NAS, a Raspberry Pi or a home server)

Build it without the window and start it in server-only mode:

```sh
cargo build --release --no-default-features
COMICSCACHE_ADMIN_PASSWORD=choose-one \
COMICSCACHE_LIBRARIES="Comics=/srv/comics;Manga=/srv/manga" \
  target/release/comicscache --server-only --data-dir /var/lib/comicscache
```

The admin password is printed on the first start if you don't set one. Run it as a service (systemd on Linux, NSSM on Windows, launchd on macOS) to keep it running, or use [Docker or Podman](/wiki/docker/) instead.

## Handy start options

| Option | What it does |
|---|---|
| `--server-only` | Runs the server with no window. |
| `--data-dir <folder>` | Keeps the database, thumbnails, logs and backups in that folder. |
| `--port <n>` | Serves on another port than 8585. |
| `--no-sample` | Skips the Sample Library on the first start. |
| `--tray` | Starts hidden in the notification area (Windows). |
| `--quit` | Asks a running ComicsCache to quit. |
| `--help` | Lists every option. |
