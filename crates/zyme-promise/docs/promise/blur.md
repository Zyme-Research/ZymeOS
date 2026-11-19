# Blur

A brush that softens the picture where you paint. Key `B`.

## Options

- **Size**: the brush, 6 to 300 screen pixels.
- **The tip**, beside Size: Round, or a brush made in [Brush Designer](brush-designer). A brush tip greys Softness.
- **Spacing**: how far apart the brush's dabs fall, 1 to 200% of its size. Low is one smooth mark; high is separate stamps.
- **Dynamics**: **Flow**, how much each dab adds, and what changes from dab to dab: **Size jitter**, **Scatter** (to either side of the stroke), **Flow jitter**, and for a brush tip **Angle**, **Angle jitter** and **Follow stroke**. All off to start; **Reset** puts them back.
- **Softness**: how gently the edge of the brush fades.
- **Strength**: how much of the blur each stroke lays in.
- **Radius**: how far the blur reaches, 2 to 80 pixels.

## Keys

- `[` and `]` make the brush smaller and larger, `Shift` by 10; `Shift + drag` resizes it.
- `Esc` lets go of a stroke that hasn't marked yet.

**What is permanent:** every stroke, the moment you let go. There's no undo. Blur works the picture in hand, or the ground when nothing is in hand, and reaches past the picture's edge. With a selection it reaches only inside it.

To blur the whole canvas at once, use **Image ▸ Blur…**.
