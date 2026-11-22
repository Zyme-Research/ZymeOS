---
type: app
status: building
priority: P3
constraint: other
platforms: linux
connects: [io, docs, distro, settings]
updated: 2026-11-18
---

# Gallery

*The author's walkable 3D gallery, `stewratt/zymeGallery` (private): a first-person room where a folder's pictures are canvases you pile, carry, hang and resize. In Zyme it is `zyme-gallery`, the Rust port ([283], #491), in a window of its own. It came in twice, to be compared: the web code wrapped unchanged ([282], #482) and the port; the author's ruling of 18 November 2026 ([291], #508) kept the port and removed the wrap (§6 "The web wrap"). Its detail is one Quality choice set in Settings ([309], #529). Still an experiment.*

## 1. Purpose

**A room you walk around in to look at pictures.** The pictures in a folder arrive as canvases piled on the floor; you pick them up, hang them on the walls, resize them there, and the room remembers. It shipped as a test of two questions:

1. **Can a web-built app sit in the ecosystem without being rewritten, or is the rewrite worth it?** **Answered** (§2): the rewrite. The Rust port works well and is the one Gallery; the web wrap and its web engine are gone.
2. **Is a 3D room the right way to view and rate pictures**, for Impress ([277]–[280]) and beyond? Still open (§4).

**What would send it to extras:** running badly on middling hardware. Concretely, if `--bench`'s frame times on the reference machine (the Surface Laptop 3, `core/performance.md`) don't hold 60 fps (16.7 ms) with 20 pictures, or 30 fps (33 ms) with 200, it leaves `zyme-desktop` for the extras shelf.

## 2. Decided

- **[decided] The Rust port is the Gallery; Gallery (web) and WebKitGTK are removed.** *The author's ruling of 18 November 2026 ([291], #508; `decisions-log.md`): the port works well and goes ahead as the main one, and the web one can go.* `crates/zyme-gallery-web` is deleted whole, `zyme-desktop` (0.16.0) no longer depends on it or on WebKitGTK, and Node and npm leave the build container, which nothing else used. Nothing of a machine's own is deleted: a `gallery-web` entry already in someone's `io.json`, and their `gallery-web.json`, are left where they are, no longer written or read.
- **An exception to the portability rule, flagged.** Gallery's window is the port's own winit window drawn with wgpu, not Slint on Qt through `zyme_app::init` (`CONTEXT.md` §4.5, **[decided]**). **Accepted for this experiment only**; the rule is unchanged, and nothing else may cite this as precedent. The exception Gallery (web) had (a web view, and a web engine in a browserless image) ended with it. Bringing Gallery under the rule would mean Slint showing frames the renderer draws into a texture: the port's `PORT.md` ("Showing frames when the host cannot share a GPU surface", in `stewratt/zymeGallery`, not copied here) measures what reading frames back for Slint would cost (`--bench --readback`); that path is not built.
- **Still an experiment in name.** *The ruling settled which version, not whether the room earns its place: §1's second question and its extras test are unanswered, and the exception above is granted to an experiment.* The package's description, the Docs page and `components.md` keep the word.
- **Three crates, copied** (unchanged but for the edits listed in the next three items) from `stewratt/zymeGallery` **`master` at `e1e2ae70b738448fdd054de671b8109b0ae41e58`** ("Rust port of zymeGallery, shaped for Zyme OS", #62): `gallery-core` → `crates/zyme-gallery-core` (the room, Rapier physics, saved state, a view-only mode for a game; no window, GPU or disk), `gallery-render` → `crates/zyme-gallery-render` (wgpu 30, drawing into a texture view it is handed, Vulkan or OpenGL), `gallery` → `crates/zyme-gallery` (the winit window, `--bench`, `--screenshot`, `--view-only`, `examples/gen_pictures.rs`). Copied, not a git dependency, which `cargo deny` refuses. The textures it embeds (`public/textures/`, 2.0 MB of AmbientCG JPEGs) are in `crates/zyme-gallery/textures/`; the port doesn't load `floorplan.webp` (its level is compiled in `level.rs`), so that isn't. To take a newer version, copy the three `src/` trees again, redo the edits below (the binary's and, for Quality, the renderer's), and record the commit here.
- **What the workspace needed, and nothing else:** the crates' names (each port crate depends on the others as `gallery-core = { package = "zyme-gallery-core", … }`, so every `use gallery_core::…` stands as written); the shared versions (the workspace's `wgpu` 30, `image` 0.25, `serde`, `serde_json`, and `pollster` 1 where the port had 0.4: the same `block_on`); the port's two lints (`unsafe_code = "forbid"`, `clippy::unwrap_used = "deny"`) as each crate's own `[lints]`, since the workspace has none to share; and a `rustfmt.toml` in each crate holding rustfmt's defaults, so `cargo fmt` keeps the port's 100-column formatting rather than rewrapping it to the workspace's 120. `glam` 0.33, `rapier3d` 0.36, `winit` 0.30, `bytemuck` and `log` are new to the workspace, all MIT or Apache-2.0, and pass `cargo deny` as it stands. The port's 116 tests run in `cargo test --workspace` (three more cover `src/zyme.rs`); none needs a GPU.
- **The binary's edits:** `src/zyme.rs` (new), and in `main.rs`, `window.rs`, `args.rs` and `assets.rs` the lines that reach it: the window takes a picture source rather than a folder, is titled "Gallery" and has the app_id `zyme-gallery`, the default cache and room move to the user's folders, and the textures' path. With a FOLDER on the command line it is the port as it was (its room `data/state.json` under the working directory).
- **Quality's edits to the copied crates ([309]),** to redo on a newer copy. `gallery-core`: none. **`gallery-render`, one, in `src/lib.rs`:** `RenderOptions` gains `anisotropy: u16` (its default the `ANISOTROPY` constant, 4), `sampler()` takes it (held to 1..=16) in place of the constant, and its two calls pass `options.anisotropy`. Nothing else: MSAA was already `RenderOptions::samples`, and the full-size copy and the render scale are the host's. **The binary:** `src/quality.rs` and `src/upscale.rs` (new); `folder.rs`: a `FULL_EDGE` constant (1024), `full_edge` in `Shared`, `FolderSource::new` takes it as a third argument and `bytes` uses it as the full tier's edge (the cache key already held the edge), and a test; `zyme.rs`: `ZymeSource::user` and `with` take the full edge and pass it on; `args.rs`: `--quality`, and `msaa` an `Option` (given or not); `main.rs`: the source as a closure over the full edge, and the `Chooser`; `window.rs`: `Room`, `Stage`, `follow_quality`, the frame drawn through `upscale::render`, the level in the F3 text; `bench.rs` and `shot.rs`: the level's bundle, `upscale::render`, and the level in the bench's first line; `Cargo.toml`: `zyme-settings`.
- **The folder** is its `io.json` input, entry `gallery`, `~/Zyme` by default, **set in Settings ▸ Gallery** ([347], #600: the Pictures folder field, a typed path written through `zyme-io`'s `Config` as a rewire in Nodes would write it) or by rewiring in Nodes; on its first run it writes its entry with an input and **no output**: `Config::join` would give every app an output folder (`~/Gallery`) it never writes. `ZymeSource` (`src/zyme.rs`) is the picture source built on `zyme_io`: it reads the folder from `io.json` and hands it to the port's own folder source (listing PNG, JPEG and WebP directly in it, watching it every 100 ms, announcing a new file once it has held still 400 ms). It **follows a rewire while open**: `io.json` is looked at every 500 ms (one `stat`), and when the input moves the old folder's pictures are reported removed and the new one's added, so the room re-piles. An unlinked input is an empty room. The `.desktop` file declares `X-Zyme-Input=true` and no output.
- **The copies:** the port's own, 256 and 1024 px (512 px in place of 1024 at Low), JPEG (quality 90) or PNG with transparency, in `<cache>/zyme/gallery/`, keyed by an FNV-1a hash of path, time, size, tier and edge, so each size keeps its own and changing level throws nothing away.
- **[decided] Quality: one choice, Auto, High, Medium or Low, set in the Settings app.** *The author's rulings of 18 November 2026 ([309], #529): the room has huge headroom on a desktop GPU and has never been measured on a weak one, and had no way to turn its detail down.* Each level is a fixed bundle of four cheap knobs:

  | Level | Anti-aliasing | Full-size copy | Anisotropy | Render scale |
  |---|---|---|---|---|
  | High | 4× MSAA | 1024 px | 4 | 100% |
  | Medium | 4× MSAA | 1024 px | 2 | 75% |
  | Low | none | 512 px | 1 | 50% |

  **High is the room exactly as it was:** its values are the renderer's own defaults, and a `--screenshot` at High is the same picture, pixel for pixel, as the build before [309] (§6). **Medium and Low are untuned:** they were to come from weak-machine numbers that aren't taken yet (§6), so they are first guesses on the careful side. The render scale cuts the pixels drawn the most (Medium 56%, Low 25%), which is what a slow or software rasteriser pays for; Low also drops the 4× MSAA the port's note prices at about a third of a software frame, and its 512 px copies are a quarter of the memory and upload. The 256 px thumbnails, the light and the materials are the same at every level.
- **[decided] Auto, the default, picks from the graphics adapter Gallery finds at start** ([309]), the first that fits: software rendering (the adapter's kind, or a rasteriser's name: llvmpipe, lavapipe, softpipe, swrast, SwiftShader) **Low**; a virtual machine's GPU (its kind, or `virgl` or `venus` in its name, since virgl names the host's card) **Medium**; a graphics card of its own **High**; integrated graphics **Medium**; an adapter of unknown kind **Low** through OpenGL (where Gallery lands with no Vulkan) and **Medium** otherwise. The rule is `zyme_settings::gallery::auto`, a plain function over the adapter's kind, whether it's OpenGL, and its name, tested with stand-in adapters; untuned like the levels, it errs low. **The level it picked is shown:** in Gallery's F3 text and log ("quality auto: medium"), and in Settings under the choice (`apps/settings.md` §3).
- **Where it's set:** Settings ▸ Gallery, saved as `settings.json`'s `gallery` area, `{"quality": "low"}`, absent meaning Auto. **Gallery is the first app with a page of its own in Settings**, the author's choice for Gallery and not a rule (`apps/settings.md` §2). Gallery reads the store through `zyme-settings`' library (no Slint, no Qt, as the shell and the session link it) at start, and **follows a change while open**, looking at the file every 500 ms (one `stat`) as it looks at `io.json`. `zyme-gallery --quality <auto|high|medium|low>` names one for a run instead, and the file is then not followed. `--bench` and `--screenshot` take `--quality` and never read the file: High unless told, so a measurement doesn't move with the person's settings. `--msaa` still stands in for a level's samples when given.
- **How a level is applied.** Anti-aliasing and anisotropy are the renderer's options. The full-size copy's edge is the picture source's (`FolderSource`), not the renderer's: asking the renderer to shrink 1024 px copies would decode and resample the big one every time. **The render scale is the host's:** the renderer already draws into whatever view and size it is handed, so `src/upscale.rs` hands it a smaller texture and one more pass stretches that over the window with a linear filter; the HUD is drawn afterwards at the window's own size, so its text stays sharp. At 100% there is no extra pass and the frame takes the path it always took. **A change of level while open rebuilds the room in place:** the layout is written, and read again with a renderer and a picture source made for the new level, the player standing where they stood and a carried canvas put down. *Samplers and pipelines are baked into the renderer's bind groups, so changing them in place would have meant new code in the copied crate; rebuilding uses only what the port already has (save, load, place the player), at the cost of a short hitch on a change that is rare.*
- **The room** is kept in `<config>/zyme/gallery-room.json` by the port's own `FileStateStore` (written beside and renamed in), the version-1 `state.json` document. A file of its own rather than a key in a settings file, since the port's store writes the whole file.
- **The window:** 1280 × 720, titled "Gallery", app_id `zyme-gallery` (winit's Wayland `with_name`), so the shell matches it to `zyme-gallery.desktop`, glyph `Ga` (G for Gallery, a for its second letter). Closing it writes the room. `zyme-gallery --bench <folder>` (a 20 s scripted walk, vsync off, 1920 × 1080, printing p50, p95 and max, at High or at `--quality`'s level) and `--help` work as the port has them; `WGPU_BACKEND=gl` or `vulkan` picks the backend.
- **Docs:** `docs/gallery/index.md`: what it is, how to move and hang, Quality, which folder, `--bench`, where things are kept.
- **In the ISO:** `zyme-desktop` depends on `zyme-gallery`. Its package depends on what the Slint apps' already name (Wayland, xkbcommon, EGL, Vulkan and Mesa's drivers), so it brings nothing new to the image.

