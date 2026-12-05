---
title: rTorrent (ruTorrent)
group: Download clients
order: 11
summary: rTorrent is controlled over XML-RPC, usually through ruTorrent or a web server.
---

1. rTorrent itself only speaks SCGI. Use the XML-RPC address your setup exposes over HTTP: with ruTorrent it is usually http://<host>/RPC2, or the path your web server forwards to rTorrent.
2. In ComicsCache open Settings › Download clients › “Add a download client”. Choose rTorrent and paste the full XML-RPC address, plus the username and password your web server asks for (or an API key if your proxy uses one).
   ![The download client form in Settings › Download clients, filled in for rTorrent (ruTorrent)](/img/wiki/client-rtorrent.png)
3. Press Save, then Test. You should see “Connected to rTorrent”.
4. rTorrent doesn't report finished downloads back, so point rTorrent's completed folder at ComicsCache's watch folder (see [Watch folder](/wiki/watch-folder/)).

## Troubleshooting

### Test fails with error 404

The address isn't the XML-RPC endpoint. Try adding /RPC2, or check your web server's rTorrent location.
