# A piece (.zyme)

A piece is Zyme's own layered picture, the file [Z](z) saves. It keeps every layer separate, with its place on the canvas, its blend and its opacity, so a piece opens again exactly as it was left. Each layer can also say what it was made from, which Files' inspector shows.

## What opens it

- A double-click or `Enter` in Files, or on the desktop, opens a piece in [Z](z).
- [Viz](viz) takes one too: opened or dropped on a board, it lands as a single flat picture.
- Everywhere else (Files' grid, `Space` in Files, [Look](look), [Promise](promise), [Matte](matte)) a piece shows flattened, as one picture.

## Where it comes from

Z writes one when you save (`Ctrl + S`), into Z's output folder (`~/Z` at first). On disk a piece is a folder ending in `.zyme`, holding a `manifest.json` and the layers' pixels; Files and the desktop list it as one file and never go into it.

A piece that [Viz](viz) saved is a [board](files/board).
