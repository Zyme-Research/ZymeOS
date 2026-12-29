---
type: app
status: building
priority: P1
constraint: depth
platforms: linux, mac, windows
connects: [app-feel, file-format, brush-format, promise, io, app-template, docs]
updated: 2026-11-23
---

# Z

*Named 24 October 2026.*

## 1. Purpose

**Z is meant to be Zyme's Photoshop, for collage** (the north stars are §2a). The main workstation for making collages, used in production every day: it takes in images and lets you blur, smudge and meld them together in layers, push their colour around, and finish the whole composition with adjustments over everything. It does that one thing very well, and only that: it's built for collage, not for drawing.

It's also the **master** canvas. Every other canvas app is a derivation of it: a separate app on the same canvas (`zyme-canvas`) with a different flavour of limit that compels the work (Promise's commitment, with no undo and nothing non-destructive; a Rust Zyme Draw's cards). Z itself carries Zyme's sensibility, not a limit. Building Promise kept surfacing the same atoms (the camera, how a brush behaves, warp, resizing, keys) that had nothing to do with Promise's opinion; Z is where they're settled once.

## 2. Decided

*24 October 2026 (`decisions-log.md`). Only the structural calls; what Z should become is §2a.*

- **Z is the master canvas, and derivations are separate apps on `zyme-canvas`.** *That keeps `CONTEXT.md` §4's [decided] "separate applications sharing a file layer, rather than one shared-canvas process with plugins".* Limits (budgets, chance, time) belong to derivations, not to Z.
- **Undo is a switch.** `zyme-canvas` implements undo, and each app turns it on or off: on in Z, off in Promise. *Revises `CONTEXT.md` §4.1's "recoverability is not a design goal" for canvas apps: it's available, never a default the format promises.*
- **Any canvas size** *(25 October 2026)*. New asks for width × height, with presets (4:5 1600 × 2000 among them), opening on the last size made and offering the five most recent beside the fields (shared with Promise, [248]); **Canvas size** changes it at any point, around an anchor, with what falls off overhanging. *The fixed 4:5 came from Zyme Draw and the server's 1024 squares, and was never a principle; a fixed size is a derivation's limit (Promise takes any size too, chosen once at New, since 10 November).*
- **The feel rules are `core/app-feel.md`**, and Z is where new ones are found and tested first.
- **Promise is Z's companion** *(9 November 2026; it was parked from 24 October)*: Z with every non-destructive option taken out, rebuilt on `zyme-canvas` (`apps/promise.md`).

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
- **Derivations, as they're known now:** Promise (every gesture committed, no undo), a Rust Zyme Draw (cards and decks), later constraint packs.

## 4. Open questions