## 3. Leaning

- The next step toward the portability rule is Slint showing Gallery's frames (the read-back path `PORT.md` measures), only if what that costs is small.
- A web view stays the exception it was, and unused: no other web-built tool is waiting on one, and the wrap's size (§6) is the argument against.

## 4. Open questions

- **Is a 3D room the right way to view and rate pictures?** How it feels to walk with a real folder, and whether Impress wants it.
- **Does it hold on middling hardware?** Every frame time so far is from a desktop GPU (§6); the VM with GL on and the Surface Laptop 3 are owed, and they decide §1's extras test.
- **What should Medium and Low be, and where should Auto draw its lines?** Both are untuned (§2). The aim is Low holding 30 fps with 200 pictures in the VM; the owed rows in §6 are what set them. Does integrated graphics as fast as the Surface's deserve High at a lower render scale rather than Medium?
- **Does §1's extras test now read "at Auto"?** It was written when there was one look; with levels, a machine that only holds its frame time at Low still runs Gallery.

## 5. Ideas

- Rating in the room (stars on a hung canvas) as Impress's showing, if the room wins.

## 6. Research

### Measurements

*`zyme-gallery --bench`: a scripted 20 s walk through the room (1200 frames), vsync off, 1920 × 1080, at High (4× MSAA) unless a level is named, fresh piles, presenting to the window and waiting for the GPU each frame; p50 / p95 / max of the whole frame.*

