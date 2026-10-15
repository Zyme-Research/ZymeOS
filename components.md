# Components — the build registry

*Every piece Zyme OS needs, in one table per area. This is where to look to see what exists, what's in progress and what's left. Created 13 October 2026; it supersedes `apps/_catalogue.md` as the registry.*

**Rules**

- A component gets a folder only when work on it starts: code in `crates/zyme-<slug>/`, notes in `apps/<slug>.md` or `core/<slug>.md`. Don't pre-create empty ones (`CONTEXT.md` §10). An empty directory under `crates/` breaks the Cargo workspace.
- When a status, priority or location changes, update the row here, the piece file's front matter, and the `updated:` line below.
- New ideas get a row first, before any file.

**Status:** `idea` → `exploring` → `specced` → `building` → `shipped`, or `parked`. `external` means it lives outside this repo.
**Priority:** P1 / P2 / P3 / unranked. *The ranking is still to be done properly (`CONTEXT.md` §8, "Catalogue ranking pass"). New rows start unranked.*
**Phase:** the roadmap phase in `CONTEXT.md` §6.

updated: 2026-10-14

---

## Core libraries

Shared code that every app consumes.

| Component | What it is | Status | Priority | Phase | Lives in |
|---|---|---|---|---|---|
| `.zyme` format | Layered file format: a JSON manifest plus PNG chunks named by BLAKE3 hash, positioned layers, five blend modes, `derived_from` lineage. The `zyme-format` crate (no GPU) reads, writes, flattens and exports it; `save_as` writes a whole new bundle beside the target and swaps it in, so saving over a piece never loses it. `zyme-files` thumbnails it; no app edits it yet. | building | P1 | 1 | `core/file-format.md`, `crates/zyme-format/` |
| Brush format | A brush is a greyscale mask in a `.zb` bundle (manifest, 16-bit mask, optional recipe), read by every app through a small `zyme-brush` crate (no GPU). What a brush does when used is each app's call. | building | P1 | 1 | `core/brush-format.md`, `crates/zyme-brush/` |
| Thumbnails | `zyme-thumbs`: thumbnails made on worker threads and cached the freedesktop way (128, 256 and 512px), for rasters and Zyme's bundles, plus `is_bundle`. Shared by `zyme-files` and the library, so they share one cache. No UI toolkit. | building | P1 | 1 | `crates/zyme-thumbs/` |
| Project manifest | Project = directory + manifest, so moving between apps is a click. | idea | unranked | 2 | — |
| App template | `zyme-app`: the desktop language as a Slint library (`@zyme`: `Theme`, `AppWindow`, embedded fonts) plus `init`, which picks the wgpu renderer and sets the `app_id`. Shared controls in `@zyme/controls.slint`: `ZButton`, `ZSlider`, `ZField`, and `ZMenu`, the right-click menu (items with shortcut hints, disabled items and separators; an overlay drawn inside the window that opens it, so it works in layer-shell surfaces too). `zyme_app::pick_file` and `pick_folder` are where every app chooses a file or folder, and `save_file(title, suggested)` where it asks where to save: they open Zyme's file browser (`zyme-files --pick`, with `--folder` for folders, or `--save`), and the platform dialog only where that isn't installed. The shell uses its tokens too. `build/zbuild new <slug>` writes a new app on it from `build/template/`; `zyme-hello` is the first app on it. | building | P1 | 1 | `crates/zyme-app/`, `build/template/` |
| Design system | Machine-readable visual language (tokens, components) shared by the apps and the shell. Its first code form is `zyme-app`'s `theme.slint`. | idea | unranked | 3 | — |

## Shell — the desktop environment

