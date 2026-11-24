"""Chain L: chain K's binary on ONNX Runtime (`zyme-lite --bench --engine ort`, issue [405]).

The same port as chain K (scheduler, PyTorch's random numbers, tokenizer, pictures),
with the VAE encode, the UNet and TAESD's decode run by ONNX Runtime from the files
`tools/export_onnx.py` writes, instead of by candle. K and L side by side compare the
two engines on one machine: `./run_bench.sh --chains B,K,L`.

Build the binary with the ort engine, from the repository root:
    cargo build --release -p zyme-lite --features ort
export the three models once (see tools/export_onnx.py; they go to
~/.local/share/zyme/lite/models/onnx, zyme-lite's default), and make ONNX Runtime's
shared library findable: the binary opens it at run time from ORT_DYLIB_PATH. Unset,
this chain points it at the onnxruntime wheel's copy in the running venv, if there is
one (`uv pip install --python .venv/bin/python onnxruntime==1.31.1`); otherwise the
binary looks for libonnxruntime.so on the system's library path.

ZYME_LITE_BIN and ZYME_LITE_MODELS work as for chain K; ZYME_LITE_ONNX points --onnx
at another folder of exported models.
"""
import importlib.util
import os
from pathlib import Path

from chains import K

ONNX = os.environ.get("ZYME_LITE_ONNX")
SELF_TIMED = True
NOTES = ""


def ort_library():
    """libonnxruntime.so.* inside this venv's onnxruntime package, or None.

    Found without importing onnxruntime, so this process doesn't load a second copy
    of the runtime (its RAM would count towards this chain's peak)."""
    spec = importlib.util.find_spec("onnxruntime")
    if spec is None or not spec.submodule_search_locations:
        return None
    found = sorted(Path(spec.submodule_search_locations[0], "capi").glob("libonnxruntime.so.*"))
    return str(found[-1]) if found else None


def load():
    K.load()


def bench(blended_image, seed, prompt, steps, strength, guidance=1.0, threads=4, repeat=1):
    """As chain K's, on the ort engine. Returns (image, load_s, warmup_s, gen_s)."""
    global NOTES
    args = ["--engine", "ort"] + (["--onnx", ONNX] if ONNX else [])
    env = {}
    if not os.environ.get("ORT_DYLIB_PATH") and (library := ort_library()):
        env["ORT_DYLIB_PATH"] = library
    image, NOTES, *times = K.run_binary(blended_image, seed, prompt, steps, strength, guidance,
                                        threads, repeat, extra_args=args, extra_env=env)
    return (image, *times)


def run(blended_image, seed, prompt, steps, strength, guidance=1.0):
    return bench(blended_image, seed, prompt, steps, strength, guidance)[0]
