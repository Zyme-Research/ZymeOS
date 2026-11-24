"""One-off: convert the PyTorch TAESD decoder to OpenVINO IR (.xml + .bin).

Run from the project folder:  .venv/bin/python tools/convert_taesd_openvino.py
"""
from pathlib import Path

import openvino as ov
import torch
from diffusers import AutoencoderTiny

MODELS = Path(__file__).resolve().parent.parent / "models"

taesd = AutoencoderTiny.from_pretrained(MODELS / "taesd", torch_dtype=torch.float32).eval()

# Convert only the decoder network: SD latents (1,4,64,64) -> RGB in [-1, 1].
example = torch.zeros(1, 4, 64, 64)
with torch.no_grad():
    ov_model = ov.convert_model(taesd.decoder, example_input=example)

out = MODELS / "taesd-ov"
out.mkdir(exist_ok=True)
ov.save_model(ov_model, out / "taesd_decoder.xml")  # stores fp16 weights; CPU still computes fp32
print("saved", out / "taesd_decoder.xml")
