---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [library, brush-designer, file-browser, composter, brush-format]
updated: 2026-11-04
---

# File format

## 1. Purpose

`.zyme` is Zyme's own layered image format: a small mutable **manifest** saying how layers stack, plus immutable **chunks** of pixels named by the hash of their contents. It exists for two reasons. Layers need to move between Zyme apps intact, and every layer needs to carry where it came from (lineage), because the library is built on that ancestry. Flat formats (PNG, JPEG) stay the way to leave the ecosystem; `.zyme` is the way to stay inside it. This file lives in `core/` because every app that keeps layers reads and writes it.

## 2. Decided

*Carried from `CONTEXT.md` §4.4 (25 September 2026), plus the 14 October 2026 calls.*

- **Two tiers.** Flat (PNG, JPEG and other standard rasters), which any app consumes; layered (`.zyme`). Apps that don't take layers flatten on read.
- **The layered format is Zyme's own, `.zyme`.** *A distinct format makes the ecosystem legible.*
- **Read broadly, write narrowly.** Write only `.zyme` and flat rasters. Never write PSD. *Reading a foreign format is bounded work; writing one faithfully is a bottomless pit.*
- **Destructive versus non-destructive is the tool's call, not the format's.** *The format records state, not policy.*
- **Every layer can carry a lineage reference.** *A collage imported into a new composition brings its ancestry with it.*
- **The MVP is Phase 1 work, not Phase 2** *(14 October 2026)*. *Both Phase 1 apps need it, and lineage is the hardest thing to retrofit.*
- **The manifest is JSON.** *serde, TypeScript and Swift all read it natively; humans rarely edit manifests, programs always do.* Same as `.zb`.
- **A `.zyme` is a bare directory in the MVP**, zipped later by a "pack" step. *Inspectable with `ls`, diffable, no zip library; the same habit as `.zb`.*
- **Lineage is an optional free string, `derived_from`.** Its meaning is settled later (§4); the field exists from day one so nothing needs migrating. Same name as in `.zb`.
- **Chunks are named by their BLAKE3 hash.** *Fast on a Pi, a small pure-Rust crate, ports exist for Swift and TypeScript.*
- **Layers are positioned:** each has its own size and an `x`/`y` offset on the canvas. *A small cut-out stays small on disk, and moving a layer rewrites only the manifest, never a chunk. That suits collage.*
- **Blend modes are a small fixed set:** `normal`, `multiply`, `screen`, `darken`, `lighten`. A reader treats a mode it doesn't know as `normal`. *These are the modes that matter for paper and print.*

## 3. Leaning

