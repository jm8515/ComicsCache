# Running ComicsCache in a container (Docker or Podman)

This folder has everything you need to run the ComicsCache server in a container:

| File | What it's for |
|---|---|
| `compose.yaml` | Compose file for `docker compose` or `podman compose`. |
| `.env.example` | Your settings. Copy it to `.env` and edit it. |
| `ENVIRONMENT.md` | The complete list of environment variables and what each one does. |
| `podman/comicscache.container` | Podman Quadlet file, to run ComicsCache as a systemd service. |

The container runs the server only (no desktop window). You use it from a browser at
`http://<server>:8585/`, from OPDS apps and from KOReader, as described in the main [README](../README.md).

From version 0.1.0 each release also publishes a ready-made image for amd64 and arm64 at
`ghcr.io/jm8515/comicscache` (tags `latest` and the version, such as `0.1.0`). To use it instead of building,
change `compose.yaml`'s `image:` line to `ghcr.io/jm8515/comicscache:latest`, delete its `build:` section and
run `docker compose up -d` without `--build`. The steps below build the image from this repository instead; the
first build compiles the Rust program and takes several minutes, and later builds are faster.

## What gets stored where

| In the container | What's there | Mount it from |
|---|---|---|
| `/config` | Database, `secret.key`, thumbnails, logs, backups, translations | A folder you back up (`CONFIG_DIR`) |
| `/comics`, `/manga` | Your library folders | Your comic and manga folders |
| `/downloads` | Finished files from your download clients | The same folder your download client writes to |

Keep `secret.key` with the database. It decrypts the passwords and API keys stored in the database; without it,
you'd have to enter them again.

The container runs as user ID 1000. That user must be able to write to the `/config` folder. It also needs to
write to the library folders if you let ComicsCache rename or file downloads (**Settings › Safety**).

---

## Docker: step by step

### 1. Install Docker

Install Docker Engine and the Compose plugin for your system. Check that both work:

```sh
docker --version
docker compose version
```

On Linux, add yourself to the `docker` group so you don't need `sudo` for every command, then sign out and back
in:

```sh
sudo usermod -aG docker "$USER"
```

### 2. Get the code

```sh
git clone https://github.com/jm8515/ComicsCache.git
cd ComicsCache/docker
```

### 3. Make your settings file

```sh
cp .env.example .env
nano .env        # or any text editor
```

At least set:

- `COMICSCACHE_ADMIN_PASSWORD`: the password for the `admin` account (6 characters or more).
- `TZ`: your time zone, for example `America/Chicago`.
- `COMICS_DIR`, `MANGA_DIR`, `DOWNLOADS_DIR`: the real folders on this computer.
- `COMICSCACHE_LIBRARIES`: leave it as `Comics=/comics;Manga=/manga` unless you change the mounts in
  `compose.yaml`. Remove `;Manga=/manga` if you have no manga folder.

`ENVIRONMENT.md` explains every option.

### 4. Create the folders and give them to user 1000

Docker creates missing folders as `root`, and the container (user 1000) then can't write to them. Create them
first:

```sh
mkdir -p config comics manga downloads          # or your own paths from .env
sudo chown -R 1000:1000 config
```

If your library folders belong to another user and you want ComicsCache to be able to file downloads into
them, give user 1000 write access to them too (for example with `chown` or a shared group).

### 5. Build and start

```sh
docker compose up -d --build
```

### 6. Check that it started

```sh
docker compose ps          # STATUS should say "healthy" after about a minute
docker compose logs        # shows "Serving on http://localhost:8585"
```

If you left `COMICSCACHE_ADMIN_PASSWORD` empty, the log shows the generated password once:
`ComicsCache admin account: username "admin", password "…"`.

### 7. Sign in

Open `http://<this computer's address>:8585/` in a browser and sign in as `admin`. Then:

1. Change the admin password under **Settings › Users**.
2. Check your libraries under **Settings › Libraries**. They scan on first start.
3. Add your ComicVine key under **Settings › Metadata**, if you didn't put it in `.env`.
4. Set up indexers and download clients under **Settings**. The help website, <https://comicscache.app/wiki/>, has a guide for each one.

After the first start, `COMICSCACHE_ADMIN_PASSWORD` and `COMICSCACHE_LIBRARIES` aren't used again. Changes go
through **Settings** from then on.

### Everyday commands

```sh
docker compose stop                 # stop
docker compose start                # start again
docker compose logs -f              # follow the log (Ctrl+C to stop following)
docker compose down                 # remove the container (your /config folder stays)
```

### Updating

If you set ComicsCache up before this folder was renamed from `deploy` to `docker`, `git pull` leaves your
`.env` and your data folders behind in `deploy/`, because git doesn't track them. Stop the container and move
them across once, or the new folder starts with an empty library:

```sh
cd ComicsCache/deploy
docker compose down                  # or: podman compose down
cd ..
git pull
mv deploy/.env deploy/config deploy/comics deploy/manga deploy/downloads docker/ 2>/dev/null
cd ..
```

Folders you pointed elsewhere in `.env` (for example `COMICS_DIR=/mnt/comics`) stay where they are. The
variables in `.env` that start with `COMICCOLLECT_` are now spelled `COMICSCACHE_`; rename them if you'd like
(they only matter on a first start, so an existing install runs fine either way). Then
update as usual:

