---
type: app
status: building
priority: P1
constraint: other
platforms: linux, mac, windows
connects: [z, canvas, file-format, file-browser, brush-format, app-template]
updated: 2026-11-10
---

# Promise

*Working title.*

> **Unparked, 9 November 2026** (`decisions-log.md`). Promise is rebuilt as Z's companion: Z's identity with every non-destructive option taken out. §2–§5 are the new direction; §7 describes the app as shipped (0.19.0: no budgets since [201], a picture in hand over a ground since [202], drops since [203], Z's window since [204], brush tips since [205], transforms that resample since [206], Adjust that bakes and whole-canvas effects applied once since [207]) while the rest of the rebuild lands.

## 1. Purpose

**Promise is the companion to Z, and its mirror.** It has Z's canvas, Z's tools and Z's feel, and wherever Z lets you keep a choice open, Promise takes the commitment instead: no undo, no masks, no adjustment layers, no stack of layers to rearrange. Every gesture writes into the pixels for good. It's for sketching: a headspace where the work is fluid and nothing is precious, and pieces come out fast because nothing can be fussed over. You're making a promise with each mark.

Z is the non-destructive workstation and Promise the destructive one; the two are meant to be used side by side.

## 2. Decided

*The author's rulings of 9 and 10 November 2026 first, then what stands from 14–25 October.*

- **Promise is Z minus non-destructive optionality** (9 November). The test for anything Z has: where it offers a chance to commit, Promise commits. *It replaces "collage with stroke budgets" as the app's opinion.*
- **No stroke budgets, no fading buttons** (9 November; revises 14 October). The tools never run out. *A counter makes each stroke precious, which is the opposite of the looseness Promise is for. Budgets are an idea again (§5).*
- **A picture in hand and a ground** (9 November; revises the layered `.zyme` of 14 October). There is one picture you're working and, under it, everything already committed, as one layer of pixels. The next picture in merges the last one down. No layer list, no reordering.
- **Pictures come in by the blind draw and by drops** (9 November; revises "no choosing"). Import (I) is still one random picture from the input folder; pictures dropped on the canvas from Files or the desktop land too. No Open image dialog.
- **Enter commits the picture in hand** (10 November): it merges into the ground, its blend mode and opacity baked, and so does the next Import or drop. *The commit is the routine end of every unit of work, not a weighty choice; click-only (`core/app-feel.md`) stays for New.*
- **The picture in hand can be thrown away** (10 November): Delete discards it. *It destroys and recovers nothing, and it's the way out of a blind draw.*
- **Save commits, and writes one layer** (10 November). Saving merges the picture in hand into the ground and writes the piece flattened. *Saving is a chance to commit, and a piece is never reopened.*
- **With nothing in hand the brushes work the ground** ([202], 10 November): Blur, Noise, Erase and Smudge reach across the seams of committed pictures; Move and Warp have nothing to act on and say so.
- **The edge crops** ([202], 10 November): what hangs off the canvas is gone at the commit, so Clip to canvas has nothing to toggle and is gone, key, button and `promise.json` key.
- **No Copy, no Paste** (10 November). Cut stays, lifting a selection into hand. *A copy made before a risky gesture and pasted after is undo by another name.*
- **Any canvas size, chosen once** (10 November; revises 25 October's fixed 1600 × 2000). New asks for width × height as Z's does; there is no Canvas size afterwards. *A size isn't a non-destructive option, so the test doesn't remove it; the fixed page was a limit from the budgets' time.*
- **No Mirror for now** (10 November). *Z's twins are linked layers, and Promise has none; a Promise form waits until the ground exists and is used.*
- **What keeps no choice open comes across as Z has it** (10 November): Shape as a cutter for Select, Export layer as PNG and the drag out for the picture in hand, the tool bar arranged in Settings, and `zyme-promise PICTURE` landing a picture in hand.
- **Z's window** ([204], 10 November; was leaning): the top bar and menu bar as Z's, every command in a menu with its key; an options bar for the tool in hand; the right side down to what's left (Adjust, then the picture in hand's blend and opacity); a status strip; the close sheet on an unsaved piece.
- **Save asks once, and there's no Save As** ([204]): the first Save asks for a name in the output folder and every later one saves in place. **Export as PNG** as Z's, straight into the output folder.
- **No undo.** *"Destruction is a value" (`CONTEXT.md` §2), and here it's the point of the tool, not a setting.* `zyme-canvas`'s undo switch stays off.
- **Move resizes, free, and the resize resamples for good** (#101, 24 October): eight handles, Shift keeps the aspect, resampled once at the release, so resizing up and back down leaves the picture softer.
- **Every transform resamples what's there** ([206], 10 November; was leaning). Turn, distort, skew and flip come across from Z without the kept pose, so repeated transforms soften the picture, as resize already does.
- **Warp is one release** ([206], 10 November; was leaning). The kept lattice goes: a second warp starts from the warped pixels with a straight lattice.
- **An input folder and an output folder, set in its settings** (#53): its entry in `<config>/zyme/io.json`, `~/Zyme` in and `~/Zyme/Promise` out. A `.zyme` piece drawn or dropped lands flattened.
- **Blend modes are the format's five:** `normal`, `multiply`, `screen`, `darken`, `lighten`.
- **Adjust commits on release** ([207], 10 November; was leaning). Hue, Saturation, Lightness, Brightness and Contrast are Z's sliders in Z's ranges, live while dragged; letting go bakes the change into the pixels and the slider springs back to 0. Nothing is kept as a value, in the piece or the `.zyme`. Esc during the drag backs out.
- **Whole-canvas Blur, Noise and Hue/Saturation are applied, not layered** ([207], 10 November; was leaning): Z's three adjustment kinds as commands that bake into the ground once, with the same maths as Z's adjustment layers, so a piece made in Promise matches Z's for the same values. No adjustment layer ever exists in a Promise piece: `zyme-canvas`'s `adjustments` switch stays off.
- **Brush tips from the Brush Designer** ([205], 10 November; was leaning): Blur, Noise and Erase take a tip from a Brushes menu as Z's ([185]); Smudge stays round. *A tip is a brush's shape, not an option kept open, so the test leaves it as Z has it.*

## 3. Leaning

*How each thing Z has gained reads once it's committed. Proposed 9 November 2026 from the ethos; each is settled by its own issue and by using it.*

- **No masks.** Erase is the mask. Cut out subject deletes the background outright.
- **Select is a cutting tool:** Z's Select kinds with Delete and Cut only. A selection is never saved, as in Z.
- **Esc still backs out of a press.** *A gesture isn't made until it's let go; the commitment starts at the release.*

## 4. Open questions

- **Lineage after a merge.** A ground made of six pictures has one `derived_from`. Does the piece carry a list of its sources, and where (`core/file-format.md` §4, "Lineage target")? A saved piece is one flattened layer (§2), so until that's settled it names no source.
- **The constraint tag.** With budgets gone it's the absence of recovery: still `other`, or a new tag (`commitment`)?
- **The name.** "Promise" is the working title.

## 5. Ideas

- **Stroke budgets**, Promise's first opinion (14 October – 9 November 2026): a fixed number of strokes per tool per composition, the button fading as they're spent. A setting, or a derivation of its own.
- **The tool gets worse as it wears:** a blur that starts to smear, an eraser that only half works. Belongs with budgets.
- Zyme Draw's "Bruise" (hue, saturation and brightness painted in), once Z has it.
- **A Promise form of Mirror:** a mirrored stroke on the ground, or a picture committed with its flipped twin.
- The manifest records that a piece was made without undo, so the constraint is a property of the work (`CONTEXT.md` §4.1).

## 6. Research

- **Zyme Draw** (github.com/stewratt/zymeDraw): the source of the algorithms. Where each one lives:
  - The stroke engine and dabs: `frontend/src/editor/brushCore.js`.
  - Blur and noise ("Dust") are "reveal" brushes. They paint in a full-strength effected copy of the canvas through the stroke mask, at an intensity: blur radius 2–40 (default 10) at intensity 0.7; noise one ±90 grey offset per display pixel, at intensity 0.15. Promise lays it one offset per canvas pixel at 0.15 (#211, [128]).
  - Erase is the mask brush's "conceal" op (`brushCore.js` `createMaskSession`). Zyme Draw only applies it to placed images; here it applies to any layer.
  - Smudge ("Smieer", `smieerSession.js`) is a pickup brush. Dabs are spaced at 8% of the radius and jittered by 6%; strength defaults to 0.6.
  - Warp ("Gwarp", `warpMesh.js`) is a 2–5 cell lattice through a Catmull-Rom bicubic surface, drawn as a textured mesh. In wgpu that's a triangle mesh with clamp-to-edge sampling.
  - Import (`backend/image-source.js`) reads a local folder or an HTTP folder (`index.json` or a directory listing). An image lands centred at 65% of the canvas, at full resolution.
- **iOS Zyme:** no layers, no undo, purely destructive. A precedent for the no-undo half.
- **Oulipo:** constraint as a generative engine.

## 7. MVP

*The app as shipped (Promise 0.19.0, in `zyme-desktop`), partway through the rebuild of §2–§3: no stroke budgets ([201]), a picture in hand over a ground ([202]), drops ([203]), Z's window ([204]), brush tips ([205]), transforms that resample ([206]), Adjust that bakes and whole-canvas effects applied once ([207]). Its canvas is `zyme-canvas` (`core/canvas.md`), on its `Unlimited` budget, undo off, transforms on while a picture is in hand, no poses kept (`Canvas::keeping_poses(false)`), adjustment layers off.*

A canvas, a picture in hand and a ground, in Z's window with less in it. Import drops a random image from the input folder into hand, committing the one there first; a picture dragged onto the canvas does the same where it's let go. The six tools sit down the left and never run out. Enter commits, Delete throws away, and Save and Export commit before they write.

- **The window** ([204], Z's layout under the visibility tiers, `core/app-feel.md` §3.7): the top bar holds the PROMISE mark, the menu bar's titles, the piece's file name (Untitled until saved, a dot while unsaved) and Save. Under it the **options bar** holds the tool in hand's settings in one row, as Z's: a brush's Size, its tip (Blur, Noise and Erase), Softness and Strength, and Blur's Radius; Move and Warp have none. The tools run down the left as Z's tool bar has them, each tile its key large and its name small (V Move, B Blur, N Noise, E Erase, S Smudge, W Warp), never fading, in the order the settings give. The canvas is in the middle. The **right side** is what's left of Z's: **ADJUST** at the top (below), then IN HAND, the picture's name, its five blend modes and its opacity (0–100, as Z's slider), or with nothing in hand a line saying the brushes work the ground. No layer list. A **status strip** along the bottom says what the last thing done said.
- **Menus and keys:** `@zyme`'s `ZMenuBar`, F10 opening it from the keys. Three menus, the ones Promise has commands for: **File** (New, Import at random I, Save Mod + S, Export as PNG Mod + Shift + W, Settings…), **Edit** (Commit to the ground Enter, Throw away Delete, Flip horizontal H, Flip vertical Shift + H, Keys… `?`) and **Image** (Blur…, Noise…, Hue/Saturation…, [207]; no keys, as Z's new adjustment layers have none, greyed while a picture is being read). Each item goes by its id through `Studio::menu` (`src/menus.rs`) as its key's action, so a menu and its key can't drift; Commit, Throw away and the flips grey with nothing in hand. New stays click only. No Layer or Select menu: what they hold Promise doesn't have, and Select comes with [208]. No Copy or Paste (§2); Cut arrives with Select. No right-click menus.
- **The hand and the ground:** the piece holds two layers at most. The ground is a plain `zyme-canvas` layer, the canvas's size, named Ground, clear in a new piece and always at the bottom; the picture in hand is the layer over it, and the one worked on. A commit is the canvas's Flatten image (`Merge::Flatten`): the picture goes into the ground through `zyme-format`'s compositing, its blend mode and opacity baked, and what hung off the canvas is gone. It happens on Enter (or Edit ▸ Commit to the ground), on the next Import's arrival (a press still held then is let go first), on each drop's landing, on Save and on Export. Delete (or Backspace, or Edit ▸ Throw away) throws the picture in hand away. With nothing in hand Enter and Delete say so and do nothing, the brushes work the ground, and a Move or Warp press says "Nothing in hand to move." (or "to warp."). Nothing is undoable, the merge included. The status line says "Committed to the ground." at a commit and "Thrown away." at a throw.
- **The camera** (`core/app-feel.md` §3.1): the 1600 × 2000 canvas is a page on a dark pasteboard, and the camera moves the view, never the piece. Mod + scroll zooms toward the cursor (0.1× to 8×), Space or Mod + drag pans, 0 fits at 0.9 of the view. A soft clamp keeps 96 screen px of the canvas in view. A crop matte dims what hangs off, and the picture in hand's pixels past the edge are hidden: the commit crops them. There's no Clip to canvas.
- **Brush size** in screen pixels, 6–300: the options bar's slider, `[ ]` (Shift ±10) and Shift + drag. The stroke keeps the settings of its press.
- **Keys:** one dispatcher (`src/keys.rs` over `zyme_canvas::keys`), scoped panel → tool → window. Mod is Cmd on macOS, Ctrl elsewhere. Esc backs out one level (a tool row's drag in the settings first) and never marks. No key marks but the flips (H, Shift + H), as Z's; New is click only. Hovers name each key; `?` opens the Keys sheet, which lists the table: the tools, I, Enter, Delete, H and Shift + H, the canvas's keys, Mod + S, Mod + Shift + W, the Image menu's three (no key) and Enter applying an Image sheet, F10, Esc and `?`. Esc's levels, first to last: a tool row's drag in the settings, an ADJUST drag (backed out), an open Image sheet (cancelled), the Keys sheet, the settings, a press that hasn't marked. Mod + Shift + S does nothing: there's no Save As. Shift and Alt come from winit's modifiers or, on Qt, the window's key events, never Slint's `modifiers.shift`. *Under xkb's `shift:both_capslock_cancel` Shift's release never reaches Slint, so Slint's Shift stuck and every plain drag resized.*
- **Brushes:** Blur, Noise and Erase reveal an effect made once at the press. Blur is three box blurs approximating a Gaussian, premultiplied. Noise lays one ±90 grey offset per canvas pixel, opening at 0.15. Smudge is Zyme Draw's pickup brush. Smudge and Blur grow the picture in hand to the canvas at the press and trim it back at the release, so they reach past its edge; the ground is the canvas's size already.
- **Adjust** ([207], Z's [131] with nothing kept): ADJUST at the top of the right side, titled **ADJUST · IN HAND** or, with nothing in hand, **ADJUST · THE GROUND**: Z's five sliders, Hue (±180°), Saturation, Lightness, Brightness and Contrast (±100), on the current layer (the picture in hand, else the ground). Live while dragged (`Piece::adjust_layer`, as Z's); let go, the change is baked into the pixels by Z's own Rasterise (`Canvas::rasterise`: `Layer::apply_adjust`), so the layer has no adjustment left and the sliders spring back to 0; the status line says "Adjusted the picture in hand for good." (or "the ground"). Esc during the drag backs out: the layer as it was, the rest of the drag doing nothing and its release baking nothing ("Backed out: nothing adjusted."); a piece saved before stays saved. Anything that commits or replaces what the drag works on (Enter, Delete, Save, Export, an Import's arrival, a drop, an Image command) bakes it first, as the release would, so no adjustment is ever written to the `.zyme`. No double-click reset and no keys for the sliders (Z's Mod + U): at rest they read 0, and each nudge would be a bake.
- **Whole-canvas effects** ([207], Z's three adjustment kinds, [140]): **Image ▸ Blur…, Noise… and Hue/Saturation…** each commit the picture in hand (a chance to commit), then open a sheet at the right under the bars, modal, so the canvas beside it shows the effect on the ground as the settings move. The settings are Z's, in Z's ranges (`src/effects.rs`): Blur its **Radius** (0–200 px, 12 to start), Noise its **Amount** (0–100 % of the brush's ±90, 15) and **Size** (1–32 px a cell, 1; the grain seeded afresh each time), Hue/Saturation its **Hue**, **Saturation** and **Lightness** (0). **Apply** (or Enter) leaves the effect baked into the ground for good ("Blur applied to the ground."); **Cancel** (or Esc, or closing the window) puts the ground's pixels back as the sheet found them, byte for byte, but the picture that was in hand stays committed: the command committed it before the sheet opened. One that changes nothing (Hue/Saturation at 0) leaves the piece as it was. The preview is the bake itself: each change puts the held ground back and bakes the effect again (`Piece::set_layer_pixels`, `Canvas::bake_effect`), so Apply has nothing left to compute. The bake is `zyme-canvas`'s (`core/canvas.md` §7): the effect laid over the ground through a full mask with `zyme-format`'s own compositing, the same maths as Z's adjustment layer flattened, byte for byte (tested against `zyme_format::flatten` of the ground under a Blur layer). No adjustment layer is ever made, and `adjustments` stays off. While a sheet is open the menus, the canvas, the right side and drops do nothing; it can't open while a picture is being read.
- **Brush tips** ([205], Z's [185]): Blur, Noise and Erase have a **Brushes** menu in the options bar beside Size, Z's own (`@zyme`'s `ZBrushesMenu` over `zyme_canvas::tips`, moved out of Z so the two can't drift): Round first (the canvas's falloff), then every brush `zyme_brush::list()` finds (`~/.local/share/zyme/brushes`, where the designer saves, over the shipped ones in `/usr/share/zyme/brushes`), each as its mask's thumbnail and its name, scrolled past what fits, and last **Open Brush Designer**, which launches it. The list is read on a thread at launch and each time the menu opens, so a brush saved in the designer is there without a restart. A mask tip greys Softness and shows **Spacing** (5–200% of the size, 25% to start). Each tool's tip (by bundle file name) and spacing are kept under `brushes` in `promise.json`, by Z's tool names; a tip whose bundle has gone is Round again. Smudge stays round, and Move and Warp have no menu.
- **Warp** is one release ([206]): a 3 × 3 Catmull-Rom lattice on the picture in hand, previewed at the view's pixels and bent once at full resolution at the release. No lattice is kept: the next press finds a straight one over the warped picture's bounds, and bends the warped pixels. (Before [206] the lattice was kept between drags, each rendering from the source.)
- **Move** moves, resizes, turns, distorts, skews and flips the picture in hand, Z's handles and keys ([90]): eight handles (a corner free, Shift keeps the aspect, an edge one axis); a drag just outside a corner turns it about its centre (Shift snaps to 15°); Mod + drag on a corner distorts it, Mod + Shift skews; H flips it horizontal and Shift + H vertical (Edit ▸ Flip). Each drag is previewed at the view's pixels ([179]) and resampled once at the release from the pixels as they are: no pose is kept (`zyme-canvas`'s switch, `core/canvas.md` §2), so a 10° turn and a −10° turn leave the picture softer (neighbouring pixels of a noise picture differ by about 34 levels after, 85 before), as a resize up and down does. The turn's release maps as Z's does (bilinear, from the nearest halving at or above), the resize's resamples as before. Esc during a drag puts it back. Transforms are on only while a picture is in hand: with nothing in hand a Mod press pans, no turn cursor shows on the ground and H says "Nothing in hand to flip."
- **Import** (I, or File ▸ Import at random) draws blind from the input folder through `zyme-io`: no repeats until every picture has come once, `.zyme` pieces flattened, `.zb` skipped, lineage the file's path (on the picture in hand only: a commit drops it). It lands in hand fitted within 65% of the canvas and centred. As many as you like; only a picture still being read holds the next one back (the menu item greys meanwhile).
- **Drops** ([203]): image files dragged onto the canvas from Files, the desktop or another program land as Z's do ([116], `core/drag-and-drop.md`): `CanvasState.takes-drops` on, the files read and fitted on a thread (`piece::read_dropped`, a `.zyme` flattened), each within 65% of the canvas, centred on the drop point, its path its `derived_from`. Always a copy. A drop is an import: in the order dropped, each lands in hand committing the one before, so the last is in hand and the rest are in the ground. Files Promise can't open are skipped and counted ("Skipped 2 files Promise can't open."); none lands during a press ("Nothing added: let go of the canvas first."). Nothing drags out of Promise.
- **Settings…** (File ▸): a panel under the bars at the right, as Z's, with Close (or Esc). Input and Output folder, each with Choose…, writing `io.json` at once and following it within a second; a missing input draws from `~/Zyme` and says so. Then the **TOOLBAR** list, Z's ([105], `@zyme`'s `ZToolbarList`): every tool with an eye to take it off the bar (its key still picks it up, and the status line says so) and a drag to move it along (an ink rule where it lands, Esc cancels), and Reset. Kept by name (`Tool::id`, Z's names) in `<config>/zyme/promise.json` under `toolbar` (`src/toolbar.rs`): a name no tool has any more is skipped, a tool the file doesn't name goes at the end, and Reset takes the key out of the file.
- **Saving:** Save (Mod + S, File ▸ Save or the top bar's button) commits, then the first time asks once, offering `untitled.zyme` in the output folder, and after that saves in place. There's no Save As and no reopening a piece. The `.zyme` is one layer, the ground, with no `derived_from` of its own until the lineage rumination ([209]) settles it. It doesn't work while a press is held. Saving over a bundle writes beside it and swaps it in. New asks twice on an unsaved piece, and clears only the piece, to a clear ground.
- **Export as PNG** (Mod + Shift + W, File ▸), as Z's ([127], `zyme_canvas::export`, moved from Z in [204] so the two write alike): it commits the picture in hand first, as Save does, then writes the whole canvas flattened at canvas size with alpha, untrimmed, as `<piece name or untitled>-<UTC stamp>.png`, straight into the output folder (made if it's missing), no dialog, on a worker thread, one at a time. Not while a press is held.
- **Closing** (`@zyme`'s `ZCloseSheet`, Z's [151]): the window's close button, or the session's Power off and Restart (`core/shell.md`), on an unsaved piece keeps the window and opens the close sheet: Save (commits, closes once it's written), Don't save, Cancel or Esc (Promise stays). A saved piece just closes.
- **Redraws:** only the area a gesture changed is flattened again. The ground is flattened once at the press and held, so moving the picture in hand composites one layer per frame.
- **Measured** (release, 24 threads, 1000 × 860 view, before [202]): a warp drag step 4 ms at fit and 8 ms at 1× for a 1000 px layer (63 and 64 ms before #95), 10 and 12 ms for 2000 px (230 and 225 ms); the release 8–10 ms and about 30 ms. A resize step the same; its release 8–9 and 25–26 ms. Blur's effect on 1600 × 2000 19 ms (117 before #102's restructure); a Blur press about 27 ms, a Smudge press 6–9 ms. A commit is one flatten of two layers at 1600 × 2000, not yet timed.

### Built

- The MVP: six tools with budgets, blind import, layers, blend modes, `.zyme` save (14 October 2026).
- No stroke budgets, no fading buttons: every tool and Import without limit, the tool bar as Z's (#335, [201], 0.13.0).
- A picture in hand and a ground, in place of the layer stack: Import, Enter, Commit and Save commit, Delete throws away, the edge crops, Clip to canvas gone (#336, [202], 0.14.0).
- Pictures dropped onto the canvas land in hand at the drop point, each committing the one before (#337, [203], 0.15.0).
- Z's window: the menu bar with every command and its key, the options bar, the right side down to the picture in hand, a status strip, the close sheet, the TOOLBAR list, Export as PNG, and no Save As (#338, [204], 0.16.0).
- Brush tips from the Brushes menu for Blur, Noise and Erase, Z's menu and its keeping shared through `zyme-canvas` and `zyme-app` (#339, [205], 0.17.0).
- Turn, distort, skew and flip on Move, each release resampling the pixels as they are, and Warp as one release: no pose or lattice kept (#340, [206], 0.18.0).
- ADJUST baked on release, the sliders back at 0, Esc backing out; Image ▸ Blur…, Noise… and Hue/Saturation… committing the picture in hand and applied to the ground once through a sheet, by `zyme-canvas`'s bake (#341, [207], 0.19.0).
- Settings for its input and output folders (#53, 0.4.0).
- The camera: pasteboard, zoom, pan, crop matte (#92, [55], 0.5.0).
- Brush size in screen pixels (#93, [56], 0.5.1).
- Keys: one dispatcher, Esc, hovers, the Keys sheet (#94, [57], 0.5.2).
- Warp previews at display scale (#95, [58], 0.6.0).
- Import cascades (#97, [60], 0.6.2).
- Shift from winit's modifiers (#100, 0.6.4).
- Smudge and Blur reach the whole canvas; the blur restructured (#102, 0.7.0).
- Warp keeps its lattice (#103, 0.8.0); kept no more since [206].
- Clip to canvas, one toggle for every tool (#252, [150], 0.12.0); gone in [202], the edge cropping at the commit.
- Resize handles on Move (#101, [64], 0.9.0).
- Its canvas extracted into `zyme-canvas` (#108, [66], 0.9.1); the canvas on screen shared with Z (#109, 0.9.2).
- The import draw moved from the Pool to `zyme-io` (#50).
- On Slint's Qt backend (#176, [115]).
- Pixel-fine Noise grain, replacing #96's 4 × 4 cells (#211, [128], 0.11.2).
- The canvas on screen at its own pixels, paced (#303, [178], 0.12.1, through `zyme-canvas`).
- Warp and resize drawn at the view's pixels while dragged, flattened once on release (#304, [179], 0.12.2, through `zyme-canvas`).

### Gaps

- Warp's and a resize's release on a big layer is one late frame (about 30 and 25 ms at 2000 px). Previews ignore the screen's scale factor, so they're softer on HiDPI.
- A picture that arrives mid-press lets the press go (the gesture lands as at a release) so the commit can be made; the pointer's own release then does nothing.
- Shift pressed mid-resize takes effect at the next pointer move. Handles on a layer under about 28 px on screen overlap. A turn grows the picture to its bounds with clear corners, so turning there and back leaves a larger picture, its corners soft at the edges. No numeric entry for a turn.
- Blur's radius is still in canvas pixels. (Past 1× the canvas shows its pixels as squares since [178].)
- A stroke started off the canvas can't reach past its edge. No reopening a saved piece.
- No right-click menu on the canvas yet, and no tool line in the options bar (Z's Move hint): Promise's commands are few enough for the menu bar alone.
- A save's dialog called off from the close sheet leaves the picture in hand committed: the sheet's Save commits before it asks.
- Imports and drops no longer cascade: each lands centred (a drop on its drop point), since the one before is committed by then. Several files dropped at once commit all but the last at once, with no chance to place them one by one.
- A commit flattens the whole canvas, not only where the picture in hand lies; it's untimed.
- The winit Shift fix is an unstable Slint hook, so a Slint upgrade may need it adjusted.
- Debug builds are slow: use `cargo run --release -p zyme-promise`.
- Not clicked through by hand: the gestures, drops, menus and the close sheet were driven in tests; no drop has been made from Files under Wayfire yet, and [204]'s window hasn't been looked at in a live session. The Brushes menu and Open Brush Designer were driven in a headless window, not by hand. Turns, distorts, flips and the one-release warp ([206]) were driven in tests, not by hand.
- **Brush tips:** as Z's, no rotation, jitter or pressure, and the ring stays round whatever the tip.
- **Adjust and the Image sheets** ([207]): a whole-canvas preview is the full bake on the UI thread at each change, not averaged down as Z's adjustment layers preview, so a large Blur radius on a big ground is slow to follow the slider (not timed). ADJUST has no keys. A slider backed out of or baked early keeps its thumb where the pointer is until it's let go, then reads 0. Not looked at in a live window: driven in tests through the window's callbacks and the studio.

## 8. Connects to

- **z:** `apps/z.md`, the master canvas it mirrors; a feature's feel is settled there first.
- **file-format:** writes `.zyme`, with layers, blend modes and `derived_from`.
- **file-browser:** its pieces land in a folder of `~/Zyme` and give Files' inspector real lineage chains (the library's, until #74).
- **brush-format:** Blur, Noise and Erase take a `.zb` mask as their tip ([205]), the format's third consumer.
- **io:** `zyme-io`, the central input/output config (`io.json`) and the draw every import comes from (was the Pool).
- **app-template:** built on `zyme-app` with `zbuild new promise`.
- **app-feel:** `core/app-feel.md`, the rules harvested from Zyme Draw; Promise takes each one that touches a component it has ([55]–[60]).
