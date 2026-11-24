"""Chain C: OpenVINO int8 LCM-Dreamshaper-v7 + full VAE."""
from chains._ov import build_pipeline, generate

PIPE = None


def load():
    global PIPE
    PIPE = build_pipeline()


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance)
