"""Chain A: SD 1.5 + LCM LoRA, PyTorch CPU, full VAE, fp32 (baseline)."""
from chains._sd15 import build_pipeline, generate

PIPE = None


def load():
    global PIPE
    PIPE = build_pipeline(base="sd15", tiny_vae=False)


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance)