- **Adjustment layers** *(parked, 24 October 2026; #117)*: a layer that holds settings instead of pixels (`"kind": "adjust"`), applied at flatten to the composite of everything below it, as Photoshop's adjustment layers: a whole-canvas blur or noise, colour, hue/saturation/value, brightness/contrast, curves. It would keep `blend`, `opacity` (the amount) and `visible`, and would carry the same `mask` entry pixel layers have (below, #132), unchanged. A reader would skip a layer kind it doesn't know, and every save would also write a flattened `preview.png`. *Talked through in rumination [70] as "finishing layers", then parked by the author: a layer applied only once the composition is committed is a constraint (iOS Zyme's), not Z's; Z wants ordinary adjustment layers, usable any time. Not decided until it's picked up again.*

- **Bundle layout:**

  ```
  harbour.zyme/
  ├── manifest.json
  └── chunks/
      ├── 9f2c…e1.png     one file per layer state, named <blake3 hex>.png
      └── 41ab…07.png
  ```

- **The manifest:**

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
  - `chunk` is the full 64-character lowercase hex hash; the file is `chunks/<chunk>.png`.
  - A layer's `width`/`height` repeat the chunk's size, so a reader can lay out a document without decoding any PNG. If they disagree with the chunk, the reader refuses the file.
  - `x`/`y` may be negative, and a layer may extend past the canvas. Anything outside is clipped on flatten, not deleted. *Dragging a piece off the edge and back shouldn't lose it.*
  - `opacity` is 0.0–1.0. `visible` defaults to `true` and `blend` to `normal` when absent.
  - Layer names needn't be unique.
  - `derived_from` sits on the document as well as on each layer, as in `.zb`. *A whole composition can come from somewhere too.*
  - Readers ignore fields they don't know. A reader refuses a `zyme` version above its own.
- **Layer masks** *(28 October 2026, #132, [85])*: a layer may carry a `mask`, a non-destructive cutout: a greyscale chunk that hides the layer's pixels without erasing them. It's an entry of the layer's own:

  ```json
  "mask": {
    "chunk": "5d1e…a0",
    "x": 0, "y": 0,
    "width": 900, "height": 1200,
    "default": 0,
    "enabled": true
  }
  ```

  - The chunk is an **8-bit greyscale PNG**, white showing the layer, black hiding it, in the same `chunks/` directory and named the same way (a mask and a layer that happened to encode the same bytes would share a file, harmlessly). Its `width`/`height` repeat its size and are checked like a layer's.
  - It has **bounds of its own**: its corner at `x`/`y` **relative to the layer's corner**, so moving a layer rewrites only the layer's `x`/`y` and the mask goes with it. Everywhere outside its bounds the mask is `default` (0–255; 255 when absent). A layer without pixels of its own (an adjustment layer, later) would use the same entry, its corner being the canvas's.
  - `enabled: false` keeps the mask but hides nothing (Photoshop's Shift + click). Absent, it's `true`.
  - **Flattening multiplies the layer's alpha by the mask** before blending, `round(alpha × mask / 255)` per pixel, the same sum Apply mask bakes in, so applying a mask doesn't change the picture.
  - A reader that doesn't know the field skips it, as it skips any unknown field, and shows the layer unmasked; the `zyme` version stays 1. Such a reader saving the file drops the mask.
  - *Choices (#132):* the mask isn't trimmed on save: it's written at the bounds it has (in Z, the layer's own, which every brush, resize and warp keeps it at), since PNG packs a flat run into almost nothing and a trim would make a new chunk for every touch of the edge. A mask with no pixels is written as one pixel of its default. The `zyme-format` crate has it as `Mask` (`Layer::mask`), with `Mask::covering` (the same mask at given bounds), `Layer::masked` (the pixels as they show) and `Layer::apply_mask`.
- **Hue, saturation and lightness** *(3 November 2026, #182, [122])*: a layer may carry `hue` (degrees, −180–180), `saturation` and `lightness` (each −100–100) in its entry, a **live property of the layer** as `opacity` is, not an adjustment layer (those stay parked, #117): editable any time, applied to that layer alone when it's drawn and flattened.

  ```json
  "hue": 120.0, "saturation": -25.0, "lightness": 10.0
  ```

  - Each is left out at 0, its default; all three at 0 change nothing, byte for byte. Out of range reads as clamped to it.
  - **The model is Photoshop's Hue/Saturation, as GIMP models it:** each pixel to HSL; the hue turned by `hue`; HSL saturation scaled by `1 + saturation / 100` (so −100 is HSL's grey, the mean of the brightest and darkest channel, as Photoshop's is) and clamped; back to RGB; then `lightness` mixes towards black (below 0, `c × (1 + L)`) or white (above, `c + (1 − c) × L`), so −100 is black and 100 white. Alpha stays; a fully clear pixel is left as it is. Rounded to bytes as the flatten rounds.
  - **Flattening applies it to the layer's pixels first**, before the mask, the opacity and the blend.
  - A reader that doesn't know the fields skips them and shows the layer unadjusted; the `zyme` version stays 1. Such a reader saving the file drops them.
  - *Choices (#182):* no Colorize. The `zyme-format` crate has it as part of `Adjust` (`LayerProps::adjust`, `Adjust::adjust` for one pixel; `Hsl` and `LayerProps::hsl` until [131]), with `Layer::adjusted` (the pixels through it), `Layer::shown` (through it and the mask), `Layer::apply_adjust` (baked in, as Apply mask is) and `Layer::keep_adjusted`, which keeps the adjusted pixels in memory beside the layer until its pixels or adjustment change, so an app's redraws read them rather than adjusting each time. The flatten adjusts a row at a time as it paints for a layer that doesn't keep them; both give the same bytes.
- **Brightness and contrast** *(4 November 2026, #214, [131])*: beside its HSL a layer may carry `brightness` and `contrast` (each −100–100), live properties of the layer as the HSL is.

  ```json
  "hue": 120.0, "brightness": -30.0, "contrast": 40.0
  ```

  - Each is left out at 0; a layer with both at 0 writes no new field, so a piece without them is byte for byte what it was. Out of range reads as clamped; a value that isn't a number reads as 0.
  - **Applied after the HSL**, on each channel, before the mask, the opacity and the blend, so a flatten (and Merge, Export, a drag out, Files' thumbnails, Look, Promise and Viz, which all flatten through `zyme-format`) shows it.
  - **The model is GIMP's Brightness-Contrast** (its default, not the legacy one): brightness mixes towards black (`c × (1 + b)`) or white (`c + (1 − c) × b`) with `b = brightness / 200`, so ±100 goes halfway, as GIMP's does; then contrast scales about the middle grey, `(c − ½) × tan((contrast / 100 + 1) × π / 4) + ½`, so −100 is flat mid-grey, 0 changes nothing and 100 is a threshold at the middle (exactly ½ stays ½). In sRGB values as stored, as the HSL is; alpha stays; a fully clear pixel is left as it is.
  - A reader before them skips the fields and shows the layer without them; the `zyme` version stays 1. Such a reader saving the file drops them.
  - *Choices (#214):* the crate keeps one `Adjust` for all five values (`#[serde(flatten)]`, so the keys sit in the layer's entry beside the others), one pass over the pixels and one kept image. `zyme-format` 0.6.0.
- **Transforms** *(3 November 2026, #183, [123])*: a layer may carry a `transform` entry, its pixels **scaled, turned and flipped about their centre** as they show, never baked in, so a picture on a reference board (Viz) keeps its full resolution however often it's scaled.

  ```json
  "transform": { "scale": 0.25, "rotation": 30.0, "flip_x": true }
  ```

  - `scale` (1 its own size), `scale_y` (its scale down, only when it isn't `scale`: stretched), `rotation` (degrees, clockwise on screen, the canvas's y running down), `flip_x` and `flip_y` (mirrored in the pixels' own axes). Each is left out at its default, and the entry itself at the identity, so a piece without transforms is byte for byte what it was. A scale that isn't a positive number reads as 1; scales are held to 0.0001–10000.
  - **The layer's `x`, `y` and chunk size are unchanged:** the pixels' corner sits where it always does, and the transform moves them about the middle of that rectangle (`x + width / 2`, `y + height / 2`): flipped first, then scaled, then turned. So moving a transformed layer is still only `x`/`y`, and its mask (relative to its corner) goes with its pixels.
  - **Flattening maps the layer's pixels as they show** (through its HSL, brightness and contrast, then its mask) onto the canvas through the transform, before its opacity and blend: each canvas pixel's centre is mapped back into the pixels and read bilinearly with premultiplied alpha, clear outside them, so a turned edge is soft rather than stepped; a quarter turn or a flip lands on whole pixels and moves them exactly. A layer shown at less than half its size is first averaged down by the whole factor (a box of that many pixels a side), so it isn't aliased. What falls outside the canvas is clipped, as an untransformed layer's is.
  - A reader that doesn't know the entry skips it and shows the layer untransformed; the `zyme` version stays 1. Such a reader saving the file drops it.
  - *Choices (#183):* the order is the layer's own adjustments first (HSL, then mask, which are in its pixels' coordinates), then the transform, then opacity and blend: the natural one for a picture that's moved as a whole. `scale_y` is the executor's addition to the spec's single `scale`, for the spec's "Shift frees the aspect". The `zyme-format` crate has it as `Transform` (`LayerProps::transform`; `to_canvas`/`to_layer` the affine maps, `corners`, `extent`), `Layer::extent` (the canvas pixels a layer covers) and `Manifest::transformed`. Z keeps layers as pixels, so a piece opened in it comes flattened, its transforms baked in, and its status line says so.
- **Chunks are 8-bit RGBA PNGs, sRGB, straight (not premultiplied) alpha.** *It's what scans, JPEGs and every image crate produce, and what other tools expect when someone opens a chunk directly. Revisit for 16-bit if levels show banding, as with brush masks.*
- **The hash is over the PNG file's bytes**, not the decoded pixels. *Anyone can check a chunk with `b3sum` and nothing else, as with Git. The cost is that the same pixels encoded twice give two chunks, which is harmless.*
- **Chunks are never overwritten.** Saving writes only chunks that don't exist yet, then writes `manifest.json.tmp` and renames it over `manifest.json`. *A crash mid-save leaves the old manifest pointing at chunks that all still exist. This is the commit and manifest-update speeds of §4.4; the live speed is the app's business.*
- **Unreferenced chunks stay on disk** until garbage collection is decided (§4).
- **Flattening:** start from a transparent canvas of the document's size; for each visible layer from the bottom, adjust its pixels by its hue, saturation and lightness, multiply its alpha by its enabled mask, map them through its transform, apply its blend mode, scale by its opacity, and composite source-over, all in sRGB space with straight alpha in and out. The separable blend formulas are the W3C Compositing and Blending ones. *Working in sRGB rather than linear light matches what Photoshop, Krita and GIMP do by default, so a flattened `.zyme` looks like the same stack in those tools.*
- **A flat image read as a `.zyme` is a one-layer document** the image's size, with `derived_from` set to its path. *That way importing a scan starts its lineage.*
- **A flat picture's lineage lives in its folder's sidecar** *(3 November 2026, [114], #175; `decisions-log.md`)*. A PNG can't carry `derived_from`, so the folder's hidden `.zyme-library.json` (where tags and pulled pictures' `fetched` already live) gains `derived`: file name → `{"from": "<source: a path relative to this folder, or absolute>", "how": "<short text: zyme-matte u2netp, zyme-shotgun crop 120,40 300px>"}`. `from` means what `derived_from` means and is walked the same way (Files' lineage: a path that resolves links and keeps walking, anything else is shown as text). Written by Matte's `--run` and Shotgun's export through `zyme_io::record_derived`, a read-modify-rename of the whole file that keeps every other field; read by `zyme_files::tags::FolderTags`, which also keeps fields it doesn't know. Like `fetched`, an entry goes when its file does, and a picture renamed or moved by Files (or anything else) leaves its entry behind. Older readers ignore it. *A part stays a plain PNG with alpha that any tool opens; the lineage travels with the folder.*
- **Code:** a `zyme-format` crate, no GPU, linked by every app that touches `.zyme`: the types, load, save, flatten to an RGBA buffer, and opening PNG/JPEG as one-layer documents.

## 4. Open questions

- **Lineage target.** Does `derived_from` point at a chunk hash, a composition, a path or a server image ID? How does it meet the recursion server's genealogy? Settled together with `.zb` lineage (`CONTEXT.md` §8, "Next"). *14 October 2026: for images pulled from the Pool's server cache, it's the server's URL or ID (`core/pool.md`).*
- **Flatten and lineage.** Does exporting a flat file keep a lineage summary (in PNG text chunks, say), or is it a deliberate severing? *3 November 2026: Z's merges and flatten sever it (`decisions-log.md`); Matte's parts and Shotgun's crops record theirs in the folder's sidecar (§2). Z's Export as PNG records nothing yet.*
- **Garbage collection.** Who deletes unreferenced chunks, and when? *The Composter may want orphans to stay.*
- **Concurrent access.** The assumption: other apps see nothing until a commit, and the last manifest write wins.
- **The no-undo flag.** Tool behaviour only for the MVP (`CONTEXT.md` §8, item 5). A later manifest flag could make "made without undo" a property of the work.
- **Foreign formats.** Which can be read: PSD, KRA, XCF, OpenRaster? Affinity is likely out of reach.
- **Colour management.** No ICC profiles in the MVP: everything is assumed sRGB. Print work may force this.
- **The pack step.** Zip layout and extension once single-file handling is needed (sharing, the contained world).

## 5. Ideas

- **Undo history for free.** Old manifests kept as `manifests/<time>.json` would make every commit a restorable state, since chunks are never overwritten. *Git's reflog, for pixels.*
- **Shared chunk pool.** A library-wide `chunks/` directory that documents reference, so a scan used in ten collages is stored once.
- **Lineage visible in the file browser**, from the manifest alone, without decoding.

## 6. Research

- **Git's object model:** content-addressed objects plus a moving ref. The direct analogue.
- **OpenRaster (`.ora`):** a zip of a stack XML plus PNG layers. Prior art for the pack step and a likely read target.
- **W3C Compositing and Blending Level 1:** the blend formulas.
- **BLAKE3:** the hash, and `b3sum` for checking chunks by hand.

## 7. MVP

`zyme-format`: read and write the bundle above, flatten it to an RGBA buffer, and open PNG and JPEG as one-layer documents, with round-trip tests. Write PNG and JPEG by flattening. No foreign layered formats, autosave, garbage collection or pack step. The first consumer is `zyme-files`, which thumbnails a `.zyme` by flattening it.

**Built 14 October 2026** (`crates/zyme-format/`). `load_manifest` reads layout and lineage without decoding pixels (what the library will mostly want); `load` also checks every chunk against its hash, so a damaged chunk is refused rather than shown wrong. A layer's pixels are private behind `pixels_mut` and `set_pixels`, which forget its chunk: saving re-encodes only changed layers, with no dirty flag for apps to forget. Saving into a different bundle re-encodes any layer whose chunk isn't there. `export` writes PNG or JPEG by extension; JPEG is flattened onto white. Chunk names are checked as 64 hex characters before they become paths. `zyme-files` is the first consumer: it lists bundles as files and thumbnails a `.zyme` by flattening it. Gaps: flattening is per-pixel `f32` on the CPU, fine for thumbnails, slow for a live canvas, which would do it on the GPU. *14 October 2026:* `flatten_area` flattens just a rectangle, which is how Promise, the first app to edit `.zyme`, keeps a live canvas on the CPU. *15 October 2026:* `save_as` writes a whole new bundle under a hidden name beside the target (`.name.zyme.<pid>.saving.zyme`) and swaps it in by renames, the old one moved aside and removed only once the new one is in place, so saving over a piece never loses it; Promise's Save As and first save use it, and an in-place save is still `save`. *23 October 2026:* flattening walks row slices, takes shortcuts where the answer is the source or the backdrop (the same bytes as the full sum), matches the blend mode once per layer and splits large areas into bands of rows on up to eight threads: four 1040×832 layers went from 74 ms to about 1 ms (opaque, `Normal`) and 4–7 ms (partial alpha, other modes) in release, so a live canvas still flattens on the CPU. *Also 23 October 2026:* `composite_area` composites a run of layers onto what a canvas already holds, with the same bands and threads, so an app can keep the layers under the one it's working on flat and composite only the rest: the same bytes as flattening the whole stack.

## 8. Connects to

- **brush-format:** the same bundle shape, JSON manifest and `derived_from` as `.zb`.
- **library:** lineage is the library's organising principle; it reads `derived_from` from every document and layer.
- **file-browser:** lists `.zyme` bundles as single files and thumbnails them by flattening.
- **composter:** the garbage collection question.
- **distro:** file associations for `.zyme` in the session.
