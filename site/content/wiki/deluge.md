---
title: Deluge
group: Download clients
order: 10
summary: Deluge downloads torrents. ComicsCache uses the Deluge Web UI.
---

1. Make sure the Deluge Web UI is running: in the desktop app open Preferences › Plugins and enable “WebUi”. It listens on port 8112.
2. Open the Web UI in a browser, sign in (the first password is “deluge”; change it), and in Connection Manager connect it to your Deluge daemon and tick “always connect”.
3. In ComicsCache open Settings › Download clients › “Add a download client”. Choose Deluge, enter the Web UI address (for example http://localhost:8112) and the Web UI password. Fill in an API key only if Deluge sits behind a proxy that checks one; it then replaces the password.
   ![The download client form in Settings › Download clients, filled in for Deluge](/img/wiki/client-deluge.png)
4. Press Save, then Test. You should see “Connected to Deluge”.

## Troubleshooting

### “wrong password”

Use the Web UI password, not the daemon's user file.

### Test works but adding torrents fails

The Web UI isn't connected to a daemon. Open the Web UI › Connection Manager and connect.
