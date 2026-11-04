# Work log

A compact history of completed GitHub issues, newest first. Each entry:

```
## [NN] #<issue> — <title> (<date>)
What: 1–2 lines on what was done.
Where: master / PR #N (merged) / spawned #N, #N / closed-no-action.
Choices: decisions the executor made on its own.
Files: the main files touched.
```

## [119] #179 — app-feel: four visibility tiers, new features start in menus (2026-11-03)
What: `core/app-feel.md` gains §3.7 Visibility tiers: always / contextual (an options bar under the top bar in a canvas app) / menus (menu bar and right-click) / keys only; a new feature starts in tier 3 and is promoted only with a stated reason; never in two visible tiers at once (Files' [109] as the example; [120], [121], [102]/[103] noted). Decisions-log entry, [decided], quoting the author. Docs only.
Where: PR (fix/119-visibility-tiers)
Choices:
- Placed as §3.7, right after §3.6 Panels and controls (its closest neighbour), and renumbered the old §3.7–§3.15 to §3.8–§3.16 with every in-file reference; a grep found no reference outside the file past §3.6 (code cites §3.1–§3.6 only). Historical log entries were left as written.
- Promotion's "stated reason" is to be written where the feature is specced (its issue or piece file); the spec didn't say where.
- Spelled out the Files example's removed actions (new folder, rename, copy, cut, paste, trash) from the [109] entry. `updated:` bumped to 2026-11-03.
Files: core/app-feel.md, decisions-log.md, WORKLOG.md

## [118] #178 — Home layout: user `user`, ~/Zyme as the default input, outputs named after the app (2026-11-03)
What: zyme-io 0.5.0: `~/Zyme` itself is every app's default input (and the fallback for a missing one); default outputs are `~/Zyme/<App>` (`zyme_io::app_name`, now shared by Files and Connections); an `io.json` input of exactly `~/Zyme/Default` reads as `~/Zyme` and is written so on the next change, the folder untouched; `images(root, skip)` / `Draw::draw(root, skip)` skip any subfolder in `Config::skipped()` (every app's output in `io.json`, plus `~/Zyme/shapes`), never the root. Promise, Z, Shotgun pass it on every draw; `zyme-matte --run` leaves the same folders out. The live ISO's user is `user` (hostname `zyme`). `zyme-session` makes `~/Zyme`, no `Default`.
Where: PR (feature/118-home-layout)
Choices:
- Folder name from the display name: exactly `app_name(slug)` as Files' menus and Connections already showed it (first letter capitalised, `-`/`_` to spaces): `Z`, `Promise`, `Shotgun`, `Matte`, `Brush designer` (with a space). The function moved into `zyme-io`; Files and Connections re-export it.
- The skip list is passed in rather than read inside `images`, so tests stay off the real config; apps read it afresh per draw (`io.config().skipped()`, one small file read). Paths compare lexically, as `io.json` stores them. An unreadable `io.json` skips only `shapes`. Skipping is by exact folder at any depth, so `refs/Z` isn't skipped because `~/Zyme/Z` is.
- The old-default rewrite happens in `Config::read` (every reader sees `~/Zyme`) and `Config::change` compares against the file as stored, so any write (an app joining) persists it.
- Files and Connections show skipped folders no differently: outputs already carry Files' `out` badge, and Connections' folder node shows the path under its name (an output node is titled like its app, e.g. "Promise", told apart by `~/Zyme/Promise`).
- `~/Zyme/cutouts` is ordinary material, walked like any subfolder.
- `vm/zvm ssh` and `vm/README.md`'s install steps keep `zyme`: that's the hand-installed baseline VM, not the live ISO. The live paragraph in `vm/README.md` and `core/distro.md`'s serial getty now say `user`. Historical records (`core/drag-and-drop.md` §127's 15 October run, `vm/images/*evidence*`) left as they were.
- Versions: zyme-io 0.5.0 (API change), Promise 0.11.0, Z 0.22.0, Shotgun 0.3.0, Matte 0.3.0, Files 0.19.2, Connections 0.1.2, Session 0.1.12. zyme-shell not bumped (only a test path changed).
- **Not done:** the live ISO wasn't built or booted (QEMU flow; the author's desktop was live). `build/live/auto/config` checked by reading: `username=user hostname=zyme`; no live-build hook names the user. Verified instead: zyme-io tests (`no_default_folder_is_made`, `the_old_default_input_reads_as_zyme_and_its_folder_is_let_be`, `an_input_walk_skips_every_output_and_the_shapes`, `skips_the_folders_it_is_told_to_but_not_its_own`), fmt, Clippy (`--workspace --all-targets --locked -D warnings`), `cargo test --workspace --locked`, and Z and Shotgun run 6 s each on Qt offscreen under a throwaway HOME: `io.json` got input `~/Zyme`, outputs `~/Zyme/Z` and `~/Zyme/Shotgun`, and no `Default`.
Files: crates/zyme-io/src/{lib,config}.rs, crates/zyme-{promise,z,shotgun}/src/main.rs + tests + ui/app.slint, crates/zyme-matte/src/{main,run}.rs, crates/zyme-files/src/{main,roles}.rs, crates/zyme-connections/src/{graph,layout,main,positions}.rs, crates/zyme-session/src/main.rs, crates/zyme-shell/src/panels.rs, build/live/auto/config, Cargo.lock, CONTEXT.md, components.md, decisions-log.md, core/{distro,pool}.md, apps/{promise,shotgun,z,connections}.md, vm/README.md

## [117] #177 — Z: drag a layer or the selection out as a PNG (2026-11-03)
What: Z 0.21.0: a layer row dragged out of Z, or with Move a Mod + drag inside the selection, lands on Files or the desktop as the PNG Export as PNG writes (`<layer name>.png`, byte for byte: `export::encode` is shared), offered as a file path (`text/uri-list` on Qt); a row let go on the list still reorders ([101]). New `drag` module (`Outbox`: offer at the press, write on a thread, wait at drag start, clean up). zyme-app 0.6.0: `CanvasView` gets a `DragArea` over the view (`CanvasState.drag-data`, `drag-image`, `drag-began`, `drag-ended`), inert unless the app fills `drag-data`.
Where: PR (feature/117-z-drag-out)
Choices:
- Mechanism: Files' (`core/drag-and-drop.md` §6.8): a Slint `DragArea` whose data holds file paths, so on Qt it becomes a `QDrag`. Its data is read when the drag starts, so the press asks Rust what to carry: Rust names the file at once and writes it on a thread (a click costs a copy of the layer, not an encode), and the drag starting joins the writer. Before any press the data holds a user-data-only mark (non-empty, so the press arms the `DragArea`; no native payload, so a mark-only drag stays in the window); a press that's the canvas's own empties it, which makes the `DragArea` let go on the next move.
- Leaving the list: a Slint `DragArea` can't take over a pointer gesture already under way (it arms at the press and intercepts at 8 px), so the reorder now rides on the same drag: every row drag is a `DragArea` drag, and each row is a `DropArea` for Z's own row drag (over the row and half the gap either side, enabled only while `drag-row >= 0`). Let go on a row it moves there (the line follows `can-drop`), outside Z it lands as a PNG, elsewhere in Z nothing. Esc cancels (Qt's own, and the dispatcher's `CancelDrag` for the in-window drag). A row's drag now starts at 8 px in any direction (the old reorder counted only vertical motion). The layer rows' model is updated in place when its length is unchanged, so `show()` mid-drag doesn't recreate the source row and lose `drag-finished`.
- Several layers: a selected row carries every selected layer, top first, each its own PNG (`-2` for a repeated name), matching [102]'s "a selected row dragged takes the others along"; an unselected row carries its own layer. A row always carries its whole layer (mask applied, trimmed), whatever's selected on the canvas.
- Key conflict: Mod + press with Move, a selection, the point at least half selected (inside the ants) and not on a corner (`distorts_at`) lifts; a corner inside the selection still distorts, and outside the selection, with Space, with no selection or with any other tool, Mod + drag still pans. A clean split, recorded in `core/app-feel.md` §3.1 as a second exception. A plain drag still moves. A Mod press inside the selection with nothing of the layer showing there says "Nothing of this layer shows in the selection: nothing to drag." and does nothing else.
- Temporary files: `<temp>/zyme-z-drags-<pid>-<n>/<offer>/<layer name>.png` (`std::env::temp_dir()`, as the codebase's other per-process temp folders). An offer no drag took out (a click, a drag let go inside Z, a cancel) is deleted at once without waiting (a stop flag; the writer deletes the folder itself if still running); one that left is kept until Z closes, when the whole folder goes (`Outbox`'s `Drop`). Written whole and renamed in (`zyme_io::write_whole`).
- Actions: the drags allow move and copy. Files and the desktop *move* drags from another program (`core/drag-and-drop.md` §2) and Slint clamps a target's choice to the source's allowed set, so copy-only would be refused; moving a temporary file away is harmless. Z's own drops: while one of its drags is out the canvas takes no drops (`takes-drops` off), and a row reorder returns `none`, so its file is withdrawn.
- Drag image: the row's thumbnail (`layer.thumb`), or the lift's part as a thumbnail, centred on the pointer.
- Keys sheet: two rows ("Drag a layer row out of Z", "Move: Mod+drag the selection"); the rows' hover text mentions dragging out.
- Z's `build.rs` now emits Slint debug info in debug builds, as Files' does, so the window test finds the rows (`ElementHandle`).
- Versions: zyme-app 0.6.0 (new `CanvasState` API), Z 0.21.0. Promise not bumped (unchanged behaviour; it only recompiles the view, whose `DragArea` is inert with empty data).
- **Gaps, not claimed:** nothing was dragged by hand under Wayfire onto a Files folder or the desktop (the Done-when check): the author's desktop was live and no isolated compositor is installed. Verified instead: `a_dragged_row_and_a_lift_carry_what_export_writes` (row and lift PNG bytes equal Export's, masked layer, half-strength selection, several selected layers), `mod_inside_the_selection_lifts_and_pans_or_distorts_elsewhere` (the gesture split), `a_row_dragged_in_the_window_reorders_and_lets_its_file_go` (the window on the testing backend's in-window drag: press offers, click withdraws, a drag over the rows moves the line and reorders, the canvas refuses drops meanwhile), `drag::tests` (names, cleanup, nothing showing), fmt, Clippy (`--workspace --all-targets --locked -D warnings`), `cargo test --workspace --locked`, and Z ran 6 s on Qt offscreen under a throwaway HOME (`Backend: Qt backend (platform offscreen)`, with `QT_QPA_PLATFORMTHEME=none`). Unverified on Qt: whether the `changed dragging` handler (which joins the writer) always runs before a fast drop, the native drag image, and the hover cursor (inside the selection with Mod it still shows the hand).
Files: crates/zyme-app/{Cargo.toml,ui/canvas.slint}, crates/zyme-z/{Cargo.toml,build.rs,src/drag.rs,src/export.rs,src/keys.rs,src/main.rs,src/tests.rs,ui/app.slint}, Cargo.lock, apps/z.md, components.md, core/drag-and-drop.md, core/app-feel.md

## [116] #161 — Z: drop pictures onto the canvas as new layers (2026-11-03)
What: Z 0.20.0 takes image files dropped on its canvas from Files, the desktop or another program: each lands as a new layer above the current one, read and fitted as Import reads a picture (a `.zyme` as its flattened picture), the first centred on the drop point and the rest cascading 36 px from it; the dropped layers are selected, the last current; files Z can't open are skipped and counted on the status line; one undo step per drop. zyme-app 0.5.0: `CanvasView` gets a `DropArea` (`CanvasState.takes-drops`, `carries-files`, `files-dropped`). zyme-canvas 0.17.0: `Piece::drop_layers`, `Canvas::drop_layers`/`drop_point`, `piece::read_dropped`/`Dropped`, and `canvas_glue!` answers `carries-files`.
Where: PR (feature/116-z-drop)
Choices:
- Received as [97] settled: a Slint `DropArea` on the Qt backend, as Files does. It lives in the shared `@zyme/canvas.slint` `CanvasView`, over the whole view, off unless the app sets `CanvasState.takes-drops`; the placing is in `zyme-canvas`, so Promise can adopt it by setting the flag and answering `files-dropped`. Only Z is wired. Promise isn't bumped (its behaviour is unchanged; it only recompiles the new view).
- Always a copy: `can-drop` offers `DragAction.copy` for a drag carrying file paths (nothing otherwise), `dropped` returns copy.
- Hover feedback: the view framed with a 2 px dark ring inside a 2 px light one while a drag is over it (the double ring Move's grips and the brush ring use, so it shows on any picture). No preview of where the layers will land.
- Placement: "above the current one", the spec's words, though Import still puts its picture on top; at the bottom of an empty piece. The drop point is taken through the camera when the drop happens (`Canvas::drop_point`, floored) and clamped onto the canvas, so a drop on the pasteboard lands at the nearest edge. Centring as `place` does (odd sizes half a pixel up-left). Cascade 36 px down and right from the previous, back to the drop point before a centre would leave the canvas (Import wraps to the canvas's centre; a drop wraps to its point). When the last dropped layer is the top one, a following Import cascades from it.
- Selection: the dropped layers selected, the last one current, as Duplicate leaves its copies; undo restores the selection before (`Step::Picked` around the `Step::Added`s, one `Step::Many`).
- Reading: `read_dropped` reads every path on one thread (as Import's `load` does for one) through `piece::read` and `piece::fit`; anything that fails to read is skipped (not filtered by extension first: a folder, text, a missing file all count). Status: "Skipped N file(s) Z can't open." / "Nothing added: Z can't open the N file(s) dropped."; a clean drop clears the status line.
- A drop on an empty piece doesn't refit the camera (Import's first picture does): the person aimed it.
- A drop on the layer list does nothing (only the canvas view takes drops), and a drop during a stroke adds nothing ("let go of the canvas first"), which a real drag can't reach.
- Versions: zyme-app 0.5.0 (new `CanvasState` API), zyme-canvas 0.17.0, Z 0.20.0.
- **Gaps, not claimed:** the drop wasn't made by hand under Wayfire (nor on Hyprland): the author's desktop was live and no isolated compositor is installed. Verified instead: `piece::tests::a_drop_lands_above_the_current_layer_cascading_from_the_point`, `piece::tests::dropped_files_read_in_order_and_count_the_rest` and Z's `files_dropped_on_the_canvas_land_as_layers_at_the_point` (paths and a view point through the camera → layers, positions, selection, skipped count, one Mod + Z), fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean, and Z ran 6 s on Qt offscreen under a throwaway HOME (`Backend: Qt backend (platform offscreen)`; `QT_QPA_PLATFORMTHEME=none` needed here, as on master, or GTK's platform theme fails with no display). The `DropArea` itself (the frame, the copy action, the point it reports) isn't exercised by a test: only the Rust handler behind it is.
Files: crates/zyme-app/{Cargo.toml,ui/canvas.slint}, crates/zyme-canvas/{Cargo.toml,src/piece.rs,src/canvas.rs,src/glue.rs}, crates/zyme-z/{Cargo.toml,src/main.rs,src/tests.rs}, Cargo.lock, apps/z.md, components.md, core/drag-and-drop.md

## [115] #176 — Every app on Slint's Qt backend: zyme_app::init picks Qt (2026-11-03)
What: zyme-app 0.4.0: `init` selects Slint's Qt backend (the `qt` feature, now on by default), with `init_qt`'s fallback (winit + `femtovg-wgpu` where Qt can't start; `SLINT_BACKEND` overrides); `init_qt` is gone and Files calls `init`. Z, Promise, the brush designer, Shotgun, Connections, hello, Files and Look all start on Qt, and every package (and `build/template/`) names `qt6-wayland`. zyme-canvas 0.16.0 keeps Shift and Alt from the window's key events too (`CanvasState.modifier-key`, from the canvas apps' `capture-key-pressed`/`-released`; `keys::modifier_key`, a Caps Lock release letting Shift go), since `follow_winit_modifiers` never fires on Qt and the canvas's Shift and Alt would never have been held there. Z's frame times on Qt at 4096² measured and recorded; Qt is noticeably slow (a Move paints ~10 frames/s), so follow-up #197 ([125], proposed).
Where: PR (feature/115-qt-everywhere); spawned #197
Choices:
- `init_qt` removed outright, no deprecated alias: Files was its only caller, in-repo. The `qt` feature stays (default on) so a crate could opt out with `default-features = false`; without it `init` is winit alone. Files' explicit `features = ["qt"]` dropped (its `slint` keeps `backend-qt`, which it names for its own reasons).
- Build-time Qt check unchanged: `build.rs`'s `cfg(zyme_qt)` from qttypes' `DEP_QT_FOUND`, a warning on a dev host without Qt, a failure under `ZYME_REQUIRE_QT` (zbuild). `zyme-hello`'s package built in the trixie container with it: Qt's three libraries and `qt6-wayland` in `Depends`.
- The shell is untouched: it doesn't call `init` (its own platform and winit window). It already linked Qt's backend crate through `zyme-files`' lib.
- Held keys: the key events feed `HeldKey` alongside winit's modifiers (both always wired; on Qt only the key events fire, on the winit fallback winit's `ModifiersChanged` also does and corrects a missed release). Capture handlers, so a key a child takes still counts. Either Shift's press holds; Shift, ShiftR or Caps Lock going up lets go; Caps Lock going down moves nothing; Alt holds, Alt or AltGr up lets go. Tested headless (`shift_and_alt_follow_the_windows_keys`, Z, testing backend; `i-slint-backend-testing` added to Z's dev-dependencies, pinned as Files' and Look's).
- Measurement: an ignored test in Z, `frame_times_at_4096`, in the pattern of Files' `five_thousand_pictures_scroll_on_qt` (refuses to run on Qt unless `QT_QPA_PLATFORM=offscreen`). Move, Erase and Blur, 240 moves each through Z's real `CanvasState` callbacks and `canvas_glue!`, one per 1 ms tick; then the same gestures composed with no window. Qt, offscreen, per move mean/median/p95/max: Move 47/22/83/100 ms (composing alone 16/16/21), Erase 20/13/44/108 ms (1.1/0.2/1.5), Blur 18/1.1/52/268 ms (3.8/0.0/11); Qt painted 10–11 frames/s in the Move, 17–24 in the strokes. Cause: the canvas goes to Slint as one 4096² RGB8 image, converted to a QPixmap and scaled by QPainter every frame.
- Versions: zyme-app 0.4.0 (API removed, new canvas callback), zyme-canvas 0.16.0, Z 0.19.0, Promise 0.10.0 (minor: the keys' path changed); brush designer 0.1.1, Shotgun 0.2.1, Connections 0.1.1, hello 0.3.1, Look 0.1.1, Files 0.19.1 (patch: backend and `depends`).
- `CLAUDE.md`'s portability line still says `init_qt` and "a GPU canvas stays on winit": left for the author to edit (the executor doesn't change `CLAUDE.md`).
- **Gaps, not claimed:** no app was started under Wayfire or on the dev machine's Hyprland, and the held-keys check by hand (Shift + drag resize, Alt + click in Z, both Shifts released together under `shift:both_capslock_cancel`) wasn't made: the author's desktop was live and no isolated compositor was installed. If Qt doesn't report Shift's release at all (as winit didn't), Shift sticks on Qt until focus loss. winit's frame times weren't measured (no compositor to run it in), so Qt's numbers stand against the CPU composing alone. Verified instead: every app ran 5 s on Qt offscreen under a throwaway HOME (`Backend: Qt backend (platform offscreen)`), the no-display fallback to winit, fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean.
Files: crates/zyme-app/{Cargo.toml,build.rs,src/lib.rs,src/qt.rs,ui/canvas.slint}, crates/zyme-canvas/{Cargo.toml,src/keys.rs,src/glue.rs,src/canvas.rs}, crates/zyme-z/{Cargo.toml,src/tests.rs,src/main.rs,ui/app.slint}, crates/zyme-promise/{Cargo.toml,src/main.rs,ui/app.slint}, crates/zyme-files/{Cargo.toml,src/main.rs,ui/app.slint}, every app's Cargo.toml, build/template/Cargo.toml, Cargo.lock, CONTEXT.md, core/drag-and-drop.md, decisions-log.md, components.md, apps/{z,promise,shotgun,look,connections}.md

## [114] #175 — Cutouts: zyme-matte builds a parts library, with lineage for flat PNGs (2026-11-03)
What: `.zyme-library.json` gains `derived` (file name → `{"from", "how"}`), the lineage of flat pictures. `zyme-io` 0.4.0 writes it (`record_derived`, `Derived`, `reference`); `zyme-files` 0.19.0 reads it in `tags::FolderTags` (which now also keeps unknown fields) and `lineage` walks it like a manifest's `derived_from`, so the inspector's MADE FROM strip leads from a part back to its source. `zyme-matte` 0.2.0 records an entry for every part and mask it writes and takes `--library <name>` (`~/Zyme/cutouts/<name>`, made if missing; `--out` wins). `zyme-shotgun` 0.2.0 records one per crop.
Where: PR (feature/114-cutouts-library)
Choices:
- The sidecar's `derived` type and writer live in `zyme-io`, not `zyme-files`: Files' lib links Slint's Qt backend, which a headless CLI (Matte) shouldn't carry, and both writers already depend on `zyme-io`. `zyme_files::tags::{FILE, VERSION}` now come from there, and `tags::Derived` re-exports it.
- The writer is a read-modify-rename of the whole file as a JSON object (every other field kept, a newer `zyme_library` version refused), written through `zyme_io::write_whole` (temp name per process). `FolderTags::save` now writes through `write_whole` too, instead of a fixed `.zyme-library.json.tmp`, so Files and a batch never share a temp file.
- `how` strings: `zyme-matte u2netp` for a part, `zyme-matte u2netp mask` for its mask (the model's name from `Model::name`); `zyme-shotgun crop <x>,<y> <side>px` for a crop (the hole in the picture's pixels).
- `from`: relative when the source is inside the output folder, else the canonical absolute path (`zyme_io::reference`).
- Renames and moves: as `fetched` today, nothing follows the file; Files drops a `derived` entry whose file has gone at the folder's next save, and a moved picture leaves its entry behind.
- The inspector shows `how` nowhere (the spec: "no other change"); a flat picture that's both made and fetched shows MADE FROM then FETCHED FROM. A walked step that's a flat picture with a record keeps walking.
- A record that can't be written isn't a failure: Matte says so on stderr and exits as before; Shotgun says so in the status line. The parts are on disk either way.
- `--library` takes a single folder name (not empty, `.`, `..` or anything with a separator), checked at parse time. The io.json join still happens with `--library`, as with `--out`.
- Z's Export as PNG records nothing yet: Z's piece may be unsaved (no path to point at), and [103] made Z's flatten a deliberate severing; left for its own issue.
- Versions: `zyme-io`, `zyme-files`, `zyme-matte`, `zyme-shotgun` minor. Matte has no piece file, so its components row carries the change.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean; Matte's ignored model tests pass with the cached weights. New tests: the sidecar round trip with unknown fields and an older reader (`tags`, `zyme_io::derived`), the lineage walk through a part, a piece and a scan (`lineage`), the inspector's strip (Files' window test), `--library` parsing and precedence and the records a run writes (Matte), and the crops' records (Shotgun). End to end: `zyme-matte --run <folder> --library test --mask` under a throwaway HOME filled `~/Zyme/cutouts/test` with two parts, two masks and their `derived` records. Files wasn't opened by hand (the author's desktop was live).
Files: crates/zyme-io/src/{derived,lib}.rs, crates/zyme-files/src/{tags,lineage,main}.rs, crates/zyme-matte/src/{main,run}.rs, crates/zyme-shotgun/src/{blast,main,tests}.rs, the four Cargo.toml, Cargo.lock, core/file-format.md, apps/{library,shotgun}.md, components.md, decisions-log.md

