---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [file-format, io-config, thumbnails, app-template, shell, look, drag-and-drop, docs, orb]
updated: 2026-11-21
---

# Files

*Zyme's own file browser, `zyme-files` (13 October 2026), and since [74] (#74, 23 October 2026) the one app for folders: the library's features are Files'. Its history lived in its `components.md` row until [135]; this file holds it now. The retired library is `archive/library.md`.*

## 1. Purpose

**One app for folders, in the desktop language, the same on every platform.** Files browses, opens and chooses files for every Zyme app (`zyme_app::pick_file`, `pick_folder`, `save_file`), and in your own folders it is a media browser too: a scalable picture grid, an inspector with tags and lineage, tag views across `~/Zyme`, Pull from the server, and the input/output folders of every app. *Eagle exists because Finder and Explorer are general-purpose. Zyme is media-first from the bottom, so the split has no reason here.*

## 2. Decided

- **Zyme builds its own file browser** (13 October 2026). *A themed GTK or Qt file manager would pull a toolkit into the suite and still look like that toolkit; `pick_file` needs one that's the same on every platform.* Its behaviour is deliberately conventional: places, breadcrumbs, back/forward/up, list and grid, sortable columns with folders first and natural order, a filter, the usual selection and keys.
- **`pick_file` opens `zyme-files --pick` on every platform**, `--folder` for folders, `--save` for the save dialog. The platform dialog is only a fallback where Files isn't installed. *Picking then works on the live ISO, which has no portal.*
- **No typed path.** You move with places, breadcrumbs and double-clicks; the breadcrumbs keep the deep end visible.
- **Nothing floats.** Rename, new folder, "Replace?" and the trash's deletes ask in a fixed strip; an error stays in the bottom bar, in the alarm hue, until the next action replaces it. What's selected is on the status rail ([337]).
- **The browser never overwrites.** A rename onto a taken name is refused; a paste onto one gets a free name (`scan 2.png`). Delete moves to the platform's trash.
- **A folder is a drawn hairline folder**, an exception to "glyphs are type" until the author designs the icons.
- **There is one app for folders: Files** (23 October 2026). *Tags, pulled-picture lineage and input/output assignments are data on folders (`.zyme-library.json`, `io.json`), so they belong to the app that shows folders. Two apps over the same folders each keep a listing, a disk check, a sidebar and a grid, and drift apart.* `zyme-library` is retired (#74). The name stays Files.
- **A folder shows its own pictures**, not its subfolders'. **Tags stay.**
- **The inspector is shown by default inside `~/Zyme`** and hidden elsewhere until toggled. **List or grid is remembered per folder.**
- **Media features appear only in your own folders** (under home, outside hidden folders); elsewhere Files is a plain file browser. **The picker and save dialogs stay lean**: no inspector, Pull, tags or badges.
- **Hidden files are Ctrl+H only** (#268): no button, *since they're rarely wanted and the terminal shows them too*, as GNOME Files and Dolphin bind it. Off at every launch and not remembered; a split's second pane starts as the first is; the pickers and save dialog honour it too.
- **`Zyme` (`~/Zyme`) heads the places**, above Home; browsing with no path opens on it. The desktop's launcher opens Files on `~/Zyme`.
- **No `xdg-utils` in the image.** Opening a file goes through Files' own freedesktop lookup (#184): the person's `mimeapps.list`, then the session's `zyme-mimeapps.list`. *The ISO has no `xdg-utils`, and `xdg-open` would find nothing there.*
- **Pictures open in Look** (#172, [111]) on a double-click or Enter; Space keeps the large view, the quick look.
- **The window stops at a minimum worked out from what it shows** ([300], #517; `core/app-feel.md` §3.15): no `min-width` or `min-height` is set on it, so the layouts' own count, and nothing is cut off at it. Each pane has its own narrowest (`Pane.narrowest`): the list's lanes (icon, size, modified, kind, 8 px spacings, padding) and 96 px for the name, or 160 px for the grid; the trash's and a tag view's wider lane makes its list wider. The sidebar (200 px) and the inspector (280 px) add theirs when shown. Above the minimum the lists, the grid, the sidebar and the inspector scroll; the inspector's Pull stays at its foot. At 100% in a test (Slint's testing backend, the fonts not the real ones): **627 × 252** for one pane in the list, and for each picker (file, folder, save, with "Replace it?" asked); 569 × 245 in the grid, where the toolbar is what counts; two panes **1054** wide, with the inspector **1335**; the trash **775**, **1350** split. A new-folder or rename prompt adds 45 px to the height. The test (`nothing_is_cut_off_at_the_minimum_size`) runs `zyme_app::testing::assert_fits_at_minimum` in each shape. *Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.*
- **It runs on Slint's Qt backend**, as every app does since #176, so drags leave the window and arrive from other programs (`core/drag-and-drop.md`).
- **"Open in Orb"** ([306], #525): the folder menu (a right-click on anything in an open folder, or on its empty background) offers it under Add to Places, and it starts Orb, the experimental voronoi viewer (`apps/orb.md`), on the folder shown: `zyme-orb FOLDER`, whatever is selected. **Only where Orb is installed**, which Files learns as the start menu does, from Orb's `.desktop` file (`zyme_io::installed`), looked for once as the window opens; so installing Orb shows it in the next Files window, and an image without Orb has the menu it always had. Not in a picker, the trash or a tag's view, where no one folder is shown. Files' own views are unchanged. *An experiment's hook: it goes if Orb does.*
- **"Show documentation" on every folder too** ([297], #514): a folder that is none of Zyme's kinds offers it as well, opening `files/file-manager`, the file manager's page (what a folder is here, moving around, the sidebar, list and grid, new folder, rename, copy, move, trash). In Files it is on a folder's menu, a single selected folder, and the empty background of an open folder; on the desktop, on a folder icon. Several selected things still offer nothing; ordinary files are unchanged. A folder of Zyme's own kind keeps its kind's entry. `zyme_filing::kinds::docs` gives the fallback (`FOLDER`), so both sides agree.
- **"Show documentation" on Zyme's own kinds of file** ([266], #447; the author's ruling of 16 November 2026, `apps/docs.md`): a `.zyme` piece, a Viz board, a `.zb` brush, a folder that is some app's input or output, and a cutout library. Last in the right-click menu, under a line, labelled exactly so, in Files and on the desktop alike; it opens Docs at the kind's entry under `files/` (`piece`, `board`, `brush`, `input-output-folders`, `cutout-library`), which Files ships. Anything else but an ordinary folder ([297]) doesn't offer it.

## 3. Leaning

*The executors' choices, consistent with the codebase; open to change.*

- **`zyme-files --show-pull`** ([341], #589): opens on `~/Zyme` (or the path given), the inspector shown whatever was chosen before, and PULL marked in the alarm hue (the heading, a "Start here" line and a ring around the button) until a pull starts. Hello's welcome opens it right after the network step. *No app can point at a control inside another's window, so Files marks its own; the person lands on the real button.*

- **Tag keys** ([396], #687): the number keys 1–9 and 0, pressed alone, tag pictures; letters aren't used. *The author's choices of 23 November 2026:* a key is given in TAGS (a tag's right-click menu: **Set key…**, then the number; **Clear key**), and a number another tag holds **moves**, the status line naming the tag that lost it ("3 now tags landscape, not portrait"). A press acts on the large view's picture while it's open (and stays on it), else on the selection, else on the picture under the pointer, else nothing; it's a toggle, adding the tag unless every one has it already, then taking it off them all ("portrait added to 3 pictures", "portrait taken off a.png"); a number no tag has says "No tag on 4". Only pictures in your own folders; never in the trash, the pickers or while a text field has the keys (the rename and new-folder prompts, the filter, the inspector's tag field). *The executor's choices:* the keys are kept in `settings.json`'s `"tags"` area (`{"keys": {"3": "portrait"}}`, `zyme_settings::tags`), not `files.json`, because each change there is read afresh and written back, so two Files windows keep each other's keys, and the tick follows the file, so a key given in one shows in the other; what the keys mean is `zyme_filing::tag_keys` (`Keys::give`, `forget`, `rename`, `toggle`), so a tag renamed or deleted later carries or drops its key. In TAGS the key stands after the name, before the count: the number in mono in a hairline box under Original, on a raised `ZKey` under Tight bevel. Set key… waiting is said in the status line ("press 1–9 or 0 for portrait's key · Esc cancels"); Esc or any other action calls it off. The tag menu's items are one list (`tag-items`) chosen by id, so New tag…, Rename and Delete ([397]) join it. **Keys sheet:** Files had none, so `?` opens `@zyme`'s `ZKeysSheet` with Files' keys and a row for each number a tag has.
- **Polling, not watching.** The open folder, TAGS and `io.json` follow the disk on a one-second tick (`zyme_filing::listing::Stamp`, shared with the desktop). *Portable and on every filesystem.*
- **One cross-process file clipboard** (`zyme_filing::clipboard`, `$XDG_RUNTIME_DIR/zyme/clipboard.json`, the per-user temp folder on macOS and Windows): the newest cut or copy from any Zyme process wins, written atomically.
- **Settings in `<config>/zyme/files.json`**: views, the grid size, the split and its folders, folded sections, kept places. Fields Files doesn't know are kept. The tag keys are the exception, kept with the person's settings in `settings.json` (Tag keys, above).
- **The library half is a crate of its own,** `zyme-filing` ([149]): `zyme_filing::{listing, ops, clipboard, tags, provenance, lineage, look, opener, metadata}`, used by the shell's desktop, Look, Viz and Z, which link no app. `pull` stays in the app (`src/pull.rs`); the server's list is read through `zyme_io::pull` (zyme-io's `pull` feature), which Settings' Pull server Test reads it with too, so Files and Settings are the programs that link an HTTP client (#288).
- **Kinds are told once, in `zyme_filing::kinds`**, for Files and the desktop alike, from what Files already knows: a bundle's extension (`.zb` a brush), a `.zyme`'s manifest through `opener::mime_type` (a board or a piece), `io.json`'s entries (an input or output), and a folder directly in `~/Zyme/cutouts` (Matte's libraries). A folder that is both an app's folder and a library is the former, the badge it shows; a link to one counts as the folder. The menu has the item for the one thing selected, or with nothing selected for the open folder, as "Use as … for ▸"; only where `zyme_app::docs::exists` finds the page, never in the trash or the pickers. *Slint can't append to an array, so each menu that can end with it is written out a second time with `ZDocs.line, ZDocs.item`.*
- **Writability is asked of the system** (a hidden probe file), not read from mode bits.
- **Drives through a thin layer** ([192], #324): `zyme_filing::drives` lists them from `lsblk --json` and mounts, unmounts and powers them off through udisks' `udisksctl` (a subprocess, as Settings drives `nmcli` and `wpctl`, so no D-Bus in the crate); udisks' own mount options (the person's uid on FAT, exFAT and NTFS; NTFS on the kernel's ntfs3, ntfs-3g after). The session, not Files, mounts a removable drive as it arrives, so it's there for a terminal and a picker as much as for Files (`core/distro.md`). Files and the session follow the drives by reading `/proc/partitions` and the mount table each tick, asking `lsblk` only when either changed and for 5 s after, while udev reads a new disk.

## 3b. Drives

*[192], #324: a flash drive or hard drive plugged in should just work.*

- **DRIVES**, under PLACES, in the pickers too: each filesystem on a disk that isn't the system's, under its label (or its size, `16 GB drive`), a mounted one with **eject** at its right. The section goes when there are none and folds like the others (`drives_folded` in `files.json`).
- **What's a drive:** a filesystem Zyme reads and writes (FAT32, exFAT, NTFS, ext4, and ext2/3, btrfs, xfs, f2fs, HFS+; ISO 9660 and UDF read-only) on a disk with nothing mounted outside `/media` and `/run/media`; the system disk, swap, the live medium and EFI system, Microsoft reserved, Windows recovery and BIOS boot partitions are never listed.
- **Removable drives mount by themselves** (USB, SD cards: lsblk's `RM` or `HOTPLUG`), when they arrive and those there at login, at `/media/user/<label>`; quietly, with no desktop icon and no pop-up. One unmounted by hand and left in stays unmounted until it's plugged in again.
- **Internal disks** other than the system's are listed, muted, and mount on a click, which then opens them. A polkit rule (`zyme-session`'s `50-zyme-drives.rules`) lets the person do it without a password.
- **Eject** takes any pane off the drive, unmounts every filesystem on its disk, then powers a removable disk off: "SCANS can be unplugged". A drive in use says so in the bottom bar ("SCANS is in use: close what's open on it, then eject it again"). An internal disk is only unmounted.
- **Plugging a drive in never changes anything on it** ([211], #352). Mounting, the session's or Files', asks udisks and nothing else: no `sudo`, no `chown`. *A root-owned top folder is also the `/` of a Linux system on an external disk and of most data disks from another Linux machine, so changing it on arrival would silently rewrite someone else's disk.*
- **A read-only drive** is a Unix filesystem (ext2/3/4, btrfs, xfs, f2fs) whose top folder the person can't write, by its owner and mode bits: a fresh `mkfs.ext4` (root's) or a disk from another system. It's listed and opens as any other, with **read-only** (mono, muted) on its row, and opening it says "DISK is read-only: right-click it in DRIVES to make it writable" in the bottom bar. FAT, exFAT and NTFS are never read-only this way: udisks mounts them with the person's uid.
- **Drop onto a drive** ([371], #648): a mounted drive's row takes a drop, boxed in ink as a place is, into its top folder. **A drop that crosses drives copies**, Ctrl or not, wherever it lands (the row, a folder on the drive, its blank area, the other pane, a step of the path, a drop from another window or the desktop): Home to the stick, the stick to Home, one stick to another. On one drive it moves, Ctrl copies, as before. "Another drive" is another filesystem, told by device ids, folder against folder ([373], #653): a dragged folder's own (a drive's top folder the drive's), a dragged file's or link's the folder it's in, against the folder it lands in (`zyme_filing::ops::drop_how`). *Why folders:* on overlayfs, which the live ISO runs from, every folder reports the overlay's device id but a file may report the layer's underneath (27 for `/home/user`, 28 for `~/.bashrc` on the 21 November ISO), so a file set against a folder read as another drive and a drag within Home copied. Folders agree on one mount whatever the filesystem, and a real second filesystem still differs, so a flash drive still copies; mount points (parsing `/proc/self/mountinfo`) were the other way, but Linux-only and a second source of truth beside `st_dev`. A dragged folder is told by itself, not the folder it's in, so a drive's top folder dragged into Home copies rather than moves. One dragged thing from another drive makes the whole drop a copy, and where a device can't be read (off Unix) a drop moves as it always has. The window answers the source with a copy then, so no source deletes what it sent. A read-only drive, its row or any folder on it, refuses a drop with its usual words ("DISK is read-only: right-click it in DRIVES to make it writable"); one not mounted refuses with "4.0 TB drive isn't mounted: click it in DRIVES to mount it", rather than mounting on a drop. Name clashes, progress and errors are Paste's. *The desktop's own drops still move as before: the rule is in `zyme-filing`, ready for it.*
- **Make writable**, in a drive's right-click menu (with **Eject**), offered for a read-only one: when the filesystem looks freshly made (nothing at its top but `lost+found`, which ext4's `mkfs` makes; btrfs, xfs and f2fs make nothing), its top folder alone is given to the person through `sudo -n chown`, and the bottom bar says "DISK is writable". Anything else at its top means it belongs to another system, and it's left as it is: "DISK belongs to another system: it has files of its own, so it's left as it is".
- **macOS and Windows** list nothing yet: their volumes come later behind the same calls (`drives::list`, `mount`, `eject`).

## 4. Open questions

- **Open with.** Every file opens in its default app; no chooser yet.
- **Ctrl can't copy a drop from outside,** and a copy-only source (a browser's download) is refused: Slint's drop event carries neither modifiers nor allowed actions (`core/drag-and-drop.md` §2).
- **Splitting `src/main.rs`** (about 5600 lines): Browser, Panes, Settings, wiring and tests, folded into the next issue that touches it.

## 5. Ideas

- Wiring an app's input and output by dragging a folder onto it, as Nodes may later.
- A typed path for those who want one, behind a key.

## 6. Research

- Eagle (eagle.cool): the library's starting point and its point of departure (`archive/library.md`).
- The freedesktop thumbnail spec and MIME apps spec, both followed as written.
- `core/drag-and-drop.md` §6.7–§6.9: the in-window drag (#32) and the move to Qt (#38, #39, #41).

## 7. MVP

**As shipped: `zyme-files` 0.35.0, in `zyme-desktop`.**

- **Browsing.** Places (`Zyme`, Home, Desktop…, the trash), breadcrumbs, back/forward/up, list and grid, sorting, filter, multi-select, keyboard navigation, hidden files (Ctrl+H). `.zyme` and `.zb` bundles are single files, never gone into. Right-click opens the shared `ZMenu` (new folder, rename, copy, cut, paste, move to trash), on an item or empty space; with the keys it's the one place the actions live.
- **Status rail** ([337], 0.32.0, `AppWindow`'s): the active pane's item count, then what's selected and its size, then the space free on the folder's disk (`df -Pk`, read again with the folder; absent in the trash, a tag view, or where `df` isn't), or a note in their place ("ejecting SCANS…"); the folder on the right as people say it (`~/Pictures`), or Trash, or the tag. The bottom bar no longer repeats the summary: it keeps failures, the questions, the pickers' buttons and the SIZE slider.
- **Pickers.** `--pick` and `--folder` choose; `--save` shows folders and files of the suggested name's extension with a name field along the bottom (selected up to its extension, the extension added if missing, "Replace <name>?" asked in the bar, a clicked file lending its name).
- **Trash.** A place in the sidebar and `zyme-files --trash`: items by original name, FROM and DELETED; Put back, Delete forever and Empty trash, both deletes asked first. Freedesktop trash on Linux, the Recycle Bin on Windows; macOS can't be listed, so the place isn't offered there.
- **Drag.** Within the window, a selection drags onto a folder, a place, a drive in DRIVES or a step of the path, boxed in ink; the Trash place throws away. Between windows and programs on Qt. **One rule for every drop ([371]): on the same drive a drop moves (Ctrl copies), onto another drive it copies, Ctrl or not**, so the originals stay where they were (§3b).
- **Box selection** in list and grid, as the desktop's band; Ctrl or Shift adds; it scrolls past the edges.
- **Media grid.** A SIZE slider (64–512px, default 120, one setting for every folder) scales the pictures, each at the cache size sharp at it; past 512 the last stretch (to 640) grows them to one column, decoded at the size shown. Rows exist only for what's on screen and a screen either side.
- **Large view.** Space on a picture shows it over its pane; Left/Right step through the pictures in the listing's order.
- **Open.** A `.zyme` opens in Z, layers whole, a Viz board in Viz, each in a window of its own, through `zyme_filing::opener` as on the desktop (#320); where neither can be started it opens flattened in Look. A picture (PNG, JPEG, WebP) opens in Look with the listing's order on its standard input (`zyme_filing::look`), which still steps through `.zyme` pieces flattened; any other file through `zyme_filing::opener`, text in Write; `open` on macOS and Windows.
- **A `.zyme`'s type** is Zyme's own, read by `zyme_filing::opener` from the bundle (a directory, which no shared-mime-info glob types): `application/x-zyme-board` when its manifest carries a board's look or a scaled, turned or flipped picture, which only Viz writes, else `application/x-zyme`; a board falls back to a piece where nothing opens boards. A board with Viz's default look and nothing transformed is a piece, which Z opens whole without loss.
- **Inspector.** A 280px column (the `info` button, I), one for the window, following the active pane. In your own folders the selection's TAGS (added and removed for every selected picture at once) and one picture's LINEAGE (a strip per sourced layer, walking `derived_from` and `derived`, server URLs resolved, "fetched from"). Elsewhere name, kind, size and modified. METADATA for one picture anywhere: ComfyUI's prompt graph and A1111's parameters in labelled fields, then every PNG text chunk, EXIF, XMP and comment raw, each with **copy**. **Nothing in it is wider than the panel** (#599, 0.32.1): the scrolling part's viewport is the panel's width and never sideways, so a long unbroken word (XMP's base64 thumbnail) wraps by character and a name or URL is elided, instead of widening the whole column past the panel's edge and its right margin. The test `the_inspectors_contents_stay_inside_the_panel` measures every element against the panel at the default and the minimum size.
- **TAGS and tag views.** Every tag in `~/Zyme`'s tree with its count (capped at 2000 folders) and its number key if it has one; a tag opens a view of its pictures from every folder, the inspector naming each one's FOLDER with **show in folder**. Its right-click menu sets or clears its key, and the key pressed alone tags or untags (§3, Tag keys).
- **Pull.** In the inspector with nothing selected, a number (50 at first; any whole number from 1 up, no upper limit since [247], #428) and **pull** fetch that many random server images not already in the folder, or all there are when fewer are new, into its top level, each recorded in `fetched`; progress and **cancel**; a hidden folder asks first, an unwritable one says so. The server is Settings ▸ Network's **Pull server** (`settings.json`'s `pull.server`, through `zyme_settings::pull`, the library alone), read as each pull starts, so a change needs no restart; nothing saved is `pull::SERVER`. On macOS and Windows, where Settings has no Network page, it is still read from the file (#288).
- **Input and output.** `in`/`out` badges on folders that are some app's input or output in `io.json`; **Use as input/output for ▸** in the menu and as inspector buttons, writing one field through `zyme_io::Watch::set`; ELSEWHERE lists `io.json` folders outside `~/Zyme`, so every app's default output (`~/Promise`, `~/Z`, in Home since [241]) is there with its `out` badge, as are the Home listing's rows for them.
- **Editable places.** PLACES, ELSEWHERE and TAGS fold; Add to Places, Remove from Places, Restore default places; places drag into order; a gone place shows muted.
- **Split view** (F3): two panes, each with its own folder, history, selection, sort and view; Tab switches; a drag into the other pane moves there.
- **Open in Orb** ([306]): where Orb is installed, the folder menu opens the folder shown in it. A failure to start Orb says so in the bottom bar.
- **Show documentation** ([266]): right-click a piece, a board, a brush, an input or output folder or a cutout library (or empty space in one of those folders) and the menu ends with it; Docs opens at `files/<kind>`. A failure to start Docs says so in the bottom bar.
- **Drives** (§3b): DRIVES lists the drives plugged in, mounted by the session as they arrive (internal disks on a click), with Eject; a read-only one marked, with Make writable for a freshly made one; in the pickers too. Linux only for now.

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
- Drives: DRIVES, Eject, mounting on arrival in the session ([192], #324, 0.24.0). Checked by tests; not yet in the VM with a `usb-storage` disk.
- Drives: a drive's row takes drops, and a drop across drives copies ([371], #648, 0.34.0). Checked by tests with given drives and a stand-in for device ids; not yet with a real flash drive. Files told by their folder, so a drag within Home on the live ISO's overlay moves ([373], #653): checked by tests with a stand-in giving a file another id than its folder; not yet dragged on the ISO.
- Drives: nothing changed by plugging one in; read-only marked, Make writable in its menu ([211], #352, 0.25.0). Checked by tests with a stand-in for udisks and `sudo`; not yet with a real ext4 drive.
- Tag keys: 1–9 and 0 set in TAGS, a press a toggle on the large view's picture, the selection or the picture under the pointer, kept in `settings.json`; `?` the Keys sheet ([396], #687, 0.35.0). Checked headless (the menu, the keys and the pointer driven through Slint's testing backend); not yet seen on screen in either look.
- Open in Orb, only where Orb is installed ([306], #525, 0.30.0). Checked headless; Orb not started from it by hand yet.
- Show documentation on every folder, the `files/file-manager` page ([297], #514, 0.29.0). Checked headless.
- Show documentation on Zyme's kinds of file, five `files/` pages, `zyme_filing::kinds` shared with the desktop ([266], #447, 0.27.0). Checked headless; not yet seen on a booted image.
- Measured: 5000 pictures on Qt offscreen, release, no frame over 33 ms scrolling top to bottom (median tick 0.36 ms at size 120, 1.9 ms at size 64).

## 8. Connects to

- **io-config:** a view onto `<config>/zyme/io.json`, beside each app's settings and Nodes.
- **thumbnails:** `zyme-thumbs`, the one cache, shared with the desktop.
- **file-format:** `.zyme` and `.zb` are single files; lineage walks `derived_from`.
- **shell:** the desktop uses `listing`, `ops`, `clipboard` and `opener` on `~/Desktop` (`core/shell.md`).
- **look:** opens pictures in Look with the order.
- **app-template:** the pickers behind `zyme_app::pick_file`, `pick_folder` and `save_file`.
- **drag-and-drop:** the first app on Qt; `core/drag-and-drop.md`.
- **orb:** where it's installed, the folder menu opens the folder shown in Orb (`apps/orb.md`).
- **docs:** ships the `files/` group (Files' own page and one per kind of file), opened by "Show documentation" here and on the desktop (`apps/docs.md`).
