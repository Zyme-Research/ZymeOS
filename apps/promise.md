---
type: app
status: specced
priority: P1
constraint: other
platforms: linux, mac, windows
connects: [file-format, library, brush-format, pool, app-template]
updated: 2026-10-14
---

# Promise

*Working title.*

## 1. Purpose

A simple collage tool with no undo. Images drop in as layers, from the server or a folder you choose, and you work them with a small set of gestures: blur, noise, erase, smudge, warp and the blend modes. Every gesture is final, and each tool has a limited number of uses per composition. Its button wears away as you use it, until the tool is gone. You're making a promise with each mark. It's also the first app that makes `.zyme` pieces, so the library's lineage gets real chains.

## 2. Decided

*14 October 2026.*

- **No undo.** Every gesture writes into the pixels for good. *"Painting has no undo" (`CONTEXT.md` §2), and here it's the point of the tool, not a setting.*
- **Each tool has a limited number of strokes per composition, and its button fades as they're used** until the tool is no longer available. *The second constraint, alongside no undo: a composition is a fixed number of gestures.*
- **A use is a stroke.** One press-drag-release of a brush, one warp gesture, one import. *The simplest count, and one you can feel while working.*
- **Budgets reset with each new composition.** *The tools don't age across pieces. This is Promise's own rule, not a pattern for other tools.*
- **Running out disables that tool for the rest of the piece, and nothing more.** The piece isn't ended; you keep working with what's left and save when you choose.
- **Changing a blend mode and moving a layer are free.** Only marks on pixels and imports use up a budget.
- **Import is a blind random drop** from the Pool (`core/pool.md`): one image, no choosing, landing as a new layer.
- **Tools are menu items, all on screen, as in Photoshop.** *They aren't dealt or drawn as in Zyme Draw; the scarcity comes from the budgets, not from chance.*
- **The tools, ported from Zyme Draw** (its algorithms and defaults; see §6):
  - **Blur:** one brush, a Gaussian blur painted in through a soft dab, with a radius setting.
  - **Noise:** monochrome grain painted in the same way.
  - **Erase:** erases the current layer to transparency.
  - **Smudge:** a pickup brush that carries colour along the stroke.
  - **Warp:** a grid warp on the current layer, not liquify.
  - **Blend modes:** set per layer.
  - **Import:** a random image from the Pool, dropped in as a new layer.
- **Blend modes are the format's five:** `normal`, `multiply`, `screen`, `darken`, `lighten`. *Zyme Draw also uses overlay, color and soft-light, but adding them would change `core/file-format.md`'s fixed set. Not now.*
- **The work is a layered `.zyme`.** Each imported image is a layer with `derived_from` set to its source. *That keeps where every layer came from, which is what the library shows. Zyme Draw flattened everything into one canvas after each tool.*
- **Brushes, smudge and warp act on the current layer.**

## 3. Leaning

- **No-undo is tool behaviour, not a format flag** (`CONTEXT.md` §8, item 5). The later idea still applies: the manifest could record that a piece was made without undo, and with what budgets, so the constraint becomes a property of the work.
- **Brush engine as in Zyme Draw:** size 6–300, soft or hard with a softness setting, a dab every 35% of the radius, settings fixed for the length of a stroke. No pen pressure in the MVP.

## 4. Open questions

- **The budgets themselves:** how many strokes each tool gets, and whether they differ per tool.
- **The constraint tag.** None of chance, time, social or depth fits a budget. It's `other` for now. Is it a new tag (`scarcity`, `wear`)?
- **The name.** "Promise" is the working title.
- **Placing a layer:** can a layer be moved, scaled or rotated after it drops in, or does it land where it lands?

## 5. Ideas

- **The tool gets worse as it wears**, not just its button: a blur that starts to smear, an eraser that only half works, a warp that drifts. *Liked, 14 October 2026; noted, not for the MVP.*
- Zyme Draw's "Bruise" (hue, saturation and brightness painted in) runs on the same engine as blur and noise, so it would cost almost nothing to add later.
- The manifest records how many uses were left, so the library can show how a piece was spent.
- Budgets as a parameter of the piece: a 20-gesture composition, a 200-gesture one.

## 6. Research

- **Zyme Draw** (github.com/stewratt/zymeDraw): the source of the algorithms. Where each one lives:
  - The stroke engine and dabs: `frontend/src/editor/brushCore.js`.
  - Blur and noise ("Dust") are "reveal" brushes. They paint in a full-strength effected copy of the canvas through the stroke mask, at an intensity: blur radius 2–40 (default 10) at intensity 0.7; noise one ±90 grey offset per display pixel, at intensity 0.15.
  - Erase is the mask brush's "conceal" op (`brushCore.js` `createMaskSession`). Zyme Draw only applies it to placed images; here it applies to any layer.
  - Smudge ("Smieer", `smieerSession.js`) is a pickup brush. Dabs are spaced at 8% of the radius and jittered by 6%; strength defaults to 0.6.
  - Warp ("Gwarp", `warpMesh.js`) is a 2–5 cell lattice through a Catmull-Rom bicubic surface, drawn as a textured mesh. In wgpu that's a triangle mesh with clamp-to-edge sampling.
  - Import (`backend/image-source.js`) reads a local folder or an HTTP folder (`index.json` or a directory listing). An image lands centred at 65% of the canvas, at full resolution.
- **iOS Zyme:** no layers, no undo, purely destructive. A precedent for the no-undo half.
- **Oulipo:** constraint as a generative engine.

## 7. MVP

A canvas and a layer list. Import drops a random image from the Pool as a new layer. The six tools sit in a menu, each with a stroke counter that runs down and a button that fades as it does; at zero the tool is disabled for the rest of the piece. Layers can be moved and given a blend mode freely. Save writes a `.zyme` with each imported layer's `derived_from` set. Until the Pool exists (`core/pool.md`, stage 1), import reads `~/Pool` as a plain folder.

## 8. Connects to

- **file-format:** writes `.zyme`, with layers, blend modes and `derived_from`.
- **library:** its pieces land in a library folder and give the lineage panel real chains.
- **brush-format:** brushes could take a `.zb` mask as their dab shape later.
- **pool:** where every import comes from.
- **app-template:** built on `zyme-app` with `zbuild new promise`.
