---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [brush-format, file-browser, canvas, composter]
updated: 2026-11-28
---

# File format

## 1. Purpose

`.zyme` is Zyme's own layered image format: a small mutable **manifest** saying how layers stack, plus immutable **chunks** of pixels named by the hash of their contents. It exists for two reasons. Layers need to move between Zyme apps intact, and every layer needs to carry where it came from (lineage), because Files' lineage view is built on that ancestry. Flat formats (PNG, JPEG) stay the way to leave the ecosystem; `.zyme` is the way to stay inside it. This file lives in `core/` because every app that keeps layers reads and writes it.

## 2. Decided

*Carried from `CONTEXT.md` §4.4 (25 September 2026), plus the 14 October 2026 calls.*

- **Two tiers.** Flat (PNG, JPEG and other standard rasters), which any app consumes; layered (`.zyme`). Apps that don't take layers flatten on read.
- **The layered format is Zyme's own, `.zyme`.** *A distinct format makes the ecosystem legible.*
- **Read broadly, write narrowly.** Write only `.zyme` and flat rasters. Never write PSD. *Reading a foreign format is bounded work; writing one faithfully is a bottomless pit.*
- **Destructive versus non-destructive is the tool's call, not the format's.** *The format records state, not policy.*
- **Every layer can carry a lineage reference.** *A collage imported into a new composition brings its ancestry with it.*
- **The MVP is Phase 1 work, not Phase 2** *(14 October 2026)*. *The first apps needed it, and lineage is the hardest thing to retrofit.*
- **The manifest is JSON.** *serde, TypeScript and Swift all read it natively; humans rarely edit manifests, programs always do.* Same as `.zb`.
- **A `.zyme` is a bare directory in the MVP**, zipped later by a "pack" step. *Inspectable with `ls`, diffable, no zip library; the same habit as `.zb`.*
- **Lineage is an optional free string, `derived_from`.** Its meaning is settled later (§4); the field exists from day one so nothing needs migrating. Same name as in `.zb`.
- **Chunks are named by their BLAKE3 hash.** *Fast on a Pi, a small pure-Rust crate, ports exist for Swift and TypeScript.*
- **Layers are positioned:** each has its own size and an `x`/`y` offset on the canvas. *A small cut-out stays small on disk, and moving a layer rewrites only the manifest, never a chunk. That suits collage.*
- **Blend modes are a small fixed set:** `normal`, `multiply`, `screen`, `darken`, `lighten`. A reader treats a mode it doesn't know as `normal`. *These are the modes that matter for paper and print.*
- **A flat picture's lineage lives in its folder's sidecar** *(3 November 2026, [114], #175; `decisions-log.md`)*. A PNG can't carry `derived_from`, so the folder's `.zyme-library.json` carries it (§2a). *A part stays a plain PNG with alpha that any tool opens; the lineage travels with the folder.*

## 2a. Spec (as shipped)

*What `zyme-format` 0.13.0 reads and writes. Every addition since the MVP keeps the `zyme` version at 1: a reader skips fields it doesn't know and shows the layer without them, and such a reader saving the file drops them. A piece without an addition writes back byte for byte.*

### Bundle and manifest

```
harbour.zyme/
├── manifest.json
├── preview.png        the flatten, written by every save
└── chunks/
    ├── 9f2c…e1.png     one file per layer state, named <blake3 hex>.png
    └── 41ab…07.png
```

```json
{
  "zyme": 1,
  "width": 2400,
  "height": 1600,
  "derived_from": "optional free string",
  "layers": [
    {
      "name": "paper",
      "chunk": "9f2c…e1",
      "x": 0, "y": 0,
      "width": 2400, "height": 1600,
      "blend": "normal",
      "opacity": 1.0,
      "visible": true
    },
    {
      "name": "torn map",
      "chunk": "41ab…07",
      "x": 310, "y": -40,
      "width": 900, "height": 1200,
      "blend": "multiply",
      "opacity": 0.85,
      "visible": true,
      "derived_from": "scans/harbour-map.jpg"
    }
  ]
}
```

- `layers` runs **bottom to top**, the order they're composited in.
- `chunk` is the full 64-character lowercase hex hash; the file is `chunks/<chunk>.png`. Chunk names are checked as 64 hex characters before they become paths.
- A layer's `width`/`height` repeat the chunk's size, so a reader can lay out a document without decoding any PNG. If they disagree with the chunk, the reader refuses the file.
- `x`/`y` may be negative, and a layer may extend past the canvas. Anything outside is clipped on flatten, not deleted. *Dragging a piece off the edge and back shouldn't lose it.*
- `opacity` is 0.0–1.0. `visible` defaults to `true` and `blend` to `normal` when absent. Layer names needn't be unique.
- `derived_from` sits on the document as well as on each layer, as in `.zb`. *A whole composition can come from somewhere too.*
- Readers ignore fields they don't know. A reader refuses a `zyme` version above its own.

### Chunks and saving

- **Chunks are 8-bit RGBA PNGs, sRGB, straight (not premultiplied) alpha.** *It's what scans, JPEGs and every image crate produce, and what other tools expect when someone opens a chunk directly.*
- **The hash is over the PNG file's bytes**, not the decoded pixels. *Anyone can check a chunk with `b3sum` and nothing else, as with Git. The cost is that the same pixels encoded twice give two chunks, which is harmless.* `load` checks every chunk against its hash, so a damaged chunk is refused rather than shown wrong; `load_manifest` reads layout and lineage without decoding pixels.
- **Chunks are never overwritten.** Saving writes only chunks that don't exist yet, then writes `manifest.json.tmp` and renames it over `manifest.json`. *A crash mid-save leaves the old manifest pointing at chunks that all still exist. These are the commit and manifest-update speeds of `CONTEXT.md` §4.4; the live speed is the app's business.* A layer's pixels are private behind `pixels_mut` and `set_pixels`, which forget its chunk, so saving re-encodes only changed layers, with no dirty flag for apps to forget.
- **`save_as`** writes a whole new bundle under a hidden name beside the target (`.name.zyme.<pid>.saving.zyme`) and swaps it in by renames, the old one removed only once the new one is in place, so saving over a piece never loses it. An in-place save is `save`.
- **Every save writes `preview.png`** beside the manifest: the flatten, 8-bit RGBA, sRGB, straight alpha, for anything that wants a look without decoding layers. Written before the manifest, with fast PNG compression.
- **Unreferenced chunks stay on disk** until garbage collection is decided (§4).
- **A flat image read as a `.zyme` is a one-layer document** the image's size, with `derived_from` set to its path. *That way importing a scan starts its lineage.* `export` writes PNG or JPEG by extension; JPEG is flattened onto white.

### Layer masks

A layer may carry a `mask`, a non-destructive cutout: a greyscale chunk that hides the layer's pixels without erasing them.

```json
"mask": {
  "chunk": "5d1e…a0",
  "x": 0, "y": 0,
  "width": 900, "height": 1200,
  "default": 0,
  "enabled": true
}
```

- The chunk is an **8-bit greyscale PNG**, white showing the layer, black hiding it, in `chunks/` and named the same way. Its `width`/`height` are checked like a layer's.
- It has **bounds of its own**: its corner at `x`/`y` **relative to the layer's corner**, so moving a layer rewrites only the layer's `x`/`y`. Outside its bounds the mask is `default` (0–255; 255 when absent). An adjustment layer's mask has the canvas's corner.
- `enabled: false` keeps the mask but hides nothing (Photoshop's Shift + click). Absent, it's `true`.
- **Flattening multiplies the layer's alpha by the mask**, `round(alpha × mask / 255)`, the same sum Apply mask bakes in, so applying a mask doesn't change the picture.
- It isn't trimmed on save: it's written at the bounds it has (in Z, the layer's own). *PNG packs a flat run into almost nothing, and a trim would make a new chunk for every touch of the edge.* A mask with no pixels is one pixel of its default. In the crate: `Mask`, `Mask::covering`, `Layer::masked`, `Layer::apply_mask`.

### Adjust: hue, saturation, lightness, brightness, contrast

A layer may carry five **live properties**, as `opacity` is: editable any time, applied to that layer alone when it's drawn and flattened.

```json
"hue": 120.0, "saturation": -25.0, "lightness": 10.0, "brightness": -30.0, "contrast": 40.0
```

- `hue` in degrees (−180–180); the others −100–100. Each is left out at 0; out of range reads as clamped; a value that isn't a number reads as 0.
- **Hue, saturation and lightness are Photoshop's Hue/Saturation, as GIMP models it:** each pixel to HSL; the hue turned; HSL saturation scaled by `1 + saturation / 100` (so −100 is HSL's grey) and clamped; back to RGB; then `lightness` mixes towards black (`c × (1 + L)`) or white (`c + (1 − c) × L`). No Colorize.
- **Brightness and contrast are GIMP's Brightness-Contrast** (its default, not the legacy one), applied after the HSL: brightness mixes towards black or white with `b = brightness / 200`, so ±100 goes halfway; then contrast scales about middle grey by `tan((contrast / 100 + 1) × π / 4)`, so −100 is flat grey and 100 a threshold.
- In sRGB values as stored; alpha stays; a fully clear pixel is left as it is. Rounded to bytes as the flatten rounds.
- In the crate, one `Adjust` holds all five (`LayerProps::adjust`, `#[serde(flatten)]` so the keys sit flat in the entry), one pass over the pixels: `Layer::adjusted`, `Layer::shown` (through the adjust and the mask), `Layer::apply_adjust` (baked in), and `Layer::keep_adjusted`, which keeps the adjusted pixels beside the layer until they change, so an app's redraws don't adjust each time.

### Filter: CSS's hue-rotate, saturate, brightness and contrast

A layer may also carry a **`filter`** ([433]): the CSS filter functions Zyme Draw draws its cards' colour with, live as the Adjust is, applied **after** it. Beside the Adjust, not instead of it: these multiply where GIMP's curves mix towards black or white, so Deck's Ghost, Stain and Hue mirror Zyme Draw's to the number.

```json
"filter": { "hue_rotate": 30.0, "saturate": 150.0, "brightness": 200.0, "contrast": 80.0 }
```

- `hue_rotate` in degrees (left out at 0); `saturate`, `brightness` and `contrast` in percent (each left out at 100, 0–1000, a value that isn't a number reads as 100). The entry is left out when nothing changes, so **a piece without one writes byte for byte as before**, and a reader that doesn't know it shows the layer unfiltered (and drops it if it saves). The `zyme` version stays 1.
- **The W3C Filter Effects functions, in this order:** `hue-rotate()` and `saturate()` as their fixed colour matrices (the `feColorMatrix` `hueRotate` and `saturate` types, luminance weights 0.213, 0.715, 0.072, not HSL), then `brightness()` multiplying each channel by `b`, then `contrast()`, `(c − ½)·k + ½`. The order is Zyme Draw's (Hue's `hue-rotate saturate brightness`, Ghost's and Stain's `brightness contrast`). Each function's result is held to 0–1 before the next; sRGB values as stored, the colour without its alpha, rounded to bytes once at the end; alpha stays, a clear pixel is left alone.
- In the crate: `Filter` (`LayerProps::filter`, `Filter::brightness_contrast`, `Filter::filter` for one pixel), and the layer's look as one: `LayerProps::is_plain`, `looks`, `adjust_pixel`. `Layer::adjusted`, `shown`, `keep_adjusted` and `apply_adjust` (and so Rasterise and a brush's press) take the Adjust and the filter together. Nothing Z or Promise sets uses it; Deck's Ghost and Stain set brightness and contrast, Hue the first three.

### Transforms

A layer may carry a `transform`, its pixels **scaled, turned and flipped about their centre** as they show, never baked in, so a picture on a Viz board keeps its full resolution however often it's scaled.

```json
"transform": { "scale": 0.25, "rotation": 30.0, "flip_x": true }
```

- `scale` (1 its own size), `scale_y` (only when stretched), `rotation` (degrees, clockwise on screen), `flip_x`, `flip_y` (in the pixels' own axes). Each is left out at its default, and the entry at the identity. A scale that isn't a positive number reads as 1; scales are held to 0.0001–10000.
- **`x`, `y` and the chunk size are unchanged:** the transform moves the pixels about the middle of that rectangle, flipped first, then scaled, then turned. So moving a transformed layer is still only `x`/`y`, and its mask goes with it.
- The pixels as they show (adjust, then mask) are mapped onto the canvas: each canvas pixel's centre mapped back and read bilinearly with premultiplied alpha, so a turned edge is soft; a quarter turn or a flip moves whole pixels exactly. A layer shown at less than half its size is first averaged down by the whole factor, so it isn't aliased.
- In the crate: `Transform` (`to_canvas`, `to_layer`, `corners`, `extent`), `Layer::extent`, `Manifest::transformed`. Z keeps layers as pixels, so a piece opened in it with transforms comes in with them baked.

### Adjustment layers

A layer may be an **adjustment layer**, `"kind": "adjust"`, holding an effect instead of pixels: **Blur, Noise or HSV**. As in Affinity, it's **painted on with a brush** through its mask and affects **every layer below it**. A layer with no `kind` is a layer of pixels.

```json
{
  "kind": "adjust",
  "name": "soften the sky",
  "blend": "normal", "opacity": 0.8, "visible": true,
  "effect": { "type": "blur", "radius": 12.0 },
  "mask": { "chunk": "77b0…3c", "x": 0, "y": 0, "width": 2400, "height": 1600, "default": 0, "enabled": true }
}
```

- It keeps `name`, `blend`, `opacity` (the amount) and `visible`, and has **no position or size of its own**: it covers the whole canvas.
- **White is where the effect applies.** An absent `mask` is **all black** (no effect anywhere, as [132] read it), and a disabled one applies the effect everywhere. A layer that covers the **whole canvas** ([155], Z's default for a new one) is written with an **explicit white mask**, never by leaving `mask` out: a mask whose pixels are all its `default` saves as a **1 × 1 chunk** of that grey (`Mask::compact`, adjustment layers only, and only when the mask changed since it was loaded), so a full-canvas white or black mask costs a few bytes, and every reader, old ones too, takes `default` 255 as white everywhere. Files from before keep their meaning: their masks are read as they were, and one left untouched writes back byte for byte.
- **The effects**, in `effect`, named by `type`. The key is `effect`, not `adjust`, so it can't be mistaken for a layer's own Adjust.
  - `blur`: a true Gaussian reaching `radius` canvas pixels (0–1000; σ a third of it), separable, in premultiplied alpha, the canvas's edge read past it. *Exact at fractional radii and the reference. From radius 8 up `zyme-format` draws it as three extended box blurs of the same variance ([156]), cost independent of the radius, within 4 bytes a channel (premultiplied, and alpha) of the exact kernel; the boxes reach up to a pixel or two past the radius, so an area's margin is the larger of the two. Below 8 the exact kernel draws it.*
  - `noise`: monochrome grain as the Noise brush lays it: a grey offset per canvas pixel (or per `size` × `size` cell; left out at 1), up to ±90 at an `amount` of 1. The offset is a hash (SplitMix64's finaliser) of a `u32` `seed` and the cell's place, so a flatten is **reproducible** and any area matches the whole. A clear pixel is left alone.
  - `hsv`: `hue`, `saturation`, `lightness`, the model of a layer's own Adjust.
- **Flattening applies it to everything below:** the composite so far goes through the effect, and the result is mixed over it through the blend, opacity and mask, `k = mask × opacity`, the premultiplied pixel moving towards `B(below, effect)` by `k`. Where the composite is opaque that's source-over at alpha `k`; where it isn't, the alpha moves towards the effect's rather than thickening.
- A reader **skips a `kind` it doesn't know**, and an effect `type` it doesn't know; a known one that's broken (a blur without a `radius`) refuses the file.
- In the crate: `Effect`, `Layer::effect`, `Layer::adjustment` (a new one, mask black; an app sets the mask it wants, Z's white or the selection), `ManifestEntry` (`Pixels` or `Adjust`), `Manifest::adjusted`, `PREVIEW`, and `mix_effect`, which mixes one pixel as a flatten does, for an engine that keeps the effect of what's below at hand. An adjustment layer's `x`/`y` in memory only move its mask, folded into the mask's corner on save. Z opens them whole ([133]); Promise reads a `.zyme` flattened; Viz leaves them off a board.

### A board's look

A Viz board ([141]) may carry `board` beside `derived_from`: how the board shows **behind** its pictures, set from Viz's File ▸ Board settings….

```json
"board": { "background": "#f4f4ef", "grid": "dots" }
```

- `background` is `#rrggbb`, lowercase; `grid` is `none`, `dots` or `lines`. Each is **left out while it's Viz's default** (the dark pasteboard `#0e0e0f`, no grid).
- **`board` is also the mark of a board** ([228]): Viz writes it on every save, `"board": {}` with neither set, and `zyme-format` writes whatever `Document::board` holds, empty or not. A `.zyme` without it is a piece, which Viz shows as one picture flattened to its canvas; a board saved before the mark is told by its shape (`apps/viz.md`). Files' opener types a `.zyme` with `board` as a board.
- Kept as the strings written (`BoardLook`), so a value Viz doesn't read (a later grid) never refuses the file; Viz shows its default for it.
- Nothing else reads the look: the flatten, `preview.png`, thumbnails and Z show the pictures only, and Z, which bakes a board's transforms in on open, doesn't keep its look.

### Flattening

Start from a transparent canvas of the document's size. For each visible layer from the bottom: adjust its pixels (HSL, then brightness and contrast, then its filter), multiply its alpha by its enabled mask, map them through its transform, apply its blend mode, scale by its opacity, and composite source-over. An adjustment layer applies its effect to the composite so far instead. All in sRGB space with straight alpha in and out; the separable blend formulas are the W3C Compositing and Blending ones. *Working in sRGB rather than linear light matches what Photoshop, Krita and GIMP do by default, so a flattened `.zyme` looks like the same stack in those tools.*

- **`flatten_area` and `composite_area`** give the same bytes as `flatten` for the same rectangle; `composite_area` composites a run of layers onto what a canvas already holds, so an app can keep the layers under the one it's working on flat. A blur's area reads a **margin of its radius** round it (several blurs, the sum).
- **Speed, on the CPU:** flattening walks row slices, takes shortcuts where the answer is the source or the backdrop, matches the blend mode once per layer, and splits large areas into bands of rows on up to eight threads; the noise and HSV passes and the effect mix go in bands too. Four 1040×832 layers went from 74 ms to about 1 ms (opaque, `normal`) and 4–7 ms (partial alpha, other modes) in release, so a live canvas flattens on the CPU.

### A flat picture's lineage

The folder's hidden `.zyme-library.json` (where tags and pulled pictures' `fetched` already live) has `derived`: file name → `{"from": "<a path relative to this folder, or absolute>", "how": "<short text: zyme-matte u2netp, zyme-shotgun crop 120,40 300px>"}`. `from` means what `derived_from` means and is walked the same way (Files' lineage: a path that resolves links and keeps walking, anything else shown as text). Written by Matte's `--run` and Shotgun's export through `zyme_io::record_derived`, a read-modify-rename of the whole file that keeps every other field; read by `zyme_filing::tags::FolderTags`, which keeps fields it doesn't know. An entry goes when its file does; a picture renamed or moved leaves its entry behind. Older readers ignore it.

### Code

`crates/zyme-format/`: no GPU, linked by every app that touches `.zyme`: the types, load, save, flatten, export, and opening PNG/JPEG as one-layer documents. `Document::board` and `Manifest::board` hold a board's look.

## 3. Leaning

- **[leaning]** Commits happen at three speeds (`CONTEXT.md` §4.4). Live and commit-on-save are built; **the autosave heartbeat** that would commit changed layers between saves isn't.
- **[leaning]** The pack step zips the bundle, OpenRaster-style, when single-file handling is needed (sharing, the contained world). Layout and extension are open (§4).
- **[leaning]** Chunks stay 8-bit. Revisit for 16-bit if levels show banding, as with brush masks.

## 4. Open questions

- **Lineage target.** Does `derived_from` point at a chunk hash, a composition, a path or a server image ID? How does it meet the recursion server's genealogy? Settled together with `.zb` lineage (`CONTEXT.md` §8). *Today it's a path, or a server URL for a pulled picture (`fetched` in the folder's sidecar).*
- **Flatten and lineage.** Does exporting a flat file keep a lineage summary (in PNG text chunks, say), or is it a deliberate severing? *Z's merges and flatten sever it (3 November 2026, `decisions-log.md`); Matte's parts and Shotgun's crops record theirs in the folder's sidecar (§2a). Z's Export as PNG records nothing yet.*
- **Garbage collection.** Who deletes unreferenced chunks, and when? *The Composter may want orphans to stay.*
- **Concurrent access.** The assumption: other apps see nothing until a commit, and the last manifest write wins.
- **The no-undo flag.** Tool behaviour only (`zyme-canvas`'s undo switch). A later manifest flag could make "made without undo" a property of the work.
- **Foreign formats.** Which can be read: PSD, KRA, XCF, OpenRaster? Affinity is likely out of reach.
- **Colour management.** No ICC profiles: everything is assumed sRGB. Print work may force this.
- **The pack step.** Zip layout and extension once single-file handling is needed.

## 5. Ideas

- **Undo history for free.** Old manifests kept as `manifests/<time>.json` would make every commit a restorable state, since chunks are never overwritten. *Git's reflog, for pixels.*
- **Shared chunk pool.** A shared `chunks/` directory that documents reference, so a scan used in ten collages is stored once.
- **Lineage visible in the file browser**, from the manifest alone, without decoding.

## 6. Research

- **Git's object model:** content-addressed objects plus a moving ref. The direct analogue.
- **OpenRaster (`.ora`):** a zip of a stack XML plus PNG layers. Prior art for the pack step and a likely read target.
- **W3C Compositing and Blending Level 1:** the blend formulas.
- **BLAKE3:** the hash, and `b3sum` for checking chunks by hand.

## 7. MVP

`zyme-format`: read and write the bundle, flatten it to an RGBA buffer, and open PNG and JPEG as one-layer documents, with round-trip tests. Write PNG and JPEG by flattening. No foreign layered formats, autosave, garbage collection or pack step. **Built 14 October 2026**; `zyme-files` was the first consumer (it lists bundles as files and thumbnails a `.zyme` by flattening it), Promise the first app to edit one. Everything since (masks, Adjust, transforms, adjustment layers, `preview.png`, `save_as`, the threaded flatten) is in §2a.

## 8. Connects to

- **brush-format:** the same bundle shape, JSON manifest and `derived_from` as `.zb`.
- **file-browser** (`apps/files.md`): lists `.zyme` bundles as single files, thumbnails them by flattening, and walks `derived_from` and `derived` for lineage.
- **canvas** (`core/canvas.md`): the editing engine on top; Z opens pieces whole.
- **composter:** the garbage collection question.
- **distro:** file associations for `.zyme` in the session.
