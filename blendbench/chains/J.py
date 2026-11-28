"""Chain J: SDXS-512-0.9, one denoising step (img2img).

SDXS is distilled from SD-Turbo (SD 2.1 family, its own OpenCLIP text encoder)
for ONE step from pure noise. diffusers img2img runs int(steps * strength)
steps, so the harness's steps=4, strength=0.5 would give 2 steps. Instead we
use SD-Turbo's img2img recipe: steps=2, strength=0.5 -> exactly one step,
starting halfway down the schedule (t=499), same start point as the others.
"""
from pathlib import Path

import torch
from diffusers import AutoencoderKL, EulerDiscreteScheduler, StableDiffusionImg2ImgPipeline

MODEL = Path(__file__).resolve().parent.parent / "models" / "sdxs-512-0.9"
FULL_VAE_ENCODER = True   # see notes in the Phase 5 summary

PIPE = None
NOTES = ""


def load():
    global PIPE
    PIPE = StableDiffusionImg2ImgPipeline.from_pretrained(
        MODEL, torch_dtype=torch.float32, safety_checker=None, requires_safety_checker=False)
    # model_index.json says PNDM, but the shipped config is Euler "trailing" (SD-Turbo style).
    PIPE.scheduler = EulerDiscreteScheduler.from_config(PIPE.scheduler.config)
    PIPE.taesd = PIPE.vae                     # SDXS's own decoder is TAESD
    if FULL_VAE_ENCODER:
        PIPE.vae = AutoencoderKL.from_pretrained(MODEL / "vae_large", torch_dtype=torch.float32)
        PIPE.vae.decoder = None               # only its encoder is used
    PIPE.set_progress_bar_config(disable=True)


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    global NOTES
    sdxs_steps = max(1, round(1 / strength))  # 2 for strength 0.5 -> 1 real step
    NOTES = f"1 step (steps={sdxs_steps}, strength={strength}); encoder={'full VAE' if FULL_VAE_ENCODER else 'TAESD'}"
    generator = torch.Generator("cpu").manual_seed(seed)
    with torch.inference_mode():
        latents = PIPE(prompt=prompt, image=blended_image, num_inference_steps=sdxs_steps,
                       strength=strength, guidance_scale=guidance, generator=generator,
                       output_type="latent").images
        decoded = PIPE.taesd.decode(latents).sample
    return PIPE.image_processor.postprocess(decoded, output_type="pil")[0]
