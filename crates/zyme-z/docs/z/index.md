# Z

Z is the main workstation for making collages. You bring pictures in as layers, then blur, smudge, warp, erase and mask them together, push their colour around, and finish the whole piece with adjustment layers over everything. It is built for collage, not for drawing: its brushes work the pictures rather than make marks of their own.

Undo is on in Z, and nothing is spent or limited. Its companion with no undo is [Promise](promise).

## Starting

Open **Z** from the start menu, or run `zyme-z` in a [Terminal](terminal). Give it a picture or a `.zyme` piece, `zyme-z PICTURE`, and it opens on that; a `.zyme` double-clicked in [Files](files) opens in Z. Each piece is its own window.

You see the tools down the left, the canvas in the middle, an options bar along the top for the tool in hand, and on the right ADJUST, blend and opacity, then LAYERS.

## Using it

- **New…** (File) asks for the canvas size, with presets and your recent sizes. **Canvas size…** changes it later.
- **Import** (`I`) draws a picture at random from your input folder; **Open image…** picks one. Pictures dropped on the canvas from Files or the desktop land as new layers, and a picture copied in Files pastes with `Ctrl + V`.
- The tools, each with its own page: [Move](z/move), [Blur](z/blur), [Dust](z/dust), [Erase](z/erase), [Smieer](z/smieer), [Gwarp](z/gwarp), [Select](z/select) (quick selection, magic wand, marquees and lassos) and [Shape](z/shape), and the mask's [Brush](z/brush). Blur, Dust and Erase take brush tips from the **Brushes** menu, made in [Brushes](brushes). Right-click a tool and choose **Show documentation** to read its page.
- **Masks** hide pixels without erasing them. Add one with `M`, click its thumbnail to paint it; on a mask the Brush (`P`) paints black to hide and white to reveal.
- **ADJUST** changes the current layer's hue, saturation, lightness, brightness and contrast. **Layer ▸ New adjustment layer** adds Blur, Dust or Hue/Saturation over everything below.
- **Cut out subject** selects the main subject of the current layer.
- **Image ▸ Deeper** lays a frame in the canvas's shape over it: move it, scale it by its corners, then press Enter. The picture is flattened, cropped to the frame and upscaled back to the canvas's size, as one layer; Esc drops the frame or cancels the wait, and Undo brings every layer back. Without the Upscaler installed the crop is enlarged plainly, and the status line says so.
- **Save** writes a `.zyme` piece to your output folder; **Export as PNG** writes the whole canvas as a picture. On a custom theme sheet (opened from Settings) it leaves the guides out and asks where, offering `~/Themes`, where Settings finds themes. Drag a layer row out of Z onto Files or the desktop to get it as a PNG.
- **Settings…** sets the input and output folders and which tools show on the bar.

## Keys

`?` opens the Keys sheet, which lists every key. The main ones:

- `V` Move, `B` Blur, `D` Dust, `E` Erase, `S` Smieer, `G` Gwarp, `U` Shape, `Q` Select (again for the next kind).
- `[` and `]` make the brush smaller and larger; `Shift + drag` resizes it.
- `Space + drag` or `Ctrl + drag` pans, `Ctrl + scroll` zooms, `0` fits the canvas.
- `Ctrl + Z` undoes, `Ctrl + Shift + Z` redoes.
- `Ctrl + A` selects all, `Ctrl + D` deselects, `Ctrl + Shift + I` inverts the selection.
- `Ctrl + J` copies the selection to a new layer, or duplicates the layer.
- `Ctrl + C`, `Ctrl + X` and `Ctrl + V` copy, cut and paste.
- `Ctrl + E` merges down, `Ctrl + Shift + E` merges the visible layers.
- `H` and `Shift + H` flip the layer; `Y` turns Mirror on or off.
- `M` adds a mask; `Shift + M` adds one that hides.
- `Ctrl + Shift + O` cuts out the subject.
- `Ctrl + S` saves, `Ctrl + Shift + S` saves as, `Ctrl + Shift + W` exports as PNG.
- `F10` reaches the menu bar; `Esc` closes a panel.
