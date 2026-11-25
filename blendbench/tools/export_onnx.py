"""Export stack B's three models to ONNX, for zyme-lite's ort engine (issue [405]).

Stack B is chain B: SD 1.5 with the LCM LoRA fused, the full VAE encoding, TAESD
decoding. zyme-lite keeps its own scheduler, random numbers and tokenizer; only the
three networks run in ONNX Runtime, so only they are exported, each as one graph:

  vae_encoder.onnx    pixels [1,3,H,W] in [-1,1]  -> mean, std [1,4,H/8,W/8]
                      (AutoencoderKL encoder + quant_conv, std = exp(0.5 * clamp(logvar,
                      -30, 20)), NOT scaled by 0.18215: the Rust side samples and scales)
  unet.onnx (+ .data) sample [1,4,h,w], timestep i64 [1], encoder_hidden_states [1,77,768]
                      -> noise_pred [1,4,h,w]; the LCM LoRA fused exactly as chain B
                      fuses it; weights in unet.onnx.data (3.4 GB, over protobuf's 2 GB)
  taesd_decoder.onnx  latents [1,4,h,w] (already scaled) -> pixels [1,3,8h,8w] in [0,1]

All fp32. H, W, h, w are dynamic; the VAE's H, W and the UNet's h, w must be multiples
of 8 (the UNet downsamples three times; that keeps diffusers' odd-size path, which
depends on the shape, out of the graph). 512 x 512 pixels / 64 x 64 latents is the case
that matters. The contract the Rust side follows is restated in `manifest.json`.

How to run it, once, on the author's machine (needs chain B's weights in
blendbench/models: `.venv/bin/python tools/download_chain_b.py`):

  cd blendbench
  uv venv --python 3.11 .venv-export
  uv pip install --python .venv-export/bin/python -r requirements-export-onnx.txt \\
    --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
  .venv-export/bin/python tools/export_onnx.py --out ~/.local/share/zyme/lite/models/onnx

About 3.6 GB of output and a few minutes; it needs about 8 GB of RAM (the full-size
self-test, the same UNet with random weights: 7.7 GB peak, 90 s on 4 busy cores).
The exported files are derived from SD 1.5 (CreativeML OpenRAIL-M). They are hosted only
as the assets of a GitHub release of this repo, laid out by tools/bundle_onnx.py and
attached on the author's word (decisions-log.md, 25 November 2026); nothing here uploads
them. Their SHA-256s are in manifest.json, so a re-export can be checked against them.

Checks, and the script stops if one fails: the wrappers below give exactly what
diffusers' own calls give; then each exported graph is run in ONNX Runtime against
PyTorch on the same inputs (VAE at 512 x 512 pixels, UNet and TAESD at 64 x 64 latents,
timestep 499, the UNet given blendbench's prompt) and the max absolute difference must
be within 1e-3 of the output's own scale.

Self-test, no weights needed:

  .venv-export/bin/python tools/export_onnx.py --self-test ~/onnx-selftest [--full-size]

builds the same three model classes from SD 1.5's real configs (hard-coded below) with
random weights (fixed seed), exports them through the same functions, and writes the
reference folder the Rust side checks itself against: <dir>/onnx/ (the graphs and
manifest) and <dir>/reference/ (index.json + raw little-endian .bin inputs and
PyTorch's outputs, at 64 x 64 pixels and 8 x 8 latents). By default the UNet is a
narrow one (block_out_channels 32/64/128/128, otherwise SD 1.5's config) so it takes
seconds; it still writes its weights to unet.onnx.data, so that loading path is tested.
--full-size uses SD 1.5's real UNet size (3.4 GB of external data).

Exporter: torch.onnx.export(dynamo=True), opset 20. torch 2.15's default exporter
(torch.export + onnxscript); the TorchScript exporter is deprecated. Opset 20 is the
dynamo exporter's own default, so its most tested path; attention stays plain
MatMul/Softmax (opset 23 would allow the newer Attention op). Two self-test runs gave
byte-identical files (graphs, weights, manifest, reference), so the SHA-256s in
manifest.json are fixed for a given set of versions; `strip` removes the stack traces
the exporter records, which would tie the bytes to where the venv lives.

Versions the self-test was run with (sandbox, 24 November 2026): Python 3.11, torch
2.15.0 (PyPI's CUDA build, run on the CPU; the pin is the +cpu build, same CPU ops),
diffusers 0.39.0, transformers 5.5.4, onnx 1.23.2, onnxscript 0.7.2, onnx-ir 1.1.0,
onnxruntime 1.31.1, numpy 2.4.6. The real export (--out) could not be run there, as
the sandbox can't reach Hugging Face for the weights; its code path was run end to end
on a stand-in models folder (random weights in chain B's layout, a narrow UNet, a
random LoRA in the LCM LoRA's kohya format, fused by build_pipeline).
"""
import argparse
import gc
import hashlib
import json
import logging
import platform
import resource
import sys
import time
import warnings
from pathlib import Path

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))  # for `chains`

