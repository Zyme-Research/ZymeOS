---
type: core
status: building
priority: unranked
platforms: linux
connects: [shell, design-system, file-format, recursion-server]
updated: 2026-10-13
---

# Distro

## 1. Purpose

Zyme OS on Linux is a **Debian derivative**: stock Debian stable, plus a Zyme apt repository, a metapackage, an opinionated session and Zyme's own shell, delivered as an ISO. *The work is curation and packaging, not systems programming* (`CONTEXT.md` §4.2). This file covers how software gets from the repo into that OS: the baseline, the build, the repository and the preview loops.

## 2. Decided

- **Baseline: Debian 13.7 "trixie"**, amd64 netinst, installed with *SSH server* and *standard system utilities* only. *Zyme brings its own session and shell, so no desktop environment is inherited.*
- **Workbench ≠ target.** Develop natively on any host (Arch, Mac, Windows). Compile everything that ships inside a **Debian trixie container**. *Debian stable's low maintenance is a property of the target. glibc is what leaks: Arch builds need `GLIBC_2.44` and trixie has 2.41, while container builds need only 2.34.*
- **Repository-first.** Zyme software reaches every machine (the dev VM, a studio install, the ISO build) through an apt repository. The ISO is *Debian + Zyme repo + metapackage*. *The dev loop and the update mechanism are the same mechanism.*
- **Three loops, increasing in fidelity:**

  | Loop | What happens | Speed |
  |---|---|---|
  | 1. Develop | `cargo run` on the host | seconds |
  | 2. Integrate | `build/zbuild` → `.deb` in `dist/repo` → `zbuild serve` → `apt upgrade` in the VM | minutes |
  | 3. Release | ISO recipe pulls from the same repo → boot fresh in QEMU | tens of minutes |

