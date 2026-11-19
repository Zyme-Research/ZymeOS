---
type: app
status: building
priority: P3
constraint: other
platforms: linux
connects: [io, thumbnails, files, look, docs]
updated: 2026-11-18
---

# Orb

*A voronoi-orb viewer for big picture folders, `zyme-orb` ([306], #525; spawned from #512, [295]; the per-pixel outline and the wider lens [310], #537): a Rust and WGSL port of the three.js viewer in the author's `stewratt/cynthia_voronoi_site` (`three/src/`, about 930 lines of JavaScript). An experiment by the author's ruling of 18 November 2026; rejection is an expected outcome.*

## 1. Purpose

**A way to wander a folder of hundreds or thousands of pictures that isn't a grid.** The folder's pictures fill rounded, embossed voronoi cells on a wall with no edge, seen through a lens as if from inside a sphere. Drag in any direction and it keeps coming, the pictures repeating. A click opens one in Look; Copy takes one to Z, Promise, Viz, Files or the desktop.

The trial asks whether this is a good way to look through a big folder, and which look (lens, emboss, cell size) is the right one: the controls are live and presets are a keystroke apart so a few opinions can be compared in seconds.

## 2. Decided

*18 November 2026 ([306], #525), the issue's spec; the same day, after the author tried it, the outline each pixel measures and the wider lens ([310], #537).*

- **An exception, flagged.** Orb's window is its own winit window drawn with wgpu, not Slint on Qt through `zyme_app::init` (`CONTEXT.md` §4.5, **[decided]**). **Accepted by the author for this experiment only**, as Gallery's is (`apps/gallery.md` §2.2); the rule is unchanged and nothing may cite this as precedent. So Orb has none of what `zyme-app` gives: no theme, no transparency, no drag and drop (it wants none, below), and its text is a bitmap face it carries. If Orb stays, coming under the rule would mean Slint showing frames drawn off-screen (the pattern the brush designer uses), which is not built.
- **A port, not a wrap.** Nothing of the JavaScript ships. Read at `stewratt/cynthia_voronoi_site` `main`, 18 November 2026; ported: the tile (`voronoi.js` → `src/tile.rs`), the hash and the picker (`scene.js` → `tile.rs`, `src/lens.rs`), the two shaders (`world.js` → `src/cells.wgsl`; its mesh of triangles is not, below), the pointer's rules (`main.js` → `src/orb.rs`). Not ported: the hover label, the modal (a click opens Look instead), the debug overlay.
- **The tile:** a seeded 800 × 450 tile of 28 cells (the source's seed 4752, jitter 0.55, gap 4, corner roundness 0.85), repeated on an endless grid. **The voronoi generator is Orb's own**, no crate: each cell is a box round its seed clipped by the bisector with every other seed on a 3 × 3 wrap of the tile, about 250 clips a cell. *The source uses d3-delaunay; for 28 seeds a triangulation crate isn't worth a line in `Cargo.lock`.* The gap is cut in the same pass (each bisector moved half the gap toward the seed), which is exactly the inset cell and can't turn a thin cell inside out, as the source's edge-by-edge inset can. The seeded generator (mulberry32) and the seeds' grid are the source's, so a seed gives the source's pattern.
- **Which picture where:** the source's FNV-style hash of (tile x, tile y, cell) modulo the picture count, to the bit. The same place always shows the same picture, and the folder repeats without a pattern the eye catches.
- **The lens:** the source puts a vertex at depth `D + bow · D · (r² / maxR²) · 0.5` before a 45° camera `D` away. Dividing by depth, `D` cancels: a point `c` pixels from the window's centre lands at `c / k`, `k = 1 + bow · 0.5 · r² / maxR²`. Orb keeps no camera, and **runs the lens backwards for every pixel** ([310]): with `beta = bow · 0.5 / maxR²` and the pixel `s` from the centre, `k = 2 / (1 + √(1 − 4 · beta · s²))` and the pixel shows the plane at `s · k`. *The source bends a mesh's vertices and the GPU draws straight between them, which smears a cell that reaches past the eye and lets a strong lens fold the plane over itself. Asked pixel by pixel, a cell past the eye is never asked for, and the plane is shown once.* So a cell's straight edges are now drawn as the gentle curves the lens makes of them, and the picture inside is bent the same way. `bow` is −0.87, the source's; the control goes from **−2**, where the window shows only the middle 0.62 of what a flat lens would (the plane a flat window's corners show has reached the eye), to **1**, where the whole endless plane is a disc 0.7 of the window's diagonal across, a ball seen from outside with black beyond it (it was −0.95 to 0.4). Past 0.5 that disc is smaller than the window; its last few pixels fade out, where the plane turns edge-on.
- **No mesh: each pixel measures its own cell** ([310]). The source draws each cell as a fan of triangles from its middle and lights the rim from the slope of a number carried along each triangle; that slope is one value a triangle, so the fan showed through the emboss as facets, worst on the rounded corners. Orb draws one rectangle a cell (the box its outline covers once through the lens) and its fragment shader works out, for the plane point the pixel shows, **how far inside the cell's outline it is and which way is in** (`src/outline.rs`, in Rust for the picker and the tests, and again in `cells.wgsl`). The outline is the cell's **straight edges and the arcs that round its corners**, handed over per cell: a row of a small float texture (`src/mesh.rs`'s table; 64 × 128 texels; a texture because the device is held to wgpu's downlevel limits, where a uniform is 16 KB), read a texel at a time. Inside the cell the plane divides among them: each edge has the strip square to it, each arc the wedge its centre opens toward its corner, and where a strip meets a wedge the two agree in distance and direction.
- **The corners are circles' arcs.** The source rounds a corner with a quadratic curve that leaves its two edges `round` of the way to half the shorter one; Orb's arc leaves them at the same two points. *The distance to an arc is a subtraction; the distance to that curve is a cubic to solve. The shapes differ by a few percent of the corner.*
- **The edge is antialiased from that distance** (half a pixel either side, the lens's stretch allowed for), so nothing is multisampled. A cell adds its share of each pixel to the black behind (cells never overlap, so two edges in one pixel sum and leave no seam).
- **The emboss** is the source's: within `width` of the rim the colour is sunk 0.35 and lit by which way the slope there faces the light, strength 0.45. The hovered cell is dimmed 40%. **Lit from the top left**, as the issue has it. *The source's light vector is written for y down, but WebGL's derivative runs y up, so as it runs it lights the top and right edges; Orb takes the stated intent.* Two things differ from the source besides the facets going. **The rim is as wide all the way round a cell:** `width` is a share of the cell's depth (twice its area over its perimeter), where the fan made it a share of the way to the middle, wider on a cell's far sides. And **the slope is eased across the lines where the nearest edge changes** (by a quarter of the rim's depth, with the rim's inner edge eased to match): a true distance has a ridge wherever two edges are as near as each other, which a wide rim on a tight corner would show as a hard line, the same complaint as the facets. At the rim itself the slope is the outline's own.
- **Roundness and gap are live with nothing rebuilt on the GPU:** there is no geometry there, only the table's rows, rewritten (a few kilobytes) when the tile changes. The tile itself is still worked out again on the CPU, as it was.
- **Pictures as they are.** The source's shader writes decoded (linear) colour to an sRGB canvas without encoding it, which darkens every picture; Orb passes the thumbnails' bytes through, and adds the emboss to the encoded colour. A picture viewer shows the picture.
- **Picking** asks of the pointer what the shader asks of a pixel: the lens backwards (`lens.rs`'s `unproject`, the shader's twin), then which cell in view holds that plane point (`outline.rs`). So what's picked is exactly what's drawn, at any lens.
- **Drawn instanced, on demand.** The source makes a mesh and a material per cell per tile and draws each alone. Orb draws **every cell in view in one instanced draw**, a rectangle each. A frame is drawn only when something changed (a drag, a hover, a picture arriving, a control); idle, the loop sleeps.
- **The pictures are `zyme-thumbs`' 256 px thumbnails** (`Size::Large`, the freedesktop cache Files, Look and the desktop share, so a folder Files has shown is already made), cropped about the middle to a square and kept in **one texture array of 256 layers** (64 MB), 256 × 256, no mipmaps (cells are drawn larger than their thumbnails). *256 px because a cell is 250–400 px across on a 1080p window and it's the size already cached; 512 would be four times the memory for a viewer whose click opens the real picture in Look.*
- **Loaded off the render thread:** up to four workers make thumbnails; each frame the window tells them which pictures in view it still lacks, nearest the middle first, and anything no longer wanted and not started is dropped, so a fast drag doesn't queue a thousand decodes. A cell whose picture hasn't arrived is a plain dark cell, embossed like the rest. At most 12 layers are sent to the GPU a frame.
- **A bounded cache:** when the 256 layers are full, a new picture replaces the one out of view longest, never one in view. With more than 256 different pictures in view at once (64 cells on a very wide window) the rest stay plain; not met at 28 cells.
- **Small folders:** the tile is asked for `min(cells, pictures)` cells, never under **6** (the floor), so 12 pictures give 12 big cells. Under 6 pictures, they repeat within a tile. An empty or unlinked folder still opens, on plain cells, and says so.
- **The folder** is its `io.json` input, entry `orb`, `~/Zyme` by default, written on first run with an input and **no output** (as Gallery's: `Config::join` alone would make a `~/Orb` it never writes), or a folder on the command line (`zyme-orb FOLDER`, which leaves `io.json` alone). PNG, JPEG, WebP and `.zyme` pieces directly in it, by name. **Read once, on start**: it doesn't follow a rewire or new files while open.
- **Files opens it:** Files' folder menu has **Open in Orb** for the folder shown, only where Orb's `.desktop` file is installed (`apps/files.md`).
- **A click** (a press that travels 6 px or less) opens the picture in Look through `zyme_filing::look::start`, with the folder's pictures in order, so Look's arrows step through the folder.
- **Copy, not drag** (the author, 18 November 2026): dragging is how the view moves, so a picture is never dragged out. **Right-click** a cell for a menu holding **Copy**; **Ctrl+C** copies the cell under the pointer. It goes on the shared file clipboard (`zyme_filing::clipboard`, [250]) as a copy of the file's path, so it pastes wherever a copied file does: Z and Promise as a layer, Viz, Files, the desktop.
- **Live controls,** in a panel **Tab** toggles: lens (−2 to 1), emboss strength and width, cell count, corner roundness, gap, seed. A preset or a look saved before the lens went further loads as it was: every old value is inside the new range. Up/Down choose, Left/Right change (Shift ×10), or press and drag a bar; R is the source's look again. **Presets are named by typing:** S, a name (letters, digits and what the bitmap face has, 20 at most, kept lower-case), Enter; they list under the controls, and a click or Enter recalls one, Delete removes it. They're in its settings file, `<config>/zyme/orb.json` (`zyme_io::settings`): `presets` by name, and `look`, the one last shown, which the next start opens with.
- **The window:** 1280 × 720, titled "Orb", app_id `zyme-orb`, so the shell matches it to `zyme-orb.desktop`; glyph `Or`. Not multisampled (the shader antialiases the cells' edges). `WGPU_BACKEND=gl` or `vulkan` picks the backend.
- **`--bench`** (§6) and **`--screenshot OUT.png [FOLDER]`** (one 1920 × 1080 frame drawn with no window, `--panel` with the controls open; for looking at a look without a display). **`--set NAME=VALUE`**, as often as wanted, starts any of the three with a control set so (`--set lens=-2 --set round=1`).
- **Start menu and docs:** `zyme-orb.desktop` (`X-Zyme-Input=true`, so Nodes draws one port); `docs/orb/index.md`.
- **Not in `zyme-desktop`:** installed by hand for the trial (`apt install zyme-orb` from Zyme's repo). Its package names what Gallery's does (Wayland, xkbcommon, EGL, Vulkan, Mesa's drivers) and adds no crate to `Cargo.lock`: `winit`, `wgpu`, `bytemuck`, `pollster` and `image` at Gallery's versions.
- **Tested without a GPU or a display:** the tile (cells convex, their areas adding up to the tile, no cell nearer another's seed), the generator and the hash against values worked separately from the source's arithmetic, the lens arithmetic against the source's camera and the lens run backwards landing where it came from; the outline's distance against known points of a box (edge, corner, centre; sharp and round), against the outline's own points everywhere in real cells, and turning without a step round a rim; the picker at the source's lens and at both ends of the control's range (for pixels all over the window: the cell it gives holds the plane point shown there, no other cell does, and the pixel is inside the rectangle the cell is drawn in), and the window covered however far it's dragged; every tile the panel can ask for fitting the table; the cell count following a small folder, the layer cache, the panel's layout, and the pointer's and keys' rules. **Untested:** `src/window.rs`, `src/render.rs`, `src/gpu.rs` and `src/shot.rs`, which need a device, and `cells.wgsl` itself (its arithmetic is `lens.rs`'s and `outline.rs`'s by reading, not by test).

## 3. Leaning

- If it stays, it comes under the portability rule (frames drawn off-screen and shown by Slint) before it joins `zyme-desktop`, and takes the theme's ground and ink for its panel.
- The look that wins the trial becomes the default; the panel may then shrink to presets alone.

## 4. Open questions

- **Is it good?** Does wandering the orb find pictures a grid doesn't, on a folder of a few hundred and of a few thousand?
- **Which look?** The source's (lens −0.87, emboss 0.45) or something calmer; decided with presets on real folders.
- **Does it hold 60 fps on the reference machine?** Owed (§6). The CPU's work per frame is small (under 50 cells, one draw) and nothing is multisampled any more, but every pixel of a cell's rectangle now walks its cell's edges (about seven, two texel reads each), and a rectangle covers more than its cell; at the laptop's 2256 × 1504 on an integrated GPU that is the unknown.
- **Following the folder:** a rewire in Nodes or a new file while it's open isn't seen until it's opened again. Gallery follows both; worth it here only if the trial misses it.
- **Thumbnail size:** 256 px is soft on a 4K window, where a cell is 500–800 px. 512 px (`Size::XLarge`) is four times the memory, or the same with a quarter of the layers.

## 5. Ideas

- The file's name under the hovered cell (the source's hover label).
- Tags or a rating from the cell's menu, if Orb becomes how a folder is sorted through.
- The wheel as zoom (cells bigger and smaller) rather than a second way to pan.

## 6. Research

### Measurements

*`zyme-orb --bench FOLDER`: a scripted drag for 1,200 frames (14 px a frame to the left, swaying up and down, so new cells and pictures keep arriving), vertical sync off, in a fixed 1920 × 1080 window, the source's look whatever was last shown (but for `--set`). Each frame's time is the whole frame: working out the cells in view, sending arrived layers, the draw, presenting, and waiting for the GPU to finish. The first frame (pipelines compiling) isn't counted.*

| Machine | What was run | Folder | p50 | p95 | max |
|---|---|---|---|---|---|
| The build host: the author's Arch desktop (NVIDIA RTX 3090 Ti, Vulkan, Hyprland). Not a target machine. | 0.1.0 (the fan mesh, 4× MSAA), [306]'s runs | 1,000 pictures, thumbnails not yet made | 1.84 ms | 2.14 ms | 6.38 ms |
| The same | 0.1.0, [306]'s runs | 1,000 pictures, thumbnails cached (two runs) | 1.90 ms, 1.92 ms | 3.36 ms, 2.52 ms | 8.84 ms, 6.79 ms |
| The same | 0.1.0 again, [310]'s runs | 1,000 pictures, thumbnails cached (three runs) | 0.59 ms, 0.64 ms, 0.55 ms | 1.84 ms, 1.88 ms, 1.86 ms | 4.13 ms, 2.55 ms, 3.99 ms |
| The same | 0.2.0 (a rectangle a cell, each pixel its own outline, no MSAA), run turn about with the row above | the same folder (three runs) | 0.69 ms, 0.64 ms, 0.68 ms | 1.77 ms, 1.76 ms, 1.79 ms | 3.95 ms, 4.96 ms, 3.97 ms |
| The same | 0.2.0, `--set lens=-2` | the same folder | 0.66 ms | 1.74 ms | 3.98 ms |
| The same | 0.2.0, `--set lens=1` (up to 123 cells a frame) | the same folder | 0.76 ms | 1.87 ms | 4.07 ms |
| The reference machine, the Surface Laptop 3 (`core/performance.md`) | | 1,000 pictures | owed | owed | owed |
| The VM with GL on (`vm/zvm`, virtio-gpu) | | 1,000 pictures | owed | owed | owed |

**18 November 2026, the build host,** while it was busy with other builds; pictures from Gallery's `examples/gen_pictures.rs` (mixed JPEG, PNG and WebP, 48 MB for 1,000). [306]'s runs drew up to 46 cells a frame in at most 28 draws, put about 380 pictures in layers as they scrolled in and ended with all 256 layers held, so the cache was turning pictures out throughout. The run that also made every thumbnail was no slower: decoding is off the render thread. With `WGPU_BACKEND=gl` it found no adapter there (NVIDIA's EGL wouldn't take the Wayland surface, as Gallery found), so only Vulkan was measured.

**[310]'s runs,** later the same day on a folder made the same way, 0.1.0 (built from the branch point) and 0.2.0 run one after the other three times over, so the machine's other work fell on both alike. The 0.1.0 rows of the two sessions differ by a factor of three, which is the machine and not Orb: only rows from one session compare. 0.2.0 lists a cell only where the lens can show it, so it drew up to 35 cells a frame at the source's lens where 0.1.0 drew 46, in one draw, and put 343 pictures in layers.

**What these say:** on a desktop GPU the frame is well under a tenth of the 16.7 ms budget, nothing stalls when pictures arrive, and the per-pixel outline costs nothing that can be seen there: the two versions are within a tenth of a millisecond of each other and within the spread between runs, at either end of the lens too. They say nothing yet about the machines Zyme is for, and the per-pixel work is exactly what an integrated GPU would feel (§4).

**How to take the owed rows:** in the booted ISO with Orb installed, put 1,000 pictures in a folder, run `zyme-orb --bench FOLDER` twice and write the second run's line here with the machine named; in the VM add `WGPU_BACKEND=gl` if Vulkan isn't offered.

**Sizes:** the release binary is 11.8 MB stripped (as `cargo deb` strips it), shaders embedded; nothing else is installed but the `.desktop` file and the docs page.

**What was seen on the build host** (not a person using it): for [306], `--screenshot` frames of folders of 300, 5 and no pictures were looked at: the embossed, round-cornered cells under the lens, lit from the top left, the panel with its seven controls, fewer and bigger cells for 5 pictures, plain cells for none. For [310], frames of the 1,000 pictures before and after, and enlarged: at the source's look the cells sit where they did with the rims' facets gone (0.1.0's frame shows every corner as a fan of flat shades); at the roundest and widest (`round=1 width=0.6 emboss=1`) the rims are smooth, with no line where a tight corner's two slopes meet; at lens −2 the middle cells fill the window and the outer ones stretch away cleanly to its edges; at lens 1 the plane is a ball of about 115 cells with a clean rim and black beyond; with no gap and sharp corners the cells meet with no seam between them. The window opened and the bench ran in it. **Not driven by hand:** dragging, hover, the click into Look, Copy and a paste into Z, the panel's keys and presets in the real window (their rules are tested in `src/orb.rs`), and Files' Open in Orb starting it.

## 7. MVP

§2 as built (`crates/zyme-orb/` 0.2.0, Files 0.30.0). Done when, with Orb installed by hand in a live ISO: `zyme-orb` on a folder of a few hundred pictures shows the embossed voronoi cells under the lens; it drags without end in every direction with the pictures repeating; a click opens the picture in Look; a right-clicked picture, copied, pastes into Z as a layer; the panel changes the look live and a saved preset is recalled; Files' Open in Orb opens the current folder in it; and the reference machine's bench row is filled in.

## 8. Connects to

- `CONTEXT.md` §4.5: the portability rule it's an exception to.
- **io:** its input folder (`io.json`, entry `orb`) and its settings file (`orb.json`), through `zyme-io`.
- **thumbnails:** `zyme-thumbs` makes and caches every picture it shows.
- **files:** Open in Orb; `zyme_filing`'s shared clipboard for Copy and its hand-off to Look for a click.
- **look:** a click opens the picture there.
- **docs:** ships `orb/index.md`.
- `apps/gallery.md`: the other wgpu window, whose crate was the model.
- `core/performance.md`: the reference machine and the 16 ms frame.
