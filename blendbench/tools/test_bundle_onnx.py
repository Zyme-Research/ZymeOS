"""Tests for bundle_onnx.py on small files: the cut, the join, the manifest and its check,
and the refusals. No model, no venv, nothing written outside a temporary folder:

    python3 tools/test_bundle_onnx.py
"""
import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bundle_onnx as b  # noqa: E402


def digest(data):
    return hashlib.sha256(data).hexdigest()


class Cut(unittest.TestCase):
    def test_parts_cover_the_file_each_under_the_limit(self):
        for size in (1, 7, 8, 99, 100, 101, 199, 200, 1000, 4097):
            points = b.cut_points(size, limit=100, align=8)
            self.assertEqual(points[0][0], 0)
            self.assertEqual(sum(length for _, length in points), size)
            for (offset, length), (following, _) in zip(points, points[1:]):
                self.assertEqual(offset + length, following)  # no gap, no overlap
            self.assertTrue(all(0 < length < 100 for _, length in points), (size, points))
            self.assertTrue(all(offset % 8 == 0 for offset, _ in points))

    def test_one_part_when_it_fits(self):
        self.assertEqual(b.cut_points(99, limit=100, align=1), [(0, 99)])

    def test_the_real_file_is_cut_in_two(self):
        points = b.cut_points(b.ONNX_PINS[b.SPLIT][0])
        self.assertEqual(len(points), 2)
        self.assertTrue(all(length < 2 * 1024 ** 3 for _, length in points))

    def test_split_then_join_gives_the_file_back(self):
        data = os.urandom(1000)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            src = tmp / "w.data"
            src.write_bytes(data)
            (tmp / "out").mkdir()
            parts, whole = b.split(src, tmp / "out", b.cut_points(len(data), limit=300, align=16))
            self.assertEqual([p["name"] for p in parts], ["w.data.001", "w.data.002",
                                                          "w.data.003", "w.data.004"])
            self.assertEqual(whole, {"bytes": 1000, "sha256": digest(data)})
            paths = [tmp / "out" / p["name"] for p in parts]
            self.assertEqual(b"".join(p.read_bytes() for p in paths), data)
            self.assertEqual(b.joined_sha256(paths), digest(data))
            for part, path in zip(parts, paths):
                self.assertEqual(part["sha256"], digest(path.read_bytes()))


class Pins(unittest.TestCase):
    def test_models_rs_is_read(self):
        pins = b.read_pins(b.MODELS_RS.read_text())
        self.assertEqual(len(pins), 7)
        self.assertEqual(pins["vocab.json"]["repo"], "stable-diffusion-v1-5/stable-diffusion-v1-5")
        self.assertEqual(len(pins["text_encoder.safetensors"]["revision"]), 40)
        self.assertEqual(pins["merges.txt"]["bytes"], 524_619)
        for source in b.EXPORT_SOURCES.values():
            self.assertIn(source, pins)


