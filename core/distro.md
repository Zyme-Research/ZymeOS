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

- **The ISO is built with `live-build`** from `build/live/` (`auto/config` plus `config/` overlays), via `build/zbuild iso`, inside the trixie build container. *Debian's own tool for live images, with a plain-file recipe.* Zyme `.deb`s from `dist/repo` are copied into `config/packages.chroot` for each build.
- **Recommends are installed** (`--apt-recommends true`), as on a netinst install. *Without them the live user, D-Bus and logind silently go missing. They cost ~30 MB.*
- **Boot menus time out after 3 s.** The stock GRUB (UEFI) and isolinux (BIOS) templates live in `build/live/config/bootloaders/`. *Old studio hardware may only boot BIOS, so both are kept.*
- **No password SSH on the live system** (live-config's default). Test through the console.
- **The Rust toolchain is pinned** in `rust-toolchain.toml` to the host's version, so native and container builds use the same compiler.
- **The preview VM is QEMU/KVM** (`vm/zvm`): UEFI, virtio, virgl graphics, host port 2222 → guest SSH, and the repo shared over 9p at `/mnt/zyme`. *Already on the host, scriptable, and has virgl.*
- **The VM tests integration, not performance.** virgl gives OpenGL 4.2 / GLES 3.2 with compute, so wgpu runs its **GL backend** in the guest. Performance on modest hardware is judged on **real old hardware booting from USB**.
- **GPU passthrough needs a second GPU.** The dev host's only GPU drives its display.
- **The dev repo is unsigned** (`Trusted: yes` in the guest). Fine for development. A public repo must be signed.
- **Packages state their runtime-loaded libraries.** wgpu `dlopen`s EGL and Vulkan, so `cargo-deb`'s `$auto` can't see them. Each graphical app lists `libegl1, libvulkan1, mesa-vulkan-drivers, libgl1-mesa-dri` explicitly.

## 3. Leaning

- **Rootless Podman + `cargo-deb`** for builds, rather than `sbuild`/`pbuilder`. *Pure Rust crates don't need Debian source packages, and Podman needs no daemon.* Revisit if packages ever go to Debian proper.
- **Package split:**
  - one `.deb` per app (`zyme-<slug>`);
  - `zyme-session`: compositor config and defaults;
  - the shell's packages;
  - `zyme-desktop`: an empty metapackage depending on all of the above plus Blender and SANE/CUPS. *The ISO recipe then only names one package.*

## 4. Open questions

- **Wayfire or River?** *Now that Zyme draws its own shell (`CONTEXT.md` §4.2), the compositor only needs to manage windows, support `wlr-layer-shell`, and stay out of the way. Try both in the VM before deciding.*
- **Repository hosting and signing.** Where the public repo lives, and where its signing key is kept.
- **Preseed scope.** How many installer questions remain (disk, user, Wi-Fi)?
- **Kernel and Mesa from backports?** Only if a real target machine needs it. *The target is modest hardware.*

## 5. Ideas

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

**Done 13 October 2026.** The 934 MB ISO boots unattended in 7.6 s and `zyme-hello` sees the GPU through virgl. Next: the session (compositor + shell) as packages, the `zyme-desktop` metapackage, and a first boot on real hardware from USB.

## 8. Connects to

- **shell:** the session and shell packages are the distro's main payload (`components.md`, Shell).
- **design-system:** the session's look.
- **file-format:** file associations for `.zyme` in the session.
- **recursion-server:** the optional bundled server for single-machine setups with a GPU (`CONTEXT.md` §4.7).
- `vm/README.md` and `build/zbuild` for the operational detail.
