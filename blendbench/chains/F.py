"""Chain F: segmind/tiny-sd + LCM LoRA (partial) + TAESD decoder.

tiny-sd drops SD 1.5's lowest-resolution level (down_blocks.3 / up_blocks.0),
so its up_blocks.N is SD 1.5's up_blocks.N+1: hence up_block_offset=1.
"""
from chains._sd15 import build_pipeline, generate

PIPE = None
NOTES = ""


def load():
    global PIPE, NOTES
    PIPE = build_pipeline(base="tiny-sd", tiny_vae=True, partial_lora=True, up_block_offset=1)
    NOTES = PIPE.lora_note + " (up_blocks renumbered +1)"


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance)
