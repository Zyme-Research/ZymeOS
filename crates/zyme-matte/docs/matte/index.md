# Matte

Matte cuts the subject out of pictures, on your machine, and builds libraries of cutouts. You bring pictures in, look them over, cut them, keep the cutouts you like and export them as PNGs with transparent backgrounds. [Z](z) and [Promise](promise) use the same cutter for their **Cut out subject**.

The first time it cuts, Matte downloads its model (about 5 MB), so connect to the network once.

## Starting

Open **Matte** from the start menu, or run `zyme-matte`. You see the buttons along the top, an empty grid in the middle, and on the right the cutout's settings, where Export writes, and the keys.

## Using it

- **Bring pictures in** with Import (a picture at random from Matte's input folder), Open image…, Open folder…, or by dropping files and folders on the window. They wait in the grid.
- **Click** a waiting picture to take it out, then **Cut** the rest.
- Each cutout shows on a checkerboard as it is done. **Click** one to leave it out of the export, again to keep it.
- **CUTOUT** on the right: Trim to the subject, write the mask too, and the Edge, which drops faint alpha along the edge.
- **EXPORT TO:** your output folder (`~/Matte` at first), or a named library in `~/Zyme/cutouts`. **Export** writes every kept cutout there.
- **Clear** throws the grid away. **Settings** sets the input and output folders.

## From the command line

Matte also cuts without a window, for scripts:

```
zyme-matte --run <file|folder|-> [--out <folder> | --library <name>] [--mask] [--no-trim]
```

`-` reads file and folder names from standard input, one a line. Each cutout's path is printed on its own line. [Command line](shell/command-line) shows how to chain Matte with the other tools.

## Keys

- `I` imports a picture at random.
- `Ctrl + O` opens a picture, `Ctrl + Shift + O` a folder.
- `Ctrl + Return` cuts what waits.
- `Ctrl + E` exports.
- `Esc` closes Settings.
