---
type: app
status: retired
priority: P1
constraint: depth
platforms: linux, mac, windows
connects: [file-format, file-browser, brush-format, recursion-server]
updated: 2026-11-04
---

# Library

> **Retired 23 October 2026** (`decisions-log.md`, 2026-10-23, "the library merges into Files"; removed in #74). There is one app for folders, Files (`zyme-files`): the media grid and large view (#69), the inspector with tags, lineage and "fetched from" (#70), TAGS and tag views (#71), Pull (#72) and the input/output badges, menus and ELSEWHERE (#73) are Files' now, shown in your own folders (Pull, since #106, in any folder you can write to, asked first in a hidden one). `zyme-library`, its `library.json` folder list and its `.desktop` entry are gone; `Zyme` heads Files' places and the desktop's launcher opens Files on `~/Zyme`. Tags are still kept in each folder's `.zyme-library.json`, read and written by `zyme_files::tags`. Everything below is history, kept as it was. *Moved to `archive/` on 4 November 2026 ([135]); Files' own piece file is `apps/files.md`.*

## 1. Purpose

An image viewer and organiser in the spirit of Eagle (eagle.cool), for the things you make. Its home is `~/Zyme`, whose folders fill its sidebar, and you can add any other folders on the machine; clicking one shows its images as a grid of thumbnails you can scale from small icons to large. Tags are how you organise and find things; lineage is how a piece explains where it came from. It's the hub every export lands in, and later the place the recursion server's output arrives.

## 2. Decided

*14 October 2026.*

- **Tags organise, lineage explains.** Both are first class: tags sort and find, the lineage chain shows what a piece was made from. *This revises the 25 September premise "lineage beats tags" (`CONTEXT.md` §4.3, §5). Eagle's model of organising is right; what Zyme adds is ancestry.*
- **The files are the truth; any index is a cache** rebuilt from them and safe to delete (`CONTEXT.md` §4.3). *Copy or back up a folder and its history goes with it.*
- **The library is `~/Zyme` and the folders you add.** *Revised 22 October 2026 (`decisions-log.md`; built in #51, 0.6.0): it was "the folders you add, with no folder of its own".* `~/Zyme` (capitalised, in the home folder on every platform; *`~/Library` collides with macOS's own*) is its home, made if missing by the library at start and by `zyme-session` at login. FOLDERS shows the folders inside it as a tree, then any added from elsewhere with Add folder, also as trees. Pictures loose in `~/Zyme` itself show in its own row, `Zyme`. Nothing is imported or copied. The added folders, the hidden ones and the folder last open are an app setting (`<config>/zyme/library.json`: `folders`, `hidden`, `size`, `last_folder`), not library data.
- **New folder makes `~/Zyme/untitled folder`** (`untitled folder 2`… if taken) through `zyme_files::ops`, opens it, and opens its name for inline rename: Enter renames, Escape keeps the name, a press elsewhere in the sidebar confirms what was typed, as on the desktop.
- **A folder's right-click menu** (the shared `ZMenu`) offers Rename, **Remove from sidebar** (stops watching it, never touches its files) and **Move to trash** (stops watching it and sends it to the platform's trash through `zyme_files::ops::trash`). Removing an added folder takes it off the list; removing a folder inside `~/Zyme` (or below an added folder) hides it, by path, in `library.json`'s `hidden`. **Show hidden folders** in the menu of `~/Zyme`'s folders, and of the FOLDERS heading (so they can come back when every folder is hidden), brings them all back. Adding `~/Zyme` or a folder inside it through Add folder lists nothing new: it un-hides and opens it.
- **It shows `.zyme` bundles and flat images.** *Scans and exports are where lineage starts; without them every chain stops at the first `.zyme`.*
- **`derived_from` is tried as a path.** If it names a file (relative to the item's folder, or absolute) the chain links to it and keeps walking; otherwise it's shown as text, a dead end. *The real "lineage target" question (`core/file-format.md` §4) stays open.*
- **Tags live in one hidden file per folder** (`.zyme-library.json`, mapping file names to tags). *One file, no clutter, and tags travel when the folder is copied. A file moved by another app loses its tags; the library could later notice and offer to re-attach them.*
- **A tag is a plain word** (or a few: `torn paper`), up to 64 characters, with no hierarchy, groups or colour. It matches without regard to case and keeps its first spelling: `paper` typed later joins `Paper`. *Groups or hierarchy can come later without changing the file.*
- **A tag in the sidebar gathers its pictures from every folder**, not just the open one, with a count of the pictures that still exist. *That's what lets a tag organise work spread over several folders; it only reads one small file per folder.*
- **Tags apply to the selection.** Ctrl- and Shift-click select several, as in Files; adding a tag adds it to all of them, × takes it off all of them, and a tag only some have shows as "2 of 5".
- **The tag file:** `{"zyme_library": 1, "tags": {"<file name>": ["<tag>", …]}}`, sorted by file name so it diffs cleanly. It's removed once nothing in the folder is tagged, so a folder you stop tagging is left as it was. A file from a newer library is never written over: that folder's tags are read-only until the app catches up.
- **The sidebar reads FOLDERS, then TAGS, and `Zyme` is at the top.** *Revised 22 October 2026 (`decisions-log.md`; built in #63, 0.10.0): it was "All files, FOLDERS, TAGS", opening on All files (#50), and All files' home-wide index (#55, 0.9.0) is reverted.* FOLDERS' first row is `~/Zyme` itself, labelled `Zyme`: its loose pictures (not its subfolders'), with its folders nested beneath it (unfolded at start; it folds like any row). It's a folder view in every way (Pull, badges, an app's input or output), but its menu has only New folder, Use as input/output for ▸ and Show hidden folders: it's never renamed, taken off the sidebar or trashed. The added folders' trees follow, then TAGS. The library opens on the last folder that was open (`last_folder` in `library.json`, saved as it changes) if it's still there and in the sidebar, else on `Zyme`; the desktop's launcher opens it the same way, with no argument. A folder view whose folder vanished leaves for `Zyme`. The tag list and lineage read every folder in the trees, all the way down (at most 2000 folders, hidden ones skipped). *All files crawled every mount, which meant a huge drive on the author's workstation and the host's repo over 9p in the VM; bringing it back is parked in [39].*
- **The Pool is retired** (`archive/pool.md`, 22 October 2026). Its section, views, frozen caches, keep and reject, options panel, "Use as Pool" and `--pool` are gone. Pulling from the server by hand came back to the library alone (#52, below).
- **Pull fetches from the server into the open folder, by hand** (`decisions-log.md`, 22 October 2026; built in #52, 0.7.0). The server is one flat folder of images with a directory listing, at one built-in address (`pull::SERVER`, for now the recursion server's favourites; later set in the OS settings). With a folder open, the header has a number (50 to start, 1–500, brought into range when pulled) and **pull**; on a tag view the button is disabled and the header says "Open a folder to pull into it". A pull reads the server's `index.json` if it has one, else its listing, picks that many images at random whose file names aren't anywhere in the open folder or its subfolders (without regard to case; no hashes), and downloads each into the folder's top level beside its place, renamed in (64 MB at most each). Fewer new than asked: it pulls what there is and says so. It runs on a thread of its own: the header shows "Pulling 12 of 50" (naming the folder when another view is open), the grid keeps working and pictures show as they land, **cancel** stops it at once and keeps what arrived. It carries on into the folder it started on whatever opens meanwhile; one pull at a time. Failures go to the status line in the alarm hue and to stderr; how a pull went stays in the header while its folder is open. No cap, no eviction, no memory: a deleted picture can come back. The library links `ureq` (rustls with its own roots); Promise and the session link no HTTP client.
- **A server URL in `derived_from` leads into the listed folders**, by the provenance they record, and otherwise it's shown as "on the server". The record is the folder's `.zyme-library.json`, whose `fetched` maps a file name to where a pull fetched it from: its server URL and the server's name for it (`{"zyme_library": 1, "tags": {…}, "fetched": {"a.jpg": {"url": "https://…/a.jpg", "name": "a.jpg"}}}`; a bare URL, as #50 wrote it, is read too). A pull writes it as each picture lands; it describes what's present, so an entry whose file has gone is dropped the next time the file is saved. Saving tags keeps the rest, and the file stays while either has entries. A picture moved into a subfolder loses its entry, as it loses its tags. The retired Pool's `.zyme-pool.json` files (at a folder's top, and in its `.sources/<server>/`) are still read, never written, so old pulls keep their lineage. A picture with a recorded URL shows where it was fetched from.
- **A flat picture's `derived` record is walked like `derived_from`** *(3 November 2026, [114], #175; `core/file-format.md` §2)*. The same `.zyme-library.json` maps a file name to what it was made from, `{"from": "<path>", "how": "<text>"}`, written by Matte's `--run` and Shotgun's export. Files' lineage shows it as the picture's "made from" strip, linking and walking on through pieces and other recorded pictures; a picture both made and fetched shows both. Kept, dropped and left behind on a move exactly as `fetched` is; fields Files doesn't know are kept when it saves tags.
- **A folder that's an app's input or output says so, and its menu makes it one** (`decisions-log.md`, 22 October 2026; built in #54, 0.8.0). The library is a view onto `<config>/zyme/io.json` (`zyme_io::Watch`), like an app's own settings. A folder in FOLDERS that some app draws from carries an `in` badge after its name, and one that some app saves to an `out` badge: mono, in a hairline box. Hovering a badge lists the apps and the role, a line each ("Input for Promise"), in a tip under it. A folder's menu has **Use as input for ▸** (the apps that take an input) and **Use as output for ▸** (every app in the file); each opens a second `ZMenu` where the first stood, the apps by name (`brush-designer` reads Brush designer), the one already on this folder checked (✓). Choosing one writes that one field of that app's entry, read afresh, so nothing else in the file changes. The file is re-read on the 1-second tick (one `stat` when unchanged), so a change made in Promise's settings, or anywhere else, shows within a second. Paths match exactly as written in the file.
- **Thumbnails are shared with `zyme-files`**, through one crate and one cache. *Something thumbnailed in one app is ready in the other.*

## 3. Leaning

- **The square grid is the default view**, as server output is already reviewed that way.
- **Lineage is a strip, not a graph,** in the MVP: the selected item, then what it came from, then what that came from. A `.zyme` with several sourced layers shows one strip per layer.

## 4. Open questions

- Tag groups, hierarchy or colour, and "smart folders" (saved queries such as two tags at once): which earn a place?
- Renaming or merging a tag across every folder.
- Re-attaching tags to a picture another app renamed or moved.
- Does a folder's contents include its subfolders? *For now a folder view shows its own pictures and its subfolders sit under it in the tree; a tag reaches all the way down.*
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

**All files removed, 22 October 2026** (0.10.0, #63): [36]'s home-wide index (`src/index.rs`, `<cache>/zyme/library-index.json`, its rescan thread) reverted, and the All files row with it; `Zyme` tops FOLDERS (§2); the library reopens on `last_folder`. Kept from [36]: the grid makes cells, and keeps thumbnails, only for what's on screen and a screen either side (`on-screen(first, end)` in `app.slint`, `Library::shown`).

**Input/output badges, 22 October 2026** (0.8.0, #54): the `in`/`out` badges with their hover tip, and "Use as input for ▸" / "Use as output for ▸" in every folder's menu (§2), through `zyme-io` 0.3.0's `Watch`.

**Pull, 22 October 2026** (0.7.0, #52): the header's number field, **pull** and **cancel** (§2); `src/pull.rs`, adapted from the retired Pool's sync, on a thread per pull reporting back to the UI thread, which records each picture's provenance. `fetched` entries became `{url, name}`.

**`~/Zyme`, 22 October 2026** (0.6.0, #51): the home folder, made at start; FOLDERS as trees (a ▸/▾ disclosure in mono, 12px a level; the tree opens folded and what's unfolded isn't saved), followed once a second, `~/Zyme`'s first, then the added folders; New folder beside Add folder; the folder menu (Rename, Remove from sidebar, Move to trash, Show hidden folders) and a menu on the FOLDERS heading (New folder, Add folder…, Show hidden folders). A folder view whose folder vanished left for All files (`Zyme` since #63). An added folder at or inside `~/Zyme`, from an older `library.json`, is let go (the tree shows it). Lineage looks for a server URL's provenance in every folder in the trees.

**The Pool retired, 22 October 2026** (0.5.0, #50): the sidebar is All files / FOLDERS / TAGS and opens on All files; every Pool view, keep and reject, the options panel and the folder menu's "Use as Pool" are gone, and the folder right-click menu with them until it gets Remove from sidebar and Move to trash. A server URL resolves through the listed folders' provenance only. An old `library.json`'s `"pool"` is ignored; the Pool's folder isn't added to FOLDERS (add it by hand to see it).

*The three cuts below were built around the Pool and are history.*

**Third cut built 14 October 2026:** the Pool in the sidebar, keep and reject, and lineage through server URLs (`archive/pool.md`, stage 3).

**Frozen caches, 15 October 2026** (0.4.0, #26): a folder the Pool's label left shows its server caches beneath it, curated and watched as above.

**The Pool's options, 14 October 2026** (0.2.0): the panel above, with "sync now" running `zyme-pool sync` (`archive/pool.md`, stage 4).

**Second cut built 14 October 2026:** tags as above; the sidebar's TAGS list with counts; a tag view across every folder; Ctrl/Shift-click, Ctrl+A and Esc in the grid; the size control moved to the bottom right, as in Eagle, so the header fits a tiled window.

**First cut built 14 October 2026** (`crates/zyme-library/`, in `zyme-desktop`). The folder list and the cell size are kept in `<config>/zyme/library.json`; folders are added through `zyme_app::pick_folder`. The grid's cell size runs from 64 to 512px, and thumbnails come from `zyme-thumbs` at the cache size that's sharp at it (128, 256 or 512px, allowing for HiDPI), a smaller one showing until the larger arrives. A double-click shows the picture large, read on a worker thread; Esc, Space or a click closes it. The lineage panel walks `derived_from` and ends at a dead end ("not found") or a loop. Gaps: no arrow-key navigation in the grid; ancestors in the lineage panel can't be clicked through to; the large view scales small pictures up rather than stopping at 100%; a folder isn't watched, so new files show when it's reopened.

## 8. Connects to

- **file-format:** reads `.zyme`, its flattening and its `derived_from`.
- **file-browser:** shares the thumbnailer and cache; picks folders through it.
- **brush-format:** `.zb` brushes may show in the grid like any image.
- **recursion-server:** its output arrives in a folder the library shows.
