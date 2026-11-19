# Orb

Orb shows a folder of pictures as a wall of rounded, raised cells that you look at as if from inside a sphere. The wall has no edge: drag it any way you like and it keeps coming, the folder's pictures turning up again and again in different places. It is for wandering through a big folder, a few hundred pictures or a few thousand, and pulling out the ones that catch your eye.

It is an experiment, and may not stay.

## Moving

- **Drag** anywhere to move the wall. It never ends, in any direction.
- **Scroll** moves it too.
- The cell under the pointer goes a little darker.

## Opening and copying a picture

- **Click** a cell to open its picture in Look. Look's arrows then step through the folder.
- **Right-click** a cell and choose **Copy**, or press **Ctrl + C** with the pointer over it. The picture is now on the clipboard: paste it into Z or Promise as a layer, onto a Viz board, or into a folder in Files or onto the desktop.

Dragging moves the wall, so a picture is never dragged out of Orb. Copy and paste is how one leaves.

## Changing how it looks

**Tab** opens the controls, and closes them again.

| Control | What it changes |
|---|---|
| Lens | How the wall bends. 0 is flat. Below 0 it bulges toward you, as far as -2, where the middle fills most of the window. Above 0 it shrinks away, and past 0.5 the whole wall draws in to a ball in the middle of the window, as far as 1. |
| Emboss | How raised the cells' edges look. |
| Width | How far in from the edge the raised rim reaches. It is as wide all the way round a cell. |
| Cells | How many cells make up the pattern. Fewer are bigger. |
| Round | How round the cells' corners are. |
| Gap | The space between cells. |
| Seed | Which pattern of cells. Every number is a different one. |

- **Up** and **Down** choose a control; **Left** and **Right** change it (hold **Shift** for bigger steps). Or press and drag along its bar.
- **R** puts everything back as it began.

### Presets

A preset is a look you've given a name, so you can flip between a few and compare them.

- **S** saves the look as it stands: type a name, then **Enter** (**Esc** to cancel). Saving under a name already there replaces it.
- The presets are listed under the controls. Click one, or go down to it and press **Enter**, to bring it back.
- **Delete**, with a preset chosen, removes it.

Orb opens with the look it had when it was last closed.

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files and Zyme pieces, not those in folders inside it. The folder is read when Orb opens; open it again to see pictures added since.

A folder with only a few pictures gets fewer, bigger cells, and its pictures repeat more often.

To show another folder:

- In **Files**, right-click in the folder and choose **Open in Orb**.
- Or wire Orb's input to it in **Nodes**, or from the terminal:

```
zyme-io set orb in ~/Pictures/wall
zyme-orb ~/Pictures/wall
```

The first changes the folder Orb opens on from then on; the second opens it on a folder just this once.

## Measuring

From the terminal, `zyme-orb --bench ~/Zyme` drags the wall along a fixed path for 1,200 frames and prints how long the frames took. `zyme-orb --screenshot orb.png ~/Zyme` writes one frame as a picture without opening a window. `zyme-orb --set lens=-2 --set round=1 ~/Zyme` starts with those controls set so (it works with the other two as well). `zyme-orb --help` lists the rest.

## Where things are kept

- The look and your presets: `~/.config/zyme/orb.json`.
- Small copies of the pictures: the thumbnails Files and Look already keep, in `~/.cache/thumbnails/`. They are safe to delete; they're made again as needed.

Orb never changes or moves your pictures.