One shell, built in-house, for both the Linux session and the contained world on macOS and Windows (`CONTEXT.md` §4.2). Built in **Slint**, rendered through wgpu (decided 13 October 2026). Started ahead of the roadmap on purpose: a working desktop to populate. It draws in two shapes: one ordinary window (`cargo run -p zyme-shell`, the contained world's shape), or `--panels`, one `wlr-layer-shell` surface per piece, which is how the Linux session runs it (`src/panels.rs`).

| Component | What it is | Status | Priority | Phase | Lives in |
|---|---|---|---|---|---|
| Session / compositor | Wayfire (decided 13 October 2026), configured to manage windows and stay out of the way; it starts `zyme-shell --panels`. `zyme-session` is the launcher, the config and a tty1 login hook. | building | unranked | 7, pulled forward | `crates/zyme-session/` |
| Start menu (launcher) | Search and launch apps. 380px panel standing on the taskbar at bottom left; opened by the logo or Ctrl+Space (in panels mode the compositor binds the shortcut to `pkill -USR1 -x zyme-shell`), Up/Down/Enter to pick. In panels mode it is an overlay surface holding the keyboard while open. Lists apps from `.desktop` files carrying `X-Zyme-Glyph` and starts them as processes. | exploring | unranked | 7, pulled forward | `crates/zyme-shell/` |
| Top bar | Clock, workspaces, a few status items. Skeleton: 44px bar, workspace micro cells (static, no compositor yet), mono clock. | exploring | unranked | 7, pulled forward | `crates/zyme-shell/` |
| Taskbar (dock) | Running apps, nothing pinned: one cell per app with an open window, from the compositor's window list (`wlr-foreign-toplevel-management`). The rule follows focus; a click focuses the app. Without that protocol it tracks the processes the shell started. Full-width 44px bar, Zyme logo as start button, two-letter mono glyphs, focused app marked by a 3px rule. | exploring | unranked | 7, pulled forward | `crates/zyme-shell/` |
| Desktop | What sits on the wallpaper: the Pool, pinned first (a double-click opens it in the library, `zyme-library --pool`), the Trash after it (a double-click or Open opens `zyme-files --trash`; its glyph, a hairline bin, shows empty or full, read on the 1-second tick; its menu is Open and Empty trash, disabled when empty and asked first in a second `ZMenu` standing where the first was; it's never renamed, copied or trashed, and its cell is saved under `"trash"` in the layout file), then the contents of the platform's Desktop folder (`~/Desktop`, or the XDG user dir; created if missing), dot-files hidden, on a snapping grid of 104px cells (96px tiles, 24px margin). Icons are dragged where you want them (the whole selection moves together, keeping its shape) and snap to the nearest free cell on drop; they never overlap. Positions are kept in a hidden `~/Desktop/.zyme-desktop.json` (file name → cell, the Pool in its own field), written only once something has been arranged; entries for gone files are dropped on save, and shell renames keep their cell. Icons with no saved cell take the first free cell column-first in the order they arrived, and a saved cell off a smaller screen is drawn at the nearest free cell that fits. A drag on bare wallpaper draws a band that selects the icons it touches (Ctrl adds). Dragging onto a folder, the Pool or the Trash lights it up as a drop target; on the Trash, letting go sends what's dragged to the trash (Ctrl or not; a dragged Pool or Trash only moves cells); on a folder or the Pool it moves what's dragged into it (Ctrl copies) through `zyme_files::ops::paste`, which never overwrites (` 2`, ` 3`…), refuses a folder into itself and copies then deletes across disks. The Pool's folder comes from `zyme_pool::ensure` at the drop, and things land at its top, never in `.sources/`; a dragged Pool only moves cells. Failures go to stderr, as every shell error does. Thumbnails from `zyme-thumbs` for images and bundles, a folder glyph for folders, the kind as type for other files. Polled once a second (`zyme_files::listing::Stamp`, shared with `zyme-files` and the library), so changes made outside the shell show up. Click selects, Ctrl/Shift-click extend, bare wallpaper clears; double-click opens folders in `zyme-files` and files in the platform's default app. Right-click on bare wallpaper opens the shared `ZMenu` with New folder: it makes `untitled folder` (`untitled folder 2`… if taken) through `zyme_files::ops`, puts it at the free cell nearest the right-click, selects it and opens its name for inline rename (Enter renames, Escape keeps the name, a press elsewhere confirms). Right-click on an icon (selecting it first if it wasn't) opens the icon menu for the selection: Open (as a double-click, for each), Rename (one icon only, the same inline rename) and Move to trash (the platform's trash through `zyme_files::ops::trash`); the Pool alone gets only Open, and is never trashed. The icon menu also has Copy and Cut, and the wallpaper menu Paste (disabled while the clipboard is empty), through the file clipboard shared with `zyme-files` (`zyme_files::clipboard`): pasted items land at the free cells nearest the right-click (Ctrl+V: the first free cells), selected; a pasted cut is cleared; gone paths are skipped and said on stderr. The Pool is never copied or cut. Enter, Ctrl+C/X/V, F2 and Delete do the same while the desktop has the keyboard. On the wallpaper's layer-shell surface in the session (which takes the keyboard on demand, for the modifiers, inline rename and the icon keys), and in the one window of the contained world. Gaps: no drag and drop between windows (#11; what Slint and the shell can do, and the plan, are in `core/drag-and-drop.md`). | building | unranked | 7, pulled forward | `crates/zyme-shell/src/desktop.rs`, `crates/zyme-shell/src/arrange.rs`, `crates/zyme-shell/ui/desktop-icons.slint` |
| File browser | `zyme-files`: Zyme's own way to browse, open and choose files, in the desktop language and the same on every platform. Places, breadcrumbs, back/forward/up, list and grid views (with thumbnails, cached the freedesktop way), sorting, filter, multi-select, keyboard navigation, new folder, rename, copy/cut/paste, move to trash. `.zyme` and `.zb` bundles are listed, picked and thumbnailed as single files, never gone into. `--pick` is the picker `zyme_app::pick_file` opens; `--save` is the save dialog `zyme_app::save_file` opens: the browser showing folders and files of the suggested name's extension, with a name field along the bottom (the name selected up to its extension; Enter saves, Escape cancels), the extension added if the typed name lacks it, "Replace <name>?" asked in the same bar for a taken name, and a clicked file or bundle lending its name. Its folder listing (`zyme_files::listing`) and file operations (`zyme_files::ops`: new folder, rename, paste, trash, free names) and the cross-process file clipboard (`zyme_files::clipboard`: `$XDG_RUNTIME_DIR/zyme/clipboard.json`, the per-user temp folder on macOS and Windows; newest cut/copy from any Zyme process wins, written atomically) are also a library, which the shell's desktop uses on `~/Desktop`. In `zyme-desktop`. Right-click opens the shared `ZMenu` (new folder, rename, copy, cut, paste, move to trash). **Trash** is a place in the sidebar (not while picking or saving), and `zyme-files --trash` opens on it: items listed by original name, with the folder each came from (FROM) and when it was deleted (DELETED); right-click Put back (back where it came from, ` 2` if the name is taken, the folder made again if it's gone) and Delete forever, plus an Empty trash button, both deletes asked first in the bottom bar as "Replace?" is; Delete asks to delete forever there; paste, rename, new folder, copy and cut aren't offered. Through `zyme_files::ops` (`trashed`, `put_back`, `delete_forever`, `empty_trash`, `trash_is_empty`) on the `trash` crate's `os_limited` API: the freedesktop trash (home and per-disk) on Linux, the Recycle Bin on Windows (a taken name is refused there, not numbered); macOS can't be listed, so the trash place isn't offered and `--trash` says so. The open folder follows the disk, polled once a second with `zyme_files::listing::Stamp` (the desktop's and the library's too), keeping the selection, scroll and any open prompt. Gaps: no drag and drop yet; opening a file relies on the platform's default app. | building | unranked | — | `crates/zyme-files/` |
| Terminal | `zyme-terminal`: Debian's `foot`, started with Zyme's colours, type and spacing (`foot.ini`) under its own app id, and listed in the start menu. Not built in-house. Linux only: the contained world leaves terminals to the host. | building | unranked | — | `build/meta/zyme-terminal/` |
| Shutdown ritual | The machine's own way of ending a session, distinct from quitting. | idea | unranked | 5 | — |
| Contained-world host | The full-screen macOS/Windows app that runs the shell and hosts the sub-apps. How the sub-apps run inside it is still open (§8, "Contained-world shell"). | idea | unranked | 5 | — |

## Apps

| Component | What it is | Constraint | Status | Priority | Phase | Lives in |
|---|---|---|---|---|---|---|
| Brush designer | A simple shader tool that builds brush masks from noise, image and shape sources through a linear stack of operations (levels, threshold, blur, invert, warp, combine), rendered in wgpu compute passes and saved as `.zb`. MVP built; in `zyme-desktop`. | depth | building | P1 | 1 | `crates/zyme-brush-designer/`, `core/brush-format.md` |
| Library / curatorial tool | An Eagle-like image viewer and organiser: any folders you add, a scalable thumbnail grid; tags organise, lineage explains. Files are the truth; tags in a hidden `.zyme-library.json` per folder. Built: folders, grid, large view, lineage panel, tags (plain words, gathered across folders, applied to a multi-selection), the Pool in the sidebar with keep and reject and its options panel, "Use as Pool" on a folder's right-click menu, lineage through server URLs; the folder or Pool view on screen follows the disk once a second (`zyme_files::listing::Stamp`; the Pool's whole tree, server caches included); in `zyme-desktop`. | depth | building | P1 | 1 | `apps/library.md`, `crates/zyme-library/` |
| Promise | A collage tool with no undo: pictures drop in blind from the Pool as layers, worked with blur, noise, erase, smudge, warp and five blend modes. Each tool has a stroke budget per composition and its button fades as it runs down. Writes `.zyme` with lineage. MVP built; in `zyme-desktop`. | other | building | P1 | 1 | `apps/promise.md`, `crates/zyme-promise/` |
| Texture engine | Paper substrates from modulated noise seeded with real scans. | depth | idea | P2 | 4 | — |
| Time-based collage tool | Collage under a clock. | time | idea | P3 | 4 | — |
| Social time-attack | Shared deck, shared clock, star voting. Single-player first. | social | idea | P3 | 8 | — |
| The Composter | The recycle bin as a creative app: trashed files blend into each other. | chance | idea | unranked | — | `apps/composter.md` *(not yet in repo)* |
| Zyme (desktop) | Card-deck collage. Electron, migrating to Tauri later. | chance | external | P1 | — | own repo |
| Zyme (iOS) | Mobile pull-and-commit sketching. | time | external | P2 | — | own repo |

