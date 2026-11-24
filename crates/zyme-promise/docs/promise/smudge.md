# Smudge

A brush that picks the picture up and drags it along, like a finger through wet paint. Key `S`.

## Options

- **Size**: the brush, 6 to 500 screen pixels (Smudge stops lower than the other brushes, which go to 1000: past 500 it can't keep up on a large canvas).
- **Softness**: how gently the edge of the brush fades.
- **Strength**: how far each dab carries what it picked up.

Smudge stays round: it takes no brush tip.

## Keys

- `[` and `]` make the brush smaller and larger, `Shift` by 10; `Shift + drag` resizes it.
- `Esc` lets go of a stroke that hasn't marked yet.

**What is permanent:** every stroke, the moment you let go. There's no undo. Smudge works the picture in hand, or the ground when nothing is in hand, and reaches past the picture's edge. With a selection it reaches only inside it.
