# Brush

Paints a layer's mask in grey: black hides the layer, white reveals it. Key `P`.

The Brush is on the tool bar only while a mask is targeted: click a mask's thumbnail in LAYERS, or make an adjustment layer current. Without one it leaves the bar and `P` does nothing. **Add mask** (`M`) and **Add mask, hiding** (`Shift + M`) put it in hand on the new mask.

## Options

- **The two swatches**: the grey it paints over the other one. A click swaps them.
- **Size**: the brush, 6 to 500 screen pixels.
- **The tip**, beside Size: Round, or a brush made in [Brush Designer](brush-designer). A brush tip greys Hardness.
- **Spacing**: how far apart the brush's dabs fall, 1 to 200% of its size. Low is one smooth mark; high is separate stamps.
- **Dynamics**: **Flow**, how much each dab adds, and what changes from dab to dab: **Size jitter**, **Scatter** (to either side of the stroke), **Flow jitter**, and for a brush tip **Angle**, **Angle jitter** and **Follow stroke**. Choosing a brush sets these and Spacing to the brush's own preset (all off for Round and the brushes that come with Zyme OS). A change lasts for that brush until you quit, and is still there when you come back to it; **Back to preset** puts the brush's own back. The brush file itself is never changed.
- **Hardness**: how sharp the edge of the brush is.
- **Opacity**: how much of the grey each stroke lays down.

## Keys

- `X` swaps black and white; `Shift + D` puts them back to black over white.
- `[` and `]` make the brush smaller and larger; `Shift + drag` resizes it.
- `Ctrl + I` inverts the mask.

Black and white only, for now. Each stroke is one undo step.
