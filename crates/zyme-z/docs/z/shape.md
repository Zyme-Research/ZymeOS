# Shape

Places a shape on the canvas and makes it a selection: a cookie cutter. Key `U`.

## Options

- **The shape**, a dropdown: seven primitives (circle, rectangle, rounded, triangle, star, ring, hexagon), then every shape in your shape library, `~/Zyme/shapes`.
- **New shapes**, at the foot of the same dropdown: from the current layer's alpha, from its brightness (by a threshold and a softness), or from the selection. Each is saved into the library and chosen. A shape is a brush tip too, so [Brush Designer](brush-designer)'s brushes can be shapes.
- **New, Add, Subtract, Intersect**: what `Enter` does with the selection there is.

## Keys

- **Drag** to draw the shape out; `Shift` keeps its proportions.
- **Drag inside** it to move it, a **handle** to scale it, the **knob** above it to turn it (`Shift` snaps to 15°).
- `Enter` makes it the selection as the mode says. `Shift + Enter` adds it, `Ctrl + Enter` subtracts it, `Shift + Ctrl + Enter` intersects.
- `Esc` drops the shape, leaving the selection as it was.

What you do with the selection then is [Select](z/select)'s.
