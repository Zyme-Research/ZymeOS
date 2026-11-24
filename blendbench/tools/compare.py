"""How alike two chains' pictures are, per round: mean absolute difference (0-255)
and PSNR in dB, each against the other and against the input blend.

    .venv/bin/python tools/compare.py outputs/<run> B K

Same seed and settings: chain K (the Rust port) uses PyTorch's random numbers,
so a K picture should sit far closer to B's than either does to the blend.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def mad_psnr(a, b):
    diff = np.asarray(a, dtype=np.float64) - np.asarray(b, dtype=np.float64)
    mse = float(np.mean(diff ** 2))
    return float(np.mean(np.abs(diff))), (10 * math.log10(255 ** 2 / mse) if mse else float("inf"))


def main():
    run, first, second = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    print(f"{'round':<10} {first}-{second} MAD  PSNR   | {first}-blend MAD | {second}-blend MAD")
    for round_dir in sorted(run.glob("round_*")):
        a, b = round_dir / f"chain{first}.png", round_dir / f"chain{second}.png"
        if not (a.exists() and b.exists()):
            continue
        a, b = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
        blend = Image.open(round_dir / "input_blend.png").convert("RGB")
        mad, psnr = mad_psnr(a, b)
        print(f"{round_dir.name:<10} {mad:7.2f} {psnr:6.1f} dB | {mad_psnr(a, blend)[0]:12.2f} | "
              f"{mad_psnr(b, blend)[0]:12.2f}")


if __name__ == "__main__":
    main()
