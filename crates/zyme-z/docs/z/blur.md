# Blur

A brush that softens the layer where you paint. Key `B`.

## Options

- **Size**: the brush, 6 to 1000 screen pixels.
- **The tip**, beside Size: Round, or a brush made in [Brush Designer](brush-designer). A brush tip greys Softness.
- **Spacing**: how far apart the brush's dabs fall, 1 to 200% of its size. Low is one smooth mark; high is separate stamps.
- **Dynamics**: **Flow**, how much each dab adds, and what changes from dab to dab: **Size jitter**, **Scatter** (to either side of the stroke), **Flow jitter**, and for a brush tip **Angle**, **Angle jitter** and **Follow stroke**. Choosing a brush sets these and Spacing to the brush's own preset (all off for Round and the brushes that come with Zyme OS). A change lasts for that brush until you quit, and is still there when you come back to it; **Back to preset** puts the brush's own back. The brush file itself is never changed.
- **Softness**: how gently the edge of the brush fades.
- **Strength**: how much of the blur each stroke lays in.
- **Radius**: how far the blur reaches, 2 to 80 pixels.

## Keys

- `[` and `]` make the brush smaller and larger, `Shift` by 10; `Shift + drag` resizes it.
- `Esc` lets go of a stroke that hasn't marked yet.

Blur reaches past the layer's edge, across the whole canvas. On a mask it softens the mask's edge; on an adjustment layer it paints the effect in. With a selection it reaches only inside it. Each stroke is one undo step.
