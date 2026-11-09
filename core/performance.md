---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [canvas, z, promise, drag-and-drop, app-feel]
updated: 2026-11-09
---

# Performance

*How smooth every Zyme app has to be, and how it's measured (9 November 2026, [177], #302). Z's brushes and drags were choppy on the bare-metal Surface Laptop 3; this file holds the rules every interactive path follows, the tools that measure them, and the numbers. Later issues update the table in §6 rather than adding sections.*

## 1. Purpose

A tool that stutters under the hand isn't finished, however right its output. This file sets one bar for every app (the reference machine and a frame budget), the rules that keep a path under it, and the two measuring tools Z ships with: a per-frame timing log and a benchmark anyone can run on an installed machine, with no Rust toolchain. Before a rendering path changes, it's measured; after, it's measured the same way.

## 2. Decided

The smoothness rules, from #302 (the author's spec):

1. **[decided]** **The reference machine is the Surface Laptop 3** (4-core Ice Lake, integrated graphics). Every interactive gesture holds **60 fps there, 16 ms a frame**, measured by `zyme-z --bench`. *It's the slowest machine the author works on daily, and the core runs on cheap hardware (`CONTEXT.md` §2.10).*
2. **[decided]** **Never hand the screen more pixels than it shows.** *A 4096² canvas fitted at 20% shows a twenty-fifth of its pixels; converting and scaling the rest every frame is pure waste.*
3. **[decided]** **Work per frame follows what changed, not the size of the document.** *A dab costs the same on 2048² as on 8192².*
4. **[decided]** **During a gesture, show a fast preview; finish at full quality on release.** *The hand needs to see where things go, not the final resample.*
5. **[decided]** **At most one redraw per displayed frame; input accumulates between frames, and none is dropped.** *Flattening faster than the screen paints is heat; dropping moves breaks strokes.*
6. **[decided]** **Nothing heavy at the press:** prepare ahead, or do it piece by piece. *The press is when the hand is most sensitive to lag.*
7. **[decided]** **Every interactive path has a timing test.** *What isn't measured drifts.*

