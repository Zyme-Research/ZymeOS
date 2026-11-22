---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [app-input, app-template, shell, settings, files, session, gallery, matte, z, promise]
updated: 2026-11-21
---

# Hello

*The author's rulings, 18 November 2026 (issue [308], #528, spawned from [298], #515): Hello stops being a smoke test and becomes the "this machine" app. 19 November 2026 ([341], #589): it is also the welcome that opens on first boot.*

## 1. Purpose

**The welcome on first boot, then what this computer is, and which installed apps may run badly on it and why.** Zyme's core runs on cheap hardware (`CONTEXT.md` §2, principle 10) and a few apps ask for more; Hello is where a person finds out, before opening one, that Gallery will crawl on a machine without a graphics card.

## 2. Decided

*18 November 2026 (#528).*

- **Hello is its home.** `zyme-hello`, until now the packaging loop's smoke test, is the app; no new one.
- **Each app declares its needs in its `.desktop` file,** beside `X-Zyme-Glyph`, read through `zyme_io::installed`. An app that declares nothing needs nothing. *The `.desktop` file is already how the desktop learns what is installed, so an app that has never run can be judged.* The declaration is the one source for the Extras shelf too (#314, [184]: "what each needs from the machine").
- **Verdicts come from rules on hard facts, with no benchmark:** runs well, may be slow, or won't run, the last two with one line saying why.
- **The hardware is read once on open and shown plainly:** the CPU's model and core count, RAM, free space on the home disk, and each GPU wgpu sees with its backend and whether it is real or software rendering. Linux first; on macOS and Windows it shows what the same calls give and leaves the rest out.
- **Apps with a warning come first, in the alarm hue;** a machine with none says so in one line.
- **The window is this page,** Slint on the Qt backend through `zyme_app::init`. The `ZMenuBar` demo and the bare GPU list are gone.
- **`zyme-hello` with no window still prints the GPUs and exits:** the smoke test `core/distro.md` and the ISO's boot test rely on.
- **Hello is the first-boot welcome** (19 November 2026, #589), keeping everything above. On first boot it opens once and walks through the **system theme**, **Floating or Tiled mode** ([340], made real by [355]), a button straight to **Settings ▸ Network**, then, right after the network, **where Files' Pull button is**, so a new person learns that pictures come from the server by pulling them, and a **slot for a simple tutorial**, which doesn't exist yet. *Getting online and the first pull are the two things a new person must do to get anything out of Zyme, and pulling isn't a path anyone is used to.* After first boot Hello opens as the "this machine" page.

## 3. Leaning

*The executor's choices for #528, consistent with the codebase; open to change.*

- **The name is Hello** (it was "Zyme Hello"), glyph `He`; its command, package and Docs entry keep `zyme-hello` and `hello`. *Ids are permanent, display names are free (`core/app-feel.md` §3.10); the other apps carry no "Zyme" either.*
- **Four keys, two words.** *Wants* is what an app runs slowly without, *Needs* what it won't run without:

  | Key | Value | Without it |
  |---|---|---|
  | `X-Zyme-Wants-GPU` | `true` | may be slow on software rendering |
  | `X-Zyme-Needs-GPU` | `true` | won't run on software rendering |
  | `X-Zyme-Wants-RAM` | GB, a number (`8`, `1.5`) | may be slow below it |
  | `X-Zyme-Needs-RAM` | GB, a number | won't run below it |

  Booleans as `X-Zyme-Input` and `X-Zyme-Output` are. A value that isn't `true`, or isn't a number above zero, declares nothing. `zyme_io::installed::apps()` returns every app the start menu lists (a visible application with a name and a glyph) with its `Needs`.
- **The first declarations.** Guesses from what each app holds in memory, not measurements; the author corrects them here and in the four `.desktop` files.

  | App | Declares | Why |
  |---|---|---|
  | Gallery | `X-Zyme-Wants-GPU=true` | a 3D room drawn with wgpu every frame; a software renderer can draw it, but not at a walking pace (not measured) |
  | Matte | `X-Zyme-Wants-RAM=4`, `X-Zyme-Needs-RAM=2` | the model's working memory, with the pictures waiting in the grid |
  | Z | `X-Zyme-Wants-RAM=8`, `X-Zyme-Needs-RAM=2` | layers, masks and undo: a 4096² layer is 64 MB, and an 8192² canvas's flatten alone 256 MB (`apps/z.md`) |
  | Promise | `X-Zyme-Wants-RAM=4`, `X-Zyme-Needs-RAM=2` | Z's canvas with no layer stack and no undo |

- **The rules** (`crates/zyme-hello/src/verdict.rs`, a plain function of an app's `Needs` and two facts, the best graphics and the RAM):
  - Graphics are **real** if any adapter wgpu lists isn't a software renderer, **software** if all are (wgpu's `Cpu` device type, or a name holding llvmpipe, lavapipe, softpipe or SwiftShader), **none** if wgpu lists nothing.
  - An app that wants or needs a GPU: with none, won't run ("no graphics found: nothing to draw it with"); in software, may be slow if it wants one ("no graphics card: drawn in software"), won't run if it needs one.
  - **A RAM floor is a machine's nominal size, and seven eighths of it is enough.** *An "8 GB" machine reports about 7.6 GB, a "4 GB" one 3.7 or less where built-in graphics keep some back; a floor of 8 that failed every 8 GB machine would be wrong, and a floor written as 7 reads oddly in the reason.* The reason names what the machine reports and the floor: "3.7 GB of memory: it wants 8 GB".
  - RAM that couldn't be read warns about nothing.
  - The worst finding wins; two as bad as each other share the line, joined by a middle dot.
- **How the hardware is read** (`src/machine.rs`), with no new dependency: the CPU's name and cores from `/proc/cpuinfo` (cores are the distinct `physical id` and `core id` pairs; where it doesn't name them, as on ARM, only the threads show, from `std::thread::available_parallelism`), RAM from `/proc/meminfo`'s `MemTotal`, free space from `df -Pk` on the home folder (*std has no call for it; `df` is POSIX, so macOS gets it too*), the GPUs from wgpu. A fact that can't be read is left out; no graphics at all is said ("none found"). Settings' About page reads the CPU and RAM the same way for its own short list.
- **Read before the window shows,** on the main thread, as the GPU list always was: a moment of wgpu loading drivers, then a page that never changes.
- **GB is GiB,** one decimal unless whole, as Settings' About shows memory.
- **The list is by name within each verdict:** won't run, then may be slow, then runs well. "Runs well" is muted; a warning's verdict and reason are in the alarm hue, the app's name in ink.
- **The page scrolls as a whole** where the list is longer than the window. No menu bar: one key, `Ctrl + Q`. **At its minimum** (0.7.0, `core/app-feel.md` §3.15, [303]): the window can't be made smaller than 395 × 160: as wide as its widest row (an app's name, its verdict and the longest word of its reason; the reasons and the hardware's values wrap), so the page never needs to scroll sideways, and it scrolls down. Hello's test asks `zyme_app::testing::assert_fits_at_minimum` on an empty page, the stand-in laptop, and forty warning apps on a machine with long names. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **The console prints only the GPUs,** in the format it always had (`Vulkan · name · DiscreteGpu · driver`), so anything reading it still can.
- **The four apps' crates keep their versions:** a `.desktop` line changes nothing they do.

- **The welcome** ([341], 0.8.0, `src/welcome.rs`):
  - **First boot is once per home folder:** `settings.json` keeps `"hello": {"welcomed": true}`. The session starts `zyme-hello --welcome` at every login (`crates/zyme-session/wayfire.ini`, `[autostart] welcome`); with the mark there it exits before reading the hardware or printing anything. A new account has no `settings.json`, so it is welcomed. **The live ISO is welcomed at every boot:** each boot starts with a fresh home, and a new person at the machine is the case the welcome is for. A file that can't be read counts as welcomed, since nothing could mark it.
  - **The mark is written when the welcome ends:** finish, skip, or the window closed on it. Seen once is enough. **welcome** at the foot of the page opens it again.
  - **The steps are one plain list** (`STEPS`), each drawn the same way: a title, a few lines, the choices, one button that starts another app, and back, next (finish on the last) and skip. The state is `Welcome`, with no Slint in it, so the steps are tested without a window.
  - **Theme:** Grey and Research blue, written as Settings writes them (`zyme_settings::theme`); every open window follows within a tick. Custom and pictures are left to Settings ▸ Background & Themes, which the step names.
  - **Mode:** Floating or Tiled, written as `"mode": {"preset": "tiled"}` (`zyme_settings::mode`), the area Settings ▸ Windows & keys writes too. **The session follows it at once** ([355], #608): Tiled loads Wayfire's `simple-tile` and tiles the windows open (Hello's own among them, since it can be resized), Floating floats them again (`apps/settings.md`, the `"mode"` area). A mode sets no key ([360], #625): the step says Super+Space opens the start menu and Super+drag moves a window in either, and names Settings as where to change it later. Tiled's line says what it does: each new window splits the screen with the ones open.
  - **Network** (Linux only, as the page is): `zyme-settings --page network`, Settings' new argument.
  - **Pull:** `zyme-files --show-pull`, Files on `~/Zyme` with the inspector shown and its PULL heading, a line and the button ringed in the alarm hue until the first pull starts. *Of the issue's two ways in, this one puts the person on the real button and goes stale with nothing; a picture of Pull on Hello's page would be one more asset to redraw whenever Files' inspector changes.*
  - **Tour:** a step that says a tour will start here. Nothing else is built for it.
  - Hello links `zyme-settings`'s library (no UI), as `zyme-session` and Files do.

## 4. Open questions

- Should the welcome also ask the Pull server, for a guest whose server isn't the default?
- Is once per home right for an installed system made from the live ISO (Calamares, [171])? A home carried over from the live session would arrive already welcomed.

- The thresholds above are unmeasured. Should each come from a measurement (peak memory at the largest canvas the size sheet offers; Gallery's frame time on llvmpipe)?
- Should the start menu, or an app as it opens, carry the warning too, or is Hello the only place?
- Should Hello re-read while open (a disk filling), or offer a Refresh?
- Free disk space is shown but no rule reads it. Should an app declare the space it needs (Matte's model download)?
- macOS and Windows: the CPU's name and RAM need a call of their own there (`sysctl`, the registry). Wanted before the contained-world app ships?
- `ZMenuBar`'s pointer and key tests lived in Hello's demo and went with it; Z's tests drive the bar through its callbacks only. They belong in `zyme-app`.

## 5. Ideas

- The Extras shelf reads the same declarations to say what an extra needs before it's installed.
- A CPU floor (cores) and a "needs a network" declaration.
- A line per app saying what would fix it ("add memory").

## 6. Research

- Settings' About page (`crates/zyme-settings/src/about.rs`): the same `/proc` reads.
- `zyme_io::installed`'s folder declarations (`X-Zyme-Input`, `X-Zyme-Output`), which this follows.
- Gallery's bench (`apps/gallery.md`), which has no software-rendering row yet.
