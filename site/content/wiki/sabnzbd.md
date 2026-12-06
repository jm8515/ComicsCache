---
title: SABnzbd
group: Download clients
order: 5
summary: SABnzbd downloads Usenet (NZB) releases.
---

1. In SABnzbd open the settings (gear icon) › General. Copy the “API Key” from the Security section.
2. Still in SABnzbd, open Categories and add a category called “comics”. This keeps comics apart from your other downloads.
3. In ComicsCache open Settings › Download clients › “Add a download client”. Choose SABnzbd, enter the address you use to open SABnzbd (for example http://localhost:8080), paste the API key and type the category “comics”.
   ![The download client form in Settings › Download clients, filled in for SABnzbd](/img/wiki/client-sabnzbd.png)
4. Press Save, then Test. You should see “Connected to SABnzbd” and the version.
5. Finished downloads are post-processed from the folder SABnzbd reports. ComicsCache must be able to open that folder (same computer, or the same path inside Docker).

## Troubleshooting

### Test fails with error 403 or “API Key Incorrect”

Use the full “API Key”, not the “NZB Key”. Copy it again from SABnzbd › General.

### Downloads finish but never reach the library

Check Downloader › Activity. If the message says no comic files were found, the folder SABnzbd reports isn't visible to ComicsCache: run both on the same computer or mount the folder at the same path.
