# vm/ — the preview loop

A QEMU/KVM virtual machine running the Debian stable baseline that Zyme OS derives from. This is where we check that things work *as Zyme OS*. Apps are still developed natively on the host (see the portability rule in `CONTEXT.md` §2).

## Host setup (Arch, once)

```sh
sudo pacman -S --needed qemu-desktop   # adds the gtk/GL display, virtio-gpu, qemu-img, pipewire audio
sudo pacman -S --needed socat imagemagick   # zvm screenshot: the QEMU monitor socket, PPM to PNG
```

## The baseline

- **Debian 13.7 "trixie"** netinst, amd64. It sits in `images/` (gitignored), and its checksum and the GPG signature on `SHA256SUMS` were both verified.
- UEFI boot (OVMF), virtio disk, net, and GPU with virgl GL, so a Wayland compositor and wgpu's GL backend work in the guest.
- The GTK display runs with `show-cursor=off`: the guest draws its own pointer (`zyme-session` sets `WLR_NO_HARDWARE_CURSORS` on virtio-gpu), so the host's pointer over the window would be a second one a little apart.
- Host port `2222` forwards to the guest's SSH.
- This repo is shared into the guest as the 9p tag `zyme`.

### Installing it

```sh
./zvm install
```

In the installer:

1. Pick **Install** (not the graphical installer; it's quicker).
2. Hostname `zyme`. Leave the root password **empty**, which makes the user a sudoer. Create the user **`zyme`**.
3. Partitioning: guided, entire disk, all files in one partition.
4. At **Software selection**, *untick* "Debian desktop environment" and GNOME, and tick only **SSH server** and **standard system utilities**.

   *This is the baseline: bare Debian, no desktop. Zyme OS adds its own session on top, so we never inherit a desktop environment we'd have to strip back out.*
5. When it finishes, close the window, then:

```sh
./zvm run
./zvm snapshot baseline     # with the VM shut down: a clean point to return to
```

### Inside the guest

Mount the repo:

```sh
sudo mkdir -p /mnt/zyme
echo 'zyme /mnt/zyme 9p trans=virtio,version=9p2000.L,msize=262144,nofail 0 0' | sudo tee -a /etc/fstab
sudo mount -a
```

## Graphics (measured 2026-10-13, RTX 3090 Ti host, nvidia-open 610.57)

- **Default (virgl):** OpenGL 4.2 core and GLES 3.2 with compute shaders, rendered on the host GPU. glmark2 at 1080p, off-screen, scores **2619**. 2D image work (texturing, convolution, blur) runs at 900–4400 fps. The slow path is CPU→GPU buffer uploads (~500 fps). wgpu in the guest uses its GL backend.
- **`ZVM_VENUS=1`:** Vulkan 1.3 shows up on the host GPU, but rendering aborts when it imports memory (`vkAllocateMemory resulted in CS error`). This is the NVIDIA proprietary driver's known weak spot. Not usable for now. GL still works in this mode.

## Getting apps into the VM

```sh
../build/zbuild          # build every crate into a .deb inside Debian trixie → dist/repo
../build/zbuild serve    # serve dist/repo on :8000 (leave running)
./zvm ssh 'sudo apt update && sudo apt upgrade'   # or: sudo apt install <package>
```

The guest has `/etc/apt/sources.list.d/zyme.sources` pointing at `http://10.0.2.2:8000/` (QEMU's address for the host). It's unsigned and marked `Trusted: yes`, which is fine for development. A public repo gets a signing key.

Every `zbuild` is a dev build, versioned `<crate version>~git<commits>.<sha>` (plus `.dirty<time>` with uncommitted changes), so `apt upgrade` sees each one without a `Cargo.toml` bump. `ZBUILD_RELEASE=1` builds `<crate version>-1`, which sorts *above* every dev build of that version: after one, apt keeps it until the crate's version moves. The `.deb`s built before #236 are such builds, so a guest that has them moves to dev builds once: on the host `rm dist/repo/*-1_*.deb` and `zbuild`, then in the guest

```sh
sudo apt update
for p in $(dpkg-query -W -f '${Package}\n' 'zyme-*'); do
  v="$(apt-cache madison "$p" | awk 'NR == 1 { print $3 }')"   # the repo's newest
  [ -n "$v" ] && echo "$p=$v"
done | xargs sudo apt install -y --allow-downgrades
```

## Booting a Zyme ISO

```sh
../build/zbuild iso       # → dist/zyme-os-YYYYMMDD-amd64.iso
./zvm live                # boots the amd64 one built last with no disk, fresh UEFI vars; ssh on 2223
```

With no ISO named, `zvm live` and `zvm bare` take the amd64 ISO in `dist/` modified last and print its name (`zvm: booting dist/…`); `./zvm live PATH` boots that one. *Not the last by name: off `master` an ISO's name ends in a branch slug, which sorts after the date, and differently in each locale.*

The live system auto-logs in as `user` on tty1, which starts the Zyme session (Wayfire + the shell). For a shell, switch to tty2 (`sendkey ctrl-alt-f2`, user `user`, password `live`); the session's log is `~/.local/state/zyme/session.log`. SSH only accepts keys (live-config refuses passwords, because every live image shares the password "live"). To test without a keyboard:

- `ZVM_GL=0 ./zvm live`, then `./zvm screenshot live` to see the screen. Screenshots fail with "no surface" while virgl GL is active. Without GL, Slint app windows (not the shell) fail to open: there's no GPU adapter at all, only CPU ones, and Wayfire renders on llvmpipe.
- Without GL, `screendump` can show a stale or patchy screen while nothing moves: the compositor has drawn the new frame, but the host's copy of the scanout only gets the changed rectangles of some buffers. Before blaming the shell for a frozen clock or a missing icon, capture the compositor's own output in the guest (`apt install grim`, then `grim` with the session's `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`).
- Type commands over the monitor socket `images/monitor-2223.sock` (QEMU `sendkey`), and have them write results to the repo via `sudo mount -t 9p -o trans=virtio zyme /mnt`.

## Installing a Zyme ISO to a disk

```sh
ZVM_GL=0 ./zvm bare       # the amd64 ISO built last beside a blank 32G disk (images/bare.qcow2, made anew); ssh on 2225
ZVM_GL=0 ./zvm bare-run   # afterwards: that disk alone, with the UEFI vars the install wrote; ssh on 2224
```

In the live session, Super+Space, "Install Zyme OS", and go through Calamares (`core/distro.md`, "Installing to disk"). `zvm screenshot bare` sees the install, `zvm screenshot bare-run` the installed machine; `ZVM_HEADLESS=1` keeps the window off the host's screen. The installed `user` has no password, so there's no SSH or tty2 login until `sudo passwd user` in its terminal (Super+T).

## Everyday use

| | |
|---|---|
| `./zvm run` | boot it |
| `./zvm ssh` | shell in from the host |
| `./zvm snapshot NAME` / `restore NAME` | save or roll back the disk (VM off) |
| `ZVM_GL=0 ./zvm run` | if the GL display misbehaves on the NVIDIA host |
| `./zvm screenshot [live\|bare\|bare-run]` | save the screen to `images/screen.png` |
| `./zvm wake [live\|bare\|bare-run]` | wake a guest put to sleep by the start menu's Sleep (QEMU's `system_wakeup`; S3 is kept on, `core/distro.md`, "Laptop basics") |
| `./zvm bare` / `bare-run` | install an ISO to a blank disk, then boot that disk |
| `ZVM_USB=stick.img ./zvm live` | a raw image plugged in as a USB flash drive (`core/distro.md`, "udisks mounts drives") |
| `./zvm reset` | throw it away and start over |
