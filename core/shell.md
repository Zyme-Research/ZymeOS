---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [distro, files, app-template, drag-and-drop, thumbnails, design-system]
updated: 2026-11-10
---

# Shell

*`zyme-shell`, the desktop: wallpaper and desktop icons, top bar, taskbar and start menu, for both the Linux session and the contained world. Its decisions date from 13 October 2026 (`decisions-log.md`); its history lived in the `components.md` Desktop row until [135], and this file holds it now.*

## 1. Purpose

**One shell, built in-house, for the Linux session and the contained world on macOS and Windows** (`CONTEXT.md` §4.2). The compositor manages windows; the shell draws everything on top. *Restyling a big desktop environment is a constant fight with its defaults and still looks like that desktop in disguise. A bar, a taskbar and a launcher on layer-shell are small programs, and the contained world needs a shell anyway.*

## 2. Decided

- **Built in Slint** (13 October 2026), drawing through wgpu (`renderer-femtovg-wgpu`). *Its retained mode suits UI that sits mostly idle; live preview and declarative markup suit a shell.* Every app moved to Slint's Qt backend on 3 November; the shell keeps its own platform and its winit window (`core/drag-and-drop.md` §2).
- **Two shapes.** One ordinary window (`cargo run -p zyme-shell`, the contained world's shape and the quick dev loop), or `--panels`: one `wlr-layer-shell` surface per piece, which is how the Linux session runs it (`src/panels.rs`). The wallpaper on the background layer; the bars on the top layer with their height reserved (so a maximised window, or one snapped to a half, `core/distro.md`, stops at them); the start menu on the overlay layer, only while open, holding the keyboard.
- **The session starts it again after a crash** ([197], #330): Wayfire runs `zyme-session --shell`, which runs `zyme-shell --panels` and restarts it 1 s after any exit but a clean one, up to 5 crashes within a minute (`core/distro.md` §2). The windows are Wayfire's, so a new shell finds them again; nothing in the shell itself knows.
- **A small custom Slint platform for `--panels`**, smithay-client-toolkit talking to the compositor and Slint's FemtoVG wgpu texture renderer drawing each surface. *winit can't make layer surfaces. The Linux-only part stays in the thin platform layer, so the rest obeys the portability rule.*
- **One `ShellState` global, owned by Rust,** copied to every surface and kept in step. The Slint side only asks.
- **The start-menu shortcut belongs to the compositor.** The session binds Ctrl+Space and **Super tapped alone** ([216], #363) to `pkill -USR1 -x zyme-shell` (`[command] binding_start = <ctrl> KEY_SPACE | <super>`); SIGUSR1 toggles the menu in either shape. Settings ▸ Windows & keys changes either key, never what they run ([148]). *Super alone, not the Super+Space fallback the author named, because trixie's Wayfire 0.9.0-5 binds a lone modifier properly (read in its sources): wf-config parses `<super>` as a key bind with no key, and `keyboard.cpp` arms it when Super goes down with only modifiers held, drops it the moment another key, a pointer button, a scroll or a touch comes, and fires it on Super's release, only within `[input] modifier_binding_timeout` (400 ms, Wayfire's default, kept). So Super+E, Super+1–5, Shift+Super+1–5 and Super+arrows never open the menu, and a long hold of Super opens nothing. Upstream's own sample config binds `[wayfire-shell] toggle_menu = <super>` the same way.*
- **Apps are found by `.desktop` files** in the XDG data directories; only entries with `X-Zyme-Glyph` are listed. *An app appears in the start menu by being installed.* The shell starts apps as child processes, reaped once a second.
- **Sleep, in the start menu** ([200], #333, 0.13.0): the Power section's first item, above Power off and Restart, asked nothing. The menu closes and the shell runs `systemctl suspend` (logind allows the active local user with no password); no window is asked to close and Power off's wait (below) isn't armed. The session wakes as it was, with **no lock screen**: one person per machine. Closing a laptop's lid does the same through logind itself (`core/distro.md`, "Laptop basics"). *Nothing in the shell or `zyme-session --shell` notices: no process exits, so the restart loop reads nothing as a crash, and its crash window is counted on the monotonic clock, which stands still while asleep.*
- **Power off and Restart, in the start menu** ([151], #253, 0.11.0): a Power section at its bottom, under its own line, in the Linux session only (`--panels`; the window shape is the contained world and the dev view, where they'd end the host). **No Log out:** one person per machine, the default user `user`. Each item first shows a confirm sheet in the list's place ("Power off? Open windows will close.", the action and Cancel; Enter confirms, Esc and Cancel back out to the menu). Confirmed, the menu closes, every window gets the usual close request through `wlr-foreign-toplevel-management` (so Z, with an unsaved piece, asks to save), and once none is left the shell runs `systemctl poweroff` or `systemctl reboot`, which logind allows the active local user with no password (`src/power.rs`). *Windows that stay open after 60 s mean an app's prompt was cancelled or the app ignores the request; the shell then gives up, saying so on stderr, rather than end unsaved work.* Checked in `zvm live` ([159], #266, `core/distro.md` §7): both work with no windows and with Z unsaved, where Z's sheet appears and Cancel keeps it open.
- **An app's `.desktop` name is its `app_id`** (or its `StartupWMClass`, since 0.9.1), so windows match their glyphs.
- **A full-width taskbar in the shape of Windows 10's,** 44px, the Zyme logo as the start button at bottom left. **Nothing is pinned:** a cell exists only while its app has a window.
- **The taskbar follows the compositor's window list** (`wlr-foreign-toplevel-management`): one cell per app, the rule marking focus, a click focusing the app's newest window. Where the protocol is missing (macOS, Windows, X11) it tracks the processes the shell started. *The contained world has no compositor, so it needs that path anyway.* In the Linux session it shows **only the current workspace's windows**, read from Wayfire's IPC instead (below); the window list stays for Power off's closing.
- **Five workspaces, in the Linux session** ([191], #323). Wayfire runs a 5 × 1 grid, Super+1–5 going to one and Shift+Super+1–5 taking the focused window along (`core/distro.md`). The top bar's five micro cells show them: the current one boxed in ink, those holding a window muted, empty ones at 40%; a hover boxes a cell in the line, and a click switches to it. Alt+Tab reaches only the current workspace's windows (Wayfire's `fast-switcher` does that itself). **How the shell knows:** Wayfire's IPC socket (`$WAYFIRE_SOCKET`, the `ipc` and `ipc-rules` plugins), in `src/workspaces.rs`, the Wayfire-only part of the platform layer. One connection is subscribed to the events that can move a window between workspaces, switch the workspace or move focus (`view-mapped`, `-unmapped`, `-focused`, `-app-id-changed`, `-workspace-changed`, `-set-output`, `wset-workspace-changed`, `output-added`, `-removed`; not `view-geometry-changed`, which fires on every frame of a drag), and each one makes the shell read everything again on a second connection: `get-focused-output` (the current workspace, the grid, the output's width) and `list-views`. A window is on the workspace its middle is on (its geometry is relative to the current workspace, the others a screen apart), clamped to the grid; a sticky one is on every workspace and marks none. A cell clicked sends `vswitch/set-workspace`, a taskbar cell `window-rules/focus-view` with the app's newest window on the current workspace, each on a short connection of its own off the UI thread. *Wayfire's IPC rather than `ext-workspace-v1`, which Wayfire 0.9 doesn't offer, and rather than matching foreign-toplevel handles to workspaces, which that protocol can't tell. Read everything again rather than keep a running tally: a handful of windows is a few kilobytes of JSON, and it can't drift.* Where there's no socket (Hyprland on the dev host, the window shape, the contained world) the cells stay 1 and none, a click does nothing, and the taskbar shows every window as before. Checked by tests (the socket's framing, a stand-in Wayfire on a socket pair, which workspace a window lands on, the bar's clicks); the method and event names are trixie's (wayfire 0.9.0-5's sources), but not yet seen in a running session.
- **The battery beside the clock** ([200], #333), in the Linux session (`--panels`): the system battery's level in the clock's mono type and colour (`57%`), an arrow before it while charging (`↑81%`), and the alarm hue `#A9FF00` at 10% and below, charging or not. A machine with no battery shows nothing. **How the shell knows:** `src/battery.rs`, the Linux-only part of the platform layer, reads the kernel's power-supply class (`/sys/class/power_supply`) on a thread of its own, at once and every 5 s, and hands the shell a reading only when it changed. Only the system's batteries count: a power supply whose `type` is `Battery`, not `scope` `Device` (a wireless mouse's or headset's) and not `present` 0 (an empty bay). One battery shows its `capacity`; several (a ThinkPad's two) show their `energy_now` over `energy_full` together; charging is any one's `status` saying `Charging` (`Full` and `Not charging` aren't). *sysfs rather than UPower: the session runs no UPower, the shell has no D-Bus client, and the kernel's few files say everything the cell shows. Off the UI thread because an ACPI battery's files ask the embedded controller, which can take tens of milliseconds.* Checked by tests against sample trees in `fixtures/power_supply/` (none: this dev machine's only supply, a Logitech mouse's, recorded; discharging, charging, full, low and two batteries, written from the kernel's sysfs-class-power ABI, not recorded off a laptop).
- **The brightness keys step the backlight through logind** ([200]): the session's base binds them to `zyme-shell --brightness up|down` (`core/distro.md`), which reads `/sys/class/backlight` (`src/backlight.rs`, Linux only), picks the firmware's backlight before a platform driver's before the GPU's raw one (GNOME's order; by name after that), steps it 5% of its range, never below 1% going down, and asks logind's `SetBrightness` through `busctl` for this session (`/org/freedesktop/login1/session/auto`). It runs before any surface is made and exits. A machine with no backlight does nothing. *logind lets the owner of the foreground session set its seat's backlight with no password, group or udev rule (systemd 257's `method_set_brightness`), where `brightnessctl` needs Debian's `brightness-udev` rule giving the `video` group the file. In the shell, not `zyme-session`, so the reading of power and backlight stays in one platform layer.* No on-screen level yet.
- **Desktop language v0** (the Paper file *ZymeOS Desktop Design*): ground `#1A1A1A`, ink `#E9E9E3`, one 1px line, zero radius, interaction on the border, one alarm hue `#A9FF00`.
- **The desktop never overwrites,** through `zyme_filing::ops`, as Files doesn't. **The launcher and the Trash are never renamed, copied or trashed.**
- **Hold Ctrl before dragging to copy** (#44). *wlroots tells no client about keys during a Wayland drag, so Ctrl pressed mid-drag can't be seen* (`core/drag-and-drop.md` §2).

## 3. Leaning

- **Inter** for UI text and **JetBrains Mono** for glyphs, numbers and the clock, both embedded in the binary. *Inter hasn't been confirmed.*
- **Icons' positions in a hidden `~/Desktop/.zyme-desktop.json`**, written only once something has been arranged.
- **Polling, not watching:** the Desktop folder and the Trash's state are read on a one-second tick (`zyme_filing::listing::Stamp`, shared with Files).
- **Errors go to stderr,** as every shell error does.
- **The wallpaper follows Settings ▸ Background** ([147], #222): `settings.json`'s `background` area, read through `zyme-settings`' library (the workspace links it without the app feature, as `zyme-session` does). Every 500 ms (as `zyme-session --follow`) it `stat`s the file and looks at the wallpaper surface's size; when what's drawn changes (a colour, or a picture with its fit and colour, and the logo on or off; for a picture, also the screen's size) it redraws. A colour applies at once; a picture goes to a thread of its own, which decodes it with the thumbnailer's decoder (rasters and `.zyme`, flattened), fits it at the screen's size in physical pixels (Catmull-Rom resize; Fill covers and crops, Fit letterboxes, Centre at its own size, Tile from the top left) onto a clear image, and hands it back; the UI draws it 1:1 over the colour, which shows where the picture doesn't reach. Only the newest request waiting is decoded, and a result older than the newest asked for is dropped. A picture that can't be read shows the colour (and says why on stderr). The logo is a property the UI shows or hides over both, with its size as a share of the width (`wallpaper-logo-share`, [221]); switching either over a picture decodes the picture again, which is simpler than keeping it and quick enough. The same in both shapes, so the contained world follows it too. **The theme** ([219], #366) is followed from the same file on the same tick: its ground is set on every surface's own `Theme` global (each component has its own copy) when it changes, before the first show, and the plain colour is the theme's ground until one is chosen. Since [221] the ground can be any colour, and each surface's ink and muted follow it there (`core/app-feel.md` §2).

## 4. Open questions

- All panels go on one output; one set per monitor comes later. Settings ▸ Displays already records which output is primary (`settings.json`'s `displays.primary`, [145]) for the bars to follow, but the shell doesn't read it yet.
- Whether a user can ever pin an app, and where the bin (the Composter's door) lives.
- The workspace cells and the taskbar follow the focused output's workspaces; with a second monitor, its windows and workspaces aren't shown (as the bars, which go on one output).
- Clicking the focused app's cell does nothing yet (Windows minimises); no close from the taskbar.
- **Ctrl doesn't make a copy under Wayfire** for drops from a file manager (`core/drag-and-drop.md` §4).
- The window shape takes no drops (winit has none on Wayland).
- The shutdown ritual: the machine's own way of ending a session, distinct from quitting. The plain Power off and Restart (§2) ship now; a ritual can wrap them later.
- No on-screen level for brightness or volume when a key is pressed; the battery has no time-to-empty and no warning beyond the cell's colour.
- A Power off that gives up (a window stayed open) says so only on stderr; the session has no notifications yet.
- **Cancel in an app's save prompt doesn't call off the end.** The shell can't see the Cancel, so its 60 s wait stays armed: closing that window by hand within it still powers off or restarts (seen in the VM, [159]), and a second Power off or Restart picked in that time is ignored. [168] (#278) chooses the fix.
- Slint's licence for the contained world if that ships closed (GPLv3 fits the ISO).

## 5. Ideas

- A drag image for icons carried out of the desktop.
- Pinned apps, if the author wants them.

## 6. Research

- Windows 10's taskbar and start menu: the shape.
- `wlr-layer-shell` and `wlr-foreign-toplevel-management`; smithay-client-toolkit.
- `core/drag-and-drop.md` §6.5: the wallpaper as a drop target.

## 7. MVP

**As shipped: `zyme-shell` 0.13.0, in `zyme-desktop`.**

- **Wallpaper.** A plain colour, the theme's ground until Settings ▸ Background sets another or a picture (fitted Fill, Fit, Centre or Tile), with **Zyme OS's logo centred** over either until the page's Logo switch turns it off ([217]); it follows `settings.json` live (0.10.0, the logo 0.14.0, its size 0.16.0). The logo (`ui/assets/desktop-logo.png`, drawn by `ui/wallpaper.slint`) is a share of the screen's width chosen in Settings ([221], #374): Small a twelfth, **Medium an eighth (the default)**, Large a quarter (its size before), its proportions kept, never wider than its own 2000 physical pixels; the desktop's icons draw above it. It's made from the author's `zymeOS_logo_only.png` (2000 × 550, light grey on opaque black): every pixel the logo's grey (`#e0e0e0`) with the source's lightness as alpha (255 at that grey and above), so it reads the same on black and sits cleanly on any colour or picture. **Drawn smoothly at small sizes:** Slint's image scaling is a single bilinear step, which shrinking 2000 px to a few hundred broke into gaps along the thin strokes, so the shell ships copies pre-scaled with Lanczos (`desktop-logo-1000.png`, `-500`, `-250`, alpha resized, the grey kept) and draws the smallest copy at least as wide as the logo is shown, never shrinking one by more than half. On a dark ground it keeps its grey; on a light theme ground (`Theme.light`, `core/app-feel.md` §2) it's coloured the theme's dark ink, as the icons' tiles follow the ink. A light colour chosen as the background under a dark theme still leaves it pale (on the lightest swatch, `#e9e9e3`, it all but disappears): it follows the theme, not the wallpaper's colour.

- **Start menu.** A 380px panel standing on the taskbar at bottom left, opened by the logo, Super tapped alone or Ctrl+Space, Up/Down/Enter to pick, typing filters; an overlay surface holding the keyboard while open. In the session, POWER at its bottom: Sleep, at once, then Power off and Restart, each asked first (§2).
- **Top bar.** 44px: five workspace micro cells (the current boxed, those with windows muted, the rest faded; a click switches, in the session), the battery where there is one (in the session) and the mono clock, in local time: a zone set in Settings ▸ Date & Time shows within a second, with no restart (chrono re-reads `/etc/localtime` when it changes).
- **Taskbar.** One cell per app with an open window (in the session, on the current workspace), two-letter mono glyphs, the focused app marked by a 3px rule, a hover tag above.
- **Desktop icons.** The launcher first (Files' glyph `Fi`, labelled Files; Open runs `zyme-files ~/Zyme`; saved under `"library"` in the layout, an old `"pool"` cell read in its place), the Trash after it (a hairline bin, empty or full; Open runs `zyme-files --trash`; Empty trash asked first), then the platform's Desktop folder (`~/Desktop` or the XDG user dir, dot-files hidden) on a snapping grid of 104px cells (96px tiles, 24px margin). Thumbnails from `zyme-thumbs`, a folder glyph, or the kind as type.
- **Arranging.** Icons drag where you want them (a selection moves together, keeping its shape) and snap to the nearest free cell; they never overlap. A saved cell off a smaller screen is drawn at the nearest free one that fits. A band on bare wallpaper selects (Ctrl adds).
- **Moving files.** Dragging onto a folder lights it and moves into it (Ctrl held before dragging copies); onto the Trash, to the trash. A folder into itself is refused; across disks it copies then deletes.
- **Opening.** Double-click opens folders in Files and files in their default app (`zyme_filing::opener`: pictures in Look, text in mousepad, a `.zyme`, which is an icon and never a folder, in Z, a Viz board in Viz).
- **Menus and keys.** The shared `ZMenu`. On wallpaper: New folder (made at the cell nearest the right-click, renamed inline) and Paste. On icons: Open, Rename, Copy, Cut, Move to trash. Enter, Ctrl+C/X/V, F2 and Delete do the same while the desktop has the keyboard. The file clipboard is Files' (`zyme_filing::clipboard`).
- **Drops from other programs** (`--panels`, #34): the wallpaper takes `text/uri-list` drags through the Wayland data device; the folder or Trash under the pointer lights, else the landing cell is boxed. It moves when the source allows, else copies.
- **Drags out** (`--panels`, #44, 0.7.0): an icon drag past its threshold becomes a real Wayland drag of the files (never the launcher or Trash); back over the wallpaper it carries on as a desktop drag; refused or called off, the icons snap back.

**Built** (one line each; the detail is in the WORKLOG entry):

- The window shape, desktop language v0, the taskbar and start menu (13 October 2026); `--panels` on layer-shell; the compositor's window list.
- Desktop icons, arranging, menus, rename and the shared clipboard (October 2026).
- Drops from other programs (#34); drags out (#44, 0.7.0).
- The Pool's folder on the desktop, then the library's launcher, then Files' (#50; #74, 0.9.0).
- Files opens pictures in Look and text in mousepad through `zyme_filing::opener` (#184); `StartupWMClass` read as the app's id (0.9.1).
- The wallpaper follows Settings ▸ Background (#222, 0.10.0).
- Power off and Restart in the start menu, asked first, windows closed first (#253, 0.11.0).
- Five workspaces: the top bar's cells live and clickable, the taskbar on the current workspace, through Wayfire's IPC (#323, 0.12.0).
- Laptop basics: the battery beside the clock, Sleep in the start menu, `--brightness` for the brightness keys (#333, 0.13.0).
- The default background is the ground with the logo centred, the logo switched on or off in Settings ▸ Background; `wallpaper.png` gone (#364, 0.14.0).
- The theme: every surface and the plain background take the theme's ground live (#366, 0.15.0).
- Any colour as the theme, the ink following its lightness; the logo Small, Medium (the default, an eighth of the width) or Large, drawn from pre-scaled copies (#374, 0.16.0).
- Measured: ~340 MB resident in panels mode against ~200 MB windowed (debug build, 13 October 2026); a release build on a Pi is the real number.

## 8. Connects to

- **distro:** `zyme-session` starts Wayfire, which starts `zyme-shell --panels` (`core/distro.md`).
- **settings:** the wallpaper follows `settings.json`'s `background` area (`apps/settings.md`).
- **files:** the desktop uses `zyme_filing::{listing, ops, clipboard, opener}`, Files' shared half, not the app (`apps/files.md`).
- **thumbnails:** `zyme-thumbs`, the cache Files shares.
- **drag-and-drop:** the wallpaper as a drop target and a drag source (`core/drag-and-drop.md`).
- **app-template:** `zyme-app`'s tokens and `ZMenu`.
- **design-system:** desktop language v0.
