# Viz

Viz is a reference board: an endless board where you gather pictures and arrange them while you work, in a window of its own beside [Z](z). You can move, scale, turn, flip and reorder the pictures; their own pixels are never changed.

A board is saved as a `.zyme` piece. Other apps see it flattened, as one picture.

## Starting

Open **Viz** from the start menu, or run `zyme-viz`. Give it a board, `zyme-viz BOARD.zyme`, to open it as you left it. Any other picture or `.zyme` piece given to it opens as one picture on a new, untitled board.

You see an empty board under the top bar and its menus: File, Edit and Arrange.

## Using it

- **Getting pictures in:** drop files from [Files](files), the desktop or another program; paste with `Ctrl + V` (a picture copied in Files, or an image copied elsewhere); or **File ▸ Import…** (`I`).
- **Arranging:** click a picture to select it, drag to move, drag a corner to scale, drag just outside a corner to turn. Drag across the empty board to select several.
- **Board settings…** (File) sets the background colour and a grid (none, dots or lines), saved with the board.
- **Save** writes the board into your `~/Viz` folder the first time, then in place.

## Keys

`?` opens the Keys sheet. The main ones:

- `Shift + click` or `Ctrl + click` adds a picture to the selection, or takes it out.
- `Shift + drag` a corner scales freely; `Shift` while turning snaps to 15°.
- `H` flips horizontally, `Shift + H` vertically.
- `Ctrl + ]` and `Ctrl + [` bring forward and send backward; with `Shift`, to the front and to the back.
- `Delete` removes the selected pictures.
- `Ctrl + A` selects all, `Ctrl + D` selects nothing.
- `Ctrl + V` pastes at the cursor; `I` imports a picture.
- `Ctrl + Z` undoes, `Ctrl + Shift + Z` redoes.
- Scroll zooms to the cursor; `Space + drag` or a middle drag pans; `0` fits the pictures.
- `Ctrl + O` opens a board; `Ctrl + S` saves, `Ctrl + Shift + S` saves as.
- `F10` reaches the menus; `Esc` puts a drag back, or selects nothing.
