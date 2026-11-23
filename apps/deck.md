---
type: app
status: building
priority: unranked
constraint: chance
platforms: linux, mac, windows
connects: [z, canvas, io, file-format, matte, app-feel, app-template]
updated: 2026-11-22
---

# Deck

*Zyme Draw (`stewratt/zymeDraw`), rebuilt in Rust as a slim derivation of `zyme-canvas`. Staged on `experiment/320-deck`. The deck engine ([321]) plays a whole session in a terminal, `zyme-deck --deal [SEED]`; the window ([322]) plays one from the opening pick to the Coda's export with the six cards Z's crates already cover and the three deck cards; it opens on Zyme Draw's Setup page ([356]), with Zyme Draw's deck editor off it ([357]), and ends on Zyme Draw's Plinth, flat ([358]).*

## 1. Purpose

**Deck is card-deck collage.** A session deals cards from a deck; each card is the one tool you have for that round. You work inside it, then draw from the deck, which commits the result for good and deals the next card, until a Coda ends the piece. It's Zyme Draw's idea, kept whole: constraint outside, freedom inside, and commitment as the mechanic, not a missing feature.

**Deck is the essential Zyme Draw.** Zyme Draw is Electron and Fabric.js with a Python sidecar whose models are a 400 MB to 1 GB download. Deck keeps the cards that run on any machine with no ONNX runtime, Python or torch, and builds on what Z and Promise already settled.

## 2. Decided

- **The name is Deck** (`zyme-deck`, glyph `Dk`) (the author, 19 November 2026). *Zyme Draw already called itself "Deck" inside; `zyme-draw` is the full JS app's package name, and `Draw` is `zyme-io`'s random draw.*
- **Deck is a separate app on `zyme-canvas`**, as Promise is (`apps/z.md` §2) (the author, 19 November 2026). Its limit is the deck: chance decides the tool.
- **It's built in this workspace on `experiment/320-deck`.** zymeDraw is left as it is: the source each port reads from.
- **The canvas is fixed at 2400 × 3000**, Zyme Draw's master, and that is Deck's limit (the author, 19 November 2026). *There is no New and no canvas size: every piece is the same page, as in Zyme Draw.*
- **The card set is every Zyme Draw card that needs no external package or runtime** (the author, 19 November 2026): the house deck, plus the light pool cards Gwarp, Smieer, Lift, Fracture and Subliminal Etch ([332]). Nothing that needs the ONNX runtime, Python or torch comes in, so Splatt, Transfer and Shattered Transfer stay out. **Stamp's cutout is Matte's** (`zyme_matte::subject`, U²-Net-p in Rust through `tract`).
- **Deeper is an experiment** (the author, 19 November 2026): Real-ESRGAN (a 5 MB ONNX) run through `tract` as Matte runs its model, a card that turns itself off where the model is absent ([333]).
- **The full JS app retires once Deck is good** (the author, 19 November 2026), and Splatt and the Transfers go with it. *Desktop Zyme's Tauri migration is dropped (`CONTEXT.md` §4.5): Deck is the rebuild, so the JS app isn't kept as the `zyme-draw` extra for the heavy cards.*
- **Deck follows Zyme Draw's UX to a tee** (the author, 20 November 2026), and **the Plinth is flat**: the one departure the author chose, a Slint presentation of the finished piece rather than Zyme Draw's three.js room (the author, 20 November 2026). *Every decision in Zyme Draw was deliberate; the 3D room would be the one heavy, GPU-bound piece of Deck, and the moment it marks needs the piece, not the scene.*

## 3. The inventory

*Read against zymeDraw `main` d74bed4, 18 November 2026. "Covered" means the Rust is already in Z's crates.*

**The core loop**

