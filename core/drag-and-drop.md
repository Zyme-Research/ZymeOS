---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [shell, file-browser, design-system, promise, library]
updated: 2026-10-16
---

# Drag and drop between windows

## 1. Purpose

What it takes to drag files from one window to another: from `zyme-files` onto the desktop, from a stock file manager into Promise, from the desktop into an app. This file holds the findings of the spike (#24, spawned from #11) and the plan that follows from them. *Before building anything, find out what Slint, winit and the compositor already do, because the answer decides where the code has to live.*

The short answers, for Slint 1.18.1 (on winit 0.30.13, and on Qt):

| | Question | Answer |
|---|---|---|
| 1 | Can a Slint app start a drag another client receives? | **No on the winit backend**, on every platform: a `DragArea` only drags inside its own window. **Yes on the Qt backend**: it hands the drag to Qt as a `QDrag` carrying the file paths as URLs (§6.8). |
| 2 | Does a `DropArea` take files dropped from another client? | **No on the winit backend**, on every platform: nothing arrives, and `can-drop` and `dropped` never run. **Yes on the Qt backend**: Qt's drag events reach the `DropArea`s with the local file paths (§6.8). |
| 3 | How much is a drop target on the shell's wallpaper? | **Small**, and now **built** (#34, zyme-shell 0.6.0): about 600 lines with tests across `panels.rs`, `desktop.rs` and the UI. Wayfire does deliver drags to the background layer. |
| 4 | macOS and Windows? | On the winit backend, same as 1 and 2. winit itself does deliver dropped file paths there (no position), which an app could catch; it can't start drags anywhere. The Qt backend's code is the same on every platform, so it should do both there too (from source, not run). |

**Corrected (#38).** The spike (#24) read only the winit and testing backends, because the Qt backend's crate wasn't in the local cargo registry, and said only the testing backend implements native drag and drop. That was wrong: Slint's Qt backend implements both directions (§6.8).

**Run under Wayfire (#39).** `zyme-files` on the Qt backend, unchanged, drags between two of its windows, out to Thunar and in from it, and onto the desktop's wallpaper. Drops into it copy unless it's told to prefer move. Qt adds about 32 MB to the ISO, once, and nothing to start-up or memory. All of it is in §6.9, with a [suggested] plan.

**Built (#41, 16 October 2026).** `zyme-files` 0.6.0 runs on the Qt backend (`zyme_app::init_qt`, zyme-app 0.3.0's `qt` feature), falling back to winit where Qt can't start. Drops from outside its window move. §2, §7 step 2.

**Built (#44, 16 October 2026).** zyme-shell 0.7.0: **the desktop is a drag source.** A desktop icon dragged past its threshold becomes a real Wayland drag of its files, so it can be dropped into a `zyme-files` window (or any program that takes `text/uri-list`). Ctrl held before dragging offers copy only, which the desktop's folders and Thunar honour and `zyme-files` doesn't yet (§2). §2, §5, §7 step 4.

## 2. Decided

- **[decided]** **The wallpaper takes drops from other programs** (§7 step 1, specified in #34, built in zyme-shell 0.6.0). In `--panels` mode the wallpaper's surface accepts `text/uri-list` and nothing else; the bars take no drops. While a drag hovers, the folder, Pool or Trash under the pointer lights up as for the desktop's own drags, or else the cell it would land in is boxed in ink. Onto a folder: into it. Onto the Pool: into the top of the current Pool folder. Onto the Trash: to the trash. Onto bare wallpaper: into the Desktop folder, at the free cell nearest the drop, selected. *Every target goes through the desktop's own paths (`drop_target`, `zyme_files::ops::paste`, the layout file), so a drop from outside behaves like a drag on the desktop.*
- **[decided]** **Move when the source offers it, otherwise copy.** The wallpaper offers move and copy and prefers move; the compositor settles the action. A browser's download offers only copy, so it copies.
- **[decided]** *16 October 2026 (#41):* **`zyme-files` runs on Slint's Qt backend** (§7 step 2, built in zyme-files 0.6.0). zyme-app has a `qt` feature; an app with it calls `zyme_app::init_qt`, which selects Qt and falls back to winit with `femtovg-wgpu` when Qt can't start (built without Qt, or no platform plugin for the session). `SLINT_BACKEND` overrides it. Every other app stays on `init` and winit. A packaged build (`zbuild`, which sets `ZYME_REQUIRE_QT`) fails if Qt wasn't found, rather than quietly building the backend without it. The package depends on `qt6-wayland`. *It revises the portability rule, `init`'s pin to wgpu and "Slint renders through wgpu" (`decisions-log.md`, 16 October).*
- **[decided]** *16 October 2026 (#41):* **Drops from outside a `zyme-files` window move**, as the wallpaper's do. Drags inside one window keep move, Ctrl copies. Two limits, both from Slint 1.18.1's `DropEvent`, which carries only Qt's proposed action, with no modifiers and no allowed actions: *Qt proposes copy for every drag from another process whether Ctrl is held or not*, so **Ctrl can't choose copy for a drop from outside**, on macOS and Windows either (where the platform does pass the modifiers to Qt); and **a source that offers only copy** (a browser's download) **is refused** rather than copied, because the move `zyme-files` asks for is clamped to nothing. Both lift when Slint passes the modifiers or the allowed actions to `can-drop`. *(Seen in #44: the desktop's copy-only drag wasn't refused but moved, since `zyme-files` performs a move whatever the compositor settled on.)* *Since #43 (zyme-files 0.6.1)* a drop from outside lands on every target a drag from the other pane does: a folder row or place goes into that folder, and anywhere else in the listing, or on the current folder's crumb, goes into the window's open folder.
- **[decided]** *16 October 2026 (#44):* **The desktop is a drag source** (the §5 idea, built in zyme-shell 0.7.0). In `--panels` mode, when a desktop icon drag passes its 4px threshold, the shell starts a Wayland drag from the wallpaper's surface with the press's serial (`Panels::drag_out` in `panels.rs`, smithay-client-toolkit's drag source), offering `text/uri-list` of the dragged files. *Only files go out:* the Pool and the Trash never start one, and with them in the selection only the files go. **Back over the wallpaper** the shell receives its own drag and feeds it to Slint as pointer motion and a release, so the in-surface drag carries on unchanged: cells, folder, Pool and Trash highlights, `drop()`. #34's drop path never handles it. **Elsewhere** the receiver does the move (`zyme-files` through `ops::paste`); the shell does nothing on a finished drag, and its one-second poll drops the gone files from the layout. Refused (the bars accept nothing, so a taskbar drop is refused) or called off, the icons snap back. While the drag is off the wallpaper the lifted icons hide. No drag image yet.
- **[decided]** *16 October 2026 (#44), by the author:* **Hold Ctrl before dragging to copy.** If Ctrl is down as the drag passes its threshold, the drag offers **copy only**; otherwise it offers **move** (and copy, for receivers that only copy). The same holds for drops back on the desktop's own folders and the Pool: the copy is decided as the drag begins, and Ctrl pressed or let go during the drag changes nothing. *wlroots 0.18 tells no client about keys during a Wayland drag (§4), so Ctrl pressed mid-drag can't be seen; choosing at the start makes it the same on the desktop and into windows.* After a drag, Slint's Ctrl and Shift are put back in step from the keyboard's modifiers (`update_modifiers`), so one let go during the drag isn't stuck. A Ctrl-press on an icon that's already selected now lets go of it on release rather than at once, so Ctrl can be held before dragging a selection. **Two gaps, seen in the VM (#44):** *into `zyme-files` it still moves:* the shell offers copy only and the compositor settles on copy, but `zyme-files` moves every drop from outside (the #41 item above), and Slint 1.18.1's `DropEvent` gives it no way to tell a copy-only drag from Thunar's copy-or-move, so honouring it waits on Slint too. Into Thunar it copies. *Ctrl must reach the desktop first:* Wayfire doesn't give the wallpaper the keyboard on a press made with Ctrl already held, so Ctrl held before pressing on an icon while a window has the keyboard isn't seen and the drag moves; once the desktop has the keyboard (any click on it), Ctrl held before dragging copies.
- The rest of the plan in §7 is still **[suggested]**.

## 3. Leaning

- **[leaning]** Build the shell's drop target first, and leave the apps' drag and drop to Slint. *The shell already speaks Wayland, so its part is small and needed in every version of the plan. The apps' part is Slint's job: its core already has the hooks (§6.1) and its Qt backend already uses them (§6.8), and doing it ourselves means platform code in every app.* The choice left is which backend the apps that need drag and drop run on (§7 step 2, #39).

## 4. Open questions

- ~~**Does Wayfire 0.9 send drags to a background-layer surface?**~~ **Yes** (checked in the VM for #34, §6.6): with the spike's shell, a file dragged from Thunar onto bare wallpaper arrived and was copied into `~/Desktop`.
- ~~**Copy or move for a drop from another program?**~~ Prefer move, take copy when that's all the source offers: now [decided] (§2).
- **How does Ctrl make a copy under Wayfire?** **[open]** It doesn't yet. *The plan assumed GTK sources offer only copy while Ctrl is held. On Wayland they can't: a source names its actions once, when the drag starts, and Thunar always offers copy and move, with or without Ctrl (seen in the VM, Ctrl held before the press and throughout). Choosing by modifier is the compositor's job, and wlroots 0.18 (under Wayfire 0.9) doesn't do it: it always picks the destination's preference, and during a drag no client sees the keyboard.* So a file manager's drop onto the desktop always moves, and a copy-only source (a browser) copies. Ways out: a small Wayfire plugin, or a wlroots that picks the action by modifier (Ctrl → copy, Shift → move, as Mutter and Weston do); or the desktop could prefer copy for drops from outside, which changes the decided rule. *Flagged rather than worked around: it's the compositor's gap, and the rule is right once the compositor is.* The same gap hits Qt apps as drop targets (#39, §6.9): they don't see Ctrl or Shift either, and Qt then proposes copy.
- **Wait for the winit backend, or run on the Qt backend?** **[open]** Slint already has native drag and drop on its Qt backend (§6.8), so the apps needn't wait. **#39 ran it** (§6.9): under Wayfire it works both ways with `zyme-files` unchanged, `@zyme` looks the same, and Qt costs about 32 MB on the ISO, once. The catch is that the Qt backend has no wgpu, so an app that wants to draw into Slint's wgpu surface can't use it. The [suggested] plan is to move `zyme-files` now and the others when they get drop targets. It touches three [decided] items, flagged in §6.9 for the author to decide. Meanwhile, re-check the winit backend at every Slint bump (search `fn start_drag` and `process_drag_event` in `i-slint-backend-winit`). *#38 called this a cost question, not a rule question, because the portability rule allows Qt. #39 found it is partly a rule question: the rule pairs Qt with C++, and a Rust app on Slint's Qt backend draws through QPainter, not wgpu (§6.9).*
- **Does an app-side Wayland connection break the portability rule?** **[open]** §2.4 says nothing Linux-specific goes into an application. Code in `zyme-app` behind a portable API is the same shape as winit (platform code inside a portable layer), but it would be Zyme's own Wayland code linked into every app. *Flagged because it touches a [decided] item. It only matters if §7 step 3 is built.*

## 5. Ideas

- ~~**[idea]** The desktop as a drag source~~: **built** (#44, zyme-shell 0.7.0, §2).
- **[idea]** A drag image for the desktop's own drags: a `wl_surface` passed as the icon to `start_drag`, showing what's carried over other windows (today only the cursor shows there). An shm buffer holding the thumbnail, or an outlined tile.
- **[idea]** The contained world on macOS and Windows takes files from Finder and Explorer through winit's `DroppedFile` (§6.4), landing at the first free cells, since there's no drop position.
- **[idea]** A drop onto a taskbar cell raises that app's window, as macOS's Dock does, so you can drag onto a window that's hidden. Needs the bars to take drags too (`Panels::take_drops` on the taskbar's window, then a hover timer).

## 6. Research

### 6.1 How Slint 1.18 does drag and drop

Sources read: `~/.cargo/registry/src/*/i-slint-core-1.18.1`, `i-slint-backend-winit-1.18.1`, `i-slint-backend-testing-1.18.1`, `slint-1.18.1/tests/native_drag.rs`; for #38, `internal/backends/qt/qt_window.rs` at tag `v1.18.1` on GitHub.

- `DragArea` and `DropArea` (`items/drag_n_drop.rs`) carry a `data-transfer`: plain text, an image, file paths (`set_file_paths`, stored as local paths) and an in-memory value (`data_transfer.rs`). In `.slint` it is opaque; Rust reads it.
- **The native hooks exist in the core.** `WindowAdapterInternal::start_drag(&DragRequest) -> bool` (`window.rs:315–326`) is what a `DragArea` calls once a drag passes 8px. Its default returns `false`, and then the core runs the **in-window drag**: the drag image follows the pointer and only `DropArea`s in the same window can take it. Incoming drags enter through `WindowInner::process_drag_event(BackendDragEvent)` (`window.rs:1157`), and a backend reports the end with `report_drag_finished`.
- **The Qt and testing backends implement them; the winit backend doesn't.** The Qt backend does it for real (§6.8). The testing backend simulates it for `tests/native_drag.rs` (`testing_backend.rs:436`). `grep -rn "fn start_drag\|process_drag_event" i-slint-backend-winit-1.18.1` finds nothing. *The spike said "only the testing backend" because it never opened the Qt backend (#38).*
- **The winit backend ignores winit's file events.** The `WindowEvent`s it handles are `AxisMotion CloseRequested CursorLeft CursorMoved Focused Ime KeyboardInput MouseInput MouseWheel Occluded PinchGesture RedrawRequested Resized RotationGesture ScaleFactorChanged ThemeChanged Touch` (and `WindowActiveChanged`). No `DroppedFile` or `HoveredFile`.
- The docs' "from another application on platforms that support it" (`i-slint-compiler-1.18.1/builtin_elements.rs:1855`) therefore means the Qt backend in 1.18.1, and not the winit one. The `DragAction` docs say "once native drag-and-drop is in play" (`i-slint-common/enums.rs:649`), and the data-transfer docs point at the tracking issue (slint-ui/slint#1967). *The plumbing landed in the core and one backend first: the winit backend reads as the next step upstream, not a refusal.*
- `process_drag_event` is public on `WindowInner`, which is internal API. A Zyme platform layer could call it to light up `DropArea`s, pinned to `=1.18.1` the way `zyme-shell` already pins `i-slint-backend-testing`. A plain Rust callback is the sturdier choice.

### 6.2 What winit 0.30 does

Source: `winit-0.30.13/src`.

- `WindowEvent::DroppedFile(PathBuf)`, `HoveredFile`, `HoveredFileCancelled`: one event per file, **no position**.
- Produced by X11 (`x11/event_processor.rs`, XDND with `text/uri-list`), macOS (`macos/window_delegate.rs`) and Windows (`windows/drop_handler.rs`). **Not Wayland:** `platform_impl/linux/wayland/` has no data device at all.
- **No way to start a drag** on any platform.
- Slint's clipboard on Wayland is `arboard` (with `wayland-data-control`), which does selections only.

### 6.3 Question 1 and 2 on Wayland: on the winit backend, no, twice over

On the Qt backend the answer is yes from source (§6.8): Qt's Wayland platform plugin speaks `wl_data_device` itself. On the winit backend both layers are missing: winit has no `wl_data_device`, and Slint wouldn't forward one if it had. A `DragArea` in a winit window stays in-window; dropping it outside ends the drag with `DragAction.none`. A `DropArea` never sees a drag from another client, and the compositor shows the source a no-drop cursor because the window never accepts a MIME type. Under XWayland (`WAYLAND_DISPLAY` unset) winit would deliver `DroppedFile`, and Slint would still drop it on the floor.

**What could fill the gap without Slint** (for §7 step 3): open a second Wayland connection onto winit's display (`Backend::from_foreign_display`, from the window's raw display handle), bind `wl_data_device_manager`, and match drag `enter` events to the window's own `wl_surface`. That is how `smithay-clipboard` 0.7.3 works (`src/lib.rs:35`), and it also makes its own `wl_pointer` on that connection to get the press serial a drag needs (`state.rs:375`). So both directions are possible from inside an app, at the cost of hand-written Wayland code.

### 6.4 Question 4: macOS and Windows

From the same sources; no hardware needed and none used.

- **Drop into an app.** winit's `NSDraggingDestination` (macOS: `draggingEntered:` → `HoveredFile`, `performDragOperation:` → `DroppedFile`, via `NSFilenamesPboardType`) and its OLE `IDropTarget` (Windows: `CF_HDROP`, always `DROPEFFECT_COPY`, positions ignored, registered unless `with_drag_and_drop(false)`, which needs `OleInitialize`) do deliver file paths. **Slint ignores them**, so a `DropArea` gets nothing. An app can catch them itself with `slint::winit_030::WinitWindowAccessor::on_winit_window_event` (feature `unstable-winit-030`); `dnd-probe` does exactly that. There's no drop position, so "which folder was it dropped on" isn't answerable without native code.
- **On the Qt backend** both directions go through Qt (§6.8), whose macOS and Windows plugins do native drag and drop. Not run on either.
- **Drag out of an app.** Neither Slint's winit backend nor winit can. It needs native code per platform: `NSDraggingSession` (objc2) on macOS, `DoDragDrop` with an `IDataObject` (windows crate) on Windows. The `drag` crate does both but uses GTK on Linux, which a winit app doesn't have.

### 6.5 Question 3: the shell's wallpaper

`panels.rs` is already a Wayland client on smithay-client-toolkit 0.19 (layer shell, seat, pointer, keyboard), so a drop target is a module of that toolkit, not new ground:

- `DataDeviceManagerState::bind`, one `DataDevice` per seat (made when the pointer appears), and `DataDeviceHandler` + `DataOfferHandler` on `Wl`.
- On `enter`: accept `text/uri-list` if offered, and set the actions. On `drop_performed`: `receive("text/uri-list")` gives a `ReadPipe`, which is a calloop source, so it's read **off the event loop without blocking** until the source closes it. Then parse (RFC 2483: `#` comments, `file://` only, `%XX`), `finish()` the offer and queue the paths with the surface and position as a new `Pending`, handled after dispatch like input.
- `delegate_data_device!` also wants a `DataSourceHandler`: empty for now, the start of drag-out later.
- The desktop's side is already there. `Icons::put_into` and `ops::paste` take plain paths and a `Paste` (move or copy), and `drop_target` already decides folder, Pool or Trash from the cell under the pointer.

**The hack** (commit `35e97be` in PR #30, reverted in the next commit; `git show 35e97be`, after `git fetch origin pull/30/head` if the branch is gone): 170 lines in `panels.rs` (including the empty source handler and a test), 13 in `desktop.rs` (`Icons::take_paths`) and 14 in `main.rs` (a hook from the panels to the shell). It builds natively and in the trixie container, is Clippy-clean apart from one type-complexity warning, and its `text/uri-list` parsing test passes. It cuts corners a real version wouldn't: it ignores the drop position and puts everything into `~/Desktop`, it doesn't tell the wallpaper from the bars, it shows no hover highlight, and it prefers copy.

**As built (#34):** `Panels::take_drops(window, hook)` gives a panel a drop hook (only the wallpaper has one); the data device accepts the file list only over a surface with a hook, so the bars show no-drop. Enter and motion become `Drag::Over(point)`, a leave `Drag::Left`, and a drop is read from the source's pipe as a calloop source (one `read` per readiness, never blocking), then `finish()`ed and handed on as `Drag::Dropped { at, paths, how }`, through the same pending queue as input. A failed read destroys the offer without finishing it, so the source sees a cancel. The shell reads the grid's measures from the wallpaper (`grid-left`, `grid-top`, `grid-pitch`, `grid-tile`, the same properties `DesktopIcons` lays out with) into `desktop::Tiles`, which maps a point to the tile under it (the UI's `aim`) and to the nearest cell. `Icons::aim` says what a drop there would do (`Aim::Into(icon)`, `Aim::At(cell)`), lit through three `ShellState` properties; `Icons::drop_paths` does it.

**What the real version adds** (the plan, before #34): routing by surface (only the wallpaper, maybe the taskbar later); the drop position to a cell with the grid's own arithmetic, so a drop on a folder, the Pool or the Trash goes into it (`drop_target`) and a drop on bare wallpaper lands at that cell; the target lit up while hovering (motion events → the same highlight the in-window drag uses); move preferred (§4); tests for the position and target logic. **Roughly 300–400 lines with tests: one `large` issue, about a day.**

### 6.6 How each answer was established, and confirming it in the VM

- **Q1, Q2, Q4: from source** (§6.1–6.4), which is decisive for the winit backend: the code paths don't exist, so no runtime test can make them appear. The Qt backend's code paths do exist (§6.8); whether they work under Wayfire needs a runtime test (#39).
- **Q3: from source plus the hack**, and then run under Wayfire for #34 (below).
- **No runtime test was run in the spike.** The author's VM was running (`pgrep -a qemu` showed `zvm live`), so it was left alone rather than started twice, and the host has no nested compositor (no weston, cage or sway) and nothing was installed. A GL-less headless VM can't open Slint app windows anyway (`vm/README.md`). Nothing was run on the host's live session.

**Step zero of #34, run headless** (2026-10-15). The 15 October live ISO in a QEMU of its own (`-display none`, plain `virtio-vga`, a `usb-tablet`, QMP for `input-send-event` and `screendump`), Thunar from apt, the spike's `zyme-shell --panels` (`35e97be`, built in the trixie container) in place of the packaged one. A file dragged from Thunar onto bare wallpaper printed `SPIKE drop at LogicalPosition { x: 1099.96, y: 499.97 }, copy=true: ["/home/zyme/src/alpha.txt"]`, and the file was in `~/Desktop`. **Wayfire 0.9.0 (wlroots 0.18.2) delivers drags to a background-layer surface.**

**The built version in the same VM** (zyme-shell 0.6.0, trixie build): a file dragged from Thunar onto bare wallpaper was moved into `~/Desktop` and saved at the cell under the pointer (`(10, 4)` for a drop at (1100, 500)); onto a desktop folder it went into the folder, which lit up while hovered; onto the Trash it went to the trash; onto the Pool into `~/Pool`; two selected files landed side by side. While hovering bare wallpaper the landing cell was boxed. A GTK3 test source offering only copy was copied, at its cell. Ctrl with Thunar still moved (§4).

**Confirming the spike in the VM** (about ten minutes, by hand):

1. On the host, build the spike for trixie. Binaries from the spike commit are already in `target/debian/release/` unless something has rebuilt them since; otherwise:
   ```
   git worktree add /tmp/spike-24 35e97be     # from the repo root
   podman run --rm -v /tmp/spike-24:/src:Z -v "$PWD/target":/src/target:Z -w /src \
     -v zyme-cargo-registry:/opt/cargo/registry -e CARGO_TARGET_DIR=/src/target/debian zyme-build:trixie \
     bash -euc 'cargo build --release --manifest-path experiment/dnd-probe/Cargo.toml && cargo build --release -p zyme-shell'
   git worktree remove /tmp/spike-24
   ```
2. `./zvm live`. In the session open foot (a known-good Wayland drop target: it types dropped paths) and run `sudo mount -t 9p -o trans=virtio zyme /mnt && sudo apt install -y thunar` (a known-good drag source and target).
3. **Q1:** `/mnt/target/debian/release/dnd-probe`, and drag its grey top half onto foot and onto Thunar. *Expected: nothing arrives, and the probe prints `drag-finished: none`.* A yes would be foot typing `/etc/hostname /etc/os-release`.
4. **Q2:** drag a file from Thunar onto the probe's bottom half. *Expected: no `DropArea` or `winit:` lines, and a no-drop cursor.*
5. **Q3:** `pkill -x zyme-shell; /mnt/target/debian/release/zyme-shell --panels &` from foot, then drag a file from Thunar onto bare wallpaper. *Expected: `zyme-shell: SPIKE drop at …` on stderr and the file in `~/Desktop`, showing as an icon within a second.* Nothing at all means Wayfire doesn't send drags to the background layer (§4). Log out and back in to get the packaged shell back.

### 6.7 In-window drag, as built in `zyme-files` (#32)

`zyme-files` drags inside its own window with Slint's `DragArea` and `DropArea`, the in-window path of §6.1. What using them taught:

- **The payload comes from Rust.** `slint::DataTransfer` is public: the window sets the selection's file paths on a global (`Drops.selection`) whenever it presents, and a selected row's `DragArea` carries it. A `DragArea` whose `data` is empty at the press never arms, so an unselected row carries a marker with no paths (`Drops.idle`): the press selects it, and the drag that follows carries the paths. A row a Ctrl-press just deselected drags the marker, which no target accepts.
- **Ctrl comes free.** `DropEvent.proposed-action` is move, or copy while Ctrl is held, recomputed on every move; the target's `can-drop` returns it (the Trash always returns move) and `dropped` reads it.
- **`Flickable` pans with the mouse by default** (`mouse-drag-pan-enabled: true`), which fights a `DragArea` inside it. The listing turns it off; the wheel and touch still scroll.
- **A drag can't outlive its row.** Rebuilding the rows' model mid-drag destroys the `DragArea` and the hovered `DropArea`, so the one-second disk check waits while `Drops.active`.
- **The testing backend runs the in-window path** unless `set_simulate_native_drag(true)`, so the drag is tested headless with real pointer events (`ElementHandle` finds the rows by accessible label, which needs `with_debug_info` in debug builds).
- No drag image is drawn (none can be made from Slint markup); the carried items fade where they were, the cursor shows move, copy or no-drop, and the target is boxed in ink over the 22% line.

On a backend that implements `start_drag` (the Qt backend already does, §6.8; the winit backend may later, §7 step 2), these same `DragArea`s carry file paths out of the window, and the `DropArea`s take drags in. *Corrected (#43):* not quite with no change. The pane-wide `DropArea` and the current folder's crumb were enabled only while `Drops.active`, which is true only for a drag started in the same process, so a drop from another window onto a listing's blank area or onto its current crumb was ignored, and only folder rows, places and the crumbs above took it. Since zyme-files 0.6.1 both are enabled for any drag that isn't from the same pane (`!Drops.active || Drops.from-pane != root.pane`); a drag let go on its own pane's blank area still does nothing.

**Two panes (#33).** Until drags cross windows, `zyme-files`' split view (F3) puts two folders in one window, so the in-window path is enough to drag between them. A drag records the pane it started in (`Drops.from-pane`), and the other pane takes it: a `DropArea` beneath the whole pane (anything there that isn't a folder means the pane's own folder; `TouchArea` and `Flickable` ignore drag events, so it sees what the rows don't take), its folders, and every step of its path, its own folder included. A press anywhere in a pane makes it the active one before anything else happens, so the drag always carries the active pane's selection.

### 6.8 Slint's Qt backend does native drag and drop (#38)

Source: `internal/backends/qt/qt_window.rs` at tag `v1.18.1` (`gh api "repos/slint-ui/slint/contents/internal/backends/qt/qt_window.rs?ref=v1.18.1"`). Read, not run.

- **Drag out.** `QtWindow` implements `WindowAdapterInternal::start_drag` (`fn start_drag`, line 2545). It builds a `QMimeData` from the `DragArea`'s data transfer: text, image, and the file paths as `file://` URLs through `setUrls` (line 2617). It makes a `QDrag` with the drag image and the allowed actions (line 2619), and runs `QDrag::exec` from a queued event, since it runs a nested event loop. When the drag ends it calls `report_drag_finished` with what the target did. It returns `true`, so the core skips the in-window drag.
- **Drops in.** The widget calls `setAcceptDrops(true)` (line 136). `dragEnterEvent`, `dragMoveEvent` and `dropEvent` (lines 334–364) go through one `dispatchDragEvent` (from line 291), which reads the text, the image and `mime->urls()` (line 301) into a file list, with the position, the source's allowed actions and its proposed one, and hands them to `process_drag_event` (around line 2230). The action the `DropArea` picks goes back to Qt as the drop action. `dragLeaveEvent` sends `Leave` (line 2180).
- **Only local files count as files**: if any URL isn't a local file, the drop carries no file list at all, so an app never sees part of one.
- **On Wayland** this rides on Qt's Wayland platform plugin, which has its own `wl_data_device`, the way any Qt program on Wayfire does drag and drop. So `zyme-files` on the Qt backend should drag onto the wallpaper (§7 step 1) and take drops from Thunar, with no Zyme code. *Expected, not seen: #39 tests it.*

**The toolkit landscape.** The gap is winit's, not Slint's alone. winit has no Wayland data device and starts no drags anywhere (§6.2), so every toolkit built on it shares the limitation: egui (eframe), iced, Bevy, Xilem. Toolkits on a native platform layer don't: Qt, GTK4, and web views (Tauri's webview, Electron) each do drag and drop between programs on every platform they run on. *Slint is unusual in sitting on both kinds, which is why the backend is the choice to make, not the toolkit.*

### 6.9 `zyme-files` on the Qt backend, run under Wayfire (#39)

The spike's throwaway code (commit `09fe58b`, reverted in the next commit; `git show 09fe58b`, after `git fetch origin pull/40/head` if the branch is gone): `backend-qt` added to the workspace's Slint features, and `zyme_app::init` choosing the Qt backend when `SLINT_BACKEND=qt` is set. `zyme-files` itself was unchanged except for one variant noted under question 2. Built in the trixie container with `qt6-base-dev` installed for that run only (`QMAKE=/usr/lib/qt6/bin/qmake`). Run in a QEMU of its own, booted from the 15 October live ISO with no disk: first `-display none` with plain `virtio-vga` (no GL), then again with `virtio-vga-gl -display egl-headless` for the comparisons. Input went in over QMP (`input-send-event`), pictures came from QMP `screendump`, or from `grim` inside the guest when GL was on. Qt 6.8.2 and Thunar were installed into the live system with apt, and the binary was copied in over a 9p share of a scratch folder. Nothing touched the host session.

| | Question | Answer | How |
|---|---|---|---|
| 1 | Does it build and run on the Qt backend under Wayfire, and look the same? | **Yes.** It builds unchanged, runs on Qt's Wayland plugin, and the inside of the window is pixel-for-pixel the same layout, fonts and `@zyme` controls. Only the title bar differs (below). | Run |
| 2 | Drag between two separate `zyme-files` windows? | **Yes, but it copies.** The file arrives and the target row lights up. A plain drag, Ctrl and Shift all copy. A one-line change in `zyme-files` makes it move. | Run |
| 3 | Out to Thunar, and in from it? | **Yes, both ways.** | Run |
| 4 | Onto the desktop's wallpaper? | **Yes.** It lands at the cell under the pointer and is moved. | Run |
| 5 | Cost? | **About +32 MB on the ISO, paid once** for every Qt app. The `zyme-files` package grows by 0.1 MB. Start-up is no slower and memory is no higher. | Measured |
| 6 | Which apps could follow? | **All three.** None of them draws into Slint's wgpu surface: they hand Slint CPU images. One app can choose its backend while the others keep theirs. | Source |
| 7 | macOS and Windows? | **Should work.** The drag code has no platform branches, and Qt does native drag and drop on both. | Source, not run |

**1. Build and run.** With Qt found, the binary links `libQt6Core`, `libQt6Gui` and `libQt6Widgets`, and `SLINT_DEBUG_PERFORMANCE` reports `Backend: Qt backend (platform wayland)`. Two things to know when building it:
- **If `qmake` isn't found, Slint quietly builds without Qt** (`cfg(no_qt)`), and the backend fails only at run time. So a build switch has to check for it.
- **`qt6-wayland` has to be named in the package's `depends`.** cargo-deb's `$auto` finds the three Qt libraries but not the Wayland platform plugin, which Qt loads with `dlopen`. Without it, Qt falls back to xcb, there's no X server, and the app won't start ("no Qt platform plugin could be initialized"). Seen in the VM.

*It also runs where the winit build can't:* in the GL-less VM the packaged `zyme-files` stops with "WGPU: No GPU adapters found", but the Qt build opened and worked, because Qt draws with QPainter into shared memory.

The look, compared at the same folder in the GL VM. The listing, sidebar, toolbar buttons, path, column heads and bottom bar are identical: `@zyme` draws everything itself, and nothing imports `std-widgets`, so Qt's native style never applies. The frame differs. Under the session's Wayfire config both backends draw their own title bars: winit draws sctk's dark frame with a large title on the left, Qt draws its light "bradient" frame with the title centred. Neither is Zyme's. Moving to Qt swaps one foreign frame for another, so the frame is a separate question. In the GL-less VM, black smears sometimes showed around the title and the path while windows overlapped. They weren't seen with GL, and weren't chased further.

**2. Between two windows.** Two `zyme-files` processes side by side. Dragging a file from one onto a folder in the other lit the folder's row and put the file there. Every drop copied: plain, Ctrl held from the 10th step, and Shift (pressed late, and held before the press, which gave `gamma 2.txt`). The cause is in Qt, not Zyme. In the receiving process there's no `QDrag` of its own, so `QPlatformDrag::defaultAction` (`qtbase/src/gui/kernel/qplatformdrag.cpp`, v6.8.2, lines 83–92) proposes copy unless it sees a modifier. Under wlroots 0.18 the drop target never has the keyboard during a drag (§4), so it never sees one. `zyme-files` returns the proposed action, so it copies.
- **Variant tried:** `Drops.accept` returns move for a drag that isn't from this window (`!Drops.active`), and `Drops.drop` reports it as a move. With that, the drop into the other window moved the file, and so did a drop from Thunar (below). *That is the desktop's decided rule (§2: move when the source offers it). Ctrl-to-copy from outside waits on the compositor, as it already does for the desktop.*
- The source window does nothing on `drag-finished` except stop fading the dragged rows, so a move never deletes anything twice: the receiving window moves the file through `ops::paste`.

**3. Thunar.** Out: a file dropped on Thunar's empty space and one dropped on its `box` folder (Thunar opened `box` on hover) both arrived, copied, because Thunar chooses copy when it's offered copy and move. In: Thunar's file dropped on a folder row in `zyme-files` lit the row, showed Thunar's file icon with a copy cursor, and arrived copied. With the variant above, it moved.

**4. Onto the desktop.** A file dragged from `zyme-files` onto bare wallpaper left `~/src`, landed in `~/Desktop` at the cell under the pointer (`"gamma.txt": [9, 1]` in `.zyme-desktop.json`), and showed as a selected icon there. The wallpaper prefers move (§2), and Qt's source offers copy and move, so the compositor settles on move. Folder, Pool and Trash drops weren't repeated: once the file list arrives they take the same path as Thunar's, checked for #34.

**5. Cost.** Measured in the VM and in the build container:
- **Package:** the `.deb` grows from 8,639,864 to 8,746,456 bytes (+0.1 MB), the installed size from 27,901 to 28,247 KiB, and the binary from 37.7 to 38.2 MB. New `Depends`: `libqt6core6t64`, `libqt6gui6`, `libqt6widgets6`, `libstdc++6`, plus `qt6-wayland` by hand. A Qt-linked binary needs those libraries even when it runs on winit.
- **ISO:** `apt-get install --assume-no libqt6core6t64 libqt6gui6 libqt6widgets6 qt6-wayland` on the live system (the ISO's own package set) adds **37 packages: 27.8 MB to download, 112 MB installed**. That counts recommends, which the ISO installs; without them it's 32 packages, 25.3 MB and 95.7 MB. ICU 76 is the largest part. Qt Quick and QML come in too, because `qt6-wayland`'s compositor library depends on them, along with Qt SVG, translations and the GTK platform theme. The ISO already has GTK 3, but no Qt. The 885 files from those packages, packed with `mksquashfs -comp xz` (the ISO's own compression), come to **32.3 MB**, so the 1,083 MB ISO would grow by **about 3%**. That cost is paid once: a second Qt app adds only its own package.
- **Start-up and memory**, rough: time from launch to Slint's `Backend:` line (the window shown), then Rss and Pss two seconds later, five runs each. Qt: **37–53 ms, 41–44 MB Rss** (Pss 17–18 MB with two Qt windows sharing the libraries, 34–35 MB alone). winit with `femtovg-wgpu`: **75–91 ms, 124–125 MB Rss**. That winit figure is on lavapipe (`SLINT_WGPU_CPU=1`), because under `egl-headless` the winit build either found no adapter or, with `WGPU_BACKEND=gl`, never showed a window. llvmpipe inflates it, so take it as an upper bound, not a fair comparison. What can be said: Qt is not slower to start, and not heavier.

**6. The other apps and wgpu.** How each one uses wgpu today:
- **Promise** composes its piece on the CPU (`image`) and hands Slint a `SharedPixelBuffer` (`piece.rs`).
- **The library** decodes thumbnails and the large view into `SharedPixelBuffer`s.
- **The brush designer** runs its brush steps on **its own** wgpu device (`render.rs`, compute shaders, then one read back) and shows the result as a `SharedPixelBuffer`. That device has nothing to do with Slint's.

None of them uses Slint's wgpu interop: no `unstable-wgpu-30` feature, no `set_rendering_notifier`, no `Image::try_from(wgpu::Texture)`. So **all three would run on the Qt backend as they are**. The brush designer keeps its GPU compute; only drawing the UI moves from wgpu (on the GPU) to QPainter (on the CPU). Whether Promise's large canvas scrolls and zooms smoothly through QPainter wasn't tried.
- **On the Qt backend there's no wgpu at all.** In Slint 1.18.1's selector (`i-slint-backend-selector/api.rs`, `select_internal`), `"qt"` returns "does not implement renderer selection by name" if a renderer is named, and "does not implement renderer selection by graphics API" if `require_wgpu_30` was asked for. Only winit and linuxkms take either. The Qt renderer doesn't override `set_rendering_notifier` (the core's default returns `Unsupported`). So **an app that wants to draw into Slint's own wgpu surface** (the door `unstable-wgpu-30` was kept open for, `decisions-log.md` 13 October) **can't be on the Qt backend.** A canvas drawn on the GPU and shown through a `SharedPixelBuffer` can, at the cost of a read back each frame.
- **Choosing per app works.** The backend is chosen at run time by `BackendSelector`, so `init` can pick Qt for one app and winit for the rest. The Qt code only has to be compiled into the apps that use it: `slint = { workspace = true, features = ["backend-qt"] }` in that app's own `Cargo.toml` (or a `qt` feature on `zyme-app` that the app turns on). zbuild runs `cargo deb` one crate at a time, and resolver 3 unifies features only within one build, so the other packages don't link Qt. A `cargo build --workspace` (or Clippy, or tests) does unify them, so the host needs Qt's dev files once any app turns it on, or falls back to `no_qt`.

**7. macOS and Windows** (from source and Qt's docs, not run). `start_drag` and `dispatchDragEvent` in `qt_window.rs` have no platform branches; the only platform comments in the file are about window sizing and clicks on Windows. They speak only `QDrag`, `QMimeData::setUrls` and `QWidget`'s drag events, which Qt's Cocoa plugin maps to `NSDraggingSession` and `NSDraggingDestination`, and its Windows plugin to OLE (`DoDragDrop`, `IDropTarget`, `CF_HDROP`). So the same `zyme-files` should drag to and from Finder and Explorer. Both platforms pass the modifier state to the drop target (Cocoa's drag operation, OLE's key state), so Ctrl or Option may choose copy there, unlike on Wayfire. The contained world launches its sub-apps inside itself (`CONTEXT.md` §4.6). If they are separate windows, Qt carries drags between them and to Finder or Explorer. If they're drawn in one window, the in-window drag of §6.7 already covers them. Shipping Qt there means bundling its frameworks or DLLs with the app (`macdeployqt`, `windeployqt`). That wasn't measured.

**The [suggested] plan** (findings, not decisions; steps 1–3 built in #41, §2):
1. **Move only `zyme-files` to the Qt backend for now.** It's the app whose job is dragging files, it needs no wgpu, and it gains drags between windows, to and from other programs, and onto the desktop, with no change to its markup. Promise, the library and the brush designer would work on Qt too. Move each one when it gets drop targets (§7 step 2), not before, so the image pays for Qt only once something uses it.
2. **The change to `zyme_app::init`:** keep `init(app_id)` as it is (winit + `femtovg-wgpu`). Add a `qt` feature to `zyme-app` that turns on `slint/backend-qt`. With it, `init` selects `"qt"` first and falls back to winit + `femtovg-wgpu` if Qt can't start (no Qt at build time, or no platform plugin). `SLINT_BACKEND` overrides it for testing. In `zyme-files`: `zyme-app = { workspace = true, features = ["qt"] }`, add `qt6-wayland` to `depends`, and add `qt6-base-dev` to `build/Containerfile`, with a build check that fails if Qt wasn't found (no silent `no_qt`).
3. **Adopt the desktop's rule in `zyme-files`:** a drag from outside the window moves when the source allows it (the variant under question 2). Ctrl keeps copying for drags inside the window.
4. **ISO cost:** about 32 MB compressed (+3%), 112 MB installed, once.
5. **Leave the frame question separate.** Both backends draw a foreign title bar under the current Wayfire config.

**[decided] items this touches** (flagged, not decided):
- **The portability rule** (`CONTEXT.md` §2.4, §4.5: "Write against **wgpu** (Rust) or **Qt** (C++)"). On the Qt backend a Rust app draws through Qt's QPainter, not wgpu. Rust on Qt isn't one of the rule's two pairings as written, but it's still a portable graphics layer, and the app still touches neither Wayland nor X.
- **`init` selects winit with `femtovg-wgpu` by name** (`decisions-log.md`, 13 October: "naming the renderer pins every app to wgpu"). Step 2 makes that true only for apps without the `qt` feature.
- **Slint renders through wgpu** (`decisions-log.md`, 13 October, "`unstable-wgpu-30` leaves a door open to embedding wgpu canvases later"). An app on the Qt backend closes that door for itself (question 6).
- §2's **move when the source offers it** is decided for the desktop. Step 3 extends it to `zyme-files`.

## 7. MVP

The **[suggested]** plan, smallest and surest first:

1. **Built** (#34, zyme-shell 0.6.0): **the wallpaper takes drops from other programs** (§2, §6.5). `panels.rs` gets the data device; the desktop gets "these paths, dropped at this point" through `drop_target` and `put_into`. *It's the only piece that works today without touching Slint, and every later step needs it. Its sources for now are non-Zyme programs (a file manager, a browser).* Ctrl-to-copy waits on the compositor (§4).
2. **Let Slint do the apps** (questions 1 and 2), one of two ways. Either way `zyme-files`' `DragArea`s (already carrying file paths, §6.7) drag out of its window, Promise and the library get `DropArea`s, and step 1 already receives them. *No platform code in apps.*
   - **Run the apps that need drag and drop on Slint's Qt backend**, which has it today (§6.8). **Run for #39** (§6.9): `zyme-files` works both ways under Wayfire, and Qt costs about 32 MB on the ISO, once. **Built for `zyme-files` (#41, zyme-files 0.6.0, zyme-app 0.3.0):** the `qt` feature and `zyme_app::init_qt`, with drops from outside moving (§2). Promise and the library move when they get drop targets.
   - **Or wait for the winit backend.** Check each Slint release; when it implements `start_drag` and `process_drag_event`, nothing in the apps changes. Until then the shared file clipboard (#10) carries files between Zyme windows.
3. **Only if neither works out:** a drag-and-drop module in `zyme-app` with a portable API (`drop target for this window`, `start a drag of these paths`). Linux: the second Wayland connection of §6.3, about 500–700 lines with drag-out. macOS and Windows drops: winit's `DroppedFile` through `on_winit_window_event`, about 50 lines each, no position. macOS and Windows drag-out: native, about 200–300 lines each. **Several days, and it needs the portability-rule call in §4 first.**
4. **Built** (#44, zyme-shell 0.7.0): the desktop as a drag source (§2), so icons can be dropped into apps. Ctrl held before dragging offers copy only.

## 8. Connects to

- `crates/zyme-shell/src/panels.rs` (the layer-shell platform: where step 1 lives) and `crates/zyme-shell/src/desktop.rs` (`drop_target`, `put_into`).
- `crates/zyme-files/` (`zyme_files::ops::paste`; the clipboard that stands in for drag and drop between windows meanwhile; the in-window drag of §6.7).
- `crates/zyme-app/` (where step 3 would live).
- `CONTEXT.md` §2.4 and §4 (the portability rule), §4.6 (the contained world).
- Issues #11 (the rumination), #24 (this spike), #32 (the in-window drag in `zyme-files`), #34 (the wallpaper's drops), #38 (the Qt backend correction), #39 (the Qt-backend spike, §6.9) and #44 (the desktop as a drag source).
