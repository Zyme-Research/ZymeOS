---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [io, file-format, files, matte, relay, deck, z, promise, lite, hello, docs]
updated: 2026-11-30
---

# Upscaler

*Spawned from the rumination [406] (#711); the library and the headless `--run` since [407] (#712); ONNX Runtime the default engine since [415] (#730); the window since [408] (#713); Show in output folder since [418] (#735); on ONNX Runtime alone since [459] (#803), `tract` removed.*

## 1. Purpose

**Makes a picture bigger, on the device,** with an ESRGAN-family model on the CPU. One tool in two forms, as Matte is: headless in a chain (after Zyme Lite, say, to make each blend 2×) and a window for batches, when more control is wanted than the chain gives. Deck, Z and Promise can call the same library later.

## 2. Decided

- **The model is Real-ESRGAN's compact general model,** `realesr-general-x4v3`, with its denoise companion `realesr-general-wdn-x4v3` (§6 for the source, the licence and the hashes). SRVGGNetCompact: 34 convolutions of 3 × 3 at 64 channels with PReLU, a pixel shuffle to 4×, plus the picture enlarged by nearest neighbour. About 1.2 M weights, 4.9 MB each in ONNX.
- **4× is the model's own; 2× is the 4× halved with Lanczos3.** One model, no second 2× model.
- **Both files ship in the `.deb`,** in `/usr/share/zyme/upscaler/`, with Real-ESRGAN's licence in `/usr/share/doc/zyme-upscaler/`. No network is needed at run time. *This differs from Matte, whose `u2netp` downloads on first use from rembg's release: there is no upstream ONNX of this model to fetch at a pinned hash, and 9.7 MB is small enough to carry.* Each file is checked against its pinned SHA-256 before it is run (`model::FILES`); one that doesn't match is refused. They are looked for in `ZYME_UPSCALER_MODELS`, then `../share/zyme/upscaler` from the binary, then the crate's own `models/` (a build from the source tree, and the tests).
- **The ONNX files hold the network's body only,** the convolutions and PReLUs: a picture (1, 3, H, W) in [0, 1] to 48 feature planes. The pixel shuffle and the nearest-neighbour add are done in Rust (`net::shuffle`). *They are a reshuffle and an add, and keeping them out leaves a graph of two operators (Conv, PRelu) any ONNX engine runs.* The whole pipeline is checked against PyTorch's own SRVGGNetCompact (`tests/`, to within 1 in 255).
- **Denoise is mixed at run time, at any strength from 0 to 1.** As Real-ESRGAN's `-dn` does (`dni`), the two weight sets are interpolated weight by weight, `s × x4v3 + (1 − s) × wdn`, into one ONNX model in memory before ONNX Runtime builds it (`model::mix`). *In the file's own bytes since [459]:* the two files are the same graph but for the weights' values, so the mix is a copy of the first with each weight's f32s rewritten in place, found by a few dozen lines that read just enough of ONNX's protobuf (`src/onnx.rs`: the graph's initializers, by name, shape and type); nothing else in the file changes, and no protobuf library is needed (`tract`'s did this before). 0 is the no-denoise weights alone (the picture's grain kept), 1 the general model alone (the most denoising). Default 0.5, Real-ESRGAN's. *Not at conversion time into several files:* the mix takes about 10 ms, so carrying steps would cost megabytes for nothing and give only a few strengths.
- **Tiled with enough overlap that the result is the untiled one.** Each tile (its side the `--tile` setting) runs inside a window reaching 36 input pixels past it on every side the picture has, and only the tile's part is kept: 34 for the model's reach (34 convolutions of 3 × 3), 2 more so the 2× path's Lanczos3 sees whole neighbours. *Real-ESRGAN's own tiling pads by 10 and lets a faint seam show; here no seam can, by construction, and the tests check a tiled picture against the untiled one.* Windows are slid inward at the edges, so all of a picture's windows are one size. The 2× is halved tile by tile (each tile's 4× taken 8 px wider, halved, cropped), so a 2× never holds the 4× picture.
- **The tile's default follows the machine's memory:** 512 from 8 GB, 256 from 4 GB, 128 below (and 256 when it can't be read, off Linux). At 512 the window is 584² (§6 for the RAM it takes). An axis one window covers is a single tile. *`tract`'s halving of a square power-of-two window left with `tract` ([459]): ONNX Runtime has no such trap (§6).*
- **Headless, `zyme-upscaler --run <file|folder|-> [--out <folder>] [--scale 2|4] [--denoise <0..1>] [--tile <px>]`,** never initialising Slint, with Matte's stdout, exit codes and folder walking: `-` reads paths from stdin, one a line, so it chains after `zyme-lite` and others; a folder is walked as an app's input is, its own output left out; each file written is printed on its own line, messages go to stderr; exit 0 when every picture was upscaled, 1 if any failed (or ONNX Runtime can't be loaded, said on stderr), 2 on a usage error. One more flag: `--threads <n>`. *`--engine ort|tract` left with `tract` ([459]).*
- **Output:** a PNG named `<source>-<UTC stamp>-x2.png` (or `-x4`), `-2`, `-3`… after the stamp when the name is taken, through a hidden part-file, into `--out` or the Upscaler's `io.json` output (`upscaler`, `~/Upscaler`), each recorded in that folder's `.zyme-library.json` under `derived` with `how` = `zyme-upscaler realesr-general-x4v3 x2 denoise 0.5`. *Matte's names with the scale added, so a 2× and a 4× of one picture sit side by side.*
- **A result over 8192 px on a side** prints a warning with its size to stderr in `--run`, and goes on; the window asks first (below).
- **Alpha** is resampled with Lanczos3 to the new size, not run through the model (which takes colour only); an opaque picture stays opaque. **A `.zyme`** is flattened first, as Matte does.
- **The engine is ONNX Runtime alone** ([459], the author's ruling of 30 November 2026, `decisions-log.md`, amending that of 27 November that kept `tract` as the fallback). ONNX Runtime comes from `zyme-onnxruntime`, the suite's one shared copy that Zyme Lite and Matte also use, opened at run time (`load-dynamic`) through the shared crate `zyme-onnx`: `ORT_DYLIB_PATH` when set, else `libonnxruntime.so.1` and then `libonnxruntime.so` from the system's library path. *2–3× quicker than `tract` on this model and the pictures within 1 in 255 (§6); the library is in the ISO.* Where the library can't be loaded (not installed, or older than 1.17), the Upscaler can't run and says so: `Error::Unavailable`, said as `the Upscaler can't run here: ONNX Runtime can't be loaded (<why>). On Zyme OS it comes with the zyme-onnxruntime package …`; `--run` prints it on stderr and exits 1, and the window's status line says `can't run here: ONNX Runtime isn't installed`, the reason in full under ENGINE. Nothing is downloaded. The package depends on `zyme-onnxruntime`, as `zyme-lite`'s does ([409]); the crate builds and tests with no runtime, and the tests that need it are passed over where it can't be loaded.
- **Threads, by Zyme Lite's rule ([414]):** `--threads`, else `RAYON_NUM_THREADS`, else half the physical cores, 1 to 8 (`zyme_upscaler::threads`, the suite's `zyme_onnx::threads` since [459], where it had been a copy of Zyme Lite's). ONNX Runtime's intra-op threads don't spin (§6).
- **CPU only, amd64 only** until 1.0.
- **The window ([408], #713's spec): one binary.** `zyme-upscaler` with no arguments opens it, on Slint's Qt backend through `zyme_app::init`; `--run` never reaches it. Matte's pattern:
  - **In:** Open image…, Open folder…, files or folders dropped on the grid, and Import, a picture at random from the input folder (`io.json`, `upscaler`: `~/Zyme` in, `~/Upscaler` out) through `zyme_io::Draw`. Pictures wait as tiles; a click takes a waiting one out.
  - **One gate, Upscale,** runs the queue on one worker thread, one picture after another, the tile in hand marked, each showing its result when done. Each result is written into the output folder as it's done, as `--run` writes it (`run::made`: the same name, part-file and `derived` record). A picture that fails is marked and the rest go on.
  - **Controls: Scale 2× | 4×, Denoise (a slider, 0–1), Tile size (Auto, the machine's default, or 128, 256, 512).** Nothing else: no engine control and no Threads control; the window runs on ONNX Runtime at its default thread count and names it in its status line, or says it can't run here, the reason in full under ENGINE. Each Upscale sends the waiting pictures at the controls as they are then.
  - **A very large result** (over 8192 px on a side) is warned about before the run, with its size and a rough time, in a panel under the top bar: Upscale anyway, or Not now (Esc).
  - **A finished tile's right-click menu ([418], #735): Show in output folder** starts Files on the result (`zyme-files <result>`), which opens its folder with it selected. Only a finished tile has the menu; a waiting one keeps its click to take it out, and a queued, running or failed one has neither. Where Files can't be started, the status line says so (`Couldn't start Files to show <file>: <why>`) and nothing else changes.
  - In the suite (`zyme-desktop`), with a start-menu entry, a Docs page (`crates/zyme-upscaler/docs/upscaler/`) and a launch key.

## 3. Leaning

- **The window's details, the executor's calls in [408]** (unseen in a booted session, so leaning until used):
  - **Layout:** Matte's, with fewer parts. The top bar holds Import, Open image…, Open folder…, Upscale (primary, with the count waiting), Clear and the status line; the grid is Matte's (cells at least 196 px across, stretched so a line fills the width, each 32 px taller than wide, on the pasteboard; the hint when empty; [524]); the right column holds UPSCALE (Scale and Tile size as segmented choices, the Denoise slider, one hint), ENGINE, WRITES TO (the output folder, shown only: set in Nodes or from Files, as Zyme Lite's) and KEYS. No Settings panel, since its only content in Matte, the folders, is shown in the column. Clear empties the grid only when no run is under way, so it never stops one half-way.
  - **The tile's before/after:** a waiting tile shows the picture small (dimmed, as Matte's uncut) with `WAITING · 640 × 480 → 1280 × 960`; the one in hand is outlined in ink with `UPSCALING…`, the rest `QUEUED`. A finished tile shows a square of up to 240 px from the middle of the result at 1:1, its left half the source's own pixels enlarged without smoothing, its right half the result, split by a line, with `640 × 480 → 1280 × 960`. *Why not the whole result made small:* at a tile's size a picture and its upscale look the same; the difference is in the detail.
  - **Status line:** Matte's words with the engine after them: `Upscaling 3 of 10… 2 wait for Upscale.  ·  on ONNX Runtime`, then `9 upscaled, 1 couldn't be.`, a failure as `Couldn't upscale <name>: <why>`. The engine reads `loading the model…`, `on ONNX Runtime`, `can't run here: ONNX Runtime isn't installed` or `the model couldn't load`; without the runtime, each picture of a run fails with the reason, and the queue goes on to say so of each. The worker loads the model at open, so the engine is named before any run, and again only when a run's denoise differs.
  - **The rough time:** input megapixels × 20 s (§6's 1024 × 1040 in 19.7 s at 4 threads on ONNX Runtime, rounded up for a laptop), the same for 2× and 4× since the model runs at 4× either way; said as `about 50 s`, `about 5 min`, `about 1 h 20 min`. Up to three large pictures are named, then `and N more`.
  - **Show in output folder's details, the executor's calls in [418]:** the menu ends with Show documentation under a line (`ZDocs`, [264]'s rule for every right-click menu), opening `upscaler/index`. A result moved or deleted since it was written is no longer there to select, so Files is handed its folder instead and the status line says `<file> isn't in <folder> any more.` WRITES TO stays shown only, not clickable: the folder is one menu away from any finished tile, and a second way in for the same thing is what `core/app-feel.md`'s tiers keep out. The spawn is the Upscaler's own (`start_files` in `src/window.rs`, as Files starts Orb), not a shared call in `zyme-app`: one caller so far. KEYS lists `right-click  show in folder`.
  - **Launch key Super+U, glyph `Up`,** no drawn icon (as Zyme Lite's: the glyph stands in). `X-Zyme-Wants-RAM=4`, `X-Zyme-Needs-RAM=2`, as Matte's: the engine's working memory is 0.2–0.3 GB at tile 512 and a 4× of 2048² peaks at about 0.6 GB (§6), so 2 GB beside the desktop runs it and 4 GB runs it with room.

## 4. Open questions

- Should Z and Promise get an "Upscale" beside "Cut out subject"? (Deck's Deeper calls this library since [333], #577.)
- Is 0.5 the right default denoise for the suite's pictures (scans, Lite's blends)?

## 5. Ideas

- A second model (Real-ESRGAN x4plus, 64 MB, slower and sharper; an anime model) as a choice in the window.
- Running the tiles of a picture on several threads at once, each engine on one thread, if it beats one engine on many threads.

## 6. Research

### The weights

- **Source:** [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN), release v0.2.5.0:
  - `realesr-general-x4v3.pth`, 4,885,111 bytes, SHA-256 `8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292`
  - `realesr-general-wdn-x4v3.pth`, 4,885,111 bytes, SHA-256 `1641f8c4464b9f097c9fdda5589273713f67cf59f3d909e0bd688f0cee269dca`
- **Converted once** by `crates/zyme-upscaler/tools/convert.py`, by hand, in a throwaway venv outside the repo: Python 3.12.13, torch 2.15.0+cpu, onnx 1.19.1, onnxruntime 1.31.1, numpy 2.5.5; opset 17, the TorchScript exporter. The script checks each `.pth` against the hashes above, reads it only with `torch.load(..., weights_only=True)`, and defines SRVGGNetCompact itself rather than importing Real-ESRGAN's or basicsr's code. Two runs gave byte-identical files. ONNX Runtime against PyTorch on the body: within 1.5e-5.
  - `realesr-general-x4v3.onnx`, 4,865,927 bytes, SHA-256 `0ca0571fab4a5b9227d8c2e1f628963a52b7eb7471104a9e33d826258068e0a8`
  - `realesr-general-wdn-x4v3.onnx`, 4,865,927 bytes, SHA-256 `1978a5fbda4384dd5514f69ebabc0a1db40e9f6c5f67bcd74e9f238845bc5b61`
  - `models/manifest.json` records the same. The script also writes the tests' reference (`tests/reference*.png`: a 24 × 20 picture and PyTorch's 4× of it at denoise 1 and 0.5).
- **Licence: BSD-3-Clause,** `crates/zyme-upscaler/models/LICENSE-Real-ESRGAN`, shipped in the package as its clause 2 asks:

> BSD 3-Clause License
>
> Copyright (c) 2021, Xintao Wang
> All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:
>
> 1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
> 2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
> 3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

### tract against ONNX Runtime

**Measured 24 November 2026** with `examples/bench.rs`, one process per row (so the peak is that run's own `VmHWM`), the same ONNX at denoise 0.5 on both, tile 512, 4 threads, CPU only. **Machine:** AMD Ryzen 9 3900X (12 cores, Zen 2, AVX2, no AVX-512), 62 GB, Arch Linux; `cargo build --release` (generic x86-64). tract 0.23.9 (`multithread-mm`, its own 4-thread pool); ONNX Runtime 1.31.1 through `ort` 2.0.0-rc.15 (`load-dynamic`, all graph optimisations, the CPU arena off, as Zyme Lite's). **Near-quiet:** no build, no VM and no other benchmark ran beside it; the load average was 2.5–6 with the bench's own 4 threads in it (8.4 at the first row, just after a build). Seconds are the upscale alone (the model loads in 0.01–0.06 s); 512² is the median of 3 runs, 2048² one run. The pictures are synthetic (shapes, gradients and noise), not photographs; the speed doesn't depend on what's in them.

| Picture | Scale | tract s | ort s | tract peak MB | ort peak MB |
|---|---|---|---|---|---|
| 512² | 2× | 7.9 | 2.5 | 179 | 254 |
| 512² | 4× | 8.2 | 2.4 | 195 | 257 |
| 2048² | 2× | 114 | 52 | 391 | 381 |
| 2048² | 4× | 108 | 52 | 583 | 565 |

- **The pictures match:** tract's and ONNX Runtime's results differ by at most 1 in 255, in 0.003–0.004% of the values, at every size and scale. Against PyTorch's own SRVGGNetCompact, tract is within 1 in 255 too (`the_model_matches_pytorch`).
- **ONNX Runtime is 2.1× quicker on the 2048² picture and 3.2× on the 512²,** at about the same memory. tract does about 115 GFLOP/s on a 584² window (the model is about 2.4 MFLOP a pixel), ONNX Runtime about 250.
- **tract has a trap at square powers of two:** a 512 × 512 window ran in 26 s where 511 × 511 or 512 × 520 ran in 6–7.5 s, and 1024 × 1024 in 91 s (one window, 4 threads; on 1 thread 512² took 74 s). The table's 512² rows are after the fix in `tile::upscale`: such a picture is worked as two windows of 512 × 328, which is exact and costs 28% more pixels. A 4× of a 512² picture took 26 s before it.
- **2× costs what 4× does:** the model runs at 4× either way; the halving is a small part.
- **Memory with tiling:** the engine's working memory for a 584² window is about 0.2–0.3 GB on either engine; the rest of a peak is the pictures (a 4× of 2048² is 8192², 268 MB in RGBA).

**The choice ([415], the author's ruling of 27 November 2026): ONNX Runtime the default, `tract` the fallback; since [459] (30 November 2026) ONNX Runtime alone** (§2). [407] held back because of the 29 MB C++ library in the `.deb`. That reason went when [409] shipped it in the ISO as `zyme-onnxruntime` for Zyme Lite, so the Upscaler shares it at no extra size. `tract` stayed as the fallback until the suite's ruling that every AI tool runs on ONNX Runtime alone. The `tract` rows here are history: the binary has no `tract` to measure. To run the measurement again: `cargo run --release -p zyme-upscaler --example bench -- <picture> 4 out.png [threads] [tile] [denoise] [repeats]`, with `ORT_DYLIB_PATH` set off Zyme OS. It prints the seconds, the peak and the process's CPU time.

### ONNX Runtime as the default ([415])

**Measured 27 November 2026** on the same Ryzen 9 3900X desktop, `cargo build --release -p zyme-upscaler --features ort`, ONNX Runtime 1.31.1 (the wheel's `libonnxruntime.so.1.31.1` through `ORT_DYLIB_PATH`), synthetic pictures (a disc, a 32 px checker, gradients and ±20 noise), 4×, denoise 0.5, one process per row, the median of 3 runs unless said. **Load:** no other benchmark, build or VM ran beside it; before the runs the 1-minute load was about 1 (a desktop session and an idle browser), and during them 1.6–4.5 with the bench's own threads in it, once 7.7 at 12 threads. CPU s is the process's user plus system time over all its runs; it is what spinning threads burn.

- **The pictures match:** `zyme-upscaler --run` on ONNX Runtime and on `tract` (the fallback then, the same binary without the library) differ by at most 1 in 255, in 0.0034% of the values (a 511² picture at 2×). A 1024 × 1040 picture differs by the same at 2× and at 4×, in 0.0040% and 0.0049% of the values. Since [459] the test against PyTorch's own output (`the_model_matches_pytorch`) runs on ONNX Runtime, within 1 in 255 at denoise 1 and 0.5 (checked 30 November 2026 with ONNX Runtime 1.31.1 through `ORT_DYLIB_PATH`).
- **ONNX Runtime has no square power-of-two trap:** whole windows of 512² took 2.41 s, 511² 2.32 s, 512 × 520 2.47 s (the same per pixel to within 4%). 1024² took 10.7 s and 1024 × 1040 10.4 s (2 runs). `tract`'s fourfold slowdown at those sizes isn't there, so the halving was `tract`'s alone, and left with it ([459]).
- **Threads** (1024 × 1040, tile 512, six 584² windows):

| Threads | s | CPU s (3 runs) |
|---|---|---|
| 2 | 28.0 | 165 |
| 4 | 19.3 | 220 |
| 6 | 18.1 | 283 |
| 8 | 18.6 | 406 |
| 12 | 18.8 | 522 |

  Past 4 threads a picture gets at most 7% quicker while the CPU spent nearly doubles by 8. That is Zyme Lite's finding again, so its rule stands: half the physical cores, 1 to 8 (6 here, 4 on an 8-core laptop).
- **Spinning** (the same picture, off, on, off again): at 4 threads, 19.3 s off and 19.4 s on, 218–220 against 227 CPU s; at 6, 18.1 and 17.9 s off, 17.8 s on, 283–284 against 313 CPU s. Off is at most 2% slower and uses 3–10% less CPU, so it stays off, as in Zyme Lite.
- **Against `tract` at 4 threads,** the same 1024 × 1040 picture took 19.7 s on ONNX Runtime and 39–40 s on `tract`, at 2× and 4×. Peaks were 315–354 MB against 331–379 MB.

## 7. MVP

**Built 24 November 2026** (`crates/zyme-upscaler/` 0.1.0, [407], #712): the library (`Upscaler::open`, `upscale`; `model`, `tile`), `--run`, and the engine measurement (`examples/bench.rs`). Packaged as `zyme-upscaler` (the binary, the two models, the licence). **Since [415]** (0.2.0, 27 November 2026), it runs on ONNX Runtime by default with `tract` as the fallback, packaged with the `ort` feature on `zyme-onnxruntime`. **Since [408]** (0.3.0, 27 November 2026), the window: a folder of pictures can be dropped in, pruned, upscaled at 2× or 4× with the chosen denoise and tile size, and found in the output folder with its lineage (`src/queue.rs`, the window without the window; `src/window.rs`; `ui/app.slint`). The package carries `zyme-upscaler.desktop` and the Docs page, and `zyme-desktop` depends on it. **Since [418]** (0.4.0, 28 November 2026), a finished tile's right-click menu shows its result in the output folder, in Files. **Since [459]** (30 November 2026), ONNX Runtime alone: `tract`, `--engine`, the fallback, its comparison test and the square power-of-two halving are gone, the package depends on `zyme-onnxruntime`, and the weights are mixed in the file's own bytes. **Not yet seen in a booted session.**

- **Tested** (`src/tests.rs`, `src/onnx.rs`, `src/run.rs`): a tiled picture equal to the untiled one through a stand-in network that reaches as far as the overlap allows, at 4× and 2× (and one that reaches further does show seams); the 2× against the 4× halved; the mix at 0.25 and 0.5, in raw and listed weights, two weights in one graph, mismatched graphs refused, and the real files at 0, 0.5 and 1, everything but the weights left byte for byte; the weights found where they lie in a file, a cut file refused, the real file's 101; a damaged or missing model refused; alpha; the tile's default; `--run`'s parsing, stdin, folders, a `.zyme`, names stepping aside, lineage; and no ONNX Runtime said as `Error::Unavailable` with the words above. Where the library loads (`ORT_DYLIB_PATH`, or `zyme-onnxruntime`): the real model against PyTorch's at denoise 1 and 0.5, tiled against whole at 2× and 4×, and a 2× and a 4× written by `--run`'s code; elsewhere (CI) they are passed over, saying why. The thread rule and the library's search order are `zyme-onnx`'s tests. The window's (`src/queue/tests.rs`, `src/window.rs`, through a stand-in network, so neither the model nor the runtime is needed): a folder taken in, a picture not taken twice, a waiting one taken out and a queued one not; the run in the grid's order, each started and done in turn, a picture that can't be read failing while the ones after it are written, with their `derived` records and `-x4` names; the model loaded again only for a new denoise; the very-large warning naming the picture, its size and time, Not now and Upscale anyway, and 8000 px not warned about; the rough time; the before/after's two halves from the same place; the engine named, and without ONNX Runtime each picture failing with the reason and the status line saying it can't run here; the tiles' notes through a run; the keys; and nothing cut off at the window's minimum size, empty, full, without ONNX Runtime and with the warning up. [418]'s (`src/queue/tests.rs`, `src/window.rs`, Files stood in for, so nothing is started): only a finished picture has a result to show, Files is handed the result itself, or its folder once the result is gone, the status line when Files can't be started, and the menu's item reaching it.

## 8. Connects to

- **io:** its folders (`io.json`, `upscaler`), the window's random Import (`Draw`), the stamp, `record_derived`.
- **hello:** reads the `.desktop` file's `X-Zyme-Wants-RAM` and `X-Zyme-Needs-RAM`.
- **docs:** its page, `upscaler/index`.
- **settings, session:** its launch key, Super+U (`binding_upscaler`).
- **file-format:** flattens `.zyme` pieces; lineage in `.zyme-library.json`.
- **matte:** the pattern: one tool in two forms, `--run`'s contract; the same runtime through `zyme-onnx`.
- **lite:** `ort` with `load-dynamic` on the shared `zyme-onnxruntime` through `zyme-onnx` (the library found, the session set up, Zyme Lite's thread rule); the chain `zyme-lite … | zyme-upscaler --run -`.
- **deck:** Deeper calls the library ([333]: `Upscaler::open` at denoise 1, `upscale` at 4×). **z, promise:** may call it.
- **relay:** `--run`'s contract ([50], #84).