| Measure | Gallery |
|---|---|
| Package installed size | about 19.3 MB: the stripped release binary (as `cargo deb` strips it), textures and shaders embedded, plus the docs page |
| Added to the image beyond the package | none: Wayland, xkbcommon, EGL, Vulkan and Mesa are already there for the Slint apps |
| Frame time, 20 pictures, VM with GL on (`vm/zvm`, virtio-gpu GL) | owed |
| Frame time, 200 pictures, VM with GL on | owed |
| Frame time, 20 pictures, real hardware | the build host (NVIDIA RTX 3090 Ti, Vulkan, Hyprland): p50 1.46 ms, p95 4.06 ms, max 8.61 ms |
| Frame time, 200 pictures, real hardware | the build host: p50 2.57 ms, p95 5.40 ms, max 13.29 ms |

**Gallery's bench, 18 November 2026,** on the author's Arch desktop (the build host, not a target machine), with pictures made by the port's `examples/gen_pictures.rs` (mixed JPEG, PNG and WebP; 1 MB for 20, 9.7 MB for 200), copies already cached. Peak textures 134 MB (20) and 194 MB (200). With `WGPU_BACKEND=gl` there it found no adapter (NVIDIA's EGL wouldn't take the Wayland surface), so only Vulkan was measured; in the VM, GL is the path (virtio-gpu), and it's the one owed.