class Bundle(unittest.TestCase):
    """A whole bundle from stand-in files, the split file cut at a small limit."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.onnx, self.models, self.out = root / "onnx", root / "models", root / "release"
        self.onnx.mkdir()
        self.models.mkdir()
        contents = {"vae_encoder.onnx": b"vae", "unet.onnx": b"graph",
                    "unet.onnx.data": os.urandom(5000), "taesd_decoder.onnx": b"taesd"}
        self.onnx_pins = {}
        for name, data in contents.items():
            (self.onnx / name).write_bytes(data)
            self.onnx_pins[name] = (len(data), digest(data))
        self.whole = contents["unet.onnx.data"]
        self.model_pins = {}
        for name in ("unet.safetensors", "vae.safetensors", "text_encoder.safetensors",
                     "vocab.json", "merges.txt", "lcm-lora.safetensors", "taesd.safetensors"):
            data = name.encode()
            if name in b.FROM_MODELS:
                (self.models / name).write_bytes(data)
            self.model_pins[name] = {"repo": "r/" + name, "revision": "0" * 40, "path": name,
                                     "bytes": len(data), "sha256": digest(data)}
        exported = {"contract": "c", "exporter": "e", "opset": 20, "versions": {"torch": "t"},
                    "sources": {path: self.model_pins[name]["sha256"]
                                for path, name in b.EXPORT_SOURCES.items()},
                    "files": {n: {"bytes": s, "sha256": d} for n, (s, d) in self.onnx_pins.items()}}
        (self.onnx / "manifest.json").write_text(json.dumps(exported))

    def tearDown(self):
        self.tmp.cleanup()

    def build(self):
        return b.build(self.onnx, self.models, self.out, onnx_pins=self.onnx_pins,
                       model_pins=self.model_pins, limit=2048, align=16)

    def test_the_bundle(self):
        data = self.build()
        names = sorted(p.name for p in self.out.iterdir())
        self.assertEqual(names, sorted(
            ["vae_encoder.onnx", "unet.onnx", "taesd_decoder.onnx", "unet.onnx.data.001",
             "unet.onnx.data.002", "unet.onnx.data.003", "text_encoder.safetensors", "vocab.json",
             "merges.txt", "manifest.json", "NOTES.md", *b.LICENCES]))
        self.assertFalse(self.out.with_name("release.partial").exists())
        joined = data["joined"]["unet.onnx.data"]
        self.assertEqual((joined["bytes"], joined["sha256"]), self.onnx_pins["unet.onnx.data"])
        parts = [self.out / p["name"] for p in joined["parts"]]
        self.assertEqual(b"".join(p.read_bytes() for p in parts), self.whole)
        offsets = [sum(p["bytes"] for p in joined["parts"][:i]) for i in range(3)]
        self.assertEqual([p["offset"] for p in joined["parts"]], offsets)
        self.assertTrue(all(p["bytes"] < 2048 for p in joined["parts"]))
        on_disk = json.loads((self.out / "manifest.json").read_text())
        self.assertEqual(on_disk, data)
        for asset in on_disk["assets"]:
            self.assertEqual(asset["sha256"], digest((self.out / asset["name"]).read_bytes()))
        self.assertNotIn("unet.onnx.data", {a["name"] for a in on_disk["assets"]})
        self.assertEqual(b.check_bundle(self.out), [])
        notes = (self.out / "NOTES.md").read_text()
        self.assertNotIn("$", notes)  # every placeholder filled
        self.assertIn("cat unet.onnx.data.001 unet.onnx.data.002 unet.onnx.data.003", notes)
        self.assertIn(digest(self.whole), notes)
        self.assertIn("medical advice", notes)  # SD 1.5's use-based restrictions, repeated

    def test_check_finds_a_changed_part(self):
        self.build()
        part = self.out / "unet.onnx.data.002"
        data = bytearray(part.read_bytes())
        data[0] ^= 1
        part.write_bytes(bytes(data))
        problems = b.check_bundle(self.out)
        self.assertIn("unet.onnx.data.002: not as the manifest has it", problems)
        self.assertIn("unet.onnx.data: its parts joined in order are not the file", problems)

    def test_refuses_a_file_that_differs(self):
        (self.onnx / "unet.onnx").write_bytes(b"grapH")
        with self.assertRaisesRegex(b.Refused, "unet.onnx hashes to"):
            self.build()
        self.assertFalse(self.out.exists())

    def test_refuses_a_missing_file(self):
        (self.models / "vocab.json").unlink()
        with self.assertRaisesRegex(b.Refused, "vocab.json is missing"):
            self.build()

    def test_refuses_an_export_of_other_sources(self):
        exported = json.loads((self.onnx / "manifest.json").read_text())
        exported["sources"]["taesd/diffusion_pytorch_model.safetensors"] = "f" * 64
        (self.onnx / "manifest.json").write_text(json.dumps(exported))
        with self.assertRaisesRegex(b.Refused, "taesd"):
            self.build()

    def test_refuses_a_folder_already_in_use(self):
        self.out.mkdir()
        (self.out / "something").write_text("x")
        with self.assertRaisesRegex(b.Refused, "isn't empty"):
            self.build()

    def test_refuses_the_repository(self):
        with self.assertRaises(b.Refused):
            b.refuse_in_repo(b.REPO / "blendbench" / "release")
        b.refuse_in_repo(b.REPO / "target" / "lite-onnx-release")  # gitignored: allowed


if __name__ == "__main__":
    unittest.main()
