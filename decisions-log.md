# Decisions log

*Dated raw conclusions, newest at top. The log is history; piece files are current truth (`CONTEXT.md` §4.13). Each entry gives its tag, its reason, and where it was routed.*

> ⚠️ **Merge pending.** The pre-build `decisions-log.md` (entries up to 25 September 2026) hasn't been brought into the repo yet. This file was started on 13 October with that day's entries only. When the original arrives, append its entries below these, keeping newest first.

---

## 2026-10-13 — the taskbar follows the compositor's windows

- **[decided]** **The taskbar shows every open window's app, from the compositor's window list** (`wlr-foreign-toplevel-management`), not only what the shell launched. One cell per app (grouped by the window's Wayland `app_id`) in order of its first window; the rule marks the app holding focus; a click asks the compositor to focus that app's newest window. *A taskbar that only knew its own children would miss every window opened another way, and couldn't tell which one has focus.* The listener runs on its own Wayland connection and thread, in `toplevels.rs`, the thin Linux platform layer that §4.2 set aside. → `crates/zyme-shell/src/toplevels.rs`
- **[decided]** **An app's `.desktop` file name is its `app_id`.** Each Zyme app sets its window's `app_id` to that name (`slint::set_xdg_app_id`), so the shell matches windows to registry entries and their glyphs. Apps without a Zyme entry still get a cell, with a glyph from their `app_id` (`foot` reads `Fo`). Start-menu and taskbar callbacks now pass this id, not the display name. The shell's own window (`zyme-shell`) is left out.
- **[decided]** **Fallback:** where the protocol is missing (macOS, Windows, X11, GNOME's compositor), the taskbar keeps tracking the processes the shell started, as before. *The contained world has no compositor, so it needs this path anyway.*
- Tested on the Hyprland dev host: cells appeared for windows already open; a window opened outside the shell got its cell and the rule; closing it removed the cell; activating a cell moved compositor focus and the rule followed. **[open]** Clicking the focused app's cell does nothing yet (Windows minimises); there is no close from the taskbar yet; the list covers every workspace.

---

## 2026-10-13 — how the shell finds and starts apps

- **[decided]** **Apps are registered with freedesktop `.desktop` files**, installed by each app's `.deb` into `/usr/share/applications/`. The shell reads the XDG data directories in priority order (`$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`). *It's the Linux standard, so packaging stays boring: one extra asset per app. An app appears in the start menu by being installed.* Only entries with a **`X-Zyme-Glyph`** key (the two-letter taskbar glyph) are listed. *The start menu offers Zyme apps, not every program the host has.* Debug builds also read `crates/*/*.desktop`, so `cargo run` offers apps straight from source. → `crates/zyme-shell/src/apps.rs`
- **[decided]** **The shell starts apps as child processes.** A bare program name is looked up beside the shell's own executable first (`/usr/bin` when installed, `target/debug` in development), then on `PATH`. Each process is reaped on its own thread. When the last process of an app exits, its taskbar cell goes. Focus and window state still need the compositor's window list (`wlr-foreign-toplevel-management`), which is the next step. Support for that protocol is now a requirement in the River vs Wayfire choice.
- **[decided]** **`zyme-hello` is the first launchable app.** `zyme-hello --window` opens its GPU list in a window; plain `zyme-hello` still prints and exits, so the ISO's console boot test is unchanged. Its window uses Slint because that's already in the workspace. *It's a smoke test, not a decision on the apps' toolkit (§8, item 2, stays [open]).*
- **[decided]** The build container installs **`libfontconfig-dev`**. *Slint links fontconfig, so neither `zyme-shell` nor the new `zyme-hello` could be packaged without it. Found the first time `zyme-shell` went through `zbuild`.* → `build/Containerfile`

---

## 2026-10-13 — desktop language v0 and the taskbar

- **[decided]** **The desktop's visual language is "Desktop language v0"**, a page in the Paper file *ZymeOS Desktop Design*. It cherry-picks the atoms of the v1 web-tool spec (page 1 of that file) and restates them for a whole machine. The atoms: two values (ground `#1A1A1A`, ink `#E9E9E3`), one 1px line weight, zero radius, interaction on the border, and one alarm hue (`#A9FF00`). *v1 was written for one dense web tool; the desktop keeps its atoms and leaves its app-specific parts (rails, sliders, the inverted primary action) to the apps.* The shell's `ui/theme.slint` mirrors the page's token section one to one. → `crates/zyme-shell/ui/theme.slint`
- **[decided]** **A full-width taskbar replaces the floating dock**, in the shape of the Windows 10 taskbar. It is 44px tall, with the Zyme logo (recoloured to ink) as the start button at bottom left. The launcher became the **start menu**: it stands on the taskbar at bottom left, with no scrim. The top bar lost its "zyme" menu word. → `components.md`
- **[decided]** **Nothing is pinned.** A taskbar cell exists only while its app runs; it appears when the app is launched from the start menu. **[open]** Whether a user can ever pin an app, and where the bin (the Composter's door) lives now that the dock no longer holds it.
- **[leaning]** **Inter** for UI text and **JetBrains Mono** for glyphs, numbers and the clock. Inter is a default that hasn't been confirmed. Both are **embedded in the shell binary** (OFL; licences in `ui/assets/fonts/`). *The shell then looks the same on Linux, macOS, Windows and the Debian VM, with no font packages to depend on.*

---

## 2026-10-13 — shell UI toolkit

- **[decided]** **The shell (bar, dock, launcher, contained world) is built in Slint.** *Its look-and-feel loop suits a shell: live preview, declarative `.slint` markup, and states and animation built in. Retained mode suits UI that sits mostly idle. egui redraws every frame and tends to look like egui; iced was the other real contender.* Settles the toolkit half of §8 "Contained-world shell". The apps' toolkit (§8, item 2) stays **[open]**. → `CONTEXT.md` §4.2, §8, `components.md`
- **[decided]** Slint renders through **wgpu** (`renderer-femtovg-wgpu`, Slint 1.18), not its default OpenGL FemtoVG. *That keeps the portability rule exactly as written (§4.5). It's the same wgpu 30 that `zyme-hello` uses, and `unstable-wgpu-30` leaves a door open to embedding wgpu canvases later.* → `crates/zyme-shell/Cargo.toml`
- **[decided]** **Licence:** Slint is available under GPLv3, its royalty-free licence (with attribution) or a commercial licence. GPLv3 fits Zyme's GPL-3.0-or-later. **[open]** Revisit for the contained world if that ships as a closed commercial product (Phase 5).
- **[decided]** **Shell work is pulled forward ahead of Phase 1.** *A working desktop to populate is the motivation to build the apps into it.* First form: the whole shell in one ordinary window, which is also the contained world's shape. Each piece is its own Slint component, so a Linux `wlr-layer-shell` mode can later put the bar and dock in their own surfaces. That mode works on the Hyprland dev host as well as on River or Wayfire. → `components.md`

---

## 2026-10-13 — ISO tooling

- **[decided]** **The ISO is built with `live-build`**, not `debos`. *It's Debian's own tool for live images, its recipe is plain files (`auto/config` plus `config/` overlays), and it runs in the same trixie build container.* Resolves the §4.2 / §8 open item. → `core/distro.md`, `CONTEXT.md` §4.2
- **[decided]** **MVP ISO built and booted.** `dist/zyme-os-20261013.iso` is 934 MB. It boots unattended in `zvm live` in 7.6 s, auto-logs in as `zyme` on tty1, and `zyme-hello` sees the host GPU through virgl. The first build takes ~10 min; rebuilds take ~3 min with the bootstrap cache. It builds in **rootless Podman** (`--privileged`), so no sudo is needed. → `core/distro.md`
- **[decided]** **Recommends stay on** (`--apt-recommends true`). *Turning them off silently dropped `user-setup` (no live user, so autologin failed), `dbus` and `libpam-systemd` (no logind, so no GPU access and wgpu fell back to the CPU). Recommends cost only 30 MB, and they match what the netinst baseline installs.* → `build/live/auto/config`
- **[decided]** The boot menus wait 3 s, then boot. *live-build's stock GRUB and isolinux menus wait forever.* The stock `grub-pc` and `isolinux` templates are copied into `build/live/config/bootloaders/` (isolinux binaries kept as symlinks). They're also where boot theming will go.
- **[decided]** The live system keeps live-config's default of **no password SSH**. *Every live image shares the well-known password "live".* Testing goes through the console instead (`zvm screenshot live`, keystrokes over the QEMU monitor, output written to the 9p share).
- **[decided]** The recipe lives in `build/live/`, and `build/zbuild iso` builds it. For now the Zyme `.deb`s go into the image through `config/packages.chroot` (an offline local repo inside the build). The installed system doesn't yet point at a Zyme apt repo, because no public one exists yet. → `core/distro.md`

---

## 2026-10-13 — first build session: VM baseline and the packaging loop

**Baseline**

- **[decided]** The baseline is **Debian 13.7 "trixie"**, amd64 netinst, installed with only *SSH server* and *standard system utilities* and no desktop environment. *Zyme adds its own session and shell (§4.2), so we never inherit a desktop we'd have to strip back out.* The ISO's checksum and the GPG signature on `SHA256SUMS` (Debian CD signing key `DF9B…BE9B`) were both verified. → `core/distro.md`
- **[decided]** The preview VM is **QEMU/KVM** with UEFI (OVMF) and virtio disk, network and GPU, driven by `vm/zvm`. *QEMU, not VirtualBox: it's already on the host, scriptable, and has virgl.* → `core/distro.md`, `vm/README.md`

**How code reaches the OS**

- **[decided]** **Workbench and target are separate.** Apps are developed natively on the Arch host. Anything that ships is compiled inside a Debian trixie container. *Debian stable's "no maintenance" value is about the target machine, not the workbench. The one thing that leaks across is glibc. Measured: an Arch build needs `GLIBC_2.44`, which trixie (2.41) doesn't have; the container build needs only `GLIBC_2.34`.* This refines §4.2 ("only packaging needs Debian") without contradicting it. → `core/distro.md`
- **[decided]** **Three loops:** (1) *develop* with `cargo run` on the host, in seconds; (2) *integrate*: `.deb` → local apt repo → `apt upgrade` in the VM, in minutes; (3) *release*: ISO built from the same repo → fresh boot in QEMU. → `core/distro.md`
- **[decided]** **Repository-first.** The dev VM, and eventually real installs, get Zyme software through an apt repository. The ISO is Debian plus that repository plus a metapackage. *A fix reaches the test VM and a studio machine by the same `apt upgrade`; the dev loop and the distribution mechanism are one thing.* → `core/distro.md`
- **[leaning]** Build tooling is **rootless Podman + `cargo-deb`**, run by `build/zbuild`. *§4.2 named `sbuild`/`pbuilder`; those build Debian source packages, which pure Rust crates don't need yet. Podman needs no daemon and no docker group.* Revisit if we ever submit packages to Debian proper. → `core/distro.md`
- **[decided]** The Rust toolchain is pinned in `rust-toolchain.toml` to the host's version (1.98.1), so native and Debian builds use the same compiler. → `CLAUDE.md`
- **[decided]** The dev repo is unsigned (`Trusted: yes` in the guest's `zyme.sources`). **[open]** A public repo needs a signing key, and where that key lives is undecided. → `core/distro.md`
- **[decided]** **Monorepo.** The new Rust work lives in this repo as a Cargo workspace under `crates/`, alongside the docs. *This was §10's [suggested] default; it's been adopted in practice since `CLAUDE.md` and `components.md` are both built around it.* → `CONTEXT.md` §10

**Graphics in the VM (measured, RTX 3090 Ti host, nvidia-open 610.57)**

- **[decided]** Default VM graphics is **virgl**: OpenGL 4.2 core and GLES 3.2 with compute shaders. glmark2 at 1080p off-screen scores **2619**. 2D image work runs at 900–4400 fps. CPU→GPU buffer uploads are the slow path (~500 fps). *Fine for integration testing. It's not a performance reference.* → `core/distro.md`
- **[decided]** **Venus (Vulkan in the guest) is unusable on this host for now.** The device enumerates, but rendering aborts on memory import. wgpu *prefers* the broken Venus adapter, so app testing runs without it. Kept behind `ZVM_VENUS=1` for retesting after driver updates. → `vm/README.md`
- **[decided]** So in the VM, **wgpu runs on its GL backend**, not Vulkan. *This is a useful proxy for old GPUs with weak Vulkan support, and a blind spot for Vulkan-only bugs, which surface natively on the host.*
- **[decided]** Performance on modest hardware is judged on **real old hardware booting the ISO from USB**, not in the VM. *A virgl VM on a 3090 Ti has a different bottleneck shape from a 2015 integrated GPU.* That's also where the scan-and-print smoke test (§8, item 4) happens.
- **[decided]** GPU passthrough ("comes later", §4.2) **needs a second GPU**. The host's 3090 Ti is its only display GPU. **[idea]** A cheap used older card would serve as both the passthrough card and a modest-hardware stand-in.

**Surfaced, not decided**

- ~~**[suggested]** `live-build` over `debos`.~~ Decided the same day; see below.
- **[open]** Wayfire or River. *The own-shell decision (§4.2) changes the question: the compositor only has to manage windows, support `wlr-layer-shell`, and stay out of the way.* Try both in the VM. → `core/distro.md`
