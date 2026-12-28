---
title: Docker & Podman
group: Install
order: 2
summary: Run the ComicsCache server in a container with Docker Compose, Podman Compose, a single Podman command, or as a Podman systemd service.
---

The container runs the server only, with no desktop window. You use it from a browser at `http://<server>:8585/`, from the [Android app](/wiki/android/), from OPDS reading apps and from KOReader. It works on Intel and AMD computers (amd64) and on ARM ones such as a Raspberry Pi (arm64).

The files are in [their own repository]({{docker_repo}}). These steps build the image from the source code: the first build compiles the program and takes several minutes. To use the ready-made image instead, change the `image:` line in `compose.yaml` to `ghcr.io/jm8515/comicscache:latest`, delete its `build:` section, and leave out `--build` below.

## What you need

- A computer that stays on: a home server, a NAS that runs containers, or a Raspberry Pi 4 or newer.
- Docker Engine with the Compose plugin, or Podman 4.4 or newer.
- `git`, to download the source code.
- Your comic folders on that computer, or mounted on it.

## What gets stored where

| In the container | What's there | Mount it from |
|---|---|---|
| `/config` | Database, `secret.key`, thumbnails, logs, backups, translations | A folder you back up (`CONFIG_DIR`) |
| `/comics`, `/manga` | Your library folders | Your comic and manga folders |
| `/downloads` | Finished files from your download clients | The same folder your download client writes to |

> **Keep `secret.key` with the database.** It decrypts the passwords and API keys stored in the database. Without it you'd have to enter them all again.

The container runs as user ID 1000. That user must be able to write to the `/config` folder. It also needs to write to the library folders if you let ComicsCache rename or file downloads (**Settings › Safety**).

## Docker

