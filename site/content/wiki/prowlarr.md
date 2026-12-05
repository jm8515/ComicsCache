---
title: Sync indexers from Prowlarr
group: Finding comics
order: 4
summary: If you already manage indexers in Prowlarr, ComicsCache can copy them in.
---

1. In Prowlarr open Settings › General and copy the API key.
2. In ComicsCache open Settings › Indexers, fill in the Prowlarr address (for example http://localhost:9696) and the API key, press Save, then “Sync indexers from Prowlarr”.
   ![The Prowlarr box in Settings › Indexers](/img/wiki/prowlarr.png)
3. Synced indexers are marked “from Prowlarr”. Syncing again replaces them, so change them in Prowlarr rather than in ComicsCache.

## Troubleshooting

### Sync fails with “Couldn't reach Prowlarr”

Open the Prowlarr address in a browser on this computer. If it doesn't load, fix the address or port first.
