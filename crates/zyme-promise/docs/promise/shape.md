# Shape

Places a shape on the canvas and makes it a selection: a cookie cutter. Key `U`.

## Options

- **The shape**, a dropdown: seven primitives (circle, rectangle, rounded, triangle, star, ring, hexagon), then every shape in the shape library, `~/Zyme/shapes`, which [Z](z) shares.
- **New shapes**, at the foot of the same dropdown: from the picture in hand's alpha (or the ground's), from its brightness (by a threshold and a softness), or from the selection. Each is saved into the library and chosen.
- **New, Add, Subtract, Intersect**: what `Enter` does with the selection there is.

## Keys

- **Drag** to draw the shape out; `Shift` keeps its proportions.
- **Drag inside** it to move it, a **handle** to scale it, the **knob** above it to turn it (`Shift` snaps to 15°).
- `Enter` makes it the selection as the mode says. `Shift + Enter` adds it, `Ctrl + Enter` subtracts it, `Shift + Ctrl + Enter` intersects. While a shape is placed, `Enter` doesn't commit the picture in hand.
- `Esc` drops the shape, leaving the selection as it was.

**What is permanent:** nothing, yet: a shape only makes a selection. What [Select](promise/select)'s Delete and Cut then do with it is.
