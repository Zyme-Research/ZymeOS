# Shotgun

Shotgun turns a finished picture into raw material for the next one. You load a picture, fire, and it scatters square holes across it. Each hole is a square crop, and Export writes them all as PNGs into its output folder, ready to feed back into the input folders of [Z](z) and [Promise](promise).

## Starting

Open **Shotgun** from the start menu, or run `zyme-shotgun`. You see the buttons along the top (Import, Open image…, Fire, Reroll, Export, Settings), the picture in the middle, and the blast's settings and the keys on the right.

## Using it

- **Import** draws a picture at random from Shotgun's input folder; **Open image…** picks one. A `.zyme` piece is flattened.
- **Fire** lays the holes over the picture, each numbered. **Reroll** lays a fresh blast.
- **Click** the picture to aim a blast there; **Whole picture** spreads it over everything again.
- On the right: **Count**, **Min size %** and **Max size %** of the holes, **Choke** (how tightly an aimed blast clusters) and the **EXPORT SIZE** (512, 1024 or 2048 pixels square).
- **Export** writes every hole as a PNG into the output folder (`~/Shotgun` at first). Nothing is overwritten.
- **Settings** sets the input and output folders.

## Keys

- `I` imports a picture at random.
- `Ctrl + O` opens a picture.
- `F` fires, `R` rerolls.
- `Esc` spreads the blast over the whole picture again, or closes Settings.
- `Ctrl + E` exports.
