"""Download only the model files chain B needs (~4.1 GB), to the paths the code expects.

Run from the project folder:  .venv/bin/python tools/download_chain_b.py
"""
from pathlib import Path

from huggingface_hub import snapshot_download

MODELS = Path(__file__).resolve().parent.parent / "models"

# SD 1.5 in diffusers format, fp32 safetensors only. Skips the safety checker
# (1.2 GB) and the duplicate .bin / .ckpt / fp16 copies.
snapshot_download(
    "stable-diffusion-v1-5/stable-diffusion-v1-5",
    local_dir=MODELS / "sd15",
    allow_patterns=["model_index.json", "scheduler/*", "tokenizer/*", "feature_extractor/*",
                    "text_encoder/config.json", "text_encoder/model.safetensors",
                    "unet/config.json", "unet/diffusion_pytorch_model.safetensors",
                    "vae/config.json", "vae/diffusion_pytorch_model.safetensors"],
)

# LCM LoRA: fused into the UNet at load time.
snapshot_download("latent-consistency/lcm-lora-sdv1-5", local_dir=MODELS / "lcm-lora-sdv1-5",
                  allow_patterns=["pytorch_lora_weights.safetensors"])

# TAESD tiny autoencoder: used as the decoder only.
snapshot_download("madebyollin/taesd", local_dir=MODELS / "taesd",
                  allow_patterns=["config.json", "diffusion_pytorch_model.safetensors"])

print("done:", MODELS)
