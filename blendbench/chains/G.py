"""Chain G: nota-ai/bk-sdm-small + LCM LoRA (partial) + TAESD decoder."""
from chains._sd15 import build_pipeline, generate

PIPE = None
NOTES = ""


def load():
    global PIPE, NOTES
    PIPE = build_pipeline(base="bk-sdm-small", tiny_vae=True, partial_lora=True)
    NOTES = PIPE.lora_note


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance)
