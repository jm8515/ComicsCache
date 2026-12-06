---
title: NZBGet
group: Download clients
order: 6
summary: NZBGet downloads Usenet (NZB) releases.
---

1. In NZBGet open Settings › Security. Note ControlUsername and ControlPassword (they start as nzbget / tegbzn6789; change them).
2. Open Settings › Categories and add a category named “comics”.
3. In ComicsCache open Settings › Download clients › “Add a download client”. Choose NZBGet, enter its address (for example http://localhost:6789), the control username and password, and the category “comics”.
   ![The download client form in Settings › Download clients, filled in for NZBGet](/img/wiki/client-nzbget.png)
4. Press Save, then Test. You should see “Connected to NZBGet”.

## Troubleshooting

### Test fails with error 401

The username or password is wrong. Use the Control username and password from NZBGet › Settings › Security.

### Downloads finish but never reach the library

ComicsCache post-processes from NZBGet's destination folder; it must be readable from this computer.
