---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [io, file-format, matte, blendbench]
updated: 2026-11-26
---

# Lite

*A headless port measured against blendbench since [403] (#698), with a second engine on ONNX Runtime beside candle since [405] (#709; exported from the real weights and measured on the desktop, 24 November 2026), packaged in `zyme-desktop` on the shared `zyme-onnxruntime` since [409] (#715). The app with a window is [404].*

## 1. Purpose

**Two pictures blended into one by a diffusion model, on the CPU, in Zyme's own Rust.** blendbench (`blendbench/RESULTS.md`, 23 November 2026) found the stack: SD 1.5 with the LCM LoRA fused, the full VAE encoding, TAESD decoding, LCM image-to-image at 4 steps and strength 0.5 on a 50/50 pixel mix ("stack B": 10.1 s a picture, 5.4 GB peak, on the Surface Laptop 3). This piece asks whether that stack, ported to Rust on candle, comes close enough to build the app on. *Built to evaluate: rejection was an expected outcome.*

## 2. Decided

- **In the suite, headless for now** ([409], replacing "not part of the core, not packaged", which predated the one-suite ruling of 23 November 2026 and the runtime ruling below). `zyme-lite` is a `.deb` built with the `ort` feature, so both engines are in it and `--engine` chooses (the default is still candle); it depends on `zyme-onnxruntime`, and `zyme-desktop` depends on both, so a booted ISO has `zyme-lite` on the path. Still no window and no `.desktop` file ([404] adds them). **The models are not in the ISO:** `zyme-lite --fetch` brings them, candle's (4.4 GB) from Hugging Face, and with `--engine ort` the `ort` engine's seven (4.1 GB) from its GitHub release (below, [411]); a folder given with `--onnx` is the fallback (§7, "Trying it in a booted ISO").
- **blendbench is the referee,** kept in `blendbench/` (the harness, the chains, the write-up; no models, pictures or outputs). The port runs in it as **chain K**, through the same harness, timing and RAM count as chains A–J.
- **[decided] Old CPU-only machines are the baseline, not the ceiling.** *The author's ruling, 24 November 2026.* The CPU-only benchmark is the floor Lite has to clear; Lite should also be usable on, and make use of, better hardware when someone has it (a GPU, more cores), not be held to the old-machine case.
- **[decided] Pure Rust is not a rule for Lite.** *The author's ruling, 24 November 2026.* Other languages and native libraries (ONNX Runtime among them) are fine as long as the experience feels uniform with the rest of Zyme. The focus now is the Linux build; features can be trimmed per platform later if a Mac or Windows build needs it.
- **[decided] candle stays, and `ort` comes in beside it, not in its place.** *The author's ruling, 24 November 2026.* Both engines are kept and chosen by a switch, so the author can run both on bare metal and compare them. This overrides [405]'s "behind a switch, or removed".
- **[decided] ONNX Runtime comes from one shared package, not a download.** *The author's ruling, 24 November 2026 (`decisions-log.md`).* The suite ships ONNX Runtime's library once, as `zyme-onnxruntime`, and every app that needs it depends on that package; Lite never fetches the runtime itself. What Lite fetches at first open is its models, at pinned hashes. *One copy shared with the Upscaler and whatever comes after, updated through apt, and no executable code downloaded at run time.* [409] (#715) makes the package.
- **[decided] The ONNX engine's files are hosted as the assets of a GitHub release of this repo, beside the ISO, pinned by tag and SHA-256.** *The author's ruling, 25 November 2026 (`decisions-log.md`), replacing the plan to host them on Hugging Face.* They go onto the next ISO release, the first whose `zyme-lite` fetches them; later releases keep pointing at that release's tag until the export changes, and the files are not attached again to every ISO. A mirror on the author's server, and Hugging Face, are both left for later. The bundle is laid out by [410] (§3); nothing is attached until that release is published, on the author's word. While the repo is private the release reaches only the author: the day it goes public is the day SD 1.5's weights are redistributed, so the licence (§4) is read before then. *One place serves the ISO and its models, one service fewer; the export is not a new model, only a combination nobody else publishes.*
- **The timings in §6 are provisional.** The author doesn't fully trust them: they were taken on a busy desktop, not the benchmark laptop. A quiet re-run should back any verdict that rests on speed.

## 3. Leaning

- **[leaning] The library is what [404] calls,** off its UI thread (`Engine` is `Send`):
  - `zyme_lite::models::{FILES, fetch, verify, missing, models_dir, total_bytes, Progress}`: candle's seven files (sizes, SHA-256s, pinned Hugging Face revisions), fetched resumably with a progress callback; `models::{RELEASE, ORT_MODELS, ONNX_FILES, ort_files, missing_ort, fetch_ort, verify_onnx}` the same for the `ort` engine's seven, from the GitHub release. `Progress` names the file (a split file by its own name) and its size.
  - `Engine::load(dir, prompt) -> Result<Engine, Error>` (candle), or `Engine::load_with(dir, prompt, Backend::Ort, onnx, threads)` for either engine, then `Engine::blend(&a, &b, &Settings) -> Result<RgbImage, Error>` (fit, mix, render) or `Engine::render(&mixed, &Settings)` / `render_timed` (with `Stages`).
  - `draw_pair(folder, skip, &mut zyme_io::Draw) -> Result<(PathBuf, PathBuf), Error>`; `read`, `fit`, `mix`, `SIDE`.
  - `Settings::seeded(seed)`: 4 steps, strength 0.5.
  - `Engine::load_with`'s last argument is the thread count, so [404] can offer it as a setting; `zyme_lite::threads::{resolve, default_for, physical_cores, MOST_BY_DEFAULT}` settle it.
- **[leaning] One thread count for both engines, chosen or from the cores** ([414]; *the author's ruling, 26 November 2026:* the tool lets you choose, and its default follows the machine's cores). `--threads <n>` on `--run`, `--fetch` and `--bench`, before `RAYON_NUM_THREADS` (which blendbench sets, and which keeps working); with neither, **half the physical cores, at least 1 and at most 8**: 4 on the G15 (8 cores), 6 on the 12-core desktop. One function, `threads::default_for`, with its tests, so a bench figure moves it in one place. *Why not every core:* on the G15 a picture took the same time at 4 threads as at ONNX Runtime's default of one per core, "if not faster", with every core at 100% at the default and a light load at 4, and §6's desktop figures were all taken at 4 of 12. The likely reasons (inferred): the UNet waits on memory, not arithmetic, and fewer loaded cores hold a higher clock. The cap keeps a 32-core machine from the same waste.
  - **Physical cores are counted by `num_cpus`,** the crate candle counts them with (already in the tree under candle-core): candle's own count reads `RAYON_NUM_THREADS` first, so it can't be asked for the cores alone.
  - **candle takes the count through `RAYON_NUM_THREADS`,** the only knob it has: it reads it at every matrix product and once for each of its thread pools. A load sets the variable to the count when it differs (the prompt is encoded on candle for both engines, so both are held). Its pools keep the size they were made with, so in one process candle keeps its first load's count; ONNX Runtime takes each load's (`with_intra_threads`).
- **[leaning] The method is stack B's exactly,** and checked to be: the full VAE encodes (its decoder is never loaded), TAESD alone decodes, the LCM scheduler is ported from diffusers 0.39 (candle has none; nor TAESD), and **PyTorch's own random numbers** (`rng.rs`: MT19937 and ATen's 16-wide Box–Muller) are drawn in diffusers' order, so a seed gives stack B's picture. On the same blend and seed, chain K's picture differs from chain B's by 0.01 of 255 on average (67 dB PSNR): the same picture, to rounding.
- **[leaning] The LoRA is fused at load,** W += (alpha / rank) · up · down for all 278 layers, as diffusers' `fuse_lora`: about a second, and no second 3.4 GB file on disk.
- **[leaning] The weights are read, not mapped,** tensor by tensor (`weights.rs`): candle's mapped loader counts the mapped pages and the copies together while a model is built.
- **[leaning] One prompt, encoded once at load, the text encoder then dropped** (about 490 MB less held): **"mixed media collage artwork"**. blendbench's "a detailed, coherent photograph" pulled art towards photo-realism, and its write-up names this one; at strength 0.5 the prompt steers the style more than what's there. `--bench --prompt` takes blendbench's for the comparison.
- **[leaning] The weights live in `<data>/zyme/lite/models`** (`~/.local/share/zyme/lite/models`), not the cache folder Matte uses: 4.4 GB a cache cleaner may empty would have to come down again. A file checked once is noted (size, time, pin) in `verified.json` and not hashed again on load.
- **[leaning] Two engines, one pipeline** ([405]). Only the three model calls differ (the VAE's encoding, the UNet, TAESD's decoding); the prompt is still encoded on candle at load, and the scheduler, the random numbers and the pictures are shared code, so the engines differ by their kernels alone. `--engine candle|ort` picks one; `ort` is a cargo feature, off by default, so CI and the candle build are untouched.
  - **`ort` 2.0.0-rc.15 with `load-dynamic`:** ONNX Runtime's library is opened at load from `ORT_DYLIB_PATH` when set, else from the system's library path, by Microsoft's soname `libonnxruntime.so.1` first (what `zyme-onnxruntime` installs, so no variable is needed on Zyme OS), then `libonnxruntime.so`; soname first so a `libonnxruntime.so` from another package (Debian's `libonnxruntime-dev`, pointing at its 1.21) can't win. Nothing is downloaded at build time. Any ONNX Runtime from 1.17 loads (API 17); 1.31.1 is the one pinned, packaged and tested. Off Zyme OS the library can come from the export's venv; later a GPU build: `onnx.rs`'s `execution_providers()` is the one place a GPU provider would go.
  - **The ONNX files** (`<models>/onnx/`: `vae_encoder.onnx`, `unet.onnx` + `unet.onnx.data`, `taesd_decoder.onnx`, fp32) are exported once by `blendbench/tools/export_onnx.py` from chain B's own pipeline (diffusers' `fuse_lora`), with torch's dynamo exporter at opset 20. `manifest.json` records versions and hashes. The UNet needs pictures in multiples of 64.
  - **The real export** (from chain B's weights, on the Ryzen desktop of §6, 24 November 2026; Python 3.11.15, torch 2.15.0+cpu, diffusers 0.39.0, transformers 5.5.4, onnx 1.23.2, onnxscript 0.7.2, onnx-ir 1.1.0, onnxruntime 1.31.1, numpy 2.4.6): 57 s and 8.9 GB peak a run. Two runs gave byte-identical files, the same bytes as an earlier export already in `<models>/onnx/` from the same versions, so a re-export can be checked against these:

    | File | Bytes | SHA-256 |
    | --- | --- | --- |
    | `vae_encoder.onnx` | 136,717,194 | `bbaae74edd9612d24912065eaf709e5c815da22e45cd73c5358f2bd348cc1e09` |
    | `unet.onnx` | 468,702 | `771cfd27385e3d1ca3548987309b4c52248049bc0eafe9288744a2dd1f73edd9` |
    | `unet.onnx.data` | 3,438,084,480 | `4b327192cc0c39b134447737dfe8c4a9de59a595a3708fe76076f46b2ee58784` |
    | `taesd_decoder.onnx` | 4,926,323 | `e1765c556f141dae06c9a438c2c9af1fb6bc44ed4420327783ffc3fef87120d6` |

    The export's own check, ONNX Runtime against PyTorch on the real weights: the UNet within 7.5e-6 (output scale 3.7), TAESD 6.9e-6, the VAE's std 1.6e-7 and its mean 1.7e-3 (output scale 15.4, so about 1e-4 of it). These are `models::ONNX_FILES`'s pins ([411]): a file that doesn't match is never opened, whether fetched or found in a folder given with `--onnx`.
  - **The release bundle** ([410]): `blendbench/tools/bundle_onnx.py` (Python's standard library, no venv) lays out, flat, everything the `ort` engine reads, so one release serves it all: the three graphs and `unet.onnx`; `unet.onnx.data` cut into `unet.onnx.data.001` and `.002`, plain byte ranges that `cat` joins back, each under GitHub's 2 GiB limit (as few parts as fit, all but the last the same length rounded up to a MiB: 1,719,664,640 and 1,718,419,840 bytes); SD 1.5's `text_encoder.safetensors`, `vocab.json` and `merges.txt`, unchanged; `manifest.json` (every asset's name, size and SHA-256, the split file's parts with their offsets and its whole size and SHA-256, the export's versions, the sources' pins); `NOTES.md` (what the files are, the sources and revisions, the recipe and its check against PyTorch, how to join and check the parts by hand, SD 1.5's paragraph 5 and Attachment A repeated as its licence asks of a redistributor); and the three licence texts. It refuses to go on if a file is missing or differs: the four ONNX files from the hashes above, SD 1.5's three from `models.rs`'s pins (read from the Rust source, so the pins have one home), the export's `manifest.json` sources from `models.rs` too, and the licence texts from theirs. The folder is built beside its destination and renamed in only once checked again from disk; the default is `~/.local/share/zyme/lite/onnx-release`, beside the models (a path in the repo is refused, except under the gitignored `target/`). `--check <folder>` checks a downloaded folder against its manifest. Run on the real export (25 November 2026): 13 assets, 4,074,093,066 bytes; the parts joined hash to the `unet.onnx.data` above; parts `684a0e2878ecd8c15a902db6c78c30ab65dc94135ea44ced909590490331bcc3` and `85fa0271b8cdc06917fd770ccebca10c3d3087863e18d939aa5658e1e3931e05`. The cut, the join, the manifest and the refusals are tested on small files by `python3 tools/test_bundle_onnx.py` (from `blendbench/`, by hand; not in CI, which runs no Python).
  - **The licence texts** are kept in `blendbench/tools/onnx_release/` beside `NOTES.md`'s template, read on 25 November 2026. None of the three Hugging Face repositories holds a licence file at its pinned revision; their model cards name the licence. SD 1.5's is the CreativeML Open RAIL-M text its model card links to (the Space `CompVis/stable-diffusion-license`, `license.txt`); the LCM LoRA's card says only `openrail++`, so its text is the CreativeML Open RAIL++-M as published with `stabilityai/stable-diffusion-xl-base-1.0`; TAESD's card says MIT, and the text is TAESD's own repository's (`github.com/madebyollin/taesd`). Each is pinned by commit and SHA-256 in the script.
  - **The fetch from the release** ([411]): with `--engine ort`, `--fetch` and the first `--run` bring the engine's seven files from one release of this repo, its tag pinned once in `models::RELEASE` (`zyme-os-20261125-zyme-lite-fetch`, the ISO release that first carries the bundle; another tag is a one-line edit), each file at its pinned size and SHA-256 (`ORT_MODELS`, `FILES`' own pins for the text encoder and the tokenizer's two, into the models folder; `ONNX_FILES` into `<models>/onnx`, or the folder `--onnx` names). The size line counts what is still missing, about 4.1 GB from empty. Candle's fetch is unchanged, from Hugging Face, and candle is still the default.
    - **The split file:** `unet.onnx.data`'s two parts come down in order into one part-file, `.unet.onnx.data.part`, hashed as they arrive; each part is checked against its own pin as it ends (a bad one is cut off the part-file, the parts before it kept), the whole against the export's, and it is renamed in only if whole and matching. A fetch cut off resumes where the part-file ends, inside a part (an HTTP range) or at the start of the next; one progress line for the file, never one a part.
    - **Public or private, the same code** (`release.rs`): with no token in the environment an asset is asked for at its public address, `github.com/<owner>/<repo>/releases/download/<tag>/<asset>`. With one in **`ZYME_LITE_GITHUB_TOKEN`**, the release is looked up once by its tag through the REST API (`GET /repos/{owner}/{repo}/releases/tags/{tag}`) and each asset asked for by its id (`GET /repos/{owner}/{repo}/releases/assets/{id}`, `Accept: application/octet-stream`), which answers with the bytes or a redirect to a signed storage address. Its own variable, not `GH_TOKEN`, so a token set for something else is never sent unasked. Without a login, a private repo answers 404, and the refusal says the release may be private and names the variable. The day the repo goes public, nothing changes: unset the variable, or leave it.
    - **The token goes to GitHub alone:** read from the environment only, never written, printed or put in an address or a message. The request that carries it follows no redirect itself; the redirect is followed by a request made afresh without it, so the storage host never sees the token whatever the HTTP client's own rules (tested against two servers on 127.0.0.1: `the_token_never_reaches_the_redirects_host`).
    - **A second source later:** a fetch asks each `release::Source` in turn for an asset; the author's mirror (`{base}/{asset}`) would be a second variant, tried after GitHub. None is added.
    - **Tested without the network**, on servers bound to 127.0.0.1 inside the tests: the pins, the joining, the resume inside a part and at a part's boundary, a corrupted part, asset or part-file refused, the plain refusal without a login, a refused token, the token kept off the redirect's host. *Not checked against the real release, which isn't published yet.*
  - **ONNX Runtime's CPU memory arena is off** (memory pattern on): on the full-size UNet with random weights it held 4.9 GB at peak instead of 6.5 GB, with no slower step after the first.
  - **Checked with random weights and with the real ones:** each graph, exported from SD 1.5's configs with random weights (`--self-test`), matches PyTorch through the Rust engine's own code path (an ignored test, `ZYME_LITE_ONNX_REFERENCE`; it passes on the desktop too). On the real export, whole blends on ONNX Runtime give stack B's picture closer than candle does: 0.00 of 255 mean difference, 76–80 dB PSNR (§6). Nothing in the engine or the scripts needed changing for the real weights.
- **[leaning] The tokenizer is CLIP's BPE written out** (`tokenizer.rs`) over SD 1.5's own `vocab.json` and `merges.txt`: the `tokenizers` crate reads a `tokenizer.json` that SD 1.5's repository doesn't have. Checked against transformers' ids (an ignored test, needing the weights).

## 4. Open questions

- **[open] The verdict below:** build [404] on candle, on `ort`, or stop. The desktop reading of B, K and L (§6) leans `ort`; the verdict waits for the author's quiet bare-metal run.
- [open] Licence: SD 1.5 is CreativeML OpenRAIL-M, with use-based terms, to be read before Zyme ships or serves it (blendbench's open question, still open), and before the repo, and with it the release holding the ONNX files, goes public. The texts are in `blendbench/tools/onnx_release/`; [410]'s report (#718) names the terms that read as unclear for a redistributor.
- [open] Minimum machine for Hello (`X-Zyme-Needs-RAM`) once the runtime is settled.

## 5. Ideas

- [idea] Compute the prompt's embedding once after the download and keep it (77 × 768 floats, 236 KB): the text encoder (492 MB) need never be loaded again, or fetched at all if the embedding were pinned too.
- [idea] fp16 weights on disk (half the download), widened to f32 at load.

## 6. Research: the measurements

**Machine and conditions.** Not the Surface: the author's desktop, an AMD Ryzen 9 3900X (12 cores, 24 threads, Zen 2: AVX2, **no AVX-512**), 62 GB RAM, Arch Linux (kernel 7.2), governor `schedutil`, every stack on 4 threads (`OMP_NUM_THREADS` / `RAYON_NUM_THREADS`), CPU only. Stack B from `requirements-chain-b.txt` (torch 2.15.0+cpu, diffusers 0.39.0); K and L are one binary, `cargo build --release -p zyme-lite --features ort` (the workspace's release profile, generic x86-64: no `-march=native`), candle 0.11.1, `ort` 2.0.0-rc.15 on ONNX Runtime 1.31.1 (the export venv's `libonnxruntime.so.1.31.1`, through `ORT_DYLIB_PATH`). **Quiet, as far as a desktop goes:** everything was compiled first; before each session, no `cargo`, `rustc`, `zbuild`, `mksquashfs`, `podman` or `qemu-system` process and a 1-minute load under 2; a monitor every 2 s throughout. The one other load was a browser left open, about half a core, and one 2-second spike of another agent. A second session (`lite_405b`) was half overlapped by another session's whole-disk search and a process at up to 2.4 cores: its overlapped runs are left out below (they read the same, within 3%).

**blendbench run `lite_405`** (`results.csv`, machine `ryzen9-3900x-4threads`, 14:11–14:24): `./run_bench.sh --chains B,K,L --repeat 3 --seed 790363358`, three pairs of synthetic pictures (landscape + collage, figure + collage, landscape + figure), blendbench's settings and prompt, each chain in its own process per round: load, one untimed warm-up, three timed runs, the median logged; 20 s apart.

| | Stack B (PyTorch) | Chain K (candle) | Chain L (ONNX Runtime) | Gate (B + 20%, here) |
| --- | --- | --- | --- | --- |
| Load | 6.5–7.8 s | 3.9–9.3 s (9.3 cold) | **3.3 s** | — |
| A picture, the three rounds' medians | **9.24, 9.39, 9.36 s** | **26.5, 27.2, 26.8 s** | **9.03, 9.05, 9.15 s** | 11.2 s |
| Every timed run (9 each, + 6 / 3 / 3 clean ones from `lite_405b`) | 9.23–9.59 s | 26.4–27.7 s | 8.97–9.16 s | |
| ÷ B | 1 | 2.9× | **0.97×** | 1.2× |
| Peak RAM (the harness's `ru_maxrss`, MiB) | **5,118–5,133** | **4,841–4,978** | **4,987–5,086** | 6,160 |
| Same picture as B? | | 0.01–0.02 of 255 mean difference, 65–67 dB PSNR | **0.00 of 255, 76–80 dB PSNR** | look like B's |

L and K differ from each other as K from B (0.01–0.02 of 255, 65–67 dB): L is stack B's picture to float rounding, K to a little more. For reference, the Surface ran stack B at 10.1 s and 5.4 GB; this machine runs it at about the same speed. The first picture after load (the warm-up, not timed) is a little slower on L: 9.3–10.8 s.

**Where the time goes** (one picture, quiet, 4 threads; B from `lite_403`, K and L from `tools/lite_engines.sh` on figure + collage, the median of three):

| Stage | Stack B | Chain K | Chain L | K ÷ B | L ÷ B |
| --- | --- | --- | --- | --- | --- |
| VAE encode, 512 × 512 | 3.1 s | 8.0 s | 3.2 s | 2.6× | 1.0× |
| UNet, each of 2 steps | 2.9 s | 8.0–8.4 s | 2.6–2.8 s | 2.8× | 0.9–1.0× |
| TAESD decode | 0.46 s | 2.3 s | 0.36 s | 5× | 0.8× |
| **Total** | **9.4 s** | **27.0 s** | **8.9 s** | **2.9×** | **0.95×** |

- **candle's CPU convolution is K's main loss.** Measured alone (4 threads): a 3 × 3 convolution over 512 × 512 at 128 channels runs at 20 GFLOP/s, at 64 channels 10, at 64 × 64 with 320 channels 175, where its matrix product runs at about 350. Before the port's own convolution (`conv.rs`: nine shifted matrix products, 5–7× quicker at full size), the VAE encode took 27 s and TAESD 8.8 s. The UNet is candle-transformers' own, at 64 × 64 and below, so it keeps candle's convolution.
- **The UNet, span by span** (candle, one step, 7.5 s): convolutions 4.1 s (66 of them), attention 2.0 s (softmax 0.6 s), feed-forward 0.8 s. A scratch fork of candle's UNet onto the quick convolution took a step to 5.7 s; not kept (2,000 lines copied, and the whole would still be about 21 s, 2.2× B).
- **ONNX Runtime matches PyTorch stage for stage** (measured), and the shared Rust around the three model calls (scheduler, random numbers, pictures) adds nothing that shows. Why, inferred rather than measured: both hand convolution and matrix products to tuned AVX2 kernels (MLAS here, oneDNN in PyTorch), where candle has its own.
- **Memory:** K is lightest, 4,841–4,978 MiB, from dropping the text encoder after the prompt, never loading the VAE's decoder, and reading weights instead of mapping them. L keeps those savings but ONNX Runtime holds a little more (its graphs and buffers, presumably): 4,987–5,086 MiB, still 1–3% under B's 5,118–5,133. `--bench`'s own count (`VmHWM`, bytes) reads the same: K 5.15 GB, L 5.23 GB, figure + collage.
- **Earlier, `lite_403`** (B and K only, on a busy desktop, load 4–24): B 9.2–10.1 s quiet and 23.6 s busy, K 28.2–28.4 s and 45.3 s; this quiet session's K (26.4–27.7 s) agrees with that run's quiet rounds.

**Threads and spinning ([414], 26 November 2026).** The same desktop, chain L's binary (`--features ort`, ONNX Runtime 1.31.1 through `ORT_DYLIB_PATH`), one synthetic pair (landscape + collage, 512 × 512), seed 790363358, `--bench … --repeat 3`, spinning on and off alternated, two rounds. *Not quiet:* other agents' sessions held the 1-minute load at 3.1–4.7 throughout, so read the figures against each other, not against the tables above.

| Threads | Spinning | A picture, the two rounds' medians | CPU for the whole run (load, warm-up, 3 pictures) |
| --- | --- | --- | --- |
| 4 | on (ONNX Runtime's default) | 9.26, 9.11 s | 155, 152 s |
| 4 | off | 9.49, 9.28 s (+2.5%, +1.9%) | 146, 144 s (−6%, −5%) |
| 6 | on | 7.70, 7.64 s | 192, 190 s |
| 6 | off | 7.91, 7.86 s (+2.7%, +2.9%) | 171, 170 s (−11%) |

- **Spinning is off.** It costs 2–3% a picture, inside the 3% the issue allowed, and gives back 5–11% of the CPU; every run off was a little slower, so the loss is real, only small. Re-measure on the G15, where the load it hid was the complaint.
- **The default holds:** mid-picture, `top -H` counted the threads above 20% of a core: before [414], at ONNX Runtime's default, 24 (every logical core); now 6 at the default (half of 12), 2 with `--threads 2`, 2 with `RAYON_NUM_THREADS=2`.
- **6 threads beat 4 here** (7.6–7.9 s against 9.1–9.5 s), so on this desktop the default is quicker than §6's 4-thread figures; whether 8 or 12 would be quicker still wasn't measured.
- **The pictures are unchanged:** for the seed above, the ONNX Runtime picture before [414] (4 threads) and after (4 and 6 threads, spinning on or off) is byte-identical, and so is the picture at 2 threads; candle's at 4 threads too. Only ONNX Runtime's old default (no count given, 24 threads busy) made one a hair apart: 0.0000 of 255 mean difference, 96 dB PSNR, a few pixels rounded the other way, so a run with no count given moves from that picture to this one.

**Verdict: [leaning] build [404] on `ort`; keep candle as the switch's other side, not the default.** On this desktop, chain L clears every line of the gate: 0.97× stack B's time a picture (the gate allowed 1.2×), 0.97–0.99× its peak RAM (1.2× allowed), half its load time, and stack B's picture to float rounding. Candle stays correct and the lightest, but 2.9× slower, and closing that means writing an inference engine's kernels inside Zyme. *A desktop reading, not the verdict:* one machine with AVX2 and no AVX-512, a browser open, synthetic pictures; the author's own bare-metal run of B, K and L decides, and the gate was set on the Surface, where MLAS and PyTorch may part differently.

**What `ort` costs, as built ([405], packaged by [409]):** ONNX Runtime 1.31.1's CPU library is 29.4 MB (`libonnxruntime.so.1.31.1`), opened at run time, nothing fetched at build time. Zyme ships it as `zyme-onnxruntime` (`core/distro.md`), the very file measured here (the same SHA-256 as the export venv's). Debian trixie does package ONNX Runtime, but 1.21 (`libonnxruntime1.21`, soname `libonnxruntime.so.1.21`, built against Debian's own oneDNN, XNNPACK and protobuf): not the runtime measured, and the ruling is one Zyme package. The exported files are 3.58 GB (the UNet's weights 3.44 GB, the VAE encoder 137 MB, TAESD's decoder 4.9 MB; hashes in §3), on top of the 0.5 GB the engine still reads (the text encoder and the tokenizer's files); the 3.4 GB UNet safetensors, the LoRA and the full VAE aren't needed for `ort` once exported. `cargo deny` passes (`ort` and `ort-sys` are MIT or Apache-2.0, plus `libloading`). Nothing assumes AVX-512: the release profile stays generic x86-64 and ONNX Runtime's MLAS picks its kernels at run time. The export needs about 9 GB of RAM once (8.9 GB peak, 57 s here). They are to be hosted as the assets of a GitHub release (§2), laid out by `blendbench/tools/bundle_onnx.py` (§3); nothing is attached until that release is published.

**Lite's prompt** ("mixed media collage artwork"): run `lite_403_art`, the same seed, B and K given it, on a synthetic figure with a synthetic collage and on a picture from `~/Zyme` with a synthetic landscape: again the same pictures (65 and 69 dB PSNR between B and K), B 9.1 s and K 28.3 s a picture, peaks 5.13 and 4.9 GB. The figure and collage came out as a cut-paper collage, flat colour and stripes kept, the face redrawn as a paper cut-out. One pair is too few to settle the prompt; [404] should look at it on real Zyme art.

## 7. MVP

**Built 23 November 2026** (`crates/zyme-lite/` 0.1.0, #698), the second engine added 24 November (0.2.0, [405]): the library above and the command line,

```text
zyme-lite --run <a> <b> | <folder> [--out <folder>] [--seed <n>] [--models <folder>] [--engine candle|ort] [--onnx <folder>] [--threads <n>]
zyme-lite --fetch [--models <folder>] [--engine candle|ort] [--threads <n>]
zyme-lite --bench <mixed.png> | <a> <b> --out <file.png> --seed <n> --timings <file.json> [--prompt] [--steps] [--strength] [--repeat] [--engine] [--onnx] [--threads]
zyme-lite --diff <a.png> <b.png>
```

**Comparing the engines on one machine** (needs `--features ort` and the export, §3):

```text
cargo build --release -p zyme-lite --features ort
export ORT_DYLIB_PATH=<the libonnxruntime.so.1.31.1 in the export venv's onnxruntime/capi/>
blendbench/tools/lite_engines.sh <a> <b> --threads 4      # both engines: load, median picture time, peak RAM, then --diff
cd blendbench && ./run_bench.sh --chains B,K,L          # stack B, candle (K) and ONNX Runtime (L) through the harness
```

`--bench`'s timings now carry `engine`, `threads` and `peak_rss_bytes` (the process's high-water mark, `VmHWM`, on Linux). With `--engine ort`, `--fetch` and `--run` fetch the seven files it reads from its GitHub release (§3), not candle's.

**Trying it in a booted ISO** ([409], [411]): `zyme-lite` is installed with `zyme-desktop`, ONNX Runtime with it, so no `ORT_DYLIB_PATH`. Either engine needs only the network:

```text
zyme-lite --fetch                    # candle: 4.4 GB from Hugging Face
zyme-lite --run a.png b.png
zyme-lite --fetch --engine ort       # ort: 4.1 GB from the GitHub release
zyme-lite --engine ort --run a.png b.png
```

**While the repo is private,** the release answers only a login: give the fetch a GitHub token that can read `stewratt/ZymeOS` (a fine-grained token with read access to the repository's contents, or a classic one with `repo`), in the environment only, for the one command:

```text
ZYME_LITE_GITHUB_TOKEN=<token> zyme-lite --fetch --engine ort
```

Without it the fetch stops at the first file with a refusal that names the variable. The token isn't kept anywhere; the files, once there, need none (`--run` only checks them).

**Carrying the files by hand is the fallback** (no network in the machine, or the release not published yet): `--onnx <folder>` names wherever the four ONNX files are, and they are checked against the same pins (a folder that doesn't match is refused, not used); the three other files come by `--fetch --engine ort --onnx <folder>` (which then downloads only what's missing, in either folder), by candle's `zyme-lite --fetch` (they are among its seven, from Hugging Face), or by hand into the models folder. In the VM (`vm/README.md`) the repo is shared as the 9p tag `zyme`, so the export can be copied into the repo's gitignored `target/` on the host and read from there:

```text
# host: cp -r ~/.local/share/zyme/lite/models/onnx target/lite-onnx
sudo mount -t 9p -o trans=virtio zyme /mnt
zyme-lite --engine ort --run a.png b.png --onnx /mnt/target/lite-onnx
```

On bare metal, a USB stick does the same. A full blend wants about 5 GB of RAM.

`--run` fetches the weights on first use (progress on stderr), writes `<a>+<b>-<stamp>.png` into `--out` or Lite's `io.json` output (`lite`, `~/Lite`), records it as made from `a` (with `b` named) in the folder's `.zyme-library.json`, and prints its path, as `zyme-matte --run`. Threads: `--threads`, else `RAYON_NUM_THREADS`, else half the physical cores, 1 to 8 (§3). Tested without the network or weights: the random numbers against PyTorch's, the LCM timesteps, ᾱ and step against diffusers', the tokenizer on a small vocabulary, the safetensors reader and the LoRA fusion, the quick convolution against candle's, the pixel mix and fit, the draw of two, the ledger and hash check, the argument parsing and the write with its lineage.

## 8. Connects to

- **blendbench:** chain K (`blendbench/chains/K.py`) and chain L, the same binary with `--engine ort` (`chains/L.py`); `tools/export_onnx.py` makes chain L's ONNX files and has a `--self-test` that needs no weights; `tools/bundle_onnx.py` lays them out as a release's assets; `tools/lite_engines.sh` runs both engines without Python; `run_chain.py` takes a self-timed chain's own timings, and the harness gained `--machine`, `--prompt` and `--repeat`; `tools/compare.py` sets two chains' pictures side by side in numbers.
- **io:** its output folder (`io.json`, `lite`), `Draw`, the stamp, `record_derived`.
- **matte:** the pattern followed: headless `--run`, weights fetched on first use against a pinned SHA-256.
- **file-format:** a `.zyme` input is flattened.
- **zyme-onnxruntime:** the ONNX Runtime library `--engine ort` opens, the package Lite's `.deb` depends on (`core/distro.md`).
