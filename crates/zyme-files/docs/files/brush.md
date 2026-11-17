# A brush (.zb)

A brush is a brush tip: a greyscale mask saying where, and how strongly, a stroke takes effect. White is full effect, black none. What a brush does is up to the tool using it: [Z](z)'s and [Promise](promise)'s Blur, Noise and Erase brushes paint through it, and Z's mask Brush takes it as its tip.

## What opens it

- [Brush Designer](brush-designer) opens your brushes from its own list, to change and save them again.
- Z and Promise list every brush in their **Brushes** menu. Nothing opens a brush with a double-click.

## Where it comes from

Brush Designer makes it, from noise, a shape or a picture run through a stack of steps, and saves it into your own brushes (`~/.local/share/zyme/brushes`); the brushes that come with Zyme OS sit beside them. On disk a brush is a folder ending in `.zb`, holding the mask as a 16-bit PNG and the steps that made it, so it can be opened again and changed. Files and the desktop list it as one file.
