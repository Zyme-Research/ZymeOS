"""Lay out Zyme Lite's ONNX engine files as the assets of a GitHub release (issue [410]).

Everything zyme-lite's ort engine reads, in one flat folder, so one release serves it:

  vae_encoder.onnx, unet.onnx, taesd_decoder.onnx   the export (tools/export_onnx.py), as is
  unet.onnx.data.001, unet.onnx.data.002            unet.onnx.data (3.44 GB) cut in two plain
                                                    byte ranges, each under 2 GiB: GitHub
                                                    refuses a release asset of 2 GiB or more
  text_encoder.safetensors, vocab.json, merges.txt  SD 1.5's own, from the models folder
  manifest.json                                     every asset's name, size and SHA-256; the
                                                    split file's parts and its whole size and
                                                    SHA-256; the export's versions; the sources
  NOTES.md, licence-*.{txt,md}                      the release's notes and the licence texts
                                                    (from tools/onnx_release/)

Every input is checked first and the script refuses to go on if one is missing or differs:
the export's four files against the measured hashes below (apps/lite.md section 3), SD 1.5's
three against crates/zyme-lite/src/models.rs's pins, the export's own manifest.json sources
against models.rs too, and the licence texts against theirs. The folder is built beside the
destination and renamed in only once whole and checked again from disk.

    python3 tools/bundle_onnx.py [--onnx DIR] [--models DIR] [--out DIR]
    python3 tools/bundle_onnx.py --check DIR      # a downloaded folder against its manifest

Defaults: --models ~/.local/share/zyme/lite/models, --onnx <models>/onnx,
--out ~/.local/share/zyme/lite/onnx-release (beside the models, never in the repo's tracked
files; a path in the repo is refused unless under its gitignored target/). Standard library
only, no venv. About 4.1 GB is written; the 3.4 GB file is read three times (checked, cut,
checked again from disk).

The files are derived from SD 1.5 (CreativeML Open RAIL-M): this script uploads nothing. They
are attached to a release on the author's word (decisions-log.md, 25 November 2026).

Tests, on small files, no model needed:  python3 tools/test_bundle_onnx.py
"""
import argparse
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path
from string import Template

TOOLS = Path(__file__).resolve().parent
REPO = TOOLS.parent.parent
MODELS_RS = REPO / "crates" / "zyme-lite" / "src" / "models.rs"
RELEASE = TOOLS / "onnx_release"  # NOTES.md (a template) and the licence texts

ASSET_LIMIT = 2 * 1024 ** 3  # GitHub refuses a release asset of this size or more
ALIGN = 1 << 20  # cut on a MiB boundary
SPLIT = "unet.onnx.data"

# The real export (apps/lite.md section 3; PR #714): two runs, byte-identical.
ONNX_PINS = {
    "vae_encoder.onnx": (136_717_194,
                         "bbaae74edd9612d24912065eaf709e5c815da22e45cd73c5358f2bd348cc1e09"),
    "unet.onnx": (468_702, "771cfd27385e3d1ca3548987309b4c52248049bc0eafe9288744a2dd1f73edd9"),
    "unet.onnx.data": (3_438_084_480,
                       "4b327192cc0c39b134447737dfe8c4a9de59a595a3708fe76076f46b2ee58784"),
    "taesd_decoder.onnx": (4_926_323,
                           "e1765c556f141dae06c9a438c2c9af1fb6bc44ed4420327783ffc3fef87120d6"),
}
# What the ort engine reads from the models folder (models::needed(Backend::Ort)).
FROM_MODELS = ["text_encoder.safetensors", "vocab.json", "merges.txt"]
# The export's manifest names its sources by their path under blendbench/models.
EXPORT_SOURCES = {
    "sd15/vae/diffusion_pytorch_model.safetensors": "vae.safetensors",
    "sd15/unet/diffusion_pytorch_model.safetensors": "unet.safetensors",
    "lcm-lora-sdv1-5/pytorch_lora_weights.safetensors": "lcm-lora.safetensors",
    "taesd/diffusion_pytorch_model.safetensors": "taesd.safetensors",
}

