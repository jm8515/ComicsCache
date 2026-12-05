---
title: How downloading works
group: Start here
order: 1
summary: ComicsCache finds wanted issues on indexers, hands them to a download client, then files the finished comic into your library by itself.
---

1. Add a library (Settings › Libraries) so ComicsCache knows where your comics live. New series are created inside the library chosen under Settings › Downloader › “Put new series in”.
2. Add your ComicVine API key (Settings › Metadata). It lets ComicsCache know which issues exist, so it can watch series and fill the wanted list. See [ComicVine API key](/wiki/comicvine/).
3. Add at least one indexer (Settings › Indexers): a Newznab site for Usenet or a Torznab feed for torrents, or sync them from Prowlarr.
4. Add a download client (Settings › Download clients): SABnzbd or NZBGet for Usenet, qBittorrent, Transmission, Deluge or rTorrent for torrents, or a blackhole folder. Torrents also work with no client at all, through the built-in torrent client. Each client has its own step-by-step guide in this wiki.
5. Watch a series (Downloader › Add series). Missing or new issues become Wanted; ComicsCache searches for them on a schedule, or straight away with “Search now”.
6. When the client reports a finished download, ComicsCache renames it, tags it, converts CBR to CBZ (if you allow it), moves it into the series folder and scans that folder. The book shows up in the library and the issue turns Downloaded.

## Troubleshooting

### Nothing ever gets downloaded

Open Downloader › Wanted: if it's empty, nothing is wanted yet (watch a series and choose “Want every issue I'm missing”). Then press “Search now” on one issue and look at Jobs: the finished job says why nothing matched.

### “No enabled download client can take nzb/torrent releases”

Your indexer returns Usenet releases but you only have a torrent client (or the other way round). Add a client of the matching kind, or a blackhole folder, which takes both.
