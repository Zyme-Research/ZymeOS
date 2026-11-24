---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [io, file-format, matte, blendbench]
updated: 2026-11-24
---

# Lite

*A headless port measured against blendbench since [403] (#698). The app with a window is [404].*

## 1. Purpose

**Two pictures blended into one by a diffusion model, on the CPU, in Zyme's own Rust.** blendbench (`blendbench/RESULTS.md`, 23 November 2026) found the stack: SD 1.5 with the LCM LoRA fused, the full VAE encoding, TAESD decoding, LCM image-to-image at 4 steps and strength 0.5 on a 50/50 pixel mix ("stack B": 10.1 s a picture, 5.4 GB peak, on the Surface Laptop 3). This piece asks whether that stack, ported to Rust on candle, comes close enough to build the app on. *Built to evaluate: rejection was an expected outcome.*

## 2. Decided

- **Not part of the core** (`CONTEXT.md` §2, principle 10): an ML runtime and 4.4 GB of weights. No window, no `.desktop` file, not packaged, not in `zyme-desktop`.
- **blendbench is the referee,** kept in `blendbench/` (the harness, the chains, the write-up; no models, pictures or outputs). The port runs in it as **chain K**, through the same harness, timing and RAM count as chains A–J.
- **[decided] Old CPU-only machines are the baseline, not the ceiling.** *The author's ruling, 24 November 2026.* The CPU-only benchmark is the floor Lite has to clear; Lite should also be usable on, and make use of, better hardware when someone has it (a GPU, more cores), not be held to the old-machine case.
- **[decided] Pure Rust is not a rule for Lite.** *The author's ruling, 24 November 2026.* Other languages and native libraries (ONNX Runtime among them) are fine as long as the experience feels uniform with the rest of Zyme. The focus now is the Linux build; features can be trimmed per platform later if a Mac or Windows build needs it.
- **[decided] candle stays, and `ort` comes in beside it, not in its place.** *The author's ruling, 24 November 2026.* Both engines are kept and chosen by a switch, so the author can run both on bare metal and compare them. This overrides [405]'s "behind a switch, or removed".
- **The timings in §6 are provisional.** The author doesn't fully trust them: they were taken on a busy desktop, not the benchmark laptop. A quiet re-run should back any verdict that rests on speed.

## 3. Leaning

- **[leaning] The library is what [404] calls,** off its UI thread (`Engine` is `Send`):
  - `zyme_lite::models::{FILES, fetch, verify, missing, models_dir, total_bytes, Progress}`: the seven files (sizes, SHA-256s, pinned Hugging Face revisions), fetched resumably with a progress callback.
  - `Engine::load(dir, prompt) -> Result<Engine, Error>`, then `Engine::blend(&a, &b, &Settings) -> Result<RgbImage, Error>` (fit, mix, render) or `Engine::render(&mixed, &Settings)` / `render_timed` (with `Stages`).
  - `draw_pair(folder, skip, &mut zyme_io::Draw) -> Result<(PathBuf, PathBuf), Error>`; `read`, `fit`, `mix`, `SIDE`.
  - `Settings::seeded(seed)`: 4 steps, strength 0.5.
- **[leaning] The method is stack B's exactly,** and checked to be: the full VAE encodes (its decoder is never loaded), TAESD alone decodes, the LCM scheduler is ported from diffusers 0.39 (candle has none; nor TAESD), and **PyTorch's own random numbers** (`rng.rs`: MT19937 and ATen's 16-wide Box–Muller) are drawn in diffusers' order, so a seed gives stack B's picture. On the same blend and seed, chain K's picture differs from chain B's by 0.01 of 255 on average (67 dB PSNR): the same picture, to rounding.
- **[leaning] The LoRA is fused at load,** W += (alpha / rank) · up · down for all 278 layers, as diffusers' `fuse_lora`: about a second, and no second 3.4 GB file on disk.
- **[leaning] The weights are read, not mapped,** tensor by tensor (`weights.rs`): candle's mapped loader counts the mapped pages and the copies together while a model is built.
- **[leaning] One prompt, encoded once at load, the text encoder then dropped** (about 490 MB less held): **"mixed media collage artwork"**. blendbench's "a detailed, coherent photograph" pulled art towards photo-realism, and its write-up names this one; at strength 0.5 the prompt steers the style more than what's there. `--bench --prompt` takes blendbench's for the comparison.
- **[leaning] The weights live in `<data>/zyme/lite/models`** (`~/.local/share/zyme/lite/models`), not the cache folder Matte uses: 4.4 GB a cache cleaner may empty would have to come down again. A file checked once is noted (size, time, pin) in `verified.json` and not hashed again on load.
- **[leaning] The tokenizer is CLIP's BPE written out** (`tokenizer.rs`) over SD 1.5's own `vocab.json` and `merges.txt`: the `tokenizers` crate reads a `tokenizer.json` that SD 1.5's repository doesn't have. Checked against transformers' ids (an ignored test, needing the weights).

## 4. Open questions

- **[open] The verdict below:** build [404] on candle, try `ort`, or stop.
- [open] Licence: SD 1.5 is CreativeML OpenRAIL-M, with use-based terms, to be read before Zyme ships or serves it (blendbench's open question, still open).
- [open] Minimum machine for Hello (`X-Zyme-Needs-RAM`) once the runtime is settled.

## 5. Ideas

- [idea] Compute the prompt's embedding once after the download and keep it (77 × 768 floats, 236 KB): the text encoder (492 MB) need never be loaded again, or fetched at all if the embedding were pinned too.
- [idea] fp16 weights on disk (half the download), widened to f32 at load.

## 6. Research: the measurements

**Machine.** Not the Surface: the executor's desktop, an AMD Ryzen 9 3900X (12 cores, 24 threads, Zen 2: AVX2, **no AVX-512**), 62 GB RAM, Arch Linux (kernel 7.2), both stacks on 4 threads (`OMP_NUM_THREADS` / `RAYON_NUM_THREADS`), CPU only. Stack B ran here from `requirements-chain-b.txt` (torch 2.15.0+cpu, diffusers 0.39.0), so both were measured on the same machine. **The timings are noisy:** other agents were compiling on the machine throughout (load average 4–24); runs inside one process scatter (B's one round read 9.1, 24.2, 23.6 s). The port: `cargo build --release` (the workspace's release profile, generic x86-64: no `-march=native`), candle 0.11.1.

**blendbench run `lite_403`** (`results.csv`, machine `ryzen9-3900x-4threads`): three pairs of synthetic pictures, seed 790363358, blendbench's settings and prompt, each chain in its own process: load, one untimed warm-up, three timed runs, the median logged.

| | Stack B (PyTorch) | Chain K (candle port) | Gate (B + 20%, Surface) |
| --- | --- | --- | --- |
| Load | 6.7–10.7 s | 4.5–9.2 s | — |
| A picture, quiet rounds (2, 3) | **9.2 s, 10.1 s** | **28.2 s, 28.4 s** (26.7 s alone, load 4) | 12.1 s |
| A picture, round 1 (load ~20) | 23.6 s | 45.3 s | |
| Peak RAM | **5.11–5.13 GB** | **4.88–4.98 GB** | 6.4 GB |
| Same picture? | | 0.01–0.02 of 255 mean difference, 65–67 dB PSNR | look like B's |

For reference, the Surface ran stack B at 10.1 s and 5.4 GB; this machine runs it at about the same speed when quiet.

**Where the time goes** (one picture, quiet, 4 threads):

| Stage | Stack B | Chain K | K ÷ B |
| --- | --- | --- | --- |
| VAE encode, 512 × 512 | 3.1 s | 7.8 s | 2.5× |
| UNet, each of 2 steps | 2.9 s | 8.1–8.4 s | 2.8× |
| TAESD decode | 0.46 s | 2.3 s | 5× |
| **Total** | **9.4 s** | **26.7 s** | **2.8×** |

- **candle's CPU convolution is the main loss.** Measured alone (4 threads): a 3 × 3 convolution over 512 × 512 at 128 channels runs at 20 GFLOP/s, at 64 channels 10, at 64 × 64 with 320 channels 175, where its matrix product runs at about 350. Before the port's own convolution (`conv.rs`: nine shifted matrix products, 5–7× quicker at full size), the VAE encode took 27 s and TAESD 8.8 s. The UNet is candle-transformers' own, at 64 × 64 and below, so it keeps candle's convolution.
- **The UNet, span by span** (one step, 7.5 s): convolutions 4.1 s (66 of them), attention 2.0 s (softmax 0.6 s), feed-forward 0.8 s. A scratch fork of candle's UNet onto the quick convolution took a step to 5.7 s; not kept (2,000 lines copied, and the whole would still be about 21 s, 2.2× B).
- **Memory is the port's good side:** 4.9 GB against B's 5.1 GB, from dropping the text encoder after the prompt, never loading the VAE's decoder, and reading weights instead of mapping them.

**Verdict: [leaning] try `ort`; don't build [404] on candle.** The port is correct (stack B's pictures, to rounding) and lighter, but about 2.8× slower than stack B where the gate asked for 1.2×: 27 s a picture against 9–10 s. The gap is candle's CPU kernels (convolution, single-threaded elementwise work, attention), not the port, and closing it means writing an inference engine's kernels inside Zyme. **What `ort` would cost:** ONNX Runtime's C++ library (about 20 MB for the CPU build) beside the binary, fetched at build time or found on the system (Debian trixie doesn't package it; the `.deb` would carry it), so no longer pure Rust as Matte's `tract` is; a one-time ONNX export of the UNet with the LoRA fused, the VAE encoder and TAESD's decoder (Python, once), and those files hosted somewhere at pinned hashes since Hugging Face has no such export of stack B; its MLAS kernels choose AVX2 or AVX-512 at run time. It keeps this crate's scheduler, random numbers, tokenizer, pictures and download; only `Engine`'s insides change. Expected to land near PyTorch's speed, unmeasured here.

**Lite's prompt** ("mixed media collage artwork"): run `lite_403_art`, the same seed, B and K given it, on a synthetic figure with a synthetic collage and on a picture from `~/Zyme` with a synthetic landscape: again the same pictures (65 and 69 dB PSNR between B and K), B 9.1 s and K 28.3 s a picture, peaks 5.13 and 4.9 GB. The figure and collage came out as a cut-paper collage, flat colour and stripes kept, the face redrawn as a paper cut-out. One pair is too few to settle the prompt; [404] should look at it on real Zyme art.

## 7. MVP

**Built 23 November 2026** (`crates/zyme-lite/` 0.1.0, #698): the library above and the command line,

```text
zyme-lite --run <a> <b> | <folder> [--out <folder>] [--seed <n>] [--models <folder>]
zyme-lite --fetch [--models <folder>]
zyme-lite --bench <mixed.png> --out <file.png> --seed <n> --timings <file.json> [--prompt] [--steps] [--strength] [--repeat]
```

`--run` fetches the weights on first use (progress on stderr), writes `<a>+<b>-<stamp>.png` into `--out` or Lite's `io.json` output (`lite`, `~/Lite`), records it as made from `a` (with `b` named) in the folder's `.zyme-library.json`, and prints its path, as `zyme-matte --run`. Threads are candle's: `RAYON_NUM_THREADS`, else one per physical core. Tested without the network or weights: the random numbers against PyTorch's, the LCM timesteps, ᾱ and step against diffusers', the tokenizer on a small vocabulary, the safetensors reader and the LoRA fusion, the quick convolution against candle's, the pixel mix and fit, the draw of two, the ledger and hash check, the argument parsing and the write with its lineage.

## 8. Connects to

- **blendbench:** chain K (`blendbench/chains/K.py`); `run_chain.py` takes a self-timed chain's own timings, and the harness gained `--machine`, `--prompt` and `--repeat`; `tools/compare.py` sets two chains' pictures side by side in numbers.
- **io:** its output folder (`io.json`, `lite`), `Draw`, the stamp, `record_derived`.
- **matte:** the pattern followed: headless `--run`, weights fetched on first use against a pinned SHA-256.
- **file-format:** a `.zyme` input is flattened.
