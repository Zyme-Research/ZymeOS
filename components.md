# Components — the build registry

*Every piece Zyme OS needs, in one table per area: what it is, its status, its version, where it lives. Created 13 October 2026. A row is a registry entry, not a history: what a component does in detail and how it got there live in its piece file and in `WORKLOG.md`.*

**Rules**

- A component gets a folder only when work on it starts: code in `crates/zyme-<slug>/`, notes in `apps/<slug>.md` or `core/<slug>.md`. Don't pre-create empty ones (`CONTEXT.md` §10). An empty directory under `crates/` breaks the Cargo workspace.
- When a status, priority, version or location changes, update the row here, the piece file's front matter, and the `updated:` line below. **The version is the crate's `Cargo.toml` version** (or the `DEBIAN/control` version for a `build/meta/` package).
- A row stays at about 1 KB: what it is, status, version, where it lives. Detail goes in the piece file.
- New ideas get a row first, before any file.

**Status:** `idea` → `exploring` → `specced` → `building` → `shipped`, or `parked`. `external` means it lives outside this repo. Retired components are listed at the bottom, their files in `archive/`.
**Priority:** P1 / P2 / P3 / unranked. New rows start unranked.

updated: 2026-11-08

---

## Core libraries

Shared code that every app consumes.

| Component | What it is | Status | Version | Priority | Lives in |
|---|---|---|---|---|---|
| `.zyme` format | `zyme-format`: the layered format, a JSON manifest plus PNG chunks named by BLAKE3 hash. Positioned layers, five blend modes, `derived_from` lineage, layer masks, per-layer adjust (HSL, brightness/contrast), transforms, brushed adjustment layers (Blur, Noise, HSV), a Viz board's look, `preview.png`. Reads, writes, flattens and exports with no GPU; `save_as` swaps a whole new bundle in, so saving over a piece never loses it. | building | 0.11.0 | P1 | `core/file-format.md`, `crates/zyme-format/` |
| Brush format | `zyme-brush`: a brush is a greyscale mask in a `.zb` bundle (manifest, 16-bit mask, optional recipe), read by every app with no GPU. What a brush does is each app's call. Z's mask shapes are the first consumer (`zyme_brush::bundles`), Z's brush tips the second (`zyme_brush::list`, [185]). | building | 0.2.0 | P1 | `core/brush-format.md`, `crates/zyme-brush/` |
| Thumbnails | `zyme-thumbs`: thumbnails on worker threads, cached the freedesktop way (128, 256, 512px), for rasters and Zyme's bundles. Shared by Files, Look and the desktop, so they share one cache. No UI toolkit. | building | 0.1.2 | P1 | `crates/zyme-thumbs/` |
| Canvas | `zyme-canvas`: the canvas every image-making app is built on (extracted from Promise, #108). Camera, layers and flattening through `zyme-format`, brushes, selections, masks (painted with a greyscale Brush, black hides and white shows), transforms, mirror, adjust, adjustment layers, Clip to canvas, the canvas on screen sampled at the view's own pixels (`view`), drags shown at the view's pixels and flattened once on release (`overlay`), brushes that keep and reveal a tile at a time as they reach it, their dabs on threads (`tiles`), frame pacing (`pace`), and the frame timings (`perf`), and brush tips: a revealing brush's dab round or a brush designer's mask, scaled once per stroke ([185]). **Undo is a switch**; so are the features that would change a derivation. No opinions of its own. Its camera's wheel-and-drag core is Look's and Viz's too, and `studio_glue!` is Z's and Promise's folders and save. | building | 0.34.0 | P1 | `core/canvas.md`, `core/performance.md`, `crates/zyme-canvas/` |
| App input | `zyme-io`'s `Draw`: one session's random draw from an app's input folder (no repeats until everything has come once; `.zyme` pieces drawn whole), lineage the file's path. Also `record_derived`, the `derived` lineage records in a folder's `.zyme-library.json`, written by Matte and Shotgun, `uri`, the one `file://` and `text/uri-list` reader and writer (the desktop, the thumbnails, Viz), and `settings`, an app's own `<slug>.json` beside `io.json` (Z's, Promise's). Behind its `pull` feature, `pull`: a pull server's list of pictures (index.json or listing), read by Files' Pull and Settings' Test, with ureq's errors in plain words (a certificate out of date names a wrong clock). | building | 0.9.0 | P1 | `crates/zyme-io/` |
| I/O config | `zyme-io::config`: `<config>/zyme/io.json`, the only truth for every app's folders, slug → `{"input"?, "output"}`. An app joins on start: `~/Zyme` in, `~/Zyme/<App>` out (#178, [118]). An input walk skips every app's output and `~/Zyme/shapes`. Writes re-read the file, change one entry and rename a new file in; `AppIo::refresh` follows changes; a missing input falls back to `~/Zyme`, a missing output to home. Edited by apps' settings and Files (`Watch`), drawn by Connections. | building | 0.9.0 | P1 | `crates/zyme-io/src/config.rs` |
| File library | `zyme-filing`: Files' shared half (#237, [149]): how a folder is listed and ordered, file operations (new folder, rename, copy, move, trash), the cross-process file clipboard, tags and pulled pictures' provenance in `.zyme-library.json`, lineage, embedded metadata, and handing pictures to Look or other files to their default app (a `.zyme` typed by its manifest: a piece for Z, a Viz board for Viz). No UI toolkit, no network. Linked by Files, the desktop, Look, Viz and Z. | building | 0.2.0 | P1 | `crates/zyme-filing/`, `apps/files.md` |
| Project manifest | Project = directory + manifest, so moving between apps is a click. | idea | — | unranked | — |
| App template | `zyme-app`: the desktop language as a Slint library (`@zyme`: `Theme`, `AppWindow`, fonts, `ZButton`, `ZSlider`, `ZField`, `ZMenu`, `ZMenuBar`, `ZFlyout`, `ZKeysSheet`, `CanvasView`) plus `init`, which runs every app on Slint's Qt backend (winit + `femtovg-wgpu` as the fallback), and `pick_file`, `pick_folder`, `save_file` through Files. `build/zbuild new <slug>` copies `build/template/`. | building | 0.16.0 | P1 | `crates/zyme-app/`, `build/template/`, `core/app-feel.md` |
| Design system | Machine-readable visual language (tokens, components) shared by the apps and the shell. Its first code form is `zyme-app`'s `theme.slint`. | idea | — | unranked | — |

## Shell — the desktop environment

One shell, built in-house in Slint, for both the Linux session and the contained world (`CONTEXT.md` §4.2): one ordinary window, or `--panels`, one `wlr-layer-shell` surface per piece. Its piece file is `core/shell.md`.

| Component | What it is | Status | Version | Priority | Lives in |
|---|---|---|---|---|---|
| Session / compositor | `zyme-session`: Wayfire configured to manage windows and stay out of the way, starting `zyme-shell --panels`; the launcher, the base config and a tty1 login hook. Wayfire runs on `~/.config/zyme/wayfire.ini`, made from the base and `settings.json` at login and again on change by `zyme-session --follow` (Wayfire reloads it), including Settings' `[output:NAME]` sections, `[input]` keys and binds. The base binds the start menu (Ctrl+Space), Alt+F4, Alt+Tab and Super+E/T/Z for Files, foot and Z. Five workspaces in a row (`vswitch`, no slide): Super+1–5 goes to one, Shift+Super+1–5 takes the focused window there and follows it; `ipc` and `ipc-rules` let the shell follow and switch them. Windows float and snap to the left or right half (title bar dragged to the edge, or Super+Left/Right; Wayfire's `grid` and `move`). Makes `~/Zyme` if missing; ships `/etc/xdg/zyme-mimeapps.list` (pictures in Look, text in mousepad, `.zyme` pieces in Z and boards in Viz). Every window gets Wayfire's title bar, restyled dark in Inter; Qt draws none (`QT_WAYLAND_DISABLE_WINDOWDECORATION`). | building | 0.8.0 | unranked | `crates/zyme-session/`, `core/distro.md` |
| Start menu (launcher) | A 380px panel standing on the taskbar, opened by the logo or Ctrl+Space; lists `.desktop` entries carrying `X-Zyme-Glyph` and starts them as processes. In the Linux session, a Power section at its bottom: Power off and Restart, each asked first, then every window asked to close (Z asks to save) and logind asked through `systemctl`. Ships in `zyme-shell`. | building | 0.12.0 | unranked | `crates/zyme-shell/`, `core/shell.md` |
| Top bar | A 44px bar: five workspace micro cells, the current boxed and those holding windows brighter, a click switching (Wayfire's IPC, Linux session only), and the mono clock. Ships in `zyme-shell`. | building | 0.12.0 | unranked | `crates/zyme-shell/`, `core/shell.md` |
| Taskbar | Running apps, nothing pinned: one cell per app with a window on the current workspace (Wayfire's IPC; elsewhere every window, from the compositor's window list); the rule follows focus. Ships in `zyme-shell`. | building | 0.12.0 | unranked | `crates/zyme-shell/`, `core/shell.md` |
| Desktop | The wallpaper, following Settings ▸ Background (Zyme's own picture, a picture fitted Fill/Fit/Centre/Tile, or a colour), and its icons: Files' launcher, the Trash, then `~/Desktop`, on a snapping grid. Drag, band select, menus, rename, the shared file clipboard; drops from other programs and drags out on `--panels`. | building | 0.12.0 | unranked | `crates/zyme-shell/`, `core/shell.md` |
| File browser | `zyme-files`: Zyme's own way to browse, open and choose files, the same on every platform, and since #74 the one app for folders: media grid, inspector (tags, lineage, metadata, Pull, input/output), TAGS and tag views, split view, trash. The pickers behind `zyme_app::pick_file`. Its library half is `zyme-filing` (shared code), which the desktop, Look, Viz and Z link instead of the app. Pull fetches from the server saved in Settings (`pull.server`). | building | 0.23.0 | unranked | `apps/files.md`, `crates/zyme-files/` |
| Settings | `zyme-settings`: the one place for what belongs to the session, a sidebar of areas and a page each, changes applied live. The store, `<config>/zyme/settings.json` (sections keyed by area, unknown fields kept, written whole and renamed in), and the generator `zyme-session` makes the user's `wayfire.ini` with, over the packaged base. Ships Displays (Linux only: each output's resolution, refresh, scale and on/off, a drag-to-arrange layout snapping edge to edge, the primary output; read through `wlr-randr --json`, written as Wayfire `[output:NAME]` sections, risky changes reverting after 15 s without Keep; night light later), Network (Linux only, NetworkManager through `nmcli -t` off the UI thread: wired and Wi-Fi status with the address, a Wi-Fi switch, the networks in range rescanned every 10 s, joining with an inline masked password sent on stdin, forgetting, nmcli's errors in plain words; no VPN or proxy yet; at its foot the Pull server Files' Pull fetches from, saved as `pull.server`, with Reset and Test), Date & Time (Linux only, `timedatectl` off the UI thread: the date and time ticking, the zone, an Automatic time switch with the sync in words, a searchable zone list; a polkit rule lets the session's `sudo` user set the zone and network time without a password), Background (everywhere: Zyme's own, a picture from `~/Zyme` fitted Fill/Fit/Centre/Tile, or a colour from a hex field and swatches, with the recent pictures as thumbnails; the shell's wallpaper follows it live), Sound (Linux only, PipeWire through `wpctl` off the UI thread: outputs and inputs with the default marked, the default's volume and mute, read every 2 s while open), Input (Linux only: an XKB layout from a searchable list of `evdev.lst`'s and its variant, key repeat, pointer speed and natural scrolling, and a touchpad's tap-to-click and natural scrolling where one exists; written as Wayfire `[input]` keys), Windows & keys (Linux only: the session's binds, start menu, close window, Alt+Tab, snap left and right, launching Files, Terminal and Z, and going to or taking a window to each of the five workspaces, each changed by clicking it and pressing the combo, a clash refused and named, bare Ctrl combos warned of, Restore defaults; new windows centred or cascaded) and About. Decided 4 November 2026 ([77]). | building | 0.9.0 | unranked | `crates/zyme-settings/`, `apps/settings.md` |
| Terminal | `zyme-terminal`: Debian's `foot`, with Zyme's colours, type and spacing, under its own app id, in the start menu, with the compositor's title bar (`[csd] preferred=server`). Not built in-house; Linux only. | building | 0.1.2 | unranked | `build/meta/zyme-terminal/` |
| Text editor | Debian's `mousepad`, packaged, not built (#184): in `zyme-desktop`'s depends, with its start-menu entry (`Tx`); the session's default for text. Dark in Zyme's fonts (a `Zyme` GTK theme on Adwaita-dark, GTK settings, gsettings defaults: JetBrains Mono in the editor) under the compositor's title bar. The contained world uses the platform's editor. | building | — | unranked | `build/meta/zyme-desktop/` |
| Shutdown ritual | The machine's own way of ending a session, distinct from quitting. The plain Power off and Restart ship in the start menu ([151]); a ritual can wrap them. | idea | — | unranked | `core/shell.md` |
| Contained-world host | The full-screen macOS/Windows app that runs the shell and hosts the sub-apps. How the sub-apps run inside it is open (`CONTEXT.md` §8). | idea | — | unranked | — |

## Apps

| Component | What it is | Constraint | Status | Version | Priority | Lives in |
|---|---|---|---|---|---|---|
| Brush designer | `zyme-brush-designer`: builds brush masks from noise, image and shape sources through a linear stack of operations, rendered in wgpu compute passes off-screen and saved as `.zb`; `--render` writes a recipe's bundle with no window. Its package ships the starter brushes to `/usr/share/zyme/brushes` ([186]). Any picture Z opens is a source, chosen in Files' picker or dropped on the window, thresholded on arrival, framed by scale and offset and copied into the bundle ([187]). MVP built. | depth | building | 0.3.0 | P1 | `crates/zyme-brush-designer/`, `core/brush-format.md` |
| Promise | `zyme-promise`: collage with no undo. Pictures drop in blind from its input folder as layers, worked with blur, noise, erase, smudge, warp and five blend modes; each tool has a stroke budget per composition. Writes `.zyme` with lineage. On `zyme-canvas` since #108. *Parked 24 October 2026, to be thinned to its opinion on the canvas.* | other | parked | 0.12.3 | P1 | `apps/promise.md`, `crates/zyme-promise/` |
| Z | `zyme-z`: Zyme's Photoshop, for collage. The daily workstation for blurring, smudging and melding images in layers, with selections, masks (a greyscale Brush paints them), transforms, adjust and adjustment layers, any time, its revealing brushes' tips picked from the Brush Designer's masks; no drawing tools. The master canvas: derivations are separate apps on `zyme-canvas`, each adding a limit. | depth | building | 0.47.0 | P1 | `apps/z.md`, `core/performance.md`, `crates/zyme-z/` |
| Shotgun | `zyme-shotgun`: blasts a picture into material: square "bullet holes" laid over it (aimed, rerolled), each crop exported as a PNG into its output folder, recording its source in `derived`. | chance | building | 0.3.0 | unranked | `apps/shotgun.md`, `crates/zyme-shotgun/` |
| Matte | `zyme-matte`: cuts the subject out of a picture on the device ([80]). A library Z calls (`Matte::open`, `Matte::mask`, `cut`) and a headless `zyme-matte --run <file\|folder> [--out <folder> \| --library <name>] [--mask] [--no-trim]`, Relay's `--run` contract: trimmed PNGs with alpha into `--out`, a cutout library (`~/Zyme/cutouts/<name>`) or its `io.json` output, each recording its source in `derived`. U²-Net's `u2netp` (Apache-2.0, 4.6 MB ONNX) on the CPU through `tract`; the weights download on first use into `<cache>/zyme/matte`, checked against a pinned SHA-256. | other | building | 0.3.0 | unranked | `crates/zyme-matte/` |
| Look | `zyme-look`: one picture, its folder a key away. Opens in a window from Files (with Files' order) and as the session's default for pictures; F for fullscreen, zoom and pan. | other | building | 0.1.2 | unranked | `apps/look.md`, `crates/zyme-look/` |
| Viz | `zyme-viz`: a reference board beside Z. Pictures dropped, pasted or imported onto one board with no edge, moved, scaled, turned and flipped, saved as a `.zyme` with each picture's transform and the board's background and grid. | other | building | 0.2.0 | unranked | `apps/viz.md`, `crates/zyme-viz/` |
| Connections | `zyme-connections`: every app's input and output folders (`io.json`) as a view-only node graph, laid out then placed by hand. | other | building | 0.1.2 | P3 | `apps/connections.md`, `crates/zyme-connections/` |
| Texture engine | Paper substrates from modulated noise seeded with real scans. | depth | idea | — | P2 | `CONTEXT.md` §5 |
| Time-based collage tool | Collage under a clock. | time | idea | — | P3 | — |
| Social time-attack | Shared deck, shared clock, star voting. Single-player first. | social | idea | — | P3 | `CONTEXT.md` §4.8 |
| The Composter | The recycle bin as a creative app: trashed files blend into each other. | chance | idea | — | unranked | `CONTEXT.md` §5 |
| Zyme (desktop) | Card-deck collage. Electron, migrating to Tauri later. | chance | external | — | P1 | own repo |
| Zyme (iOS) | Mobile pull-and-commit sketching. | time | external | — | P2 | own repo |

## Distro

| Component | What it is | Status | Version | Priority | Lives in |
|---|---|---|---|---|---|
| Package build | `zbuild`: every packaged crate and `build/meta/` package into a `.deb` in a Debian trixie container, published as a flat apt repo in `dist/repo`. | building | — | — | `build/`, `core/distro.md` |
| VM preview loop | `zvm`: a QEMU/KVM Debian baseline for checking things as Zyme OS. | building | — | — | `vm/` |
| Smoke test | `zyme-hello`: lists the GPUs wgpu can see; with `--window`, the first app the start menu launched, and the `ZMenuBar` demo. | building | 0.4.0 | — | `crates/zyme-hello/` |
| Metapackage | `zyme-desktop`: the **core** tier, pulling in the session, the shell, the core apps, Settings, the terminal and the text editor, the network clock (systemd-timesyncd), and mousepad's look (GTK theme, settings, gsettings defaults). The ISO installs this and `zyme-tools`. | building | 0.7.0 | unranked | `build/meta/zyme-desktop/`, `core/distro.md` |
| Command-line tools | `zyme-tools`: a metapackage of image tools (ffmpeg, ImageMagick, exiftool, pngquant, vips), a nicer terminal (zoxide, btop, fzf, ripgrep, fd, bat, jq) and fetching (yt-dlp, gallery-dl, rsync, git, curl), with an interactive-bash set-up (`z`, fzf bindings, `fd`/`bat` names). In the live ISO, not a dependency of `zyme-desktop`. | building | 0.1.0 | unranked | `build/meta/zyme-tools/`, `core/distro.md` |
| Installer | `zyme-installer`: Calamares on the live ISO only ("Install Zyme OS" in the start menu, run as root through sudo): Erase disk or Manual, ext4, an optional LUKS root, shim and signed GRUB for Secure Boot, no users page; the installed system gets `user` with tty1 autologin, hostname `zyme`, and loses Calamares and the live packages. Zyme's settings and branding, apart from Debian's `/etc/calamares`. | building | 0.1.0 | unranked | `build/meta/zyme-installer/`, `core/distro.md` |
| Extras | GPU- or ONNX-heavy Zyme apps and third-party apps (Blender), offered at first install on machines that can run them. Never a dependency of the core. | idea | — | unranked | `CONTEXT.md` §4.2 |
| arm64 / Raspberry Pi image | arm64 packages and a UEFI-only arm64 live ISO are built (`ZARCH=arm64 build/zbuild iso`, #90). The Pi's SD-card image is still to do. | building | — | unranked | `build/zbuild`, `core/distro.md` |
| Preseeded install | An installer that doesn't ask questions. | idea | — | unranked | `core/distro.md` |
| ISO recipe | `live-build` recipe; `build/zbuild iso` produces `dist/zyme-os-DATE-amd64.iso` (`-arm64.iso` with `ZARCH=arm64`). Boots to the session in the VM. | building | — | unranked | `build/live/`, `core/distro.md` |
| Scan and print support | SANE and CUPS. Smoke-test them on real hardware (`CONTEXT.md` §8). | idea | — | unranked | — |

## Material and network

| Component | What it is | Status | Version | Priority | Lives in |
|---|---|---|---|---|---|
| Recursion server | Makes about one image a minute; source material for everything. Files' Pull fetches from it by hand. | external | — | — | studio server |
| Public repository server | A big public pile of media; no pairing needed. | idea | — | unranked | — |
| Matchmaking service | A stateless list of open social rounds. | idea | — | unranked | — |

## Parked

| Component | What it is | Lives in |
|---|---|---|
| Personality engine | Authored characters that run the apps (`CONTEXT.md` §4.9). | — |
| Constraint packs | Historical rule sets, e.g. a Vera Molnár deck. | — |

## Retired

- **Library** (`zyme-library`): merged into Files on 23 October 2026, removed in #74. `archive/library.md`.
- **The Pool** (`zyme-pool`): retired 22 October 2026, removed in #50; its random draw lives on in `zyme-io`. `archive/pool.md`.
- **Sync client**: folded into the Pool on 14 October 2026, retired with it. `archive/pool.md`.
