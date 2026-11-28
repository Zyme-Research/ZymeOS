"""Shared helpers for the PyTorch SD 1.5 + LCM LoRA chains.

Not a chain itself (the leading underscore keeps it out of the chain list).
"""
from pathlib import Path

import torch
from diffusers import AutoencoderTiny, LCMScheduler, StableDiffusionImg2ImgPipeline
from safetensors.torch import load_file

MODELS = Path(__file__).resolve().parent.parent / "models"


def fuse_lora_partial(pipe, up_block_offset=0):
    """Fuse the LCM LoRA into whichever UNet layers it fits; skip the rest.

    For each LoRA layer:  W += (alpha / rank) * (up @ down)
    A layer fits if a UNet weight with the same name exists and its shape
    matches (output size = up rows, input size + kernel = down's).

    up_block_offset: the LoRA's up_blocks.N is applied to the UNet's
    up_blocks.(N - offset). Use 1 for a UNet missing SD 1.5's up_blocks.0.

    The LoRA file uses kohya names: the UNet module name with dots replaced
    by underscores, e.g. down_blocks.0.attentions.0.proj_in ->
    lora_unet_down_blocks_0_attentions_0_proj_in. So we walk the UNet's own
    layers and look each one up.

    Returns a short note like "LoRA 120/278 layers fused".
    """
    lora = load_file(MODELS / "lcm-lora-sdv1-5" / "pytorch_lora_weights.safetensors")
    lora_layers = {k.split(".")[0] for k in lora}

    fused, wrong_shape = set(), []
    with torch.no_grad():
        for name, weight in pipe.unet.state_dict().items():
            if not name.endswith(".weight"):
                continue
            module = name[: -len(".weight")]
            if up_block_offset and module.startswith("up_blocks."):
                parts = module.split(".")
                parts[1] = str(int(parts[1]) + up_block_offset)  # SD 1.5's numbering
                module = ".".join(parts)
            key = "lora_unet_" + module.replace(".", "_")
            if key not in lora_layers:
                continue
            down, up = lora[key + ".lora_down.weight"], lora[key + ".lora_up.weight"]
            if weight.shape[0] != up.shape[0] or weight.shape[1:] != down.shape[1:]:
                wrong_shape.append(key)
                continue
            scale = lora[key + ".alpha"].item() / down.shape[0]
            delta = up.flatten(1) @ down.flatten(1)        # (out, in*k*k)
            weight += scale * delta.reshape(weight.shape)   # in place: updates the UNet
            fused.add(key)

    missing = sorted(lora_layers - fused - set(wrong_shape))
    print(f"LoRA: fused {len(fused)}/{len(lora_layers)} layers; "
          f"{len(wrong_shape)} wrong shape; {len(missing)} have no matching layer")
    for key in wrong_shape:
        print("  wrong shape:", key)
    for key in missing:
        print("  no layer:   ", key)
    return f"LoRA {len(fused)}/{len(lora_layers)} layers fused"


def build_pipeline(base="sd15", tiny_vae=False, partial_lora=False, up_block_offset=0):
    """Load an SD 1.5-style img2img pipeline with the LCM LoRA fused in."""
    pipe = StableDiffusionImg2ImgPipeline.from_pretrained(
        MODELS / base,
        torch_dtype=torch.float32,
        safety_checker=None,            # NSFW filter: not needed, costs RAM/time
        requires_safety_checker=False,
    )
    # LCM needs its own scheduler; the LoRA is trained for it.
    pipe.scheduler = LCMScheduler.from_config(pipe.scheduler.config)

    if partial_lora:
        # Distilled UNets: diffusers' loader refuses mismatched layers, so fuse by hand.
        pipe.lora_note = fuse_lora_partial(pipe, up_block_offset)
    else:
        # Load the LoRA, bake it into the UNet weights, then drop the separate copy.
        pipe.load_lora_weights(MODELS / "lcm-lora-sdv1-5")
        pipe.fuse_lora()
        pipe.unload_lora_weights()
        pipe.lora_note = ""

    # TAESD is used for DECODING only. The full VAE still encodes the input:
    # TAESD's encoder is rough, and at strength 0.5 half the input latent
    # survives into the output, so its artifacts show up clearly.
    pipe.taesd = None
    if tiny_vae:
        pipe.taesd = AutoencoderTiny.from_pretrained(MODELS / "taesd", torch_dtype=torch.float32)
        pipe.vae.decoder = None  # full decoder no longer needed; frees ~200 MB

    pipe.set_progress_bar_config(disable=True)
    return pipe


def generate(pipe, blended_image, seed, prompt, steps, strength, guidance):
    generator = torch.Generator("cpu").manual_seed(seed)
    with torch.inference_mode():
        result = pipe(
            prompt=prompt,
            image=blended_image,
            num_inference_steps=steps,
            strength=strength,
            guidance_scale=guidance,
            generator=generator,
            output_type="latent" if pipe.taesd else "pil",
        )
        if not pipe.taesd:
            return result.images[0]
        # Pipeline latents are already scaled; TAESD decodes them directly.
        decoded = pipe.taesd.decode(result.images).sample
        return pipe.image_processor.postprocess(decoded, output_type="pil")[0]