And the tools (#302):

- **[decided]** **The timing log.** `ZYME_PERF=1` in the environment (the only switch, no menu item) makes Z write a tab-separated log, one file per launch, `~/.cache/zyme/perf/z-<YYYYMMDD-HHMMSS>.tsv` (UTC, the platform's cache folder elsewhere). Off, the timings cost one branch on a relaxed atomic at each point; nothing is read or stored. *So it can stay in release builds and run on the reference machine.*
- **[decided]** **The benchmark.** `zyme-z --bench` replays fixed gestures on generated documents, prints p50 / p95 / max per gesture, and writes the same table to `~/.cache/zyme/perf/z-bench-<stamp>.txt`, to send. It opens a real Z window and plays the gestures on screen, so the backend's paint and the compositor are measured too; with no display it falls back to Qt offscreen, and the table's header says which. It asks the user not to touch the window while it runs (about a minute on the dev box).

## 3. Leaning

- **[leaning]** The first fixes, in the order the Findings suggest: a view-sized image instead of the whole canvas (rule 2, the Qt handoff), then Move's flatten (rule 3), then the press's clone and mask (rule 6). The Surface numbers decide.
- **[leaning]** Promise and the other canvas apps get the same log by opening it (`zyme_canvas::perf::open_log`); the rows already come from the shared glue.

## 4. Open questions

- **[open]** How to count the frames the backend really paints. Slint's Qt backend has no rendering notifier, so the benchmark's gap is per pointer move, sent as fast as Z takes them; on a real screen Qt may paint fewer of them (rule 5). `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console` counts painted frames meanwhile.
- **[open]** Whether release packages should build for a newer x86-64 level than the baseline, or with other codegen settings (Findings).

## 5. Ideas

- A brush's dabs on more than one thread, or in fixed-point; Smudge's spacing measured against its look.
- The benchmark gaining Warp, turn and distort, the mask Brush, and an 8192² document.

## 6. Research

### Findings (9 November 2026)

- Every canvas change hands Slint the **whole document** as a `SharedPixelBuffer<Rgb8Pixel>` (`Piece::redraw`). Slint's Qt backend converts it with `QPixmap::fromImage` (a fresh 64 MB allocation and a format conversion of all 16.7 M pixels at 4096²), then QPainter scales it bilinearly to the window on the CPU. The cost doesn't depend on the dirty rect. Erase: 1.1 ms of compositing, 20 ms mean / 44 ms p95 on screen (`core/drag-and-drop.md` §6.10).
- Move flattens the full canvas each frame for a canvas-sized layer (11–16 ms on the 24-thread dev box, `move_timing`), then pays the same Qt handoff: about 10 fps.
- Resize, turn, distort and warp previews are `warp::enlarge`d back to full layer resolution every frame (`canvas/previews.rs`).
- Dabs are single-threaded f32 loops with `hypot`/`powf` and bounds-checked pixel access. Smudge spaces dabs at 8% of the radius, so it places about 4× as many.
- The press clones the layer and allocates an f32 mask of the same size (about 128 MB at 4096²); Blur blurs the whole layer (about 100 ms).
- `ask_frame` is a zero-delay timer, so Rust can flatten more often than Qt paints. Hovering a brush ring repaints the whole window, scaled canvas included.
- Release packages build for baseline x86-64 with default codegen settings.
- All past numbers come from a 24-thread desktop; the Surface is expected to be 2–3× slower.

### What the tools measure

**The log's columns:** `time_ms` (since launch), `action` (what was under way: `blur`, `erase`, `smudge`, `move`, `resize`, `turn`, `warp`, `pan`, `brush size`, or `press …` / `release …`), `events` (pointer moves since the last row), then milliseconds: `stamp` (the pointer's moves, which stamp a brush or move a layer, and a press's or release's own work), `preview` (a warp's, resize's, turn's or Quick's preview), `flatten`, `paint` (the view painted from the flattened canvas), `hand` (the image set on the window), `work` (their sum) and `interval` (since the previous row). One row per drawn frame, per pan move (a pan draws no frame of Z's; the window moves the image), and per press and release. A redraw outside them (a key's, an undo's) lands in the next row. Slint's Qt backend converts the image only when it paints, so that cost shows in `interval`, not `hand`. The timings live in `zyme_canvas::perf`.

**The benchmark's gestures** (`crates/zyme-z/src/perf.rs`): a stroke of each brush that works pixels (Blur, Noise, Erase, Smudge) across the middle 70% of the canvas and back, about 10 screen px a move; Move dragging the layer by a fifth; Resize dragging its bottom right corner a quarter in; a pan of 400 px (Space held). Each gesture is a press, 120 moves and a release, through the same `CanvasState` callbacks the view calls, on a fresh document: one opaque layer of noise, 2048² and 4096², each plain and with an HSL adjustment on the layer (which a brush's press bakes in, [172]). The window is 1600 × 1000, the canvas fitted. A 1 ms timer sends one move a tick, as `frame_times_at_4096` does, so a move's gap is its whole cost: stamping, Z's frame on the next turn, the handoff and the backend's paint. Columns: the press and the release (ms, the handlers' own time), the gap's p50 / p95 / max, Z's own work per timing row (p50 / p95; a move that stamps nothing draws no frame, so a brush's gap p50 can sit below it), and whether p95 is within 16.7 ms.

### Dev box, offscreen

`zyme-z 0.41.0 --bench`, release, **Qt offscreen (no display)**: Z and Qt's paint are measured, the compositor and the screen are not. AMD Ryzen 9 3900X, 12 cores, 24 threads; 9 November 2026. Milliseconds.

| Gesture | Document | Press | p50 | p95 | Max | Z p50 | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|---|---|
| Blur | 2048² plain | 47.2 | 3.0 | 14.6 | 18.3 | 3.7 | 12.2 | 3.2 | yes |
| Noise | 2048² plain | 29.1 | 2.9 | 11.8 | 17.8 | 3.8 | 8.4 | 2.9 | yes |
| Erase | 2048² plain | 8.1 | 4.7 | 7.6 | 13.3 | 1.2 | 4.9 | 2.7 | yes |
| Smudge | 2048² plain | 6.3 | 5.0 | 19.6 | 22.1 | 11.2 | 18.7 | 2.5 | no |
| Move | 2048² plain | 3.1 | 7.7 | 17.0 | 24.3 | 7.0 | 9.9 | 1.9 | no |
| Resize | 2048² plain | 8.7 | 11.4 | 31.2 | 32.4 | 11.7 | 24.3 | 24.6 | no |
| Pan | 2048² plain | 0.3 | 1.1 | 6.4 | 6.6 | 0.0 | 0.0 | 0.3 | yes |
| Blur | 2048² HSL | 45.6 | 2.9 | 12.8 | 18.6 | 3.8 | 8.6 | 5.7 | yes |
| Noise | 2048² HSL | 39.8 | 2.9 | 12.4 | 14.4 | 3.7 | 9.1 | 5.7 | yes |
| Erase | 2048² HSL | 15.2 | 4.8 | 7.7 | 11.9 | 4.6 | 5.0 | 5.3 | yes |
| Smudge | 2048² HSL | 11.5 | 5.0 | 16.9 | 22.7 | 11.9 | 15.1 | 6.5 | no |
| Move | 2048² HSL | 1.9 | 5.8 | 20.9 | 21.7 | 6.0 | 12.5 | 2.2 | no |
| Resize | 2048² HSL | 14.1 | 21.8 | 31.1 | 35.3 | 12.9 | 23.8 | 34.1 | no |
| Pan | 2048² HSL | 0.5 | 1.1 | 6.2 | 7.9 | 0.0 | 0.0 | 0.6 | yes |
| Blur | 4096² plain | 142.6 | 1.3 | 28.1 | 32.8 | 12.7 | 13.0 | 10.9 | no |
| Noise | 4096² plain | 113.2 | 1.3 | 28.7 | 30.6 | 12.8 | 13.6 | 12.6 | no |
| Erase | 4096² plain | 33.2 | 2.2 | 40.4 | 42.6 | 22.6 | 25.6 | 10.0 | no |
| Smudge | 4096² plain | 24.7 | 33.8 | 40.2 | 40.9 | 37.9 | 44.0 | 9.2 | no |
| Move | 4096² plain | 11.0 | 23.6 | 62.4 | 63.7 | 24.4 | 44.8 | 7.2 | no |
| Resize | 4096² plain | 28.0 | 49.3 | 68.9 | 72.5 | 32.0 | 51.8 | 76.4 | no |
| Pan | 4096² plain | 0.2 | 1.1 | 6.8 | 7.4 | 0.0 | 0.0 | 0.3 | yes |
| Blur | 4096² HSL | 160.9 | 1.3 | 28.1 | 29.1 | 12.8 | 13.0 | 24.4 | no |
| Noise | 4096² HSL | 136.5 | 1.4 | 27.9 | 28.4 | 12.7 | 13.0 | 25.6 | no |
| Erase | 4096² HSL | 63.4 | 2.8 | 40.4 | 42.4 | 22.4 | 25.4 | 23.9 | no |
| Smudge | 4096² HSL | 60.0 | 33.6 | 39.8 | 52.2 | 37.4 | 43.4 | 22.9 | no |
| Move | 4096² HSL | 11.5 | 24.4 | 63.6 | 80.8 | 24.4 | 46.0 | 6.8 | no |
| Resize | 4096² HSL | 40.3 | 31.6 | 69.3 | 72.5 | 32.0 | 52.4 | 161.8 | no |
| Pan | 4096² HSL | 0.6 | 1.1 | 8.1 | 9.2 | 0.0 | 0.0 | 0.6 | yes |

Read: at 4096² no gesture but the pan holds 60 fps even on the dev box, offscreen. A brush's p95 (28–40 ms) is about twice Z's own work (13–26 ms): the rest is the Qt handoff of the whole canvas (rule 2). Move and Resize spend 24–52 ms in Z itself (rule 3, rule 4). Blur's and Noise's presses take 110–160 ms at 4096² (rule 6). The pan is cheap because it hands over no new image: Qt scales the one it has.

### Surface Laptop 3

*Not yet measured: the author runs `zyme-z --bench` on the Surface (on screen, under Wayfire) and its table goes here.*

### Where each gesture stands

The table later issues update: a gesture's line changes when an issue moves it.

| Gesture | 60 fps on the Surface | Dev box offscreen, 4096², p95 | What's in the way | Issue |
|---|---|---|---|---|
| Brush strokes (Blur, Noise, Erase) | not measured | 28–40 ms | the whole canvas handed to Qt each frame | — |
| Smudge | not measured | 40 ms | as above, and four times the dabs | — |
| Move | not measured | 62–64 ms | a full-canvas flatten each frame, and the handoff | — |
| Resize | not measured | 69 ms | the preview enlarged to full size, and the handoff | — |
| Pan | not measured | 7–8 ms | — | — |
| Turn, distort, warp | not measured | not in the benchmark | the preview enlarged to full size | — |

## 7. MVP

Built ([177], #302): the timing log (`zyme_canvas::perf`, opened by Z with `ZYME_PERF=1`), `zyme-z --bench`, and this file. Next: the Surface's table, then the fixes the rules call for, each with its gesture's line in §6 updated and a timing test.

## 8. Connects to

- `crates/zyme-canvas/src/perf.rs` (the timings), `crates/zyme-canvas/src/glue.rs` (the rows), `crates/zyme-z/src/perf.rs` (the log's file and the benchmark).
- `core/canvas.md` (the canvas's own measurements: `adjustment_timing`, `move_timing`), `core/drag-and-drop.md` §6.10 (Z's frame times through Qt, `frame_times_at_4096`), `apps/z.md`.
- `CONTEXT.md` §2.10 (the core runs on cheap hardware), §4.5 (every app on Slint's Qt backend, canvases drawn on the CPU).
