---
type: app
status: building
priority: P1
constraint: other
platforms: linux, mac, windows
connects: [file-format, file-browser, brush-format, app-template]
updated: 2026-10-24
---

# Promise

*Working title.*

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
- **Import is a blind random drop** from its input folder: one image, no choosing, landing as a new layer. *Revised 22 October 2026: the Pool is retired (`decisions-log.md`). The input folder is Promise's entry in the central `io.json` (#53), `~/Zyme/Default` by default, set in its settings.*
- **Promise has an input folder and an output folder, set in its settings** (#53, `decisions-log.md` 22 October 2026). Both are its entry in `<config>/zyme/io.json`, the only truth, which Files (the library until #74), Connections and a future node graph also edit; a change made elsewhere shows in the panel within a second. Save opens in the output folder (`~/Zyme/promise_output`); Promise never writes there on its own. A `.zyme` piece in the input folder is drawn like any picture and lands **flattened**, as one layer whose `derived_from` is the piece's path: Promise works one layer at a time.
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

- **No-undo is tool behaviour, not a format flag** (`CONTEXT.md` §8, item 5). The later idea still applies: the manifest could record that a piece was made without undo, and with what budgets, so the constraint becomes a property of the work.
- **Brush engine as in Zyme Draw:** a softness setting (0 is a hard edge), a dab every 35% of the radius, settings fixed for the length of a stroke, dabs piling up within a stroke but never past its strength. Sizes are in screen pixels, 6–300, so zooming in is the precision control and the slider the coarse one (`core/app-feel.md` §3.3, decided 24 October 2026; built in #93). No pen pressure in the MVP.
- **First budgets, to be tuned by using it:** blur 12, noise 6, erase 16, smudge 10, warp 5, imports 8 (`crates/zyme-promise/src/tools.rs`).
- **The canvas is 1600 × 2000**, 4:5 as Zyme Draw's, shown on white paper. The saved `.zyme` keeps its transparency.

## 4. Open questions

- **The budgets themselves:** the first numbers (§3) are guesses. Should they differ per piece, or be set when a piece starts?
- **The constraint tag.** None of chance, time, social or depth fits a budget. It's `other` for now. Is it a new tag (`scarcity`, `wear`)?
- **The name.** "Promise" is the working title.
- **Placing a layer:** can a layer be moved, scaled or rotated after it drops in, or does it land where it lands?

## 5. Ideas

- **The tool gets worse as it wears**, not just its button: a blur that starts to smear, an eraser that only half works, a warp that drifts. *Liked, 14 October 2026; noted, not for the MVP.*
- Zyme Draw's "Bruise" (hue, saturation and brightness painted in) runs on the same engine as blur and noise, so it would cost almost nothing to add later.
- The manifest records how many uses were left, so Files' inspector can show how a piece was spent.
- Budgets as a parameter of the piece: a 20-gesture composition, a 200-gesture one.

## 6. Research

- **Zyme Draw** (github.com/stewratt/zymeDraw): the source of the algorithms. Where each one lives:
  - The stroke engine and dabs: `frontend/src/editor/brushCore.js`.
  - Blur and noise ("Dust") are "reveal" brushes. They paint in a full-strength effected copy of the canvas through the stroke mask, at an intensity: blur radius 2–40 (default 10) at intensity 0.7; noise one ±90 grey offset per display pixel, at intensity 0.15. Promise lays it in 4 × 4 cells of canvas pixels and opens it at 0.11 (#96), since its canvas is seen well under 1:1.
  - Erase is the mask brush's "conceal" op (`brushCore.js` `createMaskSession`). Zyme Draw only applies it to placed images; here it applies to any layer.
  - Smudge ("Smieer", `smieerSession.js`) is a pickup brush. Dabs are spaced at 8% of the radius and jittered by 6%; strength defaults to 0.6.
  - Warp ("Gwarp", `warpMesh.js`) is a 2–5 cell lattice through a Catmull-Rom bicubic surface, drawn as a textured mesh. In wgpu that's a triangle mesh with clamp-to-edge sampling.
  - Import (`backend/image-source.js`) reads a local folder or an HTTP folder (`index.json` or a directory listing). An image lands centred at 65% of the canvas, at full resolution.
- **iOS Zyme:** no layers, no undo, purely destructive. A precedent for the no-undo half.
- **Oulipo:** constraint as a generative engine.

## 7. MVP

A canvas and a layer list. Import drops a random image from the input folder as a new layer. The six tools sit in a menu, each with a stroke counter that runs down and a button that fades as it does; at zero the tool is disabled for the rest of the piece. Layers can be moved and given a blend mode freely. Save writes a `.zyme` with each imported layer's `derived_from` set.

**Built 14 October 2026** (`crates/zyme-promise/`, in `zyme-desktop`):
- **The window:** the tools down the left (keys V, B, N, E, S, W, named on hover), each showing its strokes left and fading as they go, unusable at zero. The canvas in the middle. On the right, the tool's settings (size, softness, strength, and blur's radius) and the layers, top first, with the current layer's blend mode as five buttons.
- **The camera** (#92, 0.5.0; `core/app-feel.md` §3.1): the 1600 × 2000 canvas is a page on a pasteboard, a dark void, and the camera moves the view, never the piece; nothing of it reaches a save. **Ctrl/Cmd + scroll** zooms toward the cursor's screen point, `zoom *= 1 − Δy × 0.0018`, from 0.1× to 8× of the canvas's own pixels; plain scroll does nothing. Slint's winit backend already turns a mouse wheel's line into 60 px and passes a trackpad's pixels, so one notch is an 11% step; a single event is capped at 120 px. **Space + drag** or **Ctrl/Cmd + drag** pans: the key arms the hand on its way down (the cursor turns to a hand), holding it changes nothing, a press while armed goes to no tool and spends nothing, Space's key-repeat is ignored, it stays armed until both keys are up, and the window losing the keys disarms it. A press with Ctrl/Cmd held also pans, in case its key-down went to another window. A **soft clamp** keeps at least 96 screen px of the canvas in the view on each axis. **0** fits and centres the canvas at 0.9 of the view; a window resize, New and the first import of a piece re-fit through the same function. The whole view takes the pointer, so a stroke or a move can start off the canvas; tools still get canvas pixels, converted in one place (`Studio::pointer_down`/`pointer_moved`). The **crop matte**: everything outside the canvas dimmed (`rgba(18,18,20,0.62)`, one even-odd `Path`) with a hairline at the edge. A layer that hangs off the canvas shows past it under the matte: each such layer is drawn as an image of its own under the canvas (made when it first hangs off and again after its pixels change), at its opacity but without its blend mode, since there's no paper to blend with out there. The brush ring and warp nodes follow the camera. The camera is a plain Rust module (`src/camera.rs`, no Slint), ready to move to a shared crate when a second app needs one.
- **Brush size** (#93, 0.5.1; `core/app-feel.md` §3.3, §3.4): in screen pixels, 6–300, one range for the slider, the keys and the drag. The ring is that many screen pixels at any zoom. The zoom is divided out in one place, when a stroke starts (`Studio::stroke_settings`), and the stroke keeps its settings to its release, so its footprint in the piece is the ring at its press. `[` / `]` step it by 5, by 10 with Shift (`{` / `}` matched too, as Slint has no physical keys). **Shift + drag** on the canvas with a brush resizes it: the ring stays where the press began, 1 px dragged is 1 size unit, right grows, the slider follows; it's never a stroke and spends nothing. With Move or Warp, Shift + drag is the tool's as before. The tools open at 115 (blur, noise), 45 (erase) and 75 (smudge): their old canvas sizes as seen at the opening window's fit (about 0.38×).
- **Keys** (#94, 0.5.2; `core/app-feel.md` §3.4): every key-down goes to one dispatcher (`src/keys.rs`, plain Rust over the window's key event; the `.slint` only forwards it). It tries three scopes, most specific first: an open panel (the Keys sheet, then Settings), then the tool in hand and its gesture, then the window; the first that acts takes the key, and one that declines lets it fall through. A focused text field gets every key (Promise has none yet; the check is the dispatcher's, from the window's focus scope not holding the focus itself), and an Alt combination never dispatches. **Mod** is Cmd on macOS and Ctrl elsewhere: Slint already reports Cmd as Control there, so only the name shown changes. The window's keys: the tool letters V, B, N, E, S, W (Promise's own), I to import, 0 to fit, Mod+S and Mod+Shift+S, `?` for the sheet, and Space and Ctrl/Cmd arming the hand. The tool's: `[` / `]` with a brush, and Esc. **Esc backs out one level and never marks:** it closes the Keys sheet or Settings; otherwise it abandons a press that hasn't marked anything (a pan, a resize, a move, a warp node taken but not dragged), putting back what it moved, the view, the size or the layer, so the rest of that drag reaches nothing and its release spends nothing; otherwise it does nothing. A brush marks at its press, so Esc doesn't stop a stroke. No key spends a use. New has no key: it ends the piece, so it's click only, and asks twice on an unsaved piece. **Hovers name the key:** each tool ("Blur — B"), Import ("Import — I"), Save ("Save — Ctrl+S"), Save As ("Save As — Ctrl+Shift+S") and Keys ("Keys — ?") show a small solid label beside them while the pointer is over them (Slint has no tooltip; `ZButton` now says when it's hovered, and the label is drawn over the window and takes no pointer). The **Keys sheet**, from a **Keys** button in the top bar or `?`: every binding on a solid sheet over the middle of the window, built from the same table (`keys::sheet`). It's modal: it swallows every key but Esc, and Esc or a click anywhere closes it. **Shift is winit's, never Slint's** (#100, 0.6.4; `keys::ShiftKey`): Promise takes Shift from winit's `ModifiersChanged` (through Slint's `unstable-winit-030` hook, `on_winit_window_event`), and lets go when the window loses focus; it starts up. The Shift + drag resize and the dispatcher (Shift + `[ ]`, Save As) read it, never Slint's `modifiers.shift`. Slint 1.18 tracks modifiers from key events alone and clears them only on focus loss, and under xkb's `shift:both_capslock_cancel` a Shift key's release doesn't translate into any Slint key at all (a key logger on the author's machine saw Shift go down and never come up, while winit's modifiers reported every release), so Slint's Shift stuck after the first Shift and every plain drag resized. *0.6.3 guessed the release came as Caps Lock; it doesn't arrive at all.* Ctrl's release does arrive, so Ctrl is left to Slint.
- **Warp previews** (#95, 0.6.0; `core/app-feel.md` §3.2 preview cheap, commit once, §3.3 the lattice, §3.6 handles): while a node is dragged the layer is bent at **display scale**, the zoom at the press (at most 1×, held for the gesture), and only the part in the view is drawn; on release it's bent once at full resolution from the layer as it was, byte for byte the warp it always was. Preview and release draw one mesh (the 3 × 3 lattice cut 8 × 8 per cell) with one set of bounds, so the release changes only the sharpness, never the shape or the place. The preview is drawn from the layer averaged down by the whole factor under 1 ÷ zoom (made once, at the press, so it doesn't shimmer), stretched back to full size by nearest pixel to stand in the layer and flatten with the rest (blend modes and the layers above stay right), and shown as it is past the canvas's edge. It's drawn once a frame, not once a pointer move. A zoom, a fit or a resize mid-drag draws it again for the new view. Save and Save As wait for the release, so the preview never reaches a file. The **lattice** is drawn along the bent surface (its lines are the mesh's own edges, dark under light, at a width the zoom doesn't change), so it never shows a crease the warp doesn't have. A node takes a press within **14 screen px**, whatever the zoom. The warp and the view onto white are drawn in bands on several threads, and the view is kept twice, painted in turn, so a frame no longer copies the view Slint still holds. Measured in a release build on the dev host (24 threads), one drag step (the move, its frame, what hangs off) in a 1000 × 860 view, before → after: a 1000 px layer 63 → 4 ms at fit (0.39×) and 64 → 8 ms at 1×; a 2000 px layer 230 → 10 ms at fit and 225 → 12 ms at 1×. The release costs 8–10 ms (1000 px) and about 30 ms (2000 px), once; the press 1–12 ms. In the window, a drag of a 1040 px layer at 0.51× drew a frame every 10–14 ms (as fast as the pointer moved) with 3–5 ms of work each. The crop matte's hole is now held to a pixel past the view: with the canvas zoomed past the view, FemtoVG stopped drawing every stroke in the window (the panel borders, and so the lattice), a fault [55] left that showed on master too.
- **Grain** (#96, 0.6.1; `core/app-feel.md` §3.2 the preview must match the export): noise lays one ±90 grey offset per **4 × 4 cell** of canvas pixels (`reveal::GRAIN_CELL`), still seeded and monochrome. Finer grain (2 × 2 cells before) averaged away on screen at fit, so the saved piece was grainier than the one you made. The canvas is seen at 0.38–0.5 at fit (0.38 in the opening window); box-averaged to 0.38, a 2 × 2 cell keeps about 57% of its 1:1 amplitude, 3 × 3 about 71%, 4 × 4 about 78%, the smallest within a quarter of 1:1, which a test holds at 0.38, 0.45 and 0.5. Noise opens at strength **0.11** (was 0.15): 0.15 at 57% is how the grain looked at fit, and 0.11 at 78% looks the same on screen, so now the export is what you saw. In the window, one stroke read the same at fit (0.51×) and at about 1×: a screen deviation of 2.94 and 2.95 grey levels.
- **Import** (I) draws blind from the input folder through `zyme-io` (0.3.0, #50; it was the Pool through `zyme-pool`; the folder set in `io.json` since #53): no repeats until every picture has come once, never the same one twice in a row, the folder read again on each draw (a different folder starts afresh), `.zyme` pieces drawn whole and flattened, `.zb` brushes skipped. Lineage is the file's path. An empty folder says so and names it. It reads and scales the picture on a worker thread, and an import is only spent once the picture lands. It **lands** fitted within 65% of the canvas, centred; while the layer below is still where its own import put it (not moved, not warped out of its rectangle), the new one cascades **36 px down and right** of the centre of that layer's slot instead, so a second import doesn't hide the first (#97, 0.6.2; `core/app-feel.md` §3.2). A cascade that would carry the centre past the canvas's edge lands centred again, as does any import after a move.
- **Settings** (#53, 0.4.0): a **Settings** button in the top bar opens a panel under it, at the right, with **Input folder** and **Output folder**, each its path (with `~`), a **Choose…** button (`zyme_app::pick_folder`) and a line under it. Esc or the button closes it. A choice writes `io.json` at once. Promise joins the config when it starts (its entry added at the defaults the first time, `~/Zyme/Default` and `~/Zyme/promise_output` made) and looks at the file once a second and on every draw. A missing input folder is drawn around: Import reads `~/Zyme/Default` and the status line says so ("~/Refs is missing: drawing from ~/Zyme/Default."), as does the panel; a missing output makes Save open in the home folder. The setting is kept either way. A folder renamed or moved in Files or on the desktop is followed in the file.
- **Saving** (Ctrl+S) opens the save dialog (`zyme_app::save_file`) the first time, offering `untitled.zyme` in the output folder; later saves go to the same bundle, in place. **Save As** (Ctrl+Shift+S, and the button beside Save) always opens it, offering the current name and folder; the piece then belongs to the new path, and its `derived_from` names the bundle it was saved from. `.zyme` is added to a typed name that lacks it. Saving over an existing bundle writes the new one beside it and swaps it in (`zyme_format::save_as`), so a failed save keeps the old piece. New asks twice if the piece isn't saved.
- **How it works:** pixels are worked on the CPU a gesture at a time. Only the area a gesture changed is flattened again, through `zyme_format::flatten_area`, and shown on white. Every gesture changes only the current layer, so at the press the layers under it are flattened once into a canvas-sized buffer (reused from gesture to gesture), and each frame copies that in and composites the current layer and those above it (`zyme_format::composite_area`, #87). It's dropped at release and whenever the stack changes: an import, another layer chosen, a blend mode. *Moving the picture just imported, the top layer, is one layer composited per frame, however many lie under it.*
  - Blur, noise and erase share one engine: the effect is made once when the stroke starts and the stroke reveals it.
  - Blur is three box blurs approximating a Gaussian, in premultiplied alpha.
  - Smudge is Zyme Draw's pickup brush.
  - Warp is a 3 × 3 Catmull-Rom lattice drawn as a triangle mesh, previewed at display scale and committed once at full resolution. One drag of a node is one stroke, and pressing away from a node does nothing and costs nothing.
- **Gaps:**
  - Warp's release is a full-resolution warp and a full flatten of what it covers, about 30 ms for a 2000 px layer: one late frame at the end of a drag on a big layer. The display scale is the zoom, not the zoom times the screen's scale factor, so on a HiDPI screen the preview is softer than the screen.
  - A picture imported during a drag lands as the current layer mid-gesture, and the gesture goes on in it (true of every tool, not new with the warp).
  - Off the canvas a layer is drawn in `Normal`, whatever its blend mode, and a brush stroke on a layer that hangs off copies the whole layer into its own image each frame (layers inside the canvas cost nothing).
  - The canvas is drawn smooth at every zoom, not pixelated past 1×. Blur's radius is still in canvas pixels (only the size moved to the screen).
  - The macOS rule (suppress the context menu only while the modifier is held) has nothing to apply to: Promise has no context menu.
  - **Any Slint app that reads `modifiers.shift` has the stuck-Shift bug on layouts like `shift:both_capslock_cancel`**, where Shift's release never reaches Slint: Files reads Shift for selection. The fix (winit's modifiers through `unstable-winit-030`) belongs in `zyme-app`, for every winit app; that's the follow-up. Files on the Qt backend needs its own answer. The hook is an unstable Slint API, so a Slint upgrade may need it adjusted.
  - Debug builds are much slower throughout: use `cargo run --release -p zyme-promise`.
  - No reordering, hiding or deleting layers.
  - No reopening a saved piece: budgets belong to a composition, and reopening would need them saved with it.
  - Not clicked through by hand: the gestures were driven through the same code in a test and their output checked by eye, and the window was checked empty, not in use.

## 8. Connects to

- **file-format:** writes `.zyme`, with layers, blend modes and `derived_from`.
- **file-browser:** its pieces land in a folder of `~/Zyme` and give Files' inspector real lineage chains (the library's, until #74).
- **brush-format:** brushes could take a `.zb` mask as their dab shape later.
- **io:** `zyme-io`, the central input/output config (`io.json`) and the draw every import comes from (was the Pool).
- **app-template:** built on `zyme-app` with `zbuild new promise`.
- **app-feel:** `core/app-feel.md`, the rules harvested from Zyme Draw; Promise takes each one that touches a component it has ([55]–[60]).
