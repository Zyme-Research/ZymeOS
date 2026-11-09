---
type: core
status: building
priority: unranked
platforms: linux
connects: [shell, design-system, file-format, recursion-server]
updated: 2026-11-08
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
- **[decided] arm64 is paused until the 1.0 public release** ([170], #290): builds, ISOs and releases are amd64 only, and the author runs the amd64 ISO emulated in UTM on the Mac (UTM → **Emulate** → x86_64). The recipe below stays in `zbuild`, unused.
- **arm64 too, from the same recipe** (#90). `ZARCH=arm64 build/zbuild` builds every packaged crate in an arm64 trixie container (`podman --platform linux/arm64`, image `zyme-build:trixie-arm64`, target dir `target/debian-arm64`); `ZARCH=arm64 build/zbuild iso` then builds `dist/zyme-os-DATE-arm64.iso` in that container, in its own scratch tree `target/live-arm64`. No switch means amd64, with the names it always had (`zyme-build:trixie`, `target/debian`, `target/live`); its ISO is now `zyme-os-DATE-amd64.iso`. *Steps 1 and 2 of `CONTEXT.md` §8 "The Raspberry Pi image": the first use is a native-speed VM on an Apple Silicon Mac. The Pi's SD-card image is step 3, still open.*
  - **One flat `dist/repo` for both.** A `.deb`'s name carries its architecture (`_amd64`, `_arm64`, `_all`), and `Packages` indexes all of them. `zbuild iso` copies only `_<arch>.deb` and the `_all.deb` meta packages into `packages.chroot`.
  - **Emulated, not cross-compiled.** On an x86 host the arm64 container runs under qemu-user (binfmt `qemu-aarch64`, flags `PF`); on Apple Silicon it's native. *Cross-compiling Rust with Qt and Debian's libraries means a sysroot to keep in step; emulation needs nothing but time, and that's accepted for the MVP.* Cross-compiling is a later optimisation.
  - **`auto/config` reads `ZARCH`** for the per-architecture options: arm64 adds `--architecture arm64 --linux-flavours arm64 --bootloaders grub-efi`; amd64 keeps live-build's defaults. The Containerfile installs each architecture's boot loader tools (`grub-efi-arm64-bin` on arm64; GRUB for both firmwares and isolinux on amd64). The one GRUB template serves both; its x86-only modules (UGA, Bochs and Cirrus video, the PC speaker's start-up beep) are loaded only when `grub_cpu` is x86.
  - **`zvm` stays x86.** `zvm live` boots the newest ISO that isn't `-arm64`; an arm64 ISO is booted by hand (below) or in UTM.
- **Recommends are installed** (`--apt-recommends true`), as on a netinst install. *Without them the live user, D-Bus and logind silently go missing. They cost ~30 MB.*
- **No `aspell` in the image** (`config/archives/no-aspell.pref.chroot`). *Rootless podman can't make device nodes, so the chroot's `/dev/null` is a plain file; `aspell-autobuildhash` (pulled in by mousepad's spell checker, [124]) reads it as its config and fails the build. Enchant uses `hunspell-en-us` instead.*
- **Boot menus time out after 3 s.** The stock GRUB (UEFI) and isolinux (BIOS) templates live in `build/live/config/bootloaders/`. *Old studio hardware may only boot BIOS, so both are kept.* The arm64 ISO boots UEFI only (GRUB): arm64 machines have no BIOS.
- **No password SSH on the live system** (live-config's default). Test through the console.
- **The Rust toolchain is pinned** in `rust-toolchain.toml` to the host's version, so native and container builds use the same compiler.
- **The preview VM is QEMU/KVM** (`vm/zvm`): UEFI, virtio, virgl graphics, host port 2222 → guest SSH, and the repo shared over 9p at `/mnt/zyme`. *Already on the host, scriptable, and has virgl.*
- **The VM tests integration, not performance.** virgl gives OpenGL 4.2 / GLES 3.2 with compute, so wgpu runs its **GL backend** in the guest. Performance on modest hardware is judged on **real old hardware booting from USB**.
- **GPU passthrough needs a second GPU.** The dev host's only GPU drives its display.
- **The dev repo is unsigned** (`Trusted: yes` in the guest). Fine for development. A public repo must be signed.
- **The compositor is Wayfire** (trixie's 0.9, `CONTEXT.md` §4.2). *The shell draws everything, so the compositor only manages windows, supports `wlr-layer-shell` and `wlr-foreign-toplevel-management`, and stays out of the way.*
- **Package split:**
  - one `.deb` per app (`zyme-<slug>`), and `zyme-shell`;
  - `zyme-session`: the launcher, Wayfire's base config (`/usr/share/zyme-session/wayfire.ini`), a `wayland-sessions` entry and a login hook. It depends on `wayfire` and `zyme-shell`;
  - `zyme-desktop`: a metapackage, carrying only the text editor's start-menu entry and mousepad's look (below), depending on the session and the **core** apps (`CONTEXT.md` §4.2). *The ISO recipe names it and `zyme-tools`, nothing else of Zyme's.* It stays light enough for cheap hardware: no Blender, no ML runtimes.
  - `zyme-tools`: a metapackage of command-line tools, plus the shell set-up that makes them pleasant (#218). The live ISO installs it; `zyme-desktop` doesn't depend on it, so the desktop installs without it. *A command line for making images comes with the image, but a person who wants only the desktop isn't made to take ffmpeg and ImageMagick.*
    - **Making images:** `ffmpeg`, `imagemagick` (`magick`, `convert`), `libimage-exiftool-perl` (`exiftool`), `pngquant`, `libvips-tools` (`vips`, `vipsthumbnail`). `oxipng` was asked for but isn't in Debian at all, on any suite, so it's left out.
    - **A nicer terminal:** `zoxide` (`z`), `btop`, `fzf`, `ripgrep` (`rg`), `fd-find` (`fdfind`), `bat` (`batcat`), `jq`.
    - **Fetching:** `yt-dlp`, `gallery-dl`, `rsync`, `git`, `curl`.
    - **The shell set-up** is `/etc/profile.d/zyme-tools.sh`, for interactive bash only: `zoxide init bash`, fzf's key bindings and `**` completion (`fzf --bash`, rather than the example scripts under `/usr/share/doc`, which a trimmed image may drop), and `fd`/`bat` aliased to Debian's `fdfind`/`batcat` unless those names are taken. foot starts a non-login shell, which never reads profile.d, so `/etc/bash_completion.d/zyme-tools` sources the same file: `~/.bashrc` (from `/etc/skel`) loads bash-completion, a dependency, and bash-completion reads that directory. A guard stops a login shell running it twice. *`/etc/bash.bashrc` belongs to `bash` and is left alone.* Root's own `~/.bashrc` doesn't load bash-completion on Debian, so a root shell goes without.
    - **ISO size** (amd64): 1,088 MiB (1.14 GB) before, `zyme-os-20261104-amd64.iso`; after: to be measured on the next ISO build.
  - extras (GPU- or ONNX-heavy apps, Blender) come later as separate packages offered at first install, never as dependencies of `zyme-desktop`. Packages with no code live in `build/meta/` as file trees, built with `dpkg-deb`; a Rust crate would be an empty program. A metapackage is a bare `DEBIAN/control`; a config package such as `zyme-terminal` (foot, themed) adds the files it installs.
- **The session starts from the console.** Logging in on tty1 runs `zyme-session` (`/etc/profile.d/zyme-session.sh`); the live ISO autologs in there, and so does a system installed from it (below). SSH and the other consoles keep a plain shell, and quitting the session drops back to one. *No display manager to configure, and a broken session never locks you out.* `zyme-session` sets `XDG_CURRENT_DESKTOP=Zyme`, `SLINT_WGPU_CPU=1` (below) and `QT_WAYLAND_DISABLE_WINDOWDECORATION=1` (title bars, below), logs to `~/.local/state/zyme/session.log`, makes the user's Wayfire config (below) and becomes Wayfire on it.
- **[decided] Installing to disk** ([171], #292). The live ISO installs itself with **Calamares** (trixie's 3.3.14), so spare laptops become repeatable bare-metal benchmarks. *Calamares is Qt, which the image already has with Wayfire, and it copies the live squashfs to the disk: the installed system is the live one that was tested.* `debian-installer` stays `none` in `auto/config`.
  - **Live only.** `zyme-installer` (`build/meta/zyme-installer/`, a config package) carries Zyme's Calamares settings, branding and launcher, and depends on `calamares` and `calamares-settings-debian`. The live package list names it; `zyme-desktop` doesn't depend on it. The install removes it, Calamares and the live-only packages (`live-boot*`, `live-config*`, `live-tools`) from the target, as Debian's settings do.
  - **Launch:** "Install Zyme OS" in the start menu (glyph `In`), which runs `zyme-installer`: `sudo env QT_QPA_PLATFORM=wayland WAYLAND_DISPLAY=<the socket's full path> calamares -c /usr/share/zyme-installer`. *pkexec needs a polkit agent, which the session hasn't got; the live user's sudo is passwordless.* `-c` makes `/usr/share/zyme-installer` the whole configuration (settings, module configs, branding, and a `qml` link to Calamares' own, which `-c` requires), apart from Debian's `/etc/calamares`. As Debian's launcher does, the live `/etc/fstab` is moved aside while Calamares runs. No GRUB entry and no first-login prompt.
  - **Pages:** welcome, location, keyboard, partitions, summary (with an "Install now?" check), install, finish. **No users page.** The installed system has the one user `user` (in `sudo` and the groups live-config gives the live user), with no password and passwordless sudo (`/etc/sudoers.d/zyme`), hostname `zyme`, and a getty drop-in (`/etc/systemd/system/getty@tty1.service.d/autologin.conf`) logging `user` in on tty1, so the session starts on boot as on the live ISO. `sudo passwd user` gives it a password for SSH or another console. These, the SSH host keys (live-config made them at each boot) and the UEFI removable path are `setup-target`, a `shellprocess` job run in the target after the bootloader. *Calamares' users module needs its page; one short script is simpler than bending it.*
  - **Partitions:** Erase disk (the default) or Manual; ext4 root, no swap; GPT with a 512 MiB EFI system partition at `/boot/efi` on UEFI, MBR on BIOS (Calamares' defaults). *Calamares 3.3.14 has no setting to hide Alongside and Replace:* on an empty disk only Erase and Manual show, but a disk that already has partitions (a laptop with Windows) still gets them. Hiding them means patching Calamares.
  - **Encrypt system**, a checkbox on Erase disk, off by default: LUKS1 over the root, `/boot` inside it, as Debian's settings. GRUB asks for the passphrase (on a US layout, whatever the keyboard page said), and a key file in the initramfs (`luksbootkeyfile`, `keyscript=/bin/cat`, `UMASK=0077`) saves asking twice. `cryptsetup` and `cryptsetup-initramfs` are in the image.
  - **Secure Boot:** `shim-signed`, `grub-efi-amd64-signed` and `efibootmgr` are in the image and Debian's kernel is signed, so Debian's `grub-install` puts shim and the signed GRUB in `EFI/debian` with a boot entry for shim. The id stays `debian`, and GRUB's menu says Debian GNU/Linux: the signed GRUB looks for its config there, and the GRUB packages update `EFI/debian` on upgrades. shim and GRUB also go on the removable path `EFI/BOOT/BOOTX64.EFI` (`grub2/force_efi_extra_removable`), for firmware that forgets boot entries. BIOS machines get `grub-install --target=i386-pc` from `grub-pc-bin`, installed beside `grub-efi-amd64` (`grub-pc` and `grub-efi-amd64` conflict).
  - **The packages it needs** are in the live list, so they stay in the installed system: `grub-efi-amd64`, `grub-pc-bin`, `grub-efi-amd64-signed`, `shim-signed`, `efibootmgr`, `parted`, `dosfstools`, `cryptsetup`, `cryptsetup-initramfs`. The firmware live-build adds (`firmware-iwlwifi` and the rest) is installed too: some test laptops have no Ethernet. NetworkManager's connections from the live session are copied (`networkcfg`), so a Wi-Fi network joined there is known after the reboot.
  - **Branding:** Zyme OS, the shell's logo, the sidebar and pages in the ground `#1a1a1a` and ink `#e9e9e3` with the current page inverted (`stylesheet.qss`), and one plain slide while it installs.
  - **Testing it:** `ZVM_GL=0 zvm bare` boots the newest ISO beside a blank disk; after the install, `zvm bare-run` boots that disk alone with the UEFI variables the install wrote (§7, "Installing to disk").
- **Wayfire runs on a config made per user** ([144], #219). The packaged `wayfire.ini` is the **base**; `zyme-session` makes `$XDG_CONFIG_HOME/zyme/wayfire.ini` from it and `<config>/zyme/settings.json` (Settings' store, `apps/settings.md`) and starts Wayfire with `-c` on that file, or on the base where it can't be made. Wayfire's `[autostart]` starts `zyme-session --follow`, which looks at `settings.json` and the base every 500 ms (one `stat` each) and makes the file again when either changes, writing it only when the text differs, whole and renamed in; it ends when the compositor's socket goes. *Wayfire 0.9 reloads its config by itself:* its default config backend (`src/default-config-backend.cpp`) watches the file's folder with inotify for `IN_CREATE | IN_MOVED_TO` and the file for `IN_CLOSE_WRITE`, and reloads when an event names the file, so a file renamed in applies live (plugins included), and other files in `~/.config/zyme/` (`io.json`, `settings.json`) don't trigger it. A section the settings don't touch is the base's line for line, so a base updated by a package reaches existing users at the next change or login.
- **Wayfire's config keeps only window management:** autostart (the shell, with wf-shell turned off), the session's binds (below), foreign-toplevel, the title bars (below), move/resize/place, Alt+Tab, snapping to halves (below), and one workspace. No animations or effects.
- **Windows float, and snap to halves** ([152], #254). A window dragged by its title bar to the left or right edge of the output shows a preview of that half (ink at 8% inside a 2px line, `[move] preview_*`); released there it fills the half inside the shell's bars, since `grid` tiles to the workarea the bars' exclusive zones leave. Super+Left and Super+Right do the same (`[grid] slot_l`, `slot_r`), so two windows sit side by side. Dragged away (past `snap_off_threshold`, 10 px), a snapped window gets back the size it had: Wayfire keeps that as its last windowed geometry, so nothing in Zyme stores it. Snap triggers within 10 px of an edge (`snap_threshold`, Wayfire's default); `quarter_snap_threshold = 0` keeps quarters to the corner itself. The grid's other binds (Super+Up maximise, Super+Down restore, the keypad's quarters and top/bottom halves) are bound to nothing and its animation is `none`. *Wayfire 0.9's `move` still maximises on a drag to the top edge and takes the bottom half on the bottom edge: its `calc_slot` (`plugins/single_plugins/move.cpp`) has no option for either, so "halves only" holds for the keyboard but not for those two edges. That is kept: Zyme writes no Wayfire plugin of its own ([157], #264). Option names checked against trixie's `grid.xml` and `move.xml` (wayfire 0.9.0-5).*
- **The session's binds** are the base's, and Settings ▸ Windows & keys changes them ([148], #223): the start menu Ctrl+Space (`[command] binding_start`, running `pkill -USR1 -x zyme-shell`), closing a window Alt+F4 (`[core] close_top_view`), Alt+Tab (`[fast-switcher] activate`, with Alt+Shift+Tab back), snapping to the left and right halves Super+Left and Super+Right (`[grid] slot_l`, `slot_r`), and launching Files Super+E, the terminal (foot) Super+T and Z Super+Z (`[command] binding_files`, `binding_terminal`, `binding_z`). *Until [148] the base named no `[fast-switcher]` keys, so Wayfire 0.9's own default held: Alt+Esc, not Alt+Tab (`fast-switcher.xml`).* Keyboard, pointer and touchpad settings come through `[input]` the same way (`apps/settings.md`).
- **One title bar for every window, drawn by Wayfire** (#216, [142]). *Before, the bars came from three places: Qt's light "bradient" frame on Zyme's own apps, GTK's own on mousepad, and Wayfire's `decoration` plugin on the rest, and none of them matched the shell.* `wayfire.ini` is the one place the bar's style lives ([144] builds the user's config on it):
  - **Every client is told "server".** `[core] preferred_decoration_mode = server` answers both protocols: xdg-decoration (Qt, foot) and KDE's server-decoration (GTK 3). `[workarounds] force_preferred_decoration_mode = true` overrules a client that asks for its own frame anyway. Qt draws none (`QT_WAYLAND_DISABLE_WINDOWDECORATION=1`, from `zyme-session`); foot asks for one (`[csd] preferred=server` in `zyme-terminal`'s `foot.ini`); mousepad already leaves it to the window manager (`client-side-decorations=false`, also set by `zyme-desktop`), and its dialogs drop their header bars (`gtk-dialogs-use-header=false`).
  - **The bar is the stock plugin, restyled:** Inter (`fonts-inter`, a `zyme-session` dependency: the apps embed their fonts, Wayfire needs it installed), the focused bar in the ground `#1a1a1a` so it runs into the app beneath, the others washed (`#2b2b2a`, ink at 8%), `title_height = 16`, `border_size = 4`. *Swapping in another decoration plugin was rejected: pixdecor (wayfire-plugins-extra) isn't in trixie, firedecor is there only as MNT Reform's `reform-firedecor`, and the stock one takes the font and colours.*
  - **What Wayfire 0.9's plugin can't take** (checked against trixie's `decoration.xml` and its v0.9.0 source): the title is always white, not ink `#e9e9e3`, and never uppercase or muted; its size is 0.8 of `title_height` (so 16 gives about 13px, `text-base`); the title always sits left after the border, which is where the apps put headings; the buttons (minimize, maximize, close) are its own translucent grey, taking red, green or yellow under the pointer. Closing these gaps means a decoration plugin of our own.
- **mousepad is dark, in Zyme's fonts** (`zyme-desktop`). A small GTK 3 theme, `/usr/share/themes/Zyme/gtk-3.0/gtk.css`, imports Adwaita's dark variant (built into GTK, so no theme package) and sets Zyme's ground, ink, 1px line, zero radius and inverted selection over what mousepad shows. `/etc/xdg/gtk-3.0/settings.ini` names it, with Inter 10; on Wayland GTK reads the theme and fonts from `org.gnome.desktop.interface` instead, so `50_zyme.gschema.override` sets the same there, and mousepad's editor to JetBrains Mono 10.5 (the terminal's size). A person's own GTK settings and gsettings still win. *A system-wide `gtk.css` isn't read by GTK 3 (only the user's is), hence a theme rather than a skel file.* Linux session only: the contained world keeps the host's frames.
- **NetworkManager runs the network** ([146], #221). The live package list names `network-manager` (also a dependency of `zyme-settings`, whose Network page drives it through `nmcli`); `wpasupplicant` and `polkitd` come as its recommends. *Before, the image had no network manager: live-boot's initramfs script (`9990-netbase.sh`) wrote `/etc/network/interfaces` with `lo` plus `allow-hotplug <nic>` / `iface <nic> inet dhcp` for every `eth*`, `en*`, `wlan*` it found, and ifupdown's `networking.service` brought them up with `dhcpcd-base`.* The same script writes only `lo` when the root filesystem has an executable `/usr/sbin/NetworkManager` (and the boot asks for DHCP with no `ethdevice=`, as ours does), and NetworkManager's Debian config (`plugins=ifupdown,keyfile`, `[ifupdown] managed=false`) leaves alone only what that file lists. So nothing fights: ifupdown keeps `lo`, NetworkManager takes every wired and Wi-Fi device and makes its automatic "Wired connection 1" (DHCP) for the wired one. No `conf.d` file, chroot hook or disabled service was needed; `ifupdown` and `dhcpcd-base` stay installed, idle. A netboot or `ip=`/`ethdevice=` boot still gets live-boot's interface lines, as live-boot intends. Debian's polkit rule lets a local active session in `sudo` or `netdev` change system connections, and the live user is in `sudo`, so Settings joins networks without a password prompt. *To be confirmed in the VM on the next ISO: `/etc/network/interfaces` holds `lo` only and `nmcli device` shows the wired device connected.*
- **PipeWire plays the sound** ([147], #222). The live package list names `pipewire-audio` (trixie 1.4.2, amd64 and arm64), which brings `wireplumber` (0.5.8, whose `wpctl` Settings' Sound page runs; also a dependency of `zyme-settings`), `pipewire-pulse` and `pipewire-alsa`, so PulseAudio and ALSA programs play through it. Its user units (`pipewire.socket`, `pipewire-pulse.socket`, `wireplumber.service`) are enabled globally by the packages, so the live user's `systemd --user`, started by logind at the tty1 login, brings them up; WirePlumber's session bus is `dbus-user-session`, its dependency. No chroot hook or config. The VM has an HDA codec on the host's PipeWire (`vm/zvm`). *To be confirmed in the VM on the next ISO: `wpctl status` lists the HDA output as default, and Settings' volume slider moves `wpctl get-volume @DEFAULT_AUDIO_SINK@`.*
- **Slint apps fall back to Mesa's CPU Vulkan driver where OpenGL is the only GPU path** (`SLINT_WGPU_CPU=1` in the session). *Slint's window renderer creates wgpu without the Wayland display connection, which wgpu's OpenGL backend needs, so on the VM's virgl (and GPUs without Vulkan) an app found no adapter and silently drew nothing. Slint also refuses CPU adapters unless this is set. wgpu ranks CPU adapters last, so real Vulkan GPUs still win.* The shell's panels aren't affected: they set up wgpu themselves, display included. *Checked against Slint 1.18.1 (the latest): unchanged. Recheck on each Slint upgrade.*
- **Packages state their runtime-loaded libraries.** wgpu `dlopen`s EGL and Vulkan, so `cargo-deb`'s `$auto` can't see them. Each graphical app lists `libegl1, libvulkan1, mesa-vulkan-drivers, libgl1-mesa-dri` explicitly.

## 3. Leaning

- **Rootless Podman + `cargo-deb`** for builds, rather than `sbuild`/`pbuilder`. *Pure Rust crates don't need Debian source packages, and Podman needs no daemon.* Revisit if packages ever go to Debian proper.
- **SANE and CUPS in `zyme-desktop`.** They're drivers, not apps, and the pass-through principle (scan in, print out) depends on them.

## 4. Open questions

- **A display manager?** The session starts from a console login (`/etc/profile.d`): the live ISO and an installed system both autolog one user, `user`, in on tty1, with no greeter (§2, "Installing to disk"). A greeter (`greetd` is in trixie) would only matter if a machine ever had several people; `zyme.desktop` is already in `wayland-sessions/` for one.
- **Restarting the shell.** Wayfire's autostart runs `zyme-shell --panels` once; if the shell crashes, the desktop is gone until the next login.
- **The Raspberry Pi image.** The hardware target includes a Pi 5 (and Pi 4Bs to test on). arm64 packages and an arm64 live ISO exist since #90; the Pi boots from an SD-card image, not an ISO, and that image isn't built yet.
- **Cross-compiling arm64.** An emulated arm64 build takes about an hour from scratch on the dev host (§6). If that gets in the way, cross-compile from x86 instead.
- **How extras are offered at first install** (an installer choice, a `zyme-extras` metapackage, or both).
- **Repository hosting and signing.** Where the public repo lives, and where its signing key is kept.
- **Kernel and Mesa from backports?** Only if a real target machine needs it. *The target is modest hardware.*

## 5. Ideas

- Test the core on a Raspberry Pi 4B: boot time, idle RAM, and whether the shell and Wayfire stay smooth.
- A cheap used older GPU in the dev host's spare slot, serving as both the passthrough card and a modest-hardware stand-in.
- Retest Venus (`ZVM_VENUS=1`) after NVIDIA driver or virglrenderer updates. Vulkan in the guest would remove the GL-only blind spot.

## 6. Research

Measured on 13 October 2026 (RTX 3090 Ti host, nvidia-open 610.57, QEMU 11.1, guest Mesa 25.0.7):

- **virgl:** glmark2 at 1080p, off-screen, scores **2619**. Texturing 3,600–4,500 fps; convolution ~2,200; multi-pass blur ~900; **buffer uploads ~500** (the slow path, so keep pixels on the GPU).
- **Venus:** a Vulkan 1.3 device enumerates. Rendering aborts with `vkr: failed to import resource … vkAllocateMemory resulted in CS error`. wgpu prefers this adapter, so it's unusable for app testing.
- **MVP ISO:** 934 MB, boots in 7.6 s (2.4 kernel + 5.2 userspace). First build ~10 min, rebuilds ~3 min. Builds rootless (`podman --privileged`); the only side effect is a harmless `/dev/ptmx` warning.
- **QEMU `screendump` returns "no surface" while the guest renders through virgl.** Screenshots need `ZVM_GL=0`.
- Prior art: Debian Live Manual (`live-build`), `debos`, Debian Pure Blends (Debian's own pattern for metapackage-based derivatives).

- **arm64, 23 October 2026** (Ryzen 9 3900X, 24 threads, qemu-user 11.1):
  - From nothing: the arm64 image (rustup, `cargo-deb` built emulated in ~4 min) plus every package, **56 min**. The first crate (Brush Designer, most of the dependency tree) took 17 min, Files (Qt) 12.5 min, Promise 5.5, the shell 4; the others about a minute each. A no-change rebuild takes seconds per crate.
  - `ZARCH=arm64 zbuild iso` with the packages already built: **48 min**, mostly debootstrap and package installs under emulation (amd64: ~7 min). The ISO is 1.1 GB, 465 packages; it differs from amd64's 467 only in microcode and firmware.
  - **Booted under `qemu-system-aarch64 -machine virt`, TCG** (`-cpu max -smp 8 -m 6G`, AAVMF firmware, the ISO on `virtio-scsi`/`scsi-cd`, `-device virtio-gpu-pci`, `usb-kbd` and `usb-tablet`): GRUB, kernel at ~22 s, and the Zyme session about 2.5 min after power-on, the serial console reaching `zyme login:` on `ttyAMA0`. A screendump shows the shell's panels and desktop; Hello and Files (Qt) open from the start menu and draw. Hello sees llvmpipe for both Vulkan (lavapipe) and GL: with no virgl there's no GPU.
  - **With virgl** (`-device virtio-gpu-gl-pci -display egl-headless`, what UTM gives a Linux guest): the guest gets OpenGL 4.2 / GLES 3.2 through virgl (`eglinfo`), and no Vulkan. Wayfire and the shell's panels run on it; Hello and Files open and draw (captured in the guest with `grim`, since screendump has no surface under virgl, as on amd64). Hello lists `Vulkan · llvmpipe` and `Gl · virgl`, so the setup is the amd64 VM's exactly: the panels draw on the GL backend, Slint's windows on lavapipe (`SLINT_WGPU_CPU=1`, §2). **No change to `zyme-app`'s renderer choice was needed.**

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

**Power and snapping, 6 November 2026 ([159], #266).** `zvm live` with the 20261106 ISO (built from 836a281, which has [151] and [152]), run headless with GL so Z's window opens: `zvm live`'s QEMU line with `-display egl-headless`, `-device usb-kbd` and a `-qmp` socket added. Screenshots came from `grim` in the guest over SSH (a throwaway key copied in from tty2 over 9p), keys from the monitor's `sendkey`, and the pointer from QMP's `input-send-event` with absolute axes on the `usb-tablet`. *That's what HMP's relative `mouse_move` couldn't do on 14 October. A title-bar drag only starts if the button is held about a second before the pointer moves, in steps of a few pixels.*
- **Snapping works:** a title-bar drag to the left or right edge shows the half's preview and fills that half between the bars; dragged off, the window gets its old size back; Super+Left and Super+Right snap the focused window, and foot and Z sat side by side.
- **Power off and Restart work** with no windows open (Enter confirms, Esc backs out to the menu) and with Z holding an unsaved piece: Z's Save / Don't save / Cancel sheet appears, and Cancel keeps Z and the machine running. The shell logged that it gave up after 60 s.
- **Found:** after that Cancel, the shell's 60 s wait stays armed. Closing Z by hand within the 60 s (Alt+F4, Don't save) still restarted the machine. Filed as [168] (#278); `core/shell.md` §4.

**Installing to disk, 8 November 2026 ([171], #292).** `zyme-os-20261108-amd64.iso` (1,411 MiB, against 1,324 MiB for 20261107: Calamares, its KDE libraries and the boot packages add about 90 MB), `ZVM_GL=0 ZVM_HEADLESS=1 zvm bare`, driven by the monitor's `sendkey` and `grim` over SSH:
- **Erase disk, UEFI:** "Install Zyme OS" from the start menu opens Calamares on the session, as root; the partition page offers only Erase disk and Manual on the blank disk (Calamares logs it disabling Alongside and Replace for want of an EFI partition). GPT, 512 MiB ESP, ext4 root, no swap; the install took about 2.5 minutes. `zvm bare-run` booted the disk alone through `EFI/debian/shimx64.efi` straight into the Zyme desktop as `user` (groups cdrom, floppy, sudo, audio, dip, video, plugdev, netdev; hostname `zyme`; `sudo -n` works; `ssh` active). `dpkg -l calamares live-boot` finds neither; `firmware-iwlwifi` and `shim-signed` are installed. Removing the live packages took Calamares' KDE and Qt 5 libraries, `user-setup` and `pkexec` with them, and nothing else.
- **Secure Boot:** the same disk under Debian's `OVMF_CODE_4M.secboot.fd` with Microsoft's keys (`OVMF_VARS_4M.ms.fd`, fresh, so no boot entry: it came up from `EFI/BOOT/BOOTX64.EFI`) reached the desktop with `mokutil --sb-state` saying SecureBoot enabled.
- **Encrypt system:** GRUB asked for the passphrase once, then the desktop; `/` is `/dev/mapper/luks-…`, the initrd is `0600`.
- **Seen on the way:** Calamares' `hwclock` job fails (no `hwclock` in the image; harmless). Calamares' taskbar cell reads `Ca`, not `In`: its window doesn't match the entry's `StartupWMClass=calamares`. Switching to tty2 and back once left Wayfire with no input devices until the session was restarted (not reproduced on the first run). Not tried: BIOS, Manual partitioning, real hardware.

**arm64, 23 October 2026 (#90).** `ZARCH=arm64 build/zbuild iso` builds every package and a 1.1 GB UEFI-only ISO, which boots to the Zyme session in an emulated arm64 VM (§6). Not yet booted in UTM on a real Mac.

### Booting the arm64 ISO

On this x86 host, emulated (slow, but enough to check it boots):

```sh
cp /usr/share/AAVMF/AAVMF_VARS.fd /tmp/vars.fd
qemu-system-aarch64 -machine virt -accel tcg,thread=multi -cpu max -smp 8 -m 6G \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/AAVMF/AAVMF_CODE.fd \
  -drive if=pflash,format=raw,file=/tmp/vars.fd \
  -device virtio-scsi-pci -drive file=dist/zyme-os-DATE-arm64.iso,media=cdrom,if=none,id=cd -device scsi-cd,drive=cd \
  -device virtio-gpu-pci -display gtk -device qemu-xhci -device usb-kbd -device usb-tablet \
  -nic user,model=virtio-net-pci -serial stdio
```

`-device virtio-gpu-gl-pci -display gtk,gl=on` gives the guest virgl, as UTM does. The serial console has a getty (user `user`, password `live`).

In **UTM on an Apple Silicon Mac**, at native speed:

1. **Create a New Virtual Machine → Virtualize → Linux.** Not *Emulate*: Virtualize runs arm64 guests natively.
2. **Boot ISO Image:** `zyme-os-DATE-arm64.iso`. Leave *Use Apple Virtualization* **off**, so UTM uses QEMU, which has virgl. Apple's framework has no GL for Linux guests.
3. **Hardware:** 4 or more CPU cores, 8 GB of memory. Leave *Enable display output* and *Enable hardware OpenGL acceleration* on.
4. **Storage:** any size. The live system doesn't touch the disk; delete the drive in the VM's settings if you like.
5. Save, then in the VM's settings check **Display → Emulated Display Card: `virtio-gpu-gl-pci`** (GPU supported) and **System → UEFI boot** on (the defaults for a Linux guest).
6. Start it. GRUB boots the live system after 3 s, and tty1 auto-logs in to the Zyme session.

The guest sees OpenGL through virgl and no Vulkan, which is how the session is set up to run (§6). *These settings follow UTM's Linux defaults and the emulated virgl test above; they haven't been tried on the M2 Max yet. Record what differs here.*

### CI

*28 October 2026 (#142); one run per merge since #236.* `.github/workflows/check.yml` runs on every PR, on GitHub's `ubuntu-24.04` runner, and not on the push to `master`: branch protection requires `fmt, clippy, test` and `cargo deny` to pass on a branch that is up to date with `master`, so the merge commit is the tree the PR run tested. A daily scheduled run on `master` keeps the Rust and apt caches in `master`'s scope, the only one other PRs can restore from. *It checks `/execute`'s merges first and contributors' PRs later (`decisions-log.md`, 2026-10-28). Moving a job to another runner (Blacksmith, say) changes only its `runs-on`.*

- **`fmt, clippy, test`:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`. **`cargo deny`**, in parallel: `cargo deny check bans licenses sources` against `deny.toml` (licences compatible with GPL-3.0, bans, sources).
- **Advisories are off the PR path:** `.github/workflows/advisories.yml` runs `cargo deny check advisories` daily on `master` and, when it fails, opens a `proposed`, `small`, `p2` issue titled with the next free `[NN]` and quoting cargo-deny, or comments on its earlier one while that is open. *Both of CI's real failures before #236 were advisories aging onto unrelated PRs.*
- **Guard rails** (`.github/workflows/guard.yml`, `.github/guard.py`, no Rust toolchain, seconds): the PR body names `Closes #N`, the top `WORKLOG.md` entry mentions that `#N`, and every version in `components.md` equals its crate's `Cargo.toml` (or its `build/meta` package's `DEBIAN/control`); a PR over 1500 added lines on a `small` issue gets a warning annotation. Editing the PR body re-runs the guard alone.
- **To reproduce a failure, run `build/zbuild check`:** the same four lines, in CI's order (`--fix` runs `cargo fmt` and `cargo clippy --fix` first). For `cargo deny`, install it first with `cargo install --locked cargo-deny`.
- **Formatting is `rustfmt.toml`'s:** 120 columns, `use_small_heuristics = "Max"`. The one-time reformat is in `.git-blame-ignore-revs`; run `git config blame.ignoreRevsFile .git-blame-ignore-revs` once so local `git blame` skips it too.
- **No debug info in CI** (`CARGO_PROFILE_{DEV,TEST}_DEBUG=0`). With it, the test binaries, each linking Slint, wgpu and Qt, filled the runner's ~14 GB disk and `rust-lld` died with SIGBUS. Without it, `target/` is 2.8 GB. Local builds keep line tables only (`[profile.dev]` in the root `Cargo.toml`), so backtraces name file and line; `CARGO_PROFILE_DEV_DEBUG=2` brings full debug info back for a debugger session.
- **The local cache:** `zbuild sweep` drops `target/` artefacts older than 7 days (`cargo sweep`) and any `target/` directory the build doesn't make; `zbuild prune` keeps the newest two ISOs and the newest `.deb` of each package in `dist/repo`.
- **Times:** cold (no cache), 34 min (Clippy 13.75, tests 17.5, mostly compiling); warm (cache restored, nothing changed in the dependencies), about 4 min (Clippy 40 s, tests 2 min). `cargo deny` takes under a minute. *Clippy and the tests compile the tree separately, so a cold run builds it twice.*
- **System libraries** come from Ubuntu's apt (`libfontconfig-dev`, `libxkbcommon-dev`, `qt6-base-dev`), not the trixie container, through `cache-apt-pkgs-action`: a cold install took 0.3 to 5.8 minutes by mirror luck, a cache restore skips the mirror. *The check is for code, not packaging; [94] builds packages in the container.*

## 8. Connects to

- **shell:** the session and shell packages are the distro's main payload (`components.md`, Shell).
- **design-system:** the session's look.
- **file-format:** file associations for `.zyme` in the session.
- **recursion-server:** the optional bundled server for single-machine setups with a GPU (`CONTEXT.md` §4.7).
- `vm/README.md` and `build/zbuild` for the operational detail.
