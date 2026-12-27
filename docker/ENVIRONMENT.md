# Environment variables

This is the complete list of environment variables ComicsCache reads. It was taken from the source code
(`src/main.rs`, `src/storage.rs` and `src/help.rs`); nothing else in the program looks at the environment. Everything else is a setting stored in
the database and edited in **Settings** (web app or desktop window) or through `PATCH /api/v2/settings`.

## Read by ComicsCache

| Variable | When it's used | What it does | Example |
|---|---|---|---|
| `COMICSCACHE_DATA` | Every start | The data folder: `comicscache.db`, `secret.key`, `thumbnails/`, `logs/`, `backups/`, `i18n/`. The image sets it to `/config`, so you normally leave it alone and mount a folder at `/config`. The `--data-dir` option wins over it. | `/config` |
| `COMICSCACHE_ADMIN_PASSWORD` | First start only (when there are no users yet) | Password for the `admin` account. It must be at least 6 characters. If it's missing or shorter, ComicsCache makes a random 12-character password and prints it once in the container log. Changing this variable later does nothing; change the password in **Settings › Users** instead. | `a-long-passphrase` |
| `COMICSCACHE_LIBRARIES` | First start only (when there are no libraries yet) | Libraries to create and scan. Format: `Name=/path;Other name=/other/path`. The paths are paths **inside the container**, so they must match the right-hand side of your volume mounts. An entry without `=` uses the path as its name. Later changes go in **Settings › Libraries**. | `Comics=/comics;Manga=/manga` |
| `COMICSCACHE_COMICVINE_KEY` | Every start, but only if no ComicVine key is saved yet | Your ComicVine API key. It's stored encrypted in the database. Once a key is saved, this variable is ignored, so change the key in **Settings › Metadata** instead. You can remove the variable after the first start. | `0123abcd…` |
| `COMICSCACHE_DATABASE_URL` | Every start | Keeps the library on a PostgreSQL server (13 or newer) instead of in `comicscache.db`. An empty database is filled from `comicscache.db` on the first start; one that already holds a ComicsCache library is used as it is. While it's set, it wins over **Maintenance › Database**. Write special characters in the password percent-encoded (`@` is `%40`). Add `?sslmode=require` to insist on encryption, `?sslmode=disable` to turn it off, and `&sslrootcert=/config/server.crt` for a server with its own certificate. Removing the variable goes back to `comicscache.db` as it was before the switch; to bring newer changes back, make a backup first and restore it afterwards. | `postgres://comicscache:password@postgres/comicscache` |
| `COMICSCACHE_HELP_URL` | Every start | Where the web app's Help link and the ❓ guide buttons go. Defaults to the ComicsCache website. Only a plain `http://` or `https://` address is used; anything else falls back to the default. | `http://192.168.1.5:8080` |

**Older names still work.** ComicsCache used to be called ComicCollect. Each variable above is also read under
its old name (`COMICCOLLECT_DATA`, `COMICCOLLECT_ADMIN_PASSWORD` and so on) when the new one isn't set, and a data
folder that still holds `comiccollect.db` is renamed to `comicscache.db` on the next start.

## Read by the container (not by ComicsCache itself)

| Variable | What it does | Example |
|---|---|---|
| `TZ` | Time zone. The image includes `tzdata`. It sets the week used by the pull list, the dates on backups and the times shown for jobs. Without it the container uses UTC. | `America/Chicago` |

## Used only by the compose file in this folder

These go in `docker/.env`. They never reach the program; they just fill in `compose.yaml`.

| Variable | Default | What it does |
|---|---|---|
| `HOST_PORT` | `8585` | Port on your computer that forwards to the container's port 8585. |
| `TORRENT_PORT` | `4240` | Port the built-in torrent client uses, on both sides of the mapping. Keep it the same as **Settings › Downloader › Torrent port** so other peers can reach you. |
| `CONFIG_DIR` | `./config` | Folder on your computer mounted at `/config` (database, thumbnails, logs, backups). |
| `COMICS_DIR` | `./comics` | Folder on your computer mounted at `/comics`. |
| `MANGA_DIR` | `./manga` | Folder on your computer mounted at `/manga`. |
| `POSTGRES_PASSWORD` | none | Only with `compose.postgres.yaml`: the password of the PostgreSQL database it starts. Letters and digits only, because it's also part of an address. |
| `POSTGRES_DIR` | `./postgres` | Only with `compose.postgres.yaml`: folder on your computer that holds the PostgreSQL data. |
| `DOWNLOADS_DIR` | `./downloads` | Folder on your computer mounted at `/downloads`, where download clients put finished files. |

## Things that are not environment variables

People coming from other containers often look for these. They aren't supported as variables:

- **Port.** The program listens on 8585. To change the port on your computer, change `HOST_PORT` (the left side
  of the port mapping). To change the port inside the container, pass `--port <n>` as the container command, or
  change **Settings › Server & sign-in › Port**, and then change the right side of the port mapping to match.
- **Listen address.** Defaults to `0.0.0.0`, which is what a container needs. It's under **Settings › Server &
  sign-in › Listen on address**. Don't set it to `127.0.0.1` in a container, or nothing outside can reach it.
- **`PUID` / `PGID`.** The image runs as user `comicscache`, UID 1000 and GID 1000. To run as another user, use
  Docker's `user: "1001:1001"` (or `--user`) and make sure that user can write to the `/config` folder and the
  library folders.
- **Log level.** Logs are written as JSON lines to `/config/logs/comicscache.log` (rotated at 5 MB) and shown
  under **Maintenance** in the app. The container's own log (`docker logs`) only shows start-up lines, such as
  the server address and the first-start admin password.
