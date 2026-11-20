---
type: app
status: building
priority: unranked
constraint: chance
platforms: linux, mac, windows
connects: [z, canvas, io, file-format, matte, app-feel, app-template]
updated: 2026-11-19
---

# Deck

*Zyme Draw (`stewratt/zymeDraw`), rebuilt in Rust as a slim derivation of `zyme-canvas`. Staged on `experiment/320-deck`. The deck engine ([321]) plays a whole session in a terminal, `zyme-deck --deal [SEED]`; the window ([322]) plays one from the opening pick to the Coda's export with the six cards Z's crates already cover and the three deck cards.*

## 1. Purpose

**Deck is card-deck collage.** A session deals cards from a deck; each card is the one tool you have for that round. You work inside it, then draw from the deck, which commits the result for good and deals the next card, until a Coda ends the piece. It's Zyme Draw's idea, kept whole: constraint outside, freedom inside, and commitment as the mechanic, not a missing feature.

**Deck is the essential Zyme Draw.** Zyme Draw is Electron and Fabric.js with a Python sidecar whose models are a 400 MB to 1 GB download. Deck keeps the cards that run on any machine with no ONNX runtime, Python or torch, and builds on what Z and Promise already settled.

## 2. Decided

- **The name is Deck** (`zyme-deck`, glyph `Dk`) (the author, 19 November 2026). *Zyme Draw already called itself "Deck" inside; `zyme-draw` is the full JS app's package name, and `Draw` is `zyme-io`'s random draw.*
- **Deck is a separate app on `zyme-canvas`**, as Promise is (`apps/z.md` §2) (the author, 19 November 2026). Its limit is the deck: chance decides the tool.
- **It's built in this workspace on `experiment/320-deck`.** zymeDraw is left as it is: the source each port reads from.
- **The canvas is fixed at 2400 × 3000**, Zyme Draw's master, and that is Deck's limit (the author, 19 November 2026). *There is no New and no canvas size: every piece is the same page, as in Zyme Draw.*

## 3. The inventory

*Read against zymeDraw `main` d74bed4, 18 November 2026. "Covered" means the Rust is already in Z's crates.*

**The core loop**

| Piece | Rust today | Coverage |
|---|---|---|
| Folders, random draw, a pull server | `zyme-io` (`Config`, `Draw`, `pull`) | Covered |
| Opening pick: 24 in a 6 × 4 grid, take two (one placed, one stashed) | `zyme_io::Draw`; the grid in `studio` | Built: [322] |
| Placement: move, scale, rotate, with a standing mask brush | `zyme-canvas` transform, masks; `card::graft` | Built: [322] |
| Full-resolution master, flatten after every commit | `zyme-canvas` piece and history, `zyme-format`; `studio` | Built: [322] |
| Export at the Coda | `zyme-canvas::export`, `zyme-io` output folder and stamp | Built: [322] |
| The deck's rules (`deck.js`) | `zyme_deck::deck`, `zyme_deck::cards` | Built: [321] |
| The card registry and the 745 × 1040 faces | `card`, `registry`, `faces` | Built: [322] |

**The house deck** (20 cards, plus the Coda and Stash Return)

| Card | Copies | Rust today | Coverage |
|---|---|---|---|
| Ghost (second picture, screen) | 1 | `Blend::Screen`, `Draw`; `card::graft` | Built: [322] |
| Stain (second picture, multiply) | 1 | `Blend::Multiply`, `Draw`; `card::graft` | Built: [322] |
| Stamp (cut out a subject, place it) | 2 | `zyme_matte::subject` (U²-Net-p, 4.6 MB, in Rust); `card::graft` | Built: [322] |
| Reverberate (paint with a cut-out subject, stamped along the stroke) | 1 | `zyme_matte::subject`; #127's colour stamp tip | Partly: the stamp brush is new |
| Blur (painted) | 2 | `reveal` Blur; `card::reveal` | Built: [322] |
| Dust (painted grain) | 2 | `reveal` Noise; `card::reveal` | Built: [322] |
| Hue (HSV over the canvas, with influence) | 1 | `Effect::Hsv`, opacity as influence; `card::hue` | Built: [322] |
| Closer (frame a region, crop into it) | 1 | selection, `scale`, `resize_canvas` | Partly |
| Bruise (HSV painted in) | 1 | `Effect::Hsv` as an adjustment only | Partly: an HSV reveal brush (`apps/z.md` §3) |
| Steep (one dye over everything, a blend, influence) | 1 | blends and opacity; the wash designed in [70], never built | Partly |
| Cure (the piece over itself, soft light) | 1 | soft light isn't one of the five blends | New: an effect, not a blend |
| Rails, Char (a picture broken into fragments) | 1 each | transform, erase | New: a port of `shatter.js` |
| Searcher, Skim, Delay | 1, 2, 1 | `zyme_deck::deck`; `card::deckwise` | Built: rules [321], window [322] |

**Later, light:** Gwarp (`warp`, ported from it), Smieer (`smudge`, ported from it), Lift (selection, copy), Fracture, Subliminal Etch, the deck editor.

**Left out, heavy:** Deeper (Real-ESRGAN, 5 MB ONNX; could run through `tract` later), Splatt (SHARP, about 2.7 GB and torch), Transfer and Shattered Transfer (style models, already stashed in Zyme Draw). Foundry and the three.js Plinth stay with the JS app.

## 4. How it's built

