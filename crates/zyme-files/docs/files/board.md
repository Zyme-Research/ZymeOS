# A board (.zyme)

A board is a reference board saved by [Viz](viz): pictures gathered with no edge, each one moved, scaled, turned or flipped where you left it. It is a `.zyme` like a [piece](files/piece), with each picture a layer holding its original pixels and how it is placed, so nothing is lost when a picture is turned or shrunk.

## What opens it

- A double-click or `Enter` in Files, or on the desktop, opens a board in [Viz](viz), as you left it, look and grid included.
- [Z](z) opens it too, as a piece, with the turns and scales baked into the pixels.
- Files' grid, [Look](look) and the other apps show the whole board flattened, as one picture.

## Where it comes from

Viz writes one when you save (`Ctrl + S`), into Viz's output folder (`~/Viz` at first, offering `board.zyme`). Viz marks every board it saves, which is how Files tells a board from a piece.
