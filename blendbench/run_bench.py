"""blendbench harness: blend two images, run every chain on the blend, log results."""
import argparse
import csv
import json
import os
import random
import signal
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageOps

# ---------------------------------------------------------------- settings
ROOT = Path(__file__).resolve().parent
MACHINE = "surface-laptop-3-i7-1065G7"
INPUT_A = ROOT / "inputs" / "A"
INPUT_B = ROOT / "inputs" / "B"
OUTPUTS = ROOT / "outputs"
RESULTS_CSV = ROOT / "results.csv"
ROUNDS = 6
RESOLUTION = 512
STEPS = 4
STRENGTH = 0.5
GUIDANCE = 1.0
PROMPT = "a detailed, coherent photograph"
CHAINS = ["A", "B"]
THREADS = 4
COOLDOWN_S = 20
# -------------------------------------------------------------------------

IMAGE_EXTS = {".png", ".jpg", ".jpeg", ".webp", ".bmp"}
CSV_COLUMNS = ["timestamp", "run", "machine", "round", "seed", "image_a", "image_b", "chain",
               "load_s", "gen_s", "peak_ram_mb", "output", "error"]


def list_images(folder):
    files = sorted(p for p in folder.iterdir() if p.suffix.lower() in IMAGE_EXTS)
    if not files:
        sys.exit(f"No images found in {folder}")
    return files


def read_sys(path):
    try:
        return Path(path).read_text().strip()
    except OSError:
        return None


def power_state():
    """Charger, battery and CPU power settings, saved with each run."""
    return {
        "charger_online": read_sys("/sys/class/power_supply/ADP1/online"),
        "battery_status": read_sys("/sys/class/power_supply/BAT1/status"),
        "battery_percent": read_sys("/sys/class/power_supply/BAT1/capacity"),
        "governor": read_sys("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
        "energy_preference": read_sys("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference"),
    }


def make_blend(path_a, path_b, size):
    """Resize + center-crop both to size x size, then 50/50 alpha blend."""
    a = ImageOps.fit(Image.open(path_a).convert("RGB"), (size, size), Image.LANCZOS)
    b = ImageOps.fit(Image.open(path_b).convert("RGB"), (size, size), Image.LANCZOS)
    return Image.blend(a, b, 0.5)


def run_one_chain(chain, input_path, seed, round_dir, prompt=PROMPT, repeat=1):
    """Run run_chain.py in a subprocess. Returns a dict of results."""
    out_path = round_dir / f"chain{chain}.png"
    result_path = round_dir / f"chain{chain}.json"
    log_path = round_dir / f"chain{chain}.log"
    result_path.unlink(missing_ok=True)

    cmd = [sys.executable, str(ROOT / "run_chain.py"),
           "--chain", chain, "--input", str(input_path), "--seed", str(seed),
           "--out", str(out_path), "--result", str(result_path),
           "--prompt", prompt, "--steps", str(STEPS), "--strength", str(STRENGTH),
           "--guidance", str(GUIDANCE), "--threads", str(THREADS),
           "--repeat", str(repeat)]
    env = dict(os.environ, OMP_NUM_THREADS=str(THREADS))

    with open(log_path, "w") as log:
        proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, env=env, cwd=ROOT)
        # wait4 gives resource usage for THIS child (and its children) only.
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)

    row = {"chain": chain, "load_s": "", "gen_s": "", "error": "",
           "peak_ram_mb": round(usage.ru_maxrss / 1024),  # Linux reports KB
           "output": str(out_path.relative_to(ROOT))}

    if proc.returncode == 0 and result_path.exists():
        data = json.loads(result_path.read_text())
        row["load_s"] = round(data["load_s"], 2)
        row["gen_s"] = round(data["gen_s"], 2)
        row["error"] = data.get("notes", "")
    else:
        row["output"] = ""
        if proc.returncode < 0:
            sig = signal.Signals(-proc.returncode).name
            row["error"] = f"killed by {sig}" + (" (likely out of memory)" if sig == "SIGKILL" else "")
        else:
            lines = [l for l in log_path.read_text().splitlines() if l.strip()]
            row["error"] = (lines[-1] if lines else f"exit code {proc.returncode}")[:300]
    return row


def append_rows(rows):
    new_file = not RESULTS_CSV.exists()
    with open(RESULTS_CSV, "a", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=CSV_COLUMNS)
        if new_file:
            writer.writeheader()
        writer.writerows(rows)


