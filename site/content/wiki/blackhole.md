---
title: Blackhole folder
group: Download clients
order: 12
summary: The simplest option: ComicsCache drops .nzb/.torrent files into a folder your download program watches.
---

1. In your download program, find its “watched folder” option (SABnzbd: Settings › Folders › Watched Folder; qBittorrent: Options › Downloads › “Automatically add torrents from”; Transmission: “Automatically add .torrent files from”).
2. In ComicsCache open Settings › Download clients › “Add a download client”, choose “Blackhole folder” and pick that same folder.
   ![The download client form in Settings › Download clients, filled in for Blackhole folder](/img/wiki/client-blackhole.png)
3. Set your download program to save finished downloads into ComicsCache's watch folder, and turn on folder monitoring (Settings › Downloader). Finished comics are then post-processed automatically.
4. Press Test: it checks that the folder exists.

## Troubleshooting

### Files appear in the folder but nothing downloads

The download program isn't watching that folder. Check the path in its settings matches exactly.
