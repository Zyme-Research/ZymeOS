# Orb

Orb shows a folder of pictures as a wall of rounded, raised cells that you look at as if from inside a sphere. The wall has no edge: drag it any way you like and it keeps coming, the folder's pictures turning up again and again in different places. It is for wandering through a big folder, a few hundred pictures or a few thousand, and pulling out the ones that catch your eye.

It is an experiment, and may not stay.

## Moving

- **Drag** anywhere to move the wall. It never ends, in any direction.
- **Scroll** moves it too.
- The cell under the pointer goes a little darker.
- **O** sets the wall drifting on its own, slowly, as if you were rolling round the inside of the sphere; **O** again stops it. It drifts the way you last dragged or scrolled it (to the left until you have), at the speed of the **Orbit** control, and pauses while you hold the wall, drag a control or have the menu open. Stopped with **O**, it starts again at the same speed.

The space between the cells, and around them when the lens draws the wall in to a ball, is black whatever your theme. Black is what lets the wall feel far away and big; any colour there flattens it.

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
| Orbit | How fast the wall drifts on its own, in pixels a second, up to 200. 0, where it begins, is still. |
| Folder | Which folder's pictures it shows. A field to type in, not a slider: see "Which pictures". |

- **Up** and **Down** choose a control; **Left** and **Right** change it (hold **Shift** for bigger steps). Or press and drag along its slider.
- **R** puts everything back as it began, the wall still again (the folder is kept).

### Presets

A preset is a look you've given a name, so you can flip between a few and compare them.

- **S** saves the look as it stands: type a name, then **Enter** (**Esc** to cancel). Saving under a name already there replaces it.
- The presets are listed under the controls. Click one, or go down to it and press **Enter**, to bring it back.
- **Delete**, with a preset chosen, removes it.

Orb opens with the look it had when it was last closed, drifting if it was. A preset keeps its orbit too, so one can be a slow drift.

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files and Zyme pieces, not those in folders inside it. Orb keeps watching the folder while it's open: a picture copied in joins the wall within a second or so of the copy finishing, and one deleted leaves it. You stay where you are on the wall, though which picture sits in which cell may shuffle.

A folder with only a few pictures gets fewer, bigger cells, and its pictures repeat more often.

To show another folder:

- In Orb, press **Tab** and go down to **Folder** and press **Enter** (or click in its field), type the folder's path (`~` is your home folder, as in `~/Pictures/wall`) and press **Enter**. The wall changes at once, and Orb remembers the folder for next time. If the path isn't a folder Orb can read, the row says so and nothing changes; **Esc** leaves it as it was.
- In **Files**, right-click in the folder and choose **Open in Orb**.
- Or wire Orb's input to it in **Nodes**, or from the terminal:

```
zyme-io set orb in ~/Pictures/wall
zyme-orb ~/Pictures/wall
```

The first changes Orb's folder from then on, and an Orb already open moves to it; the second opens it on a folder just this once, and that Orb stays on it whatever its input is wired to, until you choose a folder in its panel.

## Measuring

From the terminal, `zyme-orb --bench ~/Zyme` drags the wall along a fixed path for 1,200 frames and prints how long the frames took. `zyme-orb --screenshot orb.png ~/Zyme` writes the window as it first shows as a picture (with no screen, put `QT_QPA_PLATFORM=offscreen` before it). `zyme-orb --set lens=-2 --set round=1 ~/Zyme` starts with those controls set so (it works with the other two as well; `--set orbit=20` starts it drifting, though a screenshot or the bench doesn't drift). `zyme-orb --help` lists the rest.

## Where things are kept

- The look and your presets: `~/.config/zyme/orb.json`.
- Small copies of the pictures: the thumbnails Files and Look already keep, in `~/.cache/thumbnails/`. They are safe to delete; they're made again as needed.

Orb never changes or moves your pictures.
