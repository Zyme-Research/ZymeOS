#!/usr/bin/env python3
"""Converts Real-ESRGAN's compact general model to the ONNX files the
Upscaler carries (crates/zyme-upscaler/models/), once, by hand.

    python3 -I tools/convert.py <folder with the two .pth files> <models folder>

The weights are xinntao/Real-ESRGAN's release v0.2.5.0 (BSD-3-Clause):

    realesr-general-x4v3.pth      8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292
    realesr-general-wdn-x4v3.pth  1641f8c4464b9f097c9fdda5589273713f67cf59f3d909e0bd688f0cee269dca

Each is checked against those hashes before it is read, and read only with
`torch.load(..., weights_only=True)`: tensors and plain containers, never
arbitrary pickled code. The network (SRVGGNetCompact: 3 → 64 channels, 32
convolutions with PReLU, 48 channels out) is defined here rather than
imported from Real-ESRGAN or basicsr, so no downloaded code runs.

What goes into ONNX is the network's *body* only: the 34 convolutions and
their PReLUs, a picture (1, 3, H, W) in [0, 1] to features (1, 48, H, W).
The last two steps of SRVGGNetCompact, the pixel shuffle to (1, 3, 4H, 4W)
and adding the picture upscaled by nearest neighbour, are done in Rust
(`crates/zyme-upscaler/src/net.rs`): they are a reshuffle and an add, and
keeping them out keeps the graph to two operators every ONNX engine runs.

Both files are exported from one traced module, so their initializers have
the same names, shapes and order: the Upscaler mixes them by name at run
time for a denoise strength between 0 and 1, as Real-ESRGAN's `-dn` mixes
the two state dicts (`dni`).

It also writes, from PyTorch itself (the full SRVGGNetCompact, shuffle and
residual included), the reference the Rust tests compare against: a 24 × 20
picture, its 4× at denoise 1 and at 0.5, as PNGs.

Tested with Python 3.12, torch 2.15.0+cpu, onnx 1.19.1, onnxruntime 1.31.1,
numpy 2.5.5, pillow; opset 17, the TorchScript exporter (dynamo=False).
"""

import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

SOURCES = {
    "realesr-general-x4v3": "8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292",
    "realesr-general-wdn-x4v3": "1641f8c4464b9f097c9fdda5589273713f67cf59f3d909e0bd688f0cee269dca",
}
URL = "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/{}.pth"
FEATURES, CONVS, SCALE = 64, 32, 4
OPSET = 17


class Body(nn.Module):
    """SRVGGNetCompact's layers up to, not including, the pixel shuffle.
    Its parameter names (body.N.weight, body.N.bias) are the checkpoint's."""

    def __init__(self):
        super().__init__()
        layers = [nn.Conv2d(3, FEATURES, 3, 1, 1), nn.PReLU(num_parameters=FEATURES)]
        for _ in range(CONVS):
            layers += [nn.Conv2d(FEATURES, FEATURES, 3, 1, 1), nn.PReLU(num_parameters=FEATURES)]
        layers.append(nn.Conv2d(FEATURES, 3 * SCALE * SCALE, 3, 1, 1))
        self.body = nn.ModuleList(layers)

    def forward(self, x):
        for layer in self.body:
            x = layer(x)
        return x


def full(body, x):
    """The whole SRVGGNetCompact forward: the body, the shuffle, the residual."""
    out = F.pixel_shuffle(body(x), SCALE)
    return out + F.interpolate(x, scale_factor=SCALE, mode="nearest")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(folder, name):
    path = folder / f"{name}.pth"
    found = sha256(path)
    if found != SOURCES[name]:
        sys.exit(f"{path}: SHA-256 {found}, expected {SOURCES[name]} ({URL.format(name)})")
    state = torch.load(path, map_location="cpu", weights_only=True)
    state = state.get("params_ema", state.get("params", state))
    body = Body()
    body.load_state_dict(state, strict=True)
    return body.eval()


def mixed(a, b, strength):
    """Real-ESRGAN's dni: strength × a + (1 − strength) × b, weight by weight."""
    body = Body()
    sa, sb = a.state_dict(), b.state_dict()
    body.load_state_dict({k: strength * sa[k] + (1 - strength) * sb[k] for k in sa})
    return body.eval()


def export(body, path):
    dummy = torch.rand(1, 3, 64, 64)
    torch.onnx.export(
        body,
        (dummy,),
        str(path),
        input_names=["input"],
        output_names=["features"],
        dynamic_axes={"input": {2: "height", 3: "width"}, "features": {2: "height", 3: "width"}},
        opset_version=OPSET,
        do_constant_folding=True,
        dynamo=False,
    )


def to_png(array, path):
    from PIL import Image

    pixels = (np.clip(array[0].transpose(1, 2, 0), 0, 1) * 255).round().astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    weights, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(0)
    strong = load(weights, "realesr-general-x4v3")
    weak = load(weights, "realesr-general-wdn-x4v3")
    manifest = {"source": "xinntao/Real-ESRGAN v0.2.5.0", "licence": "BSD-3-Clause", "files": {}}
    import onnx
    import onnxruntime

    for name, body in (("realesr-general-x4v3", strong), ("realesr-general-wdn-x4v3", weak)):
        path = out / f"{name}.onnx"
        export(body, path)
        onnx.checker.check_model(str(path))
        # The ONNX body against PyTorch's, on a picture not of the traced size.
        x = torch.rand(1, 3, 37, 29)
        session = onnxruntime.InferenceSession(str(path), providers=["CPUExecutionProvider"])
        got = session.run(None, {"input": x.numpy()})[0]
        with torch.no_grad():
            want = body(x).numpy()
        diff = float(np.abs(got - want).max())
        print(f"{path.name}: {path.stat().st_size} bytes, ONNX Runtime vs PyTorch max |diff| {diff:.2e}")
        assert diff < 1e-4, diff
        manifest["files"][path.name] = {
            "sha256": sha256(path),
            "bytes": path.stat().st_size,
            "from": URL.format(name),
            "from_sha256": SOURCES[name],
        }
    names = [[i.name for i in onnx.load(str(out / f"{n}.onnx")).graph.initializer] for n in SOURCES]
    assert names[0] == names[1], "the two files' initializers differ"

    # The Rust tests' reference, from PyTorch's full forward pass.
    reference = out.parent / "tests"
    reference.mkdir(exist_ok=True)
    rng = np.random.default_rng(407)
    small = np.zeros((20, 24, 3), np.float32)
    yy, xx = np.mgrid[0:20, 0:24]
    small[..., 0] = xx / 23
    small[..., 1] = yy / 19
    small[..., 2] = ((xx // 4 + yy // 4) % 2) * 0.8
    small = np.clip(small + rng.normal(0, 0.03, small.shape), 0, 1)
    small = (small * 255).round().astype(np.uint8)
    from PIL import Image

    Image.fromarray(small, "RGB").save(reference / "reference.png")
    x = torch.from_numpy(small.astype(np.float32) / 255).permute(2, 0, 1)[None]
    with torch.no_grad():
        to_png(full(strong, x).numpy(), reference / "reference-x4-dn1.png")
        to_png(full(mixed(strong, weak, 0.5), x).numpy(), reference / "reference-x4-dn0.5.png")
    manifest["versions"] = {
        "python": sys.version.split()[0],
        "torch": torch.__version__,
        "onnx": onnx.__version__,
        "onnxruntime": onnxruntime.__version__,
        "numpy": np.__version__,
        "opset": OPSET,
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()
