---
title: PostgreSQL
group: Install
order: 4
summary: Keep your library on a PostgreSQL server instead of in a SQLite file, copy it across, and go back if you change your mind.
---

ComicsCache keeps your library in a SQLite file. That needs no setup and suits most people. If you already run a PostgreSQL server, or simply prefer one, ComicsCache can use that instead. Everything in the app works the same with both.

Your comic files aren't affected. Only the library's data moves: series, books, reading progress, users, settings and so on.

## What you need

- PostgreSQL 13 or newer.
- An empty database in UTF-8, and a user that owns it.
- One running ComicsCache per database. A second copy refuses to start on the same one.

Using Docker or Podman Compose? The [Docker & Podman](/wiki/docker/) page has a compose file that starts PostgreSQL for you, so you can skip the next two sections.

## Install PostgreSQL

Skip this if you already have a server.

:::distro
@debian
```sh
sudo apt update
sudo apt install postgresql
```

It starts by itself.
@rhel
```sh
sudo dnf install postgresql-server
sudo postgresql-setup --initdb
sudo systemctl enable --now postgresql
```

These systems don't accept passwords from programs until you allow it. In `/var/lib/pgsql/data/pg_hba.conf`, change `ident` to `scram-sha-256` at the end of the lines that start with `host`, then run `sudo systemctl restart postgresql`.

RHEL 8 and its relatives install an older version by default. Run `sudo dnf module enable postgresql:16` before the first line.
@arch
```sh
sudo pacman -S --needed postgresql
sudo -iu postgres initdb -D /var/lib/postgres/data --locale=C.UTF-8 --encoding=UTF8 --auth-host=scram-sha-256
sudo systemctl enable --now postgresql
```
:::

On Windows and macOS, use the installer from [postgresql.org](https://www.postgresql.org/download/).

## Make the database

Open `psql` as the administrator. On Linux that is:

```sh
sudo -iu postgres psql
```

Then type these two lines, with a password of your own:

```sql
CREATE ROLE comicscache LOGIN PASSWORD 'choose-a-password';
CREATE DATABASE comicscache OWNER comicscache ENCODING 'UTF8' TEMPLATE template0;
```

Type `\q` to leave.

## Move your library

1. In ComicsCache, open **Maintenance** in the window, or **Settings › Maintenance** in the web page. You need to be an admin.
2. Under **Database**, choose **Use PostgreSQL…** and fill in the server, database name, user and password.
3. Press **Test connection**. It says which version it found and whether the database is empty.
4. Press **Copy my library and switch**, then restart ComicsCache.

The copy happens while ComicsCache starts. If anything goes wrong, nothing is changed. Your old `comicscache.db` stays in the data folder as it was that day.

If the database already holds a ComicsCache library, that library is used as it is and yours isn't copied over it. **Test connection** tells you when that's the case.

## Go back to SQLite

On the same page, choose **Go back to SQLite** and restart. Your library is copied back into a SQLite file. The copy on the server stays there, but it's no longer kept up to date. Before you switch to PostgreSQL again, empty that database or make a new one, or you'll get the old copy.

## Servers and containers

Set the address in an environment variable instead:

```sh
COMICSCACHE_DATABASE_URL=postgres://comicscache:choose-a-password@192.168.1.10:5432/comicscache
```

It wins over the setting in the app. Characters such as `@`, `/`, `:` and `%` in the password have to be percent-encoded: `@` becomes `%40`.

If you take the variable away again, ComicsCache opens the SQLite file from before the switch. To keep newer changes, make a backup first and restore it afterwards.

## Encryption

| Setting | In the address | What it does |
|---|---|---|
| When the server offers it | `?sslmode=prefer` | The default. Encrypts if the server can, except when the server is on the same computer. |
| Always | `?sslmode=require` | Refuses to connect without encryption. |
| Off | `?sslmode=disable` | Only for the same computer or a network you trust. |

Whenever the connection is encrypted, ComicsCache checks the server's certificate. If your server made its own, give ComicsCache that certificate file, in the **Certificate file** field or as `&sslrootcert=/path/to/server.crt`.

## Backups

**Back up now** and **Restore a backup** work as before. A backup is always a SQLite file, so one made on PostgreSQL can be restored on SQLite and the other way round.

Keep `secret.key` from the data folder too. It decrypts the passwords and API keys in the database, and it's never stored on the server.

## If it doesn't work

### "password authentication failed"

The user or password is wrong. In an address, check that special characters are percent-encoded.

### "Ident authentication failed"

The server doesn't accept passwords yet. See the RHEL and Fedora tab under [Install PostgreSQL](#install-postgresql).

### "invalid peer certificate"

The server uses a certificate it made itself. Fill in the certificate file, or turn encryption off if you trust the network between the two.

### "permission denied" or "isn't allowed to create tables"

Make the user the owner: `ALTER DATABASE comicscache OWNER TO comicscache;`

### "another running copy of ComicsCache is using this database"

Quit the other copy. After a crash or power cut the server can take a moment to notice that the old connection is gone.

### The server is gone for good

The window offers to go back to the SQLite file. On a server, delete `database.json` from the data folder, or remove `COMICSCACHE_DATABASE_URL`, and restart. You then have the library from before the switch; restore your latest backup from the `backups` folder to catch up.
