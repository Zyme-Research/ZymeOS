# Zyme OS

An opinionated Debian-derived Linux distribution for making images, which also ships as a "contained world" app on macOS and Windows.

## Read first

- **`CONTEXT.md`**: the master map. Principles (§2), every decision and its status (§4), the decision queue (§8) and the repo conventions (§10).
- **`components.md`**: the build registry. Every component, its status and priority, and where it lives. Check it before starting work on a piece, and update it when a status changes.

## Rules that matter most

- Decisions carry tags: **[decided]**, **[leaning]**, **[open]**, **[idea]**. If something contradicts a [decided] item, say so before changing anything.
- **Portability rule:** apps never touch Wayland or X directly. They write against Slint, Qt or wgpu and must run on Linux, macOS and Windows. *Revised 3 November 2026 ([97], [115]):* every app runs on Slint's Qt backend through `zyme_app::init` (winit + femtovg-wgpu only as the fallback where Qt can't start), so every app can take and give drags between programs. GPU work, where wanted, runs on its own wgpu device off-screen and hands Slint an image (the brush designer's pattern); re-check winit's drag and drop at each Slint bump (`CONTEXT.md` §4.5, `core/drag-and-drop.md`).
- Simplest viable MVP first. Explain the *why* of architecture, not just the code.
- Don't pre-create empty files or folders. A component gets its folder when work on it starts.
- **Issues:** the work queue is GitHub issues (`CONTEXT.md` §10, "Issues"). Each carries a scope (`small`, `large`, `rumination`), a priority (`p1` = others depend on it, `p5` = nice to have) and a status (`proposed`, `approved`, `experiment`); only the author promotes `proposed`. Every issue that changes the repo lands through a PR that passes CI (`.github/workflows/check.yml`), `small` on a `fix/NN-…` branch and `large` on `feature/NN-…`; `rumination` is a conversation that spawns new issues. Titles carry an order prefix (`[03] …`), dependencies are written `Depends on: [02], [05]`, and each completed issue gets a `WORKLOG.md` entry. `components.md` still records what each component is; when an issue changes a component's status, the same commit updates it.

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
- `WHY-LEDGER.md` (repo root, gitignored) is the author's private devlog source. Periodically (after each completed issue or batch, and after any decision that changes direction) add an entry, newest first, saying what changed and, just as much, *why*: what was wrong before, what pushed the decision, and what was given up. Follow the format at the top of the file.
