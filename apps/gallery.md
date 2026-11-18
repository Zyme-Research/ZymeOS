---
type: app
status: building
priority: P3
constraint: other
platforms: linux
connects: [io, app-template, docs, distro]
updated: 2026-11-18
---

# Gallery

*The author's walkable 3D gallery, `stewratt/zymeGallery` (private): three.js (WebGL) and Rapier physics, about 195 KB of JavaScript, a first-person room where a folder's pictures are canvases you pile, carry, hang and resize. It comes into Zyme twice, side by side, so the two can be compared: **Gallery (web)**, `zyme-gallery-web`, the web code wrapped unchanged ([282], #482, §2.1), and **Gallery**, `zyme-gallery`, the Rust port ([283], #491, §2.2). Both are experiments; reverting either is an expected outcome.*

## 1. Purpose

**A room you walk around in to look at pictures.** The pictures in a folder arrive as canvases piled on the floor; you pick them up, hang them on the walls, resize them there, and the room remembers. It ships in the next ISO as a test of two questions:

1. **Can a web-built app sit in the ecosystem without being rewritten, or is the rewrite worth it?** The web version's 3D code runs untouched, only what surrounds it (the server, the window, the package) replaced; the Rust port is the same room rewritten, in the same image, on the same pictures.
2. **Is a 3D room the right way to view and rate pictures**, for Impress ([277]–[280]) and beyond?

**What would send it to extras:** running badly on middling hardware. Concretely, if the F3 overlay's frame times on the reference machine (the Surface Laptop 3, `core/performance.md`) don't hold 60 fps (16.7 ms) with 20 pictures, or 30 fps (33 ms) with 200, it leaves `zyme-desktop` for the extras shelf. The same if the web engine's size (§6) is judged too much for the core image.

## 2. Decided

### 2.1 Gallery (web): the thin wrap

*17 November 2026 ([282], #482), the author's ruling and the issue's spec.*

- **An exception, flagged.** Every app runs on Slint's Qt backend through `zyme_app::init` (`CONTEXT.md` §4.5, **[decided]**), and the image ships no browser. Gallery (web) breaks both: its window is a WebKitGTK web view, and it adds a web engine to the image. **Both are accepted for this experiment only**; the rule itself is unchanged, and nothing else may cite this as precedent.
- **The web code comes in unchanged.** `index.html`, `src/` (JavaScript and `style.css`), `public/textures/`, `package.json` and `package-lock.json` are copied into `crates/zyme-gallery-web/web/` from `stewratt/zymeGallery` **`master` at `e1e2ae70b738448fdd054de671b8109b0ae41e58`** ("Rust port of zymeGallery, shaped for Zyme OS", #62), the last commit, and still one that serves the web version under Vite. Not copied: `vite.gallery-plugin.js` and `vite.derivatives.js` (the dev server's plugin, replaced below), its `vite.config.js` (which loaded the plugin; `web/vite.config.js` is Zyme's, keeping only `build.target: 'esnext'` for Rapier's top-level await), `floorplan.webp` (the page never loads it), the Rust crates, `docs/`, `node_modules`. No JavaScript is edited. To take a newer version, copy the same files again and record the commit here.
- **Built once, at package time.** `zbuild` runs `npm ci && npx vite build` in `web/` inside the build container, before `cargo deb` packages `web/dist` to `/usr/share/zyme-gallery-web/web`. Node and npm are in the build container only (`build/Containerfile`), never in the image. `zbuild check` and CI stay the four cargo lines: no cargo step needs Node or the bundle.
- **A small Rust server replaces Vite's dev server** (`src/server.rs`), on `127.0.0.1` only, on a port the system picks, a thread per connection, plain HTTP/1.1 with `Connection: close` written by hand (`src/http.rs`; no HTTP crate, as Impress speaks plain TCP). The plugin's four routes, kept to the letter:
  - `GET /api/images`: the folder's snapshot, `[{filename, url}]`: the PNG, JPEG and WebP files directly in it (not in subfolders), sorted, each URL `/gallery-images/<encodeURIComponent(name)>?v=<mtime ms>`. `no-store`.
  - `GET /gallery-images/<file>?tier=thumb|full`: a WebP copy fitted inside 256 or 1024 px, never enlarged, turned upright by its EXIF orientation, with `X-Image-Width`/`-Height` and `X-Source-Width`/`-Height`; cached in `<cache>/zyme/gallery-web/` under an MD5 of the source's path, time, size and tier, with a JSON sidecar, written beside and renamed in; at most four made at once. No tier, an unknown one, or a copy that can't be made: the original. Both `Cache-Control: public, max-age=31536000, immutable`, an `ETag` that carries the tier (`If-None-Match` answers 304) and `Last-Modified`. Only a bare filename is served.
  - `GET /api/events`: server-sent events, `retry: 3000`, a `data:` frame `{"type":"add",filename,url}` or `{"type":"remove",filename}` as the folder changes, `: ping` every 30 s. The pictures there at start aren't announced; a new one is announced once its size and time have held still across two looks (as chokidar's `awaitWriteFinish`), so a large file comes once, whole. The folder is looked at every 400 ms (`src/watch.rs`) rather than through inotify: one folder, no crate, no platform code. A file replaced in place isn't announced, as before.
  - `GET`/`POST /api/state`: the room (`{version, canvases}` keyed by filename; its shape is the page's, `src/persistence.js`), kept as `room` in `<config>/zyme/gallery-web.json` through `zyme_io::settings`, beside the other apps' settings. A body that isn't JSON is refused (400) and the room kept; over 5 MB, 413.
  - Everything else is a file from the bundle (`/` is `index.html`); a path that isn't plain components is refused.
- **The WebP copies are lossless**, since the `image` crate writes only that: larger than sharp's quality-82 copies (an 800 × 560 photograph's full tier came to 840 KB), still a fraction of a 10 MB PNG original, and on loopback the decode at the capped size is what matters.
- **The folder** is its `io.json` input, entry `gallery-web`, `~/Zyme` by default, read once on start (`zyme-io set gallery-web in <folder>` changes the next start; Nodes and Files' wiring the same). On its first run it writes its own entry with an input and **no output**: `Config::join` would give every app an output folder (`~/Gallery web`) it never writes. A chosen folder that's missing falls back to `~/Zyme`, as `AppIo::input` does; an unlinked input shows an empty room. The `.desktop` file declares `X-Zyme-Input=true` and no output, so Nodes draws one port.
- **The window** (`src/window.rs`): `zyme-gallery-web` starts the server, then opens one GTK window holding one WebKitGTK web view on it, titled "Gallery (web)", app_id `zyme-gallery-web`, 1280 × 800. No address bar, tabs or menus; the right-click menu is suppressed (it offers Back and Reload); a navigation anywhere but the server is refused, and WebKit opens no new windows. Pointer lock is allowed by the permission handler; every other permission is refused. WebGL is on (WebKit's default too). Closing the window first sends the page to `about:blank`, so it fires `pagehide` and sends its last save by beacon, then quits 1.5 s later; the server ends with the process. `zyme-gallery-web --serve` starts only the server and prints its address, for a browser.
- **WebKitGTK is opened at run time** (`libloading`, `libwebkit2gtk-4.1.so.0`, its stable C API, about twenty calls), not linked: building and testing the workspace needs neither the library nor its headers, on the host, in CI or in `zbuild check`. The package depends on `libwebkit2gtk-4.1-0` by name, as other apps name what Qt dlopens.
- **The engine: WebKitGTK 4.1 (GTK 3), `libwebkit2gtk-4.1-0` 2.54.0 in trixie (security-updated).** It is not the smallest (§6: 293 MB with recommends; Cog 161 MB, Qt WebEngine 279 MB), and was chosen as the smallest that this app can hold as its own window with WebGL 2 and pointer lock known to work. Weighed: WebKitGTK 6.0 (GTK 4, 331 MB) is the same engine with GTK 4 added, where GTK 3 is already in the image, and Tauri's wry, the direction `CONTEXT.md` §4.5 names for desktop Zyme, is built on 4.1; Qt WebEngine would match the apps' Qt and is a little smaller, but it is Chromium, reached only from C++ or QML (no Rust binding; a QML launcher would be a second program to ship); Cog (WPE WebKit's kiosk launcher, `cog` 0.18 in trixie) is a launcher with its own window rather than one this app makes (title, app_id, close), its WPE (2.48.3) trails WebKitGTK's security updates (2.54.0), and pointer lock on its Wayland platform is unproven; a browser in kiosk mode (Firefox ESR, Chromium) would put a whole browser in a browserless image. WebKitGTK shows WebGL 2, has pointer lock on Wayland (pointer constraints and relative pointer, both in Wayfire) and has no furniture of its own.
- **Start menu and docs:** `zyme-gallery-web.desktop`, glyph `Gw` (G for Gallery, w for web); a Docs page (`docs/gallery-web/index.md`: what it is, how to move and hang, which folder, where things are kept).
- **In the ISO for this test:** `zyme-desktop` (0.14.0 on, 0.15.0 with §2.2) depends on `zyme-gallery-web`, which brings WebKitGTK.

### 2.2 Gallery: the Rust port

*18 November 2026 ([283], #491), the issue's spec.*

- **The same exception, flagged.** Gallery's window is the port's own winit window drawn with wgpu, not Slint on Qt through `zyme_app::init` (`CONTEXT.md` §4.5, **[decided]**). **Accepted for this experiment only**, as §2.1 is; the rule is unchanged and this is no precedent. It ships the port's own window so the comparison is the renderer at its best. Bringing it under the rule would mean Slint showing frames the renderer draws into a texture: the port's `PORT.md` ("Showing frames when the host cannot share a GPU surface", in `stewratt/zymeGallery`, not copied here) measures what reading frames back for Slint would cost (`--bench --readback`); that path is not built.
- **Three crates, copied unchanged** from `stewratt/zymeGallery` **`master` at `e1e2ae70b738448fdd054de671b8109b0ae41e58`** (#62, the commit §2.1 took the web code from): `gallery-core` → `crates/zyme-gallery-core` (the room, Rapier physics, saved state, a view-only mode for a game; no window, GPU or disk), `gallery-render` → `crates/zyme-gallery-render` (wgpu 30, drawing into a texture view it is handed, Vulkan or OpenGL), `gallery` → `crates/zyme-gallery` (the winit window, `--bench`, `--screenshot`, `--view-only`, `examples/gen_pictures.rs`). Copied, not a git dependency, which `cargo deny` refuses. The textures it embeds (`public/textures/`, 2.0 MB of AmbientCG JPEGs) are in `crates/zyme-gallery/textures/`; the port doesn't load `floorplan.webp` (its level is compiled in `level.rs`), so that isn't. To take a newer version, copy the three `src/` trees again, redo the edits below, and record the commit here.
- **What the workspace needed, and nothing else:** the crates' names (each port crate depends on the others as `gallery-core = { package = "zyme-gallery-core", … }`, so every `use gallery_core::…` stands as written); the shared versions (the workspace's `wgpu` 30, `image` 0.25, `serde`, `serde_json`, and `pollster` 1 where the port had 0.4: the same `block_on`); the port's two lints (`unsafe_code = "forbid"`, `clippy::unwrap_used = "deny"`) as each crate's own `[lints]`, since the workspace has none to share; and a `rustfmt.toml` in each crate holding rustfmt's defaults, so `cargo fmt` keeps the port's 100-column formatting rather than rewrapping it to the workspace's 120. `glam` 0.33, `rapier3d` 0.36, `winit` 0.30, `bytemuck` and `log` are new to the workspace, all MIT or Apache-2.0, and pass `cargo deny` as it stands. The port's 116 tests run in `cargo test --workspace` (three more cover `src/zyme.rs`); none needs a GPU.
- **The binary's edits:** `src/zyme.rs` (new), and in `main.rs`, `window.rs`, `args.rs` and `assets.rs` the lines that reach it: the window takes a picture source rather than a folder, is titled "Gallery" and has the app_id `zyme-gallery`, the default cache and room move to the user's folders, and the textures' path. With a FOLDER on the command line it is the port as it was (its room `data/state.json` under the working directory).
- **The folder** is its `io.json` input, entry `gallery`, `~/Zyme` by default; on its first run it writes its entry with an input and **no output**, as §2.1 does. `ZymeSource` (`src/zyme.rs`) is the picture source built on `zyme_io`: it reads the folder from `io.json` and hands it to the port's own folder source (listing PNG, JPEG and WebP directly in it, watching it every 100 ms, announcing a new file once it has held still 400 ms). Unlike Gallery (web) it **follows a rewire while open**: `io.json` is looked at every 500 ms (one `stat`), and when the input moves the old folder's pictures are reported removed and the new one's added, so the room re-piles. An unlinked input is an empty room. The `.desktop` file declares `X-Zyme-Input=true` and no output.
- **The copies:** the port's own, 256 and 1024 px, JPEG (quality 90) or PNG with transparency, in `<cache>/zyme/gallery/`, keyed by an FNV-1a hash of path, time, size and tier.
- **The room** is kept in `<config>/zyme/gallery-room.json` by the port's own `FileStateStore` (written beside and renamed in), the version-1 `state.json` document the web version also uses. **Not shared with Gallery (web)**: the schema is the same, but the web wrap keeps it as `room` inside its settings file `gallery-web.json` and the port's store writes a whole file, so sharing would mean editing the port's store, and two apps open at once would overwrite each other's room. Each keeps its own.
- **The window:** 1280 × 720, titled "Gallery", app_id `zyme-gallery` (winit's Wayland `with_name`), so the shell matches it to `zyme-gallery.desktop`, glyph `Ga` (G for Gallery, a for its second letter, beside `Gw`). Closing it writes the room. `zyme-gallery --bench <folder>` (a 20 s scripted walk, vsync off, 1920 × 1080, printing p50, p95 and max) and `--help` work as the port has them; `WGPU_BACKEND=gl` or `vulkan` picks the backend.
- **Docs:** `docs/gallery/index.md`: what it is, how to move and hang, that two versions ship for now, which folder, `--bench`, where things are kept.
- **In the ISO for this test:** `zyme-desktop` 0.15.0 depends on `zyme-gallery`. Its package depends on what the Slint apps' already name (Wayland, xkbcommon, EGL, Vulkan and Mesa's drivers), so it brings nothing new to the image.

## 3. Leaning

- If the web wrap holds up, a web view could be how other web-built tools come in, still as the exception; if it doesn't, the Rust port is the way, and Gallery (web) goes.
- If the Rust port stays, the next step toward the rule is Slint showing its frames (the read-back path `PORT.md` measures), only if what that costs is small.

## 4. Open questions

- **Which one stays, if either?** The comparison is §6's measurements, and how each feels to walk.
- **Is WebKitGTK's DMA-BUF renderer sound on Zyme's machines?** On the author's Arch desktop (NVIDIA RTX 3090 Ti, Hyprland, WebKitGTK 2.54) the window dies at once with a Wayland protocol error (`wp_linux_drm_syncobj_surface_v1`, "Missing acquire timeline": the explicit-sync path); with `WEBKIT_DISABLE_DMABUF_RENDERER=1` it runs. Wayfire on Mesa (the VM, Intel laptops) isn't expected to hit it; check on the first boot, and set the variable in the launcher only if it does.
- **Leaving out WebKit's recommends?** About 100 MB of the 293 is GStreamer's plugins (and the neural-network libraries `gstreamer1.0-plugins-bad` drags in), there for audio and video the gallery doesn't play. The ISO installs recommends for every package; keeping these out would be a live-build preference, decided only if the size is what sends it to extras.
- **Folder changes while it's open:** Gallery (web) reads `io.json` on start only, as its spec has it; following a rewire live would mean reloading the page. Gallery follows it live (§2.2).

## 5. Ideas

- Rating in the room (stars on a hung canvas) as Impress's showing, if the room wins.

## 6. Research

### Measurements

*Gallery (web)'s frame times are owed until a booted image and a person: read from the gallery's own F3 overlay (its frames a second, mean and 1 % low frame time, over the last ~3 s), standing in the main room with every canvas in view, after the piles have settled. Gallery's are its `--bench`: a scripted 20 s walk through the room (1200 frames), vsync off, 1920 × 1080, 4× MSAA, fresh piles, presenting to the window and waiting for the GPU each frame; p50 / p95 / max of the whole frame. The two are not the same measure: the web version has no scripted walk.*

| Measure | Gallery (web) | Gallery (Rust, [283]) |
|---|---|---|
| Package installed size | 6.1 MB (6198 KB: the binary 1.7 MB, the bundle 2.6 MB of JavaScript, 2.0 MB of textures) | about 19.3 MB: the stripped release binary (as `cargo deb` strips it), textures and shaders embedded, plus the docs page |
| Engine and its dependencies, added to the image | 293 MB, 93 packages (WebKitGTK and what it recommends); 299 MB with the package itself | none: Wayland, xkbcommon, EGL, Vulkan and Mesa are already there for the Slint apps; about 19 MB with the package itself |
| Frame time, 20 pictures, VM with GL on (`vm/zvm`, virtio-gpu GL) | owed | owed |
| Frame time, 200 pictures, VM with GL on | owed | owed |
| Frame time, 20 pictures, real hardware | owed | the build host (NVIDIA RTX 3090 Ti, Vulkan, Hyprland): p50 1.46 ms, p95 4.06 ms, max 8.61 ms |
| Frame time, 200 pictures, real hardware | owed | the build host: p50 2.57 ms, p95 5.40 ms, max 13.29 ms |

**Gallery's bench, 18 November 2026,** on the author's Arch desktop (the build host, not a target machine), with pictures made by the port's `examples/gen_pictures.rs` (mixed JPEG, PNG and WebP; 1 MB for 20, 9.7 MB for 200), copies already cached. Peak textures 134 MB (20) and 194 MB (200). With `WGPU_BACKEND=gl` there it found no adapter (NVIDIA's EGL wouldn't take the Wayland surface), so only Vulkan was measured; in the VM, GL is the path (virtio-gpu), and it's the one owed.

**Which these favour:** Gallery, plainly, and only on a machine far above Zyme's target. Every number on the Rust side is from a desktop GPU; nothing has been measured for the web side; neither has run in the VM or on the Surface Laptop 3 (`core/performance.md`), which is what §1's test is about. **Still unmeasured:** both versions in the VM with GL on, both on the Surface Laptop 3, Gallery (web)'s frame times anywhere, and the Slint read-back path (`--bench --readback`, `PORT.md`), which this issue doesn't build.

**How to take Gallery's:** in the booted ISO, `zyme-gallery --bench ~/Zyme` with 20 pictures there, then 200 (the first run makes the copies; time the second); in the VM add `WGPU_BACKEND=gl` if Vulkan isn't offered. Write each row with the machine named.

**How to take Gallery (web)'s frame times:** boot the ISO (in the VM with GL on, then on a real machine, the Surface Laptop 3 if it's to hand); put 20 pictures in `~/Zyme` (a mix of large PNG and JPEG); open Gallery (web) from the start menu, click into the room, wait for the piles to settle, press F3 and note the overlay's numbers standing still and while walking. Then 200 pictures, after closing it (the first open makes the WebP copies, so time the second). Write each row here with the machine named.

**Where the sizes come from:** `apt-get install -s` in a trixie container with `dist/repo` as a source, recommends on as the ISO installs them: the packages `zyme-desktop`'s other dependencies and `zyme-tools` don't already bring, summed by their `Installed-Size`. Measured 17 November 2026 against trixie's `libwebkit2gtk-4.1-0` 2.54.0: the largest are `libwebkit2gtk-4.1-0` (98 MB), `libjavascriptcoregtk-4.1-0` (33 MB), and GStreamer with its plugins, which WebKit recommends and which bring `libdnnl3.6` (42 MB), `libonnxruntime1.21` (16 MB) and `iso-codes` (23 MB). GTK 3 is already in the image; GStreamer, bubblewrap and the desktop portal aren't. Without recommends Gallery (web) adds 193 MB (43 packages). The other engines on the same base, with recommends: WebKitGTK 6.0 331 MB, Qt WebEngine (`libqt6webenginecore6`, `qml6-module-qtwebengine`) 279 MB, Cog 161 MB, Firefox ESR 294 MB, Chromium 479 MB.

**What was seen on the build host** (not a measurement of the target): on the author's Arch desktop (WebKitGTK 2.54, NVIDIA, with the DMA-BUF renderer off, §4) the window opens on the room, WebGL 2 is present, the textures and a pile of six pictures draw, and the page's own `requestPointerLock` is available. Pointer lock, walking and the close-and-reopen save weren't driven there; they're for the ISO.

## 7. MVP

§2.1 and §2.2 as built, both in the ISO. For Gallery: done when, in the live ISO, Gallery opens from the start menu onto `~/Zyme`'s pictures in a window of its own, you can walk and look, a picture added to the folder appears, a hung canvas is still hung after reopening, and `zyme-gallery --bench ~/Zyme` prints its frame times. For Gallery (web): §2.1 as built: the unchanged web code, the four routes, one bare window, in the ISO. Done when, in the live ISO, "Gallery (web)" opens from the start menu onto `~/Zyme`'s pictures, you can walk and look around, a picture dropped into the folder appears without a reload, a hung canvas is still hung after closing and reopening, and `zyme-io set gallery-web in <folder>` changes what it shows on the next start.

## 8. Connects to

- `CONTEXT.md` §4.5 (the portability rule it's an exception to, and the Tauri direction that names WebKitGTK).
- `zyme-io`: its input folder (`io.json`) and settings file.
- Impress ([277]–[280]): the second question.
- `core/distro.md`: the build container that now carries Node, and `zyme-desktop`.
- `core/performance.md`: the reference machine and the 16 ms frame.
