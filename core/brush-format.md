---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [brush-designer, file-format, design-system]
updated: 2026-11-23
---

# Brush format

## 1. Purpose

A Zyme brush is a **mask**: a greyscale image saying where, and how strongly, a mark takes effect. It's an image format of its own, much as Photoshop imports brushes as images. The **brush designer** makes these masks: a simple shader tool that builds brush shapes from noise or image inputs and manipulates the black-and-white result. **What a brush does when it's used is up to each app.** One app erases through it, another smudges or displaces, another stamps it; the format doesn't say. This file covers the format only. It lives in `core/` because every app that takes a brush reads it. *In a reductive workflow a brush isn't a mark-maker; it's a **lens** that decides how material gets revealed or destroyed, which makes the format the signature component.*

## 2. Decided

*13 October 2026.*

- **A brush is a mask, not an operator.** The format holds a shape, not a behaviour. *Behaviour belongs to the tool using it, and tools in this stack differ in opinion; a format that encoded erase or smudge would impose one opinion on all of them.* This supersedes the first brush-designer note ("a small operator: what it samples, how it displaces") and the first draft of this file (an operator chain run in dabs), both of which described how an app uses a brush.
- **Dynamics belong to the brush** *(the author's ruling, 23 November 2026, [398]; it replaces this file's "how brushes are used … nothing in the format describes them" and "no usage hints" of 13 October 2026, `decisions-log.md`)*. A brush may carry a **preset** of how its dabs are laid: spacing, flow, angle, angle jitter, follow stroke, size jitter, scatter and flow jitter, the numbers `zyme_canvas::Settings` (`ZBrushSettings` on screen) holds. **No size:** a preset never says how big a brush is. Choosing a brush sets the tool to its preset; a change made in an app is that brush's for the session only, and **no app writes to a brush** (`core/canvas.md`, `tips`). *The dynamics were designed with no memory of which brush they belong to, so a brush made to be laid loose and turned was a plain stroke everywhere until set by hand, every time.* What stays true: **a brush is still a mask**, an app may ignore the preset, and what a brush *does* (erase, reveal, blur, smudge), and pressure, is still each tool's.
- **A brush file holds the rendered mask plus an optional recipe.** Any app reads the mask as a plain image, with no shader engine. The recipe (the steps that made the mask) is for the brush designer, so a brush can be reopened and edited. *Mask-only files couldn't be edited again; recipe-only files would make every app run the designer's shaders just to load a brush.*
- **One mask per brush.** *Simplest for every app to read. Variants are separate brushes.*
- **The container is a bundle, like `.zyme`:** a manifest, the mask and the recipe, as a directory for now and zipped when `.zyme` is. *One set of habits and tooling covers both formats.*
- **The brush designer builds a mask as a linear stack of steps:** a source (noise, an image, a shape), then operations applied top to bottom. *It's quick to build and to understand. A node graph can come later, and the recipe format should leave room for it.*
- **Lineage is an optional free string, `derived_from`**, as in the `.zyme` MVP. *A brush can say what it came from now, and the meaning gets settled together with `.zyme` lineage.*
- **Masks are 16-bit greyscale** for now. *Revisit only if heavy warps or levels show banding.*
- **No importing foreign brushes** (`.abr`, `.gbr`, `.gih`). *Brushes are made in the brush designer. A scan or any image still comes in as an `image` source in a recipe.*
- **Brushes and desktop Zyme's cards are unrelated.** The card app is one tool with its own opinion, not a model for this one.

## 3. Leaning

