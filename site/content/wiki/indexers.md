---
title: Indexers (Newznab and Torznab)
group: Finding comics
order: 3
summary: Indexers are the search engines ComicsCache asks for releases.
---

1. Open your indexer's website, sign in and find your API key (usually under Profile, My Account or API).
2. In ComicsCache open Settings › Indexers › “Add an indexer”. Choose Newznab (Usenet) or Torznab (torrents), give it a name, paste the site's address (for example https://indexer.example) and the API key.
   ![The Add an indexer form in Settings › Indexers](/img/wiki/indexer.png)
3. Keep the category 7030 (Comics) unless your indexer uses a different comics category. Several categories can be separated with commas.
4. Press Save, then Test. “answered correctly” means ComicsCache can search it.
5. For a plain RSS feed or a direct-download site choose “Raw RSS feed” or “Direct download”, and put {query} in the address where the search words go.

## Troubleshooting

### Test says “refused: check the API key”

The site rejected the key. Copy it again, and check that your account is allowed to use the API.

### Test says it answered “but not like a newznab indexer”

The address is probably the website's home page. Use the API address the site gives for apps (Sonarr/Mylar settings usually show it).
