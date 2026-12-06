---
title: qBittorrent
group: Download clients
order: 8
summary: qBittorrent downloads torrents. ComicsCache talks to its Web UI.
---

1. In qBittorrent open Tools › Options › Web UI and tick “Web User Interface (Remote control)”. Note the port (8080 by default).
2. Under Authentication set a username and password, or, if your qBittorrent version offers an API key on that page, create one and copy it.
3. In ComicsCache open Settings › Download clients › “Add a download client”. Choose qBittorrent, enter the Web UI address (for example http://localhost:8080) and either the API key or the username and password. If you fill in an API key, the username and password are ignored.
   ![The download client form in Settings › Download clients, filled in for qBittorrent](/img/wiki/client-qbittorrent.png)
4. Optional: type a category (for example “comics”) and a save path. ComicsCache tags each torrent so it can follow it.
5. Press Save, then Test. You should see “Connected to qBittorrent” and the version.

## Troubleshooting

### Test fails with error 401 or 403

Check the username/password or API key. If “Enable Host header validation” is ticked in Web UI options, add the address you use (or untick it for local use).

### “wrong username or password” even though they're right

qBittorrent temporarily bans an address after several failed logins. Wait a few minutes, or restart qBittorrent.

### Torrents finish but never reach the library

The torrent must be fully downloaded (100%). Check that the save path is readable from this computer.
