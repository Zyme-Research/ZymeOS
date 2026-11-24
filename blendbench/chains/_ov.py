"""Shared helpers for the OpenVINO chains (C, D).

Not a chain itself (the leading underscore keeps it out of the chain list).
"""
from pathlib import Path

import numpy as np
import openvino as ov
from optimum.intel import OVStableDiffusionImg2ImgPipeline
from PIL import Image

MODELS = Path(__file__).resolve().parent.parent / "models"
THREADS = "4"


def build_pipeline(model_dir="lcm-dreamshaper-v7-ov-int8"):
    pipe = OVStableDiffusionImg2ImgPipeline.from_pretrained(
        MODELS / model_dir,
        ov_config={"INFERENCE_NUM_THREADS": THREADS},  # OpenVINO ignores OMP_NUM_THREADS
        compile=False,                                  # compile once, after reshape
        safety_checker=None,
    )
    # Fixed shapes let OpenVINO compile kernels for exactly 512x512.
    pipe.reshape(batch_size=1, height=512, width=512, num_images_per_prompt=1)
    pipe.compile()
    pipe.set_progress_bar_config(disable=True)
    return pipe


def load_taesd_decoder():
    """The TAESD decoder converted by tools/convert_taesd_openvino.py."""
    core = ov.Core()
    core.set_property("CPU", {"INFERENCE_NUM_THREADS": THREADS})
    return core.compile_model(MODELS / "taesd-ov" / "taesd_decoder.xml", "CPU")


def generate(pipe, blended_image, seed, prompt, steps, strength, guidance, taesd=None):
    result = pipe(
        prompt=prompt,
        image=blended_image,
        num_inference_steps=steps,
        strength=strength,
        guidance_scale=guidance,
        generator=np.random.RandomState(seed),
        output_type="latent" if taesd else "pil",
    )
    if taesd is None:
        return result.images[0]
    # Latents are already scaled for SD; diffusers' TAESD decoder outputs RGB in [-1, 1].
    latents = np.asarray(result.images, dtype=np.float32)
    rgb = taesd(latents)[0][0]                           # (3, 512, 512)
    rgb = (np.clip((rgb + 1) / 2, 0, 1) * 255).round().astype(np.uint8)
    return Image.fromarray(rgb.transpose(1, 2, 0))
