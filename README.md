# Zyme OS

Zyme OS is an opinionated Linux distribution, derived from Debian, whose whole purpose is making images. It is a dedicated machine, the kind you cobble together from old hardware and keep in the studio next to the scanner, not a general-purpose computer with art software installed. The working method is reductive collage: you start from source material and erase, blur, smudge, cut, blend, threshold and recombine it. It also ships as a "contained world", a single macOS and Windows app that shows its own faux operating system.

<!-- screenshot: the desktop under Tight bevel -->

<!-- screenshot: an app open on the desktop -->

The apps are Rust and Slint, one crate per app under `crates/`, all sharing the `zyme-app` runtime. The project is built by one author with agents, and it is early: expect rough edges and a lot of change before 1.0.

## Try it

- **The ISO.** `build/zbuild iso` builds a live image to `dist/` (amd64 only for now). Boot it on a spare machine or in a VM.
- **A VM on your own machine.** `vm/README.md` sets up the QEMU/KVM baseline (Debian 13 "trixie") and loads the built packages into it with `zvm`.

## Build

Packages are built inside a Debian trixie container, so you need Podman or Docker.

```sh
build/zbuild            # build every crate and meta package into .deb files in dist/repo
build/zbuild iso        # build the live ISO
build/zbuild check      # the four lines CI runs: fmt, clippy, tests, cargo deny
```

Day to day, apps are developed natively with `cargo` on the host; the toolchain is pinned in `rust-toolchain.toml`.

## Where the design lives

- `CONTEXT.md`: what Zyme OS is, the principles, and the decisions register.
- `components.md`: every component, its status and version.
- `apps/` and `core/`: one piece file per app and per cross-cutting topic.
- `WORKLOG.md`: a compact history, newest first.
- `CONTRIBUTING.md` and `SECURITY.md`: how to help, and how to report a vulnerability.

## Licence

GPL-3.0-or-later.