- **Bundle layout,** with the extension `.zb` *(14 October 2026; it was `.zbrush`, which reads as Maxon's ZBrush, a well-known 3D sculpting tool)*:

  ```
  torn-edge.zb/
  ├── manifest.json
  ├── mask.png        16-bit greyscale. White = full effect, black = none.
  ├── dynamics.json   optional: the brush's dynamics preset ([398])
  ├── recipe.json     optional: the brush designer's step stack
  └── inputs/         optional: images the recipe uses, copied in
  ```

  *Copying input images in keeps a brush self-contained when it's moved or shared.*
- **The manifest** is JSON (matching `.zyme`): `"zyme_brush": 1`, `name`, `width`, `height`, and optionally `derived_from`. *Nothing about how to use the brush: that's the preset's file.*
- **The dynamics preset** *([398])* is `dynamics.json` beside the recipe, optional, read and written by `zyme-brush` with no GPU (`zyme_brush::Preset`, `load_preset`, `save_preset`, `remove_preset`):

  ```json
  { "dynamics": 1, "spacing": 0.1, "flow": 1.0, "angle": 0.0, "angle_jitter": 0.0,
    "follow": false, "size_jitter": 0.0, "scatter": 0.0, "flow_jitter": 0.0 }
  ```

  Spacing and scatter are shares of the brush's size, flow and the jitters 0–1, the angle in degrees; an app clamps them to its own ranges. A key missing reads as its default and a bundle without the file has no preset, both read as `Preset::default()`, the plain stroke (10% apart, full flow, every dynamic off). *A file of its own, not the manifest: the manifest stays what every app needs to load a mask, the preset can be added, changed or taken away without rewriting it, and it carries its own version, as the recipe does.* A version this build doesn't know is refused (`Error::DynamicsVersion`) while the brush still loads: an app reads it as having no preset. `zyme_brush::save` writes only the manifest and mask, so saving a mask leaves the preset where it was. The shipped set carries presets equal to the plain defaults, so nothing changed until a brush is given its own. The designer authors it (§3, the Dynamics tab, [399]) and is the one app that writes it.
- **Mask polarity:** white means full effect. *It's how Photoshop, GIMP and Krita read brush tips, so imported and exported masks don't need inverting.*
- **Any size, not necessarily square.** The designer defaults to 512 × 512.
- **The recipe is the designer's own.** Other apps ignore it, so its format can change with the designer (a node graph later) without touching any app. It carries its own version number.
- **Noise and image sources carry a vignette**, a fade to black towards the edges inside the mask's inscribed ellipse, on by default. *Noise and images fill the whole rectangle, so without it an exported brush stamps a hard square edge. A shape has its own falloff.*
- **Recipes render the same mask every time:** noise steps store their seed. *The recipe is a description of the mask, so it has to be repeatable. Rolling a fresh seed is a button in the designer, not randomness in the file.*
- **First steps for the stack:**

  | Kind | Step | What it does |
  |---|---|---|
  | Source | `noise` | Value or Perlin noise: scale, octaves (more than one makes it fBm), seed, vignette |
  | Source | `image` | An image from `inputs/` (any picture Z opens; a `.zyme` piece goes in flattened as a PNG), read as greyscale, keeping its aspect: `scale` (1 just covers the mask, cropped about its centre; 0.25–4), `offset_x`, `offset_y` (moves it by a share of its placed size, ±0.5), and a vignette. A recipe without the three renders as before ([187]) |
  | Source | `shape` | A centred ellipse (size, aspect, falloff): the plain round brush |
  | Operation | `levels` | Black point, white point, gamma |
  | Operation | `threshold` | Hard cut at a level, with optional softness |
  | Operation | `blur` | Gaussian blur, radius in px |
  | Operation | `invert` | Swaps black and white |
  | Operation | `warp` | Displaces the mask by a noise field |
  | Operation | `combine` | Merges another source in: multiply, screen, min, max |

- **Two homes for the code.** A small `zyme-brush` crate holds the format: types, load and save, and the mask as a greyscale buffer, with no GPU. Every app links it. The recipe renderer (the "simple shader tool": wgpu passes per step) lives in the brush designer. *Apps that only use brushes shouldn't carry a shader engine.*
- **Where brushes live:** shipped brushes in `/usr/share/zyme/brushes/`, your own in `~/.local/share/zyme/brushes/`, read in XDG priority order, like the shell reads apps. Yours hide a shipped one of the same file name, so a shipped brush opened in the designer and saved under its own name becomes your copy.
- **The designer's library** *([214], #361)*: BRUSHES lists every bundle `zyme_brush::list()` finds, a shipped one tagged `shipped` in muted mono at the row's right. A brush of yours (a bundle directly in `zyme_brush::user_dir()`) is deleted from its row: right-click ▸ **Move to trash** (greyed on a shipped row), or Delete once a row is clicked (the selected row is the open brush). No question: it goes to the freedesktop trash through `zyme_filing::ops::trash`, as Files and the desktop delete, so a slip is restored from Files' Trash. The list re-reads and the status rail says `moved <name> to the trash`; deleting your copy of a shipped brush's file name shows the shipped one again. A shipped brush is refused in Rust too ("… came with Zyme OS, so it can't be deleted"): `/usr/share` is the image's. A brush deleted while open stays in the designer as unsaved work, its name kept and its pictures held as the renderer read them, so saving it puts it back. Z needs nothing: its Brushes menu re-reads on opening, and a tip whose bundle went is Round ([185]). **The status rail** (0.8.0, `AppWindow`'s, [337]): the brush's name (Untitled before it has one), its step count and its size, or what the last thing done said in their place until the next edit; UNSAVED or SAVED with the dot on the right, unsaved while the recipe or the preset differs from the one last opened, saved or started (`Designer::changed`; the preset as its sliders read it), while the name differs from the one it was saved under, or once its bundle was deleted while open; a new untouched brush has neither. **Closing unsaved asks** ([399]): the window's close with UNSAVED showing opens `@zyme`'s close sheet (UNSAVED BRUSH: Cancel, Don't save, Save; Enter saves, Esc keeps the window), and a save that fails (no name yet) leaves it open with the reason on the rail. The status and size row under the mask is gone under Tight bevel. **At its minimum** (0.8.0, `core/app-feel.md` §3.15, [303]): the designer's window can't be made smaller than 782 × 244 (788 × 284 with the Slint bar and rail): the library column (200 px), the mask (160 × 160 at least) and the stack (380 px), the name field and the two rows of step buttons whole. BRUSHES scrolls when there are more brushes than the column holds (three rows at least), as the stack already did. Its test asks `zyme_app::testing::assert_fits_at_minimum` on a new brush and with every kind of step under forty brushes. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half. The Dynamics tab keeps the same minimum: its sheet has the mask's 160 px floor and its panel scrolls in the stack's 380 px.
- **The Dynamics tab** *([399], 0.10.0)*: the right column's head is a segmented choice, **Mask** (the mask in the middle, STACK on the right, as before) or **Dynamics**. On Dynamics the middle is the **test sheet**, a black rectangle filling it, and the right is DYNAMICS: Spacing (1–200%), Flow (1–100), Size jitter, Scatter (0–500%), Flow jitter, Angle (0–359°), Angle jitter and Follow stroke, the set and ranges of Z's options bar Spacing and `ZBrushSettings`, then TEST SHEET's **Size** (6–1000 px along the options bar's squared travel, 60 to start; [400]), the sheet's alone and never saved, since a preset has no size. A stroke on the sheet lays the open mask in white through `zyme_canvas::sheet`: the canvas's own trail, mask tip scaled once per stroke and preset clamping, so it is what Z and Promise lay; it clears at the release, so each try starts clean, and a slider moved is seen on the next stroke. The sheet is the window's own pixels (the scale factor), remade when its size changes at a press, and only the rows a move's dabs reach are worked, banded onto threads, with the picture repainted there: a 300 px tip at 1% spacing over a 1200 × 1300 sheet costs about 0.6 ms a move on the author's 24-thread desktop (release, `a_long_stroke_costs`), plus one copy of the picture handed to Slint each move. No pressure: nothing in the stack reads a tablet, and a preset carries none. The values are the brush's preset, `dynamics.json`, written into the staging bundle before the swap on every save (so a brush saved here always carries one, and an opened brush's survives), read back on open (a brush with none, or one this build can't read, shows the defaults). A slider moved sets only its own value, so a value off the sliders' grid (spacing 0.333) is kept as written until its slider moves and is never UNSAVED just for being shown rounded. `--render` keeps an existing bundle's preset.
- **A starter set ships** *([186], #317)*: eight bundles in `crates/zyme-brush-designer/brushes/`, installed by the designer's package to `/usr/share/zyme/brushes/` (no package of its own). Each is a manifest, a 16-bit mask, its recipe and a dynamics preset at the plain defaults ([398]), built only from `shape` and `noise` sources and the operations, so each reopens and changes in the designer: Soft round, Hard round, Flat ellipse (shapes), Fine grain, Coarse speckle (noise thresholded), Soft cloud (Perlin fBm levelled), Torn edge (a hard round warped twice, coarse then fine) and Streak (a long thin ellipse warped and multiplied by noise). All 512 × 512. *The masks are the renderer's, never drawn by hand:* `zyme-brush-designer --render <recipe.json> <out.zb>` renders a recipe with no window and writes the bundle, naming it after the file (`torn-edge.zb` → "Torn edge") unless the bundle already has a name. To change one, edit its `recipe.json` (or design it in the app and copy the recipe in) and run `--render brushes/x.zb/recipe.json brushes/x.zb`. A test re-renders every shipped recipe and checks the stored mask is what it gives (mean difference under 0.2%, for another GPU's rounding; skipped with no adapter); another loads each with `zyme_brush::load` and checks its manifest against its mask. The author may swap any of them for their own designs by replacing the bundle.

## 4. Open questions

- **Recipe versus mask drift.** If the designer's recipe format changes, old recipes may not re-render identically. Does the stored mask always win?
- **Lineage semantics** for `derived_from` (a name, a hash, an id?), settled with `.zyme` lineage (`CONTEXT.md` §8, "Next").

## 5. Ideas

- **A scan as the source.** A scanned torn paper edge or fabric, levelled and thresholded into a mask: the obvious first brush.
- **Breeding brushes.** The designer rerolls a brush's seeds into a few children, each with `derived_from` set. You keep the ones you like.
- **Texture-engine output as a source** step, so the texture engine feeds the brush designer.
- **A node graph** in place of the stack, once the stack's limits are felt.

## 6. Research

- Photoshop `.abr`, GIMP `.gbr` / `.gih` and Krita brush tips: brushes as greyscale images, white as the mark. Prior art for the mask (not read: no importing).
- Substance Designer, Blender's texture nodes and Material Maker: building greyscale masks from noise and images. Prior art for the recipe and for a later node graph.

## 7. MVP

The brush designer, with a canvas showing the mask: a stack of `noise`, `image` and `shape` sources and the operations above, rendered with wgpu, saved as a `.zb` bundle (manifest, 16-bit mask and recipe). `zyme-brush` reads and writes the manifest and mask. Nothing else consumes brushes yet. The first app to use them decides for itself what a stroke does.

**Built 13 October 2026** (`crates/zyme-brush/`, `crates/zyme-brush-designer/`). The recipe is a source plus a list of steps (`{"recipe": 1, "width", "height", "source", "steps"}`), so "a source comes first" can't be broken. The designer renders on its own wgpu device (one compute pass per step, `steps.wgsl`) and reads the mask back for the preview and the save. Saving builds the bundle beside the old one and swaps it in. Saving an opened brush under a new name sets `derived_from` to the old name. Gaps: masks are always 512 × 512 (no size control yet); opening a brush re-renders its recipe rather than showing the stored mask.

**Any picture as the source, 9 November 2026** (#318, [187]): the image card's picker is Files' (`zyme_app::pick_file`, offering what Z opens: PNG, JPEG, WebP, `.zyme`), so a pulled picture is chosen like any file; a picture dropped anywhere on the designer's window from Files, the desktop or Z (Slint's Qt backend, `core/drag-and-drop.md`) becomes the recipe's source, replacing a noise or shape source as the picker does, with the mask's frame boxed in ink while it hovers. A new picture comes in unscaled and centred, and on a stack with no steps a `threshold` (level 0.5, softness 0.05) is added, so the first thing seen is a cutout. Saving copies each picture into `inputs/` (a piece flattened to PNG), so the brush opens after the picture is gone, and sets `derived_from` to the first picture's file name when the brush has no other lineage. The recipe stays version 1: placement is three optional fields, defaulting to the old fill. *Not run by hand with a real drag under the author's desktop: the drop is wired as Z's is and the rest is tested headless.* **Drawn at random, 18 November 2026** (#499, [285]): `I` anywhere in the window except the name field, or the image card's **random picture**, draws a picture with `zyme_io::Draw` from the designer's input folder (skipping every app's output, as Shotgun's Import does) and lands it through the same `cards::set_file` as a chosen or dropped one: it becomes the source, a `threshold` is added only on an empty stack, and the rest of the stack is kept, so pressing it again runs a new picture through the same steps. The designer joins `io.json` as `brush-designer` with an input at `~/Zyme` and **no output** (a brush is saved into the brushes folder, so `Config::join`'s default output folder would never be written; the `.desktop` declares `X-Zyme-Input` only); an empty, missing or unset folder is said on the status rail in Shotgun's words and leaves the recipe as it was.

**First consumer, 28 October 2026** (#135, [88]): Z's mask shapes. A shape is a `.zb` brush mask, so the designer's brushes are shapes and any shape doubles as a brush. Z's shape library is a folder of bundles (`~/Zyme/shapes`, listed with `zyme_brush::bundles`, 0.2.0); Shape from layer alpha, from layer brightness and from selection write new bundles there with only the manifest and the mask (no recipe), the mask trimmed to what it selects, at the layer's own resolution (so not 512 × 512), `name` the layer's (or `selection`) and `derived_from` saying what it came from (`<layer>: alpha`, `<layer>: brightness 128 ± 32`, `the selection`). Nothing was added to the manifest. Z's seven primitives are drawn in code at 512 on the longer side and never written.

**Second consumer, 9 November 2026** (#316, [185]): Z's brush tips. Blur, Noise, Erase and the mask Brush take a tip from the options bar's Brushes menu: Round (the canvas's own falloff), then every bundle `zyme_brush::list()` finds (your own in `~/.local/share/zyme/brushes`, where the designer saves, hiding a shipped one of the same file name in `/usr/share/zyme/brushes`), read on a thread each time the menu opens, so a brush saved in the designer is there without restarting Z; the menu's last entry opens the designer. Z decides what a stroke does with the mask, as §2 says: the mask is scaled once per stroke to the brush's size (longer side) and read as the dab's alpha, white full effect, its 16 bits kept; Softness doesn't apply; spacing (1–200% of the size), flow and the dynamics (the mask turned by an angle, its jitter or the stroke's direction, sized and scattered per dab; [286], `core/canvas.md`) are plain sliders, set since [398] from the brush's own preset when it's chosen and tweaked for the session only. Which tip each tool has (by bundle file name) is kept in Z's `z.json`, never in the bundle; a tip whose bundle has gone is Round again. The starter set ([186], §3) is installed to `/usr/share/zyme/brushes`, so a fresh ISO's menu lists it.

**Third consumer, 10 November 2026** (#339, [205]): Promise's brush tips. Blur, Noise and Erase take a tip from the same Brushes menu as Z's, with the same reading, scaling, spacing, flow, dynamics and fallback: Z's list and keeping moved into `zyme-canvas` (`tips`) and its menu into `zyme-app` (`ZBrushesMenu`), so the two apps read the bundles one way. Promise keeps each tool's tip in its own `promise.json`, so a tip chosen in Z isn't Promise's; the dynamics come from the brush's preset in both since [398]. Smudge stays round in both.

## 8. Connects to

- **brush-designer:** the app that makes brushes; owns the recipe and its renderer.
- **Z:** its mask shapes are brush masks ([88]), and its revealing brushes' tips ([185]).
- **Promise:** Blur's, Noise's and Erase's tips ([205]), through the same `zyme_canvas::tips`.
- **file-format:** the same bundle shape, JSON manifests and free-string lineage as `.zyme`.
- **design-system:** how a brush is previewed in the apps (its mask, in the desktop language).
- **texture-engine:** a likely source for masks.
- `CONTEXT.md` §8 as it stood on 13 October 2026, where the question was first raised.
