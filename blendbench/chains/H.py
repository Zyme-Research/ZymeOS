"""Chain H: stable-diffusion.cpp, SD 1.5 q8_0 GGUF + LCM LoRA, full VAE."""
from chains import _sdcpp

MODEL = _sdcpp.ROOT / "models" / "sd15-gguf" / "sd15-q8_0.gguf"
NOTES = ""


def load():
    _sdcpp.check_files(MODEL)  # sd-cli loads weights itself, inside each run


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    global NOTES
    NOTES = f"sd-cli strength {_sdcpp.sdcpp_strength(steps, strength)} (= diffusers {strength})"
    return _sdcpp.generate(MODEL, blended_image, seed, prompt, steps, strength, guidance)


def last_load_s():
    return _sdcpp.LAST_LOAD_S
