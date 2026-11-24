"""Chain K: chain B ported to Rust on candle (Zyme OS's `zyme-lite`, issue [403]).

Same weights, same method: full VAE encodes, TAESD decodes, the LCM LoRA fused,
the LCM scheduler, and PyTorch's own random numbers, so a seed gives what chain
B gives for it. The Rust binary loads once, warms up once and times its runs
itself (`zyme-lite --bench`), so this chain is SELF_TIMED: run_chain.py takes
its timings instead of timing run(). Peak RAM still comes from the harness's
os.wait4(), which counts this child.

Build it first, from the repository root:  cargo build --release -p zyme-lite
and fetch its weights once:                target/release/zyme-lite --fetch
ZYME_LITE_BIN and ZYME_LITE_MODELS point elsewhere if needed.
"""
import json
import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BINARY = Path(os.environ.get("ZYME_LITE_BIN", ROOT.parent / "target" / "release" / "zyme-lite"))
MODELS = os.environ.get("ZYME_LITE_MODELS")
SELF_TIMED = True
NOTES = ""


def load():
    if not BINARY.is_file():
        raise FileNotFoundError(f"{BINARY}: build it with cargo build --release -p zyme-lite")


def bench(blended_image, seed, prompt, steps, strength, guidance=1.0, threads=4, repeat=1):
    """Load, one untimed warm-up, `repeat` timed runs (median), in one process.

    Returns (image, load_s, warmup_s, gen_s)."""
    global NOTES
    image, NOTES, *times = run_binary(blended_image, seed, prompt, steps, strength, guidance,
                                      threads, repeat)
    return (image, *times)


def run_binary(blended_image, seed, prompt, steps, strength, guidance, threads, repeat,
               extra_args=(), extra_env=None):
    """One `zyme-lite --bench` process. Chain L adds its engine's flags and environment.

    Returns (image, notes, load_s, warmup_s, gen_s)."""
    if guidance != 1.0:
        raise ValueError("zyme-lite runs guidance 1.0 only (no classifier-free guidance), as chain B")
    with tempfile.TemporaryDirectory() as tmp:
        inp, out, timings = Path(tmp) / "in.png", Path(tmp) / "out.png", Path(tmp) / "timings.json"
        blended_image.save(inp)
        cmd = [str(BINARY), "--bench", str(inp), "--out", str(out), "--timings", str(timings),
               "--seed", str(seed), "--prompt", prompt, "--steps", str(steps),
               "--strength", str(strength), "--repeat", str(repeat)]
        if MODELS:
            cmd += ["--models", MODELS]
        cmd += list(extra_args)
        env = dict(os.environ, RAYON_NUM_THREADS=str(threads), **(extra_env or {}))
        proc = subprocess.run(cmd, capture_output=True, text=True, env=env)
        print(proc.stdout[-3000:], proc.stderr[-3000:])  # goes to chainK.log (chainL.log)
        if proc.returncode != 0 or not out.exists():
            raise RuntimeError(f"zyme-lite failed with exit code {proc.returncode}")
        data = json.loads(timings.read_text())
        notes = data.get("notes", "") + (f"; runs {data['gen_runs']}" if repeat > 1 else "")
        image = Image.open(out).convert("RGB")
        return image, notes, data["load_s"], data["warmup_s"], data["gen_s"]


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return bench(blended_image, seed, prompt, steps, strength, guidance)[0]
