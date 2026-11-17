# Blur

A brush that softens the layer where you paint. Key `B`.

## Options

- **Size**: the brush, 6 to 300 screen pixels.
- **The tip**, beside Size: Round, or a brush made in [Brush Designer](brush-designer). A brush tip shows **Spacing** and greys Softness.
- **Softness**: how gently the edge of the brush fades.
- **Strength**: how much of the blur each stroke lays in.
- **Radius**: how far the blur reaches, 2 to 80 pixels.

## Keys

- `[` and `]` make the brush smaller and larger, `Shift` by 10; `Shift + drag` resizes it.
- `Esc` lets go of a stroke that hasn't marked yet.

Blur reaches past the layer's edge, across the whole canvas. On a mask it softens the mask's edge; on an adjustment layer it paints the effect in. With a selection it reaches only inside it. Each stroke is one undo step.