# Noise that isn't ours: peft's notice about transformers' version, and the exporter
# noting that torchvision (not used here) is missing.
warnings.filterwarnings("ignore", category=FutureWarning)
logging.getLogger("torch.onnx._internal.exporter._registration").setLevel(logging.ERROR)

OPSET = 20
SEED = 0
TOLERANCE = 1e-3  # max |ort - torch|, as a fraction of max(1, max |torch|)

# ---------------------------------------------------------------- the three graphs
# Small wrappers that compute exactly what the contract says, so the graphs need no
# glue on the Rust side beyond sampling, scaling and the scheduler.


class VaeEncoder(nn.Module):
    """AutoencoderKL's encode, up to the latent distribution's mean and std."""

    def __init__(self, vae):
        super().__init__()
        self.encoder, self.quant_conv = vae.encoder, vae.quant_conv

    def forward(self, pixels):
        moments = self.quant_conv(self.encoder(pixels))
        # As diffusers' DiagonalGaussianDistribution: halves, clamped log-variance.
        mean, logvar = torch.chunk(moments, 2, dim=1)
        return mean, torch.exp(0.5 * torch.clamp(logvar, -30.0, 20.0))


class Unet(nn.Module):
    """The UNet as the LCM pipeline calls it at guidance 1: no timestep_cond, batch 1."""

    def __init__(self, unet):
        super().__init__()
        self.unet = unet

    def forward(self, sample, timestep, encoder_hidden_states):
        return self.unet(sample, timestep, encoder_hidden_states, return_dict=False)[0]


class TaesdDecoder(nn.Module):
    """TAESD's decode, then the image processor's denormalisation to [0, 1]."""

    def __init__(self, taesd):
        super().__init__()
        self.taesd = taesd

    def forward(self, latents):
        x = self.taesd.decode(latents, return_dict=False)[0]
        return (x / 2 + 0.5).clamp(0, 1)


def wrap(vae, unet, taesd):
    """The three graphs' modules, in export order. The caller keeps no other reference
    to the models, so each one's weights can be freed once it is exported."""
    return {"vae_encoder": VaeEncoder(vae), "unet": Unet(unet),
            "taesd_decoder": TaesdDecoder(taesd)}


def signature(name):
    """(input names, output names, dynamic_shapes) of one graph."""
    Dim = torch.export.Dim
    if name == "vae_encoder":
        # Multiples of 8 written as 8 * k, so shape checks like `h % 8` fold away.
        H8, W8 = Dim("H8", min=1, max=512), Dim("W8", min=1, max=512)
        return ["pixels"], ["mean", "std"], {"pixels": {2: 8 * H8, 3: 8 * W8}}
    if name == "unet":
        h8, w8 = Dim("h8", min=1, max=64), Dim("w8", min=1, max=64)
        return (["sample", "timestep", "encoder_hidden_states"], ["noise_pred"],
                {"sample": {2: 8 * h8, 3: 8 * w8}, "timestep": None, "encoder_hidden_states": None})
    h, w = Dim("h", min=1, max=512), Dim("w", min=1, max=512)
    return ["latents"], ["pixels"], {"latents": {2: h, 3: w}}


def same_as_diffusers(vae, taesd):
    """The wrappers must give exactly what diffusers' own calls give (as chain B uses
    them): the latent distribution's mean and std, and TAESD's decode + postprocess."""
    from diffusers.image_processor import VaeImageProcessor

    pixels = torch.rand(1, 3, 64, 64, generator=torch.Generator().manual_seed(1)) * 2 - 1
    dist = vae.encode(pixels).latent_dist
    mean, std = VaeEncoder(vae)(pixels)
    latents = torch.randn(1, 4, 8, 8, generator=torch.Generator().manual_seed(2))
    image = VaeImageProcessor().postprocess(taesd.decode(latents).sample, output_type="pt")
    if not (torch.equal(mean, dist.mean) and torch.equal(std, dist.std)
            and torch.equal(TaesdDecoder(taesd)(latents), image)):
        sys.exit("a wrapper differs from diffusers' own path")


