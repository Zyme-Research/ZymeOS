---
type: app
status: building
priority: P1
constraint: depth
platforms: linux, mac, windows
connects: [app-feel, file-format, brush-format, promise, io, app-template]
updated: 2026-10-27
---

# Z

*Named 24 October 2026.*

## 1. Purpose

**Z is meant to be Zyme's Photoshop, for collage** (the north stars are §2a). The main workstation for making collages, used in production every day: it takes in images and lets you blur, smudge and meld them together in layers, push their colour around, and finish the whole composition with adjustments over everything. It does that one thing very well, and only that: it's built for collage, not for drawing.

It's also the **master** canvas. Every other canvas app is a derivation of it: a separate app on the same canvas (`zyme-canvas`) with a different flavour of limit that compels the work (Promise's budgets and no undo; a Rust Zyme Draw's cards). Z itself carries Zyme's sensibility, not a limit. Building Promise kept surfacing the same atoms (the camera, how a brush behaves, warp, resizing, keys) that had nothing to do with Promise's opinion; Z is where they're settled once.

## 2. Decided

*24 October 2026 (`decisions-log.md`). Only the structural calls; what Z should become is §2a.*

- **Z is the master canvas, and derivations are separate apps on `zyme-canvas`.** *That keeps `CONTEXT.md` §4's [decided] "separate applications sharing a file layer, rather than one shared-canvas process with plugins".* Limits (budgets, chance, time) belong to derivations, not to Z.
- **Undo is a switch.** `zyme-canvas` implements undo, and each app turns it on or off: on in Z, off in Promise. *Revises `CONTEXT.md` §4.1's "recoverability is not a design goal" for canvas apps: it's available, never a default the format promises.*
- **Any canvas size** *(25 October 2026)*. New asks for width × height, with presets (4:5 1600 × 2000 among them) and the last choice remembered; **Canvas size** changes it at any point, around an anchor, with what falls off overhanging. *The fixed 4:5 came from Zyme Draw and the server's 1024 squares, and was never a principle; a fixed size is a derivation's limit (Promise keeps it).*
- **The feel rules are `core/app-feel.md`**, and Z is where new ones are found and tested first.
- **Promise is parked** and keeps working as it is, now on `zyme-canvas`.

## 2a. North stars

*The author, 24 October 2026: an impression of what Z is meant to be, to steer by. Directional, not a spec: none of it is a commitment that a feature exists, and most of the real decisions come one feature at a time, in production.*

- **Zyme's Photoshop, for collage.** The main workstation for making collages, used in production every day, with the author's design sensibility (`core/app-feel.md`). Collage, not drawing.
- **Brushes that work the pictures, not drawing tools.** Blending, blurring, smudging, erasing and their kin; no pencil, pen or paintbrush. *Z makes collages from images rather than marks of its own.*
- **Colour as a big part of it:** colour changes, post-processing and modulations, on layers and over the whole composition.
- **Adjustment layers, as in Photoshop, any time:** whole-canvas blur and noise, colour, hue/saturation/value, brightness/contrast, added anywhere in the stack whenever you want them. *Not "finishing layers" applied once the composition is committed: that's a constraint, iOS Zyme's, and Z has none. A derivation could take it up.*
- **Its sources are Zyme Draw and iOS Zyme**, the Swift app the author works in, which has a similar flow.

## 3. Leaning

- **Grows one feature at a time.** Each new feature's feel is settled here and written into `core/app-feel.md` before a derivation adopts it.
- **Colour brushes as well as adjustment layers:** Zyme Draw's Bruise (hue, saturation and brightness painted in through the same reveal engine as blur and noise) is the obvious first colour brush.
- **Derivations, as they're known now:** Promise (budgets, no undo), a Rust Zyme Draw (cards and decks), later constraint packs.

## 4. Open questions