1. Install Docker Engine, the Compose plugin and Git:

   :::distro
   @debian
   These are Docker's own steps for Debian and Ubuntu, written so the same lines also work on Linux Mint and Pop!_OS:

   ```sh
   sudo apt update
   sudo apt install ca-certificates curl git nano
   sudo install -m 0755 -d /etc/apt/keyrings
   . /etc/os-release
   DOCKER_OS=$([ "$ID" = debian ] && echo debian || echo ubuntu)
   sudo curl -fsSL "https://download.docker.com/linux/$DOCKER_OS/gpg" -o /etc/apt/keyrings/docker.asc
   echo "deb [signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/$DOCKER_OS ${UBUNTU_CODENAME:-$VERSION_CODENAME} stable" \
     | sudo tee /etc/apt/sources.list.d/docker.list
   sudo apt update
   sudo apt install docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
   ```
   @rhel
   RHEL, Rocky Linux and AlmaLinux already come with [Podman](#podman), which runs ComicsCache too. For Docker, use Docker's own repository:

   ```sh
   sudo dnf -y install dnf-plugins-core git nano
   sudo dnf config-manager --add-repo https://download.docker.com/linux/rhel/docker-ce.repo
   sudo dnf install docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
   ```

   On Rocky Linux or AlmaLinux, write `rocky` or `alma` in place of `rhel` in the second line. On Fedora, the second line is:

   ```sh
   sudo dnf config-manager addrepo --from-repofile https://download.docker.com/linux/fedora/docker-ce.repo
   ```

   If dnf reports a conflict with `podman` or `runc`, remove those first, as [Docker's install guide](https://docs.docker.com/engine/install/) explains for your system.
   @arch
   ```sh
   sudo pacman -S --needed docker docker-compose docker-buildx git nano
   ```
   :::

   Start Docker now and at every boot, then check that Docker and Compose work. This is the same on every Linux:

   ```sh
   sudo systemctl enable --now docker
   docker --version
   docker compose version
   ```

   On Linux, add yourself to the `docker` group so you don't need `sudo` every time, then sign out and back in:

   ```sh
   sudo usermod -aG docker "$USER"
   ```

2. Get the code:

   ```sh
   git clone {{docker_repo}}.git
   cd ComicsCache-docker
   ```

3. Make your settings file and edit it:

   ```sh
   cp .env.example .env
   nano .env
   ```

   At least set `COMICSCACHE_ADMIN_PASSWORD` (6 characters or more), `TZ` (your time zone, for example `America/Chicago`) and `COMICS_DIR`, `MANGA_DIR` and `DOWNLOADS_DIR` (the real folders on this computer). Leave `COMICSCACHE_LIBRARIES` as `Comics=/comics;Manga=/manga`, or remove `;Manga=/manga` if you have no manga folder. Every option is explained under [Settings you can pass in](#settings-you-can-pass-in).

4. Create the folders and give the config folder to user 1000. Docker creates missing folders as `root`, and the container then can't write to them:

   ```sh
   mkdir -p config comics manga downloads
   sudo chown -R 1000:1000 config
   ```

5. Build and start it:

   ```sh
   docker compose up -d --build
   ```

6. Check that it started. After about a minute the status says `healthy`, and the log shows `Serving on http://localhost:8585`:

   ```sh
   docker compose ps
   docker compose logs
   ```

   If you left `COMICSCACHE_ADMIN_PASSWORD` empty, the log shows the generated password once.

7. Open `http://<this computer's address>:8585/` and sign in as `admin`. Then change the admin password under **Settings › Users**, check your libraries under **Settings › Libraries**, add your [ComicVine key](/wiki/comicvine/) and set up [indexers](/wiki/indexers/) and a [download client](/wiki/downloading/).

After the first start, `COMICSCACHE_ADMIN_PASSWORD` and `COMICSCACHE_LIBRARIES` aren't used again. Changes go through **Settings** from then on.

### Everyday commands

```sh
docker compose stop        # stop
docker compose start       # start again
docker compose logs -f     # follow the log (Ctrl+C to stop following)
docker compose down        # remove the container (your config folder stays)
```

### Updating

```sh
git pull
docker compose build --no-cache --pull
docker compose up -d
```

`--no-cache` makes the build fetch the newest source. To stay on one version, set `COMICSCACHE_REF` in `.env` to its tag,
such as `v0.1.1`. Your data in `config` is kept. The database is upgraded automatically on start.

### Moving from the main repository

These files used to be in the main repository's `docker/` folder (`deploy/` before that). If you set ComicsCache up there,
your `.env` and data folders are still in it. Stop the container and move them here once, or the new folder starts with an
empty library. From the folder that holds `ComicsCache`:

```sh
old=ComicsCache/docker               # or: old=ComicsCache/deploy
(cd "$old" && docker compose down)   # or: podman compose down; if it finds no compose file, docker rm -f comicscache
git clone {{docker_repo}}.git
for f in .env config comics manga downloads postgres; do
  [ -e "$old/$f" ] && mv "$old/$f" ComicsCache-docker/
done
cd ComicsCache-docker
docker compose up -d --build
```

If a folder belongs to another user, `mv` may need `sudo`. Folders you pointed elsewhere in `.env` (for example
`COMICS_DIR=/mnt/comics`) stay where they are.

### PostgreSQL instead of SQLite

The library is kept in a SQLite file in `/config` unless you choose otherwise. This needs a version newer than 0.1.1. To run a PostgreSQL server beside
ComicsCache, set `POSTGRES_PASSWORD` in `.env` (letters and digits only) and add the second compose file:

```sh
docker compose -f compose.yaml -f compose.postgres.yaml up -d --build
```

Use both `-f` options every time, also for `down` and `logs`. To use a server you already have, set `COMICSCACHE_DATABASE_URL` in `.env` instead and keep using plain `docker compose`. Either way an existing library is
copied into the empty database on the first start. Keep backing up `/config`: `secret.key` and the backups stay there.

More about this, including encrypted connections, is on the [PostgreSQL](/wiki/postgresql/) page.

### Backing up

Stop the container and copy the whole `config` folder. With PostgreSQL the library itself isn't in that folder, so make a backup in the app first. ComicsCache also makes its own database backups in `config/backups/` (see **Maintenance** in the app).

```sh
docker compose stop
tar czf comicscache-config-$(date +%F).tar.gz config
docker compose start
```

### Building for another kind of computer

To build one image for both amd64 and arm64, run this from the same folder:

```sh
docker buildx build --platform linux/amd64,linux/arm64 -t comicscache:latest .
```

## Podman

Podman runs the same image without a background service, and normally without root.

1. Install Podman, `podman-compose` (only needed for the compose file in step 3) and Git:

   :::distro
   @debian
   ```sh
   sudo apt update
   sudo apt install podman podman-compose git nano
   ```
   @rhel
   On Fedora:

   ```sh
   sudo dnf install podman podman-compose git nano
   ```

   On RHEL, Rocky Linux and AlmaLinux, `podman-compose` comes from EPEL. Rocky and Alma can turn EPEL on with `epel-release`; on RHEL, follow the [EPEL instructions](https://docs.fedoraproject.org/en-US/epel/). Or skip compose and use the single command in step 4 or the [systemd service](#podman-as-a-systemd-service).

   ```sh
   sudo dnf install epel-release
   sudo dnf install podman podman-compose git nano
   ```
   @arch
   ```sh
   sudo pacman -S --needed podman podman-compose git nano
   ```
   :::

   Check it with `podman --version`. Debian 12 and Ubuntu 22.04 have Podman 4.3 and older, which can't run the systemd service below (it needs 4.4).

2. Get the code and build the image:

   ```sh
   git clone {{docker_repo}}.git
   cd ComicsCache-docker
   podman build --format docker -t localhost/comicscache:latest .
   ```

   `--format docker` keeps the image's health check, which Podman's own format drops.

3. Start it, either with compose:

   ```sh
   cp .env.example .env
   nano .env
   mkdir -p config comics manga downloads
   podman compose up -d
   ```

   On Fedora, RHEL, Rocky or other SELinux systems, add `:Z` to the end of each line under `volumes:` in `compose.yaml` (for example `"${CONFIG_DIR:-./config}:/config:Z"`), or the container can't read the folders.

4. Or start it with a single command instead:

   ```sh
   mkdir -p ~/comicscache/{config,comics,manga,downloads}

   podman run -d --name comicscache \
     -p 8585:8585 -p 4240:4240 \
     --userns=keep-id:uid=1000,gid=1000 \
     -e TZ=America/Chicago \
     -e COMICSCACHE_ADMIN_PASSWORD=change-me-please \
     -e 'COMICSCACHE_LIBRARIES=Comics=/comics;Manga=/manga' \
     -v ~/comicscache/config:/config:Z \
     -v ~/comicscache/comics:/comics:Z \
     -v ~/comicscache/manga:/manga:Z \
     -v ~/comicscache/downloads:/downloads:Z \
     localhost/comicscache:latest
   ```

   `--userns=keep-id:uid=1000,gid=1000` makes the files the container writes belong to you, so you don't need `chown`. It needs Podman 4.3 or newer. On an older Podman, leave it out and run `podman unshare chown -R 1000:1000 ~/comicscache/config` instead.

5. Check it with `podman ps` and `podman logs comicscache`, then sign in as in step 7 of the Docker steps.

### Podman as a systemd service

Quadlet (Podman 4.4 or newer) turns the file `podman/comicscache.container` into a service that starts at boot.

If you installed this before the rename, your `comiccollect.container` unit and `~/comiccollect` folders keep
working as they are; nothing needs to change. To switch to the new names, stop the service, rename the folder
to `~/comicscache`, and replace the old unit file with the new one.

1. Build the image (Podman step 2) and create the folders:

   ```sh
   mkdir -p ~/comicscache/{config,comics,manga,downloads}
   ```

2. Copy the unit file, then edit the folders, time zone and password in it:

   ```sh
   mkdir -p ~/.config/containers/systemd
   cp podman/comicscache.container ~/.config/containers/systemd/
   nano ~/.config/containers/systemd/comicscache.container
   ```

3. Start it:

   ```sh
   systemctl --user daemon-reload
   systemctl --user start comicscache
   systemctl --user status comicscache
   ```

4. Keep it running when you're signed out, and start it at boot:

   ```sh
   loginctl enable-linger "$USER"
   ```

   The `[Install]` section in the file already starts the service at boot once lingering is on. Don't run `systemctl enable` with Quadlet; it isn't needed.

To update, run `git pull`, rebuild the image (Podman step 2, adding `--no-cache`), then `systemctl --user restart comicscache`.

## Settings you can pass in

ComicsCache reads only these environment variables. Everything else is a setting in the app.

| Variable | When it's used | What it does |
|---|---|---|
| `COMICSCACHE_ADMIN_PASSWORD` | First start only | Password for the `admin` account, at least 6 characters. If it's missing or shorter, a random one is printed once in the log. |
| `COMICSCACHE_LIBRARIES` | First start only | Libraries to create, as `Name=/path;Other=/other/path`. The paths are inside the container, so they must match your mounts. |
| `COMICSCACHE_COMICVINE_KEY` | Until a key is saved | Your ComicVine API key. It's stored encrypted; after that, change it in **Settings › Metadata**. |
| `COMICSCACHE_HELP_URL` | Every start | Where the Help links go, if you host a copy of this website yourself. |
| `COMICSCACHE_DATA` | Every start | The data folder. The image sets it to `/config`, so you normally leave it alone. |
| `COMICSCACHE_DATABASE_URL` | Every start | Keeps the library on a [PostgreSQL](/wiki/postgresql/) server instead of in a SQLite file, such as `postgres://comicscache:password@postgres/comicscache`. |
| `TZ` | Every start | Your time zone, for the pull list week, backup dates and job times. Without it the container uses UTC. |

**Older names still work.** ComicsCache used to be called ComicCollect. Each variable above is also read under
its old name (`COMICCOLLECT_DATA`, `COMICCOLLECT_ADMIN_PASSWORD` and so on) when the new one isn't set, and a data
folder that still holds `comiccollect.db` is renamed to `comicscache.db` on the next start.

The compose file also reads these from `.env`. They only fill in `compose.yaml` and never reach the program.

| Variable | Default | What it does |
|---|---|---|
| `COMICSCACHE_REF` | `main` | What to build: `main` for the newest code, or a version tag such as `v0.1.1`. |
| `HOST_PORT` | `8585` | The port on your computer that forwards to the container's port 8585. |
| `TORRENT_PORT` | `4240` | The [built-in torrent client's](/wiki/builtin-torrent/) port. Keep it the same as **Settings › Downloader › Torrent port**. |
| `CONFIG_DIR` | `./config` | The folder mounted at `/config`. |
| `COMICS_DIR`, `MANGA_DIR` | `./comics`, `./manga` | Your library folders. |
| `DOWNLOADS_DIR` | `./downloads` | Where download clients put finished files. |

A few things people look for aren't environment variables. To change the port inside the container, use **Settings › Server & sign-in › Port** (then change the right side of the port mapping to match). The listen address must stay `0.0.0.0` in a container. Instead of `PUID` and `PGID`, use Docker's `user: "1001:1001"`. Logs go to `/config/logs/comicscache.log` and show under **Maintenance** in the app.

## Troubleshooting

### The log says "Can't create the data folder" or "Can't open the database"

User 1000 can't write to the `/config` folder. With Docker, run `sudo chown -R 1000:1000 config`. With Podman, use `--userns=keep-id:uid=1000,gid=1000`, or `podman unshare chown -R 1000:1000 config`.

### Libraries are empty and the log shows "Permission denied"

On SELinux systems, add `:Z` to the volume lines. Otherwise give user 1000 read access to the library folders.

### The page doesn't open from another device

Check the port mapping (`HOST_PORT`) and your firewall (port 8585). In **Settings › Server & sign-in**, **Listen on address** must stay `0.0.0.0`.

### I changed the port in Settings and now nothing answers

The port inside the container changed, but the mapping didn't. Change the right side of the port mapping in `compose.yaml` to the new port, or change the setting back to 8585.

### I lost the admin password

If you left `COMICSCACHE_ADMIN_PASSWORD` empty, the generated one is near the top of `docker compose logs`. Changing the variable later has no effect once the account exists.

### Finished downloads aren't picked up

The download client must write to the same folder that's mounted at `/downloads`, and the paths it reports must match the paths ComicsCache sees. If they run in separate containers, mount the folder at the same path in both.
