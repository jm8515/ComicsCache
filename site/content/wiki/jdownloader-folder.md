---
title: JDownloader 2 (folder watch)
group: Download clients
order: 14
summary: No network settings needed: ComicsCache drops a small .crawljob file into JDownloader's watched folder and JDownloader starts the download.
---

1. In JDownloader open Settings › Extension Modules (Plugins), find Folder Watch and turn it on.
2. Note the folder it watches. By default that's the folderwatch folder inside JDownloader's install folder.
3. In ComicsCache open Settings › Download clients › “Add a download client”, choose “JDownloader 2 (folder watch)” and pick that folder.
   ![The download client form in Settings › Download clients, filled in for JDownloader 2 (folder watch)](/img/wiki/client-jdownloader-folder.png)
4. Set JDownloader to save into ComicsCache's watch folder, and turn on folder monitoring (Settings › Downloader). Finished comics are then post-processed automatically.
5. Press Test: it checks that the folder exists.

## Troubleshooting

### The .crawljob file stays in the folder

Folder Watch is off, or JDownloader watches a different folder. Check the path in its Folder Watch settings.

### ComicsCache shows the download as snatched but never finished

Folder watch can't report progress. ComicsCache sees the comic only when it lands in the watch folder, so check where JDownloader saves finished files.