def example_inputs(name, side, seed, text=None):
    """Inputs for one graph at `side` x `side` latents (pixels: 8 x that)."""
    g = torch.Generator().manual_seed(seed)
    if name == "vae_encoder":
        return {"pixels": torch.rand(1, 3, 8 * side, 8 * side, generator=g) * 2 - 1}
    if name == "unet":
        return {"sample": torch.randn(1, 4, side, side, generator=g),
                "timestep": torch.tensor([499], dtype=torch.int64),
                "encoder_hidden_states": text if text is not None
                else torch.randn(1, 77, 768, generator=g)}
    # Latents as the pipeline hands them over: already scaled, roughly unit variance.
    return {"latents": torch.randn(1, 4, side, side, generator=g)}


# ---------------------------------------------------------------- export


def strip(model):
    """Drop what makes the bytes depend on the machine, not the model.

    The dynamo exporter records each node's Python stack trace and source module
    (file paths inside the venv) as metadata. Useful for debugging an export, but it
    puts the venv's location into the files and their checksums."""
    import onnx_ir as ir
    for graph in [model.graph, *model.functions.values()]:
        for node in ir.traversal.RecursiveGraphIterator(graph):
            node.metadata_props.clear()
            node.doc_string = None
    model.graph.metadata_props.clear()
    model.metadata_props.clear()
    model.doc_string = None


def export(module, inputs, path, input_names, output_names, dynamic_shapes, external):
    """Export one graph to `path` (+ `path.data` when `external`)."""
    module.eval()
    with torch.no_grad():
        program = torch.onnx.export(
            module, tuple(inputs.values()), dynamo=True, opset_version=OPSET,
            input_names=input_names, output_names=output_names,
            dynamic_shapes=dynamic_shapes, verbose=False)
    strip(program.model)
    path.unlink(missing_ok=True)
    Path(f"{path}.data").unlink(missing_ok=True)
    # external_data=True puts every weight in `<file>.data` beside it; ONNX Runtime
    # finds it by the relative name recorded in the graph.
    program.save(path, external_data=external)


def torch_outputs(module, inputs):
    with torch.no_grad():
        out = module(*inputs.values())
    return [o.numpy() for o in (out if isinstance(out, tuple) else (out,))]


def check(path, inputs, expected, output_names, label):
    """Run the graph in ONNX Runtime; compare with PyTorch's outputs. Returns max diffs."""
    import onnxruntime as ort
    session = ort.InferenceSession(str(path), providers=["CPUExecutionProvider"])
    got = session.run(output_names, {k: v.numpy() for k, v in inputs.items()})
    worst = []
    for name, g, e in zip(output_names, got, expected):
        diff = float(np.abs(g - e).max())
        scale = max(1.0, float(np.abs(e).max()))
        ok = g.shape == e.shape and diff <= TOLERANCE * scale
        print(f"  {label:>34} {name:>10} {str(tuple(e.shape)):>18}  max |ort - torch| "
              f"{diff:.2e}  (output scale {scale:.3g})  {'ok' if ok else 'FAIL'}", flush=True)
        if not ok:
            sys.exit(f"{path.name}: ONNX Runtime disagrees with PyTorch on {name}")
        worst.append(diff)
    return max(worst)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 24):
            h.update(chunk)
    return h.hexdigest()


def versions():
    import diffusers
    import onnx
    import onnx_ir
    import onnxruntime
    import onnxscript
    import transformers
    return {"python": platform.python_version(), "torch": torch.__version__,
            "diffusers": diffusers.__version__, "transformers": transformers.__version__,
            "onnx": onnx.__version__, "onnxscript": onnxscript.__version__,
            "onnx_ir": onnx_ir.__version__, "onnxruntime": onnxruntime.__version__,
            "numpy": np.__version__}


def write_manifest(out, sources):
    files = {}
    for path in sorted(out.iterdir()):
        if path.name != "manifest.json":
            files[path.name] = {"bytes": path.stat().st_size, "sha256": sha256(path)}
    manifest = {
        "contract": "zyme-lite ort engine, issue [405]: vae_encoder pixels -> mean, std "
                    "(unscaled); unet sample, timestep (i64), encoder_hidden_states -> "
                    "noise_pred; taesd_decoder latents -> pixels in [0, 1]; fp32",
        "exporter": "torch.onnx.export(dynamo=True)", "opset": OPSET,
        "versions": versions(), "sources": sources, "files": files}
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return files