| Piece | Rust today | Coverage |
|---|---|---|
| Folders, random draw, a pull server | `zyme-io` (`Config`, `Draw`, `pull`) | Covered |
| The opening page: Zyme Draw's Setup (input and output folders, card faces and their set, the deck line, Begin session, ← setup back) | `opening`; `studio`; the folders `zyme-io`'s | Built: [356] |
| The deck editor: Zyme Draw's `DeckEditor.jsx` (the pool, 12 to 20 cards, saved decks, Use this deck) | `editor`; `studio`; saved decks in `deck.json` | Built: [357] |
| Opening pick: 24 in a 6 × 4 grid, take two (one placed, one stashed) | `zyme_io::Draw`; the grid in `studio` | Built: [322] |
| Placement: move, scale, rotate, with a standing mask brush | `zyme-canvas` transform, masks; `card::graft` | Built: [322] |
| Full-resolution master, flatten after every commit | `zyme-canvas` piece and history, `zyme-format`; `studio` | Built: [322] |
| Export at the Coda | `zyme-canvas::export`, `zyme-io` output folder and stamp | Built: [322] |
| The Plinth at the Coda: Zyme Draw's `Plinth.jsx` and its FINISHED panel (the piece, its states leafed with C, Saved to:, Open output folder, Start a new composition) | `studio` (`State`, `plinth`); `Plinth` in `ui/app.slint`; flat, no 3D | Built: [358] |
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

**Later, light** ([332]): Gwarp (`warp`, ported from it), Smieer (`smudge`, ported from it), Lift (selection, copy), Fracture, Subliminal Etch.

