"""Chain B: Chain A, but decode with the TAESD tiny decoder (full VAE still encodes)."""
from chains._sd15 import build_pipeline, generate

PIPE = None


def load():
    global PIPE
    PIPE = build_pipeline(base="sd15", tiny_vae=True)


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance)