def export_all(models, out, check_sides, text=None, reference=None):
    """Export the three graphs of `models` (from `wrap`) to `out`, check each in ONNX Runtime.

    check_sides: per graph, the latent sides (pixels: 8x) to compare at. The first is
    also the reference size when `reference` (a folder) is given. Each graph is traced
    at its largest check side (a latent side of 8 would be h8 = 1, which torch.export
    fixes as a constant)."""
    out.mkdir(parents=True, exist_ok=True)
    index, worst = {}, {}
    for g, name in enumerate(list(models)):
        t0 = time.perf_counter()
        module = models.pop(name)
        ins, outs, dyn = signature(name)
        # PyTorch's answers first, then free the module before ONNX Runtime loads its
        # copy: at full size, the UNet's 3.4 GB isn't held twice.
        cases = []
        for i, side in enumerate(check_sides[name]):
            inputs = example_inputs(name, side, SEED + 10 * g + i, text)  # unrelated inputs
            cases.append((side, inputs, torch_outputs(module, inputs)))
        path = out / f"{name}.onnx"
        traced = max(cases, key=lambda case: case[0])[1]
        export(module, traced, path, ins, outs, dyn, external=(name == "unet"))
        del module
        gc.collect()
        print(f"{name}: exported in {time.perf_counter() - t0:.0f}s", flush=True)
        worst[name] = max(check(path, inputs, expected, outs, f"{name} @ {side}x{side} latents")
                          for side, inputs, expected in cases)
        if reference is not None:
            _, inputs, expected = cases[0]
            index[name] = write_reference(reference, name, inputs, dict(zip(outs, expected)))
    if reference is not None:
        (reference / "index.json").write_text(json.dumps(index, indent=2) + "\n")
    return worst


def write_reference(folder, model, inputs, outputs):
    """Raw little-endian tensors + their shapes, for the Rust side's own check."""
    folder.mkdir(parents=True, exist_ok=True)
    entry = {"inputs": {}, "outputs": {}}
    dtypes = {np.dtype("float32"): ("f32", "<f4"), np.dtype("int64"): ("i64", "<i8")}
    inputs = {k: v.numpy() for k, v in inputs.items()}
    for kind, tensors in (("inputs", inputs), ("outputs", outputs)):
        for tensor, array in tensors.items():
            dtype = dtypes[array.dtype]
            file = f"{model}.{tensor}.bin"
            np.ascontiguousarray(array, dtype=dtype[1]).tofile(folder / file)
            entry[kind][tensor] = {"shape": list(array.shape), "dtype": dtype[0], "file": file}
    return entry


# ---------------------------------------------------------------- the real export


def export_stack_b(out):
    """Build chain B's pipeline exactly as chain B does, then export its three models."""
    from chains import _sd15
    from chains._sd15 import build_pipeline

    pipe = build_pipeline(base="sd15", tiny_vae=True)  # diffusers' own LoRA fusion
    # A real prompt's embedding for the UNet check (CLIP's states have large outliers
    # random ones lack); then the text encoder goes.
    with torch.no_grad():
        text = pipe.encode_prompt("a detailed, coherent photograph", "cpu", 1, False)[0]
    same_as_diffusers(pipe.vae, pipe.taesd)
    models = wrap(pipe.vae, pipe.unet, pipe.taesd)
    del pipe

    sides = {"vae_encoder": [64], "unet": [64], "taesd_decoder": [64]}
    worst = export_all(models, out, sides, text=text)
    root = _sd15.MODELS
    sources = {str(p.relative_to(root)): sha256(p) for p in (
        root / "sd15" / "vae" / "diffusion_pytorch_model.safetensors",
        root / "sd15" / "unet" / "diffusion_pytorch_model.safetensors",
        root / "lcm-lora-sdv1-5" / "pytorch_lora_weights.safetensors",
        root / "taesd" / "diffusion_pytorch_model.safetensors")}
    return worst, write_manifest(out, sources)


# ---------------------------------------------------------------- the self-test

