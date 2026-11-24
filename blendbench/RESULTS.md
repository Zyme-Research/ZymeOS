# blendbench: CPU image-blend benchmark (Surface Laptop 3)

Nov 23, 2026 · exported from the author's write-up (which has the chart and roadmap drawings; this file has the same content as text). Copied into Zyme OS as `blendbench/` by [403]: the author's own artworks are named here as pairs 1–3, not by file. Chain K, the Rust port (on candle), chain L (the same port on ONNX Runtime, from `tools/export_onnx.py`'s files; [405]) and their numbers: `apps/lite.md`.

## Summary

Use **chain B** (SD 1.5 + LCM LoRA in PyTorch, TAESD decoder) as the blend engine: it stayed truest to both inputs on real Zyme art, makes an image in about 10 s, and peaks at 5.4 GB RAM.

- **Runner-up for 8 GB laptops: chain H** (stable-diffusion.cpp, q8_0 GGUF). Peaks at 3.8 GB, but takes about 62–70 s per image and reinterprets the inputs heavily.
- **Good but too big: chain D** (OpenVINO LCM-Dreamshaper + TAESD). About 9 s, but a 7.5 GB peak rules out 8 GB machines.
- **Not usable as tested:** the distilled UNets (E, F, G) and the one-step SDXS (J) are fast and lean, but their img2img output is blurry.

Ten chains were tested over six phases plus a real-art round on one Surface Laptop 3, CPU only. All numbers below come from `results.csv` in the project; every run's images are kept under `outputs/<run>/`.

## Test setup

Every chain got the same blended picture and the same settings; only the stack underneath changed.

| Item | Value |
| --- | --- |
| Machine | Surface Laptop 3, Intel i7-1065G7 (4 cores / 8 threads), 15.2 GB RAM, Debian Trixie |
| Power | USB-C mains, CPU limits at maximum (PL1 25 W, PL2 61 W) |
| Compute | CPU only, 4 threads; the Iris Plus iGPU was not used |
| Software | Python 3.11 venv (uv), torch 2.15 CPU, diffusers 0.39, transformers 5.5.4, openvino 2026.4.1, optimum-intel 2.2, stable-diffusion.cpp commit 3b12781 |

**Blend method (identical for every chain):**

1. Pick image A and image B; resize and centre-crop both to 512×512.
2. Pixel-blend 50/50 with Pillow and save `input_blend.png`.
3. LCM img2img: 4 steps, strength 0.5 (2 real denoising steps), guidance 1.0, prompt "a detailed, coherent photograph", fixed seed.
4. Save the output; log load time, generation time and peak RAM.

**Fair timing:** each chain runs in its own subprocess, so its memory is freed on exit and a crash cannot affect the next. One untimed warm-up generation runs before the timed one, with a 20 s cooldown between chains. Peak RAM comes from `os.wait4()` on that one process (and its children), not the parent's running maximum.

**Record keeping:** each run writes to `outputs/<name>/round_XX/` and refuses to overwrite an existing folder. It saves a `run_settings.json` (settings, seed, image pairs, power state) and appends one row per chain to `results.csv`.

## Chains tested

Ten stacks were tested. They differ in runtime (PyTorch, OpenVINO, stable-diffusion.cpp), UNet size and decoder.

| Chain | Stack | Models | On disk |
| --- | --- | --- | --- |
| A | PyTorch fp32, full VAE | SD 1.5 + LCM LoRA (fused) | ~4.1 GB |
| **B** | **PyTorch fp32, full VAE encoder + TAESD decoder** | **SD 1.5 + LCM LoRA (fused) + TAESD** | **~4.1 GB** |
| C | OpenVINO, full VAE | LCM-Dreamshaper-v7 "int8" (only ~10% of UNet weights int8) | ~2.9 GB |
| D | OpenVINO + TAESD decoder | as C + TAESD converted to OpenVINO | ~2.9 GB |
| E | PyTorch + TAESD | segmind/small-sd + LCM LoRA (174/278 layers) | ~3.1 GB |
| F | PyTorch + TAESD | segmind/tiny-sd + LCM LoRA (143/278 layers) | ~1.1 GB |
| G | PyTorch + TAESD | nota-ai/bk-sdm-small + LCM LoRA (156/278 layers) | ~2.7 GB |
| H | stable-diffusion.cpp, full VAE | SD 1.5 q8_0 GGUF + LCM LoRA (at runtime) | ~3.1 GB |
| I | stable-diffusion.cpp, full VAE | SD 1.5 q4_0 GGUF + LCM LoRA (at runtime) | ~2.9 GB |
| J | PyTorch, full VAE encoder + TAESD decoder | SDXS-512-0.9, one step | ~2.8 GB |

Sizes are the model files each chain loads; the shared LCM LoRA (135 MB) and TAESD (10 MB) are counted where used.

## Results

B makes usable images in 10 s under 6 GB; H is leaner but 6× slower. One round each on the same blend and seed (runs `phase4`, A–I, seed 790363358, and `phase5`, J, same seed). An 8 GB laptop has roughly 6 GB free for the model (estimate).

| Chain | Generation time | Peak RAM | Output |
| --- | --- | --- | --- |
| **B · PyTorch + TAESD** | **10.1 s** | **5,367 MB** | **usable** |
| A · PyTorch, full VAE | 18.8 s | 5,671 MB | usable |
| C · OpenVINO, full VAE | 16.9 s | 8,032 MB | usable |
| D · OpenVINO + TAESD | 9.3 s | 7,516 MB | usable |
| E · small-sd + TAESD | 8.2 s | 4,077 MB | blurry |
| F · tiny-sd + TAESD | 7.5 s | 3,334 MB | blurry |
| G · bk-sdm-small + TAESD | 8.1 s | 3,710 MB | blurry |
| H · sd.cpp q8_0 | 61.8 s | 3,825 MB | usable |
| I · sd.cpp q4_0 | 65.1 s | 3,658 MB | usable |
| J · SDXS, one step | 5.8 s | 3,887 MB | blurry |

Load time is paid once per process: 1–2 s for sd.cpp (it loads lazily, during generation), 7–13 s for PyTorch and OpenVINO, and 19–33 s for E–G, whose LoRA is fused by hand on every load.

**Quality by phase (test images: a cat and astronaut figurines):**

- **Phase 1–2:** A and B sharp and coherent, but A/B gave the cat extra legs on one seed. C and D softer, Dreamshaper-style, consistently clean.
- **Phase 3:** E, F, G keep the layout but lose all detail: with half the LoRA, two steps do not finish denoising.
- **Phase 4:** H and I gave the sharpest cat, but moved furthest from the input and added a fake watermark. A and B had ghosting and grid artifacts on that seed.
- **Phase 5:** SDXS (J) is sharp in its own one-step text-to-image mode, but blurry as img2img.

Quality varies a lot by seed, so single rounds rank chains only roughly.

## Real-art test (Zyme images)

On three pairs of real Zyme artworks, B stayed closest to both inputs, and H/I, the best on the cat test, strayed furthest. Run `zyme_top4`, one round per pair, random seed per round.

| Chain | Median gen time | Peak RAM | Fits 8 GB laptop? |
| --- | --- | --- | --- |
| **B: SD 1.5 + TAESD** | **10.1 s** | **5.4 GB** | **Yes, tight** |
| H: sd.cpp q8_0 | 69.1 s | 3.8 GB | Yes |
| I: sd.cpp q4_0 | 70.3 s | 3.7 GB | Yes |
| D: OpenVINO + TAESD | 9.4 s | 7.5 GB | No |

| Pair | B | D | H / I |
| --- | --- | --- | --- |
| 1. a figure + a crimson print | Closest to the blend: dark, abstract, scratch lines kept | Rocky ravine; palette and torn-paper edge kept | Invented a dog |
| 2. two faces + a collage | **Best:** cut-paper collage style, pink/blue palette, faces as paper cut-outs | Pinned-photo collage, decent | Grid of ordinary photographs |
| 3. trees with red figures + an abstract | Kept red figures and dark shapes; messier | Painterly tree and figure | Portrait with collage blocks |

- **I against H:** near-identical compositions; I is slightly softer and saves only ~170 MB, so I is dropped.
- **Prompt bias:** the fixed prompt "a detailed, coherent photograph" pushes art towards photo-realism. A prompt such as "mixed media collage artwork" is likely to matter more than the choice of chain.
- **Timing note:** H/I ran ~10% slower than in Phase 4, and I took 106 s once, likely from heat over their long runs (not verified). B and D matched earlier timings.

Full-size outputs and contact sheets: `outputs/zyme_top4/round_01` to `round_03` (on the original machine; not in the code tarball).

## Issues found and how they were handled

Eleven problems came up; each was fixed or recorded, none hidden. Newest first.

| Phase | Issue | Handling |
| --- | --- | --- |
| Real art | Charger read offline at run start on USB-C power | Confirmed mains power and maximum CPU limits; harness now saves power state per run |
| 5 | SDXS is one-step from pure noise; img2img at strength 0.5 is blurry. Its `model_index.json` names the wrong scheduler | Used SD-Turbo's recipe (steps 2, strength 0.5 = 1 step) and forced Euler "trailing"; text-to-image control run was sharp |
| 4 | sd.cpp runs `floor(steps × strength) + 1` steps: 3 instead of 2 at strength 0.5 | Chain passes strength 0.375, giving the same 2 steps as diffusers |
| 4 | sd.cpp cannot block-quantize conv weights (ggml blocks run along the kernel width, 3 or 1) | Recorded: q8_0/q4_0 quantize only ~30% of the UNet, so both files are ~3 GB |
| 4 | `--lora-apply-mode immediately` crashes (`GGML_ASSERT`) on commit 3b12781 | Used the default runtime LoRA mode; sd.cpp not patched |
| 4 | sd.cpp is built with `-march=native` (AVX-512) | Recorded: each target laptop needs its own build |
| 3 | Outputs saved to one folder were overwritten each phase | Per-run folders that refuse to overwrite, plus a `run` column; Phase 1–2 images regenerated from their recorded seeds |
| 3 | diffusers refuses the LCM LoRA on distilled UNets; tiny-sd's up-blocks are numbered differently | Fused the LoRA by hand where shapes match and logged the rest; renumbering raised tiny-sd from 56 to 143 layers |
| 2 | The OpenVINO "int8" model keeps 2.36 GB of its UNet in fp32 | Recorded; full NNCF quantization left as a follow-up |
| 2 | optimum-intel, diffusers and huggingface_hub versions conflict | Resolved together: diffusers 0.39 + optimum-intel 2.2; `uv pip check` clean |
| 1 | TAESD as both encoder and decoder smeared img2img output | Full VAE encodes, TAESD only decodes (as specified) |

## Replicate chain B on another machine

Copy about 200 KB of code, then download 4.1 GB of models on the new machine; no model files need copying.

**1. Copy the code** (run on this machine, from the home folder):

```bash
tar czf blendbench-code.tgz --exclude=models --exclude=.venv --exclude=vendor \
    --exclude=outputs --exclude=inputs --exclude=__pycache__ blendbench
```

| File | Role |
| --- | --- |
| `run_bench.sh` | Activates the venv, sets 4 threads, runs the harness |
| `run_bench.py` | Harness: blend, run each chain, log to `results.csv`, contact sheets |
| `run_chain.py` | Runs one chain on one blend in its own process |
| `chains/_sd15.py`, `chains/B.py` (+ `chains/__init__.py`) | Chain B itself |
| `requirements-chain-b.txt` | Exact package versions used |
| `tools/download_chain_b.py` | Downloads chain B's models to the right paths |

The tarball includes the other chains' code too; they simply fail without their models, so always pass `--chains B`.

**2. Set up Python** (Debian or Ubuntu, on the new machine):

```bash
sudo apt install curl build-essential
curl -LsSf https://astral.sh/uv/install.sh | sh
tar xzf blendbench-code.tgz && cd blendbench
uv venv --python 3.11 .venv
uv pip install --python .venv/bin/python -r requirements-chain-b.txt \
    --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
```

Tested versions: torch 2.15.0+cpu, diffusers 0.39.0, transformers 5.5.4, huggingface_hub 1.21.0, accelerate 1.16.0, safetensors 0.8.0, peft 0.22.0, pillow 13.0.0, psutil 7.2.2.

**3. Download the models:** `.venv/bin/python tools/download_chain_b.py`

| Hugging Face repo | Files | Local path | Size |
| --- | --- | --- | --- |
| [stable-diffusion-v1-5/stable-diffusion-v1-5](https://huggingface.co/stable-diffusion-v1-5/stable-diffusion-v1-5) | `model_index.json`, `scheduler/*`, `tokenizer/*`, `feature_extractor/*`, `text_encoder/model.safetensors`, `unet/diffusion_pytorch_model.safetensors`, `vae/diffusion_pytorch_model.safetensors` (+ each folder's `config.json`) | `models/sd15/` | 4.0 GB |
| [latent-consistency/lcm-lora-sdv1-5](https://huggingface.co/latent-consistency/lcm-lora-sdv1-5) | `pytorch_lora_weights.safetensors` | `models/lcm-lora-sdv1-5/` | 129 MB |
| [madebyollin/taesd](https://huggingface.co/madebyollin/taesd) | `config.json`, `diffusion_pytorch_model.safetensors` | `models/taesd/` | 9.4 MB |

Skipped on purpose: the safety checker (1.2 GB) and the `.bin`, `.ckpt` and fp16 duplicates.

**4. Run it:**

```bash
./run_bench.sh --name first_test --chains B \
    --pair ~/Zyme/a.jpg ~/Zyme/b.jpg
```

Or fill `inputs/A/` and `inputs/B/` and use `--rounds N` for random pairs. Fixed settings (top of `run_bench.py`): 512×512, 4 steps, strength 0.5, guidance 1.0, prompt "a detailed, coherent photograph", 4 threads, 20 s cooldown. On the Surface Laptop 3 expect ~7 s load, ~10 s per image, 5.4 GB peak RAM.

**Optional: chain H, the 8 GB fallback.** Needs `cmake` and git, and about 7.5 GB more disk.

1. Build stable-diffusion.cpp on the target machine itself (it compiles for the local CPU): `git clone --recursive https://github.com/leejet/stable-diffusion.cpp vendor/stable-diffusion.cpp`, then `git checkout 3b12781 && git submodule update --recursive`, then `cmake -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build -j`, all inside that folder.
2. Download `v1-5-pruned-emaonly.safetensors` (4.3 GB) from the same SD 1.5 repo into `models/sd15-single/`.
3. Run `tools/convert_sdcpp_gguf.sh`: writes `models/sd15-gguf/sd15-q8_0.gguf` (3.2 GB) and links the LoRA into `models/sd-cpp-loras/`. The q4_0 file it also writes can be deleted.
4. Run with `--chains H` (needs `chains/_sdcpp.py`, `chains/H.py`).

## Next steps: a `zyme-blend` crate for Zyme OS

Port chain B to a pure-Rust crate, `zyme-blend`, built the way Zyme Matte is built, and gate each step on matching chain B's numbers in this benchmark.

**What Zyme already does (from the installed packages):**

- Zyme apps are Rust binaries shipped as Debian packages (`zyme-*`, version 0.x~git325).
- **Matte** runs its cutout model on-device with **tract**, a pure-Rust ONNX engine. It downloads the model on first use from a fixed URL, checked against a SHA-256 hash.
- Matte is a library, a window and a headless command line (`zyme-matte --run <file|folder|->`, one output path per line). Z and Promise reuse its library.
- Apps read pictures from an input folder (`~/Zyme`) and write to an output folder (`~/<App>`), all set through **zyme-io**.
- **Hello** rates each app on this machine (runs well / may be slow / won't run) from the RAM and graphics it asks for.

**Runtime options for the Rust port:**

| Option | What it is | For | Against |
| --- | --- | --- | --- |
| **candle** (Hugging Face) | Pure-Rust tensor library with SD 1.5 UNet, VAE and CLIP code | Same weights as chain B (safetensors); no C++; closest to the winner | CPU speed versus PyTorch unknown; LCM scheduler and TAESD to port |
| ort (ONNX Runtime) | Rust bindings to Microsoft's C++ runtime | Mature, fast CPU kernels; int8 tooling | Ships a large C++ library; ONNX export of UNet + fused LoRA needed |
| tract | Pure-Rust ONNX engine Matte already uses | Already in Zyme's build | Untested on a 3.4 GB UNet; likely slow and memory-heavy |
| stable-diffusion.cpp via FFI | C API over the chain H engine | Lowest RAM measured (3.8 GB) | 6× slower than B here; LoRA merge crash; native-CPU builds |
| OpenVINO bindings | Rust bindings over chain D's runtime | Fast (9 s) | 7.5 GB peak; large Intel-only runtime |

**Recommendation:** start with **candle**. It keeps the stack pure Rust like Matte, uses chain B's exact weights, and stays honest to the benchmark. Fall back to **ort** if candle's CPU speed or RAM misses chain B by a wide margin.

**Roadmap: each port phase must match chain B before the next starts.**

0. **Freeze the recipe (blendbench, Python).** Pre-fuse the LCM LoRA into the SD 1.5 UNet and save one safetensors file; settle the prompt. Save chain B reference outputs for the three Zyme pairs.
   - *Gate:* the fused file reproduces chain B's images.
1. **Rust prototype CLI on candle.** CLIP text encoder, UNet, full-VAE encoder, TAESD decoder, ported LCM scheduler, pixel blend. `zyme-blend --run a.jpg b.jpg` prints the output path, like `zyme-matte --run`.
   - *Gate:* its images look like chain B's on the same pairs.
2. **Benchmark it as chain K in blendbench.** `run_chain.py` calls the Rust CLI as a subprocess, as it does for sd.cpp: same harness, timing and RAM. Far slower or heavier than B: try the ort runtime instead.
   - *Gate (proposed):* within about 20% of chain B, 10.1 s and 5.4 GB.
3. **Package it the Zyme way.** Library, window and headless CLI; folders through zyme-io; model fetched on first use with a SHA-256 check. Debian package with a Hello RAM requirement, so 8 GB machines get an honest verdict.
   - *Gate:* installs and blends on a clean Zyme laptop.
4. **Reach the old laptops.** Portable build (AVX2, no AVX-512); fp16 weights to halve the download; test an 8 GB 2015 machine. Then decide: LAN blend server, desktop app, or both.

Blendbench stays the referee: the Rust build joins it as chain K, so it is judged with the same harness as chains A–J.

**Open questions:**

- [ ] Model hosting: the fused UNet is ~3.4 GB in fp32 (~1.7 GB in fp16). Host it on the Zyme server, or fetch from Hugging Face with a pinned hash?
- [ ] Licence: SD 1.5 is CreativeML OpenRAIL-M; check its use-based terms before Zyme ships or serves it.
- [ ] Prompt: keep "a detailed, coherent photograph" or move to an art prompt such as "mixed media collage artwork"? Test before porting.
- [ ] Where it runs: inside each Zyme laptop as an app, as a LAN blend server for other machines (the original goal), or both?
- [ ] Minimum machine: what Hello should require (B peaks at 5.4 GB; 8 GB laptops show ~7.6 GB usable).
- [ ] Older CPUs: 2015 laptops have AVX2 at most; the build must not assume AVX-512.