- **One program**, where Zyme Draw is three (React in Electron, an Express file server, a Python sidecar): a Slint window through `zyme-app`, the canvas from `zyme-canvas`, folders from `zyme-io`, cutouts from `zyme-matte` as a library on a thread.
- **The rules are a pure `deck` module** ([321]): card ids and filenames, never pixels, so a whole session can be played and tested with no window. The window sends a `Session` one `Action` at a time (deal, commit, Skim's keep or bury, the Coda's accept or delay) and reads back what it may show; an action that isn't legal now is refused and changes nothing. A seed replays a session exactly.
- **The deck's order is private.** No accessor returns the cards in order: the window can ask what's been spent and how many of each remain (the Coda hidden), as Zyme Draw's selectors do, so a tool that shows what's next can't be written by mistake.
- **The table is `studio`, with no window** ([322]): the session, the canvas, the card in hand, the grids pictures are taken from and the folders. It's Zyme Draw's `Editor.jsx` lifecycle. The window (`main.rs`, `ui/app.slint`) passes on what the user did, runs the work the studio asks for on a thread (a grid's tiles, the pictures taken and Stamp's cutout, the export), hands back what it found and shows the panel, the dock and the grid the studio describes.
- **Each card is a Rust trait object** (`card::Card`): `begin`, `update`, `commit`, `cleanup` and `controls`, plus what Zyme Draw's registry entries declare (a grid to pick from, work on the worker, `touches` for `skipBake`, `ready`, `may` for the deck actions it's fenced to, `dock` for Skim's turned card). `registry::card` maps an id to one; an id with no entry is a placeholder round. The window never names a card: it draws the rows `controls` returns (hints, sliders, modes, buttons, card faces) and sends back which row moved. Deck deals the built cards at their house copies (`registry::deck`, 13 cards) until the rest are built.
- **Shared chassis, as Zyme Draw's:** `card::graft` is Ghost (screen), Stain (multiply), Stamp (a cutout at half size) and both placements. Each picture is a layer with a white mask, moved, scaled and turned by Move's handles (`Canvas::transforms`), with the standing mask brush: Arrange (W), Erase (E, the mask Brush painting black) and Restore (R, white); a double-click picks which placed picture to arrange, never the piece under them. Ghost and Stain add the layer's own opacity, brightness and contrast, live. `card::reveal` is Blur and Dust (the canvas's Blur and Noise at its own opening sizes), with the one shared brush block. `card::hue` is an HSV adjustment layer over the piece, its opacity the influence.
- **The deck is the button.** One press (or Enter) commits the card in hand, flattens the piece to one layer at 2400 × 3000 and deals the next card. The commit reopens the piece as a new document, which is what clears the undo history (`zyme-canvas`'s undo is on, at its default cap): undo works inside a card and never reaches past a commit. A card's own setup (its pictures, the Hue layer) is part of that new document, so undo can't take the card's picture away either. The camera refits at each commit, as Zyme Draw's re-fit at each change of phase.
- **The Coda exports.** Accepting it (or dealing it with no Delay held) writes `deck-<stamp>.png` into Deck's output folder (`io.json`'s `deck` entry, `~/Deck` by default), flattened on a thread through `zyme_canvas::export`.
- **Stamp turns itself off without its model.** Its cutter is `zyme_matte::subject`, which downloads U²-Net-p (4.6 MB) the first time; when that fails (no network the first time), the whole picture is placed and the panel says the erase brush is the scissors, Zyme Draw's own degraded mode.
- **The faces are Zyme Draw's**, built into the program (`faces`): Ghost, Stain, Stamp (each with a second face), Blur, Dust (second face too), Hue, Searcher, Skim, Delay, the Coda and Stash Return, and the ZYME mark for the one back, 7.0 MB in all. They're kept at 200 px wide once decoded, scaled once. The flip is Zyme Draw's turn (560 ms, its curve), drawn in the plane: the dealt card leaves the deck as its back, narrows to its edge and opens on its face.
- **The look is Desktop language v0** (`core/app-feel.md`). The card faces, the card names, the deck as the button and its flip, the place green and stash amber, and the Coda stay Zyme Draw's. The window stops at its minimum size (420 px of canvas and the 320 px panel), nothing cut off there in the opening, a placement, a card with its controls, a card's grid and the finished piece (`nothing_is_cut_off_at_the_minimum_size`).
- **Not yet:** Soften (the canvas has no mask-feathering brush), the ground picker (the ground is paper white), the deck overlay listing spent and remaining cards, Zyme Draw's card zoom and its sounds, hover names on the controls (the keys are written under the modes), and a reduced-motion flip.
- **`--screenshot FILE [--after S] [--steps N]`** takes N of the obvious next steps through the window's own callbacks, waits and saves the window, as Z's, Gallery's and Terminal's do; `QT_QPA_PLATFORM=offscreen` needs no display.

## 5. Open

All in rumination [320] (#561): what starting Deck revises in `CONTEXT.md` §4.5; the essential set; whether the full JS app stays the `zyme-draw` extra (#314) or retires; Deeper; whether #107's last point is settled.

## 6. Sources

- **Zyme Draw** (`stewratt/zymeDraw`): `frontend/src/editor/deck.js` (rules), `cards/registry.jsx` (the card shape), `cards/*.jsx` (one file per card), `brushCore.js`, `shatter.js`, `copy/uiText.json` (names and words), `assets/cards/` (faces), and its `CLAUDE.md` for the invariants.
- **`core/app-feel.md`**: the feel already harvested from it, 24 October 2026.