# SD 1.5's configs (stable-diffusion-v1-5/stable-diffusion-v1-5 unet/ and vae/
# config.json, and madebyollin/taesd's), written out so the self-test needs no download.
SD15_UNET = dict(
    sample_size=64, in_channels=4, out_channels=4, center_input_sample=False,
    flip_sin_to_cos=True, freq_shift=0,
    down_block_types=("CrossAttnDownBlock2D", "CrossAttnDownBlock2D", "CrossAttnDownBlock2D",
                      "DownBlock2D"),
    up_block_types=("UpBlock2D", "CrossAttnUpBlock2D", "CrossAttnUpBlock2D",
                    "CrossAttnUpBlock2D"),
    block_out_channels=(320, 640, 1280, 1280), layers_per_block=2, downsample_padding=1,
    mid_block_scale_factor=1, act_fn="silu", norm_num_groups=32, norm_eps=1e-5,
    cross_attention_dim=768, attention_head_dim=8)
SD15_VAE = dict(
    in_channels=3, out_channels=3, latent_channels=4, sample_size=512, layers_per_block=2,
    down_block_types=("DownEncoderBlock2D",) * 4, up_block_types=("UpDecoderBlock2D",) * 4,
    block_out_channels=(128, 256, 512, 512), act_fn="silu", norm_num_groups=32,
    scaling_factor=0.18215)
TAESD = dict(
    in_channels=3, out_channels=3, latent_channels=4, act_fn="relu",
    encoder_block_out_channels=(64, 64, 64, 64), decoder_block_out_channels=(64, 64, 64, 64),
    num_encoder_blocks=(1, 3, 3, 3), num_decoder_blocks=(3, 3, 3, 1),
    upsampling_scaling_factor=2, latent_magnitude=3, latent_shift=0.5, scaling_factor=1.0,
    force_upcast=False)


def self_test(folder, full_size):
    from diffusers import AutoencoderKL, AutoencoderTiny, UNet2DConditionModel

    torch.manual_seed(SEED)
    unet_config = dict(SD15_UNET)
    if not full_size:
        # Narrow, same blocks, same heads (8), same 768-wide cross-attention: seconds, not minutes.
        unet_config["block_out_channels"] = (32, 64, 128, 128)
    unet = UNet2DConditionModel(**unet_config)
    vae = AutoencoderKL(**SD15_VAE)
    taesd = AutoencoderTiny(**TAESD)
    # Default init shrinks the signal through TAESD's 35 ReLU convolutions, so random
    # weights decode to near-black, all but clamped, which would test little. Widen and
    # centre the last convolution: then about two thirds of the pixels land inside (0, 1).
    last = taesd.decoder.layers[-1]
    last.weight.mul_(40)
    last.bias.fill_(0.5)

    # Reference at 64 x 64 pixels / 8 x 8 latents; a second, larger size checks the
    # dynamic axes (and is the size each graph is traced at).
    sides = {"vae_encoder": [8, 16], "unet": [8, 16], "taesd_decoder": [8, 12]}
    same_as_diffusers(vae, taesd)
    models = wrap(vae, unet, taesd)
    del vae, unet, taesd
    worst = export_all(models, folder / "onnx", sides, reference=folder / "reference")
    params = "SD 1.5 config" + ("" if full_size else ", block_out_channels 32/64/128/128")
    sources = {"self-test": f"random weights, torch.manual_seed({SEED}); UNet: {params}; "
                            "VAE: SD 1.5 config; TAESD: madebyollin/taesd config"}
    return worst, write_manifest(folder / "onnx", sources)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--out", type=Path, help="export stack B's real models to this folder")
    mode.add_argument("--self-test", type=Path, metavar="DIR",
                      help="random weights, no download; writes DIR/onnx and DIR/reference")
    parser.add_argument("--full-size", action="store_true",
                        help="self-test with SD 1.5's real UNet size (3.4 GB)")
    args = parser.parse_args()

    torch.set_grad_enabled(False)
    t0 = time.perf_counter()
    if args.out:
        worst, files = export_stack_b(args.out.expanduser())
    else:
        worst, files = self_test(args.self_test.expanduser(), args.full_size)

    print("\nmax |ort - torch| per graph:", {k: f"{v:.2e}" for k, v in worst.items()})
    for name, f in files.items():
        print(f"  {name:>20} {f['bytes']:>13,} bytes  sha256 {f['sha256']}")
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024  # Linux: KB
    print(f"done in {time.perf_counter() - t0:.0f}s, peak RSS {peak:,.0f} MB")


if __name__ == "__main__":
    main()
