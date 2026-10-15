# Zyme OS

An opinionated Debian-derived Linux distribution for making images, which also ships as a "contained world" app on macOS and Windows.

## Read first

- **`CONTEXT.md`**: the master map. Principles (§2), every decision and its status (§4), the decision queue (§8) and the repo conventions (§10).
- **`components.md`**: the build registry. Every component, its status and priority, and where it lives. Check it before starting work on a piece, and update it when a status changes.

## Rules that matter most

- Decisions carry tags: **[decided]**, **[leaning]**, **[open]**, **[idea]**. If something contradicts a [decided] item, say so before changing anything.
- **Portability rule:** apps never touch Wayland or X directly. They write against wgpu (or Qt as the fallback) and must run on Linux, macOS and Windows.
- Simplest viable MVP first. Explain the *why* of architecture, not just the code.
- Don't pre-create empty files or folders. A component gets its folder when work on it starts.

## Repo layout

- `crates/`: the Cargo workspace (`members = ["crates/*"]`). One crate per component, named `zyme-<slug>`. Every directory here must contain a `Cargo.toml`. Every app links `zyme-app` (the desktop language, `@zyme` in .slint). Start a new app with `build/zbuild new <slug>`, which copies `build/template/`.
- `build/`: `zbuild` builds every packaged crate (and every no-code package in `build/meta/`: metapackages, and config packages like `zyme-terminal`) into a `.deb` in a Debian trixie container and publishes `dist/repo`. `zbuild iso` then builds the live ISO from the `live-build` recipe in `build/live/`.
- `vm/`: `zvm` runs the QEMU Debian baseline. See `vm/README.md`.
- `core/`, `decisions-log.md`: cross-cutting piece files and the dated decision log (`CONTEXT.md` §10). `core/distro.md` covers the baseline, the build and the preview loops.
- `apps/`: per-app piece files. Not in the repo yet.

## Code

- Rust, edition 2024, with the toolchain pinned in `rust-toolchain.toml`.
- Keep Clippy clean. Avoid the escape hatches: scattered `clone`, `unwrap`, bloated types.

- `WORKLOG.md` contains a compact history of completed issues — read the top entries if you need recent context.
