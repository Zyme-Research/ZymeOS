---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [shell, file-browser, design-system, promise, z, matte]
updated: 2026-11-21
---

# Drag and drop between windows

## 1. Purpose

What it takes to drag files from one window to another: from `zyme-files` onto the desktop, from a stock file manager into an app, from the desktop into an app. This file holds the findings of the spike (#24, spawned from #11), the spikes that followed (#38, #39, #176) and the rules they produced. *Before building anything, find out what Slint, winit and the compositor already do, because the answer decides where the code has to live.*

The short answers, for Slint 1.18.1 (on winit 0.30.13, and on Qt):

| | Question | Answer |
|---|---|---|
| 1 | Can a Slint app start a drag another client receives? | **No on the winit backend**, on every platform: a `DragArea` only drags inside its own window. **Yes on the Qt backend**: it hands the drag to Qt as a `QDrag` carrying the file paths as URLs (§6.8). |
| 2 | Does a `DropArea` take files dropped from another client? | **No on the winit backend**, on every platform: nothing arrives, and `can-drop` and `dropped` never run. **Yes on the Qt backend**: Qt's drag events reach the `DropArea`s with the local file paths (§6.8). |
| 3 | How much is a drop target on the shell's wallpaper? | **Small**, and **built** (#34, zyme-shell 0.6.0): about 600 lines with tests. Wayfire does deliver drags to the background layer. |
| 4 | macOS and Windows? | On the winit backend, same as 1 and 2. winit itself delivers dropped file paths there (no position), which an app could catch; it can't start drags anywhere. The Qt backend's code is the same on every platform, so it should do both there too (from source, not run). |

The spike (#24) first said only the testing backend implements native drag and drop, because it read only the winit and testing backends; #38 corrected it (§6.8).

**Where it stands.** The wallpaper takes drops (#34) and starts drags (#44). **Every app runs on Slint's Qt backend** (#176, [115]; `zyme-files` first, #41), so every app can take drops and start drags (§2). Z takes pictures dropped on its canvas (#161, [116]) and gives layers out as PNGs (#177, [117]); Promise takes the same drops (#337, [203]) and gives its picture in hand out the same way (#378, [224]); Matte's window takes files and folders dropped on its grid, a plain `DropArea` of its own, always a copy, to cut (#389, [227]). Re-check winit at each Slint bump (winit PR #4571, Slint PR #11966).

- **Z's drops** (#161, zyme-app 0.5.0, zyme-canvas 0.17.0, Z 0.20.0). `@zyme/canvas.slint`'s `CanvasView` has a `DropArea` over the whole view, switched on by `CanvasState.takes-drops`. It offers a copy for any drag carrying file paths and reports the drop's point with the paths; Z reads them on a thread and lands them as new layers there (`Piece::drop_layers`), one undo step. A drop into Z is always a copy.
- **Z's drags out** (#177, zyme-app 0.6.0, Z 0.21.0). A layer row dragged past 8 px, or with Move a Mod + drag inside the selection, is a `DragArea` drag carrying the PNG Export layer as PNG would write, as a file path, so on Qt it leaves the window as `text/uri-list` and Files and the desktop take it (they move it: it's a temporary file, `<temp>/zyme-z-drags-<pid>-<n>/<offer>/<layer name>.png`). The press asks Rust what to carry; Rust names the file at once and writes it on a thread, and the drag waits for the write. The outbox and what the `DragArea` holds (`drag::mark`, `drag::carrying`) are `zyme_canvas::drag`, moved from Z unchanged in [224] so Promise drags out alike. A press that's the canvas's own empties the `DragArea`'s data (`CanvasState.drag-data`), so it lets go. Reordering layer rows rides the same drag: each row is a `DropArea` for Z's own row drag.

- **Promise's drops** (#337, [203], Promise 0.15.0). The same `CanvasView` `DropArea`: Promise sets `takes-drops` and answers `files-dropped` as Z does, reading on a thread with the same `piece::read_dropped` and landing each picture through the same `Canvas::drop_layers`, so nothing moved out of Z; only what a landing means differs. Each picture is an import: it commits the picture in hand into the ground first, so several dropped at once land in order and the last is in hand. Always a copy.
- **Promise's drag out** (#378, [224], Promise 0.22.0, zyme-canvas 0.41.0). With Move, a Mod + drag on the picture in hand (its bounds, or with a selection inside it) is the same `CanvasView` `DragArea` drag through the same `zyme_canvas::drag` outbox, carrying the PNG Export picture as PNG writes, `<temp>/zyme-promise-drags-<pid>-<n>/<offer>/<picture name>.png`. Always a copy: the picture stays in hand, uncommitted. A Mod press on one of its corners still distorts it ([206]): the corner is asked first, as Z asks it. While a drag is out the view takes no drops. `zyme-promise PICTURE` lands a picture as a drop at the canvas's centre would.

*Neither Z change, nor Promise's drag out, was run by hand under Wayfire (the author's desktop was live): both are tested headless, and Z ran on Qt offscreen.*

## 2. Decided

- **[decided]** **The wallpaper takes drops from other programs** (#34, zyme-shell 0.6.0). In `--panels` mode the wallpaper's surface accepts `text/uri-list` and nothing else; the bars take no drops. While a drag hovers, the folder or Trash under the pointer lights up as for the desktop's own drags, or else the cell it would land in is boxed in ink. Onto a folder: into it. Onto the Trash: to the trash. Onto bare wallpaper: into the Desktop folder, at the free cell nearest the drop, selected. The Files launcher takes no drops (*revised 22 October 2026, #50: it replaced the Pool's icon, which took drops into the Pool*). *Every target goes through the desktop's own paths (`drop_target`, `zyme_filing::ops::paste`, the layout file), so a drop from outside behaves like a drag on the desktop.*
- **[decided]** **Move when the source offers it, otherwise copy.** The wallpaper offers move and copy and prefers move; the compositor settles the action. A browser's download offers only copy, so it copies.
- **[decided]** **Every Zyme app runs on Slint's Qt backend** (*revised 3 November 2026, #176, [115], by the author, "go with option 1", #158; until then only `zyme-files` was, since #41 on 16 October*). `zyme_app::init` selects Qt (`zyme-app`'s `qt` feature, on by default) and falls back to winit with `femtovg-wgpu` when Qt can't start (built without Qt, or no platform plugin); `SLINT_BACKEND` overrides it. A packaged build (`zbuild` sets `ZYME_REQUIRE_QT`) fails if Qt wasn't found, rather than quietly building without it. Every package, and `build/template/`, names `qt6-wayland`. Z and Promise had been kept on winit for a "GPU canvas inside Slint", but their canvases are drawn on the CPU and handed to Slint as images, so nothing is lost; GPU work, where wanted, runs on its own wgpu device off-screen and hands Slint an image (the brush designer's pattern). The shell keeps its own platform (`--panels`) and its winit window. **Re-check the winit backend at each Slint bump**, and move a canvas app back only if a GPU-drawn canvas inside Slint becomes necessary. *Rejected for now: Wayland data-device code of our own in `zyme-app`, and waiting on upstream. It revises `CONTEXT.md` §4.5's portability rule, `init`'s pin to wgpu and "Slint renders through wgpu" (`decisions-log.md`, 16 October and 3 November).* Held keys and frame times: §6.10.
- **[decided]** *16 October 2026 (#41), amended 21 November 2026 ([371], #648, the author's issue):* **Drops from outside a `zyme-files` window move**, as the wallpaper's do. Drags inside one window move, Ctrl copies. **Except across drives:** in Files every drop whose things are on another filesystem than the folder it lands in copies, Ctrl or not, from outside or inside the window (`zyme_filing::ops::drop_how`, by device id), and the window answers the source with a copy, so none deletes what it sent (`apps/files.md` §3b). The desktop's own drops don't follow it yet. A drop from outside lands on every target a drag from the other pane does (#43): a folder row or place goes into that folder, anywhere else in the listing, or the current folder's crumb, into the window's open folder. Two limits, both from Slint 1.18.1's `DropEvent`, which carries only Qt's proposed action, with no modifiers and no allowed actions: *Qt proposes copy for every drag from another process whether Ctrl is held or not*, so **Ctrl can't choose copy for a drop from outside**, on macOS and Windows either; and **a source that offers only copy** (a browser's download) **is refused**, because the move `zyme-files` asks for is clamped to nothing. *(The desktop's copy-only drag isn't refused but moved, since `zyme-files` performs a move whatever the compositor settled, #44.)* Both lift when Slint passes the modifiers or the allowed actions to `can-drop`.
- **[decided]** *16 October 2026 (#44):* **The desktop is a drag source** (zyme-shell 0.7.0). In `--panels` mode, when a desktop icon drag passes its 4px threshold, the shell starts a Wayland drag from the wallpaper's surface with the press's serial (`Panels::drag_out`, smithay-client-toolkit's drag source), offering `text/uri-list` of the dragged files. *Only files go out:* the launcher and the Trash never start one. **Back over the wallpaper** the shell receives its own drag and feeds it to Slint as pointer motion and a release, so the in-surface drag carries on unchanged. **Elsewhere** the receiver does the move; the shell does nothing on a finished drag, and its one-second poll drops the gone files from the layout. Refused (the bars accept nothing) or called off, the icons snap back. While the drag is off the wallpaper the lifted icons hide. No drag image yet.
- **[decided]** *16 October 2026 (#44), by the author:* **Hold Ctrl before dragging to copy.** If Ctrl is down as the drag passes its threshold, the drag offers **copy only**; otherwise it offers **move** (and copy, for receivers that only copy). The same holds for drops on the desktop's own folders. *wlroots 0.18 tells no client about keys during a Wayland drag (§4), so Ctrl pressed mid-drag can't be seen; choosing at the start makes it the same on the desktop and into windows.* After a drag, Slint's Ctrl and Shift are put back in step from the keyboard's modifiers (`update_modifiers`). A Ctrl-press on an already selected icon lets go of it on release, so Ctrl can be held before dragging a selection. **Two gaps:** into `zyme-files` it still moves (it moves every drop from outside, and Slint can't tell it a drag is copy-only); into Thunar it copies. And Ctrl must reach the desktop first: Wayfire doesn't give the wallpaper the keyboard on a press made with Ctrl already held.
- The rest of §7 is a plan, not a decision.

## 3. Leaning

- **[leaning]** Leave the apps' drag and drop to Slint. *Its core already has the hooks (§6.1) and its Qt backend already uses them (§6.8); doing it ourselves means platform code in every app.* The shell's part, which needs Wayland directly, is built.

## 4. Open questions

- **How does Ctrl make a copy under Wayfire?** **[open]** It doesn't yet. *A Wayland source names its actions once, when the drag starts, and Thunar always offers copy and move, with or without Ctrl. Choosing by modifier is the compositor's job, and wlroots 0.18 (under Wayfire 0.9) doesn't do it: it always picks the destination's preference, and during a drag no client sees the keyboard.* So a file manager's drop onto the desktop always moves, and a copy-only source copies. Ways out: a small Wayfire plugin, or a wlroots that picks the action by modifier (Ctrl → copy, Shift → move, as Mutter and Weston do); or the desktop could prefer copy for drops from outside, which changes the decided rule. *Flagged rather than worked around: it's the compositor's gap, and the rule is right once the compositor is.* The same gap hits Qt apps as drop targets: they don't see Ctrl or Shift either, and Qt then proposes copy (§6.9).
- **Can the desktop mark its copy drags so `zyme-files` copies them?** **[open]** *Not on Slint 1.18.1 (checked for #48, nothing built).* A private `application/x-zyme-copy` MIME type beside `text/uri-list` never reaches a drop target: the Qt backend's `dispatchDragEvent` (`qt_window.rs`, lines 293–332) reads only `text()`, `imageData()` and `urls()` from the `QMimeData`, and `DataTransfer` holds only those three and an in-process value. A comment line in the uri-list and a URL fragment are both dropped by `QMimeData::urls()`; `text/plain` reaches the target, but any text-taking window would paste the marker. *The information already reaches Slint:* Qt 6.8.2 reads `wl_data_offer.source_actions`, so Slint's core knows a drag is copy-only, but uses it only to clamp `can-drop`'s answer (`clamp_action_to_allowed`) and doesn't show it to `.slint`. *Ways out:* Slint exposing the source's allowed actions on `DropEvent` (smallest, and needs no mark), or the offered MIME types on `DataTransfer`; both upstream, to re-check at every Slint bump. Until then every drop from outside moves.
- **Does an app-side Wayland connection break the portability rule?** **[open]** Code in `zyme-app` behind a portable API is the same shape as winit (platform code inside a portable layer), but it would be Zyme's own Wayland code linked into every app. *Flagged because it touches a [decided] item. It only matters if §7 step 3 is built, which the Qt backend makes unlikely.*

## 5. Ideas

- **[idea]** A drag image for the desktop's own drags: a `wl_surface` passed as the icon to `start_drag`, showing what's carried over other windows (today only the cursor shows there). An shm buffer holding the thumbnail, or an outlined tile.
- **[idea]** The contained world on macOS and Windows takes files from Finder and Explorer through the Qt backend's drops; on a winit fallback, through winit's `DroppedFile` (§6.4), landing at the first free cells, since there's no drop position.
- **[idea]** A drop onto a taskbar cell raises that app's window, as macOS's Dock does, so you can drag onto a window that's hidden. Needs the bars to take drags too (`Panels::take_drops` on the taskbar's window, then a hover timer).

## 6. Research

### 6.1 How Slint 1.18 does drag and drop

Sources read: `i-slint-core-1.18.1`, `i-slint-backend-winit-1.18.1`, `i-slint-backend-testing-1.18.1`, `slint-1.18.1/tests/native_drag.rs`; for #38, `internal/backends/qt/qt_window.rs` at tag `v1.18.1`.

- `DragArea` and `DropArea` (`items/drag_n_drop.rs`) carry a `data-transfer`: plain text, an image, file paths (stored as local paths) and an in-memory value (`data_transfer.rs`). In `.slint` it is opaque; Rust reads it.
- **The native hooks exist in the core.** `WindowAdapterInternal::start_drag(&DragRequest) -> bool` (`window.rs:315–326`) is what a `DragArea` calls once a drag passes 8px. Its default returns `false`, and then the core runs the **in-window drag**: only `DropArea`s in the same window can take it. Incoming drags enter through `WindowInner::process_drag_event(BackendDragEvent)` (`window.rs:1157`), and a backend reports the end with `report_drag_finished`.
- **The Qt and testing backends implement them; the winit backend doesn't.** The testing backend simulates it for `tests/native_drag.rs`. `grep -rn "fn start_drag\|process_drag_event" i-slint-backend-winit-1.18.1` finds nothing.
- **The winit backend ignores winit's file events**: no `DroppedFile` or `HoveredFile` among the `WindowEvent`s it handles.
- The docs' "from another application on platforms that support it" therefore means the Qt backend in 1.18.1. The tracking issue is slint-ui/slint#1967. *The plumbing landed in the core and one backend first: the winit backend reads as the next step upstream, not a refusal.*
- `process_drag_event` is public on `WindowInner`, which is internal API. A Zyme platform layer could call it, pinned to `=1.18.1`. A plain Rust callback is the sturdier choice.

### 6.2 What winit 0.30 does

Source: `winit-0.30.13/src`.

- `WindowEvent::DroppedFile(PathBuf)`, `HoveredFile`, `HoveredFileCancelled`: one event per file, **no position**.
- Produced by X11 (XDND with `text/uri-list`), macOS and Windows. **Not Wayland:** `platform_impl/linux/wayland/` has no data device at all.
- **No way to start a drag** on any platform.
- Slint's clipboard on Wayland is `arboard` (with `wayland-data-control`), which does selections only.

*The gap is winit's, not Slint's alone, so every toolkit built on winit shares it: egui, iced, Bevy, Xilem. Toolkits on a native platform layer don't: Qt, GTK4, and web views each do drag and drop between programs. Slint is unusual in sitting on both kinds, which is why the backend is the choice to make, not the toolkit.*

### 6.3 Question 1 and 2 on Wayland: on the winit backend, no, twice over

On the Qt backend the answer is yes (§6.8): Qt's Wayland platform plugin speaks `wl_data_device` itself. On the winit backend both layers are missing: winit has no `wl_data_device`, and Slint wouldn't forward one if it had. A `DragArea` in a winit window stays in-window; dropping it outside ends the drag with `DragAction.none`. A `DropArea` never sees a drag from another client, and the compositor shows the source a no-drop cursor. Under XWayland winit would deliver `DroppedFile`, and Slint would still drop it on the floor.

**What could fill the gap without Slint** (for §7 step 3): open a second Wayland connection onto winit's display (`Backend::from_foreign_display`), bind `wl_data_device_manager`, and match drag `enter` events to the window's own `wl_surface`. That is how `smithay-clipboard` 0.7.3 works, and it makes its own `wl_pointer` to get the press serial a drag needs. So both directions are possible from inside an app, at the cost of hand-written Wayland code.

### 6.4 Question 4: macOS and Windows

From the same sources; no hardware used.

- **Drop into an app.** winit's `NSDraggingDestination` (macOS) and OLE `IDropTarget` (Windows: `CF_HDROP`, always `DROPEFFECT_COPY`, positions ignored) do deliver file paths. **Slint's winit backend ignores them.** An app can catch them itself with `slint::winit_030::WinitWindowAccessor::on_winit_window_event` (feature `unstable-winit-030`). There's no drop position, so "which folder was it dropped on" isn't answerable without native code.
- **On the Qt backend** both directions go through Qt (§6.8), whose macOS and Windows plugins do native drag and drop. Not run on either.
- **Drag out of an app.** Neither Slint's winit backend nor winit can. It needs native code per platform: `NSDraggingSession` on macOS, `DoDragDrop` with an `IDataObject` on Windows. The `drag` crate does both but uses GTK on Linux.

### 6.5 Question 3: the shell's wallpaper

`panels.rs` is already a Wayland client on smithay-client-toolkit 0.19 (layer shell, seat, pointer, keyboard), so a drop target is a module of that toolkit, not new ground: `DataDeviceManagerState::bind`, one `DataDevice` per seat, and `DataDeviceHandler` + `DataOfferHandler`. On `enter`, accept `text/uri-list` and set the actions; on `drop_performed`, `receive("text/uri-list")` gives a `ReadPipe`, a calloop source, read **off the event loop without blocking**; then parse (RFC 2483: `#` comments, `file://` only, `%XX`; `zyme_io::uri_list`, the one reader, which the thumbnails' and Viz's paste share) and `finish()` the offer. `delegate_data_device!` also wants a `DataSourceHandler`, which became the drag-out of #44.

**As built (#34):** `Panels::take_drops(window, hook)` gives a panel a drop hook (only the wallpaper has one); the data device accepts the file list only over a surface with a hook, so the bars show no-drop. Enter and motion become `Drag::Over(point)`, a leave `Drag::Left`, and a drop is read from the source's pipe one `read` per readiness, then `finish()`ed and handed on as `Drag::Dropped { at, paths, how }` through the same pending queue as input. A failed read destroys the offer without finishing it, so the source sees a cancel. The shell reads the grid's measures from the wallpaper (`grid-left`, `grid-top`, `grid-pitch`, `grid-tile`) into `desktop::Tiles`, which maps a point to the tile under it and the nearest cell. `Icons::aim` says what a drop there would do (`Aim::Into(icon)`, `Aim::At(cell)`), lit through three `ShellState` properties; `Icons::drop_paths` does it.

### 6.6 The wallpaper's drops, confirmed under Wayfire (#24, #34)

The spike answered questions 1, 2 and 4 from source, which is decisive for the winit backend: the code paths don't exist, so no runtime test can make them appear. Question 3 needed a runtime test, so for #34 a throwaway build of the shell was run in a QEMU of its own, booted from the 15 October live ISO with input over QMP and Thunar from apt: a file dragged from Thunar onto bare wallpaper arrived and was copied into `~/Desktop`. **Wayfire 0.9.0 (wlroots 0.18.2) delivers drags to a background-layer surface.** The built version (zyme-shell 0.6.0) was then run the same way: a drop on bare wallpaper moved the file into `~/Desktop` at the cell under the pointer, with the landing cell boxed while hovering; onto a folder it went in, onto the Trash to the trash; two files landed side by side; a GTK3 source offering only copy was copied. Ctrl with Thunar still moved, which is the compositor's gap (§4). *What it means: the shell's own Wayland code is enough for drops from any program, and Ctrl-to-copy waits on the compositor, not on Zyme.*

### 6.7 In-window drag, as built in `zyme-files` (#32, #33)

Before drags could cross windows, `zyme-files` dragged inside its own window with Slint's `DragArea` and `DropArea`, and split view (#33) put two folders in one window so the in-window path was enough to drag between them. *What it taught, all of which still holds on Qt:* the payload comes from Rust (`slint::DataTransfer` is public; a `DragArea` whose data is empty at the press never arms, so an unselected row carries a marker the press then fills); `DropEvent.proposed-action` is move, or copy while Ctrl is held, recomputed on every move; `Flickable` pans with the mouse by default and fights a `DragArea`, so the listing turns it off; a drag can't outlive its row, so the one-second disk check waits while a drag is active; the testing backend runs the in-window path, so drags are tested headless with real pointer events; and no drag image can be made from Slint markup, so the carried items fade and the target is boxed in ink. A drag records the pane it started in (`Drops.from-pane`), and the other pane takes it through a `DropArea` beneath the whole pane, its folders and every step of its path. On a backend that implements `start_drag`, the same `DragArea`s carry file paths out of the window; #43 had to enable the pane-wide `DropArea` and the current crumb for any drag not from the same pane (`!Drops.active || Drops.from-pane != root.pane`), since `Drops.active` is true only for a drag started in the same process.

### 6.8 Slint's Qt backend does native drag and drop (#38)

Read from `internal/backends/qt/qt_window.rs` at `v1.18.1`, not run. `QtWindow` implements `start_drag`: it builds a `QMimeData` from the `DragArea`'s data (text, image, file paths as `file://` URLs through `setUrls`), makes a `QDrag` with the allowed actions, runs `QDrag::exec` from a queued event (it runs a nested loop) and reports what the target did. For drops the widget accepts drops, and `dragEnterEvent`, `dragMoveEvent` and `dropEvent` go through one `dispatchDragEvent`, which reads the text, the image and `mime->urls()` with the position and the source's actions and hands them to `process_drag_event`; the action the `DropArea` picks goes back to Qt. **Only local files count**: if any URL isn't a local file, the drop carries no file list at all. On Wayland this rides on Qt's own `wl_data_device`. *What it means: the apps need no drag-and-drop code of their own, only the other backend.*

### 6.9 `zyme-files` on the Qt backend, run under Wayfire (#39)

The question was whether #38's reading holds at run time, and what Qt costs. A throwaway build put `zyme-files`, unchanged, on the Qt backend and ran it in a QEMU of its own from the 15 October live ISO, with and without GL, input over QMP and Qt 6.8.2 and Thunar from apt.

| | Question | Answer |
|---|---|---|
| 1 | Does it build, run and look the same? | **Yes.** The inside of the window is pixel for pixel the same: `@zyme` draws everything and imports no `std-widgets`. Only the title bar differs (each backend draws its own foreign one). It even runs in the GL-less VM where the winit build finds no GPU adapter, since Qt paints with QPainter into shared memory. |
| 2 | Between two `zyme-files` windows? | **Yes, but it copied**: in a receiving process Qt proposes copy unless it sees a modifier, and under wlroots it never does. Answering move for any drag from outside made it move, which is the desktop's rule and became #41's. |
| 3 | Out to Thunar, in from it? | **Yes, both ways.** |
| 4 | Onto the wallpaper? | **Yes**, at the cell under the pointer, moved. |
| 5 | Cost? | **About 32 MB on the ISO, paid once** for every Qt app (37 packages, 112 MB installed with recommends; ICU the largest part; about 3% of the ISO). The package grows 0.1 MB. Start-up 37–53 ms and 41–44 MB Rss on Qt, against 75–91 ms and 124 MB on winit over lavapipe (an upper bound): Qt is not slower to start, and not heavier. |
| 6 | Could the other apps follow? | **Yes.** None draws into Slint's wgpu surface; they hand Slint CPU images, and the brush designer's wgpu device is its own. But **the Qt backend has no wgpu at all** (the selector refuses a named renderer or `require_wgpu_30`), so an app that wants to draw into Slint's own wgpu surface can't be on it. |
| 7 | macOS and Windows? | **Should work**, from source: the drag code has no platform branches, and Qt maps it to `NSDraggingSession` and OLE. Both platforms pass modifiers to the drop target, so Ctrl may choose copy there. Bundling Qt (`macdeployqt`, `windeployqt`) wasn't measured. |

Two build facts: **if `qmake` isn't found, Slint quietly builds without Qt** (`cfg(no_qt)`) and fails only at run time, so a packaged build must check (`ZYME_REQUIRE_QT`); and **`qt6-wayland` has to be named in `depends`**, since cargo-deb's `$auto` doesn't see the platform plugin Qt loads with `dlopen`, and without it Qt falls back to xcb and won't start. *What it meant: moving to Qt costs 32 MB once and nothing at run time, and touches the portability rule's wording (Rust on Qt draws through QPainter, not wgpu), which the author settled in #41 for `zyme-files` and in #176 for every app (§2).*

### 6.10 Every app on the Qt backend: held keys and Z's frame times (#176)

The question was what moving every app to Qt breaks. Each app ran on Qt offscreen and reported the Qt backend, and with no display at all `init` fell back to winit and said so. **Held keys broke:** Slint tracks modifiers from key events alone, and winit's `ModifiersChanged` never fires on Qt, so the canvas's Shift and Alt would never have been held. Since zyme-canvas 0.16.0 each canvas app's root `FocusScope` reports every key going down and up to `CanvasState.modifier-key`, and `keys::modifier_key` turns it into Shift or Alt held; a Caps Lock going up lets Shift go too, because under `shift:both_capslock_cancel` a Shift's release can come as Caps Lock's. Tested headless; **not checked by hand** whether Qt reports Shift's release at all under that option (if not, Shift sticks until focus loss, and the fix needs Qt's own modifier state, which Slint doesn't expose). **Z's frame times at 4096²** (ignored test `frame_times_at_4096`, Qt offscreen, release, one opaque 4096² layer fitted at 21% in a 1600 × 1000 window):

| Gesture | Through Qt, per move: mean / median / p95 | Composing alone: mean | Frames Qt painted |
|---|---|---|---|
| Move drag | 47 / 22 / 83 ms | 16 ms | 10–11 a second |
| Erase stroke | 20 / 13 / 44 ms | 1.1 ms | 17–24 a second |
| Blur stroke | 18 / 1.1 / 52 ms | 3.8 ms | 17–24 a second |

*Why Qt costs this much:* `Piece::redraw` hands Slint the whole canvas as one 48 MB RGB8 image, and the Qt backend converts every new image to a `QPixmap` and scales it with QPainter on the CPU, every frame. winit wasn't measured (no isolated compositor). A Move at about 10 frames a second is noticeably slow; it shipped anyway, as the issue said, and the follow-up (wgpu off-screen compositing, or a view-sized image) is #197 ([125]).

## 7. MVP

The plan, smallest and surest first:

1. **Built** (#34, zyme-shell 0.6.0): **the wallpaper takes drops from other programs** (§2, §6.5). *The only piece that worked without touching Slint, and every later step needed it.* Ctrl-to-copy waits on the compositor (§4).
2. **Built: let Slint do the apps** on its Qt backend, which has drag and drop today (§6.8, §6.9): `zyme-files` first (#41, zyme-files 0.6.0, zyme-app 0.3.0), then every app (#176, [115]). The other way, waiting for the winit backend, stays the thing to re-check at each Slint bump; when it implements `start_drag` and `process_drag_event`, nothing in the apps changes.
3. **Only if neither works out:** a drag-and-drop module in `zyme-app` with a portable API. Linux: the second Wayland connection of §6.3, about 500–700 lines with drag-out. macOS and Windows: winit's `DroppedFile` for drops (about 50 lines each, no position) and native drag-out (about 200–300 lines each). **Several days, and it needs the portability-rule call in §4 first.**
4. **Built** (#44, zyme-shell 0.7.0): the desktop as a drag source (§2). Ctrl held before dragging offers copy only.

## 8. Connects to

- `crates/zyme-shell/src/panels.rs` (the layer-shell platform: the wallpaper's drops and drags) and `crates/zyme-shell/src/desktop.rs` (`drop_target`, `put_into`).
- `crates/zyme-files/` (the in-window drag of §6.7) and `crates/zyme-filing/` (`zyme_filing::ops::paste`).
- `crates/zyme-app/` (`init`'s backend choice; `@zyme/canvas.slint`'s drop and drag areas; where step 3 would live).
- `apps/z.md` (drops onto the canvas, layers dragged out) and `apps/promise.md` (drops into hand).
- `CONTEXT.md` §2.4 and §4.5 (the portability rule), §4.6 (the contained world).
- Issues #11 (the rumination), #24 (the spike), #32 and #33 (the in-window drag), #34 (the wallpaper's drops), #38 (the Qt backend correction), #39 (the Qt-backend spike), #41 (`zyme-files` on Qt), #44 (the desktop as a drag source), #48 (the copy mark), #161, #176 and #177 (every app on Qt; Z's drops and drags), #337 (Promise's drops), #378 (Promise's drag out).
