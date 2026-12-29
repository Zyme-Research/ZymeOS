# Zyme Lite's ONNX engine files

These are the files Zyme Lite's ONNX Runtime engine (`zyme-lite --engine ort`) reads, gathered as the assets of one GitHub release so that one place serves them all: `zyme-lite` fetches them at this release's tag and checks each against its pinned SHA-256.

## What they are

**A conversion, not a new model.** No training was done and no weights were learnt. The three `.onnx` graphs are three Hugging Face models converted to ONNX: Stable Diffusion 1.5's VAE encoder; its UNet, with the LCM LoRA fused into it (each LoRA layer's `W += (alpha / rank) * up * down`, computed by diffusers' `fuse_lora`, which are the only new numbers in these files); and TAESD's decoder. The text encoder and the tokenizer's two files are SD 1.5's own, byte for byte. Nobody else publishes this combination, which is the only reason these files are hosted here.

| Asset | What it is |
| --- | --- |
| `vae_encoder.onnx` | SD 1.5's VAE encoder and `quant_conv`: pixels `[1,3,H,W]` in [-1, 1] to the latent mean and std, unscaled |
| `unet.onnx` | SD 1.5's UNet with the LCM LoRA fused: `sample`, `timestep` (i64), `encoder_hidden_states` to `noise_pred`; its weights are in `unet.onnx.data` |
$parts_rows
| `taesd_decoder.onnx` | TAESD's decoder: scaled latents to pixels in [0, 1] |
| `text_encoder.safetensors` | SD 1.5's CLIP text encoder, unchanged |
| `vocab.json`, `merges.txt` | SD 1.5's tokenizer files, unchanged |
| `manifest.json` | every asset's name, size and SHA-256, the split file's parts, the export's versions |
| `NOTES.md` | this file |
| `licence-sd15.txt`, `licence-lcm-lora.md`, `licence-taesd.txt` | the sources' licence texts (below) |

All the graphs are fp32. The UNet's height and width must be multiples of 8 latents (64 pixels).

## Sources

| Source | Hugging Face repository | Revision (commit) | Files used |
| --- | --- | --- | --- |
$sources_rows

The source files' SHA-256s are in `manifest.json` (`sources`), as pinned in `crates/zyme-lite/src/models.rs` of the ZymeOS repository.

## The recipe

Made by `blendbench/tools/export_onnx.py` in the ZymeOS repository (Zyme-Research/ZymeOS), from blendbench's chain B pipeline (diffusers' `fuse_lora`), with `torch.onnx.export(dynamo=True)` at **opset $opset**, fp32, the exporter's stack traces stripped so that a re-export gives the same bytes. Package versions (pinned in `blendbench/requirements-export-onnx.txt`):

$versions

```text
cd blendbench
uv venv --python 3.11 .venv-export
uv pip install --python .venv-export/bin/python -r requirements-export-onnx.txt \
  --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
.venv/bin/python tools/download_chain_b.py         # the source weights, at the pinned revisions
.venv-export/bin/python tools/export_onnx.py --out <folder>
```

Two exports on the same versions gave byte-identical files, and these SHA-256s; a re-export can be checked against `manifest.json`. The release's assets were then laid out by `blendbench/tools/bundle_onnx.py`, which checks every file against its pin first and cuts `unet.onnx.data` in two (GitHub refuses a release asset of 2 GiB or more).

**The export's own check, ONNX Runtime against PyTorch on the real weights** (each graph run on the same inputs in both, the largest absolute difference): the UNet within 7.5e-6 (output scale 3.7), TAESD's decoder 6.9e-6, the VAE encoder's std 1.6e-7 and its mean 1.7e-3 (output scale 15.4, so about 1e-4 of it). The script stops if any graph is off by more than 1e-3 of its output's scale. Whole blends on ONNX Runtime give the PyTorch pipeline's picture to 76–80 dB PSNR.

## Joining the parts by hand

`unet.onnx.data` is $whole_bytes bytes, cut into $part_count plain byte ranges, nothing added or removed. Joined in order they give the file back exactly:

```text
cat $part_names > unet.onnx.data
sha256sum unet.onnx.data
# $whole_sha256  unet.onnx.data
```

`unet.onnx` finds `unet.onnx.data` by that name in its own folder. Every asset's SHA-256, for `sha256sum -c`:

```text
$sha256sums
```

`python3 bundle_onnx.py --check <folder>` (from `blendbench/tools/`) checks a downloaded folder against its `manifest.json`, the joined parts included.

## Licences

These files stay under their sources' licences; nothing here relicenses them.

- **SD 1.5** (the VAE encoder, the UNet, the text encoder, the tokenizer's files): the CreativeML Open RAIL-M licence, `licence-sd15.txt`, the text the SD 1.5 model card links to (the Hugging Face Space CompVis/stable-diffusion-license, `license.txt` at commit `$sd15_licence_rev`).
- **The LCM LoRA** (fused into the UNet): the repository's model card gives its licence as `openrail++` and carries no licence text; `licence-lcm-lora.md` is the CreativeML Open RAIL++-M text as published with stabilityai/stable-diffusion-xl-base-1.0 (`LICENSE.md` at commit `$lcm_licence_rev`).
- **TAESD** (the decoder): MIT, as its model card gives it; `licence-taesd.txt` is the licence text of TAESD's own repository, github.com/madebyollin/taesd (`LICENSE` at commit `$taesd_licence_rev`).

**These files are modified:** the graphs are converted from the sources' weights to ONNX and the UNet has the LCM LoRA fused into it, as described above. The text encoder and the tokenizer's files are not modified.

### SD 1.5's use-based restrictions

The UNet, the VAE encoder and the text encoder are SD 1.5's Model or Derivatives of the Model under the CreativeML Open RAIL-M licence. **They are subject to paragraph 5 of that licence (Use-based restrictions), and by using them you agree to it.** Paragraph 5 and Attachment A, as the licence states them:

$sd15_paragraph5

$sd15_attachment_a

The whole licence is in `licence-sd15.txt`; a copy of it goes with every copy of these files. The UNet also carries the LCM LoRA, whose Open RAIL++-M text (`licence-lcm-lora.md`) has use-based restrictions of its own, in its paragraph 5 and Attachment A, in the same words as those above.
