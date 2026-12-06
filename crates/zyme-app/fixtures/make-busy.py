#!/usr/bin/env python3
"""Draws the busy test sheet, `busy.png`, that `zyme_app::custom_theme`'s
readability test reads ([479], [482]).

Run from anywhere: `python3 crates/zyme-app/fixtures/make-busy.py`. It
writes `busy.png` beside this script, the same bytes every run (the noise
is seeded). Standard library only.

`busy.png` is 960 x 600 (so it's scaled to the 1920 x 1200 sheet, as any
sheet of another size is), every element covered in hard black, white and
saturated stripes and blots.
"""

import math
import random
import struct
import zlib
from pathlib import Path

WIDTH, HEIGHT = 1920, 1200


def png(path, width, height, rows):
    """Writes rows of RGBA bytes as an 8-bit PNG."""
    raw = b"".join(b"\x00" + bytes(row) for row in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    )


class Sheet:
    def __init__(self, width, height):
        self.width, self.height = width, height
        self.rows = [bytearray(width * 4) for _ in range(height)]

    def fill(self, x, y, width, height, colour):
        line = (bytes(colour) + b"\xff") * width
        for row in range(y, y + height):
            self.rows[row][4 * x : 4 * (x + width)] = line


def busy():
    """The test sheet: hard stripes and blots everywhere, at half size."""
    width, height = WIDTH // 2, HEIGHT // 2
    sheet = Sheet(width, height)
    rng = random.Random("busy")
    colours = [(0, 0, 0), (255, 255, 255), (255, 0, 0), (0, 200, 255), (255, 230, 0), (40, 0, 120), (0, 140, 40)]
    for row in range(height):
        x = 0
        while x < width:
            run = rng.randint(2, 10)
            sheet.fill(x, row, min(run, width - x), 1, colours[(x // 7 + row // 5) % len(colours)])
            x += run
    for _ in range(400):
        cx, cy, r = rng.randrange(width), rng.randrange(height), rng.randint(3, 30)
        colour = rng.choice(colours)
        for y in range(max(0, cy - r), min(height, cy + r)):
            span = int(math.sqrt(max(0, r * r - (y - cy) ** 2)))
            left, right = max(0, cx - span), min(width, cx + span)
            if right > left:
                sheet.fill(left, y, right - left, 1, colour)
    return sheet


def main():
    here = Path(__file__).resolve().parent
    test = busy()
    png(here / "busy.png", test.width, test.height, test.rows)


if __name__ == "__main__":
    main()
