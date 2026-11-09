---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [canvas, z, promise, drag-and-drop, app-feel]
updated: 2026-11-09
---

# Performance

*How smooth every Zyme app has to be, and how it's measured (9 November 2026, [177], #302; the canvas on screen and frame pacing, [178], #303; drags as a view-sized overlay, [179], #304). Z's brushes and drags were choppy on the bare-metal Surface Laptop 3; this file holds the rules every interactive path follows, the tools that measure them, and the numbers. Later issues update the table in §6 rather than adding sections.*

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

- **[leaning]** The fixes, in the order the Findings suggest: a view-sized image instead of the whole canvas (rule 2, the Qt handoff; done, [178]), then Move's and Resize's flatten (rules 3 and 4; done, [179]: the drag at the view's pixels, flattened once on release), then the press's clone and mask (rule 6), and the dabs themselves (Smudge, a 4096² brush's stamping). The Surface numbers decide.
- **[leaning]** **A drag's overlay is composited in Rust into the view's image** ([179], `zyme_canvas::overlay`), not shown as a second Slint `Image` over the canvas: the layers above the moving one, adjustment layers among them, have to apply to it, which only a composite can do, and the view's image is already the one thing handed to Qt each frame. A blur adjustment above is previewed as a blur at the view's pixels (its radius times the zoom), a grain's cells likewise (weakened, under a pixel, as averaging it down would).
- **[leaning]** **Frames are paced from Qt's own clock** ([178], `zyme_canvas::pace`): a frame waits 16.7 ms after the last began and 6 ms after the last image was handed over, one on its way at a time, so Qt's update (5 ms after the request on X11 and offscreen, the compositor's frame callback on Wayland) paints before the next frame starts. *The Qt backend has no rendering notifier; a binding read at paint time would be one, but rests on Slint's internals.*
- **[leaning]** Promise and the other canvas apps get the same log by opening it (`zyme_canvas::perf::open_log`); the rows already come from the shared glue.

## 4. Open questions

- **[open]** How to count the frames the backend really paints. Slint's Qt backend has no rendering notifier, so the benchmark's gap is per pointer move, sent as fast as Z takes them; since [178] a frame falls on about one move in sixteen, and whether Qt painted each is inferred from the pace, not seen. On Wayland a late frame callback could still let a frame outrun the paint. `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console` counts painted frames meanwhile.
- **[open]** Whether release packages should build for a newer x86-64 level than the baseline, or with other codegen settings (Findings).

## 5. Ideas

- A brush's dabs on more than one thread, or in fixed-point; Smudge's spacing measured against its look.
- The benchmark gaining Warp, turn and distort, the mask Brush, and an 8192² document.

## 6. Research

### Findings (9 November 2026)

- *Fixed in [178]:* every canvas change handed Slint the **whole document** as a `SharedPixelBuffer<Rgb8Pixel>` (`Piece::redraw`). Slint's Qt backend converted it with `QPixmap::fromImage` (a fresh 64 MB allocation and a format conversion of all 16.7 M pixels at 4096², about 10 ms on the dev box), then QPainter scaled it bilinearly to the window on the CPU, whatever the dirty rect. Now Z hands over only the part of the canvas in view at the view's physical pixels (`zyme_canvas::view`), drawn 1:1.
- **Qt converts every image format** (measured, Qt 6.12 raster, offscreen, `QPixmap::fromImage` of an opaque image): RGB888, RGBA8888 and RGBA8888_Premultiplied all become RGB32, the platform's own. At 1440 × 900: RGB888 0.20 ms, premultiplied 0.43 ms, RGBA8888 0.79 ms; at 4096²: 10.6, 15.2 and 20.0 ms. So the view stays RGB888: premultiplied RGBA would cost more, not less.
- *Fixed in [179]:* Move flattened the full canvas each frame for a canvas-sized layer (11–16 ms on the 24-thread dev box, `move_timing`), and resize, turn, distort and warp previews were `warp::enlarge`d back to full layer resolution every frame (`canvas/previews.rs`) to be flattened with the rest. Now a drag is drawn at the view's pixels over pictures of what's below and above it, made at the press (`zyme_canvas::overlay`), and flattened once on release; a 4096² Move's frame costs Z about 3 ms, a resize's about 6.
- A drag's press now samples what's below and above at the view's size (a Move's at 4096²: about 18 ms, from 11), and its release flattens what the drag covered at full resolution (a canvas-sized Move: about 28 ms; a 4096² resize: 85 ms plain, 150 ms with HSL, the full resample as before). A Move's longest gap at 4096² is 18–23 ms, one move in 120.
- Dabs are single-threaded f32 loops with `hypot`/`powf` and bounds-checked pixel access. Smudge spaces dabs at 8% of the radius, so it places about 4× as many.
- The press clones the layer and allocates an f32 mask of the same size (about 128 MB at 4096²); Blur blurs the whole layer (about 100 ms).
- *Fixed in [178]:* `ask_frame` was a zero-delay timer, so Rust could flatten more often than Qt paints; it's paced now (§3). Hovering a brush ring still repaints the whole window, but the canvas in it is a view-sized pixmap Slint keeps until the image changes, drawn unscaled.
- The 4096² brushes now spend their frame in the dabs: Blur and Noise stamp for about 11 ms of a 14 ms frame, Smudge for 31 of 33 ([178]'s log).
- Release packages build for baseline x86-64 with default codegen settings.
- All past numbers come from a 24-thread desktop; the Surface is expected to be 2–3× slower.

### What the tools measure

**The log's columns:** `time_ms` (since launch), `action` (what was under way: `blur`, `erase`, `smudge`, `move`, `resize`, `turn`, `warp`, `pan`, `brush size`, or `press …` / `release …`), `events` (pointer moves since the last row), then milliseconds: `stamp` (the pointer's moves, which stamp a brush or move a layer, and a press's or release's own work), `preview` (a warp's, resize's, turn's or Quick's preview), `flatten`, `paint` (the view sampled from the flattened canvas and its halvings, brought up to date first), `hand` (the image set on the window), `work` (their sum) and `interval` (since the previous row). One row per drawn frame (a pan's too, since [178]: it samples the view again) and per press and release. During a drag shown as an overlay ([179]), `preview` is the moving layers drawn at the view's pixels (and, at the press, the pictures of what's below and above), `flatten` their composite at the view's size and `paint` laying it on white; the release's row has the one full-resolution flatten. A redraw outside them (a key's, an undo's) lands in the next row. Slint's Qt backend converts the image only when it paints, so that cost shows in `interval`, not `hand`. The timings live in `zyme_canvas::perf`.

**The benchmark's gestures** (`crates/zyme-z/src/perf.rs`): a stroke of each brush that works pixels (Blur, Noise, Erase, Smudge) across the middle 70% of the canvas and back, about 10 screen px a move; Move dragging the layer by a fifth; Resize dragging its bottom right corner a quarter in; a pan of 400 px (Space held). Each gesture is a press, 120 moves and a release, through the same `CanvasState` callbacks the view calls, on a fresh document: one opaque layer of noise, 2048² and 4096², each plain and with an HSL adjustment on the layer (which a brush's press bakes in, [172]). The window is 1600 × 1000, the canvas fitted. A 1 ms timer sends one move a tick, as `frame_times_at_4096` does, so a move's gap is its whole cost: stamping and, for the move a paced frame falls on, Z's frame, the handoff and the backend's paint. Columns: the press and the release (ms, the handlers' own time), the gap's p50 / p95 / max, Z's own work per timing row (p50 / p95; a move that stamps nothing draws no frame, so a brush's gap p50 can sit below it), and whether p95 is within 16.7 ms.

### Dev box, offscreen

Both tables: `zyme-z --bench`, release, **Qt offscreen (no display)**: Z and Qt's paint are measured, the compositor and the screen are not, so how long the real screen takes to show a frame isn't in them. AMD Ryzen 9 3900X, 12 cores, 24 threads; 9 November 2026. Milliseconds.

**After [179]** (`zyme-z 0.43.0`: drags at the view's pixels, flattened once on release). A second run's Move and Resize at 4096²: p95 4.0–4.2 and 7.1–7.4 ms, Z p95 3.1 and 6.7–9.2.

| Gesture | Document | Press | p50 | p95 | Max | Z p50 | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|---|---|
| Blur | 2048² plain | 42.7 | 2.3 | 5.9 | 8.3 | 9.9 | 12.7 | 5.5 | yes |
| Noise | 2048² plain | 31.7 | 2.2 | 5.9 | 6.8 | 9.9 | 10.0 | 3.7 | yes |
| Erase | 2048² plain | 8.5 | 1.3 | 4.2 | 5.4 | 4.8 | 7.6 | 4.2 | yes |
| Smudge | 2048² plain | 8.5 | 5.0 | 7.7 | 9.1 | 18.8 | 20.1 | 3.1 | yes |
| Move | 2048² plain | 10.6 | 1.1 | 4.4 | 13.3 | 2.8 | 3.7 | 7.4 | yes |
| Resize | 2048² plain | 13.1 | 1.1 | 7.5 | 14.5 | 6.5 | 7.6 | 22.4 | yes |
| Pan | 2048² plain | 0.2 | 1.1 | 5.5 | 6.8 | 2.3 | 3.3 | 2.9 | yes |
| Blur | 2048² HSL | 45.7 | 2.3 | 5.8 | 8.5 | 9.8 | 10.1 | 7.8 | yes |
| Noise | 2048² HSL | 36.4 | 2.3 | 5.7 | 7.0 | 9.8 | 10.1 | 6.4 | yes |
| Erase | 2048² HSL | 18.9 | 1.4 | 5.0 | 7.8 | 6.3 | 7.8 | 9.1 | yes |
| Smudge | 2048² HSL | 21.3 | 5.0 | 8.7 | 15.9 | 18.7 | 20.3 | 7.7 | yes |
| Move | 2048² HSL | 8.7 | 1.1 | 4.2 | 12.7 | 2.8 | 3.3 | 8.4 | yes |
| Resize | 2048² HSL | 11.2 | 1.1 | 7.2 | 13.6 | 6.6 | 7.6 | 36.6 | yes |
| Pan | 2048² HSL | 0.5 | 1.1 | 5.4 | 6.8 | 2.6 | 3.2 | 2.5 | yes |
| Blur | 4096² plain | 135.4 | 3.0 | 14.8 | 16.6 | 13.5 | 14.2 | 11.9 | yes |
| Noise | 4096² plain | 105.9 | 2.5 | 14.8 | 16.0 | 13.5 | 14.1 | 12.9 | yes |
| Erase | 4096² plain | 26.7 | 1.1 | 3.9 | 5.8 | 13.9 | 14.1 | 10.5 | yes |
| Smudge | 4096² plain | 21.5 | 20.9 | 27.0 | 28.1 | 38.1 | 44.4 | 10.0 | no |
| Move | 4096² plain | 17.4 | 1.1 | 3.9 | 18.4 | 2.8 | 3.0 | 27.7 | yes |
| Resize | 4096² plain | 31.3 | 1.1 | 7.6 | 14.3 | 6.4 | 7.0 | 85.5 | yes |
| Pan | 4096² plain | 0.2 | 1.1 | 5.2 | 6.5 | 2.7 | 3.5 | 2.3 | yes |
| Blur | 4096² HSL | 166.4 | 3.0 | 14.4 | 23.6 | 13.6 | 14.2 | 23.8 | yes |
| Noise | 4096² HSL | 154.8 | 3.1 | 14.4 | 15.4 | 13.6 | 14.0 | 23.7 | yes |
| Erase | 4096² HSL | 71.5 | 1.1 | 4.9 | 8.3 | 14.8 | 15.2 | 24.3 | yes |
| Smudge | 4096² HSL | 71.7 | 21.0 | 27.2 | 42.1 | 38.3 | 44.5 | 22.6 | no |
| Move | 4096² HSL | 19.0 | 1.1 | 5.4 | 23.2 | 3.3 | 3.7 | 29.5 | yes |
| Resize | 4096² HSL | 44.8 | 1.1 | 7.4 | 19.0 | 6.2 | 8.6 | 147.6 | yes |
| Pan | 4096² HSL | 0.5 | 1.1 | 5.2 | 6.9 | 2.5 | 3.4 | 2.6 | yes |

Read: Move and Resize hold 60 fps at 4096² with room to spare: a frame costs Z about 3 ms for a Move and 6–9 for a resize (its preview resampled from the press's averaged-down pixels, then drawn into the view), against 22–34 before. The cost moved to the ends, where rule 4 puts it: a Move's press samples what's below and above (about 18 ms at 4096², from 11), its release flattens what the drag covered once (about 28 ms for a canvas-sized layer); a resize's release is the full resample, as before (85 ms plain, 150 ms with HSL at 4096²). A Move's longest gap (18–23 ms) is one move in 120, inside p95. Nothing else changed: the brushes, Smudge and the pan read as after [178], to within the run-to-run spread.

**Before [179]** (`zyme-z 0.42.0`, after [178]: the view at its own pixels, paced frames). A run to run spread of about 2 ms at p95 (a second run: Blur 4096² plain 16.5, HSL 15.8).


| Gesture | Document | Press | p50 | p95 | Max | Z p50 | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|---|---|
| Blur | 2048² plain | 40.7 | 2.2 | 6.0 | 7.7 | 9.8 | 10.0 | 4.4 | yes |
| Noise | 2048² plain | 31.3 | 2.2 | 5.8 | 6.8 | 9.8 | 12.7 | 3.0 | yes |
| Erase | 2048² plain | 8.6 | 1.3 | 4.3 | 5.2 | 5.8 | 7.1 | 3.5 | yes |
| Smudge | 2048² plain | 8.2 | 5.1 | 7.7 | 9.3 | 19.1 | 20.7 | 4.0 | yes |
| Move | 2048² plain | 4.0 | 1.1 | 7.4 | 16.8 | 6.5 | 7.6 | 2.0 | yes |
| Resize | 2048² plain | 8.5 | 1.1 | 16.2 | 18.6 | 11.3 | 13.6 | 20.2 | yes |
| Pan | 2048² plain | 0.2 | 1.1 | 5.3 | 6.8 | 2.6 | 2.8 | 2.3 | yes |
| Blur | 2048² HSL | 44.9 | 2.3 | 5.8 | 7.9 | 9.9 | 10.0 | 7.7 | yes |
| Noise | 2048² HSL | 42.1 | 2.3 | 5.8 | 7.9 | 9.9 | 10.1 | 6.7 | yes |
| Erase | 2048² HSL | 22.9 | 1.5 | 4.2 | 8.0 | 6.6 | 7.8 | 9.2 | yes |
| Smudge | 2048² HSL | 21.4 | 5.1 | 9.1 | 16.0 | 19.8 | 20.9 | 8.3 | yes |
| Move | 2048² HSL | 3.9 | 1.1 | 7.0 | 20.6 | 6.5 | 8.7 | 7.4 | yes |
| Resize | 2048² HSL | 12.2 | 1.1 | 14.6 | 17.9 | 11.4 | 13.5 | 35.2 | yes |
| Pan | 2048² HSL | 0.6 | 1.1 | 5.4 | 6.7 | 2.5 | 3.4 | 2.6 | yes |
| Blur | 4096² plain | 139.9 | 2.5 | 14.7 | 16.1 | 13.6 | 14.0 | 12.5 | yes |
| Noise | 4096² plain | 108.0 | 3.1 | 14.7 | 15.5 | 13.6 | 14.2 | 10.2 | yes |
| Erase | 4096² plain | 26.0 | 1.1 | 4.9 | 5.8 | 14.0 | 14.7 | 10.3 | yes |
| Smudge | 4096² plain | 21.2 | 21.3 | 27.4 | 27.8 | 38.2 | 44.4 | 9.0 | no |
| Move | 4096² plain | 10.7 | 1.1 | 27.9 | 39.3 | 22.2 | 24.7 | 25.8 | no |
| Resize | 4096² plain | 28.5 | 1.1 | 34.0 | 39.2 | 29.0 | 34.1 | 79.0 | no |
| Pan | 4096² plain | 0.2 | 1.1 | 5.2 | 6.6 | 3.0 | 3.3 | 2.2 | yes |
| Blur | 4096² HSL | 176.7 | 3.0 | 14.6 | 16.2 | 13.6 | 14.1 | 22.8 | yes |
| Noise | 4096² HSL | 149.6 | 2.6 | 15.5 | 15.8 | 14.0 | 14.7 | 25.2 | yes |
| Erase | 4096² HSL | 63.6 | 1.1 | 5.0 | 7.7 | 13.9 | 14.1 | 25.9 | yes |
| Smudge | 4096² HSL | 73.0 | 21.1 | 27.3 | 42.3 | 37.8 | 44.5 | 24.3 | no |
| Move | 4096² HSL | 12.8 | 1.1 | 30.5 | 51.7 | 23.0 | 30.0 | 7.7 | no |
| Resize | 4096² HSL | 42.2 | 1.1 | 32.9 | 41.8 | 28.1 | 34.0 | 151.7 | no |
| Pan | 4096² HSL | 0.5 | 1.1 | 5.5 | 7.0 | 2.6 | 3.4 | 2.6 | yes |

Read: the handoff is gone from every gesture. Blur, Noise, Erase and the pan hold 60 fps at 4096²; what's left of a brush's frame is its dabs (a 4096² Blur or Noise move stamps for about 14 ms by itself, so it sits near the line). Smudge's own stamping (about 21 ms a move at 4096²) keeps it out. Move and Resize halved but still flatten the moving layer whole each frame (rule 3, next). With paced frames, Z's work per frame grows (more moves land in each) while the gap per move falls: a frame now comes about every sixteenth move. The pan costs Z 2.5–3.5 ms a frame: the view is sampled again from the halvings (before, Qt moved the image it had, scaling all of it each paint).


[177]'s first run (`zyme-z 0.41.0`, the whole canvas handed to Qt each frame) is in this file's history (#308): at 4096² no gesture but the pan held 60 fps, a Move's p95 was 62–64 ms and a resize's 69.

### Surface Laptop 3

*Not yet measured: the author runs `zyme-z --bench` on the Surface (on screen, under Wayfire) and its table goes here.*

### Where each gesture stands

The table later issues update: a gesture's line changes when an issue moves it.

| Gesture | 60 fps on the Surface | Dev box offscreen, 4096², p95 | What's in the way | Issue |
|---|---|---|---|---|
| Brush strokes (Blur, Noise, Erase) | not measured | 5–16 ms (was 28–40) | a 4096² Blur's or Noise's own dabs, near the line | [178] #303 |
| Smudge | not measured | 27 ms (was 40) | its own dabs, four times as many | [178] #303 |
| Move | not measured | 4–5 ms (was 28–31) | — (the press, 17–19 ms, and the release, 28 ms, carry the full-resolution work) | [179] #304 |
| Resize | not measured | 7–8 ms (was 33–34) | — (its release resamples at full size: 85–150 ms) | [179] #304 |
| Pan | not measured | 5–6 ms (was 7–8) | — | [178] #303 |
| Turn, distort, warp | not measured | not in the benchmark | — (drawn at the view's pixels as a resize is, [179]) | [179] #304 |

## 7. MVP

Built ([177], #302): the timing log (`zyme_canvas::perf`, opened by Z with `ZYME_PERF=1`), `zyme-z --bench`, and this file. [178] (#303): rule 2 (the view at its own pixels, `zyme_canvas::view`) and rule 5 (paced frames, `zyme_canvas::pace`) for every canvas app. [179] (#304): rule 4 for the drags (Move, resize, turn, distort, warp at the view's pixels, `zyme_canvas::overlay`, flattened once on release). Next: the Surface's table, then the fixes the rules call for, each with its gesture's line in §6 updated and a timing test.

## 8. Connects to

- `crates/zyme-canvas/src/perf.rs` (the timings), `crates/zyme-canvas/src/glue.rs` (the rows), `crates/zyme-canvas/src/view.rs` (the canvas on screen), `crates/zyme-canvas/src/overlay.rs` (drags at the view's pixels), `crates/zyme-canvas/src/pace.rs` (frame pacing), `crates/zyme-z/src/perf.rs` (the log's file and the benchmark).
- `core/canvas.md` (the canvas's own measurements: `adjustment_timing`, `move_timing`), `core/drag-and-drop.md` §6.10 (Z's frame times through Qt, `frame_times_at_4096`), `apps/z.md`.
- `CONTEXT.md` §2.10 (the core runs on cheap hardware), §4.5 (every app on Slint's Qt backend, canvases drawn on the CPU).