## Distro

| Component | What it is | Status | Priority | Phase | Lives in |
|---|---|---|---|---|---|
| Package build | Builds every workspace crate into a `.deb` inside a Debian trixie container and publishes a flat apt repo. | building | — | — | `build/` |
| VM preview loop | A QEMU/KVM Debian baseline for checking things as Zyme OS. | building | — | — | `vm/` |
| Smoke test | `zyme-hello`: lists the GPUs wgpu can see. Proves the build-to-VM pipeline works. With `--window` it opens a window, and its `.desktop` file makes it the first app the start menu launches. | building | — | — | `crates/zyme-hello/` |
| Metapackage | `zyme-desktop`: the **core** tier. It pulls in the session, the shell, the core Zyme apps and the terminal, light enough for cheap hardware (`CONTEXT.md` §4.2). The ISO installs only this. SANE/CUPS join later; Blender doesn't (it's an extra). | building | unranked | 7 | `build/meta/`, `core/distro.md` |
| Extras | GPU- or ONNX-heavy Zyme apps and third-party apps (Blender), offered at first install on machines that can run them. Never a dependency of the core. | idea | unranked | 7 | `CONTEXT.md` §4.2 |
| arm64 / Raspberry Pi image | arm64 package builds and an SD-card image, for a Pi 5 bundle and Pi 4B testing. | idea | unranked | 7 | `core/distro.md` |
| Preseeded install | An installer that doesn't ask questions. | idea | unranked | 7 | `core/distro.md` |
| ISO recipe | `live-build` recipe; `build/zbuild iso` produces the live ISO. The MVP boots in the VM. | building | unranked | 7 | `build/live/`, `core/distro.md` |
| Scan and print support | SANE and CUPS. Smoke-test them before writing a brush (§8, item 4). | idea | unranked | — | — |

