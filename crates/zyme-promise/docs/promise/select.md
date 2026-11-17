# Select

Selects part of the picture in hand, or of the ground, to cut it, clear it, or keep the brushes inside it. Key `Q`. One tool, with several kinds.

## Its kinds

The first button on the options bar drops down every kind; the one picked stays until Promise closes.

- **Quick selection**, the first time: paint over what you want, and it grows over like colour, stopping at strong edges. It always adds; `Ctrl` subtracts.
- **Magic wand**: click to select by colour, within its **Tolerance**, **Contiguous** or not.
- **Rectangular** and **elliptical marquee**: drag out a box or an oval; `Shift` makes it a square or a circle.
- **Lasso**: draw round what you want.
- **Polygonal lasso**: click each corner; click the first, or `Enter`, to close. `Backspace` takes the last corner off.
- **Magnetic lasso**: click on an edge and move along it; the outline snaps to the strongest edge within its **Width** and **Contrast**. `Backspace` takes the last anchor off, `Enter` closes.

## Options

- **New, Add, Subtract, Intersect**: what a new selection does to the one there is. Quick only adds or subtracts.
- **Feather**: how soft the selection's edge is. **Anti-alias**: a smooth edge.

## Keys

- `Q` takes Select up at the kind last used; `Q` again picks the next kind, `Shift + Q` the previous.
- `Shift` adds, `Ctrl` (or `Alt`) subtracts, both intersect, for that one gesture.
- `Ctrl + A` selects all, `Ctrl + D` deselects, `Ctrl + Shift + D` reselects, `Ctrl + Shift + I` inverts, `Shift + F6` feathers.
- `Delete` clears what's selected. `Ctrl + X` cuts it out into hand.
- `Esc` cancels an outline you're drawing.

**What is permanent:** the selection itself isn't: it's never saved, and it stays across a commit. What you do with it is. **Delete** clears what's selected for good. **Cut** lifts it out as the new picture in hand and commits what was in hand, without it, to the ground. There's no Copy.
