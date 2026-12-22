---
title: Customize the Home page
group: Start here
order: 3
summary: Pick the widgets on your Home page, from reading shelves to this week's releases and a chart of your publishers, and make each one bigger or smaller.
---

Your Home page is a grid of 2 to 12 widgets. Out of the box it shows the four shelves it always had: Keep Reading, On Deck, Recently Added Series and Recently Added Books. Each person who signs in has their own layout, and the desktop window and the web app share it.

![The Home page while customizing: each widget has arrows to move it, a size menu and a remove button](/img/wiki/home-customize.png)

1. On the Home page, click **Customize** (top right).
2. **Add widget** picks a new one; it goes at the end. You can have up to 12.
3. On each widget, **◀** and **▶** move it earlier or later, the size menu makes it bigger or smaller, and the bin removes it (at least 2 must stay).
4. Collections and Read Lists widgets have one more menu: show all of them, or the books of one you pick.
5. Click **Done**. Every change is saved as you make it. **Reset to default** brings back the four shelves.

## Sizes

| Size | Space | What it shows |
| --- | --- | --- |
| Small | 1 column | The headline number and the top one or two items |
| Medium | 2 columns | A row of covers, a short list, or the top publishers |
| Large | 2 columns, 2 rows | Two rows of covers, a longer list, or the top publishers with series, issues and characters |
| Wide | The whole row | A long row of covers, lists in columns, or a column chart of your publishers |

On a narrower window or a phone the grid drops to 2 columns, then 1, and widgets keep their order.

## The widgets

- **Keep Reading**, **On Deck**, **Recently Added Series**, **Recently Added Books**: the classic shelves.
- **Collections** and **Read Lists**: the lists you made, or the contents of one of them.
- **Library**: how many books and series you have, how many you've read and how many you're part-way through. Admins also see wanted issues, size on disk, pages, watched series and libraries.
- **Publishers**: series per publisher as a chart, with issue and character counts. Click a publisher to browse its series.
- **This Week's Releases** and **Coming Next Week** (admins): the pull list for the week. Series on your watchlist come first and show their wanted or downloaded status. If the week hasn't been fetched yet, the widget has a **Fetch releases** button (it needs your [ComicVine](/wiki/comicvine/) key).
- **Wanted Issues** (admins): issues the downloader is looking for.

## Characters

The Publishers widget counts the characters in your books. They come from the `Characters` field of each book's ComicInfo.xml, which ComicVine tagging fills in. After you upgrade, ComicsCache reads them once from the books you already have, in the background (see Jobs). A book's characters also show, and can be edited, on its page, and search finds books by character.
