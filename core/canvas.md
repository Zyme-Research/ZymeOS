---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [file-format, brush-format, app-feel, app-template, z, promise]
updated: 2026-11-10
---

# Canvas

*`zyme-canvas`, the canvas every image-making app is built on (24 October 2026, extracted from Promise in #108). Its history lived in its `components.md` row until [135]; this file holds it now. How a canvas app should feel is `core/app-feel.md`; Z's interface on top of it is `apps/z.md`.*

## 1. Purpose

**One canvas, many opinions.** Z is the master canvas app, every feature with no limits; Promise and a Rust Zyme Draw are derivations that add a limit each. What they share lives here, once: the camera, layers and flattening through `zyme-format`, the brush engine, selections, masks, transforms, undo and the keys. *Most of what was settled while building Promise had nothing to do with its opinion.*

## 2. Decided

- **A shared crate, separate apps** (24 October 2026). Z and every derivation are separate binaries on `zyme-canvas`. *Keeps `CONTEXT.md` §4.3's "separate applications sharing a file layer"; the rejected alternative was one app with opinion presets.*
- **No opinions of its own.** Budgets, tool sets and limits belong to the apps on top. Features that would change a derivation come behind a switch, off by default: `transforms`, `picks`, `adjustments`, `confined`, mirror. Z turns on all but `confined`; Promise turns on `transforms` ([206]), while a picture is in hand, and `confined` ([208]). Promise's whole-canvas effects ([207]) need no `adjustments`: they bake an effect into a layer's pixels and never make an adjustment layer.
- **Undo is a switch,** implemented once and turned on or off by each app (`Canvas::with_undo`; Z on, Promise off). One step per gesture, storing only what changed, 100 steps in 256 MiB. *Recoverability stays a convenience an app may turn on, never a default the format promises (`CONTEXT.md` §4.1).*
- **Kept poses are a switch, beside undo** ([206], `Canvas::keeping_poses`, `Piece::keeps`): on (the default, Z's), a turn's or distort's pose and a warp's lattice are kept beside the layer between gestures, so the next one maps from the source; off (Promise's), nothing is kept, so every release resamples the layer's pixels as they are and a second warp starts from the warped pixels with a straight lattice. One switch for both, since a lattice is a warp's pose. It carries over `Canvas::clear`, as undo does. Esc during a drag puts the layer back either way, and the drags keep [179]'s overlay. *Promise commits wherever it can (`apps/promise.md` §2): a 10° turn and back is byte for byte the source kept, and about 60% softer not (`a_turn_there_and_back_softens_only_without_kept_poses`).*
- **The piece is any size,** the app's choice (`Piece::new(width, height)`); `Canvas::resize_canvas(size, Anchor)` changes it around one of nine anchors as one step. What New offers is `size` ([223], moved from Z): the presets (4:5 1600 × 2000 first), 64–8192 a side, a typed size read, and the sizes New made lately (`Remembered`, [248]): the five most recent distinct ones, newest first, a size used again moved to the top, one list for every app with a New sheet, kept under `recent` in `<config>/zyme/canvas.json` beside `io.json` and read again each time the sheet opens, so a size made in Z is offered in Promise at once. New opens on the newest and lists them beside the fields; with none, it opens on 1600 × 2000 and lists nothing. Canvas size neither offers nor records them. *The 4:5 came from Zyme Draw and was never a principle (25 October 2026). Promise takes any size too since [223], chosen once at New, and never calls `resize_canvas`.*
- **The canvas on screen is shared:** `@zyme/canvas.slint`'s `CanvasView` and its Rust glue `canvas_glue!` in `zyme-app` (#109), used by Z and Promise.
- **Pixels are drawn on the CPU and handed to Slint as an image.** *Every app runs on Slint's Qt backend, which has no wgpu surface (`CONTEXT.md` §4.5).*
- **Only what the view shows, at its own pixels** (#303, [178], answering #197's question, [125]: a view-sized image, not wgpu off-screen compositing). `zyme_canvas::view` keeps, beside the full-resolution flatten that saves and exports read, the canvas on white halved again and again (each level the 2 × 2 average of the one before), and samples the view from them at the view's physical pixels: from 100% up the canvas pixel under each screen pixel (pixels as squares), zoomed out bilinearly from the smallest level at or above the size on screen. `CanvasView` draws it 1:1 at `view-x`, `view-y`; the camera reaches `CanvasState` with the image, so the matte, ants, handles and lattice move with it. A dirty rect refreshes the levels and the view only where it reaches; a pan or zoom re-samples the view without flattening. *At 4096² Qt converted and scaled the whole canvas every frame, which cost more than Z's own work: a brush's p95 went from 28–40 ms to 5–16 ms, a Move's from 62 to 28 ms (`core/performance.md`). wgpu off-screen would still have had to hand Qt an image, and it's the handoff that cost.*
- **A drag is shown at the view's pixels and flattened once, on release** (#304, [179], `zyme_canvas::overlay`; `core/performance.md` rule 4). A Move, resize, turn, distort or warp holds, at its press, a view-sized picture of everything under the layers it moves (the flatten `hold_below` or `hold_group` makes, averaged down) and the layers over them at the view's size (plain ones in a row as one picture, one in another blend mode on its own, an adjustment layer as itself with its mask sampled, a blur's radius and a grain's cells scaled to the view). Each frame draws the moving layers straight into the view (a Move's pixels, averaged down once at the press, at their new corner; a resize's, turn's, distort's or warp's preview where it stands) between the two and composites them as a flatten does, then lays it on white; no full-resolution flatten and no `warp::enlarge` until the release, which flattens where the layers were and are, exactly as before. The layer keeps its pixels till then; the preview's rectangle stands in for it (`rect_of`, the handles, what hangs off the canvas). The result, undo and the kept pose are unchanged (`a_drag_shown_as_an_overlay_ends_as_before`); a frame is within about one level of the full-resolution one on average (`an_overlay_looks_like_the_flatten`). *At 4096² a Move's p95 went from 28–31 ms to 4–5, a resize's from 33–34 to 7–8 (`core/performance.md`).*
- **Frames are paced** ([178], `zyme_canvas::pace`): at most one per 16.7 ms, and not within 6 ms of the last handoff, so Qt paints each before the next is made; one is on its way at a time and draws every change since the last. Moves are stamped as they arrive.
- **A brush works only what it reaches, a tile at a time** (#305, [180], `zyme_canvas::tiles`; `core/performance.md` rules 3 and 6). A reveal stroke (Blur, Noise, Erase, the mask Brush) keeps, per 64 × 64 tile the first time a dab reaches it, the layer's pixels as the press found them, its mask and its effect there (a blur's from a window reaching as far as the blur, `reveal::blur_part`; a grain's per pixel, the same grain a generator run across the layer made); Smudge keeps the pixels the same way. A dab's rows of tiles (Smudge: its square's rows, each pixel touching only its own slot of the pickup) go to threads in bands, as `zyme_format`'s flatten bands its rows (at most 8 threads, at least 64 K pixels a band, spawned per dab); the falloff is a 4096-entry table read between two entries; pixels go through slices; a byte is rounded by an add and a convert. The output is within one step a channel of before (`the_tiled_stroke_is_the_stroke_it_was`, `the_banded_smudge_is_the_smudge_it_was`). The press copies nothing: undo's snapshot of a brush stroke (`Piece::begin_stroke_step`) takes its pixels at the release from the stroke's tiles (`Snapshot::within`, only the rectangle they span), or the whole buffer a bake or a grow replaced; the bake takes the pixels kept through the adjustment as the layer's (`zyme_format::Layer::bake_adjust`) and redraws nothing, since the flatten made them the same way (`a_bake_shows_the_same`); `below` is flattened by tile as frames need it (`Piece::hold_area`) and whole only for what reads it whole (a drag's overlay, a blur adjustment's averaged-down effect). *A 4096² press spent 21–166 ms copying, masking and blurring the whole layer before a dab fell; now 4–13 ms, Blur's first at a new size up to 17 (`core/performance.md`, `brush_timing`).*
- **A brush stroke works wherever it's pressed** ([246]): a press off the current layer's bounds starts the stroke as one on it does, and it works the picture from the first dab that reaches it, so an edge can be erased by coming in from outside. A stroke that leaves and comes back on is still one stroke, one use and one undo step. One whose dabs never reach the layer's bounds as the press found them (before Smudge and Blur grow it; a blur's spread past them counts) changes nothing: no pixels, no use spent, no undo step, nothing unsaved (`Canvas::touched`; `a_stroke_pressed_off_the_picture_works_where_it_crosses_in`, `a_stroke_that_never_reaches_the_picture_changes_nothing`).
- **Brushes confined to the selection are a switch** ([208], `Canvas::confined`): on (Promise's), a brush stroke on the pixels with a selection reaches only inside it: the press holds the layer as it is, and each step puts back what it changed outside the selection, mixed by how selected each pixel is on a feathered edge (`selection::confine`). Off (the default, Z's), a stroke reaches across, selection or not, as before. A stroke on a mask is never confined. *A selection is what Promise cuts with (`apps/promise.md` §2); in Z it's a thing to copy, cut and mask with, and its brushes stay as they were.*
- **Adjustment layers are part of the stack** behind the `adjustments` switch (#118, [133]). Painting them never touches pixels; every brush paints the mask.
- **Masks are painted with a greyscale Brush** (author, 5 November 2026, #255, [153]): `Kind::Brush` paints the targeted mask with its foreground grey, black hiding and white showing, and nothing else (off a mask its press misses). `Canvas::greys` (`Greys`, black over white to start) holds the two; an app swaps them (X) and resets them (D). Erase on a mask hides, the same as black; Noise grains a mask as a texture of its own, no longer the way to paint one back. *Erase-to-hide and Noise-or-Restore-to-reveal was unintuitive; photo tools paint masks with a brush.* `Canvas::take_brush(fore)` puts it in hand with a chosen foreground, for an app's own reasons (Z's Hide all on an adjustment layer takes white; [155]).
- **Clip to canvas is one state, the canvas's** (`Canvas::clip`, `zyme_canvas::clip`; author, 5 November 2026, #252, [150]): on by default, hiding layer pixels past the canvas's edge; off, they show dimmed under the matte. The same for every tool; Move no longer shows them by itself (it did from #123, [76]). Display only: nothing kept, saved or exported changes. Z flips it by C (`keys::clip`) and a button at the right end of its options bar through `studio_glue!`'s `toggle_clip`, and remembers it app-wide under `clip` in its own settings file (`zyme_io::settings`, `<slug>.json` beside `io.json`), never in `.zyme`. Promise has none since [202]: its canvas keeps the default, and its edge crops at the commit.

## 3. Leaning

*The executors' choices, consistent with the codebase; open to change.*

- **Held keys come from the window's key events on Qt** (`CanvasState.modifier-key`, `keys::modifier_key`, a Caps Lock release letting Shift go) and from winit's modifiers on the fallback (#176, 0.16.0).
- **Repeated transforms don't compound blur** with poses kept (the switch above): a layer's `Pose` (or its warp lattice) is kept beside it and mapped once at the release.
- **Redraws keep each shown layer's adjusted pixels** (`zyme_format::Layer::keep_adjusted`) except the ones a gesture is changing, which are adjusted only where they're painted.
- **A Move's frame draws only what moves** ([162]; since [179] only where there's no overlay: Mirror's twins following, the mask viewed alone, a layer transformed the old way): the layers under what it moves are held flat (`hold_below`, and for a group under its lowest layer, `hold_group`), and the plain layers over it (normal blend, no adjustment layer among them) are held flat as one picture laid on top (`hold_above`). Over-compositing is associative to within rounding, so what was drawn from that picture is drawn exactly once the Move is let go, as an averaged-down blur's is (`coarse`); the release's pixels, undo and kept pose are as before. A resize, turn or distort of a layer with an adjustment previews from its pixels adjusted once at the press (`zyme_format::Layer::set_adjusted_pixels`, `zyme-format` 0.10.0): a frame never adjusts it again, and the release maps the real pixels. The preview stays at the display scale, as before. *A resize on an HSL layer adjusted the whole enlarged preview every frame, and its overhang again on one thread; a group's Move flattened the whole stack.*
- **A blur adjustment reaching past `EXACT_REACH` (24 px)** is mixed in from an averaged-down effect while its mask is painted, and drawn exactly at the release. A settings drag draws a blur averaged down near the display scale. HSV and Noise are drawn exactly as they move.
- **A blur of radius 8 or more is three box blurs** (`zyme-format` 0.9.1, [156]): extended boxes (Gwosdek et al.) with the Gaussian's variance, in integers so an area matches the whole, threaded in bands across and strips down; within 4 bytes a channel of the exact kernel, which still draws radii under 8. A full flatten costs about the same at any radius (table below). *Settles [133]'s open question on the exact blur's cost.*
- **Noise lays one ±90 grey offset per canvas pixel** (white noise; strength 0.15, Zyme Draw's own; #211, [128]). *Since [178] the view averages zoomed out, so pixel grain keeps about a third of its amplitude at zoom 0.38–0.45, half at exactly 0.5 and a sixth at 0.2 (a 4096² canvas's fit); whole from 100% up. Before, Qt's bilinear scale aliased it through at about ⅔. Whether Noise's grain should grow for the fit view again (as [59]'s 4 × 4 cells were, for a box-averaging screen) is the author's call.*

## 4. Open questions

- **`pub(crate)` and splitting `canvas.rs`** (about 6400 lines) by gesture, folded into the next issue that touches it.
- What a derivation is built from, beyond switches: rumination [65].

## 5. Ideas

- A Rust Zyme Draw as the third derivation.
- Undo's budget set per app.

## 6. Research

- Zyme Draw (TypeScript), the source of the brush feel and the camera (`core/app-feel.md` §3.1, §3.3).
- Photoshop's selection, mask, transform and merge habits, followed where Z wants them (`apps/z.md` §6).

## 7. MVP

**As shipped: `zyme-canvas` 0.25.0.**

- **Camera.** A pasteboard round the piece; zoom to the cursor, pan, fit (`core/app-feel.md` §3.1).
- **Layers and flattening** through `zyme-format`: order (`Piece::move_layer`, `Piece::arrange` up/down/top/bottom, `keys::arrange` on Mod + ] and Mod + [); several selected layers beside the current one (`pick`, `pick_range`, `selected`), acted on together by Move, visibility, opacity, blend, duplicate, delete and arrange; merge (`Piece::merge`: Down, Selected, Visible, Flatten, through `zyme_format`'s own compositing; `keys::merge` on Mod + E and Mod + Shift + E); drops (`Piece::drop_layers`, `piece::read_dropped`, a `.zyme` flattened); opening a `.zyme` whole (`piece::open`, `Canvas::open`, flattened with `adjustments` off).
- **Brushes.** Reveal brushes (Erase, Blur, Noise, and the mask Brush laying a flat grey) and Smudge, warp with its kept lattice.
- **Brush tips** ([185]). A revealing brush's dab is the round falloff or a `.zb` mask (`Canvas::set_tip(tool, Some(stencil))`, per tool; `Kind::takes_tip`: Blur, Noise, Erase, the Brush; Smudge stays round). The tip is a `Stencil`, the Shape tool's type, so its halvings are made once when it's read; at each press it's scaled to the stroke's size in layer pixels on its longer side (`brush::Scaled`: the nearest halving at or above that size, sampled bilinearly, on threads), and the scaled table is kept for the next stroke of the same tip at the same size. A dab reads it per pixel between four values where the round dab reads `Falloff::at` (`brush::Dab`), kept at the mask's 16 bits as `f32`, white full effect; Softness doesn't apply. Its dabs fall every `Settings::spacing` of the size (5–200%, 25% to start); the round tip keeps 35% of the radius. Tiles, bands and the undo path are [180]'s, unchanged (`a_mask_tip_shapes_the_dab`).
- **Selections.** A whole-canvas 8-bit mask owned by the `Canvas`, never saved: Select all, Deselect, Invert, Feather, Delete, Copy and Cut to a new layer; marching ants along the 50% contour; `Canvas::select(mask, Combine)`. Tools: Marquee and Lasso (`outline.rs`), Magnetic lasso (`magnetic.rs`, a live wire over the layer's edges), Quick and Wand (`region.rs`), mask shapes (`shapes.rs`: a `Stencil` from a `.zb`, seven primitives, placed, scaled and turned, committed with `Canvas::place`). Photoshop's modifiers: Shift adds, Mod or Alt subtracts, Shift with either intersects; a sticky mode, Reselect, `load_selection`. `Canvas::part` for Export layer as PNG. The tools as one Select tool's seven kinds (`select`: `Member`, `MEMBERS`, `keyed` for Q), moved from Z in [208] so Promise's Select is Z's. The Shape tool's picker (the primitives, then the `.zb` shape library in `~/Zyme/shapes`, and shapes saved into it from a layer's alpha or brightness or from the selection) is `library`, moved from Z in [225] so Promise's Shape reads Z's library. `selection::confine` keeps a change to a layer inside the selection, for a confined brush and an app's own whole-layer change (Promise's ADJUST).
- **Masks.** The format's `Mask`, targeted per layer (`Piece::target_mask`), painted by every brush through an opaque grey stand-in; the Brush lays its foreground grey (`Greys`, swapped and reset by the app), Erase hides, Noise grains; carried by Move, resize and warp; `Canvas::mask_op` adds, makes from the selection, applies, deletes, switches, inverts, adds hidden; a mask-alone view.
- **Transforms.** Resize handles; turn just outside a corner (Shift snaps to 15°), distort a corner with Mod (a projective map; Mod + Shift skews), flip (`Piece::flip`), behind `transforms`; Move's picking (`Piece::shows_at`, `layer_at`, alpha over 25 after mask and opacity; `Canvas::double_click`; handles hidden off every layer) behind `picks`.
- **Mirror.** Linked twins across the centre (`mirror.rs`); every gesture's result flips onto the twins, one step; off by default.
- **Adjust.** `Piece::adjust_layer` sets the current layer's hue, saturation, lightness, brightness and contrast live; `settle_props` makes it one step, `revert_props` puts it back. Merge down bakes it in, and so does a brush's press on the pixels (`Piece::bake_adjust`, [172]): `Layer::bake_adjust` without the mask, inside the stroke's step, so no stroke runs on an adjusted layer (`pixels_mut` drops the kept adjusted pixels, and a busy layer was re-adjusted whole for every dab). Since [180] the kept adjusted pixels become the layer's and the old ones the step's, neither copied, and nothing is redrawn. A mask stroke leaves it live.
- **Renaming.** `Piece::rename_layer` renames a layer, trimmed, one undo step; an empty name changes nothing ([140]).
- **An effect baked, not layered** ([207], Promise's Image menu). `Canvas::bake_effect(effect)` (`Piece::bake_effect`) bakes a Blur, Noise or HSV effect into the current layer's own pixels, its adjustment baked first as Rasterise does, one undo step, without `adjustments`. The pixels are `piece::effected`: an adjustment layer of the effect, the layer's size, laid over the layer with `zyme_format::composite_area`, the same maths a flatten gives it in Z (a blur reading past the layer's edge from its edge, as a flatten reads past the canvas's), byte for byte for a canvas-sized layer (`an_effect_bakes_as_the_adjustment_layer_flattens`). Its mask is made in that one place, from the canvas's selection when there is one (`mask::made`), so a selection limits it. `Piece::set_layer_pixels` puts a layer's pixels back in place, for an app holding them while it previews (Promise's sheets). Z doesn't use either.
- **Adjustment layers.** `Canvas::add_adjustment(effect, hides)` puts a Blur, Noise or HSV layer above the current one, covering the whole canvas (its mask white) or, with a selection, the selection, which is then dropped; `hides` inverts it (Hide all, black with none; [155]). The Brush paints the effect in with white and out with black, Erase takes it out, Blur softens the edge, Smudge drags it, Noise grains it. `Canvas::adjust_effect` changes settings live; `Step::Effect` on release. Move, Warp, flip, apply/delete mask and Mirror duplicate don't apply; the merges bake it in. A change under a blur spreads by its radius.
- **Undo.** One step per gesture, `Step::Many`, `Step::Moved`, `Step::Order`, `Step::Picked`, `Step::Removed`, `Step::Whole`, `Step::Effect`.

**Built** (one line each; the detail is in the WORKLOG entry):

- Extracted from Promise (#108); the canvas on screen (#109); undo as a switch (#110, 0.2.0); any size (#122, 0.3.0).
- Selections (#128, 0.4.0); Marquee and Lasso (#129, 0.5.0); `Canvas::part` (#138, 0.5.1).
- Layer masks (#132, 0.6.0); Quick and Wand (#130, 0.7.0); mask shapes (#135, 0.8.0); Mirror (#136, 0.9.0).
- Rotate, distort and flip (#137, 0.10.0); Magnetic lasso (#131, 0.11.0); Photoshop's selection habits (#156, 0.12.0, experiment).
- Layer order (#162, 0.13.0); several layers (#163, 0.14.0); merge (#164, 0.15.0); held keys on Qt (#176, 0.16.0); drops (#161, 0.17.0).
- Hue/Saturation (#182, 0.18.0); pixel grain (#211, [128], 0.18.2); Move picking (#212, [129], 0.19.0); Adjust (#214, [131], 0.20.0).
- Adjustment layers (#118, [133], 0.21.0).
- An effect baked into a layer's pixels, for Promise's whole-canvas effects (#341, [207], 0.38.0).
- Select's kinds moved from Z, and brushes confined to the selection, a switch on in Promise (#342, [208], 0.39.0).
- Renaming a layer (#119, [140], 0.22.0).
- The greyscale mask Brush and its greys; Restore gone (#255, [153], 0.25.0).
- A fast Move: the layers under and over it held flat, a resize's adjustment made once (#269, [162], 0.26.1).
- The frame timings (#302, [177], 0.30.0); the view at its own pixels from the flatten's halvings, and paced frames (#303, [178], 0.31.0).
- Drags shown at the view's pixels and flattened once on release (#304, [179], 0.32.0).
- Brushes by tile, their dabs on threads, nothing heavy at the press (#305, [180], 0.33.0).
- Kept poses as a switch, off in Promise (#340, [206], 0.37.0).
- The Shape picker's library moved from Z, Promise's Shape since (#379, [225], 0.42.0).

**Measured** (release, 4096², one picture layer, `adjustment_timing`, 24 cores, `zyme-format` threads capped at 8; flatten is a full redraw, painting a 600 px brush moving 40 px a frame, drag a settings change a frame at zoom 0.25), with the three boxes ([156]):

| Adjustment | Flatten | Press | Painting a frame | Release | Drag a frame | Settle |
|---|---|---|---|---|---|---|
| Blur 10 | 552 ms | 88 ms | 8.3 ms | 0 | 112 ms | 487 ms |
| Blur 24 | 441 ms | 96 ms | 8.5 ms | 0 | 119 ms | 446 ms |
| Blur 100 | 426 ms | 107 ms | 3.0 ms (averaged down) | 26 ms | 123 ms | 451 ms |
| Blur 400 | 445 ms | 96 ms | 3.0 ms | 42 ms | 107 ms | 435 ms |
| HSV | 106 ms | 70 ms | 3.6 ms | — | 106 ms | 0 |

Before, with the exact kernel at every radius (same machine, same run): flatten 608 ms at 10, 1.52 s at 24, 8.5 s at 100, 77.5 s at 400; settle 1.3 s, 2.4 s, 9.8 s, 79.5 s; release 0, 0, 110 ms, 850 ms. The rest unchanged.

**Move** ([162], `move_timing`, release, 4096², same machine): a 2048² noisy layer over a full-canvas picture and four half-clear 2048² layers, under four more, in a 1000 × 860 view at its fit; a frame with what hangs off the canvas, before → after:

| Adjustment on the layer | Resize a frame | Move a frame | Group's Move a frame (it and the layer over it) |
|---|---|---|---|
| None | 20.1 → 13.0 ms | 18.6 → 10.7 ms | 31.4 → 14.5 ms |
| HSL | 48.8 → 13.4 ms | 18.1 → 11.5 ms | 29.6 → 14.9 ms |
| Brightness/contrast | 30.7 → 13.0 ms | 19.5 → 10.6 ms | 28.4 → 14.7 ms |

The press costs about 15 ms more (the layers over it flattened once), and a Move's release about 27 ms more (what was drawn from them, drawn exactly). Before the fix, a resize's frame on an HSL layer went 13 ms on the preview (its overhang adjusted on one thread) and 24 ms on the flatten (the shift per pixel); Move and a group's Move were never re-adjusted (their pixels don't change, so the kept adjusted pixels stand), they composited every layer above and, for the group, below. What's left of a frame is mostly copying `below` in and laying the view onto white; Qt's own cost per frame (`core/drag-and-drop.md` §6.10) isn't in these numbers. (Since [178] the view is sampled at the screen's pixels rather than laid onto white whole, and since [179] a drag's frames are drawn at the view's size, so `move_timing` measures the path without an overlay: `core/performance.md`.)

**Mask tips** ([185], `zyme-z --bench`'s Blur tip and Erase tip rows, a 512² noise mask at the bench's brush sizes): measured in `core/performance.md`.

**Brushes** ([180], `brush_timing`, release, 4096², a 476 px brush): a press costs 2–6 ms on 24 threads (1–13 on one), a 48 px move's dabs 0.7 (Erase) to 4.6 ms (Smudge); before, `Reveal::begin` alone took 80–105 ms for Blur and Noise. The table, on 24, 8 and 1 threads, is in `core/performance.md`.

**Frame timings** ([177]): `zyme_canvas::perf` tallies each frame's stamping, preview, flatten, paint and handoff when switched on (one branch each when off); the glue closes a row per frame (a pan's too, since [178]). Z's `ZYME_PERF=1` log and `zyme-z --bench` read it; the rules and the numbers through Qt are `core/performance.md`.

`EXACT_REACH` is 24 because the exact frame there was 10.7 ms ([133]); with the boxes a large blur's exact frame may now be cheap enough to raise it, untested.

## 8. Connects to

- **file-format:** layers, masks, adjust, transforms and adjustment layers are `zyme-format`'s; the canvas flattens through it.
- **brush-format:** mask shapes are `.zb` bundles read through `zyme-brush`.
- **app-feel:** the rules the canvas follows (`core/app-feel.md` §3).
- **app-template:** `@zyme/canvas.slint` and `canvas_glue!` in `zyme-app`.
- **z:** the master app, every switch on (`apps/z.md`).
- **promise:** the first derivation, undo off, transforms on with no poses kept (`apps/promise.md`). Its ground is a plain layer the canvas's size under the picture in hand, and its commit is `Merge::Flatten`: nothing new in the canvas ([202]).
- **performance:** the smoothness rules, the timing log and the benchmark (`core/performance.md`).
