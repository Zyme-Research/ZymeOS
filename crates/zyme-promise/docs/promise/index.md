# Promise

Promise is the companion to [Z](z), and its mirror. It has Z's canvas, tools and feel, but every gesture writes into the pixels for good: there is no undo, no masks, no adjustment layers and no stack of layers. It is for sketching fast, where nothing is precious.

A piece is a **ground** with at most one **picture in hand** over it. You work the picture in hand, then commit it to the ground. A line at the right of the status strip says each time something is committed.

## Starting

Open **Promise** from the start menu, or run `zyme-promise`. Give it a picture, `zyme-promise PICTURE`, and that picture lands in hand on an empty canvas.

You see the tools down the left, the canvas in the middle, the options bar along the top and ADJUST on the right. **File ▸ New…** picks the canvas size, once, for the whole piece.

## Using it

- **Import** (`I`) draws a picture at random from your input folder into hand, committing the one there first. Pictures dropped on the canvas, or copied in [Files](files) and pasted, land in hand the same way.
- The tools, each with its own page saying what it makes permanent: [Move](promise/move) (resize, turn, distort, flip), [Blur](promise/blur), [Noise](promise/noise), [Erase](promise/erase), [Smudge](promise/smudge), [Warp](promise/warp), [Select](promise/select) and [Shape](promise/shape). Select cuts: `Ctrl + X` lifts what is selected into hand. Right-click a tool and choose **Show documentation** to read its page.
- **ADJUST** changes the hue, saturation, lightness, brightness and contrast of the picture in hand, or of the ground when nothing is in hand. It bakes in when you let go.
- **Image ▸ Blur…, Noise… and Hue/Saturation…** apply to the whole canvas once, for good.
- **Cut out subject** erases everything but the main subject of the picture in hand.
- **Save** commits, asks for a name the first time, then saves in place. **Export as PNG** writes the whole canvas into your output folder.

## Keys

`?` opens the Keys sheet. The main ones:

- `V` Move, `B` Blur, `N` Noise, `E` Erase, `S` Smudge, `W` Warp, `Q` Select (again for the next kind, `Shift + Q` the previous), `U` Shape.
- `Enter` commits the picture in hand to the ground.
- `Delete` clears what is selected, or throws the picture in hand away.
- `I` imports a picture; `Ctrl + V` pastes one copied in Files.
- `Ctrl + A` selects all, `Ctrl + D` deselects, `Ctrl + Shift + I` inverts the selection.
- `H` and `Shift + H` flip the picture in hand.
- `[` and `]` size the brush; `Space + drag` pans, `Ctrl + scroll` zooms, `0` fits.
- `Ctrl + Shift + O` cuts out the subject.
- `Ctrl + S` saves, `Ctrl + Shift + W` exports as PNG.
- `F10` reaches the menu bar; `Esc` backs out.