## Material and network

| Component | What it is | Status | Priority | Phase | Lives in |
|---|---|---|---|---|---|
| Recursion server | Makes about one image a minute; source material for everything. | external | — | — | studio server |
| Public repository server | A big public pile of media; no pairing needed. | idea | unranked | 6 | — |
| The Pool | The folder every random pull comes from: a label on `~/Pool` by default, movable to any folder (`"root"` in `pool.json`; `zyme-pool use DIR`, or "Use as Pool" on a folder in the library), falling back to `~/Pool` if its folder is gone. Your own material plus a size-capped cache in the Pool folder's `.sources/`, filled from servers in batches, so pulls are instant and offline; a folder the label leaves keeps its cache, frozen. Apps read it through the `zyme-pool` crate, which looks the label up on every pull; the `zyme-pool` command (`sync`, `status`, `use`, `add`, `remove`, `cap`) is its manager, run at login. Replaces the sync client. Curated and set in the library: keep and reject, and its options (how full, last sync, sync now, servers, cap). Stages 1–4 built; in `zyme-desktop`. | building | P1 | 1 | `core/pool.md`, `crates/zyme-pool/` |
| ~~Sync client~~ | *Folded into the Pool on 14 October 2026: its manager is the sync client.* | — | — | — | `core/pool.md` |
| Matchmaking service | A stateless list of open social rounds. | idea | unranked | 8 | — |

## Parked

| Component | What it is | Lives in |
|---|---|---|
| Personality engine | Authored characters that run the apps (`CONTEXT.md` §4.9). | — |
| Constraint packs | Historical rule sets, e.g. a Vera Molnár deck. | — |
