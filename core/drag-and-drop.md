---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [shell, file-browser, design-system, promise, library]
updated: 2026-10-15
---

# Drag and drop between windows

## 1. Purpose

What it takes to drag files from one window to another: from `zyme-files` onto the desktop, from a stock file manager into Promise, from the desktop into an app. This file holds the findings of the spike (#24, spawned from #11) and the plan that follows from them. *Before building anything, find out what Slint, winit and the compositor already do, because the answer decides where the code has to live.*

The short answers, for Slint 1.18.1 on winit 0.30.13:

| | Question | Answer |
|---|---|---|
| 1 | Can a Slint app (winit) start a drag another client receives? | **No**, on every platform. A `DragArea` only drags inside its own window. |
| 2 | Does a `DropArea` (winit) take files dropped from another client? | **No**, on every platform. Nothing arrives; `can-drop` and `dropped` never run. |
| 3 | How much is a drop target on the shell's wallpaper? | **Small**, and now **built** (#34, zyme-shell 0.6.0): about 600 lines with tests across `panels.rs`, `desktop.rs` and the UI. Wayfire does deliver drags to the background layer. |
| 4 | macOS and Windows? | Same as 1 and 2 in Slint. winit itself does deliver dropped file paths there (no position), which an app could catch; it can't start drags anywhere. |

## 2. Decided

- **[decided]** **The wallpaper takes drops from other programs** (§7 step 1, specified in #34, built in zyme-shell 0.6.0). In `--panels` mode the wallpaper's surface accepts `text/uri-list` and nothing else; the bars take no drops. While a drag hovers, the folder, Pool or Trash under the pointer lights up as for the desktop's own drags, or else the cell it would land in is boxed in ink. Onto a folder: into it. Onto the Pool: into the top of the current Pool folder. Onto the Trash: to the trash. Onto bare wallpaper: into the Desktop folder, at the free cell nearest the drop, selected. *Every target goes through the desktop's own paths (`drop_target`, `zyme_files::ops::paste`, the layout file), so a drop from outside behaves like a drag on the desktop.*
- **[decided]** **Move when the source offers it, otherwise copy.** The wallpaper offers move and copy and prefers move; the compositor settles the action. A browser's download offers only copy, so it copies.
- The rest of the plan in §7 is still **[suggested]**.

## 3. Leaning

- **[leaning]** Build the shell's drop target first, and leave the apps' drag and drop to Slint for now. *The shell already speaks Wayland, so its part is small and needed in every version of the plan. The apps' part is Slint's job: its core already has the hooks (§6.1), and doing it ourselves means platform code in every app.*

## 4. Open questions

- ~~**Does Wayfire 0.9 send drags to a background-layer surface?**~~ **Yes** (checked in the VM for #34, §6.6): with the spike's shell, a file dragged from Thunar onto bare wallpaper arrived and was copied into `~/Desktop`.
- ~~**Copy or move for a drop from another program?**~~ Prefer move, take copy when that's all the source offers: now [decided] (§2).
- **How does Ctrl make a copy under Wayfire?** **[open]** It doesn't yet. *The plan assumed GTK sources offer only copy while Ctrl is held. On Wayland they can't: a source names its actions once, when the drag starts, and Thunar always offers copy and move, with or without Ctrl (seen in the VM, Ctrl held before the press and throughout). Choosing by modifier is the compositor's job, and wlroots 0.18 (under Wayfire 0.9) doesn't do it: it always picks the destination's preference, and during a drag no client sees the keyboard.* So a file manager's drop onto the desktop always moves, and a copy-only source (a browser) copies. Ways out: a small Wayfire plugin, or a wlroots that picks the action by modifier (Ctrl → copy, Shift → move, as Mutter and Weston do); or the desktop could prefer copy for drops from outside, which changes the decided rule. *Flagged rather than worked around: it's the compositor's gap, and the rule is right once the compositor is.*
- **How long to wait for Slint?** **[open]** **[suggested]** Re-check at every Slint bump (search `fn start_drag` and `process_drag_event` in `i-slint-backend-winit`). If an app needs drops before Slint has them, build only the drop side of §7 step 3, on Linux first.
- **Does an app-side Wayland connection break the portability rule?** **[open]** §2.4 says nothing Linux-specific goes into an application. Code in `zyme-app` behind a portable API is the same shape as winit (platform code inside a portable layer), but it would be Zyme's own Wayland code linked into every app. *Flagged because it touches a [decided] item. It only matters if §7 step 3 is built.*

## 5. Ideas

- **[idea]** The desktop as a drag source: start a real Wayland drag (`wl_data_source`, `text/uri-list`) when an icon drag passes its threshold, so icons can be dropped onto other programs, and treat a drop back onto the wallpaper as today's in-window move. The shell owns its connection and the press serial, so this is possible now; it is only worth it once something worth dropping onto exists (§7 step 2).
- **[idea]** The contained world on macOS and Windows takes files from Finder and Explorer through winit's `DroppedFile` (§6.4), landing at the first free cells, since there's no drop position.
- **[idea]** A drop onto a taskbar cell raises that app's window, as macOS's Dock does, so you can drag onto a window that's hidden. Needs the bars to take drags too (`Panels::take_drops` on the taskbar's window, then a hover timer).

## 6. Research

### 6.1 How Slint 1.18 does drag and drop

Sources read: `~/.cargo/registry/src/*/i-slint-core-1.18.1`, `i-slint-backend-winit-1.18.1`, `i-slint-backend-testing-1.18.1`, `slint-1.18.1/tests/native_drag.rs`.

- `DragArea` and `DropArea` (`items/drag_n_drop.rs`) carry a `data-transfer`: plain text, an image, file paths (`set_file_paths`, stored as local paths) and an in-memory value (`data_transfer.rs`). In `.slint` it is opaque; Rust reads it.
- **The native hooks exist in the core.** `WindowAdapterInternal::start_drag(&DragRequest) -> bool` (`window.rs:315–326`) is what a `DragArea` calls once a drag passes 8px. Its default returns `false`, and then the core runs the **in-window drag**: the drag image follows the pointer and only `DropArea`s in the same window can take it. Incoming drags enter through `WindowInner::process_drag_event(BackendDragEvent)` (`window.rs:1157`), and a backend reports the end with `report_drag_finished`.
- **Only the testing backend implements them** (`testing_backend.rs:436`, a simulation for `tests/native_drag.rs`). `grep -rn "fn start_drag\|process_drag_event" i-slint-backend-winit-1.18.1` finds nothing.
- **The winit backend ignores winit's file events.** The `WindowEvent`s it handles are `AxisMotion CloseRequested CursorLeft CursorMoved Focused Ime KeyboardInput MouseInput MouseWheel Occluded PinchGesture RedrawRequested Resized RotationGesture ScaleFactorChanged ThemeChanged Touch` (and `WindowActiveChanged`). No `DroppedFile` or `HoveredFile`.
- The docs' "from another application on platforms that support it" (`i-slint-compiler-1.18.1/builtin_elements.rs:1855`) therefore means none of the desktop backends in 1.18.1. The `DragAction` docs say "once native drag-and-drop is in play" (`i-slint-common/enums.rs:649`), and the data-transfer docs point at the tracking issue (slint-ui/slint#1967). *The plumbing landed before the backends: it reads as the next step upstream, not a refusal.*
- `process_drag_event` is public on `WindowInner`, which is internal API. A Zyme platform layer could call it to light up `DropArea`s, pinned to `=1.18.1` the way `zyme-shell` already pins `i-slint-backend-testing`. A plain Rust callback is the sturdier choice.

### 6.2 What winit 0.30 does

Source: `winit-0.30.13/src`.

- `WindowEvent::DroppedFile(PathBuf)`, `HoveredFile`, `HoveredFileCancelled`: one event per file, **no position**.
- Produced by X11 (`x11/event_processor.rs`, XDND with `text/uri-list`), macOS (`macos/window_delegate.rs`) and Windows (`windows/drop_handler.rs`). **Not Wayland:** `platform_impl/linux/wayland/` has no data device at all.
- **No way to start a drag** on any platform.
- Slint's clipboard on Wayland is `arboard` (with `wayland-data-control`), which does selections only.

### 6.3 Question 1 and 2 on Wayland: no, twice over

On Wayland both layers are missing: winit has no `wl_data_device`, and Slint wouldn't forward one if it had. A `DragArea` in a winit window stays in-window; dropping it outside ends the drag with `DragAction.none`. A `DropArea` never sees a drag from another client, and the compositor shows the source a no-drop cursor because the window never accepts a MIME type. Under XWayland (`WAYLAND_DISPLAY` unset) winit would deliver `DroppedFile`, and Slint would still drop it on the floor.

**What could fill the gap without Slint** (for §7 step 3): open a second Wayland connection onto winit's display (`Backend::from_foreign_display`, from the window's raw display handle), bind `wl_data_device_manager`, and match drag `enter` events to the window's own `wl_surface`. That is how `smithay-clipboard` 0.7.3 works (`src/lib.rs:35`), and it also makes its own `wl_pointer` on that connection to get the press serial a drag needs (`state.rs:375`). So both directions are possible from inside an app, at the cost of hand-written Wayland code.

### 6.4 Question 4: macOS and Windows

From the same sources; no hardware needed and none used.

- **Drop into an app.** winit's `NSDraggingDestination` (macOS: `draggingEntered:` → `HoveredFile`, `performDragOperation:` → `DroppedFile`, via `NSFilenamesPboardType`) and its OLE `IDropTarget` (Windows: `CF_HDROP`, always `DROPEFFECT_COPY`, positions ignored, registered unless `with_drag_and_drop(false)`, which needs `OleInitialize`) do deliver file paths. **Slint ignores them**, so a `DropArea` gets nothing. An app can catch them itself with `slint::winit_030::WinitWindowAccessor::on_winit_window_event` (feature `unstable-winit-030`); `dnd-probe` does exactly that. There's no drop position, so "which folder was it dropped on" isn't answerable without native code.
- **Drag out of an app.** Neither Slint nor winit can. It needs native code per platform: `NSDraggingSession` (objc2) on macOS, `DoDragDrop` with an `IDataObject` (windows crate) on Windows. The `drag` crate does both but uses GTK on Linux, which a winit app doesn't have.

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

- **Q1, Q2, Q4: from source** (§6.1–6.4), which is decisive here: the code paths don't exist, so no runtime test can make them appear.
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

When the winit backend implements `start_drag` (§7 step 2), these same `DragArea`s carry file paths out of the window, and the `DropArea`s take drags in, with no change in `zyme-files`.

**Two panes (#33).** Until drags cross windows, `zyme-files`' split view (F3) puts two folders in one window, so the in-window path is enough to drag between them. A drag records the pane it started in (`Drops.from-pane`), and the other pane takes it: a `DropArea` beneath the whole pane (anything there that isn't a folder means the pane's own folder; `TouchArea` and `Flickable` ignore drag events, so it sees what the rows don't take), its folders, and every step of its path, its own folder included. A press anywhere in a pane makes it the active one before anything else happens, so the drag always carries the active pane's selection.

## 7. MVP

The **[suggested]** plan, smallest and surest first:

1. **Built** (#34, zyme-shell 0.6.0): **the wallpaper takes drops from other programs** (§2, §6.5). `panels.rs` gets the data device; the desktop gets "these paths, dropped at this point" through `drop_target` and `put_into`. *It's the only piece that works today without touching Slint, and every later step needs it. Its sources for now are non-Zyme programs (a file manager, a browser).* Ctrl-to-copy waits on the compositor (§4).
2. **Wait for Slint for the apps** (questions 1 and 2). Check each Slint release; when the winit backend implements `start_drag` and `process_drag_event`, `zyme-files`' `DragArea`s (already carrying file paths, §6.7) drag out of its window, and Promise and the library get `DropArea`s, and step 1 already receives them. Until then the shared file clipboard (#10) carries files between Zyme windows. *No cost now, and no platform code in apps.*
3. **Only if waiting is too slow:** a drag-and-drop module in `zyme-app` with a portable API (`drop target for this window`, `start a drag of these paths`). Linux: the second Wayland connection of §6.3, about 500–700 lines with drag-out. macOS and Windows drops: winit's `DroppedFile` through `on_winit_window_event`, about 50 lines each, no position. macOS and Windows drag-out: native, about 200–300 lines each. **Several days, and it needs the portability-rule call in §4 first.**
4. **Later, with step 2 or 3:** the desktop as a drag source (§5), so icons can be dropped into apps.

## 8. Connects to

- `crates/zyme-shell/src/panels.rs` (the layer-shell platform: where step 1 lives) and `crates/zyme-shell/src/desktop.rs` (`drop_target`, `put_into`).
- `crates/zyme-files/` (`zyme_files::ops::paste`; the clipboard that stands in for drag and drop between windows meanwhile; the in-window drag of §6.7).
- `crates/zyme-app/` (where step 3 would live).
- `CONTEXT.md` §2.4 and §4 (the portability rule), §4.6 (the contained world).
- Issues #11 (the rumination), #24 (this spike), #32 (the in-window drag in `zyme-files`) and #34 (the wallpaper's drops).