**Later, from the opening page** (rumination [348], #601, reversing "Foundry and the Plinth stay with the JS app"): Foundry as a room inside Deck ([359]), whose door sits beside Begin session and isn't drawn until its room is built. The deck editor ([357]) was the first of these rooms, and the Plinth ([358]) came in flat at the session's end.

**An experiment:** Deeper (Real-ESRGAN, 5 MB ONNX, through `tract`, [333]).

**Left out, heavy:** Splatt (SHARP, about 2.7 GB and torch), Transfer and Shattered Transfer (style models, already stashed in Zyme Draw); they retire with the JS app. Zyme Draw's dependency install (`MlSetup.jsx`, its Setup row and first-launch page) has no counterpart: Deck downloads nothing before a session.

## 4. How it's built

- **One program**, where Zyme Draw is three (React in Electron, an Express file server, a Python sidecar): a Slint window through `zyme-app`, the canvas from `zyme-canvas`, folders from `zyme-io`, cutouts from `zyme-matte` as a library on a thread.
- **The rules are a pure `deck` module** ([321]): card ids and filenames, never pixels, so a whole session can be played and tested with no window. The window sends a `Session` one `Action` at a time (deal, commit, Skim's keep or bury, the Coda's accept or delay) and reads back what it may show; an action that isn't legal now is refused and changes nothing. A seed replays a session exactly.
- **The deck's order is private.** No accessor returns the cards in order: the window can ask what's been spent and how many of each remain (the Coda hidden), as Zyme Draw's selectors do, so a tool that shows what's next can't be written by mistake.
- **The opening page is `opening`, with no window** ([356]): Zyme Draw's `Setup.jsx`, which is that app's first page, so here too there is one page, not a start page with Setup behind it. Deck opens on it; Begin session (or Enter, as Zyme Draw's form submits) checks the input (read) and output (write) folders with `validateFolder`'s rules and words (there, a folder, readable or writable; `~` is Home, and a relative path is taken from Home), says what's wrong under each field, and writes both to Deck's entry in `io.json` only when both pass, so the next session deals from them and Nodes shows the same. "← setup", at the head of the panel, comes back from anywhere in a session, the piece let go with no confirm, as Zyme Draw's link does; Start a new composition at the end stays, as in Zyme Draw. Card faces (optional) is a folder of sets, one subfolder each, kept with the active set under `faces` in Deck's settings file (`deck.json`); a set's face is worn first, its copy face then its first, and a card it leaves out borrows the built-in one (`faces::face_in`, Zyme Draw's `cardArtSources`). The deck line names the deck chosen and its count, with the Deck editor button beside it in Zyme Draw's 2 : 1 row. Browse… opens Zyme's folder browser (`zyme_app::pick_folder_in`). The words are `uiText.json`'s `setup`. Not ported: an http(s) input folder (Zyme Draw's `image-source.js`; Deck's draw is `zyme_io::Draw` over a local folder, and a remote one needs a draw in `zyme-io`), which the page refuses with Zyme Draw's own words for a local-only folder; the guide sheet, which is Docs' `deck/opening` here; the Foundry door, until [359].
- **The deck editor is `editor`, with no window** ([357]): Zyme Draw's `DeckEditor.jsx`, a room over the opening page, its words `uiText.json`'s `deckEditor`. What a deck may hold lives there, not in `deck`, as Zyme Draw keeps it out of `deck.js`: 12 to 20 cards (`DECK_FLOOR`, `DECK_CAP`), at most 3 of a design, and the rules run on any spec they're handed. It opens on the deck chosen (the house deck's counts, unnamed, when it's the house deck); the pool is every design in `cards::DESIGNS`, in Zyme Draw's order, each with its face, name, description and a − ×n + stepper, a card with none dimmed, Searcher, Skim and Delay tagged "deck card"; the count line stays at the top while the pool scrolls and says too few or over the cap. House deck is the one starting point. Save deck keeps the counts under the name typed, replacing a deck of that name, the whole list written to `decks` in `deck.json` and cleaned as Zyme Draw's server cleans it (50 decks, 60-character names, 9 copies a line). With 50 saved, a new name is refused, where Zyme Draw's server keeps the first 50 and so drops the deck just saved with nothing said ([377]): the room stays on the deck and its error line says "The list is full: 50 decks are saved. Delete one, then save this deck."; a name already saved still replaces its deck, and no saved deck is dropped to make room. Load and Delete work on that list. Use this deck hands back the house deck when the counts are the house deck's, else the deck under its name or "Custom deck"; the opening page's deck line names it, and Begin session deals it (`Session::redeal`, from the session's next seed, so a seed still replays a session with it; Start a new composition deals it again). The deck chosen lasts for the run, as Zyme Draw's `App.jsx` holds it: Deck opens on the house deck. A card Deck hasn't built (`registry::BUILT`) is shown as Zyme Draw shows a card its machine can't run (`cardAvailability.js`): dimmed, tagged "not on this machine", its + disabled; a deck holding one (a saved deck carried in) is turned back to the editor at Begin with Zyme Draw's notice, which clears once the card is out. The guide link opens Docs' `deck/editor`. Not ported: the card zoom on a face's click (Deck has none yet) and the dashed border of an unavailable card (Slint draws no dashes; it's dimmed further instead).
- **The table is `studio`, with no window** ([322]): the session, the canvas, the card in hand, the grids pictures are taken from and the folders. It's Zyme Draw's `Editor.jsx` lifecycle. The window (`main.rs`, `ui/app.slint`) passes on what the user did, runs the work the studio asks for on a thread (a grid's tiles, the pictures taken and Stamp's cutout, the export), hands back what it found and shows the panel, the dock and the grid the studio describes.
- **Each card is a Rust trait object** (`card::Card`): `begin`, `update`, `commit`, `cleanup` and `controls`, plus what Zyme Draw's registry entries declare (a grid to pick from, work on the worker, `touches` for `skipBake`, `ready`, `may` for the deck actions it's fenced to, `dock` for Skim's turned card). `registry::card` maps an id to one; an id with no entry is a placeholder round. The window never names a card: it draws the rows `controls` returns (hints, sliders, modes, buttons, card faces) and sends back which row moved. Deck's house deck is the built cards at their house copies (`registry::deck`, 13 cards) until the rest are built; the deck editor builds others from the same cards.
- **Shared chassis, as Zyme Draw's:** `card::graft` is Ghost (screen), Stain (multiply), Stamp (a cutout at half size) and both placements. Each picture is a layer with a white mask, moved, scaled and turned by Move's handles (`Canvas::transforms`), with the standing mask brush: Arrange (W), Erase (E, the mask Brush painting black) and Restore (R, white); a double-click picks which placed picture to arrange, never the piece under them. Ghost and Stain add the layer's own opacity, brightness and contrast, live. `card::reveal` is Blur and Dust (the canvas's Blur and Noise at its own opening sizes), with the one shared brush block. `card::hue` is an HSV adjustment layer over the piece, its opacity the influence.
- **The deck is the button.** One press (or Enter) commits the card in hand, flattens the piece to one layer at 2400 × 3000 and deals the next card. The commit reopens the piece as a new document, which is what clears the undo history (`zyme-canvas`'s undo is on, at its default cap): undo works inside a card and never reaches past a commit. A card's own setup (its pictures, the Hue layer) is part of that new document, so undo can't take the card's picture away either. The camera refits at each commit, as Zyme Draw's re-fit at each change of phase.
- **The Coda exports.** Accepting it (or dealing it with no Delay held) writes `deck-<stamp>.png` into Deck's output folder (`io.json`'s `deck` entry, `~/Deck` by default), flattened on a thread through `zyme_canvas::export`.
- **The Plinth ends the session** ([358]): Zyme Draw's `Plinth.jsx`, flat by the author's ruling. When the Coda lands, the canvas area gives way to the finished piece, face on and large on the plain ground (the pasteboard, as the grids'), at the size Zyme Draw's camera opens on: fitted with a fifth more air on the tighter side. Its states are Zyme Draw's state cache: every commit that changes the piece keeps a small copy (960 px on its longer side, where Zyme Draw keeps a full-size JPEG) captioned "the opening", "the stash return" or "after Ghost"; Searcher, Skim and Delay keep none, as Zyme Draw's `skipBake` cards don't. C (no Ctrl or Alt) leafs piece → state 1 → … → piece, the last state being the piece itself; the caption at the foot is `uiText.json`'s `plinth` ("C: step through earlier states", "state 2 of 7 · after Blur"), and only with more than one state. It only looks: nothing there exports or re-enters a state. The panel beside it is Zyme Draw's FINISHED: "The piece is complete.", the writing line, then the thumbnail, "Saved to:", the path and Open output folder (Files on that folder, as Nodes opens one), or "Export failed:"; then Start a new composition, or Enter, which deals the same deck again at the opening grid, as Zyme Draw's restart does; "← setup" still goes to the page. The canvas under it takes no pointer, wheel or key. What the 3D carried that the flat view can't: orbiting the piece as an object (grab to turn it), its stretcher-bar edge in the UI's grey seen at an angle, scroll to zoom into the detail and right-drag to pan, the damped camera's drift, and the lossless master on the face (the Plinth's is a 1500 px copy).
- **Stamp turns itself off without its model.** Its cutter is `zyme_matte::subject`, which downloads U²-Net-p (4.6 MB) the first time; when that fails (no network the first time), the whole picture is placed and the panel says the erase brush is the scissors, Zyme Draw's own degraded mode.
- **The faces are Zyme Draw's**, built into the program (`faces`): Ghost, Stain, Stamp (each with a second face), Blur, Dust (second face too), Hue, Searcher, Skim, Delay, the Coda and Stash Return, and the ZYME mark for the one back, 7.0 MB in all. They're kept at 200 px wide once decoded, scaled once. The flip is Zyme Draw's turn (560 ms, its curve), drawn in the plane: the dealt card leaves the deck as its back, narrows to its edge and opens on its face.
- **The look is Desktop language v0** (`core/app-feel.md`). The card faces, the card names, the deck as the button and its flip, the place green and stash amber, and the Coda stay Zyme Draw's. The window stops at its minimum size (420 px of canvas and the 320 px panel), nothing cut off there in the opening, a placement, a card with its controls, a card's grid and the finished piece (`nothing_is_cut_off_at_the_minimum_size`), and the opening page and the deck editor scroll rather than cut anything off (`the_opening_page_fits_at_the_minimum_size`, `a_deck_holding_an_unbuilt_card_is_turned_back_to_the_editor`).
- **Not yet:** Soften (the canvas has no mask-feathering brush), the ground picker (the ground is paper white), the deck overlay listing spent and remaining cards, Zyme Draw's card zoom and its sounds, hover names on the controls (the keys are written under the modes), and a reduced-motion flip.
- **`--screenshot FILE [--after S] [--steps N]`** takes N of the obvious next steps through the window's own callbacks (the first is the opening page's Begin session), waits and saves the window, as Z's, Gallery's and Terminal's do; `QT_QPA_PLATFORM=offscreen` needs no display.

## 5. Open

Nothing from [320] (#561): its rulings are §2 and `CONTEXT.md` §4.5, and #107's last point, where Zyme Draw's rebuild fits, is settled by it.

## 6. Sources

- **Zyme Draw** (`stewratt/zymeDraw`): `frontend/src/editor/deck.js` (rules), `cards/registry.jsx` (the card shape), `Plinth.jsx` and `DeckPanel.jsx`'s `Complete` (the end), `cards/*.jsx` (one file per card), `brushCore.js`, `shatter.js`, `copy/uiText.json` (names and words), `assets/cards/` (faces), and its `CLAUDE.md` for the invariants.
- **`core/app-feel.md`**: the feel already harvested from it, 24 October 2026.
