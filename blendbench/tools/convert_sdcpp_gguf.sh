#!/usr/bin/env bash
# One-off: convert the single-file SD 1.5 checkpoint to GGUF (q8_0 and q4_0)
# with stable-diffusion.cpp's own converter, and expose the LCM LoRA under a
# readable name for sd.cpp's <lora:NAME:1> prompt syntax.
set -euo pipefail
cd "$(dirname "$0")/.."

SD=vendor/stable-diffusion.cpp/build/bin/sd-cli
SRC=models/sd15-single/v1-5-pruned-emaonly.safetensors
mkdir -p models/sd15-gguf models/sd-cpp-loras

for TYPE in q8_0 q4_0; do
    OUT=models/sd15-gguf/sd15-$TYPE.gguf
    if [ ! -f "$OUT" ]; then
        "$SD" -M convert -m "$SRC" -o "$OUT" --type "$TYPE"
    fi
    ls -la "$OUT"
done

ln -sf ../lcm-lora-sdv1-5/pytorch_lora_weights.safetensors models/sd-cpp-loras/lcm-lora-sdv1-5.safetensors
ls -la models/sd-cpp-loras