# The licence texts, read from each source's pages on 25 November 2026 (none of the three
# Hugging Face repositories holds a licence file at its pinned revision; their model cards
# name the licence): where each came from, at which commit, and its SHA-256.
LICENCES = {
    "licence-sd15.txt": (
        "huggingface.co/spaces/CompVis/stable-diffusion-license", "license.txt",
        "14d42d09bffd871b1666a084fc954a50cff72ac0",
        "be351ebe7ac01bcdbb018639aadcfd38f136b7dc3f2a3d4d3a24db51d1b210ef"),
    "licence-lcm-lora.md": (
        "huggingface.co/stabilityai/stable-diffusion-xl-base-1.0", "LICENSE.md",
        "462165984030d82259a11f4367a4eed129e94a7b",
        "19b6998b569b53ac1fc2158a8a3202c8699a9a4605b47075715d9c96be7fb6d0"),
    "licence-taesd.txt": (
        "github.com/madebyollin/taesd", "LICENSE",
        "f38b7ed32dd0aa17cb8ead2f830ec5f9ecf3475b",
        "261497cf8e9ed613ed1fa5ddf48af32cdf50545b2ccd9edd7eacc91fb9255d6e"),
}


class Refused(Exception):
    """An input is missing or isn't what it is pinned to be."""


# ---------------------------------------------------------------- hashing and pins


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 24):
            h.update(chunk)
    return h.hexdigest()


def check(path, size, digest):
    """Refuse unless `path` is there, `size` bytes long and hashes to `digest`."""
    if not path.is_file():
        raise Refused(f"{path} is missing")
    if path.stat().st_size != size:
        raise Refused(f"{path} is {path.stat().st_size:,} bytes, pinned at {size:,}")
    got = sha256(path)
    if got != digest:
        raise Refused(f"{path} hashes to {got}, pinned at {digest}")


def read_pins(text):
    """models.rs's FILES: {name: {repo, revision, path, bytes, sha256}}, its consts resolved.

    Read from the Rust source so the pins have one home; a change of layout there fails
    here loudly rather than silently."""
    consts = dict(re.findall(r'const (\w+): &str = "([^"]*)";', text))
    pins = {}
    for body in re.findall(r"ModelFile \{(.*?)\}", text, re.S):
        fields = dict(re.findall(r'(\w+): ("[^"]*"|[\w]+)', body))
        if not {"name", "repo", "revision", "path", "bytes", "sha256"} <= fields.keys():
            continue  # the struct's own definition
        value = lambda key: fields[key].strip('"') if fields[key].startswith('"') \
            else consts[fields[key]]
        pins[value("name")] = {"repo": value("repo"), "revision": value("revision"),
                               "path": value("path"), "bytes": int(fields["bytes"].replace("_", "")),
                               "sha256": value("sha256")}
    if len(pins) != 7:
        raise Refused(f"{MODELS_RS}: expected seven pinned files in FILES, read {len(pins)}")
    return pins


# ---------------------------------------------------------------- cutting and joining


