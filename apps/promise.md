---
type: app
status: parked
priority: P1
constraint: other
platforms: linux, mac, windows
connects: [file-format, file-browser, brush-format, app-template]
updated: 2026-11-09
---

# Promise

*Working title.*

> **Parked, 24 October 2026.** Promise stays as it is and keeps working. Its canvas becomes `zyme-canvas`, the base of the master canvas app (`apps/z.md`); once that's stable, Promise is rebuilt as a thin layer on it: stroke budgets, no undo, its own tool set.

## 1. Purpose

A simple collage tool with no undo. Images drop in as layers, from the server or a folder you choose, and you work them with a small set of gestures: blur, noise, erase, smudge, warp and the blend modes. Every gesture is final, and each tool has a limited number of uses per composition. Its button wears away as you use it, until the tool is gone. You're making a promise with each mark. It's also the first app that makes `.zyme` pieces, so the lineage Files shows (the library's, until #74) gets real chains.

## 2. Decided

*14 October 2026.*

- **No undo.** Every gesture writes into the pixels for good. *"Painting has no undo" (`CONTEXT.md` §2), and here it's the point of the tool, not a setting.*
- **Each tool has a limited number of strokes per composition, and its button fades as they're used** until the tool is no longer available. *The second constraint, alongside no undo: a composition is a fixed number of gestures.*
- **A use is a stroke.** One press-drag-release of a brush, one warp gesture, one import. *The simplest count, and one you can feel while working.*
- **Budgets reset with each new composition.** *The tools don't age across pieces. This is Promise's own rule, not a pattern for other tools.*
- **Running out disables that tool for the rest of the piece, and nothing more.** The piece isn't ended; you keep working with what's left and save when you choose.
- **Changing a blend mode and moving a layer are free.** Only marks on pixels and imports use up a budget.
- **Move resizes, free, and the resize resamples for good** (#101, author's call 24 October 2026). While Move is the tool the current layer shows eight handles, Zyme Draw's (Fabric.js's defaults, `uniformScaling: false`): a corner scales width and height freely, **Shift keeps the aspect**, an edge scales one axis, and the opposite corner or edge stays put; no rotation. A resize spends nothing. *`.zyme` layers have no scale, only `x` and `y`, so the cost is in the pixels: a resize resamples the layer once, at the release, and resizing up and back down leaves it softer. That's the ethos, not a bug.*
- **Import is a blind random drop** from its input folder: one image, no choosing, landing as a new layer. The input folder is Promise's entry in the central `io.json` (#53), `~/Zyme` by default, set in its settings. *Revised 22 October 2026: it was the Pool, now retired (`decisions-log.md`).*
- **Promise has an input folder and an output folder, set in its settings** (#53, `decisions-log.md` 22 October 2026). Both are its entry in `<config>/zyme/io.json`, the only truth, which Files (the library until #74), Connections and a future node graph also edit; a change made elsewhere shows in the panel within a second. Save opens in the output folder (`~/Zyme/Promise`); Promise never writes there on its own. A `.zyme` piece in the input folder is drawn like any picture and lands **flattened**, as one layer whose `derived_from` is the piece's path: Promise works one layer at a time.
- **Tools are menu items, all on screen, as in Photoshop.** *They aren't dealt or drawn as in Zyme Draw; the scarcity comes from the budgets, not from chance.*
- **The tools, ported from Zyme Draw** (its algorithms and defaults; see §6):
  - **Blur:** one brush, a Gaussian blur painted in through a soft dab, with a radius setting.
  - **Noise:** monochrome grain painted in the same way.
  - **Erase:** erases the current layer to transparency.
  - **Smudge:** a pickup brush that carries colour along the stroke.
  - **Warp:** a grid warp on the current layer, not liquify.
  - **Blend modes:** set per layer.
  - **Import:** a random image from the input folder, dropped in as a new layer.
- **Blend modes are the format's five:** `normal`, `multiply`, `screen`, `darken`, `lighten`. *Zyme Draw also uses overlay, color and soft-light, but adding them would change `core/file-format.md`'s fixed set. Not now.*
- **The work is a layered `.zyme`.** Each imported image is a layer with `derived_from` set to its source. *That keeps where every layer came from, which is what Files' inspector shows. Zyme Draw flattened everything into one canvas after each tool.*
- **Brushes, smudge and warp act on the current layer.**

## 3. Leaning

- **No-undo is tool behaviour, not a format flag** (`CONTEXT.md` §4.1). The later idea still applies: the manifest could record that a piece was made without undo, and with what budgets, so the constraint becomes a property of the work.
- **Brush engine as in Zyme Draw:** a softness setting (0 is a hard edge), a dab every 35% of the radius, settings fixed for the length of a stroke, dabs piling up within a stroke but never past its strength. Sizes are in screen pixels, 6–300, so zooming in is the precision control and the slider the coarse one (`core/app-feel.md` §3.3, decided 24 October 2026; built in #93). No pen pressure in the MVP.
- **First budgets, to be tuned by using it:** blur 12, noise 6, erase 16, smudge 10, warp 5, imports 8 (`crates/zyme-promise/src/tools.rs`).
- **The canvas is 1600 × 2000**, 4:5 as Zyme Draw's, shown on white paper: one of Promise's limits, since Z takes any size (`decisions-log.md`, 25 October 2026). The size is the piece's own in `zyme-canvas`, and Promise passes 1600 × 2000 for every piece (`SIZE`): no size sheet, no Canvas size. The saved `.zyme` keeps its transparency.

## 4. Open questions

- **The budgets themselves:** the first numbers (§3) are guesses. Should they differ per piece, or be set when a piece starts?
- **The constraint tag.** None of chance, time, social or depth fits a budget. It's `other` for now. Is it a new tag (`scarcity`, `wear`)?
- **The name.** "Promise" is the working title.
- **Rotating a layer:** can a layer be rotated after it drops in? *Moving was always free; scaling is settled (§2, #101: Move's handles, free, resampling for good). Rotation stays open: it would resample too, and it needs a handle Move doesn't have.*

## 5. Ideas

- **The tool gets worse as it wears**, not just its button: a blur that starts to smear, an eraser that only half works, a warp that drifts. *Liked, 14 October 2026; noted, not for the MVP.*
- Zyme Draw's "Bruise" (hue, saturation and brightness painted in) runs on the same engine as blur and noise, so it would cost almost nothing to add later.
- The manifest records how many uses were left, so Files' inspector can show how a piece was spent.
- Budgets as a parameter of the piece: a 20-gesture composition, a 200-gesture one.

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

*The MVP as shipped (Promise 0.11.3, in `zyme-desktop`). Its canvas is `zyme-canvas` (`core/canvas.md`); Promise is its opinion on top.*

A canvas and a layer list. Import drops a random image from the input folder as a new layer. The six tools sit down the left, each with a stroke counter that runs down and a button that fades as it does; at zero the tool is disabled for the rest of the piece. Layers can be moved, resized and given a blend mode freely. Save writes a `.zyme` with each imported layer's `derived_from` set.

- **The window:** tools down the left (V, B, N, E, S, W, named on hover with their keys), each showing its strokes left. The canvas in the middle. On the right, the tool's settings (size, softness, strength, blur's radius) and the layers, top first, with the current layer's five blend modes. Along the top: Import, Settings, Keys, New, Save, Save As.
- **The camera** (`core/app-feel.md` §3.1): the 1600 × 2000 canvas is a page on a dark pasteboard, and the camera moves the view, never the piece. Mod + scroll zooms toward the cursor (0.1× to 8×), Space or Mod + drag pans, 0 fits at 0.9 of the view. A soft clamp keeps 96 screen px of the canvas in view. A crop matte dims what hangs off. **Clip to canvas** (C, or the Clip button at the right end of the tool's settings row, with any tool) hides layer pixels past the edge while on, the default; off, they show under the matte, at their opacity, in `Normal`. Move no longer shows them by itself (#252, [150]). Display only; remembered under `clip` in `<config>/zyme/promise.json`, never in `.zyme`.
- **Brush size** in screen pixels, 6–300: the slider, `[ ]` (Shift ±10) and Shift + drag. The stroke keeps the settings of its press.
- **Keys:** one dispatcher (`src/keys.rs` over `zyme_canvas::keys`), scoped panel → tool → window. Mod is Cmd on macOS, Ctrl elsewhere. Esc backs out one level and never marks. No key spends a use; New is click only. Hovers name each key; `?` opens the Keys sheet. Shift and Alt come from winit's modifiers or, on Qt, the window's key events, never Slint's `modifiers.shift`. *Under xkb's `shift:both_capslock_cancel` Shift's release never reaches Slint, so Slint's Shift stuck and every plain drag resized.*
- **Brushes:** Blur, Noise and Erase reveal an effect made once at the press. Blur is three box blurs approximating a Gaussian, premultiplied. Noise lays one ±90 grey offset per canvas pixel, opening at 0.15. Smudge is Zyme Draw's pickup brush. Smudge and Blur grow the layer to the canvas at the press and trim it back at the release, so they reach past a picture's edge.
- **Warp:** a 3 × 3 Catmull-Rom lattice, previewed at display scale and committed once at full resolution. The layer keeps its lattice between drags, in memory only, and every drag renders from the source, so drags never resample a resample. Anything else that changes the pixels ends it.
- **Move** moves and resizes, free: eight handles (a corner free, Shift keeps the aspect, an edge one axis), previewed at display scale and resampled once at the release. Esc puts the layer back.
- **Import** (I) draws blind from the input folder through `zyme-io`: no repeats until every picture has come once, `.zyme` pieces flattened, `.zb` skipped, lineage the file's path. It lands fitted within 65% of the canvas, cascading 36 px from an untouched previous import. Spent only once it lands.
- **Settings:** Input and Output folder, each with Choose…, writing `io.json` at once and following it within a second. A missing input draws from `~/Zyme` and says so.
- **Saving:** Save (Mod + S) asks once, offering `untitled.zyme` in the output folder, then saves in place; Save As (Mod + Shift + S) always asks, and the new piece's `derived_from` names the bundle it was saved from. Saving over a bundle writes beside it and swaps it in. New asks twice on an unsaved piece.
- **Redraws:** only the area a gesture changed is flattened again. The layers under the current one are flattened once at the press and held, so moving the top layer composites one layer per frame however many lie under it.
- **Measured** (release, 24 threads, 1000 × 860 view): a warp drag step 4 ms at fit and 8 ms at 1× for a 1000 px layer (63 and 64 ms before #95), 10 and 12 ms for 2000 px (230 and 225 ms); the release 8–10 ms and about 30 ms. A resize step the same; its release 8–9 and 25–26 ms. Blur's effect on 1600 × 2000 19 ms (117 before #102's restructure); a Blur press about 27 ms, a Smudge press 6–9 ms.

### Built

- The MVP: six tools with budgets, blind import, layers, blend modes, `.zyme` save (14 October 2026).
- Settings for its input and output folders (#53, 0.4.0).
- The camera: pasteboard, zoom, pan, crop matte (#92, [55], 0.5.0).
- Brush size in screen pixels (#93, [56], 0.5.1).
- Keys: one dispatcher, Esc, hovers, the Keys sheet (#94, [57], 0.5.2).
- Warp previews at display scale (#95, [58], 0.6.0).
- Import cascades (#97, [60], 0.6.2).
- Shift from winit's modifiers (#100, 0.6.4).
- Smudge and Blur reach the whole canvas; the blur restructured (#102, 0.7.0).
- Warp keeps its lattice (#103, 0.8.0).
- Clip to canvas, one toggle for every tool (#252, [150], 0.12.0).
- Resize handles on Move (#101, [64], 0.9.0).
- Its canvas extracted into `zyme-canvas` (#108, [66], 0.9.1); the canvas on screen shared with Z (#109, 0.9.2).
- The import draw moved from the Pool to `zyme-io` (#50).
- On Slint's Qt backend (#176, [115]).
- Pixel-fine Noise grain, replacing #96's 4 × 4 cells (#211, [128], 0.11.2).
- The canvas on screen at its own pixels, paced (#303, [178], 0.12.1, through `zyme-canvas`).
- Warp and resize drawn at the view's pixels while dragged, flattened once on release (#304, [179], 0.12.2, through `zyme-canvas`).

### Gaps

- Warp's and a resize's release on a big layer is one late frame (about 30 and 25 ms at 2000 px). Previews ignore the screen's scale factor, so they're softer on HiDPI.
- A warped layer holds a second copy of its pixels until something else changes them. The kept lattice isn't saved.
- A picture imported mid-drag lands as the current layer and the gesture goes on in it.
- Shift pressed mid-resize takes effect at the next pointer move. Handles on a layer under about 28 px on screen overlap. No rotation (§4).
- Off the canvas a layer is drawn in `Normal`, and a stroke on a layer that hangs off copies it into its own image each frame.
- Blur's radius is still in canvas pixels. (Past 1× the canvas shows its pixels as squares since [178].)
- While a Smudge or Blur stroke is held the layer is canvas-sized, so a save then writes the margin. A stroke started off the canvas can't reach past its edge.
- No reordering, hiding or deleting layers. No reopening a saved piece: budgets belong to a composition.
- The winit Shift fix is an unstable Slint hook, so a Slint upgrade may need it adjusted.
- Debug builds are slow: use `cargo run --release -p zyme-promise`.
- Not clicked through by hand: the gestures were driven in tests and checked by eye.

## 8. Connects to

- **file-format:** writes `.zyme`, with layers, blend modes and `derived_from`.
- **file-browser:** its pieces land in a folder of `~/Zyme` and give Files' inspector real lineage chains (the library's, until #74).
- **brush-format:** brushes could take a `.zb` mask as their dab shape later.
- **io:** `zyme-io`, the central input/output config (`io.json`) and the draw every import comes from (was the Pool).
- **app-template:** built on `zyme-app` with `zbuild new promise`.
- **app-feel:** `core/app-feel.md`, the rules harvested from Zyme Draw; Promise takes each one that touches a component it has ([55]–[60]).
