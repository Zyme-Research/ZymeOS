"""Run ONE chain on ONE blended image, then exit.

Called by run_bench.py as a subprocess so each chain gets a fresh process:
its memory is fully freed on exit and a crash can't take down the harness.

Writes a JSON result file: {"load_s": ..., "gen_s": ..., "notes": ...}
"""
import argparse
import importlib
import json
import os
import sys
import time

parser = argparse.ArgumentParser()
parser.add_argument("--chain", required=True)
parser.add_argument("--input", required=True)
parser.add_argument("--seed", type=int, required=True)
parser.add_argument("--out", required=True)
parser.add_argument("--result", required=True, help="path for the JSON timings")
parser.add_argument("--prompt", default="a detailed, coherent photograph")
parser.add_argument("--steps", type=int, default=4)
parser.add_argument("--strength", type=float, default=0.5)
parser.add_argument("--guidance", type=float, default=1.0)
parser.add_argument("--threads", type=int, default=4)
parser.add_argument("--repeat", type=int, default=1, help="timed runs after the warm-up; the median is logged")
args = parser.parse_args()

# Thread count must be set before torch/numpy are imported.
os.environ.setdefault("OMP_NUM_THREADS", str(args.threads))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from PIL import Image  # noqa: E402

t0 = time.perf_counter()
chain = importlib.import_module(f"chains.{args.chain}")
if "torch" in sys.modules:  # only PyTorch-based chains; don't drag torch into the others
    sys.modules["torch"].set_num_threads(args.threads)
chain.load()
load_s = time.perf_counter() - t0

blended = Image.open(args.input).convert("RGB")
gen_args = dict(blended_image=blended, seed=args.seed, prompt=args.prompt,
                steps=args.steps, strength=args.strength, guidance=args.guidance)

if getattr(chain, "SELF_TIMED", False):
    # A chain in another process that loads once, warms up and times itself
    # (chain K, the Rust port): its own numbers, the same three columns.
    image, load_s, warmup_s, gen_s = chain.bench(**gen_args, threads=args.threads, repeat=args.repeat)
else:
    # Warm-up: absorbs one-off costs (kernel selection, caches). Not timed.
    t0 = time.perf_counter()
    chain.run(**gen_args)
    warmup_s = time.perf_counter() - t0

    # Timed: the median of --repeat runs (1 unless asked).
    runs = []
    for _ in range(args.repeat):
        t0 = time.perf_counter()
        image = chain.run(**gen_args)
        runs.append(time.perf_counter() - t0)
    gen_s = sorted(runs)[len(runs) // 2]
    if args.repeat > 1:
        chain.NOTES = (getattr(chain, "NOTES", "") + f"; runs {[round(r, 2) for r in runs]}").lstrip("; ")

# Chains that load weights inside run() (stable-diffusion.cpp) report that
# time themselves; move it from generation to load so columns mean the same.
if hasattr(chain, "last_load_s"):
    load_s += chain.last_load_s()
    gen_s -= chain.last_load_s()

image.save(args.out)
with open(args.result, "w") as f:
    json.dump({"load_s": load_s, "warmup_s": warmup_s, "gen_s": gen_s,
               "notes": getattr(chain, "NOTES", "")}, f)
print(f"[{args.chain}] load {load_s:.1f}s  warmup {warmup_s:.1f}s  gen {gen_s:.1f}s")
