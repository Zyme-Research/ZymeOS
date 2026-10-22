---
type: app
status: building
priority: P1
constraint: depth
platforms: linux, mac, windows
connects: [file-format, file-browser, brush-format, recursion-server]
updated: 2026-10-22
---

# Library

## 1. Purpose

An image viewer and organiser in the spirit of Eagle (eagle.cool), for the things you make. You add any folders on the machine to its sidebar; clicking one shows its images as a grid of thumbnails you can scale from small icons to large. Tags are how you organise and find things; lineage is how a piece explains where it came from. It's the hub every export lands in, and later the place the recursion server's output arrives.

## 2. Decided

*14 October 2026.*

- **Tags organise, lineage explains.** Both are first class: tags sort and find, the lineage chain shows what a piece was made from. *This revises the 25 September premise "lineage beats tags" (`CONTEXT.md` §4.3, §5). Eagle's model of organising is right; what Zyme adds is ancestry.*
- **The files are the truth; any index is a cache** rebuilt from them and safe to delete (`CONTEXT.md` §4.3). *Copy or back up a folder and its history goes with it.*
- **The library is the folders you add.** Any folder on the machine, added to the sidebar and removed from it without touching its files. There's no library folder of its own and nothing is imported or copied. *Revised 22 October 2026: `~/Zyme` becomes its home folder (`decisions-log.md`), not built yet.* *The server's auto-import folder will simply be one more folder in the list.* The list itself is an app setting, not library data.
- **It shows `.zyme` bundles and flat images.** *Scans and exports are where lineage starts; without them every chain stops at the first `.zyme`.*
- **`derived_from` is tried as a path.** If it names a file (relative to the item's folder, or absolute) the chain links to it and keeps walking; otherwise it's shown as text, a dead end. *The real "lineage target" question (`core/file-format.md` §4) stays open.*
- **Tags live in one hidden file per folder** (`.zyme-library.json`, mapping file names to tags). *One file, no clutter, and tags travel when the folder is copied. A file moved by another app loses its tags; the library could later notice and offer to re-attach them.*
- **A tag is a plain word** (or a few: `torn paper`), up to 64 characters, with no hierarchy, groups or colour. It matches without regard to case and keeps its first spelling: `paper` typed later joins `Paper`. *Groups or hierarchy can come later without changing the file.*
- **A tag in the sidebar gathers its pictures from every folder**, not just the open one, with a count of the pictures that still exist. *That's what lets a tag organise work spread over several folders; it only reads one small file per folder.*
- **Tags apply to the selection.** Ctrl- and Shift-click select several, as in Files; adding a tag adds it to all of them, × takes it off all of them, and a tag only some have shows as "2 of 5".
- **The tag file:** `{"zyme_library": 1, "tags": {"<file name>": ["<tag>", …]}}`, sorted by file name so it diffs cleanly. It's removed once nothing in the folder is tagged, so a folder you stop tagging is left as it was. A file from a newer library is never written over: that folder's tags are read-only until the app catches up.
- **The sidebar reads All files, FOLDERS, TAGS.** *22 October 2026 (`decisions-log.md`; built in #50, 0.5.0).* **All files** is at the top: every picture across the sidebar's folders, gathered as a tag's are, watched like a folder, and where the library opens (the desktop's launcher opens it there). Then FOLDERS, the folders you've added, then TAGS. A home-wide index for All files comes later ([36]).
- **The Pool is retired** (`core/pool.md`, 22 October 2026). Its section, views, frozen caches, keep and reject, options panel, "Use as Pool" and `--pool` are gone, and the library links no HTTP client. Pulling from the server by hand comes back to the library alone ([33]).
- **A server URL in `derived_from` leads into the listed folders**, by the provenance they record, and otherwise it's shown as "on the server". The record is the folder's `.zyme-library.json`, whose `fetched` maps a file name to the URL it was pulled from (`{"zyme_library": 1, "tags": {…}, "fetched": {"a.jpg": "https://…/a.jpg"}}`); saving tags keeps it, and the file stays while either has entries. The retired Pool's `.zyme-pool.json` files (at a folder's top, and in its `.sources/<server>/`) are still read, never written, so old pulls keep their lineage. A picture with a recorded URL shows where it was fetched from.
- **Thumbnails are shared with `zyme-files`**, through one crate and one cache. *Something thumbnailed in one app is ready in the other.*

## 3. Leaning

- **The square grid is the default view**, as server output is already reviewed that way.
- **Lineage is a strip, not a graph,** in the MVP: the selected item, then what it came from, then what that came from. A `.zyme` with several sourced layers shows one strip per layer.

## 4. Open questions

- Tag groups, hierarchy or colour, and "smart folders" (saved queries such as two tags at once): which earn a place?
- Renaming or merging a tag across every folder.
- Re-attaching tags to a picture another app renamed or moved.
- Does a folder's contents include its subfolders?
- Rating, annotations, colour search: which of Eagle's other organising tools earn a place?
- Descendants: lineage points backwards, so finding what was made *from* a piece needs the index.

## 5. Ideas

- Drag from the grid into another Zyme app to import with lineage set.
- A "made from this" count on each thumbnail, once the index exists.

## 6. Research

- **Eagle (eagle.cool):** the starting point. Sidebar of folders, scalable grid, tags, smart folders, colour search.
- **Adobe Bridge, digiKam, XnView:** folder-based organisers that keep metadata beside the files (XMP sidecars), the files-as-truth model.

## 7. MVP

First cut: add and remove folders in the sidebar; a thumbnail grid with a size control; a large view of one item; a lineage strip for the selected item. No tags, no index, no search: a folder is scanned when it's opened. Second cut: tags, in `.zyme-library.json`.

**The Pool retired, 22 October 2026** (0.5.0, #50): the sidebar is All files / FOLDERS / TAGS and opens on All files; every Pool view, keep and reject, the options panel and the folder menu's "Use as Pool" are gone, and the folder right-click menu with them until it gets Remove from sidebar and Move to trash. A server URL resolves through the listed folders' provenance only. An old `library.json`'s `"pool"` is ignored; the Pool's folder isn't added to FOLDERS (add it by hand to see it).

*The three cuts below were built around the Pool and are history.*

**Third cut built 14 October 2026:** the Pool in the sidebar, keep and reject, and lineage through server URLs (`core/pool.md`, stage 3).

**Frozen caches, 15 October 2026** (0.4.0, #26): a folder the Pool's label left shows its server caches beneath it, curated and watched as above.

**The Pool's options, 14 October 2026** (0.2.0): the panel above, with "sync now" running `zyme-pool sync` (`core/pool.md`, stage 4).

**Second cut built 14 October 2026:** tags as above; the sidebar's TAGS list with counts; a tag view across every folder; Ctrl/Shift-click, Ctrl+A and Esc in the grid; the size control moved to the bottom right, as in Eagle, so the header fits a tiled window.

**First cut built 14 October 2026** (`crates/zyme-library/`, in `zyme-desktop`). The folder list and the cell size are kept in `<config>/zyme/library.json`; folders are added through `zyme_app::pick_folder`. The grid's cell size runs from 64 to 512px, and thumbnails come from `zyme-thumbs` at the cache size that's sharp at it (128, 256 or 512px, allowing for HiDPI), a smaller one showing until the larger arrives. A double-click shows the picture large, read on a worker thread; Esc, Space or a click closes it. The lineage panel walks `derived_from` and ends at a dead end ("not found") or a loop. Gaps: no arrow-key navigation in the grid; ancestors in the lineage panel can't be clicked through to; the large view scales small pictures up rather than stopping at 100%; a folder isn't watched, so new files show when it's reopened.

## 8. Connects to

- **file-format:** reads `.zyme`, its flattening and its `derived_from`.
- **file-browser:** shares the thumbnailer and cache; picks folders through it.
- **brush-format:** `.zb` brushes may show in the grid like any image.
- **recursion-server:** its output arrives in a folder the library shows.
