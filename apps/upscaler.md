---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [io, file-format, files, matte, relay, deck, z, promise, lite]
updated: 2026-11-24
---

# Upscaler

*Spawned from the rumination [406] (#711); the library and the headless `--run` since [407] (#712). The window is [408].*

## 1. Purpose

**Makes a picture bigger, on the device,** with an ESRGAN-family model on the CPU. One tool in two forms, as Matte is: headless in a chain (after Zyme Lite, say, to make each blend 2×) and, from [408], a window for batches. Deck, Z and Promise can call the same library later.

## 2. Decided

- **The model is Real-ESRGAN's compact general model,** `realesr-general-x4v3`, with its denoise companion `realesr-general-wdn-x4v3` (§6 for the source, the licence and the hashes). SRVGGNetCompact: 34 convolutions of 3 × 3 at 64 channels with PReLU, a pixel shuffle to 4×, plus the picture enlarged by nearest neighbour. About 1.2 M weights, 4.9 MB each in ONNX.
- **4× is the model's own; 2× is the 4× halved with Lanczos3.** One model, no second 2× model.
- **Both files ship in the `.deb`,** in `/usr/share/zyme/upscaler/`, with Real-ESRGAN's licence in `/usr/share/doc/zyme-upscaler/`. No network is needed at run time. *This differs from Matte, whose `u2netp` downloads on first use from rembg's release: there is no upstream ONNX of this model to fetch at a pinned hash, and 9.7 MB is small enough to carry.* Each file is checked against its pinned SHA-256 before it is run (`model::FILES`); one that doesn't match is refused. They are looked for in `ZYME_UPSCALER_MODELS`, then `../share/zyme/upscaler` from the binary, then the crate's own `models/` (a build from the source tree, and the tests).
- **The ONNX files hold the network's body only,** the convolutions and PReLUs: a picture (1, 3, H, W) in [0, 1] to 48 feature planes. The pixel shuffle and the nearest-neighbour add are done in Rust (`net::shuffle`). *They are a reshuffle and an add, and keeping them out leaves a graph of two operators (Conv, PRelu) any ONNX engine runs.* The whole pipeline is checked against PyTorch's own SRVGGNetCompact (`tests/`, to within 1 in 255).
- **Denoise is mixed at run time, at any strength from 0 to 1.** As Real-ESRGAN's `-dn` does (`dni`), the two weight sets are interpolated weight by weight, `s × x4v3 + (1 − s) × wdn`, into one ONNX model in memory before the engine builds it (`model::mix`). 0 is the no-denoise weights alone (the picture's grain kept), 1 the general model alone (the most denoising). Default 0.5, Real-ESRGAN's. *Not at conversion time into several files:* the mix takes about 10 ms, so carrying steps would cost megabytes for nothing and give only a few strengths.
- **Tiled with enough overlap that the result is the untiled one.** Each tile (its side the `--tile` setting) runs inside a window reaching 36 input pixels past it on every side the picture has, and only the tile's part is kept: 34 for the model's reach (34 convolutions of 3 × 3), 2 more so the 2× path's Lanczos3 sees whole neighbours. *Real-ESRGAN's own tiling pads by 10 and lets a faint seam show; here no seam can, by construction, and the tests check a tiled picture against the untiled one.* Windows are slid inward at the edges, so all of a picture's windows are one size and the engine builds its plan once. The 2× is halved tile by tile (each tile's 4× taken 8 px wider, halved, cropped), so a 2× never holds the 4× picture.
- **The tile's default follows the machine's memory:** 512 from 8 GB, 256 from 4 GB, 128 below (and 256 when it can't be read, off Linux). At 512 the window is 584² (§6 for the RAM it takes). An axis one window covers is a single tile. A picture whose window would be a square power of two (512², 1024²) is worked in two halves across on tract, which is slow on those sizes (§6).
- **Headless, `zyme-upscaler --run <file|folder|-> [--out <folder>] [--scale 2|4] [--denoise <0..1>] [--tile <px>]`,** never initialising Slint (there is no window yet), with Matte's stdout, exit codes and folder walking: `-` reads paths from stdin, one a line, so it chains after `zyme-lite` and others; a folder is walked as an app's input is, its own output left out; each file written is printed on its own line, messages go to stderr; exit 0 when every picture was upscaled, 1 if any failed, 2 on a usage error. Two more flags: `--threads <n>` and `--engine tract|ort`.
- **Output:** a PNG named `<source>-<UTC stamp>-x2.png` (or `-x4`), `-2`, `-3`… after the stamp when the name is taken, through a hidden part-file, into `--out` or the Upscaler's `io.json` output (`upscaler`, `~/Upscaler`), each recorded in that folder's `.zyme-library.json` under `derived` with `how` = `zyme-upscaler realesr-general-x4v3 x2 denoise 0.5`. *Matte's names with the scale added, so a 2× and a 4× of one picture sit side by side.*
- **A result over 8192 px on a side** prints a warning with its size to stderr and goes on.
- **Alpha** is resampled with Lanczos3 to the new size, not run through the model (which takes colour only); an opaque picture stays opaque. **A `.zyme`** is flattened first, as Matte does.
- **CPU only, amd64 only** until 1.0.

## 3. Leaning

- **The engine stays `tract`** (the numbers are §6). `ort` is kept behind the `ort` cargo feature, off by default, for the author to rule on.

## 4. Open questions

- **The engine, for the author:** ONNX Runtime was 2.1–3.2× quicker in §6's measurement. Is that worth its 29 MB C++ library in the `.deb`, which Zyme Lite would share? Left on `tract`.
- Should Z, Promise and Deck get an "Upscale" beside "Cut out subject", and should Deck's "Deeper" experiment (#577, [333]) fold into this library?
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

**The choice: `tract` stays the default.** ONNX Runtime wins by enough to matter (a 2048² picture in 52 s rather than 108–114 s), but taking it means a 29 MB C++ library in the `.deb` (Debian trixie doesn't package it), the end of the pure-Rust build Matte's reason for `tract` rests on, and the same question Zyme Lite has open. Per the issue, the default is left on `tract` and **the author rules** (§4). `ort` stays in the crate behind its feature, so the measurement can be run again: `cargo run --release -p zyme-upscaler --features ort --example bench -- ort <picture> 4 out.png` with `ORT_DYLIB_PATH` set.

## 7. MVP

**Built 24 November 2026** (`crates/zyme-upscaler/` 0.1.0, [407], #712): the library (`Upscaler::open`, `upscale`; `model`, `tile`), `--run`, and the engine measurement (`examples/bench.rs`). Packaged as `zyme-upscaler` (the binary, the two models, the licence), not yet in `zyme-desktop` and with no `.desktop` file: with no window there is nothing for the start menu to open. [408] adds both.

- **Tested** (`src/tests.rs`, `src/run.rs`): a tiled picture equal to the untiled one through a stand-in network that reaches as far as the overlap allows, at 4× and 2× (and one that reaches further does show seams); a square power of two worked in halves, unchanged; the real model tiled against whole; the 2× against the 4× halved; the mix at 0.25 and 0.5, in raw and listed weights, and the real files at 0, 0.5 and 1; a damaged or missing model refused; alpha; the tile's default; the real model against PyTorch's at denoise 1 and 0.5; `--run`'s parsing, stdin, folders, a `.zyme`, names stepping aside, lineage, and a 2× and a 4× written by the real model.

## 8. Connects to

- **io:** its output folder (`io.json`, `upscaler`), the stamp, `record_derived`.
- **file-format:** flattens `.zyme` pieces; lineage in `.zyme-library.json`.
- **matte:** the pattern: one tool in two forms, `--run`'s contract, `tract`.
- **lite:** `ort` with `load-dynamic`, as its second engine; the chain `zyme-lite … | zyme-upscaler --run -`.
- **deck, z, promise:** may call the library.
- **relay:** `--run`'s contract ([50], #84).
