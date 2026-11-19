# Noise

A brush that lays grain into the layer where you paint: one grey offset per pixel of the canvas. Key `N`.

## Options

- **Size**: the brush, 6 to 300 screen pixels.
- **The tip**, beside Size: Round, or a brush made in [Brush Designer](brush-designer). A brush tip greys Softness.
- **Spacing**: how far apart the brush's dabs fall, 1 to 200% of its size. Low is one smooth mark; high is separate stamps.
- **Dynamics**: **Flow**, how much each dab adds, and what changes from dab to dab: **Size jitter**, **Scatter** (to either side of the stroke), **Flow jitter**, and for a brush tip **Angle**, **Angle jitter** and **Follow stroke**. All off to start; **Reset** puts them back.
- **Softness**: how gently the edge of the brush fades.
- **Strength**: how strong the grain is.

## Keys

- `[` and `]` make the brush smaller and larger, `Shift` by 10; `Shift + drag` resizes it.
- `Esc` lets go of a stroke that hasn't marked yet.

On a mask Noise lays grain on the mask, for grainy cutouts. Zoomed out, the canvas on screen averages the grain, so it looks fainter than it is; at 100% you see all of it. Each stroke is one undo step.
