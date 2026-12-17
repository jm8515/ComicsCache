---
title: Create your own CBZ
group: Other help
order: 15
summary: Turn a folder of scans, a handful of images, a PDF or a CBR into a CBZ, with optional details, filed straight into your library.
---

Open **Create CBZ** in the left-hand menu of the desktop app (Windows, macOS and Linux). It's for admins.

ComicsCache writes **CBZ** only. A CBR is a RAR archive, and RAR files can only be written with WinRAR's licensed tool, so ComicsCache can read CBR but not make one. Every comic reader opens CBZ, and you can turn a CBR into a CBZ here.

## 1. Pages

Pick where the pages come from:

- **Folder of images**: every image in the folder and its subfolders, in name order (page2 comes before page10).
- **Pick images**: choose images one by one. Add more, move them up or down, remove any, or sort them by name. The first one is the cover.
- **PDF**: a scanned comic PDF. Each page's picture becomes a page. Text-only PDFs can't be turned into images.
- **CBR to CBZ**: repacks a CBR (or another CBZ) as a new CBZ. The details already in the file are loaded into the form.

Pages are stored in the new file as `001.jpg`, `002.png` and so on, so every reader keeps the order. Your source files are only read; nothing is changed or deleted.

## 2. Details (optional)

Tick **Write a ComicInfo.xml with these details** to fill in the series, issue number, title, date, publisher, creators and more (**More details** shows every ComicInfo field). Readers such as ComicsCache, Komga and ComicRack show these details.

**Find on ComicVine** searches for the series you typed. Press **Use this** next to the right one, and the issue with your issue number is filled in: credits, cover date, summary, characters and story arcs. This needs your ComicVine API key in Settings › Metadata.

## 3. Save

- **File it in my library** works once the details name at least a series. The file goes into the series folder your library already has for it, or into a new folder named with your folder format (Settings › Downloader, `$Series ($Year)` by default) and file format (`$Series $Issue ($Year)`). The page shows the exact path before you create it. The new book appears in the library straight away.
- **Choose where to save it**: you pick the folder and file name. If that's inside one of your libraries, the book is added to it too.

Press **Create CBZ**. The work runs in the background; follow it under **Jobs**.

## Troubleshooting

### "already exists"

ComicsCache never replaces a file. Change the issue number or title, or choose another name.

### "This PDF page has no picture to show"

The PDF holds text and drawings rather than one picture per page. Those can't be turned into comic pages yet.
