---
title: ComicVine API key
group: Start here
order: 2
summary: ComicVine is the free comic database ComicsCache uses to list every issue of a series and the weekly releases.
---

1. Create a free account at comicvine.gamespot.com and open comicvine.gamespot.com/api while signed in. Your API key is shown on that page.
2. In ComicsCache open Settings › Metadata, paste the key into “ComicVine API key” and press Save. The key is stored encrypted.
3. Leave “Time between ComicVine requests” at 1100 ms or more: ComicVine blocks keys that ask too quickly. Answers are kept for the hours you choose, so repeated look-ups are free.

## Troubleshooting

### “ComicVine error: Invalid API Key”

Copy the key again from comicvine.gamespot.com/api without spaces, save it, and try again.

### Searches are slow or answer 420/429

ComicVine is rate-limiting you. ComicsCache waits and retries by itself; raise the time between requests if it keeps happening.
