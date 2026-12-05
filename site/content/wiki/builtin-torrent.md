---
title: Built-in torrent client
group: Download clients
order: 7
summary: ComicsCache has its own torrent client (rqbit's engine), so torrents need no separate program. Finished comics and books go into your library by themselves.
---

1. It's on unless you switch it off: Settings › Downloader › “Built-in torrent client”. Torrent releases found by your indexers go to it when no other torrent client is set up. Tick “Use the built-in client first” to prefer it even when one is.
2. To download something yourself, open Downloader › Activity, paste a magnet link (or the web address of a .torrent file) and press Add, or press “.torrent file…”. On the web page it's under Settings › Download clients; in the Android app, Wanted and downloads › ⋮ › Add a torrent.
3. The queue shows each torrent's progress, speed and peers, with Pause, Resume and Remove. A magnet link first fetches the torrent's details from other peers, which can take a minute.
4. When a torrent finishes, ComicsCache copies its comics and books out and files them like any download: into the watched series' folder when the name matches one, otherwise into the library chosen under “Put new series in”, in a folder named after the series. Other files (pictures, .nfo, text) are left out.
5. Downloads land in the torrent folder (Settings › Downloader; empty means the torrents folder inside ComicsCache's data folder). The torrent keeps its own copy there to seed until it has uploaded the share you set (100% by default); then that copy is deleted. The library's copy is never touched.
6. Torrents only download and seed while ComicsCache is open (or its server is running). They carry on where they left off the next time it starts.

## Troubleshooting

### Downloads are slow or never start

Other peers may not be able to reach you. Allow ComicsCache through the firewall, tick “Open the port on the router”, or forward the torrent port (4240 by default) on your router. In Docker, publish that port too (TCP).

### “IPv6 is switched off on this computer”

rqbit's engine needs the computer's IPv6 support, even on an IPv4-only network. Turn IPv6 back on in the network settings (it doesn't have to be used), or use another torrent client from this list.

### “No one sent the torrent's details in time”

No one with that magnet link was online for ten minutes. Try again later, or use a .torrent file.

### The torrent finished but nothing was added

It held no comics or books ComicsCache can read (CBZ, CBR, PDF, EPUB, MOBI), or the library already has the file. The download's message in the queue says which.
