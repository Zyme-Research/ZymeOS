---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [file-format, files, z, app-template, thumbnails, io]
updated: 2026-11-11
---

# Viz

*Spawned from [112] Reference board (#173), 3 November 2026; built as [123] (#183).*

## 1. Purpose

**A reference board: pictures gathered on one board with no edge and arranged while you work,** in a window of its own beside Z. Zyme's own app with the mechanics reference boards share (drop, paste, move, scale, turn, flip, reorder, an endless board and a camera over it), not a copy of any one product's look or name.

## 2. Decided

*3 November 2026, with the author (#173, #183).*

- **Its own app, `zyme-viz`**, made with `zbuild new viz`, on `zyme-app` and Slint's Qt backend (for drops), with the usual window, Keys sheet and app-feel rules.
- **The first version is the core board:** getting pictures in, arranging them, saving.
- **Getting pictures in:** drop files from Files, the desktop or other programs (at the drop point, several cascading), paste (Mod + V, at the cursor), and File ▸ Import… (`zyme_app::pick_file`).
- **Arranging:** click to select, Shift/Mod + click and a band for several; drag to move; corner handles scale (keeping the aspect; Shift frees it); a drag just outside a corner turns (Shift snaps 15°); H / Shift + H flip; Delete removes; Mod + ] / Mod + [ bring forward / send back. Every action is one undo step (Mod + Z / Mod + Shift + Z).
- **The camera is the canvas apps':** the wheel zooms to the cursor, Space + drag or the middle button pans.
- **A board is a `.zyme` piece:** each picture a layer holding its **original pixels** plus an optional **transform** (`core/file-format.md`), its `derived_from` the source path; Mod + S / Save As; it opens again exactly as it was left. The canvas saved is the union of the pictures. **Viz marks the boards it saves** (#395, [228]): the manifest's `board` is always written, `{}` at the default look.
- **Any other `.zyme` is one picture** (#395, [228]): a piece that isn't a board, opened (File ▸ Open…, `zyme-viz FILE`, a double-click) or dropped, lands as **one picture, flattened and cropped to its canvas**, exactly as a PNG of it would. Opened, it sits on a new untitled board, so saving never writes over the piece. A board dropped onto a board is one flat picture too. A board saved before the mark still opens as a board when every layer is a placed picture (the shape Viz writes), and takes the mark on its next save.
- **Other readers see the flattened board** (Files' thumbnails, Promise, Look); Z bakes the transforms in on open, as it flattens any piece, and says so.
- **Board settings** (#215, [141]): File ▸ Board settings… opens a small `@zyme` panel with the board's **background colour** (a short set of swatches, dark ground first, and `@zyme`'s colour picker for any other, #396) and its **grid** (None, Dots or Lines). Changes apply live, are undo steps, and are saved **in the board's `.zyme`**, per board; a board without them opens with the old look, and saved writes only the mark (`"board": {}`, [228]). The grid follows the camera, thins out as the view zooms out, and is drawn under the pictures.

## 3. Leaning

*The executor's choices for #183, consistent with the codebase; open to change.*

- **Drawn by Slint, picture by picture, never composited.** Each picture on screen is a Slint `Image` placed, sized, turned (`transform-rotation`) and flipped (`transform-scale-x`/`-y` at −100%) by Slint about its middle; Rust only says where. *A board has no edge, so one composite would be as big as the board; and Z's whole-canvas image on Qt is already slow at 4096² (#197).* Pictures wholly off screen aren't drawn. What Slint is handed is the nearest **level** at or above the size on screen: the full pixels, then each half of the one before (2 × 2 averaged, premultiplied), made as a zoom first needs them, since Qt shrinks a large image far slowly and aliased. Pixels show as squares past 100%.
- **The board's model** (`src/board.rs`): a picture is its `zyme_format::Layer` (pixels, name, lineage, the chunk once saved, and whatever a piece opened from elsewhere gave it: blend, opacity, HSL, mask, kept as they came) shared by every undo step, plus its corner (`x`, `y`, whole board pixels, as a layer's) and its `Transform`. An undo step is the whole list before a change: cheap, the pixels are shared. The selection isn't a step, and outlives an undo by each picture's id.
- **Board pixels are the pictures' own pixels at their own size,** the saved canvas's pixels. A picture arriving shows at its own size unless that's more than 60% of the view's shorter side, when it's scaled down to that (its pixels stay whole). Several arriving together cascade 36 screen px down and right, as Z's drops do; the first is centred on the point.
- **Handles** (`@zyme/canvas.slint`'s `Grip`, now shared with the canvas): one picture selected, on its own (turned) corners; several, on the upright box round them all, which scales and turns them together about its corner and centre (keeping the aspect: Shift's free scale is one picture's, since a turned picture stretched across another's axes would shear). The reach is the canvas's: 14 screen px for a handle, up to 40 outside a corner for the turn zone (`zyme_canvas::transform::corner_at`/`turns_at`, `HANDLE_REACH`, `TURN_REACH`), which shows the canvas's curved arrow (`TurnCursor`, now shared). Shift snaps one picture's turn to multiples of 15°, several's turn by 15° steps. Each selected picture has a two-tone hairline edge, turned with it; the band is Files' box (ink over the wash), selecting what it touches (the pictures' own turned outlines, not their boxes).
- **A free scale (Shift)** stretches a picture to the pointer in its own turned axes, the opposite corner held: the format's `scale_y` (the executor's addition to the spec's `scale`; left out when it's the same).
- **Flips mirror on screen,** in place: H mirrors left for right as the picture shows, so a turned picture's turn reverses (`flip_x` toggled, `rotation` negated); several flip each in place. Mod + ] / Mod + [ move each selected picture one past its unselected neighbour; with Shift, all to the front or back, keeping their order.
- **The camera:** the canvas's rate and step cap, the wheel (no modifier: there's nothing to scroll) zooming toward the cursor, 2% to 1600%, no clamp (the board goes on); `0` fits the pictures at 0.9 of the view, never past 100%; an opened board is fitted. Space + drag and a middle-button drag pan. *Mod + drag doesn't pan, as it does on the canvas: Mod + click adds to the selection here.*
- **Paste** takes, in order: an image on the system clipboard (a browser's copy, a screenshot), files copied in another program (`text/uri-list`), files copied in Files or on the desktop (the Zyme clipboard, `zyme_filing::clipboard`), and copied text naming files (paths or `file://` addresses). Slint's clipboard is text only, so the system clipboard is `arboard`'s (X11, Wayland's data-control protocol, macOS, Windows), read on a thread of its own. It lands at the cursor if it's over the board, else in the middle of the view. A pasted image has no lineage.
- **Boards told from pieces** (`board::is_board`, [228]): a `.zyme` with `board` in its manifest is a board. Without it, it's a board saved before the mark when every layer is a placed picture (a layer of pixels, shown, at full opacity, `normal`, unmasked and unadjusted) and their bounds together are **exactly the canvas**, since Viz's canvas is its pictures' bounds; an empty one is an empty board. *A piece's layers rarely fill its canvas to the pixel and no further; one that does, every layer plain, shows the same as a board as flattened.* Anything else is read on the opening thread (`incoming::read_board`) through `zyme_format::flatten`, the same flatten `zyme_thumbs::picture` gives a drop, at its own size (not scaled to the view, as an arrival is), named by the file and with its path as its lineage; the view fits it, and there's nothing to undo or save until it's changed.
- **Saving:** Viz joins `io.json` as `viz` (no input), so Save first opens in `~/Zyme/Viz` offering `board.zyme`, and other apps' draws skip it. Save writes in place (only new pictures become chunks); Save As writes a whole new bundle (`zyme_format::save_as`). The board's corner (the pictures' bounds' top left, rounded down) is the saved canvas's origin, so the pictures' places are written relative to it. It's saved on the UI thread, as Z's are. New and Open… on an unsaved board warn once and go on the second time.
- **The window, under the four tiers** (`core/app-feel.md` §3.7): the top bar has the VIZ mark, the menu bar's titles (**File**: New, Open… Mod + O, Import… I, Save Mod + S, Save As… Mod + Shift + S, Board settings…; **Edit**: Undo, Redo, Paste, Delete, Select all, Keys…; **Arrange**: Bring to front, Bring forward, Send backward, Send to back, Flip horizontal, Flip vertical; F10 opens it), the board's name (a dot while unsaved) and Save. A right-click on the board opens Paste, Select all, the Arrange items and Delete. A strip along the bottom has the status line and the zoom. The board is the canvas apps' dark pasteboard (`#0e0e0f`) until it's given a background, so the pictures carry the colour; an empty one says "Drop pictures here, paste them (Ctrl+V) or File ▸ Import…".
- **Board settings** (`src/look.rs`, [141]): the panel sits at the board's top right (the BOARD header, BACKGROUND's six swatches and a seventh showing the board's colour, marked in its corner and lit when it's a colour of its own, GRID's three buttons, Close), not modal: the board's keys go on working under it, so Mod + Z undoes a change, and Esc closes it (a drag first puts its gesture back). The swatches are neutral greys, so the ground never tints the pictures: `#0e0e0f` (the pasteboard), `#1f1f21`, `#3a3a3d`, `#808080`, `#d6d6d0`, `#f4f4ef`. The seventh swatch opens `@zyme`'s `ZColourPicker` (`core/app-feel.md` §3.6, #396) on the board's colour: a drag in its saturation and lightness square or its hue strip is taken when it's let go, and its hex field (`#rrggbb` or `#rgb`, the `#` optional, either case) on Enter, each one undo step, so a drag isn't a step per pixel; hex that isn't a colour puts back the board's. Escape or a press outside closes the picker and gives the board its keys back; the panel stays. *Until #396 a bare hex field took the colour as it was typed.* The grid is one Slint `Path` under the pictures, in the view's pixels, made again only when the camera or the grid changes: every 32 board pixels at 100%, doubled as the view zooms out until lines are at least 28 screen px apart (so 28–56 px), halved zoomed in down to 4 board pixels; lines 1 px, dots 2 px squares, on whole pixels; white on a dark ground and black on a light one (by luminance), lines at 11% and dots at 22%. Saved as the manifest's `board` (`core/file-format.md` "A board's look"), each field only once it's set, `{}` with neither (the mark, [228]); a value Viz doesn't read shows the default and is dropped on save. A change of look ends a gesture under way and is a step of the whole board (pictures and look), so undo puts back either.
- **Keys:** Import… is I (Promise's and Z's import key); Mod + A / Mod + D select all / nothing, Esc selects nothing (or, mid-drag, puts the drag back). New has no key, as in Promise and Z.

## 4. Open questions

- Should the board remember its camera (zoom and where it was) in the piece? (It now keeps its look in the manifest's `board`, where a camera could go.)
- Grouping, alignment and arranging tools (tidy into a grid, align edges)?
- Notes or labels on the board?
- Crop a picture without changing its pixels (a crop rectangle in the transform)?
- Opacity, or "always on top" over Z?

## 5. Ideas

- Drag a picture out of Viz into Z (it's a file with lineage already).
- A board as Z's input: draw from a board's pictures.

## 6. Research

- Look ([111]) and its camera; Z's Move handles, turn zone ([90]) and group transforms ([102]) in `zyme-canvas`.

## 7. MVP

**Built 3 November 2026** (`crates/zyme-viz/` 0.1.0, `zyme-format` 0.5.0, `zyme-app` 0.10.0, Z 0.24.1, in `zyme-desktop` 0.3.5; #183):

- **The window** as in §3, with the drop frame (dark and light, as the canvas's) while files are over the board; drops are always a copy.
- **Tested** (`src/board.rs`, `src/camera.rs`, `src/keys.rs`, `src/incoming.rs`, `src/tests.rs`): arrivals cascade and are selected, and a too-big one is scaled to the view; a click selects, Shift and Mod add and take out, a drag moves as one step; a band selects what it touches, turned pictures by their outlines; a corner scales keeping the aspect and, with Shift, freely, the opposite corner staying; just outside a corner turns about the centre and Shift snaps; several scale and turn about their box; flips mirror on screen; arrange in all four ways; Esc puts a drag back; the levels halve toward the size on screen; the document is the pictures' bounds, lent and given back. Through the window: files dropped land at the point (one skipped, its count in the status); a paste of Files' copy lands; a press and drag on a picture moves it, H flips, Mod + Z undoes, Delete removes, the Keys sheet is modal; New asks twice; every menu id is an item; a board saved, opened again (the same places, transforms and full-size pixels), moved and saved in place, and read flattened through `zyme_thumbs` (what Files and Promise see), its canvas the bounds.
- **Board settings** ([141], `zyme-viz` 0.2.0, `zyme-format` 0.8.0), tested (`src/look.rs`, `src/board.rs`, `src/keys.rs`, `src/tests.rs`): hex read and written; the spacing at every zoom is at least 28 px and under 56 (or the 4-pixel floor); the grid's commands pan with the camera; a look is one undo step and written only where it's set; through the window, File ▸ Board settings… opens the panel, a colour typed (`#rgb`, any case; a half-typed one ignored) and a grid chosen apply at once, Mod + Z and Redo take them back and forth, Esc closes the panel; a board saved with a look opens with it, and a second board (saved without one) opens with the old look and, saved unchanged, writes the same manifest. Not felt: the grid's look at various zooms, the swatches, the panel's place, and the field on a live desktop (only built in release). **The colour picker** (`zyme-viz` 0.5.0, #396), tested through the window: the panel's last swatch opens it, `#406080` typed and Enter is the board's colour and lights that swatch, the hue strip reads 210, a drag in the square to its top is white only once let go, Escape closes the picker and not the panel, and Mod + Z takes back the drag's colour and then the typed one. Not felt: the picker on a live desktop.
- **Pieces as one picture** ([228], `zyme-viz` 0.4.0, `zyme-format` 0.12.0), tested (`src/board.rs`, `src/tests.rs`): boards told from pieces (marked, an old board by its shape, an empty one; a piece hanging past its canvas, one short of its edge, one with a multiplied layer); a piece opens as one picture at its own size with nothing to undo; through the window, a Z piece with a layer hanging past its canvas, opened and dropped, is one picture of the canvas frame, opened on an untitled board whose save asks where and leaves the piece untouched; a board dropped on a board is one flat picture the size of its bounds; a board saved before the mark opens with its pictures apart and is marked on its next save. Not tried in a live window.
- **Gaps:** the image-data paste (arboard) and drops from other programs weren't tried on a live desktop (the author's was in use); the window was only started and screenshotted on Qt offscreen. No camera saved in the board; no closing prompt for an unsaved board; saving runs on the UI thread (a board of many new large pictures pauses while their chunks are encoded); the board's pictures are held twice in memory (the layer's pixels and Slint's levels); a picture opened from elsewhere shows its blend as Normal (it's kept, and saved); a stale image on the system clipboard is pasted before files copied in Files since; bilinear turns and the 2 × 2 levels are good, not the canvas's resampling.

## 8. Connects to

- **file-format:** a board is a `.zyme` piece, its pictures' transforms the format's.
- **files:** pictures dropped from it, its copies pasted, its picker for Open and Import, its save dialog; it thumbnails a board flattened.
- **z:** opens a board flattened, its transforms baked in.
- **thumbnails:** `zyme_thumbs::picture` reads every picture (a `.zyme` flattened).
- **io:** its `io.json` entry, `viz`, names where Save opens.
- **app-template:** made with `zbuild new viz`, on `zyme-app`; `@zyme/canvas.slint`'s `Grip` and `TurnCursor`.
