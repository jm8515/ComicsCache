---
title: JDownloader 2
group: Download clients
order: 13
summary: Send direct downloads (MediaFire, Pixeldrain and other file hosts) to JDownloader 2 instead of letting ComicsCache fetch them itself.
---

1. In JDownloader open Settings › Advanced Settings and type RemoteAPI in the search box.
2. Tick “RemoteAPI: Deprecated Api Enabled”. If ComicsCache runs on another computer or in a Docker container, also untick “RemoteAPI: Deprecated Api Localhost Only”. The port is “Deprecated Api Port” (3128 unless you changed it). Restart JDownloader.
3. If JDownloader runs in Docker, publish port 3128 from its container.
4. In ComicsCache open Settings › Download clients › “Add a download client”, choose “JDownloader 2” and enter its address, for example http://localhost:3128. Leave “Save path” empty to use JDownloader's own download folder.
   ![The download client form in Settings › Download clients, filled in for JDownloader 2](/img/wiki/client-jdownloader.png)
5. Press Test: it shows JDownloader's version when it can connect.
6. Set JDownloader to save into ComicsCache's watch folder (or the same folder as “Save path”), and turn on folder monitoring under Settings › Downloader, so finished comics are filed into your library.
7. Choose which file hosts to try first under Settings › Downloader › Direct-download host order.

## Troubleshooting

### Test says “answered, but not like JDownloader's API”

The Deprecated API is off, or the address points at something else. Check the two RemoteAPI settings and restart JDownloader.

### Test can't connect from Docker

Untick “Deprecated Api Localhost Only”, publish port 3128, and use the JDownloader container's name or the host's address instead of localhost.

### Downloads stay in the LinkGrabber

Releases are added with auto-start on. If they still wait, check JDownloader's LinkGrabber settings and Packagizer rules for anything that holds links back.
