---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [distro, shell, app-template, io]
updated: 2026-11-04
---

# Settings

*Decided in [77] (#120), 4 November 2026; the frame, store and generator built as [144] (#219), Displays as [145] (#220).*

## 1. Purpose

**The one place for what belongs to the session rather than to one app:** displays, network, background and sound, input, windows and keys. An app's own options stay in the app; Settings holds what every window shares.

## 2. Decided

*4 November 2026, with the author (#120, #219; `decisions-log.md`).*

- **Its own app, `zyme-settings`**, made with `zbuild new settings`, on `zyme_app::init` and Slint's Qt backend, in the desktop language. In the start menu as **Settings**, glyph **`Se`**.
- **A sidebar of areas, one page per area. Changes apply live,** with no OK or Apply.
- **The store is `<config>/zyme/settings.json`:** one section per area, keyed by its name (`displays`, `network`…). Written whole and renamed in, as `io.json` is; followers watch its mtime. Unknown fields are kept; a missing file is the defaults. Portable: on macOS and Windows it is only the file.
- **The session follows it.** `zyme-session` makes the user's Wayfire config, `$XDG_CONFIG_HOME/zyme/wayfire.ini`, from the packaged `wayfire.ini` (the **base**) plus `settings.json`, starts Wayfire on it, and makes it again when `settings.json` changes; Wayfire reloads it live. Sections the settings don't touch come from the base unchanged, so a base update reaches existing users (`core/distro.md`).
- **About** shows the Zyme version (the `zyme-desktop` package's where installed, else Settings' own), `zyme-desktop`'s version, the hostname, CPU, memory and GPU.
- **The first areas:** Displays ([145], with a 15-second revert on risky changes), Network ([146], NetworkManager through `nmcli`), Background and Sound ([147], PipeWire through `wpctl`), Input and Windows & keys ([148]).
- **Displays** (#220): for each connected output its resolution and refresh rate (the modes it offers), scale (100–200% in 25% steps, plus Auto) and on/off; with several, their arrangement, by dragging rectangles that snap edge to edge, and which is primary (where the shell's bars go). Outputs are read through `wlr-output-management`; a change is written as Wayfire `[output:NAME]` sections through the store and the generated config, so it survives a restart. After a resolution, refresh, scale or arrangement change a bar asks **"Keep these display settings?"** with a 15-second countdown and reverts unless you choose **Keep**. Night light comes later. On macOS and Windows the page isn't shown: the host owns the displays.

## 3. Leaning

*The executor's choices for #219, consistent with the codebase; open to change.*

- **One crate, two halves,** as `zyme-files` is: the library (`store`, `wayfire`), which `zyme-session` links with `default-features = false`, and the app behind the default `app` feature (Slint, `zyme-app`, wgpu; the binary's `required-features`). The session package links no UI toolkit.
- **The store keeps JSON, not types** (`Settings` over a `serde_json` map). An area reads its section as its own type (`Settings::area::<T>`, a section that can't be read being the defaults) and writes it back with `set_area`, which replaces only the fields the type has, so a newer Settings' fields survive an older one. `Store::change` reads afresh, edits and writes only when something changed; a file that can't be parsed is an error and is never written over. `Follow::refresh` re-reads on a changed mtime, size or inode (a rename always gives a new inode, so two writes inside one mtime tick still show).
- **The watcher lives in `zyme-session`** (`zyme-session --follow`, started by the base's `[autostart] settings`), not in a daemon of the app: the session binary is small and has no UI toolkit, and Settings needn't be running for a hand edit of `settings.json` to apply. It polls every 500 ms (the `stat` way `zyme-io` follows `io.json`, no inotify crate), also follows the base (a package upgrade mid-session), writes the ini only when its text differs (so Wayfire reloads only on a real change) and ends when the compositor's Wayland socket goes.
- **The ini is handled by a small hand parser** (`wayfire.rs`): headers, `key = value`, `#` comments, a trailing `\` continuing a value. Only lines the settings change are rewritten. The mapping is an `Overlay` each area contributes to: **single keys** (rewritten where the base has them, else after the section's last key) or **whole sections** (`Overlay::section`, replacing the base's keys, the comments introducing the next section kept; added at the end if new), which is what `[output:NAME]`, `[input]`, `[command]` and plugin sections will need. A section, key or value Wayfire couldn't read back (a `]`, an `=`, a line break) is left out or flattened. The generated file starts with a comment saying it is made and where from.
- **A raw passthrough area, `"wayfire"`:** `{"wayfire": {"<section>": {"<key>": value}}}` sets single keys as given (strings as they are, numbers and bools as JSON writes them; `null`, arrays and objects skipped). It is the first contributor, the way to test the loop by hand, and an escape hatch; the areas' own pages will write their own sections instead.
- **About:** the facts are read off the UI thread (the page shows "…" first): `dpkg-query` for the versions; `/proc/sys/kernel/hostname` (else `COMPUTERNAME` or `hostname`); `/proc/cpuinfo`'s `model name` (else an ARM board's `Model` or `Hardware`; `sysctl machdep.cpu.brand_string` on macOS) with the thread count; `/proc/meminfo`'s `MemTotal` (`sysctl hw.memsize` on macOS); and the GPU as wgpu sees it (the first adapter that isn't a CPU renderer, else the CPU one, with its backend), since Slint's renderer already links wgpu and `zyme_app` doesn't expose the backend. Values are mono and selectable.
- **Displays reads through `wlr-randr --json`,** run off the UI thread, rather than the protocol through a Wayland client crate: the app never talks to Wayland itself (`CONTEXT.md` §4.5), and running a program is how About and Files already work. `wlr-randr` (trixie 0.4.1, amd64 and arm64) is in Settings' package depends. It is only read: changes go through `settings.json` alone, so there is one path and what's shown is what persists.
- **The `"displays"` area:** `{"outputs": {"<connector>": {"enabled", "mode": {"width", "height", "refresh"}, "scale", "scale_auto", "position": {"x", "y"}}}, "primary": "<connector>"}`, refresh in mHz as Wayfire's `mode` takes it. Each output becomes a whole `[output:NAME]` section (`mode = WxH@mHz`, or `off`, or `auto` with no mode; `position = X,Y` or `auto`; `scale`), contributed before the passthrough so a hand-set key (`transform`) still joins it. An output not connected now keeps its stored settings. The first change writes every connected output as it is now (from `wlr-randr`), so the layout is pinned and a revert goes back exactly.
- **Primary** is `displays.primary`, written even when cleared. Wayfire has no key for it; **the shell does not read it yet** (`core/shell.md`). While none is chosen, or the chosen one is off or gone, the first output on is shown as primary.
- **Auto scale** is the output's density over 120 dpi, to the nearest 25%, between 100% and 200% (100% where the size is unknown, as in a VM), worked out again when the mode changes; `scale_auto` keeps the choice.
- **The modes are grouped by size:** Resolution lists each size once, largest first, the preferred one marked; Refresh lists that size's rates, fastest first. A new size keeps the rate if it has one within half a hertz, else takes its fastest.
- **The arrangement** shows the outputs that are on as hairline rectangles at their logical size (mode over scale, turned by the transform), the chosen one in ink, the primary one with a rule along its top (where the bars go). On release a dragged one snaps against the nearest free edge of another, touching it, its near or far edge lining up within 8 screen px; the layout then moves so its top left is 0,0. Under it a row of every output by name (the off ones too) chooses whose controls show. Changing a size doesn't re-pack the layout.
- **The revert:** turning an output on or off counts as risky too (it moves the layout). A second risky change while one waits restarts the 15 s but keeps the first "before", so Revert goes back to what was last kept. Revert and the count running out write that "before" back; closing Settings while a change waits reverts it too. The bar says "Keep these display settings? Reverting in N s." with Revert and Keep; the last output on has no Off.
- **The sidebar** is Files' places in miniature: a 200 px column, the SETTINGS label, one 30 px row per area, the open one boxed in an ink hairline, a hovered one in line; a hairline between it and the page. A page starts with its uppercase label and a rule.

## 4. Open questions

- Should the session also take settings that aren't Wayfire's (cursor size, GTK's), and through what (environment, gsettings)?
- When an area replaces a whole section, should a comment in the generated file say which area wrote it?
- A setting that can lock the person out (a display mode) reverts after 15 seconds ([145]); does any other area need that? (`Revert` in `src/display_page.rs` is generic, ready to share.)
- A Settings killed during the countdown leaves the change written: should the session revert a display change nobody kept (a marker file the follower checks), as GNOME does by applying first and persisting on Keep?
- Night light, rotation (`transform`) and variable refresh (`vrr`) on the Displays page.

## 5. Ideas

- A search over every area's settings once there are enough of them.
- A "Reset this area" at the foot of each page, shown only once something moved off its default.

## 6. Research

- Wayfire 0.9's config backend (`src/default-config-backend.cpp`, trixie's version): it watches the config's folder with inotify (`IN_CREATE | IN_MOVED_TO`) and the file (`IN_CLOSE_WRITE`), reloading when an event names the file. So a file renamed in reloads, and other files in the folder don't.
- `io.json` (`zyme-io::config`): the store's shape (whole file, renamed in, `stat` followers).
- Wayfire 0.9's `output.xml`: an `output` object with `mode` (`auto`, `off`, or `WxH@R` with R in mHz), `position` (`auto` or `X,Y`), `scale` (double, 1.0), `transform`, `vrr`, `depth`. Its output layout is expected to reconfigure from these on a config reload; the VM is where that is confirmed.
- `wlr-randr --json` (0.4.1): an array of `{name, description, make, model, serial, physical_size {width, height}, enabled, modes [{width, height, refresh (Hz, float), preferred, current}], position {x, y}, transform, scale, adaptive_sync}`; a disabled output has no position, transform, scale or adaptive_sync.

## 7. MVP

**Built 4 November 2026** (`crates/zyme-settings/` 0.1.0, `zyme-session` 0.3.0, in `zyme-desktop` 0.6.0; #219); **Displays** in `zyme-settings` 0.2.0 and `zyme-session` 0.4.0 (#220):

- **The frame** with Displays (Linux) and About in the sidebar, About's facts filled in once read.
- **Displays tested** (`src/displays.rs`, `src/tests.rs`): `wlr-randr --json` text reads as outputs and modes (a disabled output too); modes group by size with rates fastest first; Auto's scale from density; each output becomes its `[output:NAME]` section through the generator (mode, position, scale, `off`, `auto`), with hand-set keys still joining; dropped outputs snap edge to edge without overlapping, and the layout starts at 0,0. The page over a scratch `settings.json`: it starts from the outputs as they are and writes nothing; a resolution change writes both sections and starts the countdown; Keep keeps it; the count running out and Revert write the settings from before back (a second change restarts the count but keeps the first "before"); Auto, Off (never the last output on) and primary; a drag snaps and re-normalises; and through the window, the Resolution list, the Keep bar and its countdown, Revert and Keep.
- **Not yet seen in a live session (the author's, in the VM):** that changing the resolution and scale applies at once (Wayfire reloading the `[output:NAME]` sections), reverts after 15 s without Keep, and persists across a session restart with Keep; and the arrangement dragged with two outputs (`-device virtio-gpu-pci,max_outputs=2` or a second head).
- **Tested** (`src/store.rs`, `src/wayfire.rs`, `src/tests.rs`): settings round-trip through the file; unknown fields and areas are kept through a typed write; a missing file is the defaults and writes nothing; a broken file is an error and is never written over; writes are a new file renamed in, with no temporary file left; a follower sees changes, and only changes. The generator gives the packaged base unchanged for no settings; a key the base has is rewritten in place and every other section is identical; a missing key goes after the section's last key; new sections go at the end; a whole section replaces the base's; continued values and unreadable names are handled; a broken settings file still gives the base. A follower made over a scratch base makes the file, makes it again when `settings.json` changes (and when the base changes), and leaves it alone when the change makes the same ini. Through the window: it opens on About with its six rows; the CPU and memory readers on x86 and Raspberry Pi `/proc` text.
- **Not yet seen in a live session:** Settings opening from the start menu, and Wayfire reloading the generated file when `settings.json` changes (the author's to check in the VM: add `{"wayfire": {"core": {"close_top_view": "<super> KEY_Q"}}}` to `~/.config/zyme/settings.json` and Super+Q should close a window).

## 8. Connects to

- **distro:** `zyme-session` makes Wayfire's config from the base and the store, and follows them (`core/distro.md`).
- **shell:** listed in the start menu by its `.desktop` file (`Se`).
- **io:** the store is shaped as `io.json` is, and writes through `zyme_io::write_whole`.
- **app-template:** made with `zbuild new settings`, on `zyme-app`.
