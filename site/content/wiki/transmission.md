---
title: Transmission
group: Download clients
order: 9
summary: Transmission downloads torrents. ComicsCache uses its remote-control (RPC) interface.
---

1. In Transmission open Preferences › Remote and tick “Allow remote access”. Note the port (9091 by default).
2. Tick “Use authentication” and set a username and password. If ComicsCache runs on another computer, add its address under “Only allow these IP addresses”.
3. In ComicsCache open Settings › Download clients › “Add a download client”. Choose Transmission and enter its address (for example http://localhost:9091), plus the username and password. Transmission has no API keys of its own; fill one in only if Transmission sits behind a proxy that checks an API key.
   ![The download client form in Settings › Download clients, filled in for Transmission](/img/wiki/client-transmission.png)
4. Press Save, then Test. You should see “Connected to Transmission”.

## Troubleshooting

### Test fails with error 403

Transmission's address allow-list is blocking ComicsCache. Add this computer's address under Preferences › Remote, or turn the list off.

### Error 409

That is normal on the first request; ComicsCache retries with the session id automatically. If it persists, check a proxy isn't removing the X-Transmission-Session-Id header.
