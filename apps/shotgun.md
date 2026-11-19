---
type: app
status: building
priority: unranked
constraint: chance
platforms: linux, mac, windows
connects: [io, file-format, app-template, files]
updated: 2026-11-17
---

# Shotgun

*Designed in conversation 23 October 2026 (issue [49], #83).*

## 1. Purpose

**A utility that turns a finished picture into raw material for the next one.** You load an image (a `.zyme` you made, or any source picture), fire, and it scatters square "bullet holes" across it. Each hole is a random square crop, and exporting dumps them all into the output folder: a blast of abstract square slices of your composition, which go back into the input folders of the canvas apps. It closes a loop: what you made becomes what you make from.

## 2. Decided

*23 October 2026 (#83), built 25 October 2026.*

- **Canvas, then Fire, Reroll, Export.** The picture shows; Fire draws the holes over it, Reroll shoots again as often as you like, Export writes the current blast. *Nothing is written until you export, so firing is free.*
- **Input:** open a file or press a key for a random picture from its input folder (`zyme-io`, `~/Zyme` by default, every app's output left out). A `.zyme` is flattened (`zyme_format::flatten`).
- **Spread:** uniform over the whole picture by default; a click **aims** the blast, the holes clustering round the point like a shotgun's spread, with a **choke** for how tight.
- **Holes:** squares, never rotated, each a random size between a min and a max share of the picture's short side; they may overlap, and each sits wholly inside the picture.
- **Count:** 1–64, default 12.
- **Export:** every crop resampled to one square size (512, 1024 or 2048; default 1024) and written as a PNG straight into its output folder (`zyme-io`, `~/Shotgun` by default), named from the source and the blast so they sort together.
- **Seeded:** one seed per blast lays the holes on screen and the crops exported, so the export is exactly what's shown.
- **Crops record their lineage in the folder's sidecar** *(3 November 2026, [114], #175; it was "no lineage for now")*. Crops stay plain PNGs; Export adds a `derived` entry per crop to the output folder's `.zyme-library.json`, `{"from": <the picture shot>, "how": "zyme-shotgun crop <x>,<y> <side>px"}` (`core/file-format.md` §2), so Files' lineage leads from a crop back to its picture. A record that can't be written is said in the status line; the crops are there.
- **Headless with `--run`** *(17 November 2026, [274], #474)*. `zyme-shotgun --run <file|folder|->` blasts every picture given (a folder's as `zyme_io::images` walks it, `-` the paths on stdin, one a line) and exports its crops with no window and no Slint started, in Matte's shape (`src/run.rs`). Every setting the window has is a flag with the window's default and limits (`--count` 1–64, `--min`/`--max` 2–100 % of the short side, `--size` 512/1024/2048, `--aim <x%>,<y%>` and `--choke` 0–1), and `--seed` repeats a blast exactly; without it each picture takes a fresh seed, said on stderr. `--out` or the output `io.json` has, read and never written. Each crop's path goes to stdout, one a line, so it pipes into `zyme-matte --run -`; lineage as Export records it. Exits 0, 1 if any picture failed (the rest still run), 2 on a usage error. *The terminal half of Relay (#84), with nothing run automatically.*
- **Plain Slint, on its Qt backend** (every app's since #176; winit before). The picture is a Slint `Image` and the holes rectangles over it; there's nothing to paint, so no `zyme-canvas` (`CONTEXT.md` §4.5).

## 3. Leaning

- **Settings re-lay the same shot.** Changing the count, the sizes or the choke after firing keeps the seed, so you tune a blast rather than lose it; Reroll and a new aim are new shots.
- **Choke as a Gaussian:** a hole's centre is drawn round the point with a spread from half the short side (choke 0) to a twentieth (choke 1); one that would leave the picture is drawn again up to eight times, then pushed back inside.

## 4. Open questions

- **Drag-in from other apps:** the design wants it, but winit can't take a drop from another program (`core/drag-and-drop.md`). Qt would, but Shotgun then leaves the canvas apps' backend.
- Should the output folder feed straight back into a canvas app's input by default, closing the loop without a setting?

## 5. Ideas

- A hole-map image of the blast beside the crops (out of scope for #83).
- A per-blast subfolder (out of scope for #83).
- Rotation and non-square holes (out of scope for #83).
- Several aim points in one blast; a choke that stretches into an ellipse.

## 6. Research

- The design conversation of 23 October 2026, recorded in issue #83.
- Zyme Draw and Z's random import (`zyme_io::Draw`): the same draw, the same folders.

## 7. MVP

**Built 25 October 2026** (`crates/zyme-shotgun/` 0.1.0, in `zyme-desktop` 0.3.2; #83):

- **The window:** along the top Import, Open image…, Fire, Reroll, Export, the status line and Settings (its input and output folders, its `io.json` entry `shotgun`, followed within a second). The picture in the middle on the canvas apps' dark void, fitted; the holes over it as hairline squares (light outside, dark inside, so they show on anything), each with the number its file carries; the aim as a small cross. On the right: the picture's name and size, Count, Min size % and Max size %, Choke and "Whole picture", the export size (512², 1024², 2048²) and the keys. **At its minimum** (0.7.0, `core/app-feel.md` §3.15, [303]): the window can't be made smaller than 626 × 205 (626 × 283 while Settings is open), the top bar whole, the status eliding. The column on the right scrolls where the window is shorter than it; the Settings panel sits in layouts of its own over the window, so its size counts while it's open; the void keeps 240 px for the hint. Shotgun's test asks `zyme_app::testing::assert_fits_at_minimum` empty, with Settings open and with an aimed blast under a long name. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **Keys:** I imports at random, Mod + O opens, F fires, R rerolls, Esc scatters an aimed blast over the whole picture again (or closes Settings), Mod + E exports. A click on the picture aims a new blast there.
- **Loading:** read on a thread of its own, a `.zyme` flattened with `zyme_format::flatten`; one at a time. A new picture takes a new seed and isn't fired yet.
- **Export** runs on a thread of its own and writes `<source>-<YYYYMMDD-HHMMSS>-NN.png` (UTC, NN from 01) into the output folder as `io.json` names it, making it again if it's gone. A stamp already taken there (two exports in one second) becomes `<stamp>-2`, so nothing is overwritten.
- **Tested without a window** (`src/tests.rs`): holes always fit at every size, aim and choke; the seed lays the same blast and settings re-lay it; aiming clusters and choke tightens it; crops are exactly what each hole covers; Import draws a `.zyme` from its input and flattens it; Export writes exactly the blast on screen, sorted, at the chosen size, into `~/Shotgun`.
- **Headless** (0.6.0, [274]): `--run` as §2 has it, tested without a window: the parse and the limits, `io.json` read and never written, and a run over a file (four 512 px crops, the same four again from `--seed 7`), a folder (its own output inside it left out) and stdin (a bad line fails, the rest run).
- **Gaps:** no drag-in (the Qt backend could take drops since #176, but nothing does yet; §4); no lineage (§2); the window hasn't been driven by hand yet.

## 8. Connects to

- **io:** its input and output folders, as every app (`zyme-io`).
- **file-format:** flattens `.zyme` pieces to shoot them; lineage would need it (§4).
- **files:** Open image… is Files' picker; lineage for flat images would be Files'.
- **app-template:** made with `zbuild new shotgun`, on `zyme-app`.
