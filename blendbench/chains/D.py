"""Chain D: OpenVINO int8 LCM-Dreamshaper-v7, decoded with an OpenVINO TAESD decoder."""
from chains._ov import build_pipeline, generate, load_taesd_decoder

PIPE = None
TAESD = None


def load():
    global PIPE, TAESD
    PIPE = build_pipeline()
    TAESD = load_taesd_decoder()


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return generate(PIPE, blended_image, seed, prompt, steps, strength, guidance, taesd=TAESD)
