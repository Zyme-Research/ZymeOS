---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [app-input, app-template, shell, gallery, matte, z, promise]
updated: 2026-11-18
---

# Hello

*The author's rulings, 18 November 2026 (issue [308], #528, spawned from [298], #515): Hello stops being a smoke test and becomes the "this machine" app.*

## 1. Purpose

**What this computer is, and which installed apps may run badly on it and why.** Zyme's core runs on cheap hardware (`CONTEXT.md` §2, principle 10) and a few apps ask for more; Hello is where a person finds out, before opening one, that Gallery will crawl on a machine without a graphics card.

## 2. Decided

*18 November 2026 (#528).*

- **Hello is its home.** `zyme-hello`, until now the packaging loop's smoke test, is the app; no new one.
- **Each app declares its needs in its `.desktop` file,** beside `X-Zyme-Glyph`, read through `zyme_io::installed`. An app that declares nothing needs nothing. *The `.desktop` file is already how the desktop learns what is installed, so an app that has never run can be judged.* The declaration is the one source for the Extras shelf too (#314, [184]: "what each needs from the machine").
- **Verdicts come from rules on hard facts, with no benchmark:** runs well, may be slow, or won't run, the last two with one line saying why.
- **The hardware is read once on open and shown plainly:** the CPU's model and core count, RAM, free space on the home disk, and each GPU wgpu sees with its backend and whether it is real or software rendering. Linux first; on macOS and Windows it shows what the same calls give and leaves the rest out.
- **Apps with a warning come first, in the alarm hue;** a machine with none says so in one line.
- **The window is this page,** Slint on the Qt backend through `zyme_app::init`. The `ZMenuBar` demo and the bare GPU list are gone.
- **`zyme-hello` with no window still prints the GPUs and exits:** the smoke test `core/distro.md` and the ISO's boot test rely on.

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

## 4. Open questions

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
