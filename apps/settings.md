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

*Decided in [77] (#120), 4 November 2026; the frame, store and generator built as [144] (#219).*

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

## 3. Leaning

*The executor's choices for #219, consistent with the codebase; open to change.*

- **One crate, two halves,** as `zyme-files` is: the library (`store`, `wayfire`), which `zyme-session` links with `default-features = false`, and the app behind the default `app` feature (Slint, `zyme-app`, wgpu; the binary's `required-features`). The session package links no UI toolkit.
- **The store keeps JSON, not types** (`Settings` over a `serde_json` map). An area reads its section as its own type (`Settings::area::<T>`, a section that can't be read being the defaults) and writes it back with `set_area`, which replaces only the fields the type has, so a newer Settings' fields survive an older one. `Store::change` reads afresh, edits and writes only when something changed; a file that can't be parsed is an error and is never written over. `Follow::refresh` re-reads on a changed mtime, size or inode (a rename always gives a new inode, so two writes inside one mtime tick still show).
- **The watcher lives in `zyme-session`** (`zyme-session --follow`, started by the base's `[autostart] settings`), not in a daemon of the app: the session binary is small and has no UI toolkit, and Settings needn't be running for a hand edit of `settings.json` to apply. It polls every 500 ms (the `stat` way `zyme-io` follows `io.json`, no inotify crate), also follows the base (a package upgrade mid-session), writes the ini only when its text differs (so Wayfire reloads only on a real change) and ends when the compositor's Wayland socket goes.
- **The ini is handled by a small hand parser** (`wayfire.rs`): headers, `key = value`, `#` comments, a trailing `\` continuing a value. Only lines the settings change are rewritten. The mapping is an `Overlay` each area contributes to: **single keys** (rewritten where the base has them, else after the section's last key) or **whole sections** (`Overlay::section`, replacing the base's keys, the comments introducing the next section kept; added at the end if new), which is what `[output:NAME]`, `[input]`, `[command]` and plugin sections will need. A section, key or value Wayfire couldn't read back (a `]`, an `=`, a line break) is left out or flattened. The generated file starts with a comment saying it is made and where from.
- **A raw passthrough area, `"wayfire"`:** `{"wayfire": {"<section>": {"<key>": value}}}` sets single keys as given (strings as they are, numbers and bools as JSON writes them; `null`, arrays and objects skipped). It is the first contributor, the way to test the loop by hand, and an escape hatch; the areas' own pages will write their own sections instead.
- **About:** the facts are read off the UI thread (the page shows "…" first): `dpkg-query` for the versions; `/proc/sys/kernel/hostname` (else `COMPUTERNAME` or `hostname`); `/proc/cpuinfo`'s `model name` (else an ARM board's `Model` or `Hardware`; `sysctl machdep.cpu.brand_string` on macOS) with the thread count; `/proc/meminfo`'s `MemTotal` (`sysctl hw.memsize` on macOS); and the GPU as wgpu sees it (the first adapter that isn't a CPU renderer, else the CPU one, with its backend), since Slint's renderer already links wgpu and `zyme_app` doesn't expose the backend. Values are mono and selectable.
- **The sidebar** is Files' places in miniature: a 200 px column, the SETTINGS label, one 30 px row per area, the open one boxed in an ink hairline, a hovered one in line; a hairline between it and the page. A page starts with its uppercase label and a rule.

## 4. Open questions

- Should the session also take settings that aren't Wayfire's (cursor size, GTK's), and through what (environment, gsettings)?
- When an area replaces a whole section, should a comment in the generated file say which area wrote it?
- A setting that can lock the person out (a display mode) reverts after 15 seconds ([145]); does any other area need that?

## 5. Ideas

- A search over every area's settings once there are enough of them.
- A "Reset this area" at the foot of each page, shown only once something moved off its default.

## 6. Research

- Wayfire 0.9's config backend (`src/default-config-backend.cpp`, trixie's version): it watches the config's folder with inotify (`IN_CREATE | IN_MOVED_TO`) and the file (`IN_CLOSE_WRITE`), reloading when an event names the file. So a file renamed in reloads, and other files in the folder don't.
- `io.json` (`zyme-io::config`): the store's shape (whole file, renamed in, `stat` followers).

## 7. MVP

**Built 4 November 2026** (`crates/zyme-settings/` 0.1.0, `zyme-session` 0.3.0, in `zyme-desktop` 0.6.0; #219):

- **The frame** with About alone in the sidebar, the facts filled in once read.
- **Tested** (`src/store.rs`, `src/wayfire.rs`, `src/tests.rs`): settings round-trip through the file; unknown fields and areas are kept through a typed write; a missing file is the defaults and writes nothing; a broken file is an error and is never written over; writes are a new file renamed in, with no temporary file left; a follower sees changes, and only changes. The generator gives the packaged base unchanged for no settings; a key the base has is rewritten in place and every other section is identical; a missing key goes after the section's last key; new sections go at the end; a whole section replaces the base's; continued values and unreadable names are handled; a broken settings file still gives the base. A follower made over a scratch base makes the file, makes it again when `settings.json` changes (and when the base changes), and leaves it alone when the change makes the same ini. Through the window: it opens on About with its six rows; the CPU and memory readers on x86 and Raspberry Pi `/proc` text.
- **Not yet seen in a live session:** Settings opening from the start menu, and Wayfire reloading the generated file when `settings.json` changes (the author's to check in the VM: add `{"wayfire": {"core": {"close_top_view": "<super> KEY_Q"}}}` to `~/.config/zyme/settings.json` and Super+Q should close a window).

## 8. Connects to

- **distro:** `zyme-session` makes Wayfire's config from the base and the store, and follows them (`core/distro.md`).
- **shell:** listed in the start menu by its `.desktop` file (`Se`).
- **io:** the store is shaped as `io.json` is, and writes through `zyme_io::write_whole`.
- **app-template:** made with `zbuild new settings`, on `zyme-app`.