**Each Quality level ([309]), 18 November 2026,** `zyme-gallery --bench --quality <level>`, p50 / p95 / max of the whole frame in ms, with the peak texture memory:

| Machine | Level | 20 pictures | 200 pictures |
|---|---|---|---|
| The build host (NVIDIA RTX 3090 Ti, Vulkan, Hyprland), under load | High | 2.53 / 4.43 / 8.81, 134 MB | 4.23 / 7.66 / 23.18, 194 MB |
| | Medium | 2.46 / 4.86 / 13.27, 134 MB | 3.61 / 7.15 / 17.70, 192 MB |
| | Low | 1.99 / 4.30 / 9.07, 67 MB | 3.64 / 6.60 / 11.92, 121 MB |
| The VM with GL on (`vm/zvm`, virtio-gpu GL) | High, Medium, Low | owed | owed |
| The Surface Laptop 3 (`core/performance.md`) | High, Medium, Low | owed | owed |

**What the build host's rows say, and don't.** They were taken on the author's Arch desktop with the same generated pictures as above, copies already cached (each level run once untimed first), **while other builds were running on it (load average 15 to 28 on 24 threads)**, so they are noisier and slower than the quiet-machine rows in the first table (High here is that same configuration: 2.53 ms against 1.46). On this card most of the frame is the present and the wait for the GPU, not the room's step (p50 0.5 ms or less) or encoding the draw (p50 about 1 ms or less, at every level), so **the levels barely separate here, their differences are within the noise, and these rows cannot tune them**. What they do show: every level runs the whole walk, and Low's texture memory is about half High's with 20 pictures (67 MB against 134) and under two thirds with 200 (121 against 194). **`--screenshot` at each level, same pose and pictures:** High against the build before [309] differs in no pixel (`--compare`: mean 0.000, max 0); Low is the same room, softer, with stepped edges and a blurred far floor (mean difference 2.6 / 255).

**Still unmeasured:** the VM with GL on and the Surface Laptop 3 (`core/performance.md`), at every level, which is what §1's test and the levels' values are about; and the Slint read-back path (`--bench --readback`, `PORT.md`), which isn't built.

