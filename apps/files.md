---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [file-format, io-config, thumbnails, app-template, shell, look, drag-and-drop]
updated: 2026-11-07
---

# Files

*Zyme's own file browser, `zyme-files` (13 October 2026), and since [74] (#74, 23 October 2026) the one app for folders: the library's features are Files'. Its history lived in its `components.md` row until [135]; this file holds it now. The retired library is `archive/library.md`.*

## 1. Purpose

**One app for folders, in the desktop language, the same on every platform.** Files browses, opens and chooses files for every Zyme app (`zyme_app::pick_file`, `pick_folder`, `save_file`), and in your own folders it is a media browser too: a scalable picture grid, an inspector with tags and lineage, tag views across `~/Zyme`, Pull from the server, and the input/output folders of every app. *Eagle exists because Finder and Explorer are general-purpose. Zyme is media-first from the bottom, so the split has no reason here.*

## 2. Decided

- **Zyme builds its own file browser** (13 October 2026). *A themed GTK or Qt file manager would pull a toolkit into the core and still look like that toolkit; `pick_file` needs one that's the same on every platform.* Its behaviour is deliberately conventional: places, breadcrumbs, back/forward/up, list and grid, sortable columns with folders first and natural order, a filter, the usual selection and keys.
- **`pick_file` opens `zyme-files --pick` on every platform**, `--folder` for folders, `--save` for the save dialog. The platform dialog is only a fallback where Files isn't installed. *Picking then works on the live ISO, which has no portal.*
- **No typed path.** You move with places, breadcrumbs and double-clicks; the breadcrumbs keep the deep end visible.
- **Nothing floats.** Rename, new folder, "Replace?" and the trash's deletes ask in a fixed strip; an error stays in the status line, in the alarm hue, until the next action replaces it.
- **The browser never overwrites.** A rename onto a taken name is refused; a paste onto one gets a free name (`scan 2.png`). Delete moves to the platform's trash.
- **A folder is a drawn hairline folder**, an exception to "glyphs are type" until the author designs the icons.
- **There is one app for folders: Files** (23 October 2026). *Tags, pulled-picture lineage and input/output assignments are data on folders (`.zyme-library.json`, `io.json`), so they belong to the app that shows folders. Two apps over the same folders each keep a listing, a disk check, a sidebar and a grid, and drift apart.* `zyme-library` is retired (#74). The name stays Files.
- **A folder shows its own pictures**, not its subfolders'. **Tags stay.**
- **The inspector is shown by default inside `~/Zyme`** and hidden elsewhere until toggled. **List or grid is remembered per folder.**
- **Media features appear only in your own folders** (under home, outside hidden folders); elsewhere Files is a plain file browser. **The picker and save dialogs stay lean**: no inspector, Pull, tags or badges.
- **Hidden files are Ctrl+H only** (#268): no button, *since they're rarely wanted and the terminal shows them too*, as GNOME Files and Dolphin bind it. Off at every launch and not remembered; a split's second pane starts as the first is; the pickers and save dialog honour it too.
- **`Zyme` (`~/Zyme`) heads the places**, above Home; browsing with no path opens on it. The desktop's launcher opens Files on `~/Zyme`.
- **No `xdg-utils` in the core.** Opening a file goes through Files' own freedesktop lookup (#184): the person's `mimeapps.list`, then the session's `zyme-mimeapps.list`. *The ISO has no `xdg-utils`, and `xdg-open` would find nothing there.*
- **Pictures open in Look** (#172, [111]) on a double-click or Enter; Space keeps the large view, the quick look.
- **It runs on Slint's Qt backend**, as every app does since #176, so drags leave the window and arrive from other programs (`core/drag-and-drop.md`).

## 3. Leaning

*The executors' choices, consistent with the codebase; open to change.*

- **Polling, not watching.** The open folder, TAGS and `io.json` follow the disk on a one-second tick (`zyme_filing::listing::Stamp`, shared with the desktop). *Portable and on every filesystem.*
- **One cross-process file clipboard** (`zyme_filing::clipboard`, `$XDG_RUNTIME_DIR/zyme/clipboard.json`, the per-user temp folder on macOS and Windows): the newest cut or copy from any Zyme process wins, written atomically.
- **Settings in `<config>/zyme/files.json`**: views, the grid size, the split and its folders, folded sections, kept places. Fields Files doesn't know are kept.
- **The library half is a crate of its own,** `zyme-filing` ([149]): `zyme_filing::{listing, ops, clipboard, tags, provenance, lineage, look, opener, metadata}`, used by the shell's desktop, Look, Viz and Z, which link no app. `pull` stays in the app (`src/pull.rs`); the server's list is read through `zyme_io::pull` (zyme-io's `pull` feature), which Settings' Pull server Test reads it with too, so Files and Settings are the programs that link an HTTP client (#288).
- **Writability is asked of the system** (a hidden probe file), not read from mode bits.

## 4. Open questions

- **Open with.** Every file opens in its default app; no chooser yet.
- **Ctrl can't copy a drop from outside,** and a copy-only source (a browser's download) is refused: Slint's drop event carries neither modifiers nor allowed actions (`core/drag-and-drop.md` §2).
- **Tags' interface:** hotkeys for tagging, refined later.
- **Splitting `src/main.rs`** (about 5600 lines): Browser, Panes, Settings, wiring and tests, folded into the next issue that touches it.

## 5. Ideas

- Wiring an app's input and output by dragging a folder onto it, as Connections may later.
- A typed path for those who want one, behind a key.

## 6. Research

- Eagle (eagle.cool): the library's starting point and its point of departure (`archive/library.md`).
- The freedesktop thumbnail spec and MIME apps spec, both followed as written.
- `core/drag-and-drop.md` §6.7–§6.9: the in-window drag (#32) and the move to Qt (#38, #39, #41).

## 7. MVP

**As shipped: `zyme-files` 0.20.2, in `zyme-desktop`.**

- **Browsing.** Places (`Zyme`, Home, Desktop…, the trash), breadcrumbs, back/forward/up, list and grid, sorting, filter, multi-select, keyboard navigation, hidden files (Ctrl+H). `.zyme` and `.zb` bundles are single files, never gone into. Right-click opens the shared `ZMenu` (new folder, rename, copy, cut, paste, move to trash), on an item or empty space; with the keys it's the one place the actions live.
- **Pickers.** `--pick` and `--folder` choose; `--save` shows folders and files of the suggested name's extension with a name field along the bottom (selected up to its extension, the extension added if missing, "Replace <name>?" asked in the bar, a clicked file lending its name).
- **Trash.** A place in the sidebar and `zyme-files --trash`: items by original name, FROM and DELETED; Put back, Delete forever and Empty trash, both deletes asked first. Freedesktop trash on Linux, the Recycle Bin on Windows; macOS can't be listed, so the place isn't offered there.
- **Drag.** Within the window, a selection drags onto a folder, a place or a step of the path, boxed in ink; a drop moves (Ctrl copies), the Trash place throws away. Between windows and programs on Qt; a drop from outside moves.
- **Box selection** in list and grid, as the desktop's band; Ctrl or Shift adds; it scrolls past the edges.
- **Media grid.** A SIZE slider (64–512px, default 120, one setting for every folder) scales the pictures, each at the cache size sharp at it; past 512 the last stretch (to 640) grows them to one column, decoded at the size shown. Rows exist only for what's on screen and a screen either side.
- **Large view.** Space on a picture shows it over its pane; Left/Right step through the pictures in the listing's order.
- **Open.** A `.zyme` opens in Z, layers whole, a Viz board in Viz, each in a window of its own, through `zyme_filing::opener` as on the desktop (#320); where neither can be started it opens flattened in Look. A picture (PNG, JPEG, WebP) opens in Look with the listing's order on its standard input (`zyme_filing::look`), which still steps through `.zyme` pieces flattened; any other file through `zyme_filing::opener`, text in mousepad; `open` on macOS and Windows.
- **A `.zyme`'s type** is Zyme's own, read by `zyme_filing::opener` from the bundle (a directory, which no shared-mime-info glob types): `application/x-zyme-board` when its manifest carries a board's look or a scaled, turned or flipped picture, which only Viz writes, else `application/x-zyme`; a board falls back to a piece where nothing opens boards. A board with Viz's default look and nothing transformed is a piece, which Z opens whole without loss.
- **Inspector.** A 280px column (the `info` button, I), one for the window, following the active pane. In your own folders the selection's TAGS (added and removed for every selected picture at once) and one picture's LINEAGE (a strip per sourced layer, walking `derived_from` and `derived`, server URLs resolved, "fetched from"). Elsewhere name, kind, size and modified. METADATA for one picture anywhere: ComfyUI's prompt graph and A1111's parameters in labelled fields, then every PNG text chunk, EXIF, XMP and comment raw, each with **copy**.
- **TAGS and tag views.** Every tag in `~/Zyme`'s tree with its count (capped at 2000 folders); a tag opens a view of its pictures from every folder, the inspector naming each one's FOLDER with **show in folder**.
- **Pull.** In the inspector with nothing selected, a number (50, 1–500) and **pull** fetch that many random server images not already in the folder, into its top level, each recorded in `fetched`; progress and **cancel**; a hidden folder asks first, an unwritable one says so. The server is Settings ▸ Network's **Pull server** (`settings.json`'s `pull.server`, through `zyme_settings::pull`, the library alone), read as each pull starts, so a change needs no restart; nothing saved is `pull::SERVER`. On macOS and Windows, where Settings has no Network page, it is still read from the file (#288).
- **Input and output.** `in`/`out` badges on folders that are some app's input or output in `io.json`; **Use as input/output for ▸** in the menu and as inspector buttons, writing one field through `zyme_io::Watch::set`; ELSEWHERE lists `io.json` folders outside `~/Zyme`.
- **Editable places.** PLACES, ELSEWHERE and TAGS fold; Add to Places, Remove from Places, Restore default places; places drag into order; a gone place shows muted.
- **Split view** (F3): two panes, each with its own folder, history, selection, sort and view; Tab switches; a drag into the other pane moves there.

**Built** (one line each; the detail is in the WORKLOG entry):

- The browser, picker, thumbnails and never-overwrite rules (13 October 2026).
- Context menu, keys, the cross-process clipboard and the desktop sharing the library half (October 2026).
- In-window drag (#32), then Qt and drag between windows (#38, #39, #41).
- Trash place and `--trash`; the save dialog (`--save`).
- Box selection (#68, 0.8.0).
- Media grid (#69, 0.9.0), inspector (#70, 0.10.0), TAGS and tag views (#71, 0.11.0), Pull (#72, 0.12.0), input/output badges (#73, 0.13.0), the library retired (#74, 0.14.0): the merge, in five steps.
- Pull in any writable folder, hidden ones asked first (#106, 0.15.0).
- Pull from the server saved in Settings (#288, 0.22.0).
- Metadata in the inspector (#107, 0.16.0).
- Editable places (#108, 0.17.0); bottom-right buttons removed, the size slider alone ([109], 0.17.1); one column (#110, 0.17.2).
- Open in Look (#111, 0.18.0); flat-picture lineage through `derived` (#175, 0.19.0); open in the default app (#184, 0.20.0); Look opened in a window ([126], 0.20.1).
- The hidden-files button removed; Ctrl+H alone ([161], #268).
- Measured: 5000 pictures on Qt offscreen, release, no frame over 33 ms scrolling top to bottom (median tick 0.36 ms at size 120, 1.9 ms at size 64).

## 8. Connects to

- **io-config:** a view onto `<config>/zyme/io.json`, beside each app's settings and Connections.
- **thumbnails:** `zyme-thumbs`, the one cache, shared with the desktop.
- **file-format:** `.zyme` and `.zb` are single files; lineage walks `derived_from`.
- **shell:** the desktop uses `listing`, `ops`, `clipboard` and `opener` on `~/Desktop` (`core/shell.md`).
- **look:** opens pictures in Look with the order.
- **app-template:** the pickers behind `zyme_app::pick_file`, `pick_folder` and `save_file`.
- **drag-and-drop:** the first app on Qt; `core/drag-and-drop.md`.
