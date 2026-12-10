---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [io, file-format, files, app-template, z, promise, relay, drag-and-drop]
updated: 2026-11-30
---

# Matte

*A cutter since [80] ([86], [114]); a window since [227] (#389); a queue gated by Cut since [249] (#430); on ONNX Runtime since [455] (#804), alone since [459] (#803).*

## 1. Purpose

**Cuts the subject out of pictures, on the device, and builds libraries of cutouts.** The same tool works as a small app on Shotgun's scale and as a command with flags in a toolchain. It's the first two stages of the photobashing direction ([80], #127): a headless cutter that other tools can feed, and a library builder, where you look over what the model found before anything is written. Z and Promise call the same library for their Cut out subject.

## 2. Decided

- **One binary** ([227]). `zyme-matte` with no arguments opens the window; `zyme-matte --run …` stays headless (the same flags, stdout and exit codes as before) and never initialises Slint. *Two binaries would only save `--run` linking Qt's libraries, which every app's package already depends on, so one binary costs the headless path nothing real.* The window links `zyme-app` and runs on Slint's Qt backend through `zyme_app::init` (`CONTEXT.md` §4.5); its `.deb` names the display dependencies every app does and ships a `.desktop` (glyph Ma).
- **Review before writing,** as Shotgun's "firing is free": nothing is cut until Cut, nothing is written until Export.
- **In:** Open image… (Files' picker), Open folder… (Files' folder picker, walked as `--run` walks one: subfolders too, every app's output and the export folder left out), files or folders dropped anywhere on the grid (`core/drag-and-drop.md`, always a copy), and Import, a picture at random from its input folder (`zyme_io::Draw`). A `.zyme` is flattened. A picture already in the grid isn't taken twice.
- **One gate, Cut** ([249], #430, the author's ruling of 16 November 2026, replacing [227]'s cutting on arrival). Every way in adds *waiting* tiles: the picture uncut and dimmed, read small on a thread of its own so a big folder shows without holding the window, "WAITING" over its name. A click on a waiting tile takes it out of the queue ("TAKE OUT" on hover), so a big batch can be pruned before anything runs. *Cutting is the slow part; a batch dropped in is often pruned first.* Cut (in the top bar, between the ways in and Export, its label counting what waits; Mod + Return) sends every waiting tile to the worker, and is disabled when nothing waits. Pictures taken in while a Cut is under way wait for the next one. `--run` still cuts at once: it has no one to click.
- **Cut** on one worker thread, one picture after another, the model loaded once (`zyme_matte::subject::matte`), each tile marked "CUTTING…" until its picture is done, then showing: the cut-out on a checkerboard, its source's name under it, "NO SUBJECT" when the model found none at the edge, "COULDN'T CUT" (and why, on the status line) when it failed.
- **Keep or leave out:** a click on a cut tile leaves its cut-out out of the export, dimmed and marked "LEFT OUT"; a second click puts it back. Everything is kept by default.
- **Options** on the right: Trim (on by default), Write the mask, and the mask's **edge**, a plain threshold (0–254, default 0): under it the alpha is dropped, and the trim is to what's at or over it or `zyme_matte::FLOOR` (16), whichever is higher. At 0 a cut-out is `--run`'s, pixel for pixel. Every tile is redrawn at once from its kept mask; the model doesn't run again.
- **Export** (on a thread) writes the kept cut-outs, waiting tiles ignored, exactly as `--run` does, through the same code (`run::deliver`): `<source>-<UTC stamp>.png`, `-2`, `-3`… when a name is taken, each through a hidden part-file renamed in, the mask beside it as `<source>-<stamp>-mask.png`, and each recorded in the folder's `.zyme-library.json` (`derived`, `how` = `zyme-matte u2netp`, or `… mask`). Into Matte's output folder (`io.json`, `matte`, `~/Matte`) or a cutout library (`~/Zyme/cutouts/<name>`, made if missing), chosen on the right.
- **Settings:** its input and output folders, its `io.json` entry, followed within a second, as Shotgun's.
- **Chaining:** `--run -` reads files and folders from stdin, one a line (`find … | zyme-matte --run -`, or another Zyme tool's printed paths). A line that's neither is reported and counts as a failure (exit 1), not a usage error.
- **The model stays `u2netp`** (Apache-2.0, 4.6 MB, `crates/zyme-matte/README.md`); its first-use download message goes to the status line in the window, to stderr under `--run`.
- **The engine is ONNX Runtime alone** ([455] made it the default, [459] removed `tract`: the author, 30 November 2026, every AI tool in the suite runs on the one runtime; `decisions-log.md`), as the Upscaler's and Zyme Lite's, through the shared crate `zyme-onnx`: `ort` 2.0.0-rc.15 with `load-dynamic`, the library opened at run time from `ORT_DYLIB_PATH` when set, else `libonnxruntime.so.1` and then `libonnxruntime.so` (what `zyme-onnxruntime` installs). *2.8× quicker than `tract` at Stamp's size and the same mask (§7); the library is in the ISO.* Where it can't be loaded (not installed, or older than 1.17), the cutout can't run and says so (`Error::Unavailable`): `--run` prints `the cutout can't run here: ONNX Runtime can't be loaded (<why>). On Zyme OS it comes with the zyme-onnxruntime package …` on stderr and exits 1; the window's status line, and Z's and Promise's Cut out subject (`zyme_matte::subject::readable`), say `the cutout can't run here: ONNX Runtime isn't installed (the zyme-onnxruntime package).`, the whole reason on stderr; Deck's Stamp and Reverberate fall to their no-model mode, the whole picture. `Matte::load_with` takes `Options { threads }`. The model, its download and its hash are as before. The packages of Matte, Z, Promise and Deck *depend* on `zyme-onnxruntime` ([459]; they recommended it while `tract` could cut without it).
- **Threads** (the executor's call, [455]): ONNX Runtime's intra-op threads are the machine's physical cores, 1 to 4 (`zyme_matte::default_threads`, the cores counted by `zyme_onnx::threads::physical_cores` since [459], where [455] took half the hardware threads, the same count on a machine with two threads a core), spinning off and the CPU arena off as every session `zyme-onnx` sets up. *Past 4 the 320 × 320 model gains under 10% at Stamp's size (§7), and a cutout runs beside a live canvas: not the suite's half-the-cores rule, which suits the larger models.* The choice lives in the library (`Matte::load_with`), as the Upscaler's does.

## 3. Leaning

- **The window and `--run` cut the same at the default edge** (author, 11 November 2026). `cut` is `cut_at` at edge 0: the model's mask as it is, its faint haze kept inside the trim. *A window export and a `--run` of the same picture should never differ unless the edge was moved.*
- **The grid holds small copies.** Each tile is the picture fitted within 360 px with its mask at that size; the full-size mask is kept for Export, and the picture is read again from its file then. *A grid of large photographs would otherwise hold every one in memory.* A picture changed on disk since it was cut is reported at Export and skipped.

## 4. Open questions

- Should a cutout open larger on a double-click? Not built: the grid's tiles are 184 px.
- A softness beside the threshold (a ramp rather than a step at the edge)?
- Should Export clear the grid, or leave it for a second export into another library? It leaves it today.

## 5. Ideas

- A second model (ISNet, BiRefNet), a later `Model` variant: its choice would sit on the right.
- Editing a mask by hand is Z's, not Matte's.
- Assembly and stamping from a cutout library (#127).

## 6. Research

- `crates/zyme-matte/README.md`: the model, its weights, the runtime and why.
- Shotgun (`apps/shotgun.md`): the scale, the layout, Settings and export on a thread this window follows.

## 7. MVP

**Built 10 November 2026** (`crates/zyme-matte/` 0.5.0, #389); **the Cut gate 17 November 2026** (0.7.0, #430):

- **The window:** along the top Import, Open image…, Open folder…, Cut, Export, Clear (click only: it throws the cuts and the queue away), the status line and Settings. The grid of tiles in the middle on the dark void, taking drops; a tile is at least 196 px across and the tiles stretch so a line fills the width ([524]). On the right: the count, how many wait and how many are kept, CUTOUT (Trim, Write the mask, Edge), EXPORT TO (Output folder or Library, the library's name, where Export writes now) and the keys. **At its minimum** (0.9.0, `core/app-feel.md` §3.15, [303]): the window can't be made smaller than 729 × 205 (729 × 283 while Settings is open), the top bar whole with a count on Cut, the status eliding. The column on the right scrolls where the window is shorter than it; the Settings panel sits in layouts of its own over the window, so its size counts while it's open; the grid keeps 240 px, one column of tiles whole, and scrolls. Matte's test asks `zyme_app::testing::assert_fits_at_minimum` empty, with Settings open, exporting to a library and with fourteen tiles. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **Keys:** I imports at random, Mod + O opens a picture, Mod + Shift + O a folder, Mod + Return cuts what waits, Mod + E exports, Esc closes Settings.
- **The status line** says "3 waiting. Click one to take it out, or Cut them." before a Cut, "Cutting 2 of 5…" during one (counted over that run, "1 waits for Cut." added for what came in since), and the cut-outs' count after.
- **Tested without a window** (`src/review/tests.rs`, `src/window.rs`): a dropped folder waiting uncut, some taken out and Cut cutting only the rest, pictures taken in during a Cut waiting for the next, Export ignoring waiting tiles, cut-outs landing as they come, kept and left out, the edge and Trim redrawing from the kept mask, no subject, a picture that can't be cut, Export into the output folder and into a library with lineage, names stepping aside, Clear dropping late cuts, Import drawing from the input, the output folder left out of a folder taken in, and the tiles shown headless; `--run -`'s parsing in `src/run.rs`. The model's own tests stay `#[ignore]` (they need the weights); since [459] they run on ONNX Runtime, so they need its library too (`ORT_DYLIB_PATH` off Zyme OS). `onnx_runtime_gives_tracts_mask` left with `tract`. A missing runtime is said in words (`src/subject.rs`), tested with no library at all.
- **The two engines, measured 30 November 2026** ([455], the gate for [459]) on the author's desktop, an AMD Ryzen 9 3900X (12 cores, 24 threads, no AVX-512), `cargo build --release -p zyme-matte --features ort --example bench` (as it was then), ONNX Runtime 1.31.1 (`libonnxruntime.so.1.31.1`, the wheel's, through `ORT_DYLIB_PATH`), the cached `u2netp.onnx` (its pinned hash). A synthetic picture (a disc on a gradient), `Matte::mask` whole: the resample to 320 × 320, the model, the resample back. The median of 6 after a first run, one process per row. *Not quiet:* other agents' builds held the 1-minute load at 7–15, so read the rows against each other. The `tract` rows are history since [459]. To run the ONNX Runtime rows again: `cargo run --release -p zyme-matte --example bench -- <u2netp.onnx> [width] [height] [threads] [repeats]`.

  | Picture | Engine | Threads | Load | A mask |
  |---|---|---|---|---|
  | 2400 × 3000 (Stamp's, the master) | `tract` | 1 (as it runs) | 0.14 s | 1.03–1.05 s |
  | 2400 × 3000 | ONNX Runtime | 4 (the default here) | 0.07–0.12 s | 0.37–0.39 s |
  | 2400 × 3000 | ONNX Runtime | 1, 2, 6, 8 | 0.07 s | 0.62, 0.45, 0.35, 0.33 s |
  | 320 × 320 (the model alone, near enough) | `tract` | 1 | 0.13 s | 0.86 s |
  | 320 × 320 | ONNX Runtime | 1, 2, 4, 8 | 0.07–0.08 s | 0.46, 0.25, 0.16, 0.12 s |

  At Stamp's size a cutout is 1.04 s on `tract` and 0.38 s on ONNX Runtime, 2.8× quicker; the model alone 5.5× at 4 threads and 1.9× on one. About 0.2 s of every mask at the master is the two CatmullRom resamples, the same on both engines. The masks are the same: the largest difference on the test's disc is 0 in 255.
- **Gaps:** the window hasn't been driven by hand, nor a drop made into it under Wayfire; it was started on Qt's offscreen platform and its review driven in tests.

## 8. Connects to

- **io:** its input and output folders (`io.json`, `matte`), `Draw`, the stamp and `record_derived`.
- **file-format:** flattens `.zyme` pieces; lineage in `.zyme-library.json` (`core/file-format.md` §2).
- **files:** the pickers; lineage leads from a cut-out back to its picture.
- **z, promise:** Cut out subject runs this library (`zyme_matte::subject`).
- **relay:** `--run`'s contract ([50], #84).
- **drag-and-drop:** the grid takes files dropped from Files, the desktop or another program.
