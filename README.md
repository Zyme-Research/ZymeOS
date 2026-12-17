# Zyme OS

Zyme OS is an opinionated Linux distribution, derived from Debian, whose whole purpose is making images. It is a dedicated machine, the kind you cobble together from old hardware and keep in the studio next to the scanner, not a general-purpose computer with art software installed. The working method is reductive collage: you start from source material and erase, blur, smudge, cut, blend, threshold and recombine it. It also ships as a "contained world", a single macOS and Windows app that shows its own faux operating system.

![The Zyme OS desktop in the Tight bevel look: the workspaces and the clock on the top bar, Files and Trash on the desktop, the logo in the middle and the taskbar below](screenshots/desktop.png)

![Brushes open on the desktop, with a soft round brush in its preview](screenshots/brushes.png)

The apps are Rust and Slint, one crate per app under `crates/`, all sharing the `zyme-app` runtime. The project is built by one author with agents, and it is early: expect rough edges and a lot of change before 1.0.

## Install

Zyme OS comes as a live ISO (amd64 only for now) that can install itself to a disk.

1. Download the newest `.iso` and its `SHA256SUMS` from this repository's [Releases](../../releases), and check the download:

   ```sh
   sha256sum -c SHA256SUMS
   ```

2. Write it to a USB stick of 2 GB or more. This erases the stick. Replace `/dev/sdX` with the stick's device (`lsblk` lists them):

   ```sh
   sudo dd if=zyme-os-YYYYMMDD-amd64.iso of=/dev/sdX bs=4M status=progress conv=fsync
   ```

3. Boot the machine from the stick. It starts the live desktop with no login.
4. To keep it, press Super+Space, choose **Install Zyme OS** and follow the pages. **Erase disk** is the default and wipes the whole disk you pick.

The live desktop works without installing, but nothing you make survives a restart.

## Boot it in a VM

The ISO boots in QEMU with KVM. The virtual machine needs 3D acceleration: without it the desktop appears, but Zyme's apps don't open.

```sh
qemu-system-x86_64 \
  -machine q35,accel=kvm -cpu host -smp 4 -m 8G \
  -bios /usr/share/edk2/x64/OVMF.4m.fd \
  -device virtio-vga-gl -display gtk,gl=on \
  -device qemu-xhci -device usb-tablet \
  -cdrom zyme-os-YYYYMMDD-amd64.iso
```

The `-bios` path is Arch's; on Debian and Ubuntu the UEFI firmware is `/usr/share/ovmf/OVMF.fd` (package `ovmf`).

From a checkout, `vm/zvm live PATH` runs the same machine, and `vm/zvm bare` boots the ISO beside a blank disk to try the installer. `vm/README.md` has the host setup and the rest.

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

Zyme OS is free software under the GNU General Public License, version 3 or later (GPL-3.0-or-later). The full text is in `LICENSE`. Bundled fonts, models and other assets that are not the project's own are listed with their licences in `THIRD-PARTY.md`.
