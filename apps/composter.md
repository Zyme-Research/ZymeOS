---
type: app
status: idea
priority: unranked
constraint: chance
platforms: linux, windows
connects: [files, file-format, shell]
updated: 2026-11-11
---

# The Composter

## 1. Purpose

The trash as a compost bin. Pictures thrown away aren't only kept until emptied: after a few days they start to rot into each other, for real. You open the trash a week later and find what you threw in has bled colours, swapped pieces and started to rot together. *Deletion is inverted into generation.*

Zyme collects a lot of pictures, so the bin fills with material. The Composter is what that material does while nobody is looking. Nothing announces it; it just happens.

## 2. Decided

- **The bin is a creative app, not a deletion mechanism.**
- **Breaking provenance inside the bin is acceptable** (`CONTEXT.md` §4, "Broken lineage is aesthetically legitimate").
- **The rot is destructive: it changes the trashed files themselves,** not copies or a view of them. Put back returns what the file has become. *The author's ruling of 10 November 2026: what goes in the bin is pictures, not important documents, and people rarely change their minds about what they throw away.*
- **Nothing happens for a grace period of about two days** after a file is trashed. Until then, Put back returns it as it went in. *Time to change your mind, the one reason a trash exists.*
- **No fanfare.** Nothing tells you a file is composting or what stage it's in: no badge, no stage name, no diary, no notification. The trash looks like a trash. *A surprise, not a feature.*
- **The stage names (§3) are internal only:** for the code and these docs, never shown.
- **Names rot too, on the files themselves:** accents and stacked combining marks creep into a picture's name as it composts, so Put back returns it under its rotted name. *The cheapest effect, and the one a listing shows.*

## 3. Leaning

*10 November 2026, from an investigation of bokashi (§5) and of glitch and blending techniques (§6), revised the same day by the rulings in §2. All [leaning]: a direction, not a spec.*

- **Pictures only.** Files the decoder can't open sit in the trash as in any trash. *The bin's material is pictures; rotting anything else would only break it.*
- **Flat pictures first, by pixel blending.** *The bin will mostly hold flat images.* Manifest blending for `.zyme` files (swapping layer references, interleaving layer order: every pointer still resolves to real pixels) is the later, `.zyme`-specific layer, with chunk-level glitching on top.
- **No daemon or timer.** A pass runs when the session starts and when the trash is opened, and catches up on whatever has come due since the last one. A picture's stage comes from the trash's own deletion date and how much has been thrown in on top of it; each stage's effects are a function of a seed, the bin's contents and the stage, so a pass that is missed or run twice changes nothing. *Nothing in the background, and a machine that was off for a week catches up on its next start.* The stage each picture has reached is recorded beside it, out of sight (§4).
- **Stages, not a continuum.** Each stage draws from a pool of effects that overlaps the next, so the change is gradual:
  1. **Fresh** (the grace period): intact.
  2. **Soft:** channel shift; colours bleeding in from neighbours (palette transfer, a tint toward a neighbour's average).
  3. **Mingled:** a rot mask (§6) decides where a neighbour eats in; tile swaps; grafted fragments.
  4. **Humus:** pixel sorting inside the rotted areas; generation loss.
- **Neighbours only influence a picture once it has left Fresh.** *Bokashi's rule, and what makes it read as fermenting rather than as a filter.*
- **No new dependencies.** A library crate of plain functions on decoded RGBA buffers, on `image` and `fastrand`, which the workspace already has. No ImageMagick, sox, ffmpeg, models or network.

## 4. Open

- The grace period's exact length, how long each later stage lasts, and how much "thrown in on top" counts for.
- Where a picture's stage is recorded: an extended attribute, a line in its `.trashinfo`, or a small file in the trash folder.
- Whether a picture put back remembers the bin (a `derived` record naming what it blended with).
- Whether the bin pulls in occasional server images as fresh entropy.
- Garbage collection of unreferenced `.zyme` chunks (`core/file-format.md`): the Composter may want orphans to stay.
- The contained world: macOS's Bin can't be listed (`apps/files.md`), so nothing composts there; Windows' Recycle Bin is untested.

## 5. What bokashi found

Bokashi (`stewratt/bokashi`, January 2026) was the first attempt: a Python daemon decaying the files of `~/Compost` in place on a 12-hour timer, through ImageMagick, sox and ffmpeg. It ran on 117 pictures for up to 49 cycles each. Its in-place decay is carried over, behind a grace period; its stack, its daemon and its visible diary are not. These are:

- **A decay score with overlapping stages** (fresh, fermenting, decomposing, mulch, humus). Each stage's pool of effects overlaps the next.
- **Cross-pollination after a maturity threshold:** a picture that has rotted a little has a chance each cycle to be influenced by a random other one: a low blend, a tint toward its average colour, or a scaled and turned fragment pasted with multiply, screen or difference.
- **Filename rot** with combining marks.
- **PNG byte corruption gives broken files or dull noise; JPEG scan-data corruption (after the SOS marker, leaving `FF` bytes alone) is the organic one.** Generation loss from repeated low-quality re-encoding looks organic too.
- Nearly every image effect it shelled out for is plain pixel maths.

## 6. Techniques

Each is a few dozen lines on an RGBA buffer.

- **Rot mask:** a mould-like mask grown from seeded spores (a cellular automaton, or Gray-Scott reaction-diffusion at thumbnail size), used as the blend weight between two pictures. *The compost metaphor itself: growth fronts decide where one picture eats another.*
- **Palette transfer:** match a picture's per-channel mean and spread to a neighbour's. One picture's content in another's colours.
- **Tile swap:** swap small tiles between pictures by seeded choice. Reads as cross-contamination.
- **Channel shift:** offset the channels, or take one from a neighbour.
- **Generation loss:** re-encode as low-quality JPEG several times with a one-pixel shift between passes (`image`'s own codec).
- **Pixel sort:** sort runs of pixels by lightness between threshold breaks, kept to the rotted areas.
- **JPEG databending:** a rare event at most; the decoder may refuse the result, so it needs a fallback.

Passed over: phase and magnitude swaps (need an FFT crate, hard to read), Poisson blending (slow, seamless rather than strange), image quilting (costly), anything for audio or video (needs codecs), reading other files' bytes as pixels (only pictures compost).

Ancestors: exquisite corpse; glitch art and databending (`CONTEXT.md`); Basinski's *Disintegration Loops*; Napier's *Digital Landfill*. No shipped operating system's trash was found that composts.