- **The ISO is built with `live-build`** from `build/live/` (`auto/config` plus `config/` overlays), via `build/zbuild iso`, inside the trixie build container. *Debian's own tool for live images, with a plain-file recipe.* Zyme `.deb`s from `dist/repo` are copied into `config/packages.chroot` for each build: only the current version of each package the tree still builds (*#74: live-build installs every `.deb` there, so the old versions and retired packages `dist/repo` keeps, `zyme-pool` and `zyme-library`, were landing in the image*).
- **Recommends are installed** (`--apt-recommends true`), as on a netinst install. *Without them the live user, D-Bus and logind silently go missing. They cost ~30 MB.*
- **Boot menus time out after 3 s.** The stock GRUB (UEFI) and isolinux (BIOS) templates live in `build/live/config/bootloaders/`. *Old studio hardware may only boot BIOS, so both are kept.*
- **No password SSH on the live system** (live-config's default). Test through the console.
- ~~**The live ISO carries the build machine's Pool sources.**~~ *Retired 22 October 2026 with the Pool (#50): `zbuild iso` no longer copies `pool.json` and `ZBUILD_POOL_CONFIG` is gone.* `zbuild iso` copies `~/.config/zyme/pool.json` into the live user's `/etc/skel`, so the live session's Pool syncs from them at login. `ZBUILD_POOL_CONFIG` names another file, or `none` for no sources. *Sources are a machine setting, kept out of the repo (`core/pool.md`), but a test ISO wants pictures. An ISO built this way carries those addresses, so don't share it.*
- **The Rust toolchain is pinned** in `rust-toolchain.toml` to the host's version, so native and container builds use the same compiler.
- **The preview VM is QEMU/KVM** (`vm/zvm`): UEFI, virtio, virgl graphics, host port 2222 → guest SSH, and the repo shared over 9p at `/mnt/zyme`. *Already on the host, scriptable, and has virgl.*
- **The VM tests integration, not performance.** virgl gives OpenGL 4.2 / GLES 3.2 with compute, so wgpu runs its **GL backend** in the guest. Performance on modest hardware is judged on **real old hardware booting from USB**.
- **GPU passthrough needs a second GPU.** The dev host's only GPU drives its display.
- **The dev repo is unsigned** (`Trusted: yes` in the guest). Fine for development. A public repo must be signed.
- **The compositor is Wayfire** (trixie's 0.9, `CONTEXT.md` §4.2). *The shell draws everything, so the compositor only manages windows, supports `wlr-layer-shell` and `wlr-foreign-toplevel-management`, and stays out of the way.*
- **Package split:**
  - one `.deb` per app (`zyme-<slug>`), and `zyme-shell`;
  - `zyme-session`: the launcher, Wayfire's config (`/usr/share/zyme-session/wayfire.ini`), a `wayland-sessions` entry and a login hook. It depends on `wayfire` and `zyme-shell`;
  - `zyme-desktop`: a metapackage with no files, depending on the session and the **core** apps (`CONTEXT.md` §4.2). *The ISO recipe names only this package.* It stays light enough for cheap hardware: no Blender, no ML runtimes.
  - extras (GPU- or ONNX-heavy apps, Blender) come later as separate packages offered at first install, never as dependencies of `zyme-desktop`. Packages with no code live in `build/meta/` as file trees, built with `dpkg-deb`; a Rust crate would be an empty program. A metapackage is a bare `DEBIAN/control`; a config package such as `zyme-terminal` (foot, themed) adds the files it installs.
- **The session starts from the console.** Logging in on tty1 runs `zyme-session` (`/etc/profile.d/zyme-session.sh`); the live ISO autologs in there. SSH and the other consoles keep a plain shell, and quitting the session drops back to one. *No display manager to configure, and a broken session never locks you out.* `zyme-session` sets `XDG_CURRENT_DESKTOP=Zyme` and `SLINT_WGPU_CPU=1` (below), logs to `~/.local/state/zyme/session.log`, and becomes Wayfire.
- **Wayfire's config keeps only window management:** autostart (the shell, with wf-shell turned off), the Ctrl+Space binding, foreign-toplevel, decorations, move/resize/place, Alt+Tab, and one workspace. No animations or effects.
- **Slint apps fall back to Mesa's CPU Vulkan driver where OpenGL is the only GPU path** (`SLINT_WGPU_CPU=1` in the session). *Slint's window renderer creates wgpu without the Wayland display connection, which wgpu's OpenGL backend needs, so on the VM's virgl (and GPUs without Vulkan) an app found no adapter and silently drew nothing. Slint also refuses CPU adapters unless this is set. wgpu ranks CPU adapters last, so real Vulkan GPUs still win.* The shell's panels aren't affected: they set up wgpu themselves, display included. *Checked against Slint 1.18.1 (the latest): unchanged. Recheck on each Slint upgrade.*
- **Packages state their runtime-loaded libraries.** wgpu `dlopen`s EGL and Vulkan, so `cargo-deb`'s `$auto` can't see them. Each graphical app lists `libegl1, libvulkan1, mesa-vulkan-drivers, libgl1-mesa-dri` explicitly.

## 3. Leaning

- **Rootless Podman + `cargo-deb`** for builds, rather than `sbuild`/`pbuilder`. *Pure Rust crates don't need Debian source packages, and Podman needs no daemon.* Revisit if packages ever go to Debian proper.
- **SANE and CUPS in `zyme-desktop`.** They're drivers, not apps, and the pass-through principle (scan in, print out) depends on them.

## 4. Open questions

- **A display manager?** The session starts from a console login (`/etc/profile.d`), which suits the live ISO's autologin. An installed system with several users may want a greeter (`greetd` is in trixie); `zyme.desktop` is already in `wayland-sessions/` for one.
- **Window title bars.** Wayfire's `decoration` plugin draws them for apps that ask, with its own font and buttons, which doesn't match the shell. Restyle them in the config, or drop the plugin and let apps draw their own.
- **Restarting the shell.** Wayfire's autostart runs `zyme-shell --panels` once; if the shell crashes, the desktop is gone until the next login.
- **ARM and the Raspberry Pi.** The hardware target includes a Pi 5 (and Pi 4Bs to test on), so packages need arm64 builds and the Pi needs an SD-card image. `zbuild` and `live-build` produce amd64 only today.
- **How extras are offered at first install** (an installer choice, a `zyme-extras` metapackage, or both).
- **Repository hosting and signing.** Where the public repo lives, and where its signing key is kept.
- **Preseed scope.** How many installer questions remain (disk, user, Wi-Fi)?
- **Kernel and Mesa from backports?** Only if a real target machine needs it. *The target is modest hardware.*

## 5. Ideas

- Test the core on a Raspberry Pi 4B: boot time, idle RAM, and whether the shell and Wayfire stay smooth.
- A cheap used older GPU in the dev host's spare slot, serving as both the passthrough card and a modest-hardware stand-in.
- Retest Venus (`ZVM_VENUS=1`) after NVIDIA driver or virglrenderer updates. Vulkan in the guest would remove the GL-only blind spot.
- CI (e.g. GitHub Actions) running the same container recipe, so loop 2 is reproducible off the dev machine.

## 6. Research

Measured on 13 October 2026 (RTX 3090 Ti host, nvidia-open 610.57, QEMU 11.1, guest Mesa 25.0.7):

- **virgl:** glmark2 at 1080p, off-screen, scores **2619**. Texturing 3,600–4,500 fps; convolution ~2,200; multi-pass blur ~900; **buffer uploads ~500** (the slow path, so keep pixels on the GPU).
- **Venus:** a Vulkan 1.3 device enumerates. Rendering aborts with `vkr: failed to import resource … vkAllocateMemory resulted in CS error`. wgpu prefers this adapter, so it's unusable for app testing.
- **MVP ISO:** 934 MB, boots in 7.6 s (2.4 kernel + 5.2 userspace). First build ~10 min, rebuilds ~3 min. Builds rootless (`podman --privileged`); the only side effect is a harmless `/dev/ptmx` warning.
- **QEMU `screendump` returns "no surface" while the guest renders through virgl.** Screenshots need `ZVM_GL=0`.
- Prior art: Debian Live Manual (`live-build`), `debos`, Debian Pure Blends (Debian's own pattern for metapackage-based derivatives).

## 7. MVP

An ISO built with `live-build` in the build container: trixie + the local Zyme repo + `zyme-hello`. It boots in `zvm`, and `zyme-hello` lists a GPU. *That proves loop 3 end to end before any real app or session depends on it.*

**Done 13 October 2026.** The 934 MB ISO boots unattended in 7.6 s and `zyme-hello` sees the GPU through virgl.

**Session, 13 October 2026.** The ISO now installs only `zyme-desktop` (990 MB). It boots straight into Wayfire with the shell's panels, on virgl and on llvmpipe. Tested in `zvm live`: Ctrl+Space opens the start menu, typing filters it, Enter starts `zyme-hello`, its window opens centred with a focused cell on the taskbar, Alt+F4 closes it and the cell goes, Esc closes the menu. Next: a first boot on real hardware from USB.

**Every app, 14 October 2026.** The ISO (1.1 GB) installs `zyme-desktop` 0.1.5:
- **What's in it:** the session, the shell with the Pool folder on its desktop, Files, Library, Promise, Brush Designer, the terminal and `zyme-pool`. It also carries the build machine's Pool sources.
- **Tested in `zvm live`** (`ZVM_GL=0`):
  - It boots to the desktop with the Pool folder.
  - The login sync fetched 50 pictures from the favourites over the VM's network.
  - Library, opened from the start menu, showed them under POOL.
  - Promise imported pictures from the Pool as layers.
- **Not tested:** the double-click on the Pool folder. The QEMU monitor's `mouse_move` didn't reach the guest's pointer, so the guest was driven by keyboard only.
- **Screendumps come out sheared** at the VM's 1261 px width. It's a capture artifact, not what the screen shows.

## 8. Connects to

- **shell:** the session and shell packages are the distro's main payload (`components.md`, Shell).
- **design-system:** the session's look.
- **file-format:** file associations for `.zyme` in the session.
- **recursion-server:** the optional bundled server for single-machine setups with a GPU (`CONTEXT.md` §4.7).
- `vm/README.md` and `build/zbuild` for the operational detail.