**How to take them:** in the booted ISO, with 20 pictures in `~/Zyme` and then 200, run each of these twice (the first run makes that level's copies; write down the second), on a machine doing nothing else:

```
zyme-gallery --bench --quality high ~/Zyme
zyme-gallery --bench --quality medium ~/Zyme
zyme-gallery --bench --quality low ~/Zyme
zyme-gallery --bench --quality auto ~/Zyme
```

In the VM (`vm/zvm` with GL on) put `WGPU_BACKEND=gl` in front of each if Vulkan isn't offered. The report's first line names the level and what it came to, and its `gpu:` line the adapter; `--quality auto` shows which level Auto picks there. Pictures for it: `cargo run --release -p zyme-gallery --example gen_pictures -- <dir> 20` (and `200`) on the build host, copied in. Write each row with the machine named, then move Medium and Low (`crates/zyme-gallery/src/quality.rs`, `bundle`) and Auto's rule (`crates/zyme-settings/src/gallery.rs`, `auto`) by what they show: Low should hold 30 fps (33 ms) with 200 pictures in the VM.

### The web wrap (17–18 November 2026, removed)

*History: what Gallery (web), `zyme-gallery-web` ([282], #482), was and what it showed. Its code is in the repository's history before [291].*

- **What it was.** The gallery's web code (three.js on WebGL, Rapier, about 195 KB of JavaScript) copied unchanged from `stewratt/zymeGallery` at `e1e2ae70b738448fdd054de671b8109b0ae41e58`, built by `npm ci && npx vite build` in the build container at package time, and shown in one bare GTK window holding a WebKitGTK 4.1 web view (opened at run time through `libloading`, not linked). A small hand-written HTTP server on `127.0.0.1` replaced Vite's dev-server plugin, route for route: the folder's list, 256 and 1024 px WebP copies, a server-sent stream of pictures added and removed, and the room's state. Its folder was the `io.json` input `gallery-web`, read on start only; its room, `room` in `<config>/zyme/gallery-web.json`; its glyph, `Gw`.
- **That it worked.** No JavaScript was edited: only what surrounds the page (the server, the window, the package) was replaced. On the author's Arch desktop the window opened on the room with WebGL 2, the textures and a pile of pictures drawn, and pointer lock on offer. So a web-built app *can* join unrewritten; the cost is elsewhere.
- **What it cost.** The package itself was 6.1 MB, but the engine added **293 MB in 93 packages** to the image with recommends on, as the ISO installs them (193 MB in 43 without): `libwebkit2gtk-4.1-0` 98 MB, `libjavascriptcoregtk-4.1-0` 33 MB, and GStreamer with its plugins, about 100 MB for audio and video the gallery never plays. The port adds nothing beyond its own 19 MB. It also put Node and npm in the build container, a second build system beside cargo.
- **The other engines weighed**, on the same base with recommends (`apt-get install -s` in a trixie container, 17 November 2026): Cog (WPE WebKit) 161 MB, Qt WebEngine 279 MB, Firefox ESR 294 MB, WebKitGTK 6.0 331 MB, Chromium 479 MB. WebKitGTK 4.1 was chosen as the smallest that this app could hold as its own window with WebGL 2 and pointer lock known to work, and the one Tauri's wry is built on (`CONTEXT.md` §4.5). None is small: any web view costs the image some hundreds of megabytes.
- **A fault met.** On NVIDIA under Hyprland, WebKitGTK 2.54's DMA-BUF renderer killed the window at once with a Wayland protocol error (`wp_linux_drm_syncobj_surface_v1`, "Missing acquire timeline"); `WEBKIT_DISABLE_DMABUF_RENDERER=1` got round it. Never checked on Wayfire with Mesa.
- **Never measured:** its frame times, anywhere. The ruling came before a booted image gave the wrap's numbers.

## 7. MVP

§2 as built, in the ISO. Done when, in the live ISO, the start menu lists one Gallery, it opens onto `~/Zyme`'s pictures in a window of its own, you can walk and look, a picture added to the folder appears, a hung canvas is still hung after reopening, `zyme-gallery --bench ~/Zyme` prints its frame times, and choosing Low in Settings ▸ Gallery visibly softens the open room while High leaves it as it was.

## 8. Connects to

- `CONTEXT.md` §4.5 (the portability rule it's an exception to).
- `zyme-io`: its input folder (`io.json`).
- `apps/settings.md`: its Quality's page and the `gallery` area (`zyme-settings`' library).
- Impress ([277]–[280]): the second question.
- `core/distro.md`: `zyme-desktop`.
- `core/performance.md`: the reference machine and the 16 ms frame.