def cut_points(size, limit=ASSET_LIMIT, align=ALIGN):
    """(offset, length) of each part: as few parts as keep each under `limit` bytes, all
    but the last the same length, rounded up to `align`. One part when the file fits."""
    if align >= limit:
        raise ValueError("the alignment must be smaller than the limit")
    count = max(1, -(-size // (limit - 1)))
    while True:
        length = -(-size // count)
        length = -(-length // align) * align
        if length < limit:
            break
        count += 1
    points, offset = [], 0
    while offset < size:
        points.append((offset, min(length, size - offset)))
        offset += length
    return points or [(0, 0)]


def part_names(name, count):
    """name.001, name.002, ...: `cat name.0*` joins them in order (as `split -d` names)."""
    return [f"{name}.{i:03d}" for i in range(1, count + 1)]


def split(src, folder, points):
    """Cut `src` into `folder` at `points`. Returns (parts, whole): each part's
    {name, bytes, sha256}, and the whole file's {bytes, sha256}, hashed as it is read."""
    whole = hashlib.sha256()
    parts = []
    with open(src, "rb") as f:
        for name, (offset, length) in zip(part_names(src.name, len(points)), points):
            f.seek(offset)
            h, left = hashlib.sha256(), length
            with open(folder / name, "wb") as out:
                while left:
                    chunk = f.read(min(1 << 24, left))
                    if not chunk:
                        raise Refused(f"{src} ended early, at {offset + length - left:,} bytes")
                    out.write(chunk)
                    h.update(chunk)
                    whole.update(chunk)
                    left -= len(chunk)
            parts.append({"name": name, "bytes": length, "sha256": h.hexdigest()})
    return parts, {"bytes": sum(p["bytes"] for p in parts), "sha256": whole.hexdigest()}


def joined_sha256(paths):
    """The SHA-256 of `paths` read one after another, as `cat` would join them."""
    h = hashlib.sha256()
    for path in paths:
        with open(path, "rb") as f:
            while chunk := f.read(1 << 24):
                h.update(chunk)
    return h.hexdigest()


def copy(src, folder):
    """Copy `src` into `folder`, hashing what is written. Returns its {name, bytes, sha256}."""
    h = hashlib.sha256()
    with open(src, "rb") as f, open(folder / src.name, "wb") as out:
        while chunk := f.read(1 << 24):
            out.write(chunk)
            h.update(chunk)
    return {"name": src.name, "bytes": (folder / src.name).stat().st_size, "sha256": h.hexdigest()}


def describe(folder, names):
    return [{"name": n, "bytes": (folder / n).stat().st_size, "sha256": sha256(folder / n)}
            for n in names]


# ---------------------------------------------------------------- the manifest and its check


def manifest(assets, split_file, export, sources):
    """assets: every asset but manifest.json; split_file: {name, bytes, sha256, parts}."""
    return {
        "what": "Zyme Lite's ONNX Runtime engine files (issue [410]): SD 1.5 with the LCM "
                "LoRA fused and TAESD's decoder, converted to ONNX; SD 1.5's text encoder and "
                "tokenizer files unchanged. See NOTES.md.",
        "asset_limit_bytes": ASSET_LIMIT,
        "assets": sorted(assets, key=lambda a: a["name"]),
        "joined": {split_file["name"]: {"bytes": split_file["bytes"],
                                        "sha256": split_file["sha256"],
                                        "parts": split_file["parts"]}},
        "export": export,
        "sources": sources,
    }


def check_bundle(folder):
    """A bundle folder against its manifest.json: every asset's size and SHA-256, every
    asset under the limit, and each split file's parts joined in order. Returns problems."""
    data = json.loads((folder / "manifest.json").read_text())
    problems = []
    names = {a["name"] for a in data["assets"]}
    present = {p.name for p in folder.iterdir() if p.is_file()} - {"manifest.json"}
    problems += [f"{n}: in the folder, not in the manifest" for n in sorted(present - names)]
    for asset in data["assets"]:
        path = folder / asset["name"]
        if not path.is_file():
            problems.append(f"{asset['name']}: missing")
            continue
        size = path.stat().st_size
        if size >= ASSET_LIMIT:
            problems.append(f"{asset['name']}: {size:,} bytes, 2 GiB or more")
        if size != asset["bytes"] or sha256(path) != asset["sha256"]:
            problems.append(f"{asset['name']}: not as the manifest has it")
    if (folder / "manifest.json").stat().st_size >= ASSET_LIMIT:
        problems.append("manifest.json: 2 GiB or more")
    for name, whole in data["joined"].items():
        parts = [folder / p["name"] for p in whole["parts"]]
        if not all(p.is_file() for p in parts):
            continue  # already reported as missing
        size = sum(p.stat().st_size for p in parts)
        if size != whole["bytes"] or joined_sha256(parts) != whole["sha256"]:
            problems.append(f"{name}: its parts joined in order are not the file")
        if not set(p["name"] for p in whole["parts"]) <= names:
            problems.append(f"{name}: a part is not an asset")
    return problems


# ---------------------------------------------------------------- NOTES.md


def paragraph5_and_attachment(licence):
    """SD 1.5's paragraph 5 and Attachment A, word for word from its licence text."""
    para = re.search(r"^5\. Use-based restrictions\..*$", licence, re.M)
    attachment = re.search(r"^Attachment A\n.*", licence, re.M | re.S)
    if not (para and attachment):
        raise Refused("licence-sd15.txt: paragraph 5 or Attachment A not found")
    lines = [line.strip() for line in attachment.group(0).splitlines() if line.strip()]
    # "Attachment A", "Use Restrictions", the lead-in, then the "- " items.
    quoted = "\n".join(f"> {line}" + ("  " if not line.startswith("- ") else "")
                       for line in lines)
    return f"> {para.group(0).strip()}", quoted


def notes(template, sources, export, parts, whole, assets):
    para5, attachment = paragraph5_and_attachment((RELEASE / "licence-sd15.txt").read_text())
    used = {}
    for name, pin in sources.items():
        used.setdefault((pin["repo"], pin["revision"]), []).append(f"`{pin['path']}`")
    labels = {"stable-diffusion-v1-5/stable-diffusion-v1-5": "SD 1.5",
              "latent-consistency/lcm-lora-sdv1-5": "The LCM LoRA",
              "madebyollin/taesd": "TAESD"}
    sources_rows = "\n".join(
        f"| {labels.get(repo, repo)} | `{repo}` | `{revision}` | {', '.join(paths)} |"
        for (repo, revision), paths in used.items())
    parts_rows = "\n".join(
        f"| `{p['name']}` | part {i} of {len(parts)} of `unet.onnx.data` (the UNet's weights), "
        f"bytes {p['offset']:,} to {p['offset'] + p['bytes'] - 1:,} |"
        for i, p in enumerate(parts, 1))
    versions = ", ".join(f"{k} {v}" for k, v in export["versions"].items()) + "."
    sums = "\n".join(f"{a['sha256']}  {a['name']}" for a in sorted(assets, key=lambda a: a["name"]))
    return Template(template).substitute(
        parts_rows=parts_rows, sources_rows=sources_rows,
        opset=export["opset"], versions=versions,
        whole_bytes=f"{whole['bytes']:,}", whole_sha256=whole["sha256"],
        part_count=len(parts), part_names=" ".join(p["name"] for p in parts),
        sha256sums=sums, sd15_paragraph5=para5, sd15_attachment_a=attachment,
        sd15_licence_rev=LICENCES["licence-sd15.txt"][2],
        lcm_licence_rev=LICENCES["licence-lcm-lora.md"][2],
        taesd_licence_rev=LICENCES["licence-taesd.txt"][2])


# ---------------------------------------------------------------- the bundle


def inputs(onnx, models, onnx_pins, model_pins):
    """Check every input; refuse on the first that's missing or differs. Returns the
    export's manifest (its versions and sources, checked against models.rs's pins)."""
    for name, (size, digest) in onnx_pins.items():
        check(onnx / name, size, digest)
    for name in FROM_MODELS:
        check(models / name, model_pins[name]["bytes"], model_pins[name]["sha256"])
    for name, (_, _, _, digest) in LICENCES.items():
        if not (RELEASE / name).is_file() or sha256(RELEASE / name) != digest:
            raise Refused(f"{RELEASE / name} is missing or isn't the licence text read")
    exported = json.loads((onnx / "manifest.json").read_text())
    for path, name in EXPORT_SOURCES.items():
        if exported["sources"].get(path) != model_pins[name]["sha256"]:
            raise Refused(f"the export's manifest.json has {path} at "
                          f"{exported['sources'].get(path)}, models.rs pins {name} at "
                          f"{model_pins[name]['sha256']}")
    for name, (size, digest) in onnx_pins.items():
        if exported["files"].get(name) != {"bytes": size, "sha256": digest}:
            raise Refused(f"the export's manifest.json differs from the pin for {name}")
    return exported


def build(onnx, models, out, onnx_pins=ONNX_PINS, model_pins=None, limit=ASSET_LIMIT,
          align=ALIGN):
    """Assemble the bundle in `out` (which must not exist yet, or be empty). Returns the manifest."""
    model_pins = model_pins or read_pins(MODELS_RS.read_text())
    if out.exists() and any(out.iterdir()):
        raise Refused(f"{out} isn't empty: move or remove it first")
    exported = inputs(onnx, models, onnx_pins, model_pins)
    print("inputs checked: every file matches its pin", flush=True)

    work = out.with_name(out.name + ".partial")
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)  # beside `out`, so the rename stays on one filesystem
    assets = []
    for name in onnx_pins:
        if name != SPLIT:
            assets.append(copy(onnx / name, work))
    points = cut_points(onnx_pins[SPLIT][0], limit, align)
    parts, whole = split(onnx / SPLIT, work, points)
    if (whole["bytes"], whole["sha256"]) != onnx_pins[SPLIT]:
        raise Refused(f"{SPLIT} changed while it was cut")
    for part, (offset, _) in zip(parts, points):
        assets.append(dict(part))
        part["offset"] = offset
    print(f"{SPLIT} cut into {len(parts)} parts", flush=True)
    for name in FROM_MODELS:
        assets.append(copy(models / name, work))
    for name in LICENCES:
        assets.append(copy(RELEASE / name, work))

    sources = {name: model_pins[name] for name in
               ("unet.safetensors", "vae.safetensors", "text_encoder.safetensors", "vocab.json",
                "merges.txt", "lcm-lora.safetensors", "taesd.safetensors")}
    export = {k: exported[k] for k in ("contract", "exporter", "opset", "versions")}
    (work / "NOTES.md").write_text(notes((RELEASE / "NOTES.md").read_text(), sources, export,
                                         parts, whole, assets))
    assets += describe(work, ["NOTES.md"])
    split_file = {"name": SPLIT, **whole, "parts": [
        {k: p[k] for k in ("name", "offset", "bytes", "sha256")} for p in parts]}
    data = manifest(assets, split_file, export, sources)
    data["licences"] = {name: {"from": f"https://{where}", "file": file, "commit": commit}
                        for name, (where, file, commit, _) in LICENCES.items()}
    (work / "manifest.json").write_text(json.dumps(data, indent=2) + "\n")

    problems = check_bundle(work)  # again, from disk
    if problems:
        raise Refused("the bundle doesn't check: " + "; ".join(problems))
    if out.exists():
        out.rmdir()  # empty, checked above
    work.rename(out)
    return data


def refuse_in_repo(out):
    """The bundle is never written among the repo's tracked files (target/ is gitignored)."""
    out = out.resolve()
    if out.is_relative_to(REPO) and not out.is_relative_to(REPO / "target"):
        raise Refused(f"{out} is in the repository: use a folder outside it, or under target/")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    data_dir = Path("~/.local/share/zyme/lite").expanduser()
    parser.add_argument("--models", type=Path, default=data_dir / "models",
                        help="the models folder (SD 1.5's text encoder and tokenizer files)")
    parser.add_argument("--onnx", type=Path, help="the export's folder (default: MODELS/onnx)")
    parser.add_argument("--out", type=Path, default=data_dir / "onnx-release",
                        help="the bundle folder, written whole or not at all")
    parser.add_argument("--check", type=Path, metavar="DIR",
                        help="check a bundle folder against its manifest.json, write nothing")
    args = parser.parse_args()

    try:
        if args.check:
            problems = check_bundle(args.check.expanduser())
            for problem in problems:
                print(f"  {problem}")
            print("ok: every asset and the joined parts match manifest.json" if not problems
                  else f"{len(problems)} problem(s)")
            sys.exit(1 if problems else 0)
        out = args.out.expanduser()
        refuse_in_repo(out)
        models = args.models.expanduser()
        data = build((args.onnx or models / "onnx").expanduser(), models, out)
    except Refused as refusal:
        sys.exit(f"refused: {refusal}")

    total = 0
    for asset in data["assets"]:
        total += asset["bytes"]
        print(f"  {asset['name']:>26} {asset['bytes']:>13,} bytes  sha256 {asset['sha256']}")
    total += (out / "manifest.json").stat().st_size
    joined = data["joined"][SPLIT]
    print(f"  {SPLIT + ' (joined)':>26} {joined['bytes']:>13,} bytes  sha256 {joined['sha256']}")
    print(f"{out}: {total:,} bytes in {len(data['assets']) + 1} assets, each under 2 GiB")


if __name__ == "__main__":
    main()