def contact_sheet(round_dir, blend, rows, tile=512, cols=4):
    """Input blend + every chain output, labelled, tiled into one image."""
    tiles = [("input blend", blend)]
    for r in rows:
        if r["output"]:
            label = f"{r['chain']}  gen {r['gen_s']}s  {r['peak_ram_mb']} MB"
            tiles.append((label, Image.open(ROOT / r["output"]).convert("RGB")))
        else:
            tiles.append((f"{r['chain']}  FAILED", Image.new("RGB", (tile, tile), (60, 60, 60))))

    label_h = 40
    rows_n = (len(tiles) + cols - 1) // cols
    cols_n = min(cols, len(tiles))
    sheet = Image.new("RGB", (cols_n * tile, rows_n * (tile + label_h)), "white")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(size=24)
    for i, (label, img) in enumerate(tiles):
        x, y = (i % cols) * tile, (i // cols) * (tile + label_h)
        sheet.paste(img.resize((tile, tile)), (x, y))
        draw.text((x + 8, y + tile + 6), label, fill="black", font=font)
    sheet.save(round_dir / "contact_sheet.png")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=ROUNDS)
    parser.add_argument("--chains", default=",".join(CHAINS), help="comma-separated, e.g. A,B")
    parser.add_argument("--cooldown", type=float, default=COOLDOWN_S)
    parser.add_argument("--name", default=None,
                        help="run name, e.g. phase4 (default: timestamp). Outputs go to outputs/<name>/")
    parser.add_argument("--machine", default=MACHINE, help="names the machine in results.csv")
    parser.add_argument("--prompt", default=PROMPT, help="the prompt every chain gets")
    parser.add_argument("--repeat", type=int, default=1,
                        help="timed runs per chain after its warm-up; the median is logged")
    parser.add_argument("--seed", type=int, default=None,
                        help="use this seed for every round instead of a random one")
    parser.add_argument("--pair", nargs=2, action="append", metavar=("IMAGE_A", "IMAGE_B"),
                        help="blend these two exact images; repeat for more rounds (overrides --rounds)")
    args = parser.parse_args()
    chains = [c.strip() for c in args.chains.split(",") if c.strip()]
    pairs = [(Path(a).expanduser(), Path(b).expanduser()) for a, b in (args.pair or [])]
    for p in (p for pair in pairs for p in pair):
        if not p.is_file():
            sys.exit(f"Image not found: {p}")
    if pairs:
        args.rounds = len(pairs)

    # Every run gets its own folder; never overwrite an earlier run.
    run_name = args.name or datetime.now().strftime("run_%Y%m%d-%H%M%S")
    run_dir = OUTPUTS / run_name
    if run_dir.exists():
        sys.exit(f"{run_dir} already exists. Pick another --name so earlier results are kept.")
    run_dir.mkdir(parents=True)
    settings = dict(run=run_name, started=datetime.now().isoformat(timespec="seconds"),
                    machine=args.machine, chains=chains, rounds=args.rounds, fixed_seed=args.seed,
                    resolution=RESOLUTION, steps=STEPS, strength=STRENGTH, guidance=GUIDANCE,
                    prompt=args.prompt, repeat=args.repeat, threads=THREADS, cooldown_s=args.cooldown,
                    pairs=[[str(a), str(b)] for a, b in pairs] or None,
                    power_at_start=power_state())
    (run_dir / "run_settings.json").write_text(json.dumps(settings, indent=2))

    if not pairs:
        images_a, images_b = list_images(INPUT_A), list_images(INPUT_B)
    rng = random.Random()
    power = settings["power_at_start"]
    if power["charger_online"] == "0":
        print("WARNING: no charger detected (ADP1 offline). Timings may be throttled.")
    print(f"Power: charger online={power['charger_online']}, battery {power['battery_status']} "
          f"{power['battery_percent']}%, governor {power['governor']}")
    print(f"Run '{run_name}': chains {chains}, {args.rounds} round(s), cooldown {args.cooldown}s\n")

    first = True
    for rnd in range(1, args.rounds + 1):
        round_dir = run_dir / f"round_{rnd:02d}"
        round_dir.mkdir()
        if pairs:
            path_a, path_b = pairs[rnd - 1]
        else:
            path_a, path_b = rng.choice(images_a), rng.choice(images_b)
        seed = args.seed if args.seed is not None else rng.randrange(2**31)
        blend = make_blend(path_a, path_b, RESOLUTION)
        blend_path = round_dir / "input_blend.png"
        blend.save(blend_path)
        print(f"Round {rnd}: {path_a.name} + {path_b.name}, seed {seed}")

        rows = []
        for chain in chains:
            if not first and args.cooldown > 0:
                print(f"  cooling down {args.cooldown:.0f}s ...")
                time.sleep(args.cooldown)
            first = False
            print(f"  chain {chain} ...", flush=True)
            row = run_one_chain(chain, blend_path, seed, round_dir, args.prompt, args.repeat)
            row.update(timestamp=datetime.now().isoformat(timespec="seconds"),
                       run=run_name, machine=args.machine, round=rnd, seed=seed,
                       image_a=path_a.name, image_b=path_b.name)
            status = f"ERROR: {row['error']}" if not row["output"] else \
                     f"load {row['load_s']}s  gen {row['gen_s']}s  peak {row['peak_ram_mb']} MB"
            print(f"    {status}")
            rows.append(row)
            append_rows([row])          # write as we go, so a crash loses nothing

        contact_sheet(round_dir, blend, rows)
        print(f"  contact sheet: {round_dir / 'contact_sheet.png'}\n")


if __name__ == "__main__":
    main()