- **Adjustment layers: the feel.** *Revised 4 November 2026.* Rumination [70] (#114) designed them as "finishing layers"; the author parked that framing, since finishing is iOS Zyme's constraint and Z wants plain adjustment layers usable any time. The format (#117, [132]), the engine (#118, [133]) and a first interface (#119, [140], §7 "Adjust") are built; the interface is the first version to explore, and its feel (defaults, slider ranges, glyphs, Dust's two Amounts) is found by using it.
- **Which adjustments:** hue/saturation/value, a colour wash and curves/levels first (direction); LUTs, colour balance, gradient maps later if production asks for them.
- **What iOS Zyme brings:** its radial menu, pull-to-commit flow and manipulations; the Swift repo isn't in reach of this machine yet.
- **What's base and what's opinion**, case by case: random import, the blend modes (the canvas size is settled: any, in Z) (rumination [65]).
- **Where Z ships:** with the OS, or not; and whether it's ever limited.

## 5. Ideas

- Derivations as "opinion files": a short description of limits and tool set that Z can run, so trying an opinion is cheap before it becomes its own app.
- Z as the reference that every derivation's feel is checked against: same gesture, same result.
- **[idea]** Clipping an adjustment layer to the one layer under it, as Affinity nests one in a layer ([155] left it out: an adjustment affects everything below).

## 6. Research

- **Zyme Draw** (`github.com/stewratt/zymeDraw`, the author's earlier JavaScript version; private): the source of most of the feel (`core/app-feel.md` §6), and of the colour brushes (Bruise) and its colour adjustments with an influence slider.
- **iOS Zyme** (Swift): the author's own working tool, with a similar flow (`CONTEXT.md` §1: pull a server image as a layer, manipulate it through a radial menu, pull again to commit). To be harvested once its source is in reach.
- **Photoshop:** adjustment layers (Hue/Saturation, Color Lookup with LUTs, Curves), the capabilities Z keeps for collage.
- Promise (`apps/promise.md`): the canvas Z was extracted from.
- `CONTEXT.md` §2, principle 9: "a diversity of personalities around one purpose, plus a few robust tools that go deep in a narrow domain."

## 7. MVP

*The MVP as shipped (Z 0.33.0, in `zyme-desktop`). What happens inside the canvas (undo's steps, poses, masks, the brush engine, redraws) is `zyme-canvas`'s and is written up in `core/canvas.md`; this is what Z does with it.*

### Canvas and files

- **The window:** the tools down the left, never fading: each its Plain icon (4 December 2026; `@zyme`'s `ZToolKey`, [338], 0.55.0): under Original at 20px over its name, under Tight bevel in a 24 × 22 tool key at 16px, a sunken channel with the icon at 70% ink at rest and solid ink with the icon dark while in hand; the name and key are in the hover tip (`Blur — B`) and the keys sheet, and a tool with no drawn icon would show its key letter. The canvas in the middle. An options bar along the top for the tool in hand. The right side is ADJUST, then blend and opacity, then LAYERS. The status rail along the bottom (`AppWindow`'s, [337], 0.54.0): the tool, the canvas's size, the zoom and the layer count, or what the last thing done said in their place until the next press or tool, with UNSAVED or SAVED and the dot on the right (neither for a piece never saved and unchanged); while the pointer is on a control with a hover name (a tool key, an options bar control, a layer row, Save) the rail's left text is that hint, in ink, in place of the state, and the floating label beside the pointer shows it too ([488], `rail-hint` bound to `hover-name`); the status rail Z had under its panels is gone. Title, label and shell glyph: Z; its shell icon is the Plain set's `z`, three stacked layers (`X-Zyme-Icon`, [338]). **At its minimum** (0.54.0, `core/app-feel.md` §3.15): the window can't be made smaller than 432 × 546 with Move in hand on one layer (426 × 506 without the Slint bar and rail; 0.55.0, the tool column 40px wide since its icons), and the menu bar, every tool's options bar, the toolbar and the right panel are whole there. The options bar scrolls sideways, never clipping or wrapping, so the widest, Brush with the selection's actions at its end, adds nothing to the width (the actions scroll in a strip of their own); LAYERS scrolls when the stack is longer than the panel; the canvas takes what is left and shrinks to the floor the rest leave it. Z's test asks `zyme_app::testing::assert_fits_at_minimum` for each tool's bar and the panel in each of its states. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **Every tool, no limits:** Move (resize handles, turn, distort, flip), Blur, Dust, Erase, Smieer, Gwarp (its lattice kept between drags), the Select group and Shape, and the mask Brush while a mask is targeted (Masks). No budget, no fading, nothing spent. Blur and Smieer reach the whole canvas. Dust lays one ±90 grey offset per canvas pixel, at 0.15 by default. *Zoomed out the view averages the canvas ([178]), so the grain keeps about a third of its 1:1 amplitude near fit (a sixth at a 4096² canvas's 20%), and all of it from 100% up.*
- **The tools' names and keys** ([470], #822): V Move, B Blur, D Dust, E Erase, S Smieer, G Gwarp, U Shape, Q Select, P the mask Brush. *The author's ruling of 30 November 2026 amends the [decided] names Warp (W), Smudge (S) and Noise (N): the three take Deck's names, and the keys follow, since "there are no users, so there are no habits". W and N are free. D is Dust on a mask too (ruled 1 December 2026), so the mask Brush's reset moved from [153]'s D to Shift + D.* Only what's shown changed: `Kind`, `tools::id` (and so `z.json`'s tool bar), the `.zyme` format and the menu ids keep `warp`, `smudge` and `noise`. The tile's hover tip is the name and its key, as any tool's ("Gwarp — G"; the author's word of 1 December 2026, [473], #847, where [470] had put the plain word in brackets); the plain word is said once, in the first line of each docs page.
- **Brush tips** ([185]): Blur, Dust, Erase and the mask Brush have a **Brushes** menu in the options bar beside Size: Round first (the canvas's falloff), then every brush Brushes saved (`~/.local/share/zyme/brushes`, over the shipped ones in `/usr/share/zyme/brushes`), each as its mask's thumbnail and its name, scrolled past what fits, and last **Open Brushes**, which launches it. The list is read on a thread at launch and each time the menu opens, so a brush saved in the designer is there without a restart. A mask tip greys Softness (Hardness on the Brush; the mask has its own falloff); size, strength and `[ ]` work as ever. Each tool's tip (by bundle file name) is kept under `brushes` in `z.json`; a tip whose bundle has gone is Round again. Smudge stays round. *The format holds a mask and no behaviour (`core/brush-format.md`), so what the mask does is Z's.* The list and its keeping are `zyme_canvas::tips` and the menu `@zyme`'s `ZBrushesMenu` since [205], shared with Promise.
- **Smooth strokes and dynamics** ([286]): the same four brushes lay their dabs along a curve through the pointer's samples, so a fast stroke has no corners, and **Spacing** is in the options bar for every tip, Round included: 1–200% of the size. Beside it **Dynamics ▾** opens the brush settings panel: **Flow** (1–100%, how much each dab adds; Strength, the Brush's Opacity, still caps the stroke), **Size jitter**, **Scatter** (0–500% of the size, across the stroke), **Flow jitter**, and for a mask tip **Angle** (0–359°), **Angle jitter** and **Follow stroke**, greyed with Round. **They belong to the brush** ([398]): choosing a tip in the Brushes menu sets Spacing and the panel to the brush's preset (its `.zb`'s `dynamics.json`; a brush without one, the shipped set and Round are 10% apart, full flow and every dynamic off). A slider moved is that brush's for the rest of the session, for every tool that has it, still there after another brush and back, and forgotten at quit; **Back to preset** at the panel's foot puts the brush's own back, greyed while there's nothing to undo. Z never writes to a brush: `z.json` keeps only each tool's tip. *The engine is `zyme-canvas`'s and the panel `@zyme`'s `ZBrushSettings`, so Promise's are the same (`core/canvas.md`).* Smudge and Quick keep their own spacing.
- **The keys, camera, brush sizes and feel are `zyme-canvas`'s**, identical to Promise's (`core/app-feel.md`): Mod + scroll zooms to the cursor, Space or Mod + drag pans, 0 fits, `[ ]` and Shift + drag size the brush, Esc backs out a press, `?` the Keys sheet. Z's table (`src/keys.rs`) is Promise's plus its own commands.
- **Pictures in:** **Import** (I) draws one at random from the input folder (`zyme_io::Draw`); **Open image…** (Mod + O) asks Files' picker (PNG, JPEG, WebP, `.zyme`). Each is read on a thread, fitted within 65% of the canvas and lands as the top layer, named after its file, its path as `derived_from`. One at a time. A `.zyme` lands flattened (a Viz board's scale, turn and flip baked in, and the status rail says so), except that **Open image… on a `.zyme` with an empty canvas opens it as the piece**, layers, masks and adjustment layers whole, and Save writes back to it.
- **Open recent** ([484]): **File ▸ Open recent** lists the ten `.zyme` pieces opened or saved most lately in Z or Promise, newest first, one list for both (`zyme_io::recent`, `<config>/zyme/recent.json` under `files`), each by its file name and, where two names clash, its folder's ("sunset.zyme — Pictures"), then **Clear list** after a separator. Choosing one opens it as Open image… would. Pieces that have gone drop out as the menu bar opens; with none the item greys. Open image…, `zyme-z PICTURE` and every save put the piece at the top. No key.
- **Opened on a picture:** `zyme-z PICTURE` (the `.desktop`'s `%f`) loads it as Open image… would onto the empty canvas, so a `.zyme` opens whole; it is the session's default for `application/x-zyme` (`zyme-mimeapps.list`), how the desktop and Files open a piece (#320). Each opened piece is its own process and window.
- **Any canvas size:** **New…** asks width × height (presets 4:5 1600 × 2000, Square 2048², 3:2, 2:3, 16:9; or typed, 64–8192 a side); it opens on the last size made from New, in Z or Promise, with the five most recent distinct sizes listed beside the fields, newest first, a click filling them (RECENT, none on a first run), kept in `<config>/zyme/canvas.json` ([248]); Canvas size… neither offers nor records them; the sheet is `@zyme`'s `ZSizeSheet` and the sizes `zyme_canvas::size`, shared with Promise's New since [223]. **Canvas size…** (Mod + Shift + C) changes it around one of nine anchors; what falls off hangs off and is saved with the piece. One undo step.
- **Clip to canvas** (C or Image ▸ Clip to canvas, with its check mark, with any tool; no options-bar button, a rare toggle, #267, [160]): on (the default) hides layer pixels past the canvas's edge; off shows them dimmed under the matte. One state for every tool, `zyme-canvas`'s (`Canvas::clip`); Move no longer shows them by itself (#252, [150]). It's display only: hidden pixels are kept, saved and exported as before. Remembered across launches under `clip` in `z.json`, never in `.zyme`.
- **Deeper** (Image ▸ Deeper, no key; #821, [469]): Deck's Deeper card as a command, in place. It lays a frame in the canvas's proportions (70% each way, centred, upright, never past the canvas nor under a quarter of it each way, the most the model's ×4 brings back), moved from inside and scaled by its corners; Enter commits it, Esc drops it. The commit, on a thread of its own, flattens the visible document, crops it to the frame and brings it back to the canvas's size through the Upscaler's Real-ESRGAN (`zyme_upscaler`, on ONNX Runtime); its answer replaces the document as one layer named Deeper, one undo step that brings every layer back, and Esc cancels the wait. Without the Upscaler's model or the runtime the crop is enlarged plainly (Lanczos3) and the status line says why; nothing is downloaded. `src/deeper.rs`; the frame's least size, the upright frame and `Canvas::replace_with` are `zyme-canvas`'s (`core/canvas.md`). Not yet seen in a booted session. Promise's waits.
- **Paper** ([485]): a new piece (New, and the start) is a transparent canvas with one ordinary layer, **Paper**, at the bottom: solid #F2F0EB, the canvas's size (`zyme_format::Document::on_paper`), a warm off-white so Adjust's Hue, Saturation and Lightness move it either way. It's hidden, erased, masked, deleted, reordered and tinted as any layer. Where every layer is clear the canvas shows a checkerboard (`zyme_canvas::view::Ground::Checker`), never exported: Export as PNG, Export layer and a saved `.zyme` keep the alpha. While Paper is untouched and the piece unsaved, the canvas counts as empty, so a `.zyme` opened onto it opens whole. The custom-theme template ([482]) is Paper too, so corners erased from a button export clear.
- **Save and Save As** write `.zyme`, opening in the output folder the first time. New asks twice on an unsaved piece. Closing the window on an unsaved piece (its close button, or the session's Power off and Restart, `core/shell.md`) opens a close sheet: Save (closes once it's written), Don't save, Cancel or Esc (Z stays) (0.32.0). Its folders are `io.json`'s `z` entry (`~/Zyme` in, `~/Z` out), edited in its Settings.
- **Export as PNG** (Mod + Shift + W) writes the whole canvas flattened exactly as `zyme-format` flattens it, at canvas size with alpha, untrimmed, as `<piece name or untitled>-<UTC stamp>.png`. **Export layer as PNG** (Mod + Alt + Shift + W, Z's one Alt key) writes what's selected of the current layer, or the whole layer, trimmed, with alpha. Both go straight into the output folder, no dialog, on a worker thread. *Someone who reaches for Export as PNG expects the picture.*
- **Undo and redo** (Mod + Z, Mod + Shift + Z): on, one step per gesture, 100 steps in 256 MiB, oldest first (`core/canvas.md`). Selections aren't undo steps.

### Layers

*The right panel (LAYERS, ADJUST, the blend and opacity) is `@zyme/workspace.slint`'s, and its rows, thumbnails and words are `zyme-canvas`'s (`layers`, `thumb`, `effects`, `hints`, `tools`), shared with Impress since [556]; what a click does stays in `zyme-z`. A change to a menu's words is made in Impress's `bench.rs` too, whose test fails until it is.*

- **Rows:** an eye, the pixels' thumbnail, the mask's if it has one, the name, and badges (`twin`, `adj`). An adjustment layer's row has its kind's glyph where the pixels would be (Blur a ring, Dust a scatter of grains, Hue/Saturation a half-filled disc), then its mask in grey. A double-click on a row, or Layer ▸ Rename layer…, types over its name: Enter or a click elsewhere renames it (one undo step), Esc leaves it. A click selects one; Mod + click adds or takes away; Shift + click selects a range from the current layer. Selected rows are washed, the current one outlined in ink.
- **Order:** a row dragged up or down (8 px, an ink rule where it lands, Esc cancels), or Mod + ] / Mod + [ (Shift: top, bottom). Several selected move as a block.
- **Several layers:** Move and its handles, turns, distorts and flips act on their joint bounds; the eye, Duplicate (Mod + J with nothing selected), Delete (Delete or Backspace with nothing selected, [163]; the last layer goes too, as Layer ▸ Delete's does), the blend modes and Opacity act on all of them. Painting, masks and selections stay on the current layer.
- **Merge:** Merge down (Mod + E; Merge selected with several), Merge visible (Mod + Shift + E), Flatten image, through `zyme-format`'s own compositing. *A merge severs lineage:* Merge selected, Merge visible and Flatten leave none; Merge down keeps the lower layer's. Flatten keeps transparency. *Flatten image and Merge visible trim to the canvas* ([190]), as Photoshop's and Affinity's do: what hung off it is gone, and the merged layer lies within the canvas (Clip to canvas only hides an overhang; these discard it). Merge down and Merge selected keep the overhang, being working merges mid-collage. The trim is part of the merge's one undo step.
- **Picking with Move:** a double-click makes the topmost visible layer showing under it (alpha over 25 of 255 after mask and opacity) the current layer, alone. A click where no layer shows puts the handles away, and while they're away Move does nothing ([385]): a click or a drag anywhere moves nothing and adds nothing to undo, and a click on the layer doesn't bring them back. A double-click on a layer, or Move again, does. Panning and zooming are as ever.
- **Mirror:** linked twins across the canvas's centre (vertical, horizontal or both). Y switches it; Shift + Y makes the twins. While on, a gesture on a linked layer lands flipped on its twins as one undo step. *The twin is kept by flipping the result, not by mirroring the gesture, so every tool mirrors exactly without knowing.* Links are the session's, never saved.

### Selections

- A selection is a canvas-sized greyscale mask, never saved. Select ▸ All (Mod + A), Deselect (Mod + D), Reselect (Mod + Shift + D), Inverse (Mod + Shift + I), Feather… (Shift + F6, a sheet), Clear (Delete; with nothing selected Delete deletes the selected layers instead, Photoshop's rule), Copy to new layer (Mod + J), Cut to new layer (Mod + Shift + J, a masked copy). Marching ants along the 50% contour.
- **The Select tool** (Q, [166]): one slot on the bar, the selection tools its kinds. The options bar starts with a dropdown of them: quick selection (the default), magic wand, rectangular and elliptical marquee, lasso, polygonal and magnetic lasso. A click on the slot, or Q, takes Select up at the kind last used (kept in `z.json`); Q again with Select in hand goes to the next kind in the dropdown, Shift + Q to the previous. L and A pick nothing; M adds a mask ([167]). In the settings' tool bar list Select is one entry. The kinds are `zyme_canvas::select`'s, shared with Promise since [208], as are the mode buttons and the feather sheet (`@zyme`'s `ZCombineButton` and `ZFeatherSheet`).
- **Modes:** after the dropdown, New, Add, Subtract, Intersect (Quick: Add and Subtract); Shift adds, Mod (or Alt) subtracts, Shift + Mod intersects, overriding the mode for that gesture. Then the kind's own options; Feather and Anti-alias per kind.
- **Polygonal lasso:** click corners, Backspace takes the last one off ([163]), Enter or a click on the first closes.
- **Magnetic lasso:** a live wire along the current layer's edges between anchors dropped every 40 screen px; click anchors, Backspace unanchors, Enter or a click on the start closes. Width and Contrast.
- **Quick and Wand** read the current layer through its mask. Wand selects by colour within a Tolerance, Contiguous or not. Quick is a brush whose dabs grow a region over like colour, stopping at strong edges; it always adds.
- **Cut out subject** (Mod + Shift + O): runs `zyme-matte` on the current layer on a thread and leaves its subject as a selection. About 1 s per request in release. The job is `zyme_matte::subject`, shared with Promise since [208], where it erases the rest instead.
- **Shape** (U): drag out one of seven primitives or a `.zb` from `~/Zyme/shapes`, move, scale and turn it with handles, Enter commits it to the selection (Shift adds, Mod subtracts). New shapes are made from the current layer's alpha or brightness, or from the selection. The picker and its library are shared with Promise's Shape ([225]: `zyme_canvas::library`, `@zyme`'s `ZShapesMenu`). *A shape is a brush mask, so the designer's masks are shapes and any shape is a brush.*

### Masks

- A layer mask hides pixels without erasing them, saved in `.zyme` (`core/file-format.md`). Clicking the mask thumbnail targets it, and every brush paints it. Shift + click disables it; Alt + click (or `\`) views it alone; Mod + click loads it (or the layer's alpha) as a selection.
- **The Brush** (P, [153]) paints greyscale onto the targeted mask: black hides, white reveals, as Photoshop's. It's on the tool bar only while a mask is targeted (a mask thumbnail clicked, or an adjustment layer current); untargeted, it leaves the bar and the tool it was taken up from comes back, and P does nothing. It paints the foreground grey, black over white to start: **X swaps** them and **Shift + D resets** them, both only on a mask (plain D is Dust, on a mask or off it: [470] amends [153]'s D, the author's ruling of 1 December 2026), and a click on the options bar's two swatches swaps them too. The bar offers Size, Hardness and Opacity. Each stroke one undo step, through `zyme-canvas`'s brush engine; the mask stays the format's greyscale. Black and white only for now: no grey picker.
- **The other brushes on a mask:** Erase hides, as black does. Blur softens the edge and Smieer smears it. Dust lays greyscale grain on it, for grainy, noisy cutouts: a texture of its own, not the way to paint a mask back (that's the Brush's white).
- Layer ▸ Mask ▸ Invert (Mod + I), Replace with selection, Load as selection, View alone, Apply, Disable/Enable, Delete. Add mask (M) reveals the selection, Add mask hiding (Shift + M, [167]) hides it, both greyed and their keys saying so on the status rail when the layer has a mask (an adjustment layer always does); either leaves the new mask targeted and the Brush (P) in hand with the colour that undoes its bulk, black on a revealing mask and white on a hiding one, so the next stroke paints it ([165]). Each one undo step. Move, resize and Gwarp carry the mask.

### Transforms

- With Move: a drag just outside a corner turns (Shift snaps 15°), Mod + drag on a corner distorts, Mod + Shift skews, H and Shift + H flip. Each one undo step. *Baked into pixels at the release, mapped from a kept pose, so repeated transforms don't compound blur.* Z's model is pixels; a live transform would be a second representation of every layer.

### Adjust

- **ADJUST**, at the top of the right side and always there: the current layer's Hue (±180°), Saturation, Lightness, Brightness and Contrast (±100), live while dragged, one undo step let go; a double-click resets one, Reset all clears the five. A stroke on the layer's pixels (any brush) commits the adjustment into them first, its mask left alone, so the stroke runs as fast as on a plain layer and the sliders read 0 after ("Adjustment applied."); one undo gives back the unpainted layer and its values ([172]). A stroke on a targeted mask leaves it live. Mod + U and Layer ▸ Hue/Saturation give it the keys (Up/Down pick, Left/Right nudge, Shift by 10, Esc back). Saved in `.zyme` and applied by every reader's flatten. *Everyday utilities, so not behind a dialog: an exception to the visibility tiers the author asked for (`core/app-feel.md` §3.7).*
- **Adjustment layers** (Blur, Dust, Hue/Saturation/Lightness, [140], [155]; Layer ▸ New adjustment layer ▸ **Dust** and the layer it adds named Dust since [470], its effect still `noise` in the format, and a layer saved as "Noise" keeping that name): **Layer ▸ New adjustment layer ▸** (the menu bar, and a layer row's right-click), one entry per kind, adds one above the current layer, current, its settings in ADJUST, and **covering the whole canvas** (its mask all white), as Photoshop's and Affinity's do; the tool in hand doesn't change. **With a selection**, its mask is the selection, feather and all, and the selection is dropped (Reselect brings it back). **Hide all, to paint it in:** **Alt + click** on the entry adds it with a black mask (with a selection, its inverse), and **Mod + I** on one inverts its mask (one undo step; on any mask Mod + I inverts); either way the Brush is put in hand with white, so the next stroke paints the effect in. X swaps to black, or Erase, to take it out, Blur softens its edge, Smieer drags it, Dust grains it. **No clipping:** an adjustment affects everything below it. No key: new items start in menus. While one is current the options bar starts with what the brush does to it ("Painting Blur in · X swaps to take it out"), and ADJUST shows its settings in place of the five: Blur its Radius (0–200 px; a new one 12), Dust its Amount (0–100 % of the brush's ±90; 15) and Size (1–32 px a cell; 1, its grain seeded afresh for each layer), Hue/Saturation its Hue, Saturation and Lightness (0 to start). Live while dragged (a large blur averaged down), exact and one undo step let go; the keys, double-click and Reset all work as for the five. Blend and opacity are below as for any layer, the opacity named **Amount**. It's hidden, renamed, reordered, deleted and saved as any layer; Merge down bakes it into a layer of pixels below (onto another adjustment layer it says why not), Merge visible and Flatten bake it in, Export as PNG writes it, Flip and Mask ▸ Apply and Delete are greyed. Alt + click on its mask views the mask alone, as on any layer. A dragged-out row of one carries no file.

### Menus and keys

- Photoshop's layout under the four visibility tiers (`core/app-feel.md` §3.7): the top bar holds the Z mark, the menu bar's titles, the file name and Save. **File, Edit, Image, Layer, Select** (F10) hold every command with its key, each going by its id through `Studio::menu` (`src/menus.rs`) as its key's action, so a menu and its key can't drift. Right-click menus on the canvas, layer rows and mask thumbnails. The canvas's has the Select and Edit items that apply, then, with a current layer, its own by the Layer menu's ids ([164]): **Mask ▸** (Add mask, Add mask hiding and Layer ▸ Mask's items), Duplicate, Delete, Flip horizontal and vertical, Rasterise and Merge down; it acts on the current layer, whatever pixels are under the pointer. **Layer ▸ Rasterise** bakes the layer's HSL, brightness/contrast and mask into its pixels (one undo step), greyed on an adjustment layer and with nothing to bake.
- **Copy, Cut and Paste** ([189]): **Mod + C** (Edit ▸ Copy) with nothing selected copies the selected layers whole (pixels, mask, adjust, blend, opacity, lineage, as Duplicate does); with a selection, only what it selects of the current layer, trimmed to its bounds, as Copy to new layer lifts it. **Mod + X** (Edit ▸ Cut) copies, then deletes the layers or clears the selection's pixels, one undo step. **Mod + V** (Edit ▸ Paste, greyed with nothing copied) pastes as new layers directly above the current one, in place, each named `<layer> copy` and unlinked, the pastes selected and the top one current, one undo step; twice gives two. Mod + J stays Duplicate and Copy to new layer. The clipboard is the studio's own (`Studio::clipboard`), for one window; `zyme-canvas` does the copying and pasting (`Canvas::copy`, `Canvas::paste`).
- **Pasting a picture copied in Files** ([250]): a picture copied (or cut) in Files or on the desktop, on any workspace, pastes into Z by **Mod + V**, **Edit ▸ Paste** and the canvas's right-click **Paste**. It lands as a dropped one does: a new layer above the current one, fitted within 65% of the canvas, several cascading, selected, one undo step; Mod + V and Edit ▸ Paste centre it on the view's centre, the right-click's Paste on the point right-clicked. **Paste takes whichever was copied last**: Z's copy keeps its time, the shared file clipboard (`zyme_filing::clipboard`) its file's modification time (`Clipboard::written`), and the newer wins; a copy in Files holding no pictures doesn't count, so Z's layers still paste. Copied files that aren't pictures by their extension (`clipboard::PICTURES`: PNG, JPEG, WebP, GIF, TIFF, BMP, `.zyme`) are skipped; a `.zyme` lands flattened, as a dropped one does. The files are only read, never moved, so a cut in Files stays a cut there. Paste greys when neither clipboard holds anything: the file clipboard is read again as a menu opens and on the one-second tick.
- **The Keys sheet** (`?`) lists every binding in `src/keys.rs`, the mask's among them: P the Brush, X swapping its black and white, Shift + D resetting them, Mod + I inverting (on an adjustment layer, Hide all with the Brush in hand), `\` viewing it alone, all only while a mask is targeted.
- **Settings…:** the input and output folders, and a TOOLBAR list that hides tools (their keys still work) and drags them into order, with Reset, kept by name in `z.json`.
- **Show documentation** ([265]): a right-click on any tile of the tool bar opens `@zyme`'s `ZDocsMenu`, holding that one item, and choosing it starts Docs at the tool's own entry, `z/<its name on screen, lower case>` (`Slot::docs` through `tools::page`: `z/move`, `z/blur`, `z/gwarp`, `z/smieer`, `z/dust`, … `z/shape`, and `z/brush` for the mask Brush; before [470] the stored name, which for these three is still `warp`, `smudge`, `noise`). The Select slot has one page, `z/select`, covering every kind; its left click and the options bar's kind dropdown are as they were, and a right-click picks no tool. The pages are `crates/zyme-z/docs/z/`, one per tool (what it does, its options, its keys), linked from `z/index`; a test fails if any slot lacks one. A failure to start Docs says so on the status rail. Pages for the menus and panels aren't written.

### Drag and drop

- **In:** image files dropped on the canvas from Files, the desktop or another program land as new layers above the current one, the first centred on the drop point and the rest cascading 36 px, selected, one undo step. Files Z can't open are skipped and counted. Always a copy.
- **Out:** a layer row dragged out of Z, or a Mod + drag inside the selection with Move, lands on Files or the desktop as the PNG Export layer as PNG writes (`<layer name>.png`, a temporary file offered as `text/uri-list`). A selected row carries every selected layer. The outbox is `zyme_canvas::drag`, shared with Promise's drag out since [224].
- On Slint's Qt backend, so drops reach it. At 4096² a Move paints about 30 frames a second on the dev box offscreen, the brushes but Smieer and the pan 60 (`core/performance.md`).

### Built

*One line per feature, newest last. The WORKLOG entry under each pointer holds the choices.*

- Extract `zyme-canvas` from Promise, Promise unchanged on it (#108, [66]).
- Z itself: Promise's tools with no budgets, Import, Open image…, Save; the shared `CanvasView` and `canvas_glue!` (#109, [67], 0.1.0).
- Undo as a switch, on in Z (#110, [68], 0.2.0).
- Any canvas size: New's sheet and Canvas size… (#122, [79], 0.3.0).
- Selections: All, Deselect, Invert, Feather; Delete, Copy and Cut to a new layer (#128, [81], 0.4.0).
- Marquee and Lasso, freehand and polygon (#129, [82], 0.5.0).
- Export a part as PNG (#138, [91]); now Export layer as PNG.
- Layer masks: targeted thumbnails, every brush paints them, Cut up makes a masked copy (#132, [85], 0.7.0).
- Quick selection and the magic wand (#130, [83], 0.8.0).
- Cut out subject through `zyme-matte` (#134, [87]).
- Mask shapes and the shape library (#135, [88], 0.10.0).
- Mirror (#136, [89], 0.11.0).
- Rotate, distort and flip on Move (#137, [90]).
- Magnetic lasso (#131, [84]).
- Photoshop's selection and mask habits: Alt, mode switches, Reselect, Mod + click loads, mask views (#156, [96], experiment).
- Layer order by drag and Mod + ] / [ (#162, [101]).
- Several layers selected and acted on together (#163, [102], 0.16.0).
- Merge down, selected, visible; Flatten image (#164, [103], 0.17.0).
- Tool bar arranged in the settings (#166, [105], 0.18.0).
- On Slint's Qt backend (#176, [115], 0.19.0).
- Drop pictures onto the canvas (#161, [116], 0.20.0).
- Drag a layer or the selection out as a PNG (#177, [117], 0.21.0).
- Menu bar, options bar, layers-only right side (#181, [121], 0.23.0).
- Hue, saturation and lightness per layer (#182, [122], 0.24.0).
- Viz boards open flattened, their transforms baked in ([123], 0.24.1).
- Export as PNG writes the whole canvas (#210, [139], 0.25.0).
- Pixel-fine Noise grain (#211, [128], 0.25.1).
- Picking with Move (#212, [129], 0.26.0).
- Move does nothing while its handles are away (#672, [385], 0.56.1, through `zyme-canvas`).
- Selection tools in one slot with a flyout (#213, [130], 0.27.0).
- One Select tool on Q, its kind in the options bar, quick selection by default (#273, [166], 0.38.0).
- Right panel restacked: Adjust always there, brightness and contrast (#214, [131], 0.28.0).
- Adjustment layers' engine on; Open image… opens a `.zyme` whole onto an empty canvas (#118, [133], 0.29.0).
- Blur, Noise and Hue/Saturation adjustment layers in the interface; layers renamed (#119, [140], 0.30.0).
- Clip to canvas, one toggle for every tool (#252, [150], 0.31.0).
- The close sheet on an unsaved piece (#253, [151], 0.32.0).
- A greyscale mask Brush, black hides and white reveals, X swaps, D resets (#255, [153], 0.33.0).
- New adjustment layers cover the whole canvas or the selection; Hide all by Alt + click or Mod + I (#257, [155], 0.34.0).
- A timing log (`ZYME_PERF=1`) and `zyme-z --bench`, its gestures' frame times as a table (#302, [177], 0.41.0; `core/performance.md`).
- The canvas on screen at its own pixels, sampled from the flatten's halvings, pixels as squares past 100%, and paced frames (#303, [178], 0.42.0).
- Move, resize, turn, distort and warp drawn at the view's pixels while dragged, flattened at full resolution once on release (#304, [179], 0.43.0; `core/canvas.md`).
- Brush strokes by tile and on threads: no stall at the press, Smudge at 60 fps on a 4096² canvas (#305, [180], 0.44.0; `core/canvas.md`).
- Brush tips from Brushes' masks, picked from a Brushes menu, with Spacing, kept per tool (#316, [185], 0.45.0; `core/canvas.md`, `core/brush-format.md`).
- Smooth strokes: Spacing for every tip from 1%, the path a curve, Flow, and the Dynamics panel's jitter, scatter and angle (#500, [286], 0.52.0; `core/canvas.md`).
- Dynamics belong to the brush: a tip chosen sets them to its `.zb`'s preset, a change lasts the session for that brush, Back to preset (#689, [398], 0.57.0).
- Pictures copied in Files or on the desktop paste as layers, by Mod + V and the canvas's right-click; Paste takes whichever was copied last (#431, [250], 0.49.0).
- Show documentation on a tool's right-click, and a Docs page for every tool (#446, [265], 0.50.0).
- Warp, Smudge and Noise named Gwarp (G), Smieer (S) and Dust (D), Deck's names; the mask Brush's reset on Shift + D (#822, [470]).
- The window stops at its minimum size, nothing cut off; LAYERS scrolls (#518, [301], 0.53.0).

### Gaps

- **Files and canvas:** Open image… takes one picture at a time. The size sheet has no aspect link and no unit but pixels. Canvas size doesn't crop layers. No Image size (resampling every layer). 8192² canvases are untested in the window (256 MB for the flatten alone).
- **Export:** Export layer as PNG and a drag out write the layer's pixels, not its opacity or blend.
- **Selections:** a selection can't be moved or transformed; the marquee draws only from a corner. Delete, Copy and Cut reach only what's on the canvas. The magnetic lasso's anchors aren't drawn, its edges are the layer at the first click, and it has no frequency setting or pen pressure. Quick has no auto-enhance; the Wand samples one pixel and only the current layer.
- **Brush tips and strokes:** no pressure (nothing reads a tablet yet), and Round has no angle or roundness; Scatter is across the stroke only; a stroke runs one pointer sample behind until the release; a small Size jitter reads the stroke-sized mask smaller without averaging it, so a fine mask can shimmer; the Dynamics panel, a stroke with dynamics on and a brush's preset and Back to preset weren't driven by hand (the engine's and the panel's tests are headless); Smudge and Warp take none; the ring stays round whatever the tip; no default brushes are packaged yet; the menu and Open Brushes weren't driven by hand (tests drive the menu in a headless window).
- **Shapes:** brushes from Brushes aren't in the Shape picker unless copied into `~/Zyme/shapes` (the Brushes menu reads them); no flip or feather of its own; the library is read on the UI thread.
- **Transforms:** no numeric entry; no transform of a selection or a placed shape.
- **Masks:** a warp's preview past the canvas's edge shows the layer unmasked until release. No Quick Mask, Select and Mask, or vector masks; the mask view is grey only. The Brush paints black or white only (no grey picker, no colour brush on pixels), its cursor doesn't change, and it wasn't driven by hand.
- **Layers:** no auto-scroll while dragging rows (the panel doesn't scroll). Select ▸ All layers and Stamp visible have no key (the dispatcher declines Alt combinations). No linking or grouping. A merge's undo doesn't relink twins. The opacity slider shows only the current layer's value.
- **Tool bar:** only the tools are arranged; no dividers; Reset asks nothing.
- **Drops:** the layer list takes none, no hover preview of where pictures land, none taken mid-stroke.
- **Drag out:** the cursor inside the selection with Mod still shows the hand; several layers go as several files; a crash leaves the temporary folder behind.
- **Clipboard:** Z's own, for one window: nothing crosses between two Z windows (layers copied in one Z don't reach another), and a picture copied in another program can't be pasted, only one copied in Files or on the desktop ([250]) (Slint exposes only text on the system clipboard, so it would need Qt's clipboard reached outside Slint). Copy and paste weren't driven by hand.
- **Menus:** no New layer or Flip canvas; Clip to canvas is the only item with a check mark; narrow option sliders; the feather sheet has no live preview.
- **Adjust:** Master only (no ranges, Colorize or presets); no number fields, no Auto, no legacy Brightness/Contrast.
- **Adjustment layers:** three kinds only; no key to add one; Dust's Amount and the layer's Amount (its opacity) share a name; the cursor doesn't change on one, only the options bar says so; a mask's Disable on one isn't greyed (the effect then covers the canvas); Export layer as PNG on one writes nothing; a new one's mask is the selection, not a mask the current layer already has.
- **Show documentation:** only the tool bar offers it; the menus, ADJUST, the layers and the options bar's controls have no page of their own. Not driven by hand: a headless window's right-click on the tiles was.
- **Not driven by hand:** most of the above was checked by tests and short runs on Qt offscreen, not by hand under Wayfire (the author's desktop was live): the magnetic lasso, Quick, Shape, transforms, masks' thumbnails, layer order, several layers, merge, the tool bar list, drops, drag out, the menus, Adjust, and adjustment layers and renaming ([140]: the row's name field, its focus and Esc, not driven at all).

## 8. Connects to

- **app-feel:** the rules it settles and tests.
- **file-format:** writes `.zyme` like Promise, with masks, HSL, brightness/contrast and adjustment layers.
- **promise:** its first derivation and destructive companion, on `zyme-canvas`.
- **canvas:** `core/canvas.md`, the engine underneath.
- **brush-format:** its mask shapes ([88]) and its brush tips ([185]) are `.zb` masks.
- **io:** its input and output folders, as every app.
- **app-template:** a canvas derivation may get its own template (`zbuild new --canvas`).
- **docs:** `apps/docs.md`; each tool's page is a Docs entry, opened from its right-click ([265]).