```sh
cd ComicsCache
git pull
cd docker
docker compose up -d --build
```

Your data in `config` is kept. The database is upgraded automatically on start.

### PostgreSQL instead of SQLite

The library is kept in a SQLite file in `/config` unless you choose otherwise. To run a PostgreSQL server beside
ComicsCache, set `POSTGRES_PASSWORD` in `.env` (letters and digits only) and add the second compose file:

```sh
docker compose -f compose.yaml -f compose.postgres.yaml up -d --build
```

Use both `-f` options every time, also for `down` and `logs`. To use a server you already have, set
`COMICSCACHE_DATABASE_URL` in `.env` instead and keep using plain `docker compose`. Either way an existing library is
copied into the empty database on the first start. Keep backing up `/config`: `secret.key` and the backups stay there.

### Backing up

Stop the container and copy the whole `config` folder. With PostgreSQL the library itself isn't in that folder, so make
a backup in the app first. ComicsCache also makes its own database backups in
`config/backups/` (see **Maintenance** in the app).

```sh
docker compose stop
tar czf comicscache-config-$(date +%F).tar.gz config
docker compose start
```

### Building for another kind of computer

To build images for both Intel/AMD (`amd64`) and ARM (`arm64`, for example a Raspberry Pi), run this from the
repository root:

```sh
docker buildx build --platform linux/amd64,linux/arm64 -t comicscache:latest .
```

---

## Podman: step by step

Podman runs the same image without a background service, and normally without root ("rootless").

### 1. Install Podman

Install `podman` (and `podman-compose` if you want to use the compose file). Check:

```sh
podman --version
```

### 2. Get the code and build the image

```sh
git clone https://github.com/jm8515/ComicsCache.git
cd ComicsCache
podman build --format docker -t localhost/comicscache:latest .
```

`--format docker` keeps the image's health check. Podman's default image format drops it.

### 3a. Run it with compose

```sh
cd docker
cp .env.example .env
nano .env
mkdir -p config comics manga downloads
podman compose up -d
```

On Fedora, RHEL, Rocky or other SELinux systems, add `:Z` to the end of each line under `volumes:` in
`compose.yaml` (for example `"${CONFIG_DIR:-./config}:/config:Z"`), or the container can't read the folders.

### 3b. Or run it with a single command

```sh
mkdir -p ~/comicscache/{config,comics,manga,downloads}

podman run -d --name comicscache \
  -p 8585:8585 \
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

`--userns=keep-id:uid=1000,gid=1000` makes the files the container writes belong to your own user, so you don't
need `chown`. It needs Podman 4.3 or newer. On an older Podman, leave it out and run
`podman unshare chown -R 1000:1000 ~/comicscache/config` instead.

### 4. Check that it started and sign in

```sh
podman ps
podman logs comicscache
```

Then open `http://<this computer's address>:8585/` and follow step 7 of the Docker instructions.

### Podman as a systemd service (starts at boot)

Quadlet (Podman 4.4 or newer) turns `podman/comicscache.container` into a systemd service.

If you installed this before the rename, your `comiccollect.container` unit and `~/comiccollect` folders keep
working as they are; nothing needs to change. To switch to the new names, stop the service, rename the folder
to `~/comicscache`, and replace the old unit file with the new one.

1. Build the image (step 2 above) and create the folders:

   ```sh
   mkdir -p ~/comicscache/{config,comics,manga,downloads}
   ```

2. Copy the unit file and edit the folders, time zone and password in it:

   ```sh
   mkdir -p ~/.config/containers/systemd
   cp docker/podman/comicscache.container ~/.config/containers/systemd/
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

   The `[Install]` section in the file already starts the service at boot once lingering is on. Don't use
   `systemctl enable` with Quadlet; it isn't needed.

To update: rebuild the image (step 2, after `git pull`), then run `systemctl --user restart comicscache`.

---

## Troubleshooting

| Problem | Fix |
|---|---|
| The log says `Can't create the data folder` or `Can't open the database` | User 1000 can't write to the `/config` folder. Docker: `sudo chown -R 1000:1000 config`. Podman: use `--userns=keep-id:uid=1000,gid=1000`, or `podman unshare chown -R 1000:1000 config`. |
| Libraries are empty and the log shows `Permission denied` | On SELinux systems add `:Z` to the volume lines. Otherwise give user 1000 read access to the library folders. |
| The page doesn't open from another device | Check the port mapping (`HOST_PORT`) and your firewall (port 8585). In **Settings › Server & sign-in**, **Listen on address** must stay `0.0.0.0`. |
| I changed the port in Settings and now nothing answers | The container's port changed, but the mapping didn't. Change the right side of the port mapping in `compose.yaml` to the new port, or change the setting back to 8585. |
| I lost the admin password | If you left `COMICSCACHE_ADMIN_PASSWORD` empty, the generated one is near the top of `docker compose logs`. Changing the variable later has no effect once the account exists. |
| The download client's files aren't picked up | The download client must write to the same folder that's mounted at `/downloads`, and the paths it reports must match the paths ComicsCache sees. If they run in separate containers, mount the folder at the same path in both. |