## [111] #172 — Look (zyme-look): a fullscreen image viewer opened from Files (2026-11-03)
What: a new app, `zyme-look` 0.1.0 (`zbuild new look`): one picture fullscreen, Left/Right stepping through an order, wheel zoom to the cursor, + and −, 0 fit, 1 100%, drag pan, F fullscreen, Esc out of fullscreen then closed; pictures decoded by `zyme_thumbs::picture` on threads of their own. Files 0.18.0 opens a picture there on a double-click or Enter (Space keeps the large view), handing it the listing's pictures in order through the new `zyme_files::look` (and `Entry::viewable`, the shared PNG/JPEG/WebP/`.zyme` test). `zyme-session` 0.1.11 makes Look the session's default for PNG, JPEG and WebP; `zyme-desktop` 0.3.4 installs it.
Where: PR (feature/111-look)
Choices:
- The order goes over Look's stdin (`zyme-look --fullscreen --order PICTURE`, each path's bytes ended by a NUL), encoded and decoded in `zyme_files::look` so the format lives once. Not arguments (Windows' 32K command line, folders of thousands) and not a sort key (Files' order is also its filter, hidden files and tag views). Files writes it on a thread that then waits on Look, so no zombie. Where Look can't be started, the double-click falls back to the large view.
- Opened alone (`zyme-look PICTURE`, as xdg-open runs it) Look lists the folder through `zyme_files::listing` (by name, dot files out unless opened), windowed. Look depends on the `zyme-files` lib with `default-features = false` as the shell does; that links Qt's backend crate as it does for the shell (winit is still what runs, `zyme_app::init`).
- With no picture (the start menu entry) it asks in Files' picker; cancel closes it.
- Default handler: `/etc/xdg/zyme-mimeapps.list` in `zyme-session` (a conf-file), the freedesktop desktop-specific list xdg-open and GLib read when `XDG_CURRENT_DESKTOP=Zyme`; Look's `.desktop` adds `MimeType=image/png;image/jpeg;image/webp;` and `Exec=zyme-look %f`. A person's own mimeapps.list wins. `.zyme` has no MIME type: only Files opens it in Look.
- Background: `Theme.ground`, as Files' large view. Filename overlay: a solid strip under the picture (name, `3 / 41`, zoom %, key hints), not over it (`core/app-feel.md` §3.6: captions outside the art), always shown.
- Preloading: the picture, the next, then the one before, each on its own thread; only those three are kept (memory for three pictures whatever the folder).
- Camera: its own small `camera.rs` with `zyme-canvas`'s wheel rate (0.0018), step cap (120), zoom about the cursor's screen point and 96px soft clamp; the fit fills the window (not 0.9) and never passes 100%, which is one picture pixel per device pixel. Range 0.1× (lower if that's the fit) to 8×; +/− step 1.25 about the middle; a resize refits a fitted picture and keeps a zoomed one's zoom. Plain wheel zooms (nothing to scroll). Past 100% pixels render as squares (`image-rendering: pixelated`).
- Versions: Files minor (0.17.2 → 0.18.0, new behaviour and a lib module); `zyme-session` patch (a new config file); `zyme-desktop` patch.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean; new tests in `zyme-look` (order, command line, stepping with read-ahead and an unreadable picture, fit/wheel/1/+/−/0/drag/resize, F and Esc) and `zyme_files::look`, and Files' large-view test now checks a double-click and Enter hand Look the listing's order, sorted both ways. `cargo deb` built `zyme-look_0.1.0` and `zyme-session_0.1.11` in the trixie container (the `.desktop`, `/etc/xdg/zyme-mimeapps.list`). Files' debug build ran 6 s under a throwaway HOME (Qt offscreen) without errors; Look was run without a display (arguments and stdin read, a clean winit error). Neither window was shown or driven by hand (the author's desktop was live), so the look isn't checked by eye.
Files: crates/zyme-look/*, crates/zyme-files/src/{look,listing,lib,main}.rs, crates/zyme-files/Cargo.toml, crates/zyme-session/{zyme-mimeapps.list,Cargo.toml}, build/meta/zyme-desktop/DEBIAN/control, Cargo.lock, apps/look.md, components.md

## [110] #171 — Files: the size slider reaches one full-width column (2026-11-03)
What: Files 0.17.2: the SIZE slider goes on past 512 (now 64–640): its last stretch grows the grid's pictures smoothly from 512px to one column, each picture as wide as its pane's grid less the usual margins, refitting as the window (or split) resizes. At that stretch the pictures on screen are decoded from the full picture at the size they're shown (new `zyme_thumbs::Size::Fit(w, h)`, never scaled up, not cached; `Thumbnailer::request_each` asks per item), their off-screen neighbours at the cache's 512. Rows still exist only for what's on screen and a screen either side, and now shrink back when the screen holds far fewer items than the rows cover (the slider grew the pictures).
Where: PR (fix/110-one-column)
Choices:
- Rows keep one fixed height (letterboxed), not each picture's aspect: the grid's scrolling, box selection, keyboard paging and on-screen rows all rest on one pitch per line, and every other size already fits a picture inside its cell (`image-fit: contain`). A row is never taller than the pane shows (the picture's box is capped at the pane's height less the name and margins), so at one column each picture is whole on screen; a landscape picture spans the width, a portrait one stands within the height. The cap applies at every size, continuously, so it only differs from before when a picture would have been taller than the pane.
- The stretch is slider values 513–640 (`SIZES`, `LARGEST` in main.rs; literal in app.slint as before), linear from 512px to the pane's fit width. The persisted `size` is the slider value, so old settings keep their meaning. In a pane narrower than 512px the stretch shrinks pictures to the pane's width, still ending at one column.
- Only the window knows the pane's width, so each pane reports its picture box (`fitted`, like `on-screen`, held over when the panes are busy); Rust asks for `Fit` only past 512 (the hidpi behaviour at ≤512 is unchanged), rounded up to 256 device-pixel steps so a window being resized doesn't re-decode at every pixel; a larger decode is kept when the window shrinks.
- Fitted decodes aren't cached on disk: the freedesktop spec stops at 512 and these follow the window's size. Memory: only on-screen items are fitted, the rows (and their thumbnails) span three screens, and the rows shrink back once there are more than eight times what's on screen.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`), `cargo test --workspace --locked` clean; a new window test puts the slider at its end in a 560px and an 1800px wide window and checks one full-width column, rows on screen only and a fitted decode. The debug build ran 6 s under a throwaway HOME (Qt offscreen) at size 640 without errors. Not looked at by eye (the author's desktop was live).
Files: crates/zyme-files/src/main.rs, crates/zyme-files/ui/app.slint, crates/zyme-thumbs/src/lib.rs, crates/zyme-files/Cargo.toml, components.md

## [109] #170 — Files: remove the bottom-right action buttons (2026-11-03)
What: Files 0.17.1: the bottom bar's action buttons are gone (new folder, rename, copy, cut, paste, trash; in the trash put back, delete forever, empty trash). The bottom right shows only the size slider; the status/error line, the confirmation questions (Delete forever, Empty trash, Replace, the hidden-folder Pull) and the pickers' buttons stay. Every removed action was already in the right-click menu (on an item or on empty space), with its key hint where it has a key.
Where: PR (fix/109-remove-bottom-buttons)
Choices:
- No new items or keys were needed: the folder menus already had New folder (Ctrl+Shift+N), Rename (F2), Copy, Cut, Paste (Ctrl+C/X/V) and Move to trash (Delete); the trash menu Put back, Delete forever (Delete) and Empty trash. Put back and Empty trash keep no key: they're occasional (menu-only under the coming [119] tiers).
- Files has no Keys sheet of its own; the menu's shortcut hints are where its keys are named, unchanged. The removed buttons had no hovers.
- No tests clicked the buttons (the window tests call the callbacks), so none moved.
- Patch bump (0.17.0 → 0.17.1): a removal with no new behaviour.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean; the debug build ran 6 s under a throwaway HOME (Qt offscreen) without errors. Not looked at by eye (the author's desktop was live).
Files: crates/zyme-files/ui/app.slint, crates/zyme-files/Cargo.toml, components.md

## [108] #169 — Files: Places collapse, and folders can be added, removed and reordered (2026-11-03)
What: Files 0.17.0: the places are the person's. A new `places` module (`Places`: defaults worked out at start, the person's list once changed; `add`, `remove`, `reorder`, `restore`, `shown`) behind `Panes`, spread to every pane's sidebar. **Add to Places** in a folder's menu (one folder selected, or none for the open folder) and on a step of the path's right-click menu, or folders dragged onto the PLACES heading (`Drops.drop-places`, kind `"places"`); **Remove from Places** on a place's right-click menu; **Restore default places** there and on the heading's; a place dragged along the list moves (Z's layer-list drag: 8px, ink rule, Esc cancels). Every sidebar heading (PLACES, ELSEWHERE, TAGS) folds its section (`SectionHead`). Kept in `files.json` as `places`, `places_folded`, `elsewhere_folded`, `tags_folded`; unknown fields there are now kept (`Settings.other`, flattened).
Where: PR (feature/108-editable-places)
Choices:
- FOLDERS and Places: Files has no FOLDERS section (that was the retired library's; Files' sidebar is PLACES, ELSEWHERE, TAGS), so nothing to merge. Places is the one editable list; ELSEWHERE stays a read-only view of `io.json`, as [46] built it.
- New places go at the end of the list, before the trash when the trash ends it (so the trash stays last, as by default); one already there isn't added twice ("<name> is in Places already" in the bottom bar; "added <name> to Places" otherwise, since the section may be folded).
- Stored only once changed: `places` is absent until the first add/remove/move, and Restore removes the key, so a later change to the defaults (e.g. [118]'s home layout) reaches anyone who never edited or who restored. Defaults are unchanged (`Zyme` = `zyme_io::home()`, never `~/Zyme/Default`).
- Stored as `Remembered` (the panes' own format): `{"folder": "/path"}` or `"trash"`. A kept folder takes its default's name when it is one (`Desktop`, `Computer`), else its own name. Repeats in a hand-edited list count once.
- A kept place whose folder is gone still shows, muted, with `gone` in mono at its right, and takes no drops; clicking it says why it can't be opened, as any unreadable folder does. Chosen over skipping so an unmounted disk doesn't lose its place.
- The trash is a place like any other: removable, movable, restored by Restore. Where the trash isn't offered (macOS, the pickers) a kept `"trash"` is skipped, staying in the list.
- Folding applies to all three headings, since the spec's "like the other sidebar sections" assumed the others folded (they didn't). The heading is the inspector's METADATA heading (label + ▾/▸).
- The heading drop answers `copy`, never `move`, so no drag source (another file manager) takes it as leave to delete; files among the dropped paths and bundles are ignored.
- Places are reordered with the pointer, not Slint's `DragArea`: a place is also a drop target for files, and a DragArea drag would carry its path and move the folder into another place. A press on a place now goes there on release (as a selected row already did), so a drag doesn't navigate first.
- The pickers read the kept places (so they match the browser) but offer no menus or dragging, and never write.
- "Add to Places" sits under Rename in both folder menus; enabled only when there's a folder that isn't a place yet. The path's menu is offered only where the path is folders (not the trash or a tag view).
- `files.json` keeps fields it doesn't know (the spec asked for it; it didn't before), through a flattened `serde_json::Map` carried from the last load.
- Minor bump (0.16.0 → 0.17.0): new sidebar behaviour and `files.json` keys.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean. New tests: `places::tests` (add before the trash, once; remove; reorder; restore; a kept list where the trash isn't offered, repeats) and, in the window, `places_fold_and_are_added_moved_removed_and_restored_surviving_a_restart` (fold by click and remembered, a folder dragged onto the heading, the drop adding folders only, menu and path adds, a drag up the list, Esc cancelling one, a click still going, remove, `files.json` contents with an unknown field kept, a gone folder marked, the next launch and a split pane and a picker showing the kept list, the picker unable to change it, restore removing the key) and `every_sidebar_heading_folds_its_section_and_it_is_remembered`. The debug build ran 6 s under a throwaway HOME (Qt offscreen) with a kept list holding a missing folder and an unknown field, without errors; the window wasn't driven by hand or screenshotted (the author's desktop was live), so the look wasn't checked by eye.
Files: crates/zyme-files/src/{places,main}.rs, crates/zyme-files/ui/app.slint, crates/zyme-files/Cargo.toml, Cargo.lock, components.md.

## [107] #168 — Files: the inspector shows a picture's embedded metadata (2026-11-03)
What: Files 0.16.0: a new `zyme_files::metadata` reads what a PNG or JPEG carries (PNG `tEXt`/`zTXt`/`iTXt` and `eXIf` through the `png` crate; a JPEG's EXIF, XMP and comment by walking its segments up to the scan) and parses ComfyUI's `prompt` graph (prompts, negative prompts by the sampler's `negative` link, seed, steps, CFG, sampler, scheduler, denoise, checkpoint/UNet, LoRA with its model strength, VAE) and A1111's `parameters` (prompt, negative prompt, each `Key: value` of the settings line, quoted values whole). The inspector gains METADATA under the lineage, scrolling with it, for one selected picture: a COMFYUI or A1111 group of labelled fields, then RAW, each field with **copy**. Read on a thread of its own per selected picture (`Inspector::want_metadata` → `metadata_done` through a channel the UI loop drains); the heading folds it, kept in `files.json` as `metadata_folded`.
Where: PR (feature/107-inspector-metadata)
Choices:
- Shown everywhere one picture is selected (any folder, outside home, tag views, the trash), not only in your own folders: it's only read. Not while picking or saving (no inspector there).
- Crates: `png` 0.18 (already in the workspace through `zyme-thumbs` and `image`) for PNG text; no EXIF crate: a small TIFF IFD reader in `metadata.rs` covers the fields shown, so nothing new for cargo-deny.
- EXIF fields shown: ImageDescription, Make, Model, Software, Artist, Copyright, DateTimeOriginal and UserComment (the text a person or program writes, not the camera's numbers). UserComment's UNICODE is decoded as UTF-16 in whichever byte order its zero bytes point to (A1111/piexif write big-endian), else the block's own; an A1111 UserComment parses as `parameters` does.
- Raw lists everything found, the parsed sources included, so ComfyUI's `workflow` and `prompt` JSON can be copied whole. Only the head is read: PNG text after the pixel data (rare; ComfyUI and A1111 write before it) isn't seen.
- Long values are cut to 400 characters with "…" on screen; copy takes the whole value. Copy goes through Slint (a hidden `TextInput`'s `select-all` + `copy`, the only clipboard route Slint has; Files' own `clipboard.rs` is the cross-process file clipboard, not text), so it's the system clipboard on Qt and winit; the button says "copied" until the fields change.
- ComfyUI: prompt nodes are those whose `class_type` contains `TextEncode` (`text`, `text_g`, `text_l`, `clip_l`, `t5xxl`), a linked text followed one node back (`text`/`string`/`value`/`prompt`); a node only taken as `negative` is the negative prompt; sampler keys (`seed`/`noise_seed`, `steps`, `cfg`, `sampler_name`, `scheduler`, `denoise`) are read from any node, literal values only; repeats are dropped; fields are ordered prompt, negative, sampler settings, models. A `workflow` alone (no `prompt`) stays raw.
- Re-read on a disk change in the folder, but the panel is only rebuilt when what it carries changed, so a folder ComfyUI keeps writing into doesn't make it jump. One short thread per selection change (as the copy jobs do).
- Minor bump (0.15.0 → 0.16.0): a new inspector section and a new `files.json` key.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`), `cargo test --workspace --locked` and `cargo deny check` clean. New tests: `metadata::tests` (ComfyUI PNG, A1111 PNG as iTXt, a plain PNG carrying nothing, other text raw incl. zTXt, a hand-built JPEG with big-endian EXIF + UNICODE UserComment, XMP and comment; non-recipe text not parsed) and `the_inspector_shows_a_pictures_embedded_metadata_anywhere` (fixtures generated in the test: fields in the window, a long workflow cut short and copied whole, copy → paste into the filter, a plain PNG shows nothing, folded and remembered, A1111 outside home). The debug build ran 6 s under a throwaway HOME (Qt offscreen) opened on a ComfyUI-tagged PNG without errors; the window wasn't driven by hand or screenshotted (the author's desktop was live), so the section wasn't checked by eye.
Files: crates/zyme-files/src/{metadata,inspector,main,lib}.rs, crates/zyme-files/ui/app.slint, crates/zyme-files/Cargo.toml, Cargo.lock, components.md.

## [106] #167 — Files: Pull into any writable folder, warning in hidden ones (2026-11-03)
What: Files 0.15.0: Pull is offered in the inspector in any folder (still never the trash, a tag view or the pickers); `Pull::can_pull` no longer needs a folder under home and `own_folder` gates only tags, lineage and roles. At the button, a folder that can't be written says "can't pull into <folder>: permission denied" in the bottom bar, and a hidden folder (any path component starting with `.`) asks first: "<folder> is a hidden folder, where settings are kept. Pull pictures into it anyway?" with cancel / pull anyway.
Where: PR (fix/106-pull-anywhere)
Choices:
- The "popup" is the bottom bar's question, the pattern Files already uses before something it shouldn't do lightly (Delete forever, Empty trash, Replace): a new `Ask::Pull(count)`, answered by `Panes::confirmed` (which has the pull) and otherwise passed to the pane as before. Enter and Escape answer it as they do the others.
- "Pull anyway" isn't remembered: asked every time, as the trash's questions are. Leaving the folder drops the question, as for the others.
- Writability is found out by making and removing a hidden probe file (`.zyme-pull-<pid>`) in the folder, not by reading mode bits: it asks the system itself (owner, group, ACLs, read-only disks) and works the same on macOS and Windows. Checked before the hidden folder's question, so an unwritable hidden folder only says permission denied.
- "Hidden" counts any component of the absolute path, not only those under home (`/tmp/.x` asks too), per the spec.
- Minor bump (0.14.1 → 0.15.0): it changes where Pull is offered.
- Verified: fmt, Clippy (`--workspace --all-targets --locked -D warnings`) and `cargo test --workspace --locked` clean. The `pull-where` test is now `pull_goes_into_any_writable_folder_asking_first_in_hidden_ones_and_never_in_the_pickers`: pulls outside home with no question, asks in `home/.hidden/deep` (cancel pulls nothing, pull anyway pulls), a read-only folder says permission denied (skipped when run as root), the tag view and picker cases unchanged. The window wasn't driven by hand (the author's desktop was live).
Files: crates/zyme-files/src/{pulling,main}.rs, crates/zyme-files/Cargo.toml, Cargo.lock, components.md, apps/library.md.

## [105] #166 — Z: hide and reorder the toolbar's tools in settings (2026-11-03)
What: Z 0.18.0: the settings panel gains a TOOLBAR list (every tool, its key and name, an eye to show or hide it on the bar, a drag to reorder, Reset). The bar follows at once; a hidden tool's key still works. The arrangement is kept in `<config>/zyme/z.json` under `toolbar` by stable names (`toolbar::Toolbar`, `tools::id`/`from_id`), read at start. Z's settings file code moved out of `size` into `settings` (`beside`, `read`, `store`, the atomic write), shared by `size` and `toolbar`.
Where: PR (feature/105-toolbar-settings)
Choices:
- Format: `"toolbar": {"order": ["move", "blur", ...], "hidden": ["noise"]}` beside `new` in `z.json`. Names are a new lower-case `tools::id`, separate from the name on screen, so a renamed tool keeps its place. Unknown names and repeats are skipped; tools not named are appended in the default order, shown. Reset removes the `toolbar` key rather than writing the default, so a later default order applies to anyone who reset.
- The list's look: the layer rows' eye (open shown, faint ring hidden) and drag (8 px threshold, ink rule in the gap, half opacity while carried, Esc cancels through the dispatcher's `CancelDrag`, now for either list), 26 px rows in the mono face, a muted line saying the key still works, and a plain `ZButton` Reset (no confirmation).
- The bar's buttons carry their tool's index in `tools::ALL` (`ToolButton.index`) and `tool-chosen` takes that, so dispatch by index is independent of the arrangement.
- The settings list is remade only when the arrangement changes (`show_toolbar`), not on every `show`, so a drag along it isn't cut short.
- Hiding every tool is allowed (the keys still work); the tool in hand stays in hand when hidden. A failed write leaves the bar as set for the session and says so on the status line.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` clean; new tests `the_arrangement_is_kept_by_name_and_survives_a_restart` (toolbar) and `the_tool_bar_is_arranged_in_the_settings_and_kept` (Studio, including B still picking up a hidden Blur). The release build ran 6 s under a throwaway HOME with a stored `toolbar` (with an unknown name) without errors; the window was not driven by hand or screenshotted (the author's desktop was live and no headless compositor is installed), so the list and its drag weren't checked by eye.
Files: crates/zyme-z/src/{settings,toolbar,tools,size,main,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-z/Cargo.toml, Cargo.lock, apps/z.md, components.md.

## [103] #164 — Z: Merge down, Merge selected and Flatten image (2026-11-03)
What: `zyme-canvas` 0.15.0: `Piece::merge(Merge)` with `Merge::{Down, Selected, Visible, Flatten}` (`Canvas::merge`, `CanvasKey::Merge`, `keys::merge` / `merge_sheet`: Mod + E, Mod + Shift + E). Merge down composites the current layer onto the one below (its mask applied) through its blend, opacity and mask, keeping the lower layer's props; Merge selected/visible composite onto nothing at the topmost one's place; Flatten is `zyme_format::flatten` into one canvas-sized layer. All use `zyme_format::composite_area`/`flatten` (no second compositor). Each is one undo step: `Step::Many` of `Picked`, the `Removed` layers and the merged layer's `Layer` change, or `Picked` + `Whole` + `Picked` for Flatten. Z 0.17.0: a right-click `ZMenu` on the layer rows (Merge down / Merge selected, Merge visible, Flatten image), the keys through the dispatcher and Keys sheet, status lines.
Where: PR (feature/103-merge-flatten)
Choices:
- Merge visible built (Mod + Shift + E, Photoshop's): visible layers merge at the topmost visible one's place with its name; hidden ones stay.
- Export as PNG moved from Mod + E to Mod + Shift + W (Photoshop's Export As without Alt) so Mod + E is Merge down; its button's hover says so.
- Lineage: Merge down keeps the lower layer's `derived_from` (the result is that layer); Merge selected, Merge visible and Flatten leave none (§8's Flatten answered for Z as a severing; `decisions-log.md`).
- Merge down follows Photoshop: the result keeps the lower layer's name, blend, opacity and visibility, so its blend/opacity then apply to both. Merge selected/visible: normal, 100%, shown, the topmost one's name.
- A merged layer covers the union of the merged layers' bounds (overhang kept, hidden ones' areas included as transparent); Flatten crops to the canvas and keeps transparency (no white fill: the paper isn't a layer), named `Flattened` (`piece::FLATTENED`; Z has no Background layer).
- Mod + E with several selected merges them (Photoshop's); the menu's first item reads "Merge selected" then. Flatten has no key.
- Mirror and kept poses: the merged layer is unlinked (`Links::unlink`) and its kept warp/pose dropped; removed layers break their links as a delete does. Undo doesn't relink twins (as delete).
- A right-click on a row that isn't selected chooses it first, then opens the menu.
- `Step::Whole`'s reset (now `forget_stack`) also clears a grown layer and the targeted mask.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` clean; new tests `merge_down_blends_the_layer_into_the_one_below`, `merge_selected_and_visible_make_one_layer`, `flatten_image_leaves_one_layer_the_canvas_size`, `a_merge_ends_twins_and_kept_poses`, `mod_e_merges_and_with_shift_merges_the_visible` (zyme-canvas), `mod_e_merges`, `mod_shift_w_exports`, `merges_through_z` (zyme-z). The release build ran 6 s under a throwaway HOME without errors; the window was not driven by hand (the author's desktop was live), so the right-click menu wasn't checked by eye.
Files: crates/zyme-canvas/src/{piece,canvas,keys,mirror,lib}.rs, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, apps/z.md, components.md, CONTEXT.md, decisions-log.md.

## [102] #163 — Z: select several layers and act on them together (2026-11-03)
What: `zyme-canvas` 0.14.0: `Piece` keeps a selection of layers beside the current one (`pick` for Mod + click, `pick_range` for Shift + click, `choose` for a plain click, `selected`, `is_selected`), following the stack through every insert, delete and reorder. Move, its handles, turn and distort act on the group about its joint bounds (`group_rect`): `Posing` now maps a list of layers, each through the homography taking the bounds' start corners to the corners under the hand, with each layer's pose kept; `Piece::flip` flips a group in place and across the bounds' middle. `toggle_visible`, `adjust_opacity` + `settle_props`, `set_blend`, `duplicate_layers`, `delete_layers`, `move_layers` and `arrange` act on all selected layers. Each is one undo step (`Step::Removed`, `Step::Order`, and `Step::Picked` so undoing a duplicate or a delete brings the selection back). Copy (Mod + J) with nothing selected duplicates. zyme-app 0.3.7: `ZSlider` gains `released`. Z 0.16.0: Mod/Shift + click on the rows, selected rows washed, an eye per row, Duplicate and Delete beside Add mask, an Opacity slider under the blend modes, a selected row's drag moves the block, status lines for groups.
Where: PR (feature/102-multi-layer)
Choices:
- Selected rows are washed (`Theme.wash`); the current one keeps its ink outline. While a selected row is dragged, every selected row fades.
- Mod + click on a layer makes it current (the one clicked last); Mod + click on the current one takes it out and the topmost left becomes current; the last selected layer can't be taken out. Shift + click selects the range from the current layer and leaves it current, so it anchors the next range (no separate anchor kept).
- The opacity slider shows the current layer's opacity whatever the others'; moving it sets every selected layer to that value. Live while dragged, one undo step on release. Z had no opacity slider, eye, layer Duplicate or layer Delete before, so all four were added for the Spec's hide/delete/duplicate/opacity.
- Select all layers (Mod + Alt + A) not bound: the dispatcher still declines Alt key combinations (`core/app-feel.md` §3.4), and taking one means every scope checking Alt. Left for Select ▸ All Layers in the menu bar ([119]).
- Group transforms keep each layer's pose (its own source and corners), so they don't end kept poses; a group's flip flips each pose. Warps a group transform takes over end, as for one layer.
- A group's handles resize through the transform's map (`Grab::Scale`), not `scale::resample`; a single layer's handles are unchanged.
- With Mirror on, a selected twin of another selected layer isn't a source: it follows by mirroring, so twins stay mirrored. Joint bounds are the sources' only.
- Duplicate: copies above each layer, named `<layer> copy`, the copies selected after, the current layer's copy current. Delete: the layer under the lowest deleted becomes current; deleting every layer is allowed (undo brings them back). No Delete key (the button only).
- Arrange with several: each moves as far as the others and the stack's ends allow (Photoshop's), Top/Bottom move the block; a drag moves the block so the dragged row lands where dropped, as far as the stack allows.
- A group's Move doesn't hold the layers below flat (whole flatten per frame).
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` clean; new tests `layers_are_picked_by_mod_and_shift_click`, `a_group_moves_flips_and_transforms_together`, `layer_commands_act_on_the_selection`, `selected_layers_arrange_together`, `a_group_keeps_its_twins_mirrored` (zyme-canvas), `several_layers_act_together_through_z` (zyme-z). The release build ran 6 s under a throwaway HOME without errors; the window was not driven by hand (the author's desktop was live), so the rows, eyes, buttons and slider weren't checked by eye.
Files: crates/zyme-canvas/src/{piece,canvas,history,transform,keys}.rs, crates/zyme-app/ui/controls.slint, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, apps/z.md, components.md.

## [101] #162 — Z: drag layers up and down the stack, with Mod+[ and Mod+] (2026-11-03)
What: `zyme-canvas` 0.13.0 adds `Piece::move_layer(from, to)` and `Piece::arrange(Arrange)` (Up, Down, Top, Bottom), one undo step each (`Step::Moved`, which keeps only the two indexes and the old current layer), with `Canvas::move_layer`, `Canvas::arrange`, `CanvasKey::Arrange` and `keys::arrange` / `arrange_sheet` (Mod + ], Mod + [, with Shift to the top and bottom). Everything kept by layer index follows the move: the current layer, the targeted mask, the overhang and warp/pose caches, a grown layer, and Mirror's twin links ([89]). Z 0.15.0: a layer row dragged up or down the list lands where an ink rule shows, Esc cancels (`Action::CancelDrag`, panel scope); the four keys go through the dispatcher, the Keys sheet and the rows' hover; the status line says where the layer went, or why it couldn't move.
Where: PR (feature/101-layer-reorder)
Choices:
- Drag threshold 8 px, as Files' rows (Slint's own). A row moves one place per pitch (the 36 px row plus the panel's 10 px spacing), rounded.
- No auto-scroll: Z's right panel doesn't scroll, so there's no long list to scroll yet.
- The drop line is a `Theme.rule` (3 px) ink bar centred in the gap above the target row when moving up, below it when moving down; the dragged row fades to half while it's carried; the hover hint is hidden during a drag.
- A dragged layer that wasn't current becomes the current layer (as in Photoshop); undo restores the layer current before. The keys move only the current layer.
- Twins keep their link through a reorder, and the reorder isn't mirrored onto them (stack order isn't a gesture on the layer).
- Status line counts positions from the top, as the rows are ("Moved noisy to 2 of 3.").
- Mod + Shift + [ is matched as `[` with Shift or as `{`, as the brush's size keys are.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` clean; new tests `arrange_moves_the_current_layer_one_step_each`, `a_dragged_layer_lands_where_it_is_dropped`, `twins_stay_linked_when_reordered` (zyme-canvas), `mod_brackets_arrange_the_layer_and_esc_cancels_a_drag` and `layers_reorder_by_key_and_by_drag` (zyme-z). The release build started under a throwaway HOME and ran without errors; the window was not driven by hand (the author's desktop was live), so the drag, its line and Esc weren't checked by eye.
Files: crates/zyme-canvas/src/{piece,history,mirror,canvas,keys,lib}.rs, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, apps/z.md, components.md.

## [113] #174 — A text editor: a package now, or our own (2026-11-03)
What: rumination. Package now, mousepad (GTK3, already on the ISO); our own editor only if it earns a place.
Where: spawned #184 ([124]).
Choices: none.
Files: none.

## [112] #173 — A reference board app (2026-11-03)
What: rumination. Its own app, Viz (`zyme-viz`); first version is the core canvas; boards are `.zyme` pieces with an optional layer transform so pictures keep full resolution. The fullscreen viewer ([111], #172) is named Look (`zyme-look`).
Where: spawned #183 ([123]).
Choices: the optional layer transform (scale, rotation, flips) in the manifest, and Z baking it on open, were decided in triage to make the issue buildable.
Files: none.

## [104] #165 — Z: HSV per layer (2026-11-03)
What: rumination. A live per-layer property in Photoshop's HSL model, Layer ▸ Hue/Saturation… (Mod+U), applied by `zyme-format`'s flatten for every reader. Adjustment layers ([73]–[75]) stay parked.
Where: spawned #182 ([122]).
Choices: none.
Files: none.

## [99] #160 — UI rule: a control's visibility follows how often it's needed (2026-11-03)
What: rumination. Four tiers (always, contextual, menus, keys only); new features start in menus. Z gets a File/Edit/Image/Layer/Select menu bar, a Photoshop-style options bar, and layers alone on the right; masks are worked through thumbnails and Layer ▸ Mask.
Where: spawned #179 ([119]), #180 ([120]), #181 ([121]).
Choices: none.
Files: none.

## [98] #159 — Home folder (2026-11-03)
What: rumination. The user is `user`; `~/Zyme` is every app's default input (no `Default`, no migration); outputs at `~/Zyme/<App name>`; input walks skip other apps' output folders.
Where: spawned #178 ([118]).
Choices: none.
Files: none.

## [97] #158 — Drag and drop in every app (2026-11-03)
What: rumination. Every app moves to Slint's Qt backend (`zyme_app::init` picks Qt, winit as fallback), since Z's and Promise's canvases are CPU-drawn; GPU work runs off-screen. Held keys tested on Qt first; Z's frame times measured, shipped regardless. Re-check winit's drag-and-drop API at each Slint bump. Z's canvas drop renumbered [116] (#161) to follow.
Where: spawned #176 ([115]), #177 ([117]).
Choices: none.
Files: none.

## [80] #127 — Cutouts (2026-11-03)
What: rumination, partly settled. Parts are PNGs with lineage in the folder's `.zyme-library.json`; libraries at `~/Zyme/cutouts/<name>`; first step is the batch cutter. The standalone app stays open, moved back to `proposed`.
Where: spawned #175 ([114]).
Choices: none.
Files: none.

## [96] #156 — Z: Photoshop-style selection and mask panel and keys (2026-10-29)
What: an experiment on Photoshop's muscle memory. `core/app-feel.md` §3.4 now allows Alt (decisions-log 2026-10-29). `zyme-canvas` 0.12.0 tracks Alt from winit beside Shift (`HeldKey`, `follow_winit_modifiers`), gives selections a sticky mode (`Canvas::combine`; Alt subtracts and Shift + Alt intersects as Mod did), Reselect (Mod + Shift + D), `load_selection` (a layer's alpha or its mask), `MaskOp::AddHidden` and a mask-alone view (`Piece::view_mask`). Z 0.14.0 adds the mode switch to every selection tool and Photoshop's thumbnail clicks (Mod loads, Alt views, Shift disables). It moves Add mask under the layers (Alt hides) and shows the SELECTION and MASK panels only when there's something to act on. Mod + I inverts a targeted mask, and `\\` views it.
Where: PR (feature/96-photoshop-masking)
Choices:
- The dispatcher still declines Alt key combinations. Alt is used only on the pointer, where macOS types nothing.
- Under Add or Sub, a click doesn't deselect, as in Photoshop. Quick shows only Add and Sub.
- The selection's Mask makes a mask, or replaces the one there is with the selection. The per-tool Feather keeps its name, and the selection's amount is "By".
- Viewing a mask redraws the whole canvas on any change while it's on, as a grey fill.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean. There are new tests for Alt and the mode, Reselect, loading as a selection, the mask view, Mod + I and `\\`. A release build was screenshotted under a throwaway HOME (the mode row overflowed, so Subtract became Sub). Driving it by hand stopped once the author's live desktop was in use.
Files: crates/zyme-canvas/src/{canvas,keys,mask,piece,glue}.rs, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-promise/src/main.rs, core/app-feel.md, decisions-log.md, apps/z.md, Cargo.toml ×2, Cargo.lock

## [84] #131 — Z: magnetic lasso (2026-10-28)
What: `zyme-canvas` 0.11.0 adds `magnetic.rs`, Lasso's third `Trace`. It is a live wire over the current layer's edges between anchors that drop as the pointer moves, with the pointer snapped to the strongest edge within the width. A click anchors, Backspace takes the last anchor off (`CanvasKey::Unanchor`, `keys::anchors`), a click on the start or Enter closes, and Esc cancels. The result is an ordinary [81] selection with the usual modifiers. Z 0.13.0 adds Magnetic to the mode switch, plus Width (1–40 screen px, 10 by default) and Contrast (1–100 %, 10 by default), a hint and Keys sheet rows.
Where: PR #155
Choices:
- Edges: a 2 × 2 gradient on the pixels' corners, taking the strongest channel, of the layer as the region tools read it, once at the first click. A hard step's edge is then one line between pixels, so the selection lands on whole pixels. A centred Sobel was tried first and left the path half a pixel off.
- Cost: entering a pixel costs `8 + 96·(1 − e)` (×√2 diagonally), with e the edge strength and 0 below the contrast. That makes a hard edge 13 times cheaper than open ground.
- Auto-anchors every 40 screen px (at most 128 canvas px), placed toward the pointer and snapped within half a spacing. A jump drops them along the way. After a Backspace a slack stops them dropping straight back.
- Windowing: one Dijkstra per anchor over a square of the spacing plus the width (width at most 64 canvas px). Each move walks back along it. Windows stay under about 390 px a side.
- Contrast is a percentage (Photoshop's), not 0–255. Backspace and Delete are both taken while a magnetic trace is open, so neither clears pixels mid-trace. Backspace on the start alone does nothing. Enter runs the last stretch along the edges back to the start when it's within reach, and otherwise closes straight. With no layer it can't start.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean.
  - A rough trace up to 6 px off a hard-edged square closes onto it with 2 wrong pixels.
  - A wobbly trace round a disc through the canvas closes onto it: over 99.9 % selected, none stray. The same test covers Backspace, Enter, Esc, Mod subtracting and no layer.
  - Timing at 1600 × 2000 (release): first click ~45 ms, an anchor ~5 ms, a move ~0.01 ms.
  - Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{magnetic,outline,canvas,keys,region,lib}.rs, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×2, Cargo.lock, apps/z.md, components.md

## [90] #137 — Z: rotate, flip and distort on Move (2026-10-28)
What: `zyme-canvas` 0.10.0 adds `transform.rs`: with Move, a drag just outside a corner turns the layer about its centre (Shift snaps the top edge to 15°), Mod + drag on a corner moves it alone (a projective distort; Mod + Shift skews along an edge), and `Piece::flip`/`Canvas::flip` flip pixels and mask exactly. Previewed at display scale, mapped once at full resolution at the release, each one undo step, mirrored onto twins. `Canvas::transforms` is off by default (Promise unchanged). Z 0.12.0 turns it on: H / Shift + H and Flip H / Flip V along the top, Keys sheet rows, a hint under Move's settings; `@zyme/canvas.slint` draws a turn cursor and a crosshair for Mod on a corner.
Where: PR #154
Choices:
- Baked into pixels at the release (as resize; `.zyme` has no layer transform). Blur doesn't compound because a `Pose` (the pixels before the first turn/distort, plus where their corners are now) is kept beside the layer in memory, in the same slot as warp's kept lattice (`Kept::{Bend, Pose}`), and each turn/distort maps from it again. A flip mirrors it; anything else that changes pixels (brush, resize, warp, mask command, undo) drops it; a turn/distort drops a kept lattice.
- Resampling: Heckbert's square-to-quad homography, inverted in f64, sampled bilinear and premultiplied (warp's `sample`), from the source averaged down by the whole factor under the map's overall shrink (`warp::shrink`). A distort that would fold the quad (non-convex) stops at the last good one.
- Hit zone: 40 screen px past a corner, outside the layer, and not on a resize handle (`TURN_REACH`). A kept pose shows its quad as nodes and an outline. Turn and distort act on the quad's corners, and resize acts on the bounds.
- Mod + press on a corner distorts instead of panning. Mod elsewhere still pans and Space always does: a narrow exception to app-feel §3.1's Ctrl + drag pan.
- Keys H (flip horizontal) and Shift + H (vertical). Photoshop has no default, and Z's hand is Space. The buttons sit beside Mirror. The turn cursor is drawn (Slint has none), and Mod over a corner shows a crosshair.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean. Tests cover the homography's corners, a quarter turn equal to `rotate90`, Shift's snap, each corner distorted alone, skew, the fold refused, windowed/preview renders, the kept pose (two 45° turns = one 90°), Esc, flips exact both ways with the mask, undo/redo byte for byte, the lattice/pose rules, transforms off (Promise), Mirror twins, and Z's keys plus a save reopened. Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{transform,canvas,piece,glue,warp,lib}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×2, Cargo.lock, apps/z.md, components.md

## [89] #136 — Z: Mirror, linked twins across the canvas axis (2026-10-28)
What: `zyme-canvas` 0.9.0 adds `mirror.rs` (`Axis`, `Flip`, session-only links kept in `Piece`) and `Piece::mirror_duplicate`; with Mirror on, the end of every gesture on a linked layer flips its result (pixels, mask, place) onto its twins, all one undo step (`Step::Many`), and a move's twins follow live. Z 0.11.0: Y toggles Mirror, Shift + Y is Mirror duplicate, a control along the top (switch, `|` `—` `+` axis, Duplicate), a faint guide through the centre, and "twin" in a linked row. Twins save as ordinary layers.
Where: PR #153
Choices:
- The twin is kept by re-flipping the result at the gesture's end, not by mirroring the gesture: exact for every tool, none of them aware of Mirror, and Smudge's/Noise's chance can't drift. Only a move follows live; strokes, warps and resizes land on the twins at the release.
- It hooks the end of any layer step, so mask commands and Delete through the selection mirror too; Cut/Copy up don't (they make a new layer). A twin keeps its own name, blend, opacity, visibility and lineage.
- Twins remember their own flip; the axis only affects the next duplicate. A linked layer isn't duplicated again. Turning Mirror back on re-links: the next gesture on one mirrors it onto the others (no immediate snap).
- A deleted layer (an undone import or duplicate) breaks its link; undo then redo of a duplicate brings the copies back unlinked. New drops the links and keeps the switch and axis. After a duplicate the newest twin is current, as after Copy up.
- Keys Y and Shift + Y; the control sits before Cut out subject; linked rows show a mono "twin" tag, lit while Mirror is on. Mirror is off by default, so Promise is unchanged.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean. Tests compare flipped pixels (raw and through the mask) and positions by hand for each axis through a move, corner resize, warp drag and Erase stroke, undo of every twin together, Mirror off/on, the live move and its back-out, undo off, and the flow through Z's keys and a save. Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{mirror,piece,canvas,lib}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×2, Cargo.lock, apps/z.md, components.md

## [88] #135 — Z: mask shapes, primitives and shapes made from an image, placed as a selection (2026-10-28)
What: Z 0.10.0 adds Shape (U). You pick a `.zb` brush mask (seven primitives drawn in code, or the `.zb` in `~/Zyme/shapes`), drag it out, move, scale and turn it with handles, and Enter commits it to the selection. Shift + Enter adds, Mod + Enter subtracts, both intersect, and Esc drops it. Alpha, Brightness (threshold and softness) and Selection save new shapes into the library. `zyme-canvas` 0.8.0 holds `Kind::Shape` and `shapes.rs` (`Primitive`, `Stencil`, `Placement`/`Frame`, `from_alpha`/`from_brightness`/`from_selection`, `Canvas::place`, `CanvasKey::Place`). Also `zyme-brush` 0.2.0 (`bundles`) and `zyme-io` 0.3.3 (`Config::home`).
Where: PR #152
Choices:
- Primitives: the spec's seven. Triangle equal sided, star five-pointed (inner 0.382), ring with a hole 60% across, hexagon flat-topped, rounded corners 20%. Each is 512 px on its longer side.
- Picker: a thumbnail grid six to a row in Shape's settings, then NEW SHAPE FROM (Alpha, Brightness, Selection), Threshold 128 and Softness 32.
- Handles: Move's eight on the turned frame (Shift keeps a corner's aspect) plus a knob 28 screen px above the top (Shift snaps to 15°). They're drawn through the view's lattice nodes and guides, so `canvas.slint` is unchanged. A press away from the shape drags out a new one; a click leaves the old one.
- Modifiers apply at Enter, since the press belongs to the transform.
- The mask is rendered at Enter: bilinear from a halving pyramid level near the scale, so soft greys stay soft.
- Manifest: the format's fields only. `name` is the layer's, `derived_from` says what it came from, and the mask is trimmed at the layer's resolution. The file is named after the layer, with `-2` if taken.
- Library: `~/Zyme/shapes` (`Config::home()`), not in `io.json` and not the designer's brush folder. It's re-read when Shape is chosen and after a save.
- Another tool, New or Canvas size drops a placed shape. No undo step.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean. Tests cover generation, placement, resampling, saving and placing again, and the whole flow through Z with a scratch home. Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{shapes,canvas,keys,glue,tool,scale,outline,lib}.rs, crates/zyme-z/src/{shapes,main,keys,tools,thumb,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-brush/src/lib.rs, crates/zyme-io/src/config.rs, Cargo.toml ×4, Cargo.lock, apps/z.md, components.md, core/brush-format.md

## [87] #134 — Z: Cut out subject, an automatic selection from zyme-matte (2026-10-28)
What: Z 0.9.0 adds Cut out subject (Mod + Shift + O, and a top-bar button). It runs `zyme-matte` on the current layer on a worker thread and leaves the subject as an ordinary [81] selection, placed where the layer lies on the canvas, replacing the current one. It doesn't cut or mask, and it makes no undo step (`subject.rs`). A newer request supersedes an older one. The first use downloads the weights, with a status line.
Where: PR #151
Choices:
- Key Mod + Shift + O ("object"; Photoshop has no default, and Mod + O stays Open). The button sits between New and Export PNG. The busy indicator is the button reading "Cutting out…" (lit) plus the status line. There's no spinner.
- The layer is copied as it shows (through an enabled mask) on the UI thread, laid over white for the model, and masked on a thread of its own. The mask is multiplied by the layer's alpha, values under `zyme_matte::FLOOR` are dropped, and it's placed at the layer's corner, clipped to the canvas. A resized layer needs nothing extra because its pixels are already at its canvas size.
- The model is loaded once per process (`Mutex<Option<Arc<Matte>>>`), so two first requests don't download side by side. Results come back through two oneshots, the notice and then the result, so there are no new dependencies.
- The result replaces the selection, with no modifier combining. One that lands during a press is selected at the release (`Studio::settle`). If the canvas changed size meanwhile, nothing is selected. If there's no subject, the selection is left as it was. The download and offline messages are shortened for the status line, and the full text goes to stderr.
- Verified: fmt, Clippy (`--locked -D warnings`) and `cargo test --workspace --locked` are clean. A stand-in-masker test covers a moved and half-size layer, supersession, landing during a press, no subject and a failure. The real-model test is `#[ignore]`d (as in zyme-matte). Run locally in release it selected the disc on the moved, shrunk layer in about 1 s, and offline it gave the readable error. Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-z/src/{subject,main,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-z/Cargo.toml, Cargo.lock, apps/z.md, components.md

## [83] #130 — Z: quick selection and magic wand (2026-10-28)
What: `zyme-canvas` 0.7.0 adds `Kind::Quick` and `Kind::Wand` (`region.rs`). Both read the current layer through its enabled mask, premultiplied, and leave an ordinary [81] selection. Wand: a click selects colours within a tolerance (0–255, default 32), contiguous by default. Quick: a brush (`Kind::sized`) whose dabs grow a region that stops at strong edges, with the selection following the stroke live and finished at the release. Z 0.8.0: Quick (Q) and Wand (A) after Lasso, with Tolerance, Contiguous (Wand), Feather and Anti-alias in the right panel, and a hint line per tool.
Where: PR #150
Choices:
- Algorithm: a flood fill on the layer smoothed 3 × 3. A pixel joins if it's within the tolerance of the seed it grew from (the range) and within tolerance/4 (at least 4) of the neighbour that reached it (the gradient threshold; about ¾ of the tolerance across a crisp edge after smoothing). Seeds are the dab's pixels within tolerance of its centre pixel. Dabs land every half radius and share what has grown, so a stroke visits each pixel once. At the release: a 3 × 3 closing, then the Finish. Anti-alias for region masks is a 3 × 3 box.
- Keys Q and A (Photoshop's W is Warp here), as separate tiles after Lasso, named "Quick" and "Wand".
- Quick always adds, and Mod subtracts. Shift + drag stays the brush resize, since Shift is the default anyway. There's no "first stroke replaces"; Mod + D starts over. Esc mid-stroke restores the selection the press found. Default size 30 screen px.
- Wand: Shift adds, Mod subtracts, both intersect (as [82]). It selects at the release, and a click off the canvas does nothing. Both tools need a layer.
- Live preview: Quick's selection is remade each frame from the selection before the press combined with the hard region. `ask_frame` now also calls `show_selection`. `selection::combine` was factored out of `Selection::combined`.
- The hint line under a selection tool's settings is built in Rust with `keys::MOD`, so it reads Cmd on macOS. `mod-name` was never set from Rust.
- Costs (release, `region_timing`, 1600 × 2000): reading the layer ~9 ms, contiguous wand ~13 ms, Quick's press ~22 ms, a first dab filling a 1200 px disc ~15 ms, later dabs under 1 ms, release ~16 ms, plus the contour (~15 ms) per preview frame.
- Verified: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace` are clean. Synthetic-image tests cover `region.rs`, the canvas and Z (`quick_selection_and_the_wand_through_z`). Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{region,canvas,tool,glue,keys,selection,lib}.rs, crates/zyme-z/src/{main,tools,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×2, Cargo.lock, apps/z.md, components.md

## [85] #132 — Layer masks: non-destructive cutouts, painted by every brush (2026-10-28)
What: `zyme-format` 0.3.0 gives a layer an optional `mask` manifest entry: an 8-bit greyscale chunk with its own bounds (relative to the layer's corner), a `default` outside them and `enabled`, multiplied into the layer's alpha by flatten; old readers skip it (`zyme` stays 1). `zyme-canvas` 0.6.0 targets a layer's mask (`Piece::target_mask`) so every brush paints it (Erase conceals, or restores with `Canvas::restore`; Blur, Smudge and Noise work its edge), carries it through move, resize and warp, and adds `Canvas::mask_op(MaskOp)` (Add, From selection, Apply, Delete, Toggle, Invert) and `Canvas::cut_masked`, each one undo step. Z 0.7.0: pixel and mask thumbnails per layer row (click targets, Shift + click switches off), a MASK panel, Restore in Erase's settings and on X, and Cut up making a masked copy of the whole layer.
Where: PR #149
Choices:
- In memory the mask is the format's own `Mask`, with no second representation. The canvas makes it cover exactly the layer's pixels (`Mask::covering`, which hides the same) whenever a brush, resize or warp touches it, and brushes paint an opaque grey RGBA stand-in (`mask.rs`), so the existing brushes work on it unchanged. Erase reveals a flat black or white (`reveal::Effect::Flat`).
- Mask bounds are relative to the layer's corner, so a move rewrites nothing in the mask, and a layer without pixels (an adjustment layer, later) can use the same entry. Masks aren't trimmed on save. An empty mask is written as one pixel of its default.
- Restore is a toggle in Erase's settings (shown while a mask is targeted) plus X (Photoshop's black/white swap). X does nothing unless a mask is targeted. Alt never reaches the dispatcher, and Shift and Mod were already taken.
- Thumbnails are 28 px on screen (56 px images), point-sampled, and rebuilt on every `show`, which costs only the thumbnail's own pixels. The targeted thumbnail has an ink outline. A disabled mask is dimmed and crossed out in the alarm colour.
- The masked cut copies the whole layer with a mask of the selection, multiplied by the source's own enabled mask. The source is still cleared through the selection, as [81]'s cut did. Copy up is unchanged.
- Add does nothing on a layer that already has a mask (the status says so), and From selection replaces the mask. A mask from a selection defaults to 0, an all-white one to 255. Any mask stroke or command ends the layer's kept warp. The target is kept by layer index. Mask commands have no keys; the Keys sheet lists Shift + click and X. Export as PNG now writes through the mask.
- Undo: a mask change keeps the rectangle that changed (`MaskChange::Patch`), or both masks whole when one is added, removed or resized (`Whole`), boxed in `Change`.
- Verified: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` are clean. New tests cover the format (round trip, flatten, disabled and apply, covering and invert, an old reader parsing a masked manifest), history (mask changes both ways), the canvas (each brush on a targeted mask with the pixels untouched and the view matching the flatten; every command plus move, resize, warp and a pixel smudge undone and redone byte for byte; resize and warp carrying the mask; the masked cut; save and reload) and Z (the whole flow through `Studio` and the dispatcher). Z's debug build ran 6 s under a throwaway HOME. The window wasn't driven by hand.
Files: crates/zyme-format/src/lib.rs, crates/zyme-canvas/src/{mask,canvas,piece,history,reveal,warp,lib}.rs, crates/zyme-z/src/{main,thumb,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×3, Cargo.lock, core/file-format.md, apps/z.md, components.md

## [93] #143 — /execute: every issue lands through a PR, merged only when checks pass (2026-10-28)
What: `/execute` finds the repo's default branch instead of assuming `main`, and in a repo with CI (a workflow in `.github/workflows/`) routes `small` issues like `large` ones, on a `fix/NN-short-name` branch with a PR. The orchestrator merges only after `gh pr checks --watch` passes; a failing check, or no checks at all, is a new stop condition. Repos without CI keep the old route. `CONTEXT.md` §10 and `CLAUDE.md` give the new route (a revised [decided] item, struck through with the date).
Where: PR (this one), plus the user-level `~/.claude/skills/execute/SKILL.md` and `~/.claude/agents/issue-executor.md`, which aren't in the repo
Choices:
- Branch prefix `fix/` for `small`, matching the `fix:` commit prefix small issues already used.
- "Has CI" means at least one workflow file in `.github/workflows/` on the default branch.
- The orchestrator polls `gh pr checks` for up to about 3 minutes until checks register (the watch exits 8, "pending", if started too early), then watches in the background; a cold build here takes about 34 minutes.
- The stop report names the failing check and the PR. Merging stays `--squash` (#146 used a merge commit only to keep `.git-blame-ignore-revs` valid).
Files: `CONTEXT.md`, `CLAUDE.md`, `~/.claude/skills/execute/SKILL.md`, `~/.claude/agents/issue-executor.md`.

## [92] #142 — CI: a PR check on Linux (fmt, Clippy, tests, cargo-deny) (2026-10-28)
What: `.github/workflows/check.yml` runs on every PR and push to `master` (ubuntu-24.04): `cargo fmt --check`, `clippy -D warnings`, `cargo test`, and `cargo deny check` (new `deny.toml`) in a parallel job. To get `master` green, the workspace went through rustfmt for the first time (its own commit, in `.git-blame-ignore-revs`), and `Cargo.lock` bumps `pulldown-cmark` 0.13.5 (RUSTSEC-2026-0414, through Slint) and `clipboard-win` 5.4.3 (yanked). Clippy was already clean. Cold run 34 min, warm about 4 (`core/distro.md` §7, CI).
Where: PR #146 (merged with a merge commit, so the formatting commit's SHA in `.git-blame-ignore-revs` holds)
Choices:
- `rustfmt.toml`: `max_width = 120`, `use_small_heuristics = "Max"`. The code runs up to 289 columns, so nothing matched it exactly; this was about 290 changes against about 1,550 at the defaults.
- `deny.toml`: licences allowed are permissive or GPL-3.0-compatible copyleft (Slint taken under its `GPL-3.0-only` option); no exceptions were needed. `wildcards = "allow"` (path dependencies count as wildcards because the crates aren't `publish = false`; `--locked` pins versions), `multiple-versions = "allow"` (duplicates come from Slint, wgpu and windows-sys), `unmaintained = "workspace"`.
- CI has no debug info (`CARGO_PROFILE_{DEV,TEST}_DEBUG=0`). With it, linking the Files and Promise test binaries filled the runner's disk and `rust-lld` took SIGBUS. Without it, `target/` is 2.8 GB. A step that freed disk space was tried, and then dropped as unneeded.
- System libraries come from Ubuntu's apt, not the trixie container (packaging is [94]). The toolchain comes from `rust-toolchain.toml`. Actions are pinned by SHA. Two jobs, so `cargo deny` doesn't wait on the build.
- Verified: green on #146; a throwaway PR (#147, closed) with one unformatted line failed at `cargo fmt`, naming the file, with Clippy and the tests skipped. The `zyme-files` trash test that takes about 100 s on the dev host takes 0.16 s on CI (the host has more mount points to scan).
Files: `.github/workflows/check.yml`, `deny.toml`, `rustfmt.toml`, `.git-blame-ignore-revs`, `Cargo.lock`, `core/distro.md`, `crates/**` (formatting only).

## [91] #138 — Z: Export as PNG, the selection or layer trimmed with alpha (2026-10-27)
What: Z 0.6.0 gains Export as PNG (Mod + E, "Export PNG" along the top): what's selected of the current layer (alpha times the mask), or with nothing selected the whole current layer, trimmed to its non-transparent bounds at the layer's resolution, written as a PNG with alpha straight into Z's output folder as `<layer name>-<UTC stamp>.png`. `zyme-canvas` 0.5.1 adds `Canvas::part` (`selection::part`, `selection::trim`); `zyme-io` 0.3.2 adds `unclaimed` (the `-2` rule) and `write_whole` (temp beside + rename) to its `stamp` module, and Shotgun 0.1.2 and Matte 0.1.1 now use `unclaimed` instead of their own copies of the loop.
Where: master
Choices:
- Key Mod + E (Shotgun's Export key; free in Z, plain E stays Erase; Mod + Shift + E is nothing). Photoshop's Quick Export needs Alt, which the dispatcher never takes. Keys sheet row "Export as PNG: the selection, or the layer, trimmed". The top-bar button is "Export PNG", before Save, naming its key on hover.
- Confirmation: the status line, "Exported <file name>" (as Save's "Saved …"); "Exporting <name>…" while the worker runs. Nothing to write says "Nothing of this layer shows: nothing exported." or "…shows in the selection: …"; no layer says "Import or open a picture first."
- The part is cut on the UI thread (`Canvas::part`, a few ms: a lift and a trim, no layer copy), then PNG-encoded and written on a worker thread (futures-channel oneshot, as Shotgun). One export at a time; it waits for any press to land (as Canvas size).
- Pixels as stored: the layer's opacity, blend and visibility aren't applied (they're properties, not pixels; Copy up keeps them as props the same way). No layer mask: [85] hasn't landed. With no selection the whole layer is taken, what hangs off the canvas included ("the layer at its native resolution"); with a selection only what it covers, which is on the canvas.
- Folder: `io.json`'s output read afresh and made if missing, never `AppIo::output`'s home fallback (Shotgun's rule).
- File name: the layer's name with `/ \ : * ? " < > |` and control characters turned to `-`, dots trimmed from the ends, `layer` if nothing is left. The `-2` check looks for the exact file; temp file `.<name>.<pid>.tmp` beside, renamed in (zyme-io's `io.json` and Z's `z.json` pattern; Matte's `.part` writer stays its own).
- Sharing: [86] had already moved the stamp into `zyme_io::stamp`; the collision loop (now in three places) moved there too as `unclaimed`. Shotgun still writes its crops directly (no temp+rename); not changed here.
- Tests: `selection::part`/`trim` (bounds, alpha scaled by the mask, off-canvas kept without a selection, nothing showing); Z (no layer, the whole layer and a half-strength selection each trimmed with exact alpha into an output folder that had been removed, the second taking `-2`, no temp files left, a selection over only transparent pixels writing nothing); Mod + E dispatch; file-name stem; `unclaimed` and `write_whole`.
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; Z's release build ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. The window wasn't driven by hand.
Files: crates/zyme-z/src/{export,main,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-canvas/src/{selection,canvas}.rs, crates/zyme-io/src/{stamp,lib}.rs, crates/zyme-shotgun/src/blast.rs, crates/zyme-matte/src/run.rs, Cargo.toml ×5, Cargo.lock, apps/z.md, components.md

## [86] #133 — zyme-matte: on-device subject cutout, with a headless --run (2026-10-27)
What: new crate `crates/zyme-matte` 0.1.0, a library and a command line with no window. Library: `Matte::open(Model, notice)` / `Matte::load(model, path)`, `Matte::mask(&RgbaImage) -> GrayImage` at full input size, `cut(image, mask, trim)`, `bounds`, and the weights fetch (`weights`, `fetch`, `Weights`, `cache_dir`). CLI: `zyme-matte --run <file|folder> [--out <folder>] [--mask] [--no-trim]` writes trimmed cut-out PNGs with alpha (and `-mask.png` with `--mask`) by part-file and rename, `.zyme` flattened, into `--out` or `io.json`'s `matte` → `~/Zyme/matte_output`. Packaged by zbuild and in `zyme-desktop` 0.3.3. The UTC stamp moved from Shotgun into `zyme-io` 0.3.1 (`zyme_io::stamp`, `stamp_now`); Shotgun 0.1.1 uses it, unchanged in behaviour.
Where: PR #141
Choices:
- Model: U²-Net small, `u2netp` (Apache-2.0), rembg's ONNX export (4.6 MB, 320²), pinned by SHA-256 `309c8469…ddd8`. Smallest permissive general-purpose model with a maintained ONNX; ISNet/BiRefNet are the next step, each one new `Model` variant (`#[non_exhaustive]`), no API change. Preprocessing as rembg (scale to brightest channel 1, ImageNet mean/std); output min–max stretched to 0–255. Resize both ways CatmullRom, as Shotgun and zyme-canvas. Input alpha ignored for the mask, multiplied into the cut-out's.
- Runtime: `tract-onnx` 0.23 (pure Rust, CPU), not `ort`: ort needs a prebuilt onnxruntime fetched at build time and shipped beside the binary. No GPU. About 1 s per picture on this laptop; one picture at a time.
- Weights: downloaded on first use into `<cache>/zyme/matte/u2netp.onnx` (`dirs::cache_dir`) with one stderr line, through a hidden part-file renamed in only after the SHA-256 matches; a cached file is re-hashed on every open and re-downloaded if damaged; a download longer than the expected size is stopped. HTTP through `ureq` 3 (rustls, already in the lock via zyme-files), `sha2` for the hash (so it can be checked with `sha256sum`).
- Trim: to mask values ≥ 16 (`FLOOR`), so the model's faint haze doesn't stop every trim; fainter alpha inside the bounds is kept. A picture with no subject is reported and skipped (not a failure); with `--no-trim` it's written anyway.
- Names: `<source>-<stamp>.png` and `<source>-<stamp>-mask.png`, the stamp taken per picture; if either name is taken, `-2`, `-3`… after the stamp. Every written path printed to stdout, messages to stderr; exit 0 / 1 (any picture failed or no model) / 2 (usage).
- A folder is walked with `zyme_io::images` (subfolders, `.zyme` pieces, hidden files skipped), as an input is drawn, leaving out anything inside the output folder; a single file is taken as asked. It joins `io.json` as `matte` with an input (for Relay to feed) on every run, even with `--out`. No saved settings yet (there are none to save).
- Packaging: `[package.metadata.deb]` with only the binary, `$auto` depends (no GPU/display libraries), section graphics. Added to the `zyme-desktop` metapackage: it's a small core utility of the photobashing chain and Relay will call it; `zbuild iso` installs every packaged crate anyway.
- Moved the stamp to zyme-io rather than copy it; its test moved with it.
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; `cargo test -p zyme-matte --release -- --include-ignored` (12 tests: download once, cache reused offline, offline error, checksum mismatch, damaged cache, cut/trim, names, folder walk, `.zyme`, the real model masking a disc, a folder run writing trimmed cut-outs and masks). By hand under a throwaway HOME/XDG: `--run` on a folder of three rembg sample photos (one in a subfolder) with `--mask` downloaded once and wrote trimmed RGBA PNGs and full-size masks (tiger 1000×667 → 855×423; masks checked by eye); a second run reused the cache (1.0 s); `--no-trim --out`; a dead proxy with no cache gave the readable error, exit 1; io.json got its `matte` entry. The `.deb` built with `cargo deb --locked` in the trixie container: 6.1 MB, 27 MB installed (the binary; tract is most of it), `Depends: libc6 (>= 2.34)` only.
Files: crates/zyme-matte/*, crates/zyme-io/src/{stamp,lib}.rs, crates/zyme-io/Cargo.toml, crates/zyme-shotgun/src/{blast,main,tests}.rs, crates/zyme-shotgun/Cargo.toml, build/meta/zyme-desktop/DEBIAN/control, Cargo.lock, components.md

## [82] #129 — Z: marquee (rectangle, ellipse) and lasso (freehand, polygon) (2026-10-27)
What: `zyme-canvas` 0.5.0 gains two gesture kinds, `Kind::Marquee` and `Kind::Lasso`, and `outline.rs`: the outline being drawn (`Outline`: a marquee corner to corner, a freehand path, or a polygon clicked corner by corner), filled into a canvas-sized mask (non-zero rule; anti-aliased by 4 sub-scanlines with exact horizontal coverage, or hard by pixel centre), feathered (`selection::feather`), and handed to `Canvas::select`. Settings per tool on `Canvas` (`marquee: Marquee { shape, finish }`, `lasso: Lasso { trace, finish }`, `Finish { feather: 0, anti_alias: true }`). The outline shows while drawn as ants of its own (`CanvasState.outline-even/odd`, `show_outline` in `canvas_glue!`; zyme-app 0.3.6). Z 0.5.0: Marquee (M) and Lasso (L) in the left column, a mode switch, Feather (0–100 px) and an Anti-alias toggle in the tool's settings, a hint line; Enter closes a polygon. Promise unchanged (its tool set never maps to the new kinds).
Where: PR (see below)
Choices:
- Keys M and L (Photoshop's; free in Z). Modes: Rectangle/Ellipse, Freehand/Polygon (`Shape`, `Trace`); [84]'s magnetic lasso is meant to be a third `Trace` and a third `outline::Form`.
- Modifiers at the press: Shift adds, Mod subtracts, Shift + Mod intersects (not in the spec; Photoshop's Shift + Alt, Alt being unavailable). To a selection tool Ctrl/Cmd is Mod, not the hand: it never pans and shows no grab cursor (`Canvas::hand_out`); Space still pans. `Canvas::press_with(x, y, command)` carries Mod; `press` reads it from the hand.
- Shift constrains a marquee to a square/circle only once pressed during the drag: Shift held from an adding press doesn't constrain until it's let go and pressed again (Photoshop's).
- Marquee corners snap to whole canvas pixels (`core/app-feel.md`'s master grid), so a rectangle is exact either way and anti-alias matters only to the ellipse and lasso. The ellipse is a polygon of corners ~2 px apart (16–2048).
- Freehand closes with a straight segment at the release; points closer than 1 screen px are skipped. Polygon: a press places a corner and its drag moves it; a click within 14 screen px (`HANDLE_REACH`) of the first corner closes once there are three; Enter (`CanvasKey::Close`, `keys::outline`) closes; Esc cancels (an open polygon is abandonable). Between clicks the view sends the pointer's moves without a press (`CanvasState.tracing`) so the next side follows it. Choosing another tool or mode drops an open polygon (`Canvas::drop_outline`).
- Click: an outline under 6 screen px both ways (or under three corners) is a click; without a modifier it deselects, with one it does nothing. Esc during a marquee or freehand drag cancels it.
- The tools need no layer (the selection is the canvas's), never make an undo step, and spend nothing. Fill rule non-zero (a loop gone round twice stays selected).
- Preview: the outline as ants (same dash length as the selection's, black/white, marching on the same timer), a marquee closed, a lasso open. Crosshair cursor for both tools (`CanvasState.selector`).
- Costs (release, `outline_timing`, ignored): a 1400 × 1800 ellipse filled anti-aliased on 1600 × 2000 ~26 ms, feathered 10 ~68 ms, plus the selection's own contour.
- Keys sheet: `keys::outline_sheet()` rows (Shift/Mod/both + select, Shift dragging, Click, Enter, Esc).
- Tests: `outline.rs` (rectangle on the grid, backwards drag, constrain, ellipse area hard and AA, feather, freehand closing, polygon closing, click size, non-zero, dashes); canvas (each dragged outline replaces/adds/subtracts/intersects with no step, freehand, polygon by click/Enter/Esc/hover, click deselects, Mod vs Space, Esc cancels, no layer needed, [81] ops on the result); Z (each of the four modes through the letters and mode switch making, adding and subtracting, Copy up and Delete on the result, feather reaching the mask, click/Esc; settings per tool). Existing tests that iterate `Kind::ALL` skip the selection kinds where they assume pixel work or Mod-pans.
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; Z and Promise release builds each ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. The window wasn't driven by hand; the outline preview and hover-follow weren't checked by eye.
Files: crates/zyme-canvas/src/{outline,canvas,tool,keys,camera,glue,selection,lib}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/src/{main,tools,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×3, Cargo.lock, apps/z.md, components.md

## [81] #128 — zyme-canvas: selections as a greyscale mask, with cut, copy, delete, invert and feather (2026-10-27)
What: `zyme-canvas` 0.4.0 gains selections (`selection.rs`): a canvas-sized 8-bit greyscale mask owned by `Canvas` (`Selection`, never saved, not undoable), with Select all, Deselect, Invert, Feather (Gaussian of the mask), and Delete, Copy and Cut to a new layer from the current layer, each of those three one undo step. Marching ants along the 50% contour in `@zyme/canvas.slint` (zyme-app 0.3.5), filled by `canvas_glue!`'s new `show_selection`. Z 0.4.0 binds Photoshop's keys through its dispatcher and the Keys sheet and adds a SELECTION panel. Promise unchanged (it never calls `keys::selection`).
Where: PR #139
Choices:
- Storage: a full-canvas `GrayImage`, like the canvas's other working buffers (`flat`, `below`); 3.2 MB at 1600 × 2000. `Selection` caches its bounds and its contour runs once per change; a mask that selects nothing is no selection (`None`).
- API for later tools: `Canvas::select(mask, Combine::{Replace, Add, Subtract, Intersect})` takes a canvas-sized mask; `Canvas::selecting(SelectKey)` runs the operations; `Canvas::feather` holds Feather's radius (default 10). Ops refuse during any press.
- Undo: Delete uses the gesture snapshot (`begin_step`/`end_step`); Copy is `Step::Added` at current + 1; Cut is a new `Step::Many([Layer change, Added])`, applied in order and undone in reverse. `Piece::take_step` factors out `end_step`. Changing the selection is no step, and undo leaves it as it is.
- Copy/Cut: from the current layer only, each pixel's alpha times the mask, trimmed to the selection's bounds within the layer, at its canvas place, directly above, worked on; named `<layer> copy`/`<layer> cut`, with the source's blend, opacity, visibility and `derived_from`. Nothing (or only transparent pixels) selected of the layer does nothing; no Mod + J duplicate-the-layer with nothing selected. Delete scales alpha by `255 − mask`. The mask covers the canvas only, so what hangs off is never selected.
- Feather: the mask blurred with three box blurs each way (`reveal::box_radii`, now `pub(crate)`), its sigma the slider's radius as the Blur tool's radius is; edge values held past the canvas edge so Select all stays all. Fixed slider (1–100 px, integer) plus a Feather button in the panel, no sheet.
- Invert with nothing selected selects everything; inverting everything is nothing. New, Canvas size, and an undo/redo of Canvas size drop the selection (it was made for the other size) rather than shifting it.
- Ants: pixel-edge contour runs at the 50% threshold, cut into dashes whose set is `((x + y) / dash) % 2`, two path strings drawn black and white and swapped by a Slint `Timer` every 300 ms; a hairline at any zoom, over the picture like the warp lattice. Dash = next power of two ≥ 4 / zoom canvas px, so `show_selection` remakes the strings only when the selection's change count or the dash changes (checked against `CanvasState.ants-changes`/`ants-dash`); it runs from `redraw` and `show_camera`.
- Keys (`zyme_canvas::keys::selection`, `selection_sheet`, `CanvasKey::Select`): Mod + A, Mod + D and Mod + Shift + A, Mod + Shift + I, Shift + F6, Mod + J, Mod + Shift + J, Delete and Backspace. No clashes with Z's table. Panel buttons All, None, Invert, Feather, Delete, Copy up, Cut up, each naming its key on hover; status says "Nothing is selected." / "Nothing of this layer is selected." when one can't act.
- Costs (release, `selection_timing`, ignored): a whole-canvas selection's contour ~15 ms, a feather of 10 ~50 ms, the ants < 1 ms.
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; Z and Promise release builds each ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. The window wasn't driven by hand and the ants weren't checked by eye.
Files: crates/zyme-canvas/src/{selection,canvas,piece,history,keys,glue,reveal,lib}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/ui/app.slint, Cargo.toml ×3, Cargo.lock, apps/z.md, components.md

## [79] #122 — Z: any canvas size, chosen at New and changed with Canvas size (2026-10-25)
What: the canvas size is the piece's own. `zyme-canvas` 0.3.0: `Piece::new(width, height)`, `Canvas::new(tools, budget, size)`, `Canvas::clear(size)`, `piece::fit(pixels, size)`; the flatten, both views, dirty rects and clipping, the cascade, grow-to-canvas, the overhang and the camera (`Camera::set_canvas`) follow it; `canvas_glue!`'s `redraw` keeps `CanvasState.canvas-width/height` on it. `Canvas::resize_canvas(size, Anchor)` (nine anchors) moves every layer with the anchor, keeps their pixels, refits, and is one undo step. Z 0.3.0: New opens a size sheet (presets 4:5, Square, 3:2, 2:3, 16:9; typed width × height, 64–8192), still asking twice on an unsaved piece; the last size is remembered in `<config>/zyme/z.json`; Canvas size… along the top and Mod + Shift + C opens it with the anchor. Promise 0.9.4 passes 1600 × 2000 always.
Where: PR #126
Choices:
- Canvas size's undo step is a new `Step::Canvas { before, after, shift }` holding no pixels, not `Piece::record_whole`: the whole-document step would copy every layer (a stack of full-canvas layers can exceed the 256 MiB cap, which would clear the history, the step itself included). It's exact because Canvas size only moves layers. `record_whole` stays, and its `Step::Whole` now also remakes the buffers if the other document is another size.
- Anchor shift: none at left/top, the whole change at right/bottom, half rounded down (`div_euclid`) in the middle. The cascade's landing slot is forgotten on a resize.
- Key: Mod + Shift + C (Photoshop's is Ctrl + Alt + C, but the dispatcher never takes Alt combinations). Presets named "4:5", "Square", "3:2", "2:3", "16:9". Typed sizes don't snap to even numbers; any whole number 64–8192 is taken, anything else keeps the sheet open with the reason in it.
- The sheet: one modal sheet for both (title "NEW PIECE" or "CANVAS SIZE · NOW w × h"), a preset row, two mono fields, a 3 × 3 anchor grid (Canvas size only), the limits line, Cancel and Make/Resize. Enter in a field accepts, Esc cancels (the sheet's own FocusScope, since the dispatcher ignores keys while a field has focus); a press outside does nothing. Canvas size… has a hover naming its key and the current size.
- `z.json` is `{"new": {"width", "height"}}`, read at start (a missing, unreadable or out-of-limit size offers 1600 × 2000), written whole beside and renamed in as zyme-io writes, keeping any other keys. Its path is `io.json`'s folder (`Remembered::beside(config.file())`), so Z needs no `dirs`; without a config it's remembered for the session. Z starts at the remembered size.
- Canvas size waits for any press (gesture, pan, brush resize) to end: the key does nothing then, as Save does, and `Canvas::pressing` is now public for it. A picture being read when the size changes is fitted to the size when it was asked for.
- Limits live only in Z's sheet (`size::MIN_SIDE`, `MAX_SIDE`); `zyme-canvas` takes any non-zero size.
- Tests at several sizes: `zyme-canvas` places, draws, reaches, overhangs and saves at 1600 × 2000, 2400 × 1600, 1200 × 2400 and 777 × 333, and Canvas size grows, shrinks and turns each at all nine anchors, undone and redone exactly (size, fit, view, every layer; no bytes held). Z: each preset and a typed size made, worked by every brush and saved; Canvas size at each anchor through Z; New's sheet and z.json. Promise: always 1600 × 2000. zyme-app 0.3.4 (a comment in canvas.slint).
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; Z and Promise release builds each ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. The window and the sheet weren't driven by hand.
Files: crates/zyme-canvas/src/{piece,canvas,camera,glue,history}.rs, crates/zyme-z/src/{size,main,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-promise/src/main.rs, crates/zyme-app/ui/canvas.slint, Cargo.toml ×4, Cargo.lock, apps/z.md, apps/promise.md, components.md

## [68] #110 — zyme-canvas: undo as a switch, on in Z, off in Promise (2026-10-25)
What: `zyme-canvas` 0.2.0 gains undo (`history.rs`): one step per gesture (brush stroke, warp drag, resize, move, import, blend change), undone and redone byte for byte. An app turns it on with `Canvas::with_undo(Cap)`; without it `Piece` holds no history and records nothing. Z 0.2.0 turns it on (Mod + Z, Mod + Shift + Z through its dispatcher via `keys::history`, two Keys sheet rows); Promise untouched.
Where: PR #125
Choices:
- Steps are found by comparison, not by each tool reporting what it touched: the press copies the current layer (props + pixels, held for the gesture only), the release diffs it with the layer and keeps the bounding box of differing pixels before and after, plus the layer's props. Same-size layers line up pixel for pixel (a move costs only its props); resized ones line up on the canvas (grow-to-canvas + trim keeps its new bounds and overhang exactly). One mechanism for every gesture, so new tools are undoable for free. Cost on a 1600 × 2000 layer: about +1 ms press, +1.5 ms release (`undo_timing`, ignored).
- An import step holds nothing while done and takes the layer out of the document when undone. A blend change is a props-only step (folded into the gesture's step if one is under way). `Step::Whole` swaps the whole document, with `Piece::record_whole`, for Canvas size ([79]); tested, not used yet.
- Cap: 100 steps in 256 MiB (`Cap::DEFAULT`), oldest first. A whole-canvas stroke is ~25 MB, so ten of the worst still fit; usual strokes are well under 1 MB. A step too big for the cap alone clears the history (nothing older can be undone past it). Bytes counted over done and undone steps; enforced on each new step.
- A new gesture clears redo. Undo and redo wait for any press (gesture, pan, brush resize) to end. New (`Canvas::clear`) starts a fresh history and keeps the switch.
- Kept warp lattice: undo or redo that changes a layer's pixels drops its kept lattice (the next warp starts fresh over the restored pixels); a props-only step (move, blend) keeps it. Restoring the lattice would need the bend's source pixels in the step. The below-cache is dropped on every undo/redo; the overhang image is remade.
- Undo/redo restores the current layer as the step had it, marks the piece unsaved, and never touches a budget. A layer not as a step expects (changed outside the history) clears the history rather than applying a wrong patch.
- New `Rect::intersect` and `Rect::minus`. Undo has keys only, no button (recorded as a gap in `apps/z.md`).
- Verified: `cargo test --workspace` and `cargo clippy --workspace --all-targets` clean; Z and Promise release builds each ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. The window wasn't driven by hand.
Files: crates/zyme-canvas/src/{history,canvas,piece,keys,rect,lib}.rs, crates/zyme-canvas/Cargo.toml, crates/zyme-z/src/{main,keys,tests}.rs, crates/zyme-z/Cargo.toml, Cargo.lock, apps/z.md, components.md

## [49] #83 — Shotgun: scatter square crops of an image into the output folder (2026-10-25)
What: new app `crates/zyme-shotgun` (Shotgun) 0.1.0, in `zyme-desktop` 0.3.2. Load a picture (Import, I, at random from its input; Open image…, Mod + O, through `zyme_app::pick_file`; a `.zyme` flattened with `zyme_format::flatten`), Fire (F) lays 1–64 square holes over it, Reroll (R) shoots again, a click aims the blast (Gaussian round the point, with a choke; Esc back to the whole picture), Export (Mod + E) writes each crop resampled to 512/1024/2048² as a PNG into `~/Zyme/shotgun_output`. Joins `io.json` as `shotgun`. The blast logic is `src/blast.rs`, with no window.
Where: PR #124
Choices:
- Fire shows the blast the current seed lays; Reroll and a click-to-aim take a new seed; moving a slider after firing re-lays the same seed (so the shot is tuned, not lost); Esc scatters with the same seed. A new picture takes a new seed, unfired.
- Choke 0–1 (default 0.5) maps to a spread σ from half the short side to a twentieth; an aimed hole that would leave the picture is redrawn up to 8 times, then clamped inside. Hole sizes default 10–35% of the short side (sliders 2–100%, either way round).
- File names `<source>-<YYYYMMDD-HHMMSS>-NN.png`, UTC (no time-zone crate in the workspace), NN from 01; a stamp already taken in the folder becomes `<stamp>-2`, so a second export in the same second never overwrites.
- Export writes into the output folder as `io.json` names it and makes it if missing, rather than `AppIo::output`'s fallback to the home folder (that fallback is for where a save dialog opens; dumping PNGs into ~ would be wrong).
- Export and loading run on worker threads (`futures-channel` oneshot, as Z). Resampling is CatmullRom, as `zyme-canvas` fits pictures. Seeds from `fastrand` (as zyme-io and zyme-canvas).
- A Settings panel for its folders, copied from Z's; no Keys sheet: the keys are listed in the side panel. Hole outlines are a white hairline with a dark one inside, numbered as their files will be. Glyph `Sh`; constraint `chance` in components.md, priority unranked.
- Drag-in from other apps: not built, a gap (winit; `core/drag-and-drop.md`), recorded in `apps/shotgun.md` §4.
- Verified: `cargo test --workspace` passes (Shotgun 8), `cargo clippy --workspace --all-targets` is clean; the release build ran 6 s under a throwaway HOME/XDG_CONFIG_HOME and joined io.json there. The window wasn't driven or checked by eye.
Files: crates/zyme-shotgun/*, build/meta/zyme-desktop/DEBIAN/control, Cargo.lock, apps/shotgun.md, components.md

## [76] #123 — Off-canvas parts of layers show only with Move (2026-10-25)
What: what hangs past the canvas edge is drawn only while Move is the tool, where placing and resizing need it; every other tool sees the piece clipped to the canvas, as it saves. In the shared canvas view, so Z and Promise both.
Where: master.
Choices: a `CanvasState.overhang-shown` flag set by `show_tool` in the glue, rather than per app.
Files: crates/zyme-app/ui/canvas.slint, crates/zyme-canvas/src/glue.rs

## [70] #114 — Z: finishing layers (HSV, LUTs) and what they mean for .zyme (2026-10-24)
What: Rumination with the author. Finishing layers are live layers in `.zyme` (`kind: "adjust"`) acting on everything below, with `blend`, `opacity` as the amount and `visible`; a mask every brush paints, restore included (Z's call); unknown kinds skipped and `preview.png` written on every save; the engine in `zyme-canvas`, turned on by Z. First adjustments, as direction: HSV, a colour wash, curves/levels.
Where: spawned #117 ([73] format), #118 ([74] canvas engine), #119 ([75] Z's UI), all proposed.
Choices: opacity doubles as the amount (Zyme Draw's influence slider); a colour wash is a fill composited through the layer's blend mode (Zyme Draw's Steep).
Files: core/file-format.md, core/app-feel.md, apps/z.md, decisions-log.md
Revised the same day: the author parked it. Z wants plain Photoshop adjustment layers usable any time (whole-canvas blur and noise, colour, HSV, brightness/contrast); "finishing" is iOS Zyme's constraint. The design moved to `core/file-format.md` §3 as leaning; #117–#119 stay proposed, retitled.

## [67] #109 — Z: the master canvas app, every Promise tool with no limits (2026-10-24)
What: new app `crates/zyme-z` (Z) 0.1.0, in `zyme-desktop` 0.3.1. It's `Canvas<Kind>` with no budget: Move with its handles, Blur, Noise, Erase, Smudge, Warp and the blend modes, none of them limited. Import (I) draws at random from its input folder; Open image… (Mod + O) picks a file through `zyme_app::pick_file`. Save and Save As write `.zyme` with lineage, and its folders are its own `io.json` entry, `z`. The canvas on screen moved out of Promise's `ui/app.slint` into zyme-app's `@zyme/canvas.slint` (`CanvasView` plus a `CanvasState` global, with `KeyPress`, `KeyRow`, `Node`, `Bounds`, `Loose`). Its Rust glue moved into `zyme_canvas::canvas_glue!(App, Studio)`: `redraw`, the `show_*`, `ask_frame`, `key_press`, `wire_canvas`. Promise 0.9.2 uses both, unchanged.
Where: PR #113
Choices:
- A Slint global plus a macro: the generated types are per app, so the macro writes the glue into each app, and the global saves each `.slint` from passing ~25 properties through. The Size slider binds two-way to `CanvasState.size`. Promise's unused `fit` callback was dropped.
- Z's tools are `Kind::ALL`; `tools.rs` adds Promise's names and letters. Its key table is Promise's plus Mod + O for Open image…. Import and Open share one "picture in flight" flag. `Studio::land` places either kind of picture, with its path as `derived_from`.
- Title and label "Z"; glyph `Z` (zbuild wants two characters, so it was edited after; the shell takes any string). No undo yet (step 3). Versions: zyme-app 0.3.2, zyme-canvas 0.1.1, zyme-promise 0.9.2 (patch).
- `zyme-files` (no default features) is a dev-dependency, so a test reads the saved piece's lineage the way Files' inspector does.
- Verified: `cargo test --workspace` passes (Z 13, Promise 16, canvas 73 + 4 ignored) and `cargo clippy --workspace --all-targets` is clean. Release Z and Promise both ran 6 s under a throwaway HOME/XDG_CONFIG_HOME. Not driven by hand, and the view wasn't checked by eye.
Files: crates/zyme-z/*, crates/zyme-app/{ui/canvas.slint,src/lib.rs,Cargo.toml}, crates/zyme-canvas/{src/glue.rs,src/lib.rs,Cargo.toml}, crates/zyme-promise/{src/main.rs,ui/app.slint,Cargo.toml}, build/meta/zyme-desktop/DEBIAN/control, Cargo.lock, apps/z.md, apps/promise.md, components.md

## [66] #108 — zyme-canvas: extract Promise's canvas into a shared crate (2026-10-24)
What: new library `crates/zyme-canvas` 0.1.0 holds Promise's canvas: camera, piece (flatten, below-cache, off-canvas images, kept warps), brush engine (brush/reveal/smudge), warp, scale, rect, the key dispatcher's machinery and Shift from winit (`keys`), the tool kinds and hooks (`tool`), and the gesture state machine (`Canvas<T: Tool, B: Budget<T> = Unlimited>`). Promise 0.9.1 runs on it, behaviour unchanged: it keeps its tools, letters, budgets, blind import, key table, UI and wiring.
Where: PR #112
Choices:
- Budgets go through a trait, `Budget<T>` (`can_use`, `spend`). The canvas holds it as `canvas.budget`, asks it before choosing a tool, before a press and before showing a lattice, and spends at a release that marked. `Unlimited` means no limits. Tools are any `T: Tool` mapped to a `Kind`; `Kind` is a tool set of its own, so Z can do `Canvas::new(&Kind::ALL, Unlimited)`.
- `press` → `Pressed` (Started/NoLayer/Spent/Missed) and `release` → marked: these are the gesture boundaries for [68]'s undo. The status text stays Promise's.
- Keys: a plain `KeyPress`, `Scope<C, A>`, generic `dispatch`, the canvas's own scopes `gesture` (Esc, `[ ]`) and `navigation` (Space, Ctrl, `0`) returning `CanvasKey`, plus `sheet()` rows. Promise's `Action` wraps them as `Action::Canvas`. The winit hook is `keys::follow_winit_shift(window, f)`; the `unstable-winit-030` feature moved to zyme-canvas.
- **Overlays left in Promise's `ui/app.slint`** (ring, lattice, handles, matte, off-canvas images): [67] must share them, most simply as a canvas-view component in zyme-app's `@zyme` library.
- Gesture tests moved to `canvas.rs` over `Kind` with a counting test budget; Promise keeps io/save/budget/key-table tests. `Piece: Default` (Clippy). `zyme-canvas` is in workspace deps with dev `opt-level = 3`. zbuild needs nothing (no `[package.metadata.deb]`).
- Verified: `cargo test --workspace` (canvas 73 + 4 ignored, promise 16), `cargo clippy --workspace --all-targets` clean, warp_timing unchanged, release Promise launched under a throwaway HOME/XDG_CONFIG_HOME. Not driven by hand.
Files: crates/zyme-canvas/*, crates/zyme-promise/{src/main.rs,src/keys.rs,src/tools.rs,ui/app.slint,Cargo.toml}, Cargo.toml, Cargo.lock, apps/promise.md, apps/z.md, components.md

## [64] #101 — Promise: resize handles on the current layer, with Move only (2026-10-24)
What: zyme-promise 0.9.0. While Move is the tool, the current layer shows its bounds (a hairline, light over dark) and eight 10 px handles, a screen-only overlay that follows the camera. A press within 14 screen px of a handle resizes: a corner scales freely and Shift keeps its aspect, an edge scales one axis, the opposite side stays put, clamped to 1–8192 px (no flip). A press elsewhere moves the layer. The drag previews at display scale; the release resamples the press's pixels once at full resolution. Free; Esc puts the layer back byte for byte; a resize ends a kept warp lattice; Save waits for the release.
Where: PR #106
Choices:
- Filter (`scale::resample`, new `src/scale.rs`): separable, premultiplied. An exact area average where an axis shrinks, so it never aliases; Catmull-Rom where it grows, sharp and already the import filter. Colour is clamped to alpha against overshoot and edges extend. The preview draws from `warp::shrink`'s averaged copy, windowed to the view and stretched by `warp::enlarge`, as [58] does.
- Shift comes from `Studio.shift`, read on every pointer move, so a mid-drag change applies at the next move. Edges ignore Shift: Fabric skews there, and there's no skew. Aspect is the pointer's corner projected onto the diagonal.
- `NODE_REACH` was renamed `HANDLE_REACH` and is shared with the warp nodes. The nearest handle wins. The bend is taken out at the press, put back on Esc or a no-change release, and dropped on a real resize. A drag that ends at its start size leaves the pixels untouched. Max side 8192 (the warp's). The cursor shows the handle's resize arrow; Slint works out the hovered handle for that only, and Rust's hit test decides presses.
- Measured (`scale_timing`, release, 24 threads, 1000 × 860 view): 1000 px drag step 4 ms at fit and 8 ms at 1×, release 8–9 ms; 2000 px step 10 / 12 ms, release 25–26 ms; press 1–7 ms. Same as the warp.
- Verified: `cargo test -p zyme-promise` (85 pass; 8 new studio tests, 8 in `scale.rs`), clippy clean. The release build launched under a throwaway HOME/XDG_CONFIG_HOME. Not driven by hand.
- Gaps: release is one late frame on a 2000 px layer; a Shift change mid-drag waits for a move; the preview ignores HiDPI; an import mid-drag would take the resize.
Files: crates/zyme-promise/{src/scale.rs,src/main.rs,src/keys.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/promise.md, components.md

## [63] #103 — Promise: Warp keeps its lattice between drags (2026-10-24)
What: zyme-promise 0.8.0. Each layer keeps its warp in memory (`warp::Bend`, per layer in `Piece`): its pixels before its first warp, the lattice in those pixels' coordinates, and their corner relative to the layer. The next Warp press shows the nodes where the last drag left them. Every drag (the display-scale preview and the full-res release) re-renders from the source through the whole lattice, so drags never compound. Any other change to the pixels ends it; moving the layer and changing its blend keep it. Not saved.
Where: PR #105
Choices:
- One hook: `Piece::repixeled` ends the bend. Brush strokes (`touch_layer`) and a growing Smudge/Blur (`grow_to_canvas`, [62]) already call it, so [64]'s resize only has to call it too. A brush press also calls `unbend`, so a stroke that changes no pixels still ends the lattice.
- The drag takes the bend out (`take_bend`) into `Stroke::Warp { bend, at }`, with `at` the source's canvas corner, and the release keeps it again with `from = (-dx, -dy)`. A drag never copies the source; only the first warp clones the pixels, as before. A flat lattice isn't kept (`Bend::is_flat`). Esc on an unmoved node, and a press away from every node, put the bend back as it was. Node picking moved to `Studio::grab`.
- Tests: `warp_keeps_its_lattice_between_drags` (both bends kept, the second drag starts from the first's nodes, the result equals one render of the source and isn't a warp of a warp, one use per drag), `a_brush_stroke_ends_the_lattice` (each brush), `moving_the_layer_keeps_the_lattice` (with a blend change), `backing_out_of_a_warp_leaves_the_lattice`. With keeping disabled, the first three fail.
- Verified: `cargo test -p zyme-promise` (69 pass), `cargo clippy -p zyme-promise --all-targets` clean. The release build ran under a throwaway HOME/XDG_CONFIG_HOME. Not driven by hand. `warp_timing` is unchanged from [58]: drag step 4–13 ms, release 9–33 ms.
- Gaps: a warped layer holds a second copy of its pixels until something else changes them; the lattice isn't saved.
Files: crates/zyme-promise/{src/warp.rs,src/piece.rs,src/main.rs,Cargo.toml}, Cargo.lock, apps/promise.md

## [62] #102 — Promise: Smudge and Blur reach past the layer's edge, onto the whole canvas (2026-10-24)
What: zyme-promise 0.7.0. At a Smudge or Blur press the current layer grows to cover the union of its rectangle and the canvas (transparent, `x`/`y` shifted; `Piece::grow_to_canvas`, the one place a layer grows, for [63] to hook). At the release it's trimmed to the union of its rectangle at the press and its non-transparent bounding box (`Piece::trim`). Noise and Erase never grow it; one stroke, one use. Blur's effect is made on the grown layer, so edges blur out into the margin.
Where: PR #104
Choices:
- Grows at every Smudge/Blur press, not lazily: lazy would mean rebuilding Blur's effect, mask and `before` mid-stroke. To keep the press within two frames the blur was restructured: three row passes per row in cache, then 32-column strips gathered into their own buffers for the three column passes, rows in bands and strips on up to 16 threads. Blur effect on 1600 × 2000: 117 → 19 ms (banding each pass alone only reached 52 ms: every pass was memory-bound). Release build, 24 threads: Blur press on a 1600 × 2000 layer ~27 ms, on a 1040 × 832 one grown to the canvas ~24 ms; Smudge press 6–9 ms; trim ~3 ms (`grow_timing`, ignored).
- Rows first, then columns, rather than alternating per radius: zero-padded box filters commute; `the_banded_blur_is_the_blur_it_was` holds it within 1 level of the old single-thread code.
- `Piece` remembers which layer index was grown, so the trim hits that layer even if an import lands mid-stroke; growing first trims any grow still pending; an empty layer or one already covering the canvas isn't grown. `Tool::reaches_the_canvas` names Blur and Smudge.
- Tests: smudge carries past the edge (and the trim keeps the press rectangle plus the stroke), blur leaves partly transparent pixels just past an opaque edge, a stroke inside (every brush, on a layer inside the canvas and one hanging off) and Noise/Erase past the edge leave the bounds unchanged, frames and the overhang during and after a growing stroke match the saved flatten. The first two fail with growth off.
- Verified: `cargo test -p zyme-promise` (65 pass), `cargo clippy -p zyme-promise --all-targets` clean, the release build ran under a throwaway HOME/XDG_CONFIG_HOME. Not driven by hand (no input injected into the live desktop).
- Gaps: a save mid-stroke writes the canvas-sized layer (same flatten); a layer hanging off copies its grown image each frame; strokes still stop at the canvas's own edge.
Files: crates/zyme-promise/{src/piece.rs,src/reveal.rs,src/main.rs,src/tools.rs,Cargo.toml}, Cargo.lock, apps/promise.md

## [61] #100 — Promise: Shift sticks, take two (2026-10-24)
What: zyme-promise 0.6.4. The 0.6.3 fix didn't hold on the author's machine. A key logger there showed Slint never delivers Shift's key-up at all on `shift:both_capslock_cancel` (neither Shift nor Caps Lock text: winit's release fails to translate and Slint drops it), while winit's `ModifiersChanged` reported shift=false on every release. `keys::ShiftKey` is now set from `ModifiersChanged` (Slint's `unstable-winit-030`, `on_winit_window_event`, enabled for Promise only) and cleared on focus loss; the key-text tracking and the `key-up` callback are gone.
Where: master
Choices:
- The feature is turned on in Promise's own Cargo.toml, not the workspace, so only Promise depends on an unstable Slint API. Ctrl is left to Slint: the logger shows its key-up arrives.
- Verified by the author by hand (Shift + drag, release, plain drag paints). `cargo test -p zyme-promise` 60 pass, clippy clean.
Files: crates/zyme-promise/{Cargo.toml, src/keys.rs, src/main.rs, ui/app.slint}, apps/promise.md

## [61] #100 — Promise: Shift sticks after a Shift + drag resize (2026-10-24)
What: zyme-promise 0.6.3. Promise keeps its own Shift (`keys::ShiftKey`): down on a Shift/ShiftR key-down, up on a Shift, ShiftR or Caps Lock key-up, up on focus loss (`keys-lost`), starting up. The Shift + drag resize and the dispatcher's `KeyPress.shift` read it; Slint's `modifiers.shift` is no longer read anywhere in Promise.
Where: master (2cddf8a; this entry followed in its own commit)
Choices:
- The tracker is plain Rust in `keys.rs`, held by `Studio`. Every key-down already reaches Rust through `dispatch`, which feeds the tracker first and overwrites `press.shift` (the `.slint` now passes `shift: false`); key-ups reach it through a new `key-up(string)` callback at the top of the FocusScope's `key-released`. `pressed` lost its Shift argument (`pointer_down(x, y, control)`).
- Ctrl/Cmd isn't tracked: under this layout the Ctrl key has Control at every level, so its release still comes as Control and Slint's control clears. Only a layout that put another key on Ctrl's second level would lose it.
- Startup: winit sends synthetic key-downs on focus gain for held keys, and Slint forwards the modifier ones. Launched with Shift down (a Shift keybinding), Slint saw Shift go down and its release as Caps Lock, so Shift stuck from launch: the likely cause of the author's launch report. The tracker takes the same synthetic down and lets go on the Caps Lock up; it starts up.
- Given up: Caps Lock's own key released while Shift is held, or the second Shift of a pair (Caps Lock there), lets go of Shift with a Shift key still down; Slint names keys, not positions.
- Verified: `cargo test -p zyme-promise` (60 pass; new `shift_lets_go_on_its_own_caps_lock_release_and_on_focus_loss` and `a_plain_press_after_a_shift_drag_resize_paints`, which checks Caps Lock up, Shift up and focus loss), `cargo clippy -p zyme-promise --all-targets` clean; the release build launches and runs under a throwaway HOME. Not reproduced by hand: the window opened off the focused workspace with the author's own windows focused, so I didn't inject `wtype`/`ydotool` input into the live desktop.
- Follow-up noted in apps/promise.md §7 Gaps: any Slint app reading `modifiers.shift` (Files' selection) has the same bug; the tracker belongs in `zyme-app`.
Files: crates/zyme-promise/{src/keys.rs,src/main.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/promise.md

## [60] #97 — Promise: several imports cascade instead of stacking (2026-10-24)
What: zyme-promise 0.6.2. An import lands centred unless the layer below is still where its own import put it; then it lands 36 px down and right of that layer's landing centre, wrapping to the centre when the cascade would carry the centre past the canvas edge.
Where: master
Choices:
- "The same place" is the landing slot, not the rectangle: `Piece` keeps one `Landing` (layer index, slot centre, the rectangle it covered). The next import cascades only if that layer is still the top one and still covers exactly that rectangle, so a move, or a warp that changes its bounds, sends the next one back to the centre; painting on it doesn't.
- The offset is from the slot's centre, so pictures of different sizes cascade by their centres. A centred import is placed by `(2 × centre − size) / 2`, the same pixel as before for odd sizes too.
- Wrap: back to the canvas centre when the next centre would be at or past the right or bottom edge (x reaches it first: 22 steps from the centre). New starts a fresh `Piece`, so the cascade resets with it. The camera re-fit on a piece's first import ([55]) is untouched.
- Verified: `cargo test -p zyme-promise` (58 pass, new `imports_cascade_until_one_is_moved`: centre, +36, +72 with mixed sizes, centred after a move, wraps at the edge), `cargo clippy -p zyme-promise --all-targets` clean; release build launches and runs under a throwaway HOME. Not driven by hand in the window.
Files: crates/zyme-promise/{src/piece.rs,Cargo.toml}, Cargo.lock, apps/promise.md

## [59] #96 — Promise: grain that survives the preview (2026-10-24)
What: zyme-promise 0.6.1. Noise lays one ±90 grey offset per 4 × 4 cell of canvas pixels (`reveal::GRAIN_CELL`), still seeded and monochrome, so its amplitude at fit stays within a quarter of 1:1; Noise opens at strength 0.11 (was 0.15).
Where: master
Choices:
- The code already used 2 × 2 cells (not one offset per pixel as the issue said). Box-averaged to the opening window's fit (0.38×), 2 × 2 keeps about 57% of its 1:1 amplitude, 3 × 3 about 71%, 4 × 4 about 78%. The margin is 25% (fit amplitude > 0.75 of 1:1), so 4 × 4 is the smallest cell that passes at 0.38; at 0.45 and 0.5 it keeps more. 3 × 3 (Zyme Draw's, at its ⅓ preview) would need a 30% margin and only just fails it at 0.38.
- Strength 0.15 → 0.11: 0.15 was tuned by how the grain looked at fit, which with 2 × 2 cells was 0.15 × 0.57 ≈ 0.085 of the offset; 0.11 × 0.78 ≈ 0.086 keeps that look on screen, so the saved piece now has the grain you saw instead of more.
- The test (`grain_reads_the_same_at_fit_as_at_1_to_1`) box-downsamples a 600 px mid-grey grain by area weights at 0.38, 0.45 and 0.5 and compares standard deviations; checked that 2 × 2 and 3 × 3 fail it.
- Verified: `cargo test -p zyme-promise` (57 pass), `cargo clippy -p zyme-promise --all-targets` clean. Release build under a throwaway HOME, driven with `wtype`/`ydotool`, checked by screenshots: one Noise stroke on a dark layer read the same at fit (0.51×) and at about 1.05× (screen deviation 2.94 vs 2.95 grey levels over the same patch). Not checked by eye at 0.38× in the window (the test covers it).
- Gaps: the grain is 4 canvas px coarse at 1:1 and beyond, a fixed cell, not one that follows the zoom; the HiDPI factor is ignored, as elsewhere.
Files: crates/zyme-promise/{src/reveal.rs,src/tools.rs,Cargo.toml}, Cargo.lock, apps/promise.md

## [58] #95 — Promise: warp previews at display scale while dragging, full resolution on release (2026-10-24)
What: zyme-promise 0.6.0. A warp drag bends the layer at the press's zoom (capped at 1×), only where the view is, and stands it in the layer. The release bends it once at full resolution, byte for byte the old warp, with one mesh and one set of bounds for both, so there is no settle-pop. The lattice is drawn along the bent surface, and a node takes a press within 14 screen px. Drag step, release build: 1000 px layer 63 → 4 ms at fit and 64 → 8 ms at 1×; 2000 px layer 230 → 10 ms at fit and 225 → 12 ms at 1×.
Where: PR #99
Choices:
- Display scale is `zoom.min(1.0)`, fixed at the press, ignoring the HiDPI factor.
- The preview samples a premultiplied box average of the layer by `floor(1 / scale)`, made at the press (none under 2×).
- The preview is enlarged by nearest pixel into the layer's previous buffer to stand in the layer, so blend modes and the layers above stay right. At 1× the preview is the warp itself. The current layer's overhang image is the small preview (`Piece::repixeled_as`).
- The preview is drawn once a frame, not once a pointer move, and only inside the view (`Camera::seen`, a pixel of margin). This is what brought 2000 px at 1× from 30 to 12 ms. A zoom, fit or resize mid-drag marks it stale and asks for a frame (`Studio::view_moved`).
- The warp is drawn in bands of rows on up to 16 threads, every band taking the triangles in the same order, so it stays byte-identical (`the_full_warp_is_the_warp_it_was` checks against a copy of the old code).
- Measuring showed two shared frame costs beyond the warp: a single-threaded pass onto white, and a 3–5 ms copy of the whole view each frame because Slint holds the last image. The pass now runs in bands, and the view is kept twice and painted in turn, each copy tracking how far behind it is. This helps every gesture, and the output is unchanged (`each_view_shows_the_whole_flatten`). The in-app copy-on-write fell to about 0.3 µs.
- Save and Save As do nothing while a bent warp is held, because the layer holds the preview then.
- The 14 px hit area is read as a radius, divided by the zoom at the press (it was 48 canvas px).
- The guides are two Slint `Path`s (dark 2 px under light 1 px) in canvas pixels, fitted to the canvas, along the mesh's own edges.
- An out-of-scope fix, needed for the guides: with the canvas zoomed past the view, FemtoVG dropped every stroke in the window (borders too, seen on master). I traced it to the crop matte's even-odd hole reaching far past the view; the hole is now held to one pixel past the view.
- Verified: `cargo test -p zyme-promise` (56 pass), `cargo clippy -p zyme-promise --all-targets` clean. Release build under a throwaway HOME, driven with `wtype`/`ydotool`, checked by screenshots: a 1040 px layer at 0.51× drew a frame every 10–14 ms (pointer-paced) with 3–5 ms of work; the shape held on release; the preview showed past the edge; Esc on a grabbed node spent nothing; borders and lattice showed at 0.94×, 2.5× and 8×.
- Gaps: the release costs about 30 ms on a 2000 px layer; the preview ignores HiDPI; a picture imported mid-drag becomes the current layer and the gesture goes on in it (already true of every tool).
Files: crates/zyme-promise/{src/warp.rs,src/main.rs,src/piece.rs,src/camera.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/promise.md

## [57] #94 — Promise: keys — one dispatcher, hovers that name them, a Keys sheet, Esc backs out (2026-10-24)
What: zyme-promise 0.5.2: every key-down goes to one scoped dispatcher in Rust (`src/keys.rs`: an open panel, then the tool, then the window; a scope can decline), Esc backs out one level (closes the sheet or Settings, else abandons a press that hasn't marked, putting back what it moved), the tools, Import, Save, Save As and Keys name their keys on hover, and a modal Keys sheet (Keys button, `?`) lists every binding. Every [55]/[56] binding kept (Space/Ctrl hand, `0`, `[ ]` and Shift, Shift + drag).
Where: master
Choices:
- The dispatcher is plain Rust over a `KeyPress` struct the `.slint` forwards (`dispatch(KeyPress) -> bool`), so the table is unit-tested; key-ups stay in Slint and only drop the hand. Scopes return an `Action`; `Studio::key` applies the studio's part and returns a `Then` for the window (import, save, open/close the sheet, close Settings).
- Mod = Slint's `modifiers.control`, which Slint already maps to Cmd on macOS; `keys::MOD` only names it ("Cmd"/"Ctrl") for hovers and the sheet. Other Mod combinations and every Alt combination decline.
- "A focused text field gets every key": `typing` is `!keys.has-focus` (a key reaching the window's FocusScope while it doesn't hold focus came from a field inside it). Promise has no field yet; checked by hand that keys still dispatch after canvas and button clicks.
- What Esc can abandon: a pan (view back to the press), a Shift + drag resize (size back), a Move (layer back: moving never marks), a Warp press on a node not yet dragged. A brush stamps at its press, so its stroke has marked and Esc leaves it alone. With nothing to back out, Esc declines (does nothing).
- Settings isn't modal: only Esc stops there; the sheet swallows every key but Esc, including Space/Ctrl and Mod+S. `?` doesn't close the sheet (Esc or a click does), as the spec says.
- Hovers: Slint 1.18 has no tooltip, so `ZButton` gained `out property <bool> hovered` (zyme-app 0.3.1) and Promise draws one solid label at the window's top level (above every panel, taking no pointer), set by each control's `changed hovered` and cleared only by the control that set it. No delay. Placed under top-bar buttons (clamped inside the window) and to the right of tool tiles. Save As ("Save As — Ctrl+Shift+S") and Keys ("Keys — ?") got hovers too; Settings and New have no key, so no hover.
- The sheet: a 460 px solid sheet centred over a window-wide TouchArea (a click anywhere closes it; scroll is swallowed); rows come from `keys::sheet()`, built from `Tool::key`/`name`, plus a muted line that New has no key. No scrim (no translucent chrome).
- Tests: the dispatch table (tool letters, Alt and typing never dispatch, Mod+S / Mod+Shift+S, the sheet swallowing and Esc closing it, Esc's order, size keys need a brush, nav keys arm once), `esc_abandons_a_press_that_has_not_marked`, `no_key_spends_a_use` (every bound key × Shift/Mod, every tool, mid-press or not: budgets and pixels unchanged).
- Verified: `cargo test -p zyme-promise` (45 pass), `cargo clippy -p zyme-promise --all-targets` clean. Release build under a throwaway HOME on Hyprland, driven with `wtype`/`ydotool`, checked by screenshots: `?` opens the sheet, `b` swallowed, Esc closes; `b`, `]` `]` (115 → 125), `i` imports; hover labels on Erase and Save; Esc mid-Move puts the layer back and the rest of the drag does nothing; Settings closes on Esc; Ctrl+S opens the save dialog (with `wtype -P Control_L`; `wtype -M ctrl` doesn't reach winit as a held Ctrl).
Files: crates/zyme-promise/{src/keys.rs,src/main.rs,ui/app.slint,Cargo.toml}, crates/zyme-app/{ui/controls.slint,Cargo.toml}, Cargo.lock, apps/promise.md

## [56] #93 — Promise: brush size in screen pixels, 6–300, Shift+drag to resize (2026-10-24)
What: zyme-promise 0.5.1: brush size is in screen pixels, 6–300 for the slider, the keys and the drag; the ring is drawn at that size whatever the zoom, and `Studio::stroke_settings` divides the zoom out once, at the press, so the stroke's footprint is the ring's. `[` / `]` ±5 (Shift ±10); Shift + drag with a brush resizes from the press, the ring held there, spending nothing.
Where: master
Choices:
- Opening sizes: blur 115, noise 115, erase 45, smudge 75 screen px — the old canvas defaults (300, 300, 120, 200) seen at the fit zoom of the opening 1280 × 880 window (about 0.38×), i.e. the footprints the tools were tuned at by using them; Zyme Draw's own (180/180/60/120) would cover more of a 1600 × 2000 page. Reasoning recorded on `Tool::defaults`. Checked by hand at fit: the erase stroke matched its ring.
- Shift + drag only resizes with a brush in hand; with Move or Warp the press is the tool's as before. A navigation key (Space, Ctrl/Cmd) wins over Shift. A resize works even when the tool is spent or there's no layer (it isn't a use). Choosing a tool is ignored mid-resize. Sizes from the drag are rounded to whole pixels, as Zyme Draw's.
- Shift + `[` / `]`: Slint has no physical key codes, so `{` / `}` are matched as well as `[` / `]` with Shift. Steps clamp to 6–300 (from 6, `]` gives 11, not 10).
- Blur's radius stays in canvas pixels; the issue only moves the size.
- `tools::MIN_SIZE`/`MAX_SIZE` hold the range in Rust; the slider and the keys in `app.slint` carry the same two numbers literally (Slint can't import Rust consts).
- Tests: `a_size_is_on_the_screen_whatever_the_zoom` (canvas size halves when the zoom doubles; a dab of Erase clears a run as wide as size ÷ zoom at 1× and 2×), `shift_drag_resizes_and_spends_nothing` (every brush: no stroke, nothing marked or spent, right grows, clamps at 6 and 300, whole sizes).
- Verified: `cargo test -p zyme-promise` (35 pass), `cargo clippy -p zyme-promise --all-targets` clean. Release build under a throwaway HOME on Hyprland, driven with `wtype`/`ydotool`, checked by screenshots: opening size 45, `[`/`]` ±5, held Shift + `]`/`{` ±10, Shift + drag 45→68 with the ring held at the press and Erase still 15, then a stroke at 68 spending one and matching its ring. (ydotool's own Shift key events left Slint seeing Shift as held; `wtype -P Shift_L` behaves, so it's a tool artefact, not the app.)
Files: crates/zyme-promise/{src/main.rs,src/tools.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/promise.md

## [55] #92 — Promise: a camera — pasteboard, zoom to the cursor, Space/Ctrl pan (2026-10-24)
What: zyme-promise 0.5.0: the canvas sits in a dark void under a camera (`src/camera.rs`, plain Rust). Ctrl/Cmd + scroll zooms toward the cursor's screen point (0.1–8×), Space or Ctrl/Cmd + drag pans without reaching a tool or spending a use, a soft clamp keeps 96 px of the canvas in view, and `0`, a resize, New and the first import fit it at 0.9. The whole view takes the pointer. A crop matte (one even-odd `Path`, `rgba(18,18,20,0.62)`, a hairline edge) dims what hangs off the canvas, which stays visible.
Where: PR #98
Choices:
- Off-canvas layers: each layer that hangs off is a Slint `Image` of its own pixels under the opaque canvas image, at its opacity but drawn `Normal` (no paper to blend with out there). It's made when the layer first hangs off and remade after its pixels change (`Piece::repixeled`, from brush strokes and warp). Layers inside the canvas cost nothing; the flatten is unchanged.
- Wheel: Slint's winit backend already turns a mouse line into 60 px and passes trackpad pixels through, so both arrive in one unit (a notch is an 11% step). One event is capped at ±120 px. Slint's sign (positive = away) is negated to match the formula's web sign.
- The pan is measured from the press (origin at press + drag), as Move is, not accumulated per move, so dragging back from the clamp brings the canvas back under the hand. This came out of a by-hand test: `ydotool`'s absolute moves pass through (0,0), and the per-move version piled up the clamp.
- A press with Ctrl/Cmd held pans too, in case the key-down went to another window. Zoom is in logical px per canvas px. Void `#0e0e0f`, hairline `Theme.line`. The canvas is drawn smooth at every zoom. The macOS context-menu rule doesn't apply (Promise has no context menu).
- Tests: camera (zoom keeps the cursor's point still; the clamp holds at every zoom and pan extreme; the zoom range; fit; resize re-fits; the hand stays armed until both keys are up, and dropping focus disarms), `a_pan_never_spends_a_use` (every tool, armed by Space, by Ctrl, and by Ctrl held at the press), `a_stroke_can_start_off_the_canvas`, `only_layers_that_hang_off_the_canvas_show_past_it`.
- Verified: `cargo test -p zyme-promise` (33 pass), `cargo clippy -p zyme-promise --all-targets` clean. Release build run under a throwaway HOME and driven with `wtype`/`ydotool` on Hyprland, checked by screenshots: centred fit, import, a layer moved past the edge showing dimmed, Ctrl+wheel zooming to the cursor, Space+drag panning with Erase selected and spending nothing, an Erase stroke started in the void.
- Gaps: blend modes aren't applied off the canvas; a stroke on a layer that hangs off copies the whole layer into its image each frame; brush size stays in canvas px ([56]).
Files: crates/zyme-promise/{src/camera.rs,src/main.rs,src/piece.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/promise.md, components.md

## [54] #90 — Build for arm64: packages and a live ISO that boots on Apple Silicon (2026-10-23)
What: `ZARCH=arm64 build/zbuild [iso]` builds every packaged crate in an arm64 trixie container (`--platform linux/arm64`, image `zyme-build:trixie-arm64`, `target/debian-arm64`, emulated by qemu-user here) into the same flat `dist/repo`, and a UEFI-only live ISO (`--architecture arm64 --linux-flavours arm64 --bootloaders grub-efi`, scratch tree `target/live-arm64`) → `dist/zyme-os-DATE-arm64.iso`. No switch = amd64 as before, except that its ISO is now `zyme-os-DATE-amd64.iso`. `zbuild iso` copies only `_<arch>.deb` and `_all.deb`. `zvm live` skips `-arm64` ISOs.
Where: PR #91
Choices:
- Switch: the `ZARCH` environment variable (like `ZVM_*`), validated to amd64/arm64. amd64 keeps its image tag, target dir and `target/live`, so its caches carry over; arm64 appends `-arm64` to each.
- amd64 ISO renamed `zyme-os-DATE-amd64.iso`. `zvm live` picks the newest `dist/zyme-os-*.iso` not ending `-arm64.iso`, so older ISOs named without an architecture are still picked.
- Per-architecture live-build config: one `auto/config`, a `case` on `ZARCH` (passed into the container by zbuild); amd64 keeps live-build's defaults (only `--architecture amd64` made explicit). The Containerfile picks boot loader tools by `dpkg --print-architecture` (arm64: `grub-efi-arm64-bin`). The shared GRUB `config.cfg` loads `efi_uga`, `video_bochs`, `video_cirrus` and `play` only when `grub_cpu` is x86 (arm64-efi GRUB has none of them). `isolinux/` is simply unused on arm64.
- No concessions for the emulated build (default jobs, no timeouts). Times on the Ryzen 9 3900X: arm64 image + all 7 packages from scratch 55m40s (Brush Designer first, 17 min; Files 12.5; Promise 5.5; shell 4); arm64 ISO with packages built 47m38s; amd64 ISO 7m25s (4m11s on rebuild).
- Shared `zyme-cargo-registry` volume across architectures (registry sources are architecture-independent).
- Verified: amd64 ISO installs the same 467 package names as the previous build (versions differ only in libbrotli1, a Debian security update, and zyme-promise 0.4.2 from master); it boots under KVM to the session with the GRUB menu and its 3 s timeout. arm64: 7 `_arm64.deb`s (aarch64 ELF), `Packages` indexes both. The arm64 ISO (465 packages; differs from amd64 only in microcode/firmware, `raspi-firmware` included) boots under `qemu-system-aarch64 -machine virt`, TCG, AAVMF, `virtio-gpu-pci`: session ~2.5 min after power-on, serial `zyme login:` on ttyAMA0, screendumps of the desktop, Hello and Files drawing. With `virtio-gpu-gl-pci` + `egl-headless` (virgl, as UTM): `eglinfo` shows virgl GL 4.2/GLES 3.2, Wayfire and the panels run, Hello and Files open (grim capture; screendump has no surface under virgl). Hello lists `Vulkan · llvmpipe` and `Gl · virgl`, the amd64 VM's setup exactly, so no `zyme-app` renderer change. Evidence in `vm/images/arm64-*` (gitignored).
- UTM settings in `core/distro.md` §7 follow UTM's Linux defaults and the virgl test; not tried on a Mac.
Files: build/zbuild, build/Containerfile, build/live/auto/config, build/live/config/bootloaders/grub-pc/config.cfg, vm/zvm, vm/README.md, core/distro.md, CONTEXT.md, components.md, decisions-log.md

## [53] #87 — Promise: cache the layers below the current one during a gesture (2026-10-23)
What: zyme-format 0.2.2 adds `composite_area(layers, canvas, area)`: a run of layers composited onto what the canvas holds, through `flatten_area`'s own bands and threads (both are now `paint_area`, with or without the clear). zyme-promise 0.4.2: a press that starts a gesture (Move, every brush, Warp on a node) flattens the layers under the current one into `below`, a canvas-sized buffer; each frame copies `below` into the changed area and composites from the current layer up. Dropped at release, New (a new `Piece`), an import, another layer chosen, a blend mode set.
Where: PR #89
Choices:
- Timings, release, the `#[ignore]`d `piece::tests::timing` (kept): 4 and 8 layers of 1040×832, alpha 200, opacity 0.8 above the first, Normal/Multiply/Screen/Darken in turn, moved a pixel a frame. Flatten step: 4 layers top 3.8 → 1.7 ms, middle 3.8 → 2.8 ms; 8 layers top 8.1 → 1.7 ms, middle 8.1 → 4.9 ms. Whole frame (flatten + onto white + `Image`): 4 top 7.5–8.0 → 5.0–5.8 ms, 4 middle 6.2–8.0 → 6.7–7.2 ms (no gain: the copy eats what two layers save), 8 top 12.4–12.6 → 4.2–5.7 ms, 8 middle 11.4–12.4 → 7.3–8.8 ms. The press's hold costs 2.3–7.8 ms once.
- What's left per frame (release): the onto-white loop ~2 ms over 1042×832; the copy-on-write of `view` when the last `Image` is still held (as Slint holds it) adds 2–5 ms (frame 5.0 → 7.7–8.5 ms top, 7.3 → 10.9–14.6 ms 8-layer middle); the texture upload of the new 1600×2000 `Image` isn't measurable without the renderer and wasn't measured. In a dev build (`cargo run`) the app crate is opt-level 0: onto white is 37 ms and the copy-on-write ~150 ms (frame with the image held ~195–200 ms), so a dev build drags slowly whatever the flatten does. No follow-up issue opened.
- `below` is allocated at the first gesture of a piece and refilled after that (cleared, then composited only over the union of the lower layers' rectangles, so the band split has work in every band: whole-canvas compositing made the hold 16.7 ms for 8 layers). New makes a new `Piece`, so it drops the buffer too; the next piece allocates it again at its first gesture.
- `current` is now private behind `current()` and `choose()`, and the blend change moved into `Piece::set_blend`, so nothing can change the stack under `below` without dropping it. A redraw also uses `below` only while it was held for the current layer, as a second guard. The blend change drops it although the current layer's mode doesn't change the layers under it, as the issue says.
- `redraw` is split into `flatten` and `paint_view` (behaviour unchanged) so the timing can time each step.
- Tests: zyme-format `below_and_above_composite_as_the_whole_does` (121 documents, the banded 700×500 one included, split at every point, below flattened, the rest composited over a noisy canvas, against the per-pixel reference, inside and outside the area; a mutation that clears in `composite_area` fails it). zyme-promise `frames_from_the_layers_below_are_the_whole_flatten` (five noisy layers in every blend mode with partial opacities; bottom, middle and top layer; every tool; after every frame `flat` equals `flatten` of the whole document; the hold ends at release, a blend change, an import, another layer; compositing from one layer too high fails it).
- Verified: workspace build and Clippy (all targets) clean; tests pass for zyme-format, zyme-promise, zyme-thumbs and zyme-files. Started zyme-promise 5 s under a throwaway HOME/XDG dirs: no errors. Not dragged by hand.
Files: crates/zyme-format/{src/lib.rs,Cargo.toml}, crates/zyme-promise/{src/piece.rs,src/main.rs,Cargo.toml}, Cargo.lock, core/file-format.md, apps/promise.md

## [52] #86 — zyme-format: fast flatten (row slices, fast paths), byte-identical output (2026-10-23)
What: zyme-format 0.2.1: `flatten_area` clears with `fill` per row and composites row slices (`as_chunks::<4>`) through a per-layer `Paint` (opacity, a source-alpha → alpha byte table, which shortcuts apply), with the blend mode matched once per layer so each mode gets its own inlined loop. Shortcuts: source alpha 0 → the backdrop; alpha 255 at opacity 1 in `Normal` → copy; empty backdrop → the source's colour with the table's alpha. `byte` rounds without `f32::round`'s libm call. Areas of more than 64K pixels per band split into bands of rows on up to 8 threads (`std::thread::scope`). Output is unchanged.
Where: PR #88
Choices:
- Timings, release, [51]'s case (4 layers of 1040×832 at (280,584) on 1600×2000, area 280,584 1043×834), the `#[ignore]`d `timing` test, kept for re-measuring: fully opaque `Normal` 72 ms → 3.5 ms on one thread → 0.7–1.1 ms on 8; partial alpha (200, opacity 0.8 above the first layer, Normal/Multiply/Screen/Darken) 76 ms → 26 ms on one thread → 3.7–6.6 ms on 8. One thread stayed above the issue's ~10 ms for the general path, so the threads went in.
- The empty-backdrop shortcut runs only from opacity 1e-30 up: below it `alpha_s · cs` goes subnormal and `(alpha_s · cs) / alpha_s` no longer rounds back to the source byte (1e-45 shows it; the tests caught a looser guard). The copy shortcut stays `Normal`-only (the tests caught it in other modes too).
- `byte` is now `(f64::from(v.clamp(0, 1) · 255) + 0.5) as u8`: adding a half in f64 is exact for every f32 up to 255, so it equals `round`. Checked against the old `byte` on every f32 from 0 to 1 plus the ends, NaN and infinities. It was the larger half of the general path's cost (`roundf` is a call on baseline x86-64). An all-f32 version (truncate, compare the fraction) was slower and dropped.
- `unit` is a `const fn` and a 256-entry `static UNIT` table holds the same values. The general path's sum keeps the old operation order (`(1 − alpha_s) · alpha_b` and `1 − alpha_b` hoisted per pixel, same values), so no reassociation.
- Threads: `available_parallelism` capped at 8 (memory-bound past that). A band is at least 64K pixels, so brush dabs and thumbnails stay on the calling thread. zyme-thumbs' up-to-4 workers can each fan out; left as is. `onto_white` (export only, not in the flatten path) is unchanged.
- Old path kept in the tests as `flatten_area_reference`/`blend_pixel`/`byte_reference`. Tests: `the_shortcuts_give_the_same_bytes` (every source byte and alpha onto empty backdrops, and every opaque source byte onto ~9K backdrops, in all five modes and 9 edge opacities: 0, 1e-45, 9.9e-31, 1e-30, 1e-6, 0.5, 0.73, 0.999, 1), `flatten_matches_the_per_pixel_reference` (200 seeded-random documents: all modes, edge alphas 0/1/254/255, edge opacities, layers clipping on every side, hidden layers, whole and random areas over noisy canvases), `bands_flatten_as_one` (700×500, split into bands), `byte_rounds_as_round_did`. No new dependencies, no `unsafe`.
- Verified: workspace build and Clippy (all targets) clean; tests pass for zyme-format, zyme-promise, zyme-thumbs and zyme-files. Started zyme-promise 5 s under a throwaway HOME/XDG dirs: no errors. Not dragged by hand.
Files: crates/zyme-format/{src/lib.rs,Cargo.toml}, Cargo.lock, core/file-format.md

## [51] #85 — Promise: redraw once per frame while dragging, not once per pointer event (2026-10-23)
What: zyme-promise 0.4.1: a pointer move only moves the layer or stamps (`Studio::moved`), then asks for one frame on the next turn of the event loop (`Timer::single_shot(Duration::ZERO)`); moves arriving before it just go further and the frame flattens once, at the last position. Move, brushes and Warp alike. The workspace's dev profile builds every dependency, and `zyme-format`, at opt-level 3.
Where: master
Choices:
- The "frame due" flag lives in `Studio` (`frame_due`) so the test drives the same `moved`/`frame` methods the window does. `ask_frame` takes the borrow only when it fires, with `try_borrow_mut`; if a handler holds it, it waits another turn. Warp's nodes are set in the frame too, not per move. Press and release still redraw at once, as before; a frame left pending after release finds nothing dirty.
- Test brush is Erase, not Blur: blur on the test's flat grey layer changes nothing and marks nothing.
- Clean dev build of the workspace: 64 s before, 172 s after (fresh target dirs, same machine). It is a one-off: deps are cached afterwards, and the app crates still build at opt-level 0 (an incremental zyme-promise build took 6 s). A debug `Piece::redraw` of four 1040×832 layers after one Move step went from the issue's 740 ms to 116 ms (throwaway test, not kept); the onto-white loop is still in the debug-built app crate.
- Verified: zyme-promise tests (new: `several_moves_between_frames_flatten_once`, five moves ask for exactly one frame, which draws once and leaves nothing, for Move, Erase and Warp) and workspace Clippy (all targets) clean. Started zyme-promise 5 s under a throwaway HOME/XDG dirs: no errors. Not dragged by hand.
Files: crates/zyme-promise/{src/main.rs,Cargo.toml}, Cargo.toml, Cargo.lock

## — Make ~/Zyme/Default at login (2026-10-23)
What: zyme-session 0.1.10 makes `~/Zyme/Default` at login (it made only `~/Zyme`), and zyme-files 0.14.1 makes it when it starts browsing (macOS and Windows have no session). Default is there before any app opens, so pictures can go in first. Each app still makes its own `<slug>_output` when it first opens.
Where: master (direct request, no issue)
Choices: both use `zyme_io::default_input()`. Verified: Clippy and tests clean. zyme-files under a throwaway HOME made `~/Zyme/Default`. The session itself was not run.
Files: crates/zyme-session/{src/main.rs,Cargo.toml}, crates/zyme-files/{src/main.rs,Cargo.toml}, components.md

## [47] #74 — Retire zyme-library: Files is the one app for folders (2026-10-23)
What: `crates/zyme-library` (crate, package, `.desktop` entry) is gone and `zyme-desktop` 0.3.0 no longer depends on it. zyme-files 0.14.0: `Zyme` heads the places above Home and browsing with no path opens on `~/Zyme`. zyme-shell 0.9.0: the desktop's top-left launcher is labelled Files, uses Files' glyph and opens `zyme-files ~/Zyme`.
Where: PR #82
Choices:
- Nothing in the library still needed moving. `tags`, `provenance`, `lineage` and `pull` were already in `zyme_files`. Its `folders.rs` (the `library.json` folder list: added/hidden folders, last folder, cell size) went with it, since Files browses any folder and keeps its own settings. Lineage links resolve through `zyme_files::lineage` as in [43]: in the open folder, then in `~/Zyme`'s folders. The library's added folders outside `~/Zyme` are no longer roots for that search.
- Launcher glyph: `Fi`, from `zyme-files.desktop`'s `X-Zyme-Glyph`. Layout key: it stays `"library"`, so no migration and an already-placed launcher keeps its cell. The old `"pool"` key is still read. Rust names were renamed to `Item::Launcher`, `Open::Launcher`, `launcher_selected` and `desktop-launcher-selected`.
- The launcher passes `~/Zyme` (from `zyme_io::home()`, a new zyme-shell dependency) as an explicit path. That way it lands on `~/Zyme` even when a split is remembered (in the active pane). A plain `zyme-files` with a remembered split still restores both panes. With no split it opens on `~/Zyme`.
- Files makes `~/Zyme` at start when browsing (not in `--pick`/`--save`), as the library did. The `Zyme` place appears only when the folder exists, and the pickers get it too. `places()` now takes the `~/Zyme` path so it can be tested.
- Comments that said "the library" in the present tense were updated across zyme-files, zyme-io, zyme-session, zyme-thumbs, zyme-promise and zyme-connections (comments only, no version bumps). The tag file keeps its name `.zyme-library.json`.
- Verified: workspace build, tests and Clippy (all targets) are clean. New test: `zyme_heads_the_places_and_browsing_starts_there`. zyme-files ran 5 s and zyme-shell 5 s under a throwaway HOME/XDG, with no errors and `~/Zyme` made there. `--pick` ran 3 s and made nothing. `build/zbuild` and `build/zbuild iso` both succeeded. The first ISO still installed zyme-library 0.10.0 and zyme-pool, because live-build installs every `.deb` in `packages.chroot` and `dist/repo` keeps old and retired packages. `zbuild iso` now copies only the current version of each package the tree builds (`core/distro.md`). After rebuilding, the image installs only zyme-terminal, -brush-designer, -hello, -connections, -promise, -shell, -session, -files and -desktop. No screenshots taken. The VM was not booted.
Files: crates/zyme-library (removed), build/zbuild, core/distro.md, crates/zyme-files/{src/main.rs,Cargo.toml}, crates/zyme-shell/{src/main.rs,src/desktop.rs,src/arrange.rs,ui/*.slint,Cargo.toml}, build/meta/zyme-desktop/DEBIAN/control, Cargo.lock, apps/{library,connections,promise}.md, components.md, CONTEXT.md, decisions-log.md

## [46] #73 — Files: input/output badges, "Use as…" menus, outside folders in the sidebar (2026-10-23)
What: zyme-files 0.13.0 is a view onto `io.json`: `in`/`out` badges (the library's, hover lists the apps) on your own folders in list and grid and on sidebar rows; "Use as input/output for ▸" in a folder's menu and as the inspector's buttons with nothing selected, writing one field through `Watch::set`; ELSEWHERE under the places lists the `io.json` folders outside `~/Zyme`. Followed on the 1 s tick; not in the pickers.
Where: PR #81
Choices:
- New bin module `src/roles.rs` (`Roles`: `Watch`, home, `~/Zyme`), shared `Rc<RefCell>` by `Panes` and browsing panes like `Tagged`; `app_name` copied from the library. A change to `io.json` (tick or menu) marks every pane stale so rows and places are rebuilt with badges.
- Section heading ELSEWHERE, between the places and TAGS, hidden when empty; rows named by the folder's own name, no drops. Grid badges in the picture area's top right corner. Place badges show wherever the place is; listing badges only in your own folders (under home, outside hidden folders).
- Menu target: one selected folder, or with nothing selected (empty space) the open folder; a separate `own-items` list so the entries appear only there. Inspector: an APPS section (roles, or "No app's input or output.", then **use as input ▸** / **use as output ▸**).
- Badges under a row's own touch area (grid cells, sidebar rows) are lit from the row's pointer position, exposed by `Selectable`, so presses and drags stay the row's; list badges sit past the name's grip and pass presses to the row. The tip is the library's overlay (`tip-text`, an out property for tests).
- Verified: workspace build, tests, Clippy (all targets) clean. New tests: Default's `in` badge (grid and list, hover tip via pointer events), inspector roles, app lists, Use as input ▸ Promise on `~/Desktop/refs` (badge moves, only the input written, ELSEWHERE row), refused input, ELSEWHERE opens its folder, tick following an outside change; none in hidden folders, outside home, tag views, pickers. Started zyme-files 5 s and `--pick` 3 s under a throwaway HOME/XDG with an io.json: no errors, io.json untouched. No screenshots; Connections not opened (same file via `Watch`).
Files: crates/zyme-files/{src/roles.rs,src/main.rs,ui/app.slint,Cargo.toml}, Cargo.lock, components.md, decisions-log.md

## [45] #72 — Files: Pull from the server in the inspector (2026-10-23)
What: The library's `pull` module moved into the `zyme-files` lib crate; Files' inspector, with nothing selected in your own folders, offers Pull (number 50, 1–500, and **pull**): the library's behaviour unchanged, with progress, Cancel keeping what arrived, one at a time, going on into the folder it started on ("into <folder>"). Never in the pickers.
Where: PR #80
Choices:
- `zyme_files::pull` (`git mv`) behind a default-on `pull` feature carrying `ureq`/`fastrand`; zyme-shell 0.8.2 depends with `default-features = false`, so the desktop links no HTTP client. Its local test server is `pull::test_server` (`#[doc(hidden)]`, always compiled) so the library's and Files' tests share it. zyme-files 0.11.0 → 0.12.0, zyme-library 0.10.1 → 0.10.2 (drops its own `ureq`/`fastrand`).
- New bin module `src/pulling.rs` (`Pull`, held by `Panes`): provenance written through the window's `Tagged` (fresh, `fetched`, save, `saved`); each landed picture makes every pane on its folder follow the disk at once. The event channel is given only when browsing.
- Layout: the inspector's footer (HRule, PULL, a 48px mono field and `pull`; `cancel` while running; a status line, muted, alarm hue on failure, "New pictures from the server, into this folder." before any pull). Shown while a pull runs wherever the active pane is (with a selection, in a tag view, elsewhere) so it can always be seen and cancelled. Wording is the library's; "into <folder>" uses the folder's own name. Failures also go to the bottom bar's error and stderr.
- Verified: workspace build, tests, Clippy (all targets) clean; lib builds without default features. Pull's tests carried over; new Files tests: pull 20 then 4 of 20 (one already in a subfolder), range and bad input, a 500 pull going on after navigating away and cancelled keeping what arrived, not offered outside home / hidden folders / tag views / pickers. Started zyme-files 5 s and `--pick` 3 s under a throwaway HOME/XDG dirs: no errors. The ignored real-server test didn't finish in 2 min (network), so not exercised against the real server. No screenshots.
Files: crates/zyme-files/{src/pull.rs,src/pulling.rs,src/main.rs,src/lib.rs,ui/app.slint,Cargo.toml}, crates/zyme-library/{src/main.rs,Cargo.toml}, crates/zyme-shell/Cargo.toml, Cargo.lock, components.md, decisions-log.md

## [44] #71 — Files: TAGS in the sidebar, tag views across ~/Zyme (2026-10-23)
What: zyme-files lists every tag in `~/Zyme`'s tree under the places (TAGS, with counts of existing pictures, followed once a second); a tag opens a tag view of its pictures from every folder in the media grid, with the large view and the inspector ("show in folder"), and no new folder, paste or drops.
Where: PR #79
Choices:
- New bin module `src/tagged.rs` (`Tagged`, shared `Rc<RefCell>` by the panes and the inspector): walks `~/Zyme` breadth first by name, outside hidden folders and bundles, links not followed (as the inspector's walk; the library followed them), capped at 2000; re-reads a tag file only when its time or size changed; folders outside the tree that the inspector tags in are read into a separate index, not listed. The inspector's lineage roots reuse the walk. zyme-files 0.10.0 → 0.11.0.
- Tag row: the place row with its count at the right (mono, muted), as the library's SideRow; places and tags scroll together in one Flickable. Order: the library's (`tags::Index::listed`, alphabetical, first spelling by folder path).
- Tag view: `Location::Tag` / `Browser::tag`, in back/forward history; always a grid, its view not remembered; in list view SIZE becomes FOLDER (sorting by it sorts by folder). Not a folder: no new folder, paste, up, or drops into its space or path (`Browser::takes_drops`); rename, trash, copy/cut and dragging out stay. Follows the disk by comparing the gathered paths and their modified times. A split pane in a tag view is remembered as its last folder.
- Inspector: tags read/written per picture's own folder through `Tagged`, so a multi-folder selection works; a typed tag takes its spelling from `~/Zyme`'s tree first. "Show in folder": a button under the details plus a FOLDER detail row, for one selected item in a tag view; opens its folder in the active pane with it selected. With nothing selected in a tag view: "TAG", the tag, "N pictures".
- The tick's tags are followed only when browsing (`Panes::follow_tags`, set in `run`), so tests never walk the real home.
- Verified: workspace build, tests, Clippy (all targets) clean. New tests: two folders tagged in the inspector → TAGS "Paper 2", the tag view showing both (path, marked row, hidden folder ignored, no new folder/paste/drops, large view stepping across folders, untag in view, tick following, show in folder, back); pickers have none; `tagged` walk/count/elsewhere/unreadable. Started zyme-files 5 s and `--pick` 3 s under a throwaway HOME/XDG dirs with two tagged folders: no errors. No screenshots; not clicked through by hand; not run in the VM or ISO.
Files: crates/zyme-files/{src/tagged.rs,src/inspector.rs,src/main.rs,ui/app.slint,Cargo.toml}, Cargo.lock, components.md, decisions-log.md

## [43] #70 — Files: the inspector panel (tags, lineage, fetched from) (2026-10-23)
What: zyme-files gets the inspector, a right-hand column (the `info` button, I) shown by default inside `~/Zyme`: the selected pictures' tags (edited for all at once) and one picture's lineage and "fetched from" in your own folders, plain name/kind/size/modified elsewhere, the folder's name and picture count with nothing selected. The library's `tags`, `provenance` and `lineage` moved into the `zyme-files` library crate, one copy for both.
Where: PR #78
Choices:
- Moved modules live in the `zyme-files` lib crate (`zyme_files::{tags, provenance, lineage}`, `git mv`, unchanged but for doc lines); zyme-files gains a `zyme-format` dependency, zyme-library drops its own. zyme-files 0.9.0 → 0.10.0, zyme-library 0.10.0 → 0.10.1.
- "Your own folders": the open folder is under `dirs::home_dir()` and no part of the path past home starts with `.` (`inspector::own_folder`); never the trash. Pictures are what `zyme-thumbs` thumbnails (the library's definition), so a selection's folders and other files are left untagged and a selection of no pictures gets plain details.
- Panel: 280px (the library's), after the panes with a hairline; the library's TagLine, StepRow and Picture copied into Files' slint (retired with the library in [47]); a Detail row (label + mono value) for kind/size/modified. One picture shows its thumbnail (180px, a `zyme-thumbs` size sharp at it, the grid's standing in) and LINEAGE; a multi-selection shows "N SELECTED", the count and total size, and tags with "2 of 5".
- Visibility: `Option<bool>` in the inspector; until toggled it follows the active pane (inside `~/Zyme` and not in the trash), once toggled it holds for the session, not saved to `files.json`. I (no Ctrl/Alt) toggles only when no field has the keys. Never while picking or saving (no button, I ignored).
- Tags: only the open folder's tag file is held, read again when its modification time changes (so the library's edits show at the next action); a typed tag takes the folder's existing spelling. Cross-folder spelling waits for [44]'s TAGS section.
- Lineage: worked out when the one selected picture changes and again after a pane re-reads the disk; server URLs resolved in the open folder, then `~/Zyme` and its folders (breadth first, no hidden folders or bundles, capped at 2000 as the library was), walked only for a `.zyme`.
- Inspector thumbnails come from its own `Thumbnailer` on the panes' channel; asked once per set of wanted paths, so an action doesn't restart them.
- Verified: workspace build, tests, Clippy (all targets) clean. New tests: shown inside `~/Zyme`, following the active pane in split view, I hiding it for the session, I typed into the filter, hidden elsewhere and in the pickers; tagging one and a multi-selection (spelling, partial counts, only pictures, untag all removes the file, a bad tag said), a piece's MADE FROM, a pulled picture's FETCHED FROM, tags kept with `fetched`, a tag file changed elsewhere; plain details outside home and in a hidden folder, nothing written there; `own_folder`. Started zyme-files 5 s on `~/Zyme/pics` (5 pictures, a tag file) and zyme-library 4 s under a throwaway HOME/XDG dirs: no errors, the tag file untouched. No screenshots; not clicked through by hand; not run in the VM or ISO.
Files: crates/zyme-files/{src/inspector.rs,src/main.rs,src/lib.rs,src/tags.rs,src/lineage.rs,src/provenance.rs,ui/app.slint,Cargo.toml}, crates/zyme-library/{src/main.rs,Cargo.toml}, Cargo.lock, components.md, decisions-log.md

## [42] #69 — Files: the media grid, a large view with arrow keys, list or grid per folder (2026-10-23)
What: zyme-files' grid becomes the library's media grid (SIZE slider 64–512px, sharp-size thumbnails, rows only for what's on screen and a screen either side); Space or a double-click shows a picture large over its pane, Left/Right step through the folder's pictures; list or grid remembered per folder in `files.json`.
Where: PR #77
Choices:
- Slider bottom right after the action buttons (as the library), grid view only, not while picking or saving; one size for all folders, written on exit (and with the next action), not per step. Default 120 (Files' old 132px cells), library cell geometry (size+12 by size+34, padding 6).
- On-screen-only rows in the list too (one code path): `Browser::visible`/`cells`, Pane reports `on-screen(first, end)` from `visible-first`/`visible-end`; rows carry `first`/`total` in `PaneState`, row `i` is item `first + i`. A report made while the panes are borrowed is kept in `Ctx::on_screen` and applied at the next action.
- Large view: an overlay over its pane (fills that pane in split view), copied from the library rather than shared (retired in [47]); thumbnail stands in while it's read; unreadable: "can't show NAME", closes; takes every key while open; 100% = one picture pixel per device pixel; not in the trash. Enter stays the same as a double-click, so it opens pictures large too.
- Per-folder views: `views` map in `files.json`, written only when a folder's view is switched; shared by both panes; not pruned or followed through renames. The trash always opens as a list, its toggle not remembered. Pickers keep the old carry-over behaviour and no slider or large view.
- zyme-files 0.8.0 → 0.9.0. Test `sweep` now advances mock time first, so a sweep right after a click isn't a double-click (which now opened the large view).
- Measured (ignored test `five_thousand_pictures_scroll_on_qt`, Qt offscreen, release): 5000 1024x768 PNGs open in 34 ms; scrolling top to bottom a wheel step per 16 ms, tick work median 0.36 ms (max 4.1 ms) at size 120, 1.9 ms (max 10.9 ms) at size 64 with rows remade every tick; no tick spaced over 33 ms.
- Verified: workspace build, tests, Clippy (all targets) clean. Started zyme-files 5 s under a throwaway HOME/XDG dirs on `~/Zyme/pics` (30 pictures): no errors, 30 thumbnails made (opened as a grid). No screenshots; not run in the VM or ISO.
Files: crates/zyme-files/{src/main.rs,ui/app.slint,Cargo.toml}, Cargo.lock, components.md, decisions-log.md

## [41] #68 — Files: box selection in list and grid (2026-10-23)
What: In zyme-files a press on empty space and a drag draws a box that selects what it touches, live, in list and grid; Ctrl adds; the listing scrolls while the box is held past its top or bottom; a press on an item still drags it.
Where: PR #76
Choices:
- List view start: below the rows and a row's blank part past its name. A row now takes presses only on its icon and name (`Selectable.grip`: padding + icon + the name's drawn width + 8px); its DropArea stays the whole row. A click (no drag) on a blank part is a click on that row (with Ctrl/Shift as given), a double-click there opens it, a right-click there is the row's menu, and hover still lights the whole row (`Selectable.hover`, from the pane's backdrop). Matches Explorer/Dolphin details views.
- Hit test in Slint (as the desktop's band): the window reports the columns and lines touched (`band(c0, r0, c1, r1, columns)`, columns 1 in the list); `Browser::band` selects those, plus `band_base` (the selection at the press). Shift at the press adds too, as Ctrl does, so a Shift-click on a row's blank part still extends from the anchor.
- A press on empty space clears at once (unless Ctrl/Shift), as the desktop's band does; release without a drag (2px, the desktop's threshold) keeps that.
- Box style: the desktop's: hairline ink border over `Theme.wash`, drawn inside the listing so it scrolls with it.
- Autoscroll: a 16 ms timer while the pointer is past the view's top or bottom; step 0.3 x the distance past, clamped to 2..32 px per tick.
- Picking and saving: no box at all (every pick mode chooses one thing); a press on empty space still clears, a row's blank part still picks. Not while the rename/new-folder strip is open. Split view: the press makes its pane active first, so the box acts there.
- zyme-files 0.7.1 → 0.8.0. Test helpers now press list rows on their name (`grip`), not their middle, which is blank space now.
- Verified: workspace build, tests, Clippy (all targets) clean. New tests: list box from below and from blank parts, Ctrl adding, click on a blank part, click below clearing, a boxed selection dragging whole, the grid's column/line hit test, a cell still dragging, no box while a name is asked for or picking, split view, autoscroll to the 60th row under mock time. Started zyme-files for 4 s under a throwaway HOME/XDG dirs: ran without errors. No screenshots; not dragged by hand; not run in the VM or ISO.
Files: crates/zyme-files/{ui/app.slint,src/main.rs,Cargo.toml}, Cargo.lock, components.md

## [40] #66 — Connections: a view-only node graph of apps and their input/output folders (2026-10-22)
What: New app `zyme-connections` (from `zbuild new connections`, in `zyme-desktop`) draws `io.json` as a node graph: a node per app and per folder, hairline cubic wires, laid out left to right by the longest path, nodes dragged and kept in `<config>/zyme/connections.json`, Re-arrange, empty-space pan, followed through `Watch` on a 1 s tick.
Where: PR #67
Choices:
- Modules: `graph.rs` (model: `NodeKey` App(slug)/Folder(path), `Node` with `inlet`/`outlet`/`missing`, `Port`/`Side`, `Wire { from, to, app, role }`), `layout.rs` (columns, places, wire curves), `positions.rs` (the settings file), `main.rs` (models, pointer, tick). Ports are a `Port` component with its own TouchArea reporting `port-pressed(index, right)`; nothing handles it yet.
- Layout: longest path over a DFS that drops back edges (walk starts: unfed nodes, then folders before apps, then the rest, each in graph order) so a cycle never hangs; an app with no input sits in the apps' column (column 1) so apps and folders keep separate columns; columns shifted so the first is 0. Within a column: average row of wired nodes in earlier columns (none: last), ties by graph order (apps by slug, then folders by path). Even rows, each column centred on the tallest.
- Sizes: nodes 184 x 52px for both kinds, columns 280px apart, rows 84px, 40px margin. App nodes on `Theme.wash`, title `text-md`; folder nodes on ground, name `text-base`, path mono `text-xs` muted shortened with `~` (as Promise does). Hairline `Theme.line` border, ink while pressed. Ports: 9px hollow circles, hairline ink, half over the edge. Wires `Theme.muted` hairline, each a `Path` in its own box (viewbox = box), pull = max(48px, half the horizontal gap).
- Missing folders (border, text, ports in `Theme.alarm`) are re-checked each tick, not only when `io.json` changes.
- `connections.json`: `{"apps": {slug: [x, y]}, "folders": {path: [x, y]}}`, whole pixels, written beside and renamed (as `library.json`), only when a let-go node actually moved. Positions of gone nodes are kept. A graph change mid-drag puts the dragged node down (saved) before rebuilding. Pan isn't saved; Re-arrange resets it.
- Launcher glyph `Co` (zbuild's default), name Connections; launched from the start menu by its `.desktop` file like the other apps. `zyme-desktop` 0.2.0 → 0.2.1.
- Verified: workspace build, tests, Clippy (all targets) clean. Tests: Promise's default as Default → Promise → promise_output, a repoint moving the wire on the next tick, a missing folder appearing, layering of a chain, an input-less app, two cycles, a shared folder as one node, a curve's box, positions round-tripping, a drag kept across a restart with `io.json` untouched, nodes coming and going, Re-arrange, a change mid-drag. Started the app twice under a throwaway HOME/XDG dirs (once with `io.json` rewritten while it ran, once with none): ran without errors, wrote nothing. No screenshots; dragging not done by hand; not run in the VM or ISO.
Files: crates/zyme-connections/{Cargo.toml,build.rs,zyme-connections.desktop,src/main.rs,src/graph.rs,src/layout.rs,src/positions.rs,ui/app.slint}, Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, apps/connections.md, components.md, decisions-log.md

## [37] #56 — An I/O node graph app (2026-10-22)
What: Rumination talked through with the author: view-only first (editing later), its own app called Connections, one node per folder with several wires, laid out automatically then placed by hand with positions remembered.
Where: spawned [40] #66; #56 closed.
Choices: drawn in Slint on winit; positions in `connections.json`, never `io.json`; a Re-arrange button.
Files: none.

## [38] #63 — Remove All files: revert the home-wide index, Zyme at the top of the sidebar (2026-10-22)
What: [36]'s index (`src/index.rs`, `<cache>/zyme/library-index.json`, its rescan thread) and the All files view are gone; `~/Zyme` is FOLDERS' first row, `Zyme`, showing its loose pictures with its folders nested beneath; the library reopens on the last folder open, else `Zyme`. [36]'s on-screen-only grid is kept.
Where: PR #65
Choices:
- Revert: `git revert --no-commit 4f17ea2` (WORKLOG and decisions-log kept as history), then the virtualised grid re-applied by hand (`visible`/`shown`, `set_visible`, `rebuild_cells`, `on-screen` wiring; `app.slint` unchanged from [36] but for All files). Tags and lineage read [32]'s `folders::walk` (2000-folder cap) again.
- `library.json` key: `last_folder` (absent when none), set by every folder opened and saved as it changes, not only on exit, so a session ended under the window keeps it; renames follow into it. At start it's used if it's still a folder in the sidebar's trees and not hidden, else `Zyme`.
- `Zyme`'s row: the same `FolderRow` at depth 0, labelled `Zyme` (`HOME_LABEL`, as is the header title), its folders at depth 1, unfolded at start (the tree's other rows still open folded) and foldable. A `root` flag on `Node`/`Folder`; Rust refuses rename/remove/trash on it too (`Library::movable`). Its menu (`root-items`): New folder, Use as input/output for ▸ (it's a folder in every way), Show hidden folders.
- A vanished folder's view, or one let go, leaves for `Zyme`; Add folder on `~/Zyme` opens `Zyme`. `Showing::Nothing` only where there's no home folder at all.
- The hint "Open a folder to pull into it" now shows only on tag views (Pull disabled there), its only remaining case.
- Launcher: already ran `zyme-library` with no argument, so only doc comments changed in zyme-shell; no version bump there.
- Versions: zyme-library 0.10.0 (0.9.0 was [36]).
- Verified: workspace build, tests, Clippy (all targets) clean; the ignored trash test run under a scratch XDG_DATA_HOME. Tests: opens on the last folder else `Zyme` (gone or outside the sidebar), `Zyme` row first with only loose pictures, its rename/remove refused, tags across `Zyme`, its subfolder and an added folder (and after a restart), pull into `Zyme`, on-screen-only cells. Started the library twice under a throwaway HOME/XDG dirs (no screenshots): ran without errors, wrote `last_folder`, made only the open folder's thumbnails, and nothing under `<cache>/zyme/`. Not run in the VM or ISO.
Files: crates/zyme-library/{src/main.rs,src/folders.rs,src/provenance.rs,src/index.rs (deleted),ui/app.slint,Cargo.toml}, crates/zyme-shell/src/{main.rs,desktop.rs}, Cargo.lock, apps/library.md, components.md, decisions-log.md

## [36] #55 — All files: a home-wide background index, .zyme included (2026-10-22)
What: All files is every PNG/JPEG/WebP and `.zyme` piece in the home folder, on mounted drives and in added folders, newest first, from a background index (`src/index.rs`) saved in `<cache>/zyme/library-index.json`, shown at once on the next start and rescanned incrementally by folder times. The grid now makes cells and keeps thumbnails only for what's on screen.
Where: PR #62
Choices:
- Format: JSON (serde_json, already a dependency), compact, `{"version": 1, "dirs": {path: {modified, subdirs, pictures: [[name, mtime]], recorded}}}`, times in ns since 1970; written beside and renamed in. Another version or an unreadable file is rebuilt. Names that aren't UTF-8 are left out so it always serialises.
- Rescan: polling, not a file-watching API (portable, every filesystem, as the desktop and Files poll). Every folder is `stat`ed; only one whose time moved is read again; new subfolders walked, gone ones forgotten. A change of a dot file alone isn't a change. Interval 10 s, or 10x the last rescan's length if longer (a big drive), and at once after the library changes something (new folder, rename, add/remove/trash a folder, a pull finishing, a first tag in a folder). A walk sends what it's found every 300 ms ("indexing…" under the title) and saves every 30 s; a walk cut short carries on from the saved index next start.
- Roots: home, then `/media`, `/mnt`, `/run/media` (Linux), `/Volumes` (macOS), other drive letters (Windows), plus `~/Zyme` and the added folders wherever they are. One root inside another is walked once; links to folders aren't followed; a 128-component depth guard against self-containing mounts.
- Skipped, beyond dot names and bundles (`.zyme`, `.zb`, `.app`, `.framework`, `.bundle`, `.plugin`, `.photoslibrary`): app data at the home's top (`snap` / `~/Library` / `AppData`), Windows drives' system folders, icon themes recognised as `icons` or `pixmaps` inside a folder named `share` (catches `/usr/share/icons` inside chroots and toolchains; the system's own are outside every root), and package trees (`node_modules`, `site-packages`, `dist-packages`). A link to a picture file counts.
- Sidebar-hidden folders (Remove from sidebar) stay out of All files and the tag list, as in [32].
- [32]'s 2000-folder walk is gone (`folders::walk`, `MAX_FOLDERS`): the tag list and lineage now read the folders the index found a `.zyme-library.json`, `.zyme-pool.json` or `.sources` in (plus the open folder). Tagging a picture from All files in a folder with no tag file yet reads it on demand and adds it to the list at once.
- Grid virtualised (needed at this scale: a read-only timing check of the author's home found 19k folders and 37k pictures, walked in 0.46 s, rescanned in 95 ms, 4.5 MB of JSON). The window reports what's on screen (`on-screen(first, end)`, from `content-y`, height and columns); Rust keeps cells for that and a screen either side, and only their thumbnails (plus lineage's and the single selection's). Cells rebuild only when the view leaves them.
- Subtitle: "home folder and drives, newest first" (or "· indexing…"). Folder and tag views keep name order.
- Versions: zyme-library 0.9.0.
- Verified: workspace build, tests, Clippy (all targets) clean. Tests: what counts and what's skipped, an incremental rescan noticing added/removed pictures and folders, dot-only changes ignored, roots let go, a cut-short walk carried on, newest first, save/load and a spoilt file, the thread sending and saving, a library restart showing the saved index before any walk, tagging from All files, the virtualised cells. Ran the library under a throwaway HOME/XDG dirs in a mount namespace with `/mnt` and `/run/media` hidden: a capture of its window showed the flattened `.zyme` and no `.cache`/icon-theme pictures; a picture added and one removed showed in the saved index after the 10 s rescan; a restart ran from the saved index without error. Not run in the VM or ISO.
- Left: a picture overwritten in place without a rename keeps its old time until its folder next changes; scrolling position isn't reset when the view changes (as before).
Files: crates/zyme-library/{src/index.rs,src/main.rs,src/folders.rs,src/provenance.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/library.md, components.md, decisions-log.md

## [35] #54 — Library: input/output badges and "Use as input/output for…" (2026-10-22)
What: A folder in FOLDERS that's an app's input or output in `io.json` shows an `in` / `out` badge (hover: "Input for Promise"); every folder's menu has Use as input for ▸ / Use as output for ▸, each a second `ZMenu` of the apps with the current one checked, writing only that field. Changes from elsewhere show on the 1 s tick.
Where: PR #61
Choices:
- `zyme-io` 0.3.0 gains `config::Watch` + `Role`: all entries, re-read on mtime/size change; `set(slug, role, folder)` changes one field of one entry read afresh, refuses an unknown app or an input for an app with none. In `zyme-io` so the node graph ([37]) can reuse it. An unparsable file keeps the last read and says so on stderr.
- Badges: the words `in` / `out` in mono `text-xs`, muted, in a 1px `Theme.line` box (ink on hover), after the name; a badge passes presses to its row.
- Hover: a window-level tip overlay (ground, hairline, drop shadow, as `ZMenu`), under the badge, clamped in the window, under the menus; a line per app and role.
- App list: a second `ZMenu` opened where the first stood (as the desktop's Empty trash confirm), not a submenu; zyme-app untouched. "▸" and "✓" sit in the mono shortcut column (Inter lacks ▸). Use as input is disabled when no app takes an input, Use as output when `io.json` has no apps.
- App names from slugs: `-`/`_` → space, first letter capitalised (Brush designer). Paths compared exactly as written; missing folders still get badges and can be chosen.
- Versions: zyme-io 0.3.0, zyme-library 0.8.0.
- Verified: workspace build, tests, Clippy (all targets) clean. Tests cover the Done-when (badge on Default, Use as input moves it and Promise's `AppIo` draws from the new folder, Promise setting it back moves the badge on the next tick). Promise and the library ran under a throwaway HOME / XDG dirs; a capture of the library's own window showed the badges, and an outside rewrite of `io.json` moved `in` within ~1.3 s. Menu and hover not clicked by hand; not run in the VM or ISO.
Files: crates/zyme-io/{src/config.rs,src/lib.rs,Cargo.toml}, crates/zyme-library/{src/main.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/library.md, components.md, decisions-log.md

## [34] #53 — Central input/output config, and Promise's settings menu (2026-10-22)
What: `<config>/zyme/io.json` (slug → `{"input"?, "output"}`) owned by `zyme-io`'s new `config` module: apps join it at the defaults (`~/Zyme/Default`, `~/Zyme/<slug>_output`, both made), writes change one entry and rename a whole file in, readers re-read on mtime/size change, `zyme_files::ops` renames and moves follow into it, missing folders fall back. Promise joins it, has a Settings panel (Input folder / Output folder, Choose…), draws from the configured input (`.zyme` pieces flattened) and opens Save in the output folder.
Where: PR #60
Choices:
- Watch API: `Config::join(slug, takes_input) -> (AppIo, Option<io::Error>)`; `AppIo::refresh()` returns whether this app's folders changed (one `stat` when nothing did, comparing mtime and length); `AppIo::input()` resolves the fallback (`Input { folder, missing }`), `AppIo::output()` falls back to the home folder; `set_input`/`set_output` write at once. `Config::at(file, home)` for tests. `zyme_io::follow_rename(from, to)` is the user's config, errors to stderr.
- `Draw` no longer holds its folder: `Draw::new()` and `draw(&root)`, the folder passed each draw (the config's to say); a different folder forgets what was seen. `Draw::open`/`at`/`root` removed (Promise was the only user).
- JSON shape: a flat object keyed by slug (Promise's is `promise`), pretty-printed, sorted (BTreeMap), absolute paths, no `input` key for an app with no input. Written beside as `.io.json.<pid>.tmp` then renamed. Writes are read-modify-write without a lock: two apps writing in the same instant could lose one change; reads never see half a file.
- A file that can't be parsed is never written over: the app runs on the defaults in memory and says so on its status line.
- Join also fills a missing `input` for an app that takes one. Only the default folders are made; a chosen folder that's missing is drawn around, not made.
- `.zyme` pieces: `zyme_io::images` now lists a `.zyme` folder with a `manifest.json` (any case) as one picture (`is_piece`); one without a manifest and `.zb` brushes are still skipped. Promise flattens with `zyme_format::load` + `flatten` in `piece::read`; the layer's `derived_from` is the piece's path.
- Rename-follow: in `ops::rename` and `ops::paste` with `Paste::Move` (every move: Files, the desktop, the library, drops, cut-paste), only when the target is a folder; entries equal to or inside the old path follow, a sibling that only shares a prefix (`Refsy`) doesn't.
- Panel: a text **Settings** `ZButton` (the top bar's buttons are all words) before New, `active` while open; the panel is a 420px overlay under the bar at the right over the canvas, Esc or the button closes it. Each folder: label, mono path with `~`, **Choose…**, a note line ("Import draws from here and its subfolders." / "Save opens here.", or the missing-folder fallback in the alarm hue). A 1 s `slint::Timer` refreshes the config and redraws the panel while it's open (and on any change). The empty-layers hint names the folder Import draws from now.
- Status line: an empty input says "Nothing to import: put pictures in …"; a fallback says "~/X is missing: drawing from ~/Zyme/Default." (or that the fallback is empty).
- Save: a never-saved piece offers `untitled.zyme` in the output folder for both Save and Save As; once saved, Save As still offers where the piece is (unchanged).
- Versions: zyme-io 0.2.0, zyme-promise 0.4.0, zyme-files 0.7.1, zyme-shell 0.8.1, zyme-library 0.7.1 (the last two only pick up the rename-follow through `ops`).
- Verified: workspace build, tests, Clippy (all targets) clean. Promise and the library started under a throwaway HOME / XDG dirs and ran without errors; Promise wrote its `io.json` entry and made `~/Zyme/Default` and `~/Zyme/promise_output`. The panel wasn't checked visually (no screenshot) and Choose… wasn't clicked by hand; the Done-when behaviours are covered by tests (zyme-io config tests, an `ops` test renaming then moving a configured folder under a scratch `XDG_CONFIG_HOME`, Promise tests for drawing from a changed/missing input, a `.zyme` landing as one flat layer, and Save's folder). Not run in the VM or ISO.
Files: crates/zyme-io/{src/config.rs,src/lib.rs,Cargo.toml}, crates/zyme-files/{src/ops.rs,Cargo.toml}, crates/zyme-promise/{src/main.rs,src/piece.rs,ui/app.slint,Cargo.toml}, crates/zyme-shell/Cargo.toml, crates/zyme-library/Cargo.toml, Cargo.lock, apps/promise.md, components.md, CONTEXT.md, decisions-log.md

## [33] #52 — Pull pictures from the server into the open folder (2026-10-22)
What: With a folder open, the library's header has a number (50, 1–500) and **pull**: that many random server images whose names aren't anywhere in the folder or its subfolders (case-insensitive) land in its top level, on a thread, with "Pulling 12 of 50", **cancel** keeping what arrived, the grid live, and each picture's server URL and name recorded in `.zyme-library.json` for its lineage.
Where: PR #59
Choices:
- Thread model: one `std::thread` per pull running `pull::run`, reporting `Event`s (Started / Landed / Failed / Finished) over a `futures_channel` to the UI thread through the existing `Ctx::receive`; an `Arc<AtomicBool>` cancels, checked between downloads and every 64 KB inside one (the half-written `.name.part` is removed). The UI thread writes the provenance on each Landed (tags read fresh, then saved), so it never races tag edits; a Landed into the open folder re-reads the view at once rather than waiting for the 1 s tick.
- Provenance shape: `fetched` entries became `{"url", "name"}` (`tags::Fetched`; the "server's name" is the server's file name, which the picture keeps); a bare URL string (#50's shape) still reads. "The entry goes when the file does": `FolderTags::save` drops entries whose file is gone, so it happens on the folder's next save (a pull, a tag edit). Lineage shows the name over the URL.
- Server: `pull::SERVER` = `https://tailnet-host.example:8443/favorites/` (the first source in the author's `pool.json`). `Library.server` holds it so tests can point at a local HTTP folder.
- Name check: every file name in the folder and its subfolders, any kind, hidden folders included; links not followed, `.zyme` bundles counted as one name. A name listed twice by the server in different cases counts once. A target that appears while the pull runs is skipped, never overwritten.
- Header: right of the count, a muted line (the hint "Open a folder to pull into it" when no folder is open, the progress while pulling, or how the last pull into the open folder went: "Pulled 20", "Pulled 7 of 20: only 7 were new", "Cancelled: pulled 3 of 50", "Nothing new on the server", "· 2 failed"), then a 36px mono `ZField` and a lowercase `pull` `ZButton` (as "new folder"); while pulling, `cancel` replaces both. Enter in the field pulls. Progress names the folder ("… into Refs") when another view is open. The finished note shows only while its folder is open and clears when the next pull starts. A number out of range is clamped and the field shows the clamped value; a non-number is refused on the status line.
- Failures: each to stderr (`zyme-library: pull: …`) and to the status line in the alarm hue (the last one shown; the count in the note).
- Kept from `zyme-pool` (92984a1): listing/index parsing, `is_safe` filtering (now `zyme_io::KINDS`), percent coding, download-beside-and-rename, 64 MB limit, 60 s timeout. Dropped: the lock, last-sync record, retry-until-reachable wait, eviction.
- Tests: name check (subfolders, case), random pick (seeded, distinct, fewer when short, duplicate names), a pull and a second pull after moving one into a subfolder, cancel keeping partial results with no `.part` left, an unreachable server, and a library-level pull (disabled on All files, clamping, the grid, the record, the lineage strip's URL, notes), all against a local HTTP folder served by the test. An `#[ignore]`d test does the Done-when against the real favourites (`cargo test -p zyme-library -- --ignored real_server`): run, passed (20 pulled, 20 different after moving 5 into a subfolder, cancel after 3 kept 3).
- Versions: zyme-library 0.7.0.
- Verified: workspace build, tests, Clippy (all targets) clean; the library started under a throwaway HOME with no errors, and a capture of its own window showed the header (count, hint, field, disabled pull) laid out. Pull wasn't clicked by hand in the window; not run in the VM or ISO.
Files: crates/zyme-library/{src/pull.rs,src/main.rs,src/tags.rs,src/provenance.rs,src/lineage.rs,ui/app.slint,Cargo.toml}, Cargo.lock, apps/library.md, components.md, decisions-log.md

## [32] #51 — ~/Zyme is the library's home: FOLDERS tree, New folder, Remove from sidebar / Move to trash (2026-10-22)
What: The library makes `~/Zyme` at start (and `zyme-session` at login); FOLDERS is `~/Zyme`'s folders as a tree, then the added folders as trees, followed once a second; New folder makes `~/Zyme/untitled folder` and renames it inline; a folder's `ZMenu` offers Rename, Remove from sidebar (hides a `~/Zyme` folder, unlists an added one) and Move to trash, with Show hidden folders to bring hidden ones back. All files now gathers `~/Zyme`'s loose pictures and every folder in the trees.
Where: PR #58
Choices:
- Tree: a ▸/▾ disclosure in JetBrains Mono (both glyphs are in the embedded font), 12px indent a level, its own press target (a press on the name opens the folder). The tree opens folded and what's unfolded isn't saved. Only unfolded folders are read on the tick, so it's cheap to refresh after every action.
- Hidden folders: kept by path in `library.json`'s new `hidden`; "Show hidden folders" restores all at once (no per-folder list). It's in the menu of `~/Zyme`'s folders (disabled when none are hidden) and also in a new right-click menu on the FOLDERS heading (New folder, Add folder…, Show hidden folders), so hidden folders can come back when every folder in `~/Zyme` is hidden. A subfolder of an added folder is hidden the same way; an added folder itself is unlisted.
- Rename is in every folder's menu, added folders too; the added list, hidden list, unfolded set and the open view follow the new name. A press elsewhere in the sidebar (or the grid's background) confirms a typed name, as on the desktop; one never typed in is let be. A refused name is said on the status line.
- Move to trash has no confirmation (it's recoverable), as on the desktop; it's offered for added folders too, per the spec.
- All files walks the trees all the way down (hidden and dot folders and bundles skipped, each folder once even through links), capped at 2000 folders until [36]'s index. Lineage looks for provenance in the same folders.
- Add folder on `~/Zyme` opens All files; on a folder inside it, un-hides it, unfolds down to it and opens it, adding nothing to the list. An added folder at or inside `~/Zyme` in an older `library.json` is dropped from the list on start (the tree shows it).
- A folder view whose folder vanished (not an added one, which shows as missing) leaves for All files on the next tick. The old "remove" button is gone (the menu replaces it); "new folder" sits before "add folder". The empty-library text offers both.
- `~/Zyme` comes from `zyme_io::home()` in both the library and the session (zyme-session now depends on zyme-io). Selectable's unused `context` callback and SideRow's unused `dim` were removed (FolderRow has its own).
- Tests: a `saves` flag keeps tests off the real `library.json`. The Move to trash test is `#[ignore]` because it uses the platform's trash; run with a scratch `XDG_DATA_HOME` and `TMPDIR` (done, passed).
- Versions: zyme-library 0.6.0, zyme-session 0.1.9.
- Verified: workspace build, tests, Clippy (all targets) clean; the library started under a throwaway HOME, ran with no errors and made `~/Zyme`. The window wasn't visually checked (no screenshot, to keep the host's windows out); not run in the VM or ISO.
Files: crates/zyme-library/{src/main.rs,src/folders.rs,ui/app.slint,Cargo.toml}, crates/zyme-session/{src/main.rs,Cargo.toml}, apps/library.md, components.md, decisions-log.md

## [31] #50 — Retire the Pool: library launcher on the desktop, sidebar becomes All files / FOLDERS / TAGS (2026-10-22)
What: Deleted `zyme-pool` (sync, cache, keep/reject, options, `--pool`, the command, the login sync, Files' Pool place, the desktop's Pool drops, `zbuild iso`'s Pool sources); its draw moved to a new `zyme-io` crate, which Promise uses on `~/Zyme/Default`. The desktop's Pool icon is the library's launcher, and the library opens on All files with a sidebar of All files / FOLDERS / TAGS. No crate links an HTTP client now.
Where: PR #57
Choices:
- Launcher glyph: the library's own `X-Zyme-Glyph`, `Li`, drawn as a file glyph (mono text), labelled "Library"; it's not a folder, so it takes no drops. Open runs `zyme-library` with no arguments (it always opens on All files).
- Layout key: `"library"` in `.zyme-desktop.json`; an old `"pool"` cell is read in its place and never written again (no version bump; a test covers it).
- Draw tests moved with the code into `zyme-io` (`Draw::open`/`at`/`draw`, `Drawn { path, derived_from }`, `default_input()`, `home()`); the Pool-only ones (label, cache origin) were dropped, and one for a missing folder being made was added. `draw()` makes the folder again if it went.
- Lineage record: a `fetched` map (file name → URL) in `.zyme-library.json`, kept when tags are saved, the file removed only when tags and `fetched` are both empty. Old `.zyme-pool.json` is read at a listed folder's top and in its `.sources/<server>/` (gone entries skipped). New module `crates/zyme-library/src/provenance.rs`. The note for a URL not found is now "on the server".
- All files is watched once a second like a folder (each listed folder's own stamp); it has no count in the sidebar (scanning every folder per present is too much until [36]'s index).
- The folder right-click menu ("Use as Pool" its only item) is removed; [32] brings it back with Remove from sidebar / Move to trash. When the last folder is removed the library shows All files.
- An old `library.json`'s `"pool"` is ignored (unknown field); the old Pool folder isn't added to FOLDERS (spec: no migration).
- Versions: zyme-io 0.1.0, zyme-library 0.5.0, zyme-shell 0.8.0, zyme-files 0.7.0, zyme-promise 0.3.0, zyme-session 0.1.8, zyme-desktop meta 0.2.0. zyme-format got a comment-only change, no bump.
- Docs: `core/pool.md` marked retired (status parked); `apps/library.md`, `apps/promise.md`, `components.md` (Pool row struck, new "App input" row) rewritten; retired notes in `CONTEXT.md` §4, `core/distro.md`, `core/drag-and-drop.md`; a "built" entry in `decisions-log.md`.
- Verified: workspace build, tests and Clippy (all targets) clean; library, Promise and shell started under the host's Wayland with a scratch HOME and ran without errors (Promise made `~/Zyme/Default`). Not run in the VM or ISO.
Files: crates/zyme-io/, crates/zyme-library/{src/main.rs,src/provenance.rs,src/lineage.rs,src/tags.rs,src/folders.rs,ui/app.slint}, crates/zyme-shell/{src/desktop.rs,src/arrange.rs,src/main.rs,ui/*}, crates/zyme-files/src/main.rs, crates/zyme-promise/src/main.rs, crates/zyme-session/, build/zbuild, build/meta/zyme-desktop/DEBIAN/control, core/pool.md, apps/library.md, components.md

## [30] #48 — zyme-files copies desktop drags made with Ctrl held (2026-10-16)
What: Stopped at the Spec's feasibility check: on Slint 1.18.1's Qt backend a drop target sees only plain text, an image and local file paths, so a private `application/x-zyme-copy` can never reach `can-drop`/`dropped`. Documented in core/drag-and-drop.md §4; no code, versions or [decided] items changed.
Where: PR #49 (doc only)
Choices:
- Evidence: `dispatchDragEvent`/`drag_event` in `i-slint-backend-qt-1.18.1/qt_window.rs` (lines 293–331, 2191–2233) read only `mime->text()`, `imageData()` and `urls()`; `DataTransfer` has no MIME map.
- Alternative carriers refused: a `#zyme-copy` uri-list comment (stripped by `QMimeData::urls()`), a URL fragment (stripped by `toLocalFile()`), and `text/plain` (visible, but would paste a marker into editors/terminals on a Ctrl-drag; keying on the text's shape would guess at other file managers).
- Recorded that Qt 6.8.2 already passes the source's allowed actions (copy only for the desktop's Ctrl drag) into Slint's core, which only clamps with them; exposing them on `DropEvent` upstream would solve #48 with no mark.
- No VM run: nothing was built.
Files: core/drag-and-drop.md

## [29] #47 — The shell's event loop sleeps past its timers when idle (2026-10-16)
What: The premise didn't hold: the panels loop already slept until Slint's next timer and updated timers after each wake. The "frozen" clock and missing icons were stale QMP screendumps (headless virtio-vga); `grim` in the guest showed the ISO's own shell advancing the clock and showing a new ~/Desktop file within 2 s with no input. Kept a small hardening: a panel whose frame didn't draw (or was re-dirtied while drawing) is retried a frame later, and an animation no longer delays a timer due sooner than 16 ms. zyme-shell 0.7.1.
Where: master
Choices:
- Mechanism: dispatch timeout (kept), now `sleep_for(next_timer, busy)` = the sooner of Slint's next timer and one frame when busy (animating or `Panel::wants_frame`), else no timeout; unit-tested. No calloop timer source.
- Evidence: strace of the idle shell showed `epoll_pwait(.., -1)` woken by calloop's timerfd (polling's timeout mechanism, hence the -1 the #44 executor saw), a 1 Hz tick reading ~/Desktop, and a Wayland attach/damage/commit at each minute; Wayfire did atomic KMS commits right after. Screendumps meanwhile lagged by 1–2 minutes with garbled 64 px tiles; grim showed the right frame. Same result with the ISO's binary and with 0.7.1.
- Tried and dropped: waiting on the GPU (`device.poll`) before present; it changed nothing, since the shell's buffers were already right.
- Documented the screendump pitfall in vm/README.md so later VM checks use grim.
- VM: own headless QEMU (`-name zyme-timers29`, virtio-vga, `-display none`, ssh 2228 with a throwaway key, own QMP/monitor sockets, read-only 9p share of a scratch folder) from dist/zyme-os-20261016.iso; trixie-built zyme-shell copied in and restarted from ssh. The author's VM wasn't running; mine was killed.
Files: crates/zyme-shell/{src/panels.rs,Cargo.toml}, Cargo.lock, vm/README.md

## [28] #45 — Fix the foot config's cursor colour warning (2026-10-16)
What: Moved the cursor colours out of `[colors]` (`cursor=`, refused by trixie's foot 1.21 at line 26) into the existing `[cursor]` section as `color=1a1a1a e9e9e3`, same colours. zyme-terminal 0.1.1.
Where: master
Choices:
- Merged into the existing `[cursor]` section (after `blink=no`) with a short comment on why it lives there; key confirmed in trixie's `foot.ini(5)` (`[cursor] color`, text then cursor colour).
- Verified with `foot --check-config` (foot 1.21.0 in a throwaway `zyme-build:trixie` container): before, `[colors].cursor: ... not valid option`, rc=230; after, no output, rc=0. Not checked in the VM or ISO.
Files: build/meta/zyme-terminal/usr/share/zyme-terminal/foot.ini, build/meta/zyme-terminal/DEBIAN/control

## [27] #44 — Drag desktop icons into windows: the desktop as a drag source (2026-10-16)
What: In `--panels`, an icon drag past its threshold becomes a real Wayland drag of its files (`Panels::drag_out`, SCTK drag source, `text/uri-list`, press serial), copy-only when Ctrl was down as it began, else move+copy; back over the wallpaper it is fed to Slint so today's drop runs, elsewhere the receiver moves, refused/cancelled snaps back, lifted icons hide while away. zyme-shell 0.7.0.
Where: PR #46
Choices:
- Hand-over moment: at the existing 4px threshold (`DesktopTile`'s new `drag-begin(copy)` → `ShellState.desktop-drag-begin`). Taskbar/bars: they simply don't accept (no-drop), so a drop there is cancelled.
- Ctrl is sampled from the pointer events up to the threshold and kept for the whole drag, also for drops on the desktop's own folders and in the window shape (one rule everywhere). A Ctrl-press on an already selected icon now toggles on release (like the plain deferred press), so Ctrl can be held before dragging a selection.
- `update_modifiers` keeps Slint's Ctrl/Shift in step whenever the compositor's modifiers differ from what Slint was told (tracked in `Told`), and once more when the shell's drag ends.
- Destroying the source: SCTK 0.19.2's `DragSource` *does* have a `Drop` that destroys the `wl_data_source` (checked in the registry source; the research was wrong), so it is kept in `Outgoing` until the drag ends and dropped then (no double destroy).
- Safety nets: a pointer release reaching the shell while its drag is "running" means the compositor never started it, so it's let go silently; a new press ends a lingering one (cancelling Slint's drag if it wasn't home). Hidden by opacity, not `visible`, so the grabbed tile keeps the pointer.
- **Not met: "copies if Ctrl was held" into zyme-files.** The shell offers copy only and the compositor settles on copy (Thunar copies), but zyme-files moves every outside drop (#41; Slint 1.18.1's DropEvent can't tell copy-only from copy|move). Documented in core/drag-and-drop.md §2; follow-up chip spawned. Also documented: Wayfire doesn't give the wallpaper the keyboard on a press made with Ctrl already held, so Ctrl must reach the desktop first.
- Found in passing (pre-existing, also the ISO's 0.6.0): the panels loop sleeps with an infinite epoll timeout, so the clock and the 1 s poll only advance on input (the moved icon reappears at its cell until the pointer next moves); a frame that fails to present isn't retried, which likely explains 2 of 9 runs where the lifted icons stayed drawn at the window's edge. Follow-up chip spawned.
- VM: own headless QEMU (`-name zyme-drag27`, virtio-vga, `-display none`, ssh 2227, QMP socket, read-only 9p share of trixie-built zyme-shell/zyme-files 0.6.1) from dist/zyme-os-20261016.iso, binaries copied into the live system, drags via QMP `input-send-event`, Thunar from apt. The author's VM was never touched; mine was killed.
Files: crates/zyme-shell/{src/panels.rs,src/main.rs,src/desktop.rs,src/ui_tests.rs,ui/desktop-icons.slint,ui/state.slint,Cargo.toml}, Cargo.lock, core/drag-and-drop.md, components.md

## [26] #43 — zyme-files accepts drops from other windows on its blank area (2026-10-16)
What: The pane-wide `DropArea` and the current folder's crumb in `zyme-files` now take any drag not from the same pane (`!Drops.active || Drops.from-pane != root.pane`), so a drop from another window onto a listing's blank area lands in its open folder (moved, per #41). zyme-files 0.6.1.
Where: master
Choices:
- Applied the issue's tested patch as written; reworded the two comments in `app.slint` to say outside drags count.
- No headless test for an outside drop: the testing backend can't fake a drag from another process (`Drops.active` stays true for its simulated drags), so it would only test the expression. Not VM-checked here (the research did).
- Docs: §2's #41 item gains which targets take an outside drop; §6.7's "with no change in `zyme-files`" is corrected. `components.md` already says drops arrive "onto the same targets", now true, so left as is.
Files: crates/zyme-files/{ui/app.slint,Cargo.toml}, Cargo.lock, core/drag-and-drop.md

## [25] #41 — Run zyme-files on Slint's Qt backend for native drag and drop (2026-10-16)
What: zyme-app 0.3.0 gets a `qt` feature and `zyme_app::init_qt` (Qt first, winit + `femtovg-wgpu` when Qt can't start, `SLINT_BACKEND` overrides); zyme-files 0.6.0 uses it, depends on `qt6-wayland`, and moves drops from outside its window. The build container has `qt6-base-dev`, and a `zbuild` build fails if Qt isn't found. Three [decided] items revised (portability rule, `init`'s wgpu pin, "Slint renders through wgpu").
Where: PR #42
Choices:
- **A separate `init_qt`, not `init` changing with the feature** (the spec said `init`): Cargo unifies features across a workspace build, so with `init` switching on `qt`, `cargo build` would have put every app on Qt in dev. `init` is untouched; "without the feature nothing changes" holds.
- **Packaged-build check:** `zyme-app` takes an optional `qttypes` dependency (no default features) only for its `links = "qt"` metadata; `build.rs` reads `DEP_QT_FOUND`/`DEP_QT_VERSION` and `SLINT_NO_QT` (the same tests Slint's backend makes) and emits `cfg(zyme_qt)`. Under `ZYME_REQUIRE_QT` (set by `zbuild`) it panics instead; otherwise a cargo warning. `QMAKE=/usr/lib/qt6/bin/qmake` is set in the Containerfile.
- **"Qt can't start" is checked before selecting Qt**, since Slint's Qt backend can't be backed out of: built without Qt (`cfg(not(zyme_qt))`), or on Linux no platform plugin for the session (`libqwayland*` under `WAYLAND_DISPLAY`, `libqxcb` under `DISPLAY`, looked up in `QT_PLUGIN_PATH` and the build's `QT_INSTALL_PLUGINS`; skipped when `QT_QPA_PLATFORM` is set), which Qt would abort on. A `select()` error falls back too.
- **Logging:** only on fallback, one stderr line with the reason; silent when Qt starts.
- **Outside drops:** `accept` returns move and `drop` reports move whenever `Drops.active` is false (the #39 variant). **Not met: "Ctrl copies on macOS/Windows".** Slint 1.18.1's `DropEvent` has only Qt's proposed action, and Qt proposes copy for every drag from another process with or without Ctrl, so the target can't tell. Also a copy-only source (a browser's download) is refused, because the returned move is clamped against allowed actions it can't see. Both documented in `core/drag-and-drop.md` §2 as waiting on Slint.
- `zyme-files` turns on `backend-qt` on its own Slint dependency as well as `zyme-app/qt`, as the spec says (redundant but explicit). The winit depends stay for the fallback.
- CLAUDE.md's one-line portability rule wasn't edited (config file); CONTEXT.md §4.5 carries the revision.
- Qt-less check: `QMAKE=/nonexistent/qmake cargo build` (own target dir) on the host builds the workspace with the zyme-app warning and a zyme-files without Qt; the same in the trixie container gave the binary run in the VM (fell back to winit, window opened with `SLINT_WGPU_CPU=1`). With `ZYME_REQUIRE_QT=1` the same build fails in zyme-app's build script.
- VM: own headless QEMU (`-name zyme-qt25`, `virtio-vga`, `-display none`, ssh 2225 via a throwaway key, QMP socket via a short symlink to the scratchpad, 9p share of a scratch folder) from the new ISO; Thunar installed with apt; drags over QMP `input-send-event`. The author's VM wasn't running.
- ISO 1,080,934,400 B, slightly smaller than 15 October's: Qt 6.8.2 (15 libqt6 packages plus ICU 76 etc.) came in, but this build no longer pulled the NVIDIA Tesla 535 GL libraries the 15 October one had. Not chased.
Files: crates/zyme-app/{Cargo.toml,build.rs,src/lib.rs,src/qt.rs}, crates/zyme-files/{Cargo.toml,src/main.rs,ui/app.slint}, build/Containerfile, build/zbuild, CONTEXT.md, decisions-log.md, core/drag-and-drop.md, components.md

## [24] #39 — Spike: zyme-files on Slint's Qt backend for real drag and drop (2026-10-15)
What: Run in a headless VM, `zyme-files` on the Qt backend with its markup unchanged drags between two of its windows, out to Thunar and in from it, and onto the wallpaper. It looks the same apart from the title bar. Drops into it copy (Qt proposes copy, and the target sees no modifiers under wlroots); preferring move for drags from outside fixes that. Qt costs about 32 MB on the ISO, once; start-up and memory are no worse. The Qt backend has no wgpu, but no app draws into Slint's wgpu surface, so all of them could follow. Findings and a [suggested] plan are in `core/drag-and-drop.md` §6.9.
Where: PR #40
Choices:
- Didn't rebuild the ISO. The live ISO ran in a QEMU of its own (`-name zyme-qt24`, ssh on 2225, its own QMP socket, no disk, 9p share of a scratch folder rather than the repo), first `-display none` with plain `virtio-vga`, then with `virtio-vga-gl -display egl-headless` for the look and timing comparisons (screenshots there with `grim` in the guest, since `screendump` has no surface under GL). Qt 6.8.2, Thunar and grim were installed into the live system with apt. The author's VM stopped on its own at 20:47 during the run; it was never touched.
- Throwaway code: `backend-qt` in the workspace's Slint features, and `SLINT_BACKEND=qt` honoured by `zyme_app::init` (commit 09fe58b, reverted in 3b65cb8). Built in the trixie container with `qt6-base-dev` installed for that run only; `build/Containerfile` is unchanged. A variant where `zyme-files` moves drops from outside was built and tried in the same commit.
- Measured the ISO cost as the Qt package closure on the live system (`apt-get install --assume-no`, recommends included as the ISO does), plus those files packed with `mksquashfs -comp xz`, rather than by rebuilding the ISO.
- The winit timing and memory figures use lavapipe (`SLINT_WGPU_CPU=1`): under `egl-headless`, the packaged winit build found no GPU adapter, and with `WGPU_BACKEND=gl` it never showed a window. Recorded as an upper bound, not chased (outside this issue).
- No optional build switch merged: a clean one needs the Containerfile change, a no-`no_qt` check and a `qt6-wayland` depend, which is more than "tiny". It's described as step 2 of the plan instead.
- A decisions-log entry and pointers in `components.md` were added alongside the doc.
Files: core/drag-and-drop.md, decisions-log.md, components.md

## [23] #38 — Correct the drag-and-drop doc: Slint's Qt backend does native drag and drop (2026-10-15)
What: `core/drag-and-drop.md` no longer says only the testing backend implements native drag and drop: questions 1 and 2 are now "no on winit, yes on Qt", a new §6.8 gives the Qt backend's code (line references checked against `v1.18.1`) and the toolkit landscape, and §7 step 2 names the Qt-backend route (#39). Decisions-log entry added; components.md's two drag gaps reworded.
Where: master
Choices:
- Put the Qt findings in a new §6.8 rather than rewriting §6.1–6.4 in place, so the spike's winit research stays readable; the earlier sections point at it. A "Corrected (#38)" note sits under the §1 table.
- Reframed §4's "how long to wait for Slint?" as "wait for the winit backend, or run on the Qt backend?", listing what #39 has to find out (Wayfire both ways, Qt's cost per app and image, renderer, `@zyme` look).
- Qt-on-macOS/Windows and Qt-on-Wayland claims are marked "from source, not run".
- The decisions-log entry is a correction plus a [suggested] line, not a [decided] one.
Files: core/drag-and-drop.md, decisions-log.md, components.md

## [22] #34 — The desktop accepts drops from other programs (2026-10-15)
What: In `--panels` mode the wallpaper's layer surface takes `text/uri-list` drags through smithay-client-toolkit's data device, read off the event loop; hovering lights the folder/Pool/Trash under the pointer or boxes the landing cell; drops go into the folder, the Pool's top, the trash, or the Desktop folder at the nearest free cell, moved when the source allows it, else copied. Step zero passed: Wayfire 0.9 delivers drags to the background layer. zyme-shell 0.6.0.
Where: PR #37
Choices:
- The bars take no drops: only a panel given a hook (`Panels::take_drops`, the wallpaper) accepts the file list; the others show no-drop. The taskbar idea in the doc's §5 can add one later.
- The grid's measures come from the UI: `DesktopIcons`' margin/pitch/tile became `out` properties and `WallpaperPanel` exposes `grid-left/top/pitch/tile`, read into `desktop::Tiles` (the UI's `aim` test for "on a tile", floor for the nearest cell, the margin counting as the first cell), so there's one source for the geometry.
- Hover: Rust decides (`Icons::aim` → `Aim::Into(index)` / `Aim::At(cell)`) and sets three new `ShellState` properties (`desktop-drop-target`, `desktop-drop-col`, `desktop-drop-row`). Over bare wallpaper the cell the drop would land in (the free cell nearest the pointer, via a new `Arrangement::free_near`) is boxed in ink over the wash, as a selection is; a target icon uses the existing drop-target look.
- What lands on bare wallpaper becomes the selection (as Paste does). A file already in the Desktop folder dropped with move just changes cells (ops::paste leaves it, the layout moves it to the drop cell).
- A failed read of the offer destroys it without `finish()`, so the source sees a cancel rather than a done move. An offer with no settled action is destroyed too.
- `put_into` now takes source paths rather than desktop items, so the desktop's own drags and outside drops share it.
- `file:` URIs: no host or `localhost` only; `file:/path` accepted; `%XX` unescaped; anything else (a browser's `https://`) dropped silently.
- Ctrl doesn't copy with Thunar under Wayfire: Thunar offers copy|move whatever the modifiers, and wlroots 0.18 doesn't pick the action by modifier. Recorded as an [open] question in `core/drag-and-drop.md` §4 instead of a workaround; copy-only sources do copy (checked with a GTK3 test source in the VM). Not in `decisions-log.md` (the spec named the doc and `components.md`).
- Tests use the existing scratch Pool/trash only through `aim` (no files dropped into them), so they don't race the existing Pool and Trash tests that empty those folders.
Files: crates/zyme-shell/{src/panels.rs,src/desktop.rs,src/arrange.rs,src/main.rs,ui/desktop-icons.slint,ui/panels.slint,ui/state.slint,Cargo.toml}, core/drag-and-drop.md, components.md

## [21] #33 — Two-pane mode in zyme-files (2026-10-15)
What: F3 (or a "split" toolbar button) splits zyme-files into two panes, each its own `Browser` (folder, path, history, selection, sort, view, 1 s disk check) held in a new `Panes` with an active index; Tab switches, a press activates. A drag let go in the other pane (empty space, a folder, a step of its path) goes through the same `drop_onto`, moved or Ctrl-copied. The split and both folders are remembered in `<config>/zyme/files.json`. zyme-files 0.5.0.
Where: PR #36
Choices:
- Divider: a fixed half, no dragging. The second pane's path goes along its own top; the toolbar keeps the path only in a single window, so that view is unchanged.
- Active-pane marker: the active pane's path strip sits on the theme's 8% wash (`Theme.wash`); nothing else changes.
- Turning split on keeps the first pane active; the new pane copies its sort, hidden-files and view settings to start from, with an empty history. Off keeps the active pane (it becomes the only one).
- Settings: a new `<config>/zyme/files.json` (`{split, panes, active}`, a pane in the trash remembered as `"trash"`), written after any action that changes it, quietly if it can't be. A single window remembers only that it isn't split, so it opens at home as before.
- Launch with a remembered split: a path argument or `--trash` opens in the active pane, the other keeps its remembered folder; a remembered folder that's gone opens at home. Pick and save modes neither read nor write it, and offer no split (F3 and the button are off).
- The other pane's whole area is a drop target (a `DropArea` under everything, boxed in ink while hovered), live only for a drag from the other pane (`Drops.from-pane`), so a pane never takes drops onto its own empty space; its last path step (its own folder) takes them too. `Drops.dropped` gained a pane argument; places ignore it.
- After a copy or move finishes, the other pane reads its folder again too, with what landed selected if it landed there; the note goes to the pane it started in.
- Each pane has its own `Thumbnailer` on the shared channel; finished thumbnails go to both panes, each keeping those of files it lists.
- Per-pane Slint state is a `PaneState` struct plus separate rows and crumbs models per pane (`first-*`, `second-*`), so the rows aren't rebuilt when the cursor or selection moves.
Files: crates/zyme-files/{src/main.rs,ui/app.slint,Cargo.toml}, components.md, core/drag-and-drop.md

## [20] #32 — Drag within a zyme-files window: onto folders, sidebar places and breadcrumbs (2026-10-15)
What: In list and grid, a selected item or the whole selection drags (Slint's in-window `DragArea`/`DropArea`) onto a folder row, a sidebar place or a breadcrumb above, boxed in ink over the 22% line while hovered. Drops move (Ctrl copies) through `ops::paste` off the UI thread; Trash throws away; a new Pool place (`zyme_pool::ensure`) takes things at its top. Every target reduces to a `Landing` and `Browser::drop_onto(paths, landing, how)`, so #33's other pane is one more landing. zyme-files 0.4.0.
Where: PR #35
Choices:
- Slint's `DragArea`/`DropArea` over a TouchArea drag like the desktop's: no geometry hit-testing (breadcrumbs vary in width), Ctrl comes as `proposed-action`, targets light up from `has-drag`, and the same areas will carry drags out of the window when Slint's winit backend does. The selection's paths ride in a `slint::DataTransfer` on an exported `Drops` global; an unselected row carries a path-less marker so its press still arms a drag.
- Threshold: Slint's own 8px. No drag image (none can be drawn from markup): the carried items fade to 50% where they were, and the cursor shows move/copy/no-drop. No spring-open on hover.
- A plain press on an already-selected item selects only it on release (as the desktop does), so a multi-selection drags by any item; a Ctrl-press still toggles at once.
- The listing's Flickables get `mouse-drag-pan-enabled: false` (Slint's default pans with the mouse, which fights the drag); wheel and touch still scroll. The one-second disk check pauses while a drag is active, so rebuilt rows can't drop it.
- Targets: folder rows that aren't selected (bundles are files), every place (Computer and the current folder included), breadcrumbs above the current folder. A move onto the folder everything is already in does nothing. Drops onto a folder say "moved N items to <folder>".
- The Pool place sits between Pictures and Computer, in pick and save modes too; it's resolved through an injected `PoolDir` (`zyme_pool::ensure`), so it's created if missing when the sidebar is drawn. Tests use a scratch Pool.
- Debug builds compile the .slint with debug info so the headless test finds rows, places and crumbs by accessible label (now set on them); release builds don't.
Files: crates/zyme-files/{src/main.rs,ui/app.slint,build.rs,Cargo.toml}, core/drag-and-drop.md (§6.7), components.md

## [19] #26 — The library shows a former Pool folder's frozen server cache (2026-10-15)
What: A listed folder with a `.sources/` cache shows "from <server>" sub-entries (with counts) beneath it in the sidebar. Each one opens the frozen cache as a grid with the large view, lineage, Keep (to the folder's top level, with provenance and tags) and Reject, and follows the disk on the 1 s check. zyme-library 0.4.0.
Where: PR #31
Choices:
- Reject is offered in a frozen cache. It deletes the file and marks it gone in the cache's record, so it isn't refetched if the label comes back.
- Sub-entries are the existing `SideRow` with a new `indent` (12px) and the count on the right, directly under their folder, with no right-click menu.
- Lineage takes a list of roots: a server URL resolves in the Pool first, then in each listed folder (frozen cache or kept top). "Fetched from" for a flat picture is read from the provenance beside it, so it works anywhere.
- Curation finds a picture's cache folder from its path (`folders::cache_root`) rather than assuming the current Pool. No zyme-pool change: the cache scan lives in the library.
- Frozen counts are recounted on every view show or reshow, not on every tick. The caches' tags are loaded, so they appear in tag views. Removing a folder drops its caches' tags from the index.
Files: crates/zyme-library/{src/main.rs,src/folders.rs,src/lineage.rs,ui/app.slint,Cargo.toml}, core/pool.md, apps/library.md, components.md, decisions-log.md

## [18] #25 — Rename the Pool's 'yours' view to 'kept', and record the views decisions (2026-10-15)
What: The library's Pool sidebar now reads everything / kept / <server> (`PoolView::Kept`, tests follow). The four #20 decisions (views are for looking; yours→kept; no `.zyme` in the Pool yet; a left folder shows its frozen cache) are in `core/pool.md` §2, `apps/library.md` §2 and `decisions-log.md`. zyme-library 0.3.2, zyme-pool 0.4.2.
Where: master
Choices:
- The empty SERVERS line "None: the Pool is only yours." now reads "None: everything in the Pool is kept."
- `zyme-pool status` said "N yours"; it names the view, so it now says "N kept" (zyme-pool bumped to 0.4.2 too).
- Ordinary English "yours" left alone (`core/pool.md` §2's "folders you make in it are yours", "a server's address is yours", test `expect` messages). §4's "Subfolders of yours" became "Your own subfolders".
- In `core/pool.md`, the §3 [suggested] "files only" is struck and pointed at §2, and §4's "does an app choose a part of the Pool?" is struck as answered. Stage 3's history line keeps "yours" as its old name in brackets.
- Not added to `CONTEXT.md` §4 or `components.md`: the spec named only the piece files and the log, and neither mentions the view by name.
Files: crates/zyme-library/src/main.rs, crates/zyme-library/ui/app.slint, crates/zyme-pool/src/main.rs, core/pool.md, apps/library.md, decisions-log.md

## [17] #24 — Spike: what drag and drop between windows can Slint and the shell do? (2026-10-15)
What: Slint 1.18.1's winit backend can neither start a drag another client receives nor take one (its core has the hooks, only the testing backend implements them; winit 0.30 has no Wayland data device and no drag start, and its macOS/Windows/X11 `DroppedFile` is ignored by Slint). A drop target on the shell's wallpaper is small (~200-line hack in `panels.rs` compiles). Plan: build the wallpaper drop target now, wait for Slint for the apps.
Where: PR #30
Choices:
- Answered Q1, Q2 and Q4 from the Slint 1.18.1 and winit 0.30.13 sources; no runtime test. The author's VM was running, so it was left alone (not started a second time); the host has no nested compositor and nothing was installed; nothing ran on the live session. A manual VM script is in `core/drag-and-drop.md` §6.6.
- Did the Q3 hack (worth it: it sizes the real work): commit 35e97be, reverted in the next commit, with `experiment/dnd-probe` (a Slint window with a file-path DragArea, a DropArea and a winit file-event logger) for the VM script. Both were built for trixie in the build container.
- VM test tools: foot (already in the ISO, takes `text/uri-list` drops) and Thunar (`apt install`, a stock GTK source and target).
- Suggested, not decided: prefer move for drops from other programs (the desktop's own rule, which GTK's Ctrl/Shift then gives for free); the portability-rule question for an app-side Wayland connection is flagged open.
- Added a pointer to the findings in `components.md`'s desktop row; CONTEXT.md left alone.
Files: core/drag-and-drop.md, components.md

## [16] #23 — Trash on the desktop: an icon, viewing the trash, putting things back (2026-10-15)
What: A Trash icon on the desktop, pinned after the Pool. It is movable (cell under `"trash"` in `.zyme-desktop.json`), takes drops, shows an empty/full glyph on the 1 s tick, and has Open / Empty trash (asked first). zyme-files gets a Trash place and `--trash`: original names, FROM, DELETED, and Put back / Delete forever / Empty trash, with the deletes asked first in the bottom bar. The ops are in `zyme_files::ops`. zyme-files 0.3.0, zyme-shell 0.5.0.
Where: PR #29
Choices:
- The trash is opened with `zyme-files --trash`, a flag rather than a path, because the trash isn't one folder. It isn't offered in pick or save modes.
- macOS (the `trash` crate can't list, restore or purge there; `ops::TRASH_LISTS` is false): no Trash place, `--trash` shows the error over home, the ops return errors, and the glyph reads `~/.Trash` if it's allowed and shows empty otherwise. Windows: restore only goes back to the original name, so a taken name is refused instead of getting ` 2`. Linux restores by hand (move, copy+remove across disks, drop the `.trashinfo`) so it can use a free name.
- The desktop asks with a second ZMenu opened where the first one was ("Delete everything in the trash forever?" as a disabled line, then Empty trash and Cancel). zyme-files asks in the bottom bar, the way "Replace?" does. Delete in the trash view means delete forever and is asked too.
- Listing and emptying cover every trash the crate sees (home and per-disk). In the trash view, double-click opens nothing ("put it back to open it"), copy and cut are hidden too, FROM is `~`-relative and sorts by folder, and DELETED reuses the modified column.
- Ctrl-dropping onto the Trash still trashes. A dragged Pool or Trash only moves cells. When only the Pool and Trash are selected, the menu shows just Open. On an existing arranged desktop the Trash takes the first free cell if (0,1) is taken.
- Glyph: a hairline bin (lid, handle, two ribs). Full, the lid is raised on two sheets. Fullness is injected into `Icons` as `TrashEmpty` (like `PoolDir`) so tests don't read the real trash.
- Tests set a scratch `XDG_DATA_HOME` once per test process (OnceLock + `set_var`) under the temp dir, never call `empty_trash`, and purge only their own items.
Files: crates/zyme-files/{src/ops.rs,src/listing.rs,src/main.rs,ui/app.slint}, crates/zyme-shell/{src/desktop.rs,src/arrange.rs,src/main.rs,src/ui_tests.rs,ui/desktop-icons.slint,ui/state.slint,ui/theme.slint}, Cargo.tomls, components.md

## [15] #22 — Save dialog with a name field, and Save As in Promise (2026-10-15)
What: `zyme_app::save_file(title, suggested)` opens `zyme-files --save`: the browser with a name field (stem selected), Save/Cancel, Enter/Escape, "Replace <name>?" for a taken name, platform dialog as fallback. Promise gets Save (asks once, `untitled.zyme`) and Save As (Ctrl+Shift+S + button); new bundles are written beside and swapped in by `zyme_format::save_as`. zyme-files 0.2.0, zyme-promise 0.2.0, zyme-app 0.2.0, zyme-format 0.2.0.
Where: PR #28
Choices:
- `suggested` is a name (opens in Pictures, as the picker does) or a path (opens in its folder): Save As passes the current path, so it opens where the piece is. Its extension is the one the saved name keeps (`--ext`): added if the typed name doesn't end in it (any case), checked before "Replace?", so typing `collage` over `collage.zyme` still asks. Save mode lists folders and files with that extension only, like the picker's filter.
- Typing a folder's name and Enter goes into it (the suggestion comes back in the field); a non-bundle folder with the extension's name is refused. Clicking a file or bundle puts its name in the field and focuses it; double-clicking one saves to it (asks Replace first). Bundles are never entered (they are files in the listing already).
- The field is the window's own: Rust writes it only to fill it (`fill` + `name-generation`), so the 1 s poll never touches what's typed. "Replace <name>?" replaces the name bar in place (Cancel / Replace, Replace active); Enter replaces, Escape goes back to the name.
- Safe replace lives in zyme-format (`save_as`), not Promise: the new bundle is written to a hidden sibling `.name.zyme.<pid>.saving.zyme` (ending in .zyme so the Pool and browser skip it), the old one renamed aside, the new one renamed in, then the old removed; a failed rename puts the old back. First saves use it too, so a half-written bundle never appears under the real name. In-place saves stay `zyme_format::save`.
- Lineage: Save As to a different path sets the document's `derived_from` to the previous bundle's path, following the brush designer's "saved under a new name" precedent; a first save sets nothing. Restored if the save fails.
- `ZField.focus-select(start, end)` added to `@zyme` for selecting the stem. Promise ignores Save/Save As while a dialog is already open.
Files: crates/zyme-app/{src/lib.rs,ui/controls.slint}, crates/zyme-files/{src/main.rs,src/ops.rs,ui/app.slint}, crates/zyme-format/src/lib.rs, crates/zyme-promise/{src/main.rs,src/piece.rs,ui/app.slint}, Cargo.tomls, components.md, apps/promise.md, core/file-format.md

## [14] #21 — Open folders update when files change (zyme-files and the library) (2026-10-15)
What: The desktop's change detection moved to `zyme_files::listing::Stamp` and is now used by all three: zyme-files and the library poll their open folder (or Pool view) on their existing 1-second timers and reload when it changed, keeping selection, scroll, prompt and tags. zyme-files 0.1.1, zyme-library 0.3.1, zyme-shell 0.4.3.
Where: PR #27
Choices:
- Cheapness: every entry's name, kind and mtime is compared each second (one `stat` per entry), no folder-mtime shortcut, because saving over a file in place doesn't change its folder's mtime and that file needs a fresh thumbnail. A reload (and `listing::read`'s bundle sizing) only happens when the stamp differs.
- `Stamp::of(dir, hidden)` for one folder; `Stamp::tree(dir)` for the Pool: walks everything except bundles and linked folders, leaves dot files out but goes into dot folders (`.sources`), and stamps walked folders by their contents, not their own mtime, so writing a tag file (`.zyme-library.json`) or a lock doesn't reshow the Pool. `Stamp::changed` names the entries whose time changed, whose thumbnails are dropped so they're made again.
- zyme-files stamps with its current hidden setting (toggling it re-reads once); the stamp is taken before each read, so a change during the read shows at the next poll. Its own actions re-stamp, so they don't cause a second reload. An open rename/new-folder prompt keeps what's been typed (taken from the window before presenting). The poll doesn't clear notes or errors (not an action).
- Library: the stamp is taken when a folder or Pool view is opened (before the read); a tag view isn't watched (the spec names folder and Pool views). The check runs after the sync/label checks in the same timer. The library now depends on zyme-files for `listing::Stamp`, as the spec asked (one copy).
Files: crates/zyme-files/src/{listing.rs,main.rs}, crates/zyme-library/src/main.rs, crates/zyme-shell/src/desktop.rs, crates/zyme-{files,library,shell}/Cargo.toml, components.md

## [12] #19 — The Pool skips what's inside .zyme and .zb bundles (2026-10-15)
What: zyme-pool's walk no longer enters a folder named *.zyme or *.zb (any case, any depth), so bundle chunks stop counting in the library's views and stop coming up in pulls; zyme-pool 0.4.1.
Where: master
Choices: a small local name-only bundle check in zyme-pool (no zyme-thumbs/zyme-format dependency, no manifest requirement, so a half-written bundle is skipped too); library views and Pool::pull already go through images(), so nothing else changed; noted the rule in core/pool.md §3.
Files: crates/zyme-pool/src/lib.rs, crates/zyme-pool/Cargo.toml, core/pool.md.

## [13] #20 — What the Pool's everything / yours / server views mean (2026-10-15)
What: Rumination. Keep the three views but rename yours to kept; views are for looking (apps pull from everything); .zyme isn't Pool material yet; a former Pool folder still shows its frozen cache.
Where: spawned #25, #26.
Choices: the author's, via interview.
Files: none.

## [11] #11 — Drag and drop between windows (2026-10-15)
What: Rumination. Slint 1.17+ has DragArea/DropArea, but which platforms take drops from other apps is undocumented; winit can't start drags.
Where: spawned #24 (spike, findings only).
Choices: the author chose spike first, then decide.
Files: none.

## [10] #10 — One file clipboard shared by the desktop and zyme-files (2026-10-15)
What: A shared file clipboard (`zyme_files::clipboard`, a JSON file at `$XDG_RUNTIME_DIR/zyme/clipboard.json`) replaces zyme-files' in-process one. The desktop gains Copy/Cut on the icon menu, Paste on the wallpaper menu (disabled when empty) and Ctrl+C/X/V, so a file cut in one pastes in the other.
Where: PR #18
Choices:
- File: `{"zyme_clipboard": 1, "how": "copy"|"cut", "paths": [...]}`, written to a per-process temp file then renamed. Non-UTF-8 paths are left out (JSON strings). Missing/unreadable/empty file = empty clipboard. Fallback dir: per-user temp on macOS/Windows, the cache dir on Linux without `XDG_RUNTIME_DIR` (`/tmp` is shared there). `Clipboard::at(dir)` lets tests use a scratch dir; no env vars touched.
- After a cut is pasted the clipboard is cleared only if it still holds that same clip (`clear_if`), so a newer cut from another process survives. A copy stays on the clipboard.
- Gone paths are skipped; zyme-files adds ", N items gone" to its note, the desktop says it on stderr (its only message surface so far).
- Menu paste lands at the free cell nearest the right-click (margin clamps to cell 0, like New folder; ties column-first); Ctrl+V takes the first free cells column-first (new `Arrangement::put_at`). Pasted items become the selection. A cut of something already on the desktop leaves it in its cell.
- "Paste enabled" re-reads the file: the desktop on every state sync (every action, the 1-second tick, and the right-click that opens the menu); zyme-files after every action plus a new 1-second timer that only refreshes the flag.
- Desktop paste runs on the UI thread, as #7's drops do; zyme-files keeps its worker thread.
- Desktop Ctrl+V works with nothing selected; Ctrl+C/X need a selection and skip the Pool (a Pool-only selection writes nothing). Menu order: Open | Copy, Cut | Rename | Move to trash.
- `--panels`: xkb turns Ctrl+letter into a control character (Ctrl+C = U+0003), so `key_text` now sends the keysym's letter instead; releases still carry no text.
- Not putting paths on the system clipboard as text: Slint has no public API to set it, and arboard on Wayland layer-shell needs extra protocol support. Not cheap or portable enough.
Files: crates/zyme-files/src/{clipboard.rs,lib.rs,main.rs}, crates/zyme-files/Cargo.toml, crates/zyme-shell/src/{desktop.rs,arrange.rs,main.rs,panels.rs,ui_tests.rs}, crates/zyme-shell/ui/{desktop-icons.slint,state.slint}, components.md

## [08] #8 — Make the Pool a label you can move to any folder (2026-10-15)
What: The Pool's folder is now `"root"` in `pool.json` (absent → `~/Pool`, a gone folder falls back to `~/Pool`). `zyme-pool use DIR` and the library's "Use as Pool" (a folder's right-click `ZMenu`) move it. Sync and eviction touch only the current folder's `.sources/`, so the folder it left stays frozen. Docs revised (pool.md §2, CONTEXT §4, decisions log).
Where: PR #17
Choices:
- Apps follow the label on their next pull: `dir()`/`ensure()` read the setting every call, and `Pool::open()` re-resolves on each `pull()` (a move starts a fresh round). The library checks once a second, in the timer that already watches the sync.
- `assign` canonicalises (relative paths, `..`, symlinks). It refuses a missing path, a file, or anything with a `.sources` component, and stores `~/Pool` as no `root` at all.
- A move is refused while a sync is running on the current Pool. Each folder keeps its own `.sync.lock`, so a batch never lands in a folder the label has left.
- The fallback doesn't rewrite the setting, so the label returns when the folder comes back (e.g. a remounted drive). `status` prints the fallback.
- The library remembers the last Pool folder it saw (`"pool"` in `library.json`). The new Pool folder leaves FOLDERS and the one it left joins. This works for a CLI move made while the library was closed too. After a move the library shows the Pool, unless a tag is showing.
- Library saves of `pool.json` (cap, batch, toggles) re-read `root` from disk first, so a stale in-memory copy never moves the label back.
- The Pool's folder name sits under the POOL label as a mono muted line. The right-click doesn't open the folder; the menu acts on the folder clicked, disabled when it's missing.
- Promise's empty-Pool message names the actual folder. Versions: zyme-pool 0.4.0, zyme-library 0.3.0, zyme-promise 0.1.2. The session's comments only changed (no bump).
Files: crates/zyme-pool/src/{lib.rs,config.rs,main.rs}, crates/zyme-library/src/{main.rs,folders.rs}, crates/zyme-library/ui/app.slint, crates/zyme-promise/src/main.rs, core/pool.md, CONTEXT.md, decisions-log.md, components.md, apps/library.md

## [07] #7 — Drop icons onto desktop folders and the Pool icon (2026-10-15)
What: A drag over a desktop folder or the Pool icon lights it up; letting go moves the dragged entries into it (Ctrl at the drop copies) through `zyme_files::ops::paste`. Pool drops land at the top of the folder `zyme_pool::ensure()` returns, never in `.sources/`.
Where: PR #16
Choices:
- Slint works out which tile's cell the pointer is on (-1 in a margin or gap) and highlights an unselected folder there, unless the Pool is selected. It passes that cell and Ctrl to `desktop-drop`. Rust re-checks with `desktop::drop_target` (a folder or the Pool, not being dragged, and no Pool among the dragged). Otherwise the drop moves cells as before.
- Highlight: an ink hairline box over the 22% `line` fill. It's brighter than a selection's scrim, and animated like the border.
- Errors go to stderr as `zyme-shell: could not move|copy: …`, the shell's existing way (trash, rename and New folder do the same). There's no on-screen error surface yet.
- The Pool's folder is resolved at each drop through a `PoolDir` fn handed to `Icons::new` (`zyme_pool::ensure` in main, a scratch dir in tests), so #8's movable Pool needs no change here. zyme-shell now depends on zyme-pool (library only, no `sync`).
- A folder dropped on itself isn't a target, so it just moves cells. A dragged bundle (`.zyme`) is a file, never a target.
- After a drop, untouched icons are pinned and gone entries leave the layout file. With Ctrl, the sources keep their cells.
- Ctrl in `--panels` comes from Slint's own modifier tracking, which panels.rs feeds from the wallpaper surface's keyboard (#2). It reaches the pointer-up event's modifiers there, as it does for Ctrl-click.
Files: crates/zyme-shell/src/{desktop.rs,main.rs,ui_tests.rs}, crates/zyme-shell/ui/{desktop-icons.slint,state.slint}, crates/zyme-shell/Cargo.toml, components.md

## [06] #6 — Arrange desktop icons on a snapping grid, positions remembered (2026-10-15)
What: Desktop icons (the Pool too) can be dragged, alone or as a selection, and snap to the nearest free cell on drop. Their cells are saved in `~/Desktop/.zyme-desktop.json` and read back at start. A drag on bare wallpaper draws a rubber band that selects what it touches.
Where: PR #15
Choices:
- Grid cell: the existing 104px pitch (96px tile, 8px gap, 24px margin). Slint reports how many columns and rows fit, and Rust places icons (UI-free `arrange::Arrangement`, unit-tested).
- Multi-selection: every dragged icon moves by the same whole number of cells as the one under the pointer, so the group keeps its shape. That icon is placed first. The others follow in layout order, and any that would land on another icon or off the grid take the nearest free cell (ties go column-first).
- File: `{"zyme_desktop": 1, "pool": [c, r], "cells": {"name": [c, r]}}`. The Pool has its own field, so no file name can collide with it. Names with a path in them are ignored on load. A file from a newer version is used but never overwritten. It's written atomically (tmp + rename).
- Nothing is written until the shell changes the layout (a drop, New folder, a rename, a trash). Each change first pins every icon to the cell it's drawn in, so nothing else shifts. Before that, icons without a cell fill column-first in arrival order (name order at start, new files after), so a new file never pushes the others along.
- Smaller screen: a saved cell off the grid is drawn at the nearest free cell that fits, and its saved cell is kept for when the room comes back. Only when there are more icons than cells do columns run past the right edge.
- New folder goes to the free cell nearest the right-click point (#4's "at the click point once free arrangement exists").
- A plain press on an already-selected icon selects only it on release (not on press), so a selection can be dragged by any of its icons. Drags start past 4px. Dragged tiles are drawn at 80% opacity above the others.
- The drop goes through one function, `drop()` in desktop-icons.slint, and the pointer position is known there. #7 can hit-test a folder or the Pool there.
- The band selects the tiles it touches (not only the ones it fully contains). Ctrl keeps the existing selection. The band is drawn with an ink hairline over the wash.
- I committed a headless UI test (`src/ui_tests.rs`, dev-dependency `i-slint-backend-testing = "=1.18.1"`). It covers click vs. drag, the cell delta of a drop and the band's cell range.
Files: crates/zyme-shell/src/{arrange.rs,desktop.rs,main.rs,ui_tests.rs}, crates/zyme-shell/ui/{desktop-icons.slint,state.slint,theme.slint}, crates/zyme-shell/Cargo.toml, components.md

## [05] #5 — Desktop icon right-click: Open, Rename, Move to trash (2026-10-15)
What: Right-clicking an icon selects it if it wasn't selected, then opens the shared `ZMenu` for the selection with Open, Rename (one icon only) and Move to trash. When the Pool is the only thing selected, the menu shows only Open, and the Pool is never trashed. Enter, F2 and Delete do the same while the desktop has the keyboard.
Where: PR #14
Choices:
- No Copy/Cut/Paste. They are left to #10's shared clipboard.
- Trash is the new `zyme_files::ops::trash`, which zyme-files now uses too.
- The Pool-only menu appears only when the Pool is the whole selection. In a mixed selection, Rename is disabled and Move to trash skips the Pool.
- Rust pushes `desktop-selected`, `desktop-pool-selected` and `desktop-renaming` to `ShellState` after every desktop change. The menu and the keys read them.
- The keyboard returns to the desktop's FocusScope after a press, after the menu closes, and when a rename ends.
- I added the F2 mapping to `panels.rs`.
- The headless UI test was a throwaway and is not committed, same as #4.
Files: crates/zyme-files/src/{ops.rs,main.rs,lib.rs}, crates/zyme-shell/src/{desktop.rs,main.rs,panels.rs}, crates/zyme-shell/ui/{desktop-icons.slint,state.slint}, components.md

## [04] #4 — Desktop right-click: New folder (2026-10-15)
What: Right-click on bare wallpaper opens the shared `ZMenu` with New folder. It makes `untitled folder` (or `untitled folder 2`… if taken) in the Desktop folder, selects it in its sorted grid cell and opens an inline name editor with the name selected. Enter renames it on disk, Escape keeps the default name.
Where: master
Choices:
- The shared file ops live in zyme-files' existing lib target (`zyme_files::ops`, moved from the binary, which now imports it) rather than a new crate, next to `listing`. I added `ops::new_free_folder(dir, name)` (create at the first free name) for "name first, ask after".
- The inline rename is `NameEditor` in desktop-icons.slint, driven by a `renaming` flag on `DesktopItem` plus the `ShellState` members `desktop-rename-text`, `desktop-rename(string)` and `desktop-rename-cancel()`. Rust tracks the item being renamed by path, so a poll rebuild doesn't lose it, and the typed text lives in the global, so it survives the rows being rebuilt. #5 can reuse it for icon Rename by setting `renaming` on an existing path.
- A refused name on Enter (taken or invalid) keeps the editor open and logs to stderr. A press anywhere else on the desktop confirms what was typed, and lets go if the name is refused.
- A right-click on bare wallpaper also clears the selection, as in zyme-files. The menu sits inside `DesktopIcons` (last child, filling it), so it works in both shapes and flips at the area between the bars. The only item for now is "New folder" (no shortcut hint). #10 adds Paste to the same `items` list.
- Placement: its sorted position in the existing column-first grid (free placement is #6).
- Verified live in window shape on Hyprland: the menu opens at the pointer, New folder made `untitled folder 2` on disk and showed it at once in rename mode with the caret. Enter and Escape were checked with a throwaway headless test (Slint's testing backend; not committed, because it needs an exact-version dev-dependency). Typing replaced the selected name, Enter reported the new name and Escape cancelled. The Enter-to-disk path is covered by the `Folder` unit test. I stopped live input injection early because the machine was in active use.
Files: crates/zyme-files/src/{lib.rs,ops.rs,main.rs}, crates/zyme-shell/src/{desktop.rs,main.rs}, crates/zyme-shell/ui/{desktop-icons.slint,state.slint,theme.slint}, components.md

## [03] #3 — Shared right-click menu control in zyme-app (2026-10-15)
What: Added `ZMenu`/`ZMenuItem` to `@zyme/controls.slint`. It is an in-window overlay menu with labels, shortcut hints, disabled items and separators. It opens at the pointer, flips at the window edges and closes on a choice, Escape or a press outside, with Up/Down/Home/End/Enter. zyme-files opens it on right-click for new folder, rename, copy/cut/paste and trash.
Where: PR #13
Choices:
- An overlay rather than PopupWindow, so it works in the shell's custom layer-shell platform. The consumer places it last in the window, filling it.
- Items are reported by string `id`. `closed` fires before `chosen`, so focus can be handed back before the action runs.
- Slint functions can't loop or recurse, so keyboard seeking is unrolled to 8 steps.
- Visuals: ground panel, hairline line border, scrim shadow, 26px rows, wash highlight, mono muted shortcut hints, min width 176px.
- Right-click selects an unselected item, keeps an existing selection, and clears the selection on empty space. No menu in pick mode. The outside press that closes the menu is swallowed.
- I checked that the shell can import `@zyme/controls.slint`.
Files: crates/zyme-app/ui/controls.slint, crates/zyme-app/src/lib.rs, crates/zyme-files/ui/app.slint, components.md

## [02] #2 — Desktop shows the contents of ~/Desktop (2026-10-15)
What: The shell's desktop lists the Pool then the platform Desktop folder (created if missing, dot-files hidden) in a column-first name-sorted grid with zyme-thumbs thumbnails, polls it for changes, selects like zyme-files, and opens folders in zyme-files and files with the platform default; both shapes.
Where: PR #12
Choices: polling on the shell's 1 s tick (no notify crate); zyme-files gained a lib target (`zyme_files::listing`) for reuse; pure natural name sort (folders not first); 104px pitch / 96px tiles / 24px margin; one-line elided sans text-xs labels like zyme-files' grid; 128px thumbnails; wallpaper layer surface takes keyboard OnDemand so Ctrl/Shift reach it; selection rule re-implemented from zyme-files' press.
Files: crates/zyme-shell/src/desktop.rs, crates/zyme-shell/src/main.rs, crates/zyme-shell/src/panels.rs, crates/zyme-shell/ui/desktop-icons.slint, crates/zyme-files/src/lib.rs, components.md

## [01] #1 — Write down the issue workflow in CONTEXT.md and CLAUDE.md (2026-10-15)
What: Added an "Issues" subsection to CONTEXT.md §10 (labels, priority, routing by scope, author-only promotion, order prefix and dependencies, WORKLOG, relation to components.md) and a matching rule in CLAUDE.md.
Where: master
Choices: placed "Issues" after "Session behaviour" and before "Git-specific conventions", tagged [decided] 15 October 2026 with italic *why* lines; the CLAUDE.md rule is one bullet under "Rules that matter most" pointing at §10; the existing [suggested] "Open questions versus GitHub issues" line is left as is, since it agrees.
Files: CONTEXT.md, CLAUDE.md, WORKLOG.md

## [09] #9 — Drag files between windows and the desktop (2026-10-15)
What: Rumination. Slint 1.18/winit only do drag and drop inside one window; real dragging between windows needs a platform layer in zyme-app.
Where: spawned #10 (shared cut/copy/paste clipboard, desktop and zyme-files), #11 (drag-and-drop layer, deferred).
Choices: the author chose clipboard now, drag later; the library and Promise are left out for now.
Files: none.