- **Adjustment layers in `.zyme`** *(parked, 24 October 2026)*. Rumination [70] (#114) worked out a design (a live layer of settings applied to everything below, with an amount and a mask every brush paints; `core/file-format.md` §3), framed as "finishing layers". The author then parked it: the finishing idea is iOS Zyme's constraint, and Z wants plain adjustment layers usable any time. The design is a starting point, not a decision; #117–#119 hold it, proposed.
- **Which adjustments:** hue/saturation/value, a colour wash and curves/levels first (direction); LUTs, colour balance, gradient maps later if production asks for them.
- **What iOS Zyme brings:** its radial menu, pull-to-commit flow and manipulations; the Swift repo isn't in reach of this machine yet.
- **What's base and what's opinion**, case by case: random import, the blend modes (the canvas size is settled: any, in Z) (rumination [65]).
- ~~**Undo's shape:** per gesture, how deep, how much memory.~~ *Settled by #110 ([68]): one step per gesture, 100 steps in 256 MiB by default (`zyme_canvas::Cap`), oldest first; see Built.*
- **Where Z ships:** with the OS, or not; and whether it's ever limited.

## 5. Ideas

- Derivations as "opinion files": a short description of limits and tool set that Z can run, so trying an opinion is cheap before it becomes its own app.
- Z as the reference that every derivation's feel is checked against: same gesture, same result.

## 6. Research

- **Zyme Draw** (`github.com/stewratt/zymeDraw`): the source of most of the feel (`core/app-feel.md` §6), and of the colour brushes (Bruise) and its colour adjustments with an influence slider.
- **iOS Zyme** (Swift): the author's own working tool, with a similar flow (`CONTEXT.md` §3: pull a server image as a layer, manipulate it through a radial menu, pull again to commit). To be harvested once its source is in reach.
- **Photoshop:** adjustment layers (Hue/Saturation, Color Lookup with LUTs, Curves), the capabilities Z keeps for collage.
- Promise (`apps/promise.md`): the canvas Z was extracted from.
- `CONTEXT.md` §2, principle 9: "a diversity of personalities around one purpose, plus a few robust tools that go deep in a narrow domain."

## 7. MVP

1. ~~**Extract `zyme-canvas` from Promise**, with Promise unchanged on top of it.~~ *Done (#108, [66]): `crates/zyme-canvas/` 0.1.0; Promise 0.9.1 runs on it. An app wires a `Canvas<T, B>` with its own tool set (`Tool`, each mapped to a `Kind`) and an optional `Budget` (`Unlimited` for none).*
2. ~~**Z itself**: a new app on `zyme-canvas` with Promise's tools, no budgets.~~ *Done (#109, [67]): `crates/zyme-z/` 0.1.0, in `zyme-desktop`. See Built.*
3. ~~**Undo as a switch** in `zyme-canvas`: on in Z, off in Promise.~~ *Done (#110, [68]): `zyme-canvas` 0.2.0, Z 0.2.0; Promise unchanged. See Built.*
4. ~~**Any canvas size** ([79]): the size a piece's own, New's sheet and Canvas size.~~ *Done (#122, [79]): `zyme-canvas` 0.3.0, Z 0.3.0; Promise keeps 1600 × 2000. See Built.*
5. ~~**Selections** ([81]): a greyscale mask with cut, copy, delete, invert and feather, the base for the cutout tools ([80]).~~ *Done (#128, [81]): `zyme-canvas` 0.4.0, Z 0.4.0; Promise unchanged. See Built.*
6. ~~**Marquee and lasso** ([82]): rectangle and ellipse, freehand and polygon, on the selection mask.~~ *Done (#129): `zyme-canvas` 0.5.0, Z 0.5.0; Promise unchanged. See Built.*

**Built 24 October 2026** (`crates/zyme-z/` 0.1.0, in `zyme-desktop`; #109):
- **The window:** Promise's layout without its opinion. The tools down the left (V, B, N, E, S, W, Promise's letters, named on hover), each showing its key and name and never fading. The canvas in the middle. On the right, the tool's settings (size, softness, strength, and blur's radius) and the layers, top first, with the current layer's blend mode as five buttons (Normal, Multiply, Screen, Darken, Lighten). Along the top: **Import**, **Open image…**, the status line, Keys, Settings (Z's input and output folders), New, Save and Save As. Title and label: Z.
- **Every tool, no limits:** the canvas is `Canvas<Kind>` with no budget (`Unlimited`): Move (with its resize handles: corners free, Shift keeps the aspect, edges one axis), Blur, Noise, Erase, Smudge (Blur and Smudge reach the whole canvas), Warp (its lattice kept between drags) and the blend modes. No stroke counts, no fading, nothing spent.
- **Pictures, two ways:** **Import** (I) draws one at random from the input folder (`zyme_io::Draw`, as Promise does, with no import limit); **Open image…** (Mod + O) asks Files' picker (`zyme_app::pick_file`, PNG, JPEG, WebP or a `.zyme` piece). Either way it's read and fitted on a thread of its own (a piece flattened) and lands as the top layer, named after its file, with its path as `derived_from`; the first of a piece fits the view. One at a time: both buttons wait while a picture is being chosen or read.
- **Save and Save As** write `.zyme` as Promise does, opening in the output folder the first time; Save waits for a warp or a resize being dragged to land. New asks twice on an unsaved piece. Its folders are its own `io.json` entry, `z` (`~/Zyme/Default` in, `~/Zyme/z_output` out by default), edited in its Settings panel and followed within a second.
- **The keys, camera, brush sizes and feel are `zyme-canvas`'s**, identical to Promise's: Ctrl/Cmd + scroll zooms to the cursor, Space or Ctrl/Cmd + drag pans, 0 fits, `[ ]` (Shift ±10) and Shift + drag size the brush, Esc backs out a press that hasn't marked, `?` the Keys sheet, Shift from winit. Z's table (`src/keys.rs`) is Promise's plus Mod + O (and, since, Mod + Z, Mod + Shift + Z and Mod + Shift + C).
- **Shared, so the two can't drift:** the canvas on screen (the picture, the layers past the edge, the crop matte, the lattice, the handles and their cursors, the ring and the pointer) is zyme-app's `@zyme/canvas.slint` (`CanvasView`, filled through its `CanvasState` global, which also holds the `KeyPress`, `KeyRow`, `Node`, `Bounds` and `Loose` structs), and the Rust glue that fills it and answers its callbacks is `zyme_canvas::canvas_glue!(App, Studio)` (`redraw`, the `show_*`, `ask_frame`, `key_press`, `wire_canvas`). Promise (0.9.2) uses both.
- **Tested without a window** (`src/tests.rs`): 40 strokes of each brush and 40 warp drags each start and mark; 40 moves and four handle resizes work; each blend mode flattens differently; Import draws from Z's folder and Open image… lands a picture and a `.zyme` from elsewhere, each with its path as lineage; the saved `.zyme` shows each layer's line back to its file through `zyme_files::lineage`, as Files' inspector reads it. The window itself hasn't been driven by hand yet.
- **Undo** *(25 October 2026, #110)*: Mod + Z undoes and Mod + Shift + Z redoes, through the key dispatcher (and the Keys sheet), one step per gesture: a brush stroke, a warp drag, a resize, a move, an import, a blend change. It's `zyme-canvas`'s switch (`Canvas::with_undo(Cap::DEFAULT)`); Promise leaves it off and holds nothing. A step keeps only what changed, found by comparing the layer at the release with a copy taken at the press: its props, and the rectangle of pixels that differs, before and after (a stroke inside a layer is its patch; a move is its props alone; a stroke that grows the layer past its edge and trims it back keeps its new bounds exactly, overhang included). An import keeps its layer only once undone. The history holds at most 100 steps in 256 MiB, oldest first (a whole-canvas stroke is about 25 MB, a usual one well under 1); a new gesture ends the redos; New starts a fresh history. Undo waits for a press to end, and undoing pixels drops that layer's kept warp lattice (the next warp starts fresh over the pixels it's back to); undoing a move or a blend change keeps it. A step that holds a whole document (`Piece::record_whole`) is there for a change no smaller step can hold; Canvas size ([79]) needed less. The press's copy and the release's comparison add about 1 ms and 1.5 ms on a 1600 × 2000 layer (`undo_timing`). Tested byte for byte: every gesture undone and redone, in the canvas and through Z's keys.
- **Any canvas size** *(25 October 2026, #122)*: the size is the piece's own. `zyme-canvas`'s `Piece::new(width, height)` and `Canvas::new(tools, budget, size)` take it from the app, and the flatten, the two views, the dirty rectangles and their clipping, the fit of a new picture within 65%, the cascade, Blur and Smudge reaching the whole canvas and the camera's fit all follow it; `canvas_glue!`'s `redraw` keeps `CanvasState.canvas-width/height` on it, so the canvas on screen and the crop matte do too. **New** (still asking twice on an unsaved piece) opens a small sheet: presets **4:5** (1600 × 2000), **Square** (2048 × 2048), **3:2** (2400 × 1600), **2:3** (1600 × 2400) and **16:9** (2560 × 1440), and width × height typed in pixels, 64 to 8192 a side, any whole number (odd ones stay odd); Enter or Make takes it, Esc or Cancel leaves the piece as it is. The size New last made is remembered in Z's own `<config>/zyme/z.json` (`{"new": {"width", "height"}}`, written as zyme-io writes `io.json`, whole and renamed in; `io.json` still holds folders only) and Z starts at it. **Canvas size…** (along the top, or **Mod + Shift + C**) opens the same sheet at the piece's size with a nine-point anchor, the middle by default: every layer keeps its pixels and moves with the anchor (none at the left or top, the whole change at the right or bottom, half of it rounded down in the middle), so what falls past the new edge hangs off and shows with Move ([76]), and the camera refits. It's one undo step, keeping only the two sizes and the shift (`Step::Canvas`, no pixels; cheaper than a whole-document step, which would have copied every layer), and undo or redo puts back the size, the fit, the view and every layer exactly. A press under way lands first, as Save waits. Save writes the piece at its size. A picture being read when the size changes is fitted to the size at the moment it was asked for. Tested at more than one size: `zyme-canvas`'s placing, drawing, reaching, overhang and save at 1600 × 2000, 2400 × 1600, 1200 × 2400 and 777 × 333, and Canvas size grown, shrunk and turned at each of the nine anchors, undone and redone exactly; Z's New at each preset and a typed size, made, worked by every brush and saved.
- **Selections** *(27 October 2026, #128)*: a selection is a mask the canvas's size, a byte a pixel, white selected and the values between partly selected, owned by `zyme-canvas`'s `Canvas` (`selection::Selection`); none is nothing selected, and a mask that selects nothing is none. It's never saved in `.zyme`, and changing it isn't an undo step. The SELECTION panel under the tool's settings, and Photoshop's keys through the dispatcher (and the Keys sheet): **All** (Mod + A), **None** (Mod + D or Mod + Shift + A), **Invert** (Mod + Shift + I; nothing inverts to everything, everything to nothing), **Feather** (Shift + F6, by the Feather slider's radius, 1–100 px, 10 by default: a Gaussian of the mask with that sigma, as the Blur tool's radius, the canvas's edge held so a selection reaching it stays selected there), **Delete** (Delete or Backspace: the current layer's alpha falls by how selected each pixel is), **Copy up** (Mod + J) and **Cut up** (Mod + Shift + J): what's selected of the current layer, never the composite, each pixel as opaque as it was times how selected, becomes a new layer directly above it at the same place, trimmed to the selection's bounds within the layer, named `<layer> copy` or `<layer> cut`, with its blend, opacity and lineage, and worked on. Delete, Copy and Cut are each one undo step (a cut is its layer's change and the layer added, `Step::Many`); nothing selected of the layer does nothing and says so. The ants follow the mask's 50% contour on the lines between pixels, a hairline at any zoom, dashes about 4 screen px long (a power of two in canvas pixels, so they're remade only when the zoom crosses an octave or the selection changes) in two sets drawn black and white, swapped every 300 ms. A selection is dropped by New and by a Canvas size or its undo (it was made for the other size). Tools that make selections ([82] marquee and lasso, [83], [88]) build a canvas-sized mask and hand it over with `Canvas::select(mask, Combine::{Replace, Add, Subtract, Intersect})`. Costs at 1600 × 2000 (release, `selection_timing`): making a selection (its contour) ~15 ms, a feather of 10 ~50 ms, the ants well under 1 ms.
- **Marquee and Lasso** *(27 October 2026, #129)*: two tools in the left column, **Marquee** (M) and **Lasso** (L), each with a mode switch in its settings (Rectangle or Ellipse; Freehand or Polygon), a **Feather** (0–100 canvas px, 0 by default, a Gaussian as Feather's) and **Anti-alias** (on by default), its own. A drag (a marquee corner to corner, on whole pixels; a freehand lasso closed with a straight line at the release) or a polygon (each click a corner, a press's drag moving it; a click on the first corner or Enter closes it, Esc cancels it; between clicks its next side follows the pointer) makes a mask that replaces the selection, or with **Shift** at the press adds to it, with **Mod** subtracts, with both intersects. Shift pressed during a marquee's drag makes it a square or a circle. To these two tools Ctrl/Cmd is Mod, not the hand; Space still pans. A drag under 6 screen px a side is a click, which deselects (with a modifier, nothing). While drawn, the outline shows as ants of its own. They need no layer, make no undo step, and the SELECTION panel's operations work on what they make. It's `zyme-canvas`'s `outline` (`Kind::Marquee`, `Kind::Lasso`); [84]'s magnetic lasso is to be a third Lasso mode.
- **Gaps:** undo has no button or menu, only the keys; Open image… takes one picture at a time; the shell's glyph is `Z` alone (the others are two letters). The size sheet has no "keep the aspect" link between its fields, and no unit but pixels; Canvas size doesn't crop layers to the new canvas (what falls off only hangs off, and is saved with the piece); there's no Image size (resampling every layer) yet. Selections: no quick select, magic wand or magnetic lasso yet ([83], [84]); a selection can't be moved or transformed once made, and the marquee draws only from a corner (no from-the-centre, Photoshop's Alt); the outline preview and the polygon's hover weren't checked by eye; Delete, Copy and Cut reach only the part of a layer on the canvas (what hangs off is never selected); with nothing selected, Copy doesn't duplicate the layer as Photoshop's Mod + J does; the ants weren't checked by eye, and a very ragged mask makes long path strings. Very large canvases (8192²) cost 256 MB for the flatten alone, and a Blur or Smudge stroke grows its layer to the whole canvas: untested in the window at that size.

## 8. Connects to

- **app-feel:** the rules it settles and tests.
- **file-format:** writes `.zyme` like Promise; adjustment layers would need a new layer kind (§4).
- **promise:** its first derivation, rebuilt on `zyme-canvas` once that's stable.
- **brush-format:** brushes, later.
- **io:** its input and output folders, as every app.
- **app-template:** a canvas derivation may get its own template (`zbuild new --canvas`).
