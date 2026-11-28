"""Shared helpers for the stable-diffusion.cpp chains (H, I).

sd-cli is a one-shot program (load, generate, exit), so each run() starts it
as a subprocess. It loads weights lazily during the run; we sum its own
"loading tensors completed, taking Xs" log lines into LAST_LOAD_S so
run_chain.py can report load and generation time separately.
"""
import re
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SD_CLI = ROOT / "vendor" / "stable-diffusion.cpp" / "build" / "bin" / "sd-cli"
LORA_DIR = ROOT / "models" / "sd-cpp-loras"
THREADS = 4

LAST_LOAD_S = 0.0


def sdcpp_strength(steps, strength):
    """Strength for sd-cli that runs the same denoising steps as diffusers.

    diffusers img2img runs int(steps * strength) steps.
    sd-cli runs floor(steps * s) + 1 steps (see src/api/templates/image_helpers.dgl).
    So we need floor(steps * s) = int(steps * strength) - 1; pick the middle of
    that interval. For steps=4, strength=0.5 this gives 0.375 -> 2 steps.
    """
    target = int(steps * strength)
    return (target - 0.5) / steps


def check_files(model_path):
    for p in (SD_CLI, model_path, LORA_DIR / "lcm-lora-sdv1-5.safetensors"):
        if not Path(p).exists():
            raise FileNotFoundError(p)


def generate(model_path, blended_image, seed, prompt, steps, strength, guidance):
    global LAST_LOAD_S
    with tempfile.TemporaryDirectory() as tmp:
        inp, out = Path(tmp) / "in.png", Path(tmp) / "out.png"
        blended_image.save(inp)
        cmd = [str(SD_CLI), "-m", str(model_path),
               "--lora-model-dir", str(LORA_DIR),
               "-p", prompt + "<lora:lcm-lora-sdv1-5:1>",
               "-i", str(inp), "-o", str(out),
               "--sampling-method", "lcm",
               "--cfg-scale", str(guidance),
               "--strength", str(sdcpp_strength(steps, strength)),
               "--steps", str(steps),
               "-s", str(seed), "-t", str(THREADS),
               "-W", str(blended_image.width), "-H", str(blended_image.height)]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        print(proc.stdout[-3000:], proc.stderr[-3000:])  # goes to chainX.log
        if proc.returncode != 0 or not out.exists():
            raise RuntimeError(f"sd-cli failed with exit code {proc.returncode}")
        log = proc.stdout + proc.stderr
        LAST_LOAD_S = sum(float(s) for s in re.findall(r"loading tensors completed, taking ([\d.]+)s", log))
        return Image.open(out).convert("RGB")
