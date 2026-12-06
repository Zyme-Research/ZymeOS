---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [canvas, z, promise, drag-and-drop, app-feel]
updated: 2026-11-30
---

# Performance

*How smooth every Zyme app has to be, and how it's measured (9 November 2026, [177], #302; the canvas on screen and frame pacing, [178], #303; drags as a view-sized overlay, [179], #304; brushes by tile and on threads, [180], #305; the release profile measured and left at Cargo's default, [181], #306; the compositor's blur behind a switch, its measurements owed, [305], #522). Z's brushes and drags were choppy on the bare-metal Surface Laptop 3; this file holds the rules every interactive path follows, the tools that measure them, and the numbers. Later issues update the table in §6 rather than adding sections.*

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
- **[decided]** **Release builds keep Cargo's default profile and baseline x86-64** ([181], #306): no `lto = "fat"`, no `codegen-units = 1`, no `target-cpu`. *Measured with the benchmark (§6, "The release profile"): none moved a brush or drag beyond the run-to-run spread, and fat LTO made a release rebuild of Z ten times slower. The hot loops are already threaded and tiled ([180]); codegen flags don't reach what's left, memory and Qt's paint. x86-64-v3 (AVX2) is never adopted before the old test machines retire; its numbers are kept below.*
- **[decided]** **The benchmark.** `zyme-z --bench` replays fixed gestures on generated documents, prints p50 / p95 / max per gesture, and writes the same table to `~/.cache/zyme/perf/z-bench-<stamp>.txt`, to send. It opens a real Z window and plays the gestures on screen, so the backend's paint and the compositor are measured too; with no display it falls back to Qt offscreen, and the table's header says which. It asks the user not to touch the window while it runs (about a minute on the dev box).

## 3. Leaning

- **[leaning]** The fixes, in the order the Findings suggest: a view-sized image instead of the whole canvas (rule 2, the Qt handoff; done, [178]), then Move's and Resize's flatten (rules 3 and 4; done, [179]: the drag at the view's pixels, flattened once on release), then the press's clone and mask and the dabs themselves (rule 6 and rule 3; done, [180]). The Surface numbers decide what's next.
- **[leaning]** **A brush works only what it reaches, a tile at a time** ([180], `zyme_canvas::tiles`): the layer as the press found it, the reveal's mask and its effect (a blur, a grain) are made per 64 × 64 tile the first time a dab reaches it, never for the whole layer; undo's pixels come from the same tiles at the release. A dab's rows of tiles go to threads in bands, as the flatten's rows do (at most 8, at least 64 K pixels a band, spawned per dab); the falloff is a table. *Threads alone would have left the Surface's 4 cores doing the dev box's 24 cores' work at a third of the speed; the tiles, the table and the slices cut the work itself: Smudge's dabs cost about half as much on one thread, and the press no longer scales with the document.*
- **[leaning]** **A drag's overlay is composited in Rust into the view's image** ([179], `zyme_canvas::overlay`), not shown as a second Slint `Image` over the canvas: the layers above the moving one, adjustment layers among them, have to apply to it, which only a composite can do, and the view's image is already the one thing handed to Qt each frame. A blur adjustment above is previewed as a blur at the view's pixels (its radius times the zoom), a grain's cells likewise (weakened, under a pixel, as averaging it down would).
- **[leaning]** **Frames are paced from Qt's own clock** ([178], `zyme_canvas::pace`): a frame waits 16.7 ms after the last began and 6 ms after the last image was handed over, one on its way at a time, so Qt's update (5 ms after the request on X11 and offscreen, the compositor's frame callback on Wayland) paints before the next frame starts. *The Qt backend has no rendering notifier; a binding read at paint time would be one, but rests on Slint's internals.*
- **[leaning]** **An app's own drag is shown as the canvas's are** ([452], Deck): `Piece::hold_view` holds what's below the current layer flat and shows the layer at the view's pixels through [179]'s overlay until `let_go_view`, which flattens once; `stand_view` puts the app's reduced drawing in the layer meanwhile (Gwarp's third), and with none the layer's filter, adjust and opacity are put on at the view's size each frame (Hue's and Bruise's sliders). Opt-in: an app that never calls it, Z and Promise among them, draws as before, and a gesture's press lets it go. *Rule 4 for drags the canvas doesn't own, without a second way of drawing them.*
- **[leaning]** Promise and the other canvas apps get the same log by opening it (`zyme_canvas::perf::open_log`); the rows already come from the shared glue.

## 4. Open questions

- **[open]** How to count the frames the backend really paints. Slint's Qt backend has no rendering notifier, so the benchmark's gap is per pointer move, sent as fast as Z takes them; since [178] a frame falls on about one move in sixteen, and whether Qt painted each is inferred from the pace, not seen. On Wayland a late frame callback could still let a frame outrun the paint. `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console` counts painted frames meanwhile.

## 5. Ideas

- A brush's dabs in fixed-point; Smudge's spacing (8% of the radius, about 4× Reveal's dabs) measured against its look; a stroke's release comparing only the tiles it kept instead of copying the rectangle they span.
- The benchmark gaining Warp, turn and distort, the mask Brush, and an 8192² document.

## 6. Research

### Findings (9 November 2026)

- *Fixed in [178]:* every canvas change handed Slint the **whole document** as a `SharedPixelBuffer<Rgb8Pixel>` (`Piece::redraw`). Slint's Qt backend converted it with `QPixmap::fromImage` (a fresh 64 MB allocation and a format conversion of all 16.7 M pixels at 4096², about 10 ms on the dev box), then QPainter scaled it bilinearly to the window on the CPU, whatever the dirty rect. Now Z hands over only the part of the canvas in view at the view's physical pixels (`zyme_canvas::view`), drawn 1:1.
- **Qt converts every image format** (measured, Qt 6.12 raster, offscreen, `QPixmap::fromImage` of an opaque image): RGB888, RGBA8888 and RGBA8888_Premultiplied all become RGB32, the platform's own. At 1440 × 900: RGB888 0.20 ms, premultiplied 0.43 ms, RGBA8888 0.79 ms; at 4096²: 10.6, 15.2 and 20.0 ms. So the view stays RGB888: premultiplied RGBA would cost more, not less.
- *Fixed in [179]:* Move flattened the full canvas each frame for a canvas-sized layer (11–16 ms on the 24-thread dev box, `move_timing`), and resize, turn, distort and warp previews were `warp::enlarge`d back to full layer resolution every frame (`canvas/previews.rs`) to be flattened with the rest. Now a drag is drawn at the view's pixels over pictures of what's below and above it, made at the press (`zyme_canvas::overlay`), and flattened once on release; a 4096² Move's frame costs Z about 3 ms, a resize's about 6.
- A drag's press now samples what's below and above at the view's size (a Move's at 4096²: about 18 ms, from 11), and its release flattens what the drag covered at full resolution (a canvas-sized Move: about 28 ms; a 4096² resize: 85 ms plain, 150 ms with HSL, the full resample as before). A Move's longest gap at 4096² is 18–23 ms, one move in 120.
- *Fixed in [180]:* dabs were single-threaded f32 loops with `hypot`/`powf` and bounds-checked pixel access; Smudge spaces dabs at 8% of the radius, so it places about 4× as many. Now each dab's rows of tiles (Smudge: its square's rows) go to threads, the falloff is looked up and pixels are reached through slices; the output is within one step a channel of before (`the_tiled_stroke_is_the_stroke_it_was`, `the_banded_smudge_is_the_smudge_it_was`). On one core a 4096² Smudge move's dabs cost 11 ms (was about 21), on four cores 4.3 ms; rounding to a byte is an add and a convert, not `round` (a call on baseline x86-64).
- *Fixed in [180]:* the press cloned the layer and allocated an f32 mask of the same size (about 128 MB at 4096²) and blurred (about 100 ms) or grained the whole layer; undo copied the layer again (12 ms), an HSL bake copied its adjusted pixels and redrew the whole canvas (about 25 ms), and `hold_below` flattened everything under the layer (40 ms with four 4096² layers). Now the stroke keeps and makes per tile as it reaches it, undo's pixels come from those tiles at the release, the bake takes the pixels kept for the flatten and draws nothing, and `below` is flattened by tile as frames need it. A plain stroke's release costs a little more (8–18 ms at 4096², from 9–12): it copies the rectangle the stroke reached for undo to compare.
- A Blur stroke's first dab still blurs its tiles (3–5 ms at 4096² for a 476 px brush, a 692² window, its rows and only the kept columns), so it has the dearest press of the brushes; the blur scales to about 4 threads and no further (memory, not arithmetic).
- *Fixed in [178]:* `ask_frame` was a zero-delay timer, so Rust could flatten more often than Qt paints; it's paced now (§3). Hovering a brush ring still repaints the whole window, but the canvas in it is a view-sized pixmap Slint keeps until the image changes, drawn unscaled.
- After [178] the 4096² brushes spent their frame in the dabs: Blur and Noise stamped for about 11 ms of a 14 ms frame, Smudge for 31 of 33 ([178]'s log). After [180] a move's dabs cost 0.7 (Erase) to 4.6 ms (Smudge) on the dev box (`brush_timing`).
- Release packages build for baseline x86-64 with Cargo's default release profile (thin-local LTO, 16 codegen units); fat LTO, one codegen unit and x86-64-v2/v3 were measured and rejected in [181] ("The release profile", below).
- All past numbers come from a 24-thread desktop; the Surface is expected to be 2–3× slower.

### What the tools measure

**The log's columns:** `time_ms` (since launch), `action` (what was under way: `blur`, `erase`, `smudge`, `move`, `resize`, `turn`, `warp`, `pan`, `brush size`, or `press …` / `release …`), `events` (pointer moves since the last row), then milliseconds: `stamp` (the pointer's moves, which stamp a brush or move a layer, and a press's or release's own work), `preview` (a warp's, resize's, turn's or Quick's preview), `flatten`, `paint` (the view sampled from the flattened canvas and its halvings, brought up to date first), `hand` (the image set on the window), `work` (their sum) and `interval` (since the previous row). One row per drawn frame (a pan's too, since [178]: it samples the view again) and per press and release. During a drag shown as an overlay ([179]), `preview` is the moving layers drawn at the view's pixels (and, at the press, the pictures of what's below and above), `flatten` their composite at the view's size and `paint` laying it on the view's ground; the release's row has the one full-resolution flatten. A redraw outside them (a key's, an undo's) lands in the next row. Slint's Qt backend converts the image only when it paints, so that cost shows in `interval`, not `hand`. The timings live in `zyme_canvas::perf`.

**The benchmark's gestures** (`crates/zyme-z/src/perf.rs`): a stroke of each brush that works pixels (Blur, Noise, Erase, Smudge) across the middle 70% of the canvas and back, about 10 screen px a move, and Blur and Erase again with a mask tip ([185]: a 512² mask of noise, the designer's size, at the same brush sizes; "Blur tip", "Erase tip"), every one at its default spacing, 10% of the size since [286] (`ZYME_BENCH_SPACING=1` runs them all at another, in %: how the 1% end is measured); "Erase big" ([286]), Erase at 300 px on screen (the Size slider's top until [400]) and full softness; the "top" rows ([400]), Blur, Noise, Erase and Smudge at the largest size (`MAX_SIZE`, 500 px on screen), and Blur and Erase again with the mask tip there ("Blur tip top", "Erase tip top"; `ZYME_BENCH_SIZE` runs them at another size, in screen px, up to 1000: how the cap was measured); Move dragging the layer by a fifth; Resize dragging its bottom right corner a quarter in; a pan of 400 px (Space held). Each gesture is a press, 120 moves and a release, through the same `CanvasState` callbacks the view calls, on a fresh document: one opaque layer of noise, 2048² and 4096², each plain and with an HSL adjustment on the layer (which a brush's press bakes in, [172]). The window is 1600 × 1000, the canvas fitted. A 1 ms timer sends one move a tick, as `frame_times_at_4096` does, so a move's gap is its whole cost: stamping and, for the move a paced frame falls on, Z's frame, the handoff and the backend's paint. Columns: the press and the release (ms, the handlers' own time), the gap's p50 / p95 / max, Z's own work per timing row (p50 / p95; a move that stamps nothing draws no frame, so a brush's gap p50 can sit below it), and whether p95 is within 16.7 ms.

### Dev box, offscreen

Both tables: `zyme-z --bench`, release, **Qt offscreen (no display)**: Z and Qt's paint are measured, the compositor and the screen are not, so how long the real screen takes to show a frame isn't in them. AMD Ryzen 9 3900X, 12 cores, 24 threads; 9 November 2026. Milliseconds.

**Smooth strokes** ([286], `zyme-z 0.52.0`, 18 November 2026; the same dev box, which was also running other builds, a load of 3–5 of its 24 threads). Each cell is the median of three runs, **before / after / after at 1% spacing**: `zyme-z 0.51.0` (Round's dabs 17.5% of the size apart, a mask tip's 25%, straight between the pointer's samples), then this build at its default (every tip 10%, along the curve), then this build with `ZYME_BENCH_SPACING=1`, every revealing brush at the least the slider goes to. The runs were interleaved, before then after, three times, then the three at 1%. Smudge keeps its own spacing, so its rows are the spread between builds. 4096²; milliseconds.

| Gesture | Document | Press | p95 | Max | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|
| Blur | 4096² plain | 13.3 / 16.2 / 13.9 | 7.6 / 6.9 / 10.8 | 10.4 / 10.3 / 14.8 | 14.4 / 16.5 / 18.2 | 16.4 / 17.3 / 21.5 | yes / yes / yes |
| Noise | 4096² plain | 8.1 / 8.8 / 8.2 | 6.6 / 6.3 / 9.8 | 8.4 / 8.4 / 11.0 | 9.8 / 13.5 / 17.9 | 12.6 / 18.0 / 21.2 | yes / yes / yes |
| Erase | 4096² plain | 5.8 / 5.7 / 5.9 | 4.7 / 5.2 / 6.3 | 8.6 / 8.3 / 7.9 | 12.5 / 11.7 / 14.5 | 7.6 / 13.3 / 13.9 | yes / yes / yes |
| Smudge | 4096² plain | 7.7 / 8.2 / 8.8 | 10.6 / 10.5 / 10.6 | 11.2 / 11.6 / 11.2 | 19.8 / 19.6 / 19.8 | 9.0 / 8.6 / 11.3 | yes / yes / yes |
| Blur tip | 4096² plain | 15.6 / 14.5 / 15.9 | 8.1 / 7.7 / 9.7 | 12.6 / 9.8 / 14.7 | 13.1 / 19.3 / 19.6 | 17.7 / 20.4 / 20.3 | yes / yes / yes |
| Erase tip | 4096² plain | 5.0 / 8.0 / 8.4 | 4.8 / 5.5 / 5.7 | 7.3 / 7.5 / 10.2 | 11.6 / 13.1 / 13.5 | 8.4 / 14.0 / 12.9 | yes / yes / yes |
| Erase big | 4096² plain | — / 15.0 / 14.0 | — / 9.9 / 15.8 | — / 11.4 / 16.4 | — / 11.0 / 25.2 | — / 31.9 / 37.7 | — / yes / yes |
| Blur | 4096² HSL | 10.7 / 12.3 / 11.8 | 7.5 / 7.0 / 10.0 | 10.8 / 11.1 / 14.6 | 12.2 / 15.4 / 18.6 | 28.4 / 29.6 / 31.3 | yes / yes / yes |
| Noise | 4096² HSL | 7.7 / 7.2 / 7.9 | 6.1 / 5.8 / 9.1 | 9.2 / 11.3 / 10.9 | 9.5 / 12.7 / 19.1 | 28.4 / 29.7 / 32.1 | yes / yes / yes |
| Erase | 4096² HSL | 5.5 / 5.9 / 5.9 | 4.5 / 5.1 / 6.2 | 9.0 / 8.0 / 9.7 | 11.7 / 11.9 / 14.0 | 23.5 / 29.6 / 28.1 | yes / yes / yes |
| Smudge | 4096² HSL | 9.2 / 8.7 / 8.8 | 10.8 / 10.6 / 10.6 | 13.5 / 11.6 / 11.7 | 20.0 / 18.8 / 19.2 | 25.0 / 28.2 / 28.2 | yes / yes / yes |
| Blur tip | 4096² HSL | 14.2 / 16.2 / 15.0 | 7.2 / 7.7 / 9.3 | 13.2 / 10.3 / 15.9 | 10.8 / 16.1 / 19.3 | 28.2 / 31.3 / 32.9 | yes / yes / yes |
| Erase tip | 4096² HSL | 8.0 / 8.2 / 8.4 | 5.3 / 5.5 / 6.0 | 9.4 / 8.1 / 10.6 | 11.0 / 13.3 / 14.1 | 23.4 / 27.4 / 27.7 | yes / yes / yes |
| Erase big | 4096² HSL | — / 13.5 / 14.1 | — / 9.8 / 15.5 | — / 10.1 / 17.5 | — / 11.0 / 24.7 | — / 28.4 / 35.1 | — / yes / yes |

Read: at the default 10% every brush holds 60 fps at 4096² as before, p95 4–10 ms against 4–8: Round lays 1.75 times the dabs it did and a mask tip 2.5 times, and Z's own work a frame is up to 6 ms dearer for it (Blur tip the most, 13 → 19 ms a frame row; a row covers several moves, so it sits above the gap). **Erase big**, the largest and softest brush (300 px on screen, 1500 px across on the fitted 4096² canvas, a dab every 150), holds with p95 10 ms. At 2048² the three columns' p95 are 4.1–6.4, 3.7–7.0 and 3.8–7.3 ms. A stroke's release is 1–6 ms dearer on a plain document (Erase 7.6 → 13.3): it now lays the stroke's last stretch, the curve running a sample behind, and the frame that shows it. The presses are within the spread.

**The 1% end holds here, so the minimum stays 1%**, with little room for the largest brush: Erase big's p95 is 15.3–15.9 ms over three runs on each 4096² document (its frames' work 25 ms, a dab of 1.8 million pixels every 15), and every other brush's 5–11 ms. That is with a move's dabs laid together, their bands sized by all of them and a scaled dab read without a divide (`core/canvas.md`): an earlier build of this work, which laid them together but banded by one dab's pixels and divided per pixel, gave Erase tip a p95 of 30 ms and Erase big 17 at 1% (two runs), and neither held. 1% laid a dab at a time, as strokes were before [286], wasn't measured. *On the Surface, 4 cores and each perhaps 2–3× slower, 1% on the largest brush at 4096² should be expected to miss; if it does when measured there, the minimum is what to raise.*

**Mask tips** ([185], `zyme-z 0.45.0`, two runs, 4096²; the round rows from the same runs beside them). A mask tip's press scales it to the stroke's size (575 px for the bench's Blur at 20%) once, on threads; its dabs read four table values a pixel where the round dab reads two.

| Gesture | Document | Press | p95 | Max | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|
| Blur | 4096² plain | 16.9 / 11.8 | 6.7 / 6.8 | 10.3 / 10.2 | 12.2 / 12.6 | 17.0 / 14.5 | yes |
| Blur tip | 4096² plain | 14.3 / 14.3 | 6.2 / 7.4 | 11.2 / 10.9 | 12.0 / 11.8 | 13.2 / 18.9 | yes |
| Erase | 4096² plain | 4.2 / 6.1 | 4.5 / 4.1 | 5.3 / 8.3 | 9.3 / 12.5 | 8.3 / 9.1 | yes |
| Erase tip | 4096² plain | 5.5 / 8.3 | 4.2 / 4.9 | 7.8 / 8.9 | 9.5 / 11.9 | 8.5 / 8.4 | yes |
| Blur | 4096² HSL | 10.5 / 11.2 | 7.0 / 6.8 | 9.6 / 12.0 | 11.5 / 13.6 | 30.9 / 26.7 | yes |
| Blur tip | 4096² HSL | 14.0 / 14.3 | 8.4 / 7.4 | 11.8 / 10.8 | 13.0 / 12.4 | 28.2 / 27.3 | yes |
| Erase | 4096² HSL | 3.6 / 4.2 | 4.6 / 4.5 | 6.5 / 8.8 | 11.3 / 10.6 | 24.4 / 25.2 | yes |
| Erase tip | 4096² HSL | 7.8 / 5.5 | 5.4 / 5.2 | 8.2 / 10.0 | 11.0 / 11.1 | 25.7 / 23.7 | yes |

Read: a mask tip holds 60 fps at 4096² as the round tip does: p95 4–8 ms against 4–7, Z's own work the same within the spread. Its press is 1–3 ms dearer (the scaling; the next stroke at the same size reuses it), Blur tip's 14 ms, inside 16 but with less room than round Blur's 11–12 after the first gesture. At 2048² (first run) the tips' p95 are 4.0–6.5 ms, presses 4.6–10.3.

**After [180]** (`zyme-z 0.44.0`: brushes by tile, dabs on threads, nothing heavy at the press). Two more runs' 4096² brushes, Blur, Noise, Erase, Smudge: press 16.6 and 12.1, 7.4 and 7.3, 5.8 and 5.7, 7.8 and 6.3 ms (plain), 11.8 and 12.6, 7.2 and 9.0, 6.0 and 5.9, 9.4 and 8.6 (HSL); p95 6.1–7.7, 4.3–6.2, 4.3–5.0, 10.5–11.2.

| Gesture | Document | Press | p50 | p95 | Max | Z p50 | Z p95 | Release | 60 fps |
|---|---|---|---|---|---|---|---|---|---|
| Blur | 2048² plain | 10.4 | 1.6 | 6.0 | 9.6 | 7.9 | 10.3 | 6.3 | yes |
| Noise | 2048² plain | 6.8 | 1.1 | 5.5 | 7.4 | 7.7 | 8.1 | 7.6 | yes |
| Erase | 2048² plain | 8.1 | 1.4 | 5.6 | 7.9 | 5.3 | 6.0 | 3.5 | yes |
| Smudge | 2048² plain | 6.4 | 2.3 | 5.6 | 10.6 | 14.9 | 17.6 | 2.0 | yes |
| Move | 2048² plain | 6.7 | 1.1 | 4.3 | 6.6 | 2.8 | 3.0 | 6.8 | yes |
| Resize | 2048² plain | 12.2 | 1.1 | 7.4 | 15.8 | 6.1 | 7.0 | 22.0 | yes |
| Pan | 2048² plain | 0.2 | 1.1 | 3.6 | 4.6 | 1.9 | 2.6 | 1.6 | yes |
| Blur | 2048² HSL | 7.0 | 1.1 | 5.0 | 8.6 | 8.3 | 9.2 | 8.4 | yes |
| Noise | 2048² HSL | 6.5 | 1.1 | 5.2 | 7.5 | 7.2 | 7.8 | 12.9 | yes |
| Erase | 2048² HSL | 6.4 | 1.3 | 4.0 | 5.9 | 3.7 | 5.9 | 9.2 | yes |
| Smudge | 2048² HSL | 7.0 | 2.3 | 5.4 | 10.7 | 14.9 | 16.3 | 6.4 | yes |
| Move | 2048² HSL | 7.6 | 1.1 | 4.8 | 14.2 | 3.1 | 3.4 | 6.7 | yes |
| Resize | 2048² HSL | 11.0 | 1.1 | 7.3 | 13.6 | 6.6 | 7.5 | 35.8 | yes |
| Pan | 2048² HSL | 0.4 | 1.1 | 4.3 | 7.7 | 2.1 | 2.7 | 0.3 | yes |
| Blur | 4096² plain | 17.0 | 2.3 | 7.6 | 11.4 | 10.3 | 13.2 | 16.1 | yes |
| Noise | 4096² plain | 8.8 | 1.6 | 6.2 | 9.2 | 9.3 | 11.1 | 13.4 | yes |
| Erase | 4096² plain | 5.5 | 0.9 | 4.6 | 8.4 | 8.3 | 11.7 | 8.6 | yes |
| Smudge | 4096² plain | 7.6 | 7.2 | 10.6 | 11.3 | 17.1 | 19.3 | 8.3 | yes |
| Move | 4096² plain | 17.1 | 1.1 | 4.4 | 19.7 | 2.8 | 3.0 | 27.8 | yes |
| Resize | 4096² plain | 29.9 | 1.1 | 6.9 | 12.0 | 5.7 | 6.6 | 80.8 | yes |
| Pan | 4096² plain | 0.2 | 1.1 | 4.0 | 4.8 | 2.1 | 2.8 | 1.6 | yes |
| Blur | 4096² HSL | 11.4 | 2.2 | 6.6 | 9.8 | 10.4 | 12.3 | 23.0 | yes |
| Noise | 4096² HSL | 8.8 | 1.8 | 5.9 | 9.2 | 8.8 | 9.7 | 29.7 | yes |
| Erase | 4096² HSL | 5.9 | 1.0 | 4.6 | 8.8 | 9.2 | 12.6 | 24.6 | yes |
| Smudge | 4096² HSL | 8.6 | 7.2 | 10.6 | 11.3 | 17.3 | 20.1 | 27.4 | yes |
| Move | 4096² HSL | 18.8 | 1.1 | 4.3 | 19.6 | 2.8 | 3.4 | 28.4 | yes |
| Resize | 4096² HSL | 43.3 | 1.1 | 7.0 | 12.0 | 5.8 | 6.6 | 142.3 | yes |
| Pan | 4096² HSL | 0.3 | 1.1 | 5.4 | 5.6 | 2.6 | 2.9 | 0.5 | yes |

Read: every brush holds 60 fps at 4096² with room (p95 4–11 ms, Smudge's from 27), and every brush's press but one is under 16 ms (4–13 ms, from 21–166). The one is Blur's on the plain 4096² document, 12–17 ms over three runs: it's the run's first gesture at that size, and the same press on the HSL document after it takes 11–13 (a first gesture at 2048² is 3 ms dearer too), so part of it is memory met for the first time. What's left of a brush's press is its first dab (Blur's tiles blurred, 3–5 ms, a 692² window for a 476 px brush) and the view's paint of what it changed (about 4 ms); of a move, its dabs and the frame. A plain stroke's release grew by up to 6 ms (undo's copy of what it reached, moved there from the press); with HSL it's as before (the bake's whole layer is compared). Move, Resize and the pan read as after [179], to within the run-to-run spread.

**A brush's press and moves, piece by piece** (`brush_timing`, release, no window: a 4096² noisy layer with HSL, a 476 px brush, 48 px a move; and a 2048² layer over four 4096² ones), dev box, on all 24 threads / 4 cores (8 threads, `taskset`) / 1 thread:

| | Blur | Noise | Erase | Smudge |
|---|---|---|---|---|
| Press (bake, undo, first dab) | 6.1 / 5.8 / 12.8 ms | 2.3 / 2.3 / 5.3 | 1.8 / 1.4 / 2.2 | 3.2 / 3.0 / 5.4 |
| A move's dabs | 2.3 / 2.0 / 3.8 | 1.3 / 1.1 / 1.8 | 0.7 / 0.6 / 1.1 | 4.6 / 4.3 / 11.3 |

Before [180], the same press at 4096² spent 12 ms copying the layer for undo, 80–105 ms (Blur, Noise) or 11 ms (Erase) in `Reveal::begin`, 13 ms baking HSL and 12 ms on the first dab; `hold_below` over four 4096² layers took 40.3 ms and now nothing at the press; `grow_to_canvas` (2048² to 4096²) takes 4.6 ms and stays. Four cores do as well as 24 here: the dabs' bands are 64 K pixels or more (a 476 px dab is 3–4 of them) and the blur stops gaining past about 4 threads. *On the Surface, with 4 cores each perhaps 2–3× slower, expect a Blur press of 15–20 ms and Smudge's dabs for a 48 px move of 10–13 ms: Blur's press and Smudge's moves are the ones to watch.*

**Before [180]** (`zyme-z 0.43.0`, after [179]: drags at the view's pixels, flattened once on release). A second run's Move and Resize at 4096²: p95 4.0–4.2 and 7.1–7.4 ms, Z p95 3.1 and 6.7–9.2.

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

[178]'s table (`zyme-z 0.42.0`, the view at its own pixels and paced frames, before [179]) and [177]'s first run (`zyme-z 0.41.0`, the whole canvas handed to Qt each frame) are in this file's history (#308, #309): at 4096² no gesture but the pan held 60 fps, a Move's p95 was 62–64 ms and a resize's 69.

### The release profile ([181], #306)

`zyme-z 0.44.0`, `cargo build --release -p zyme-z` into a fresh target directory per configuration, Rust 1.98.1, dev box, Qt offscreen; three `--bench` runs of each, interleaved (base, LTO, LTO + v2, LTO + v3, then again), each cell the median of its three. *Base* is Cargo's default release profile, baseline x86-64; *LTO* is `lto = "fat"` and `codegen-units = 1`; v2 and v3 add `-C target-cpu=x86-64-v2` / `-v3` to LTO, so each is compared with the profile it would ship with. Milliseconds, base / LTO / v2 / v3.

| Gesture | Document | Z p50 | Z p95 | Press | Release |
|---|---|---|---|---|---|
| Blur | 4096² plain | 10.2 / 10.1 / 10.5 / 10.1 | 12.4 / 13.5 / 12.4 / 11.9 | 13.3 / 14.1 / 12.9 / 14.0 | 18.0 / 18.2 / 14.8 / 18.0 |
| Noise | 4096² plain | 9.6 / 9.3 / 9.3 / 8.9 | 10.3 / 10.0 / 11.0 / 10.3 | 8.0 / 7.3 / 7.9 / 7.0 | 18.1 / 15.8 / 14.9 / 16.6 |
| Erase | 4096² plain | 8.7 / 8.9 / 9.6 / 10.0 | 12.1 / 12.7 / 12.4 / 11.7 | 5.4 / 5.5 / 5.0 / 5.4 | 8.8 / 8.9 / 8.6 / 8.4 |
| Smudge | 2048² plain | 15.0 / 14.3 / 15.7 / 15.7 | 17.3 / 16.3 / 16.5 / 15.8 | 5.4 / 7.0 / 6.1 / 7.3 | 2.3 / 2.9 / 2.8 / 2.2 |
| Smudge | 4096² plain | 17.3 / 16.3 / 18.1 / 18.4 | 20.1 / 19.3 / 21.0 / 21.9 | 7.1 / 6.8 / 6.6 / 7.8 | 9.2 / 10.2 / 8.2 / 9.8 |
| Smudge | 4096² HSL | 17.6 / 16.8 / 18.6 / 18.0 | 21.0 / 20.2 / 20.6 / 22.1 | 8.2 / 8.8 / 6.8 / 8.3 | 26.0 / 28.6 / 28.2 / 25.2 |
| Move | 4096² plain | 2.9 / 2.7 / 2.6 / 2.7 | 3.5 / 2.9 / 2.9 / 2.8 | 18.4 / 18.0 / 18.3 / 17.3 | 27.6 / 27.4 / 27.2 / 26.7 |
| Resize | 4096² plain | 6.0 / 6.1 / 5.7 / 5.6 | 7.0 / 6.7 / 6.3 / 6.3 | 30.6 / 31.2 / 30.4 / 28.2 | 85.1 / 81.8 / 82.0 / 81.3 |
| Resize | 4096² HSL | 5.9 / 5.9 / 5.9 / 5.8 | 7.5 / 7.5 / 7.0 / 6.2 | 44.9 / 46.3 / 44.0 / 44.1 | 145.6 / 143.7 / 141.9 / 134.9 |
| All 28 rows, summed | | 210.6 / 207.5 / 212.3 / 209.8 | 247.7 / 245.8 / 243.9 / 240.2 | 282.5 / 277.1 / 274.9 / 274.1 | 589.5 / 582.4 / 571.1 / 563.4 |

| Build of zyme-z | Base | LTO | LTO + v2 | LTO + v3 |
|---|---|---|---|---|
| Cold (empty target directory) | 3.1 min | about 10.5 min | 10.4 min | 10.8 min |
| After touching `zyme-canvas` | 46 s | about 7.3 min | 7.3 min | 7.9 min |
| Binary | 78.5 MB | 56.9 MB | 57.2 MB | 59.0 MB |

Read: nothing gains beyond the spread. LTO's one steady edge is Smudge's Z p50, about 5% on each of its four documents, but LTO + v2 on the same code is slower than base there, so it's inside the noise a build's code layout adds; summed, Z's work moves 1.5% and the releases 1%. v2's largest change on a brush or drag is a 2–8 ms column (Blur 2048²'s release, 5.9 → 3.7) that wanders that much between runs, never 10% on a gesture's frame; v3 trims the summed releases 4% (a 4096² HSL resize, 144 → 135 ms) and Z's p95 2%. Against that, fat LTO with one codegen unit links the whole of Z (Slint, wgpu, Qt's bindings) in one LLVM module on one thread: a change to `zyme-canvas` costs 7 minutes to see instead of 46 s, and `zbuild` builds every packaged crate that way. *Rejected, all three ([181]); the binaries are 28% smaller with LTO, which isn't worth the build. Worth measuring again on the Surface, where 4 cores leave less to spread across, and if a hot loop ever becomes single-threaded arithmetic again.*

### The largest size ([400], #691)

**500 px, by the author's ruling of 24 November 2026, not by rule 1.** He asked for 1000 (a texture tip that large works as a stamp), saw it measured and ruled it too heavy, then chose 500, knowing the cost, over 300, the largest size at which every brush held 60 fps here. One top for every brush, Smudge included. **At the top sizes on the largest canvas, rules 1 and 6 are knowingly exceeded, not met:** on a fitted 4096² canvas on the dev box, only Erase holds 60 fps at 500 (p95 15.1–15.3 ms); the others run at about 19–32 ms a move (Noise 19–20, Erase tip 21, Smudge 25, Blur 26–27, Blur tip 31–32, the nearest to 30 fps), and the presses are 23–103 ms. 1000 was measured (the last column) and is why the top isn't higher: Smudge 69 ms a move, presses up to 277 ms.

**Smaller canvases are comfortable.** At 2048² fitted (39%; three runs at 500) every brush holds 60 fps at 500: p95 6.8–12.2 ms (Blur tip the most), presses 8–30 ms; at 1000 there, every brush but Smudge (21 ms) held it. At 100% zoom a dab is a fifth of the canvas pixels it is at a 4096² fit, so the worst case is a large canvas zoomed out.

`zyme-z --bench` with `ZYME_BENCH_SIZE` (the "top" rows, which run at `MAX_SIZE`, at that size), release, Qt offscreen, **not the reference machine**: the dev box, AMD Ryzen 9 3900X, 12 cores, 24 threads, 24 November 2026, nothing else building (a load average of 1.0 before the runs and 2–6 during them, the bench's own threads). 4096² fitted at 20%; each cell the median of three runs; the 1000 column is three runs of `zyme-z 0.57.1` the same day, under other agents' builds (a load of 2–6, one run at 14). Bold: within rule 1's 16.7 ms on both documents.

**p95 per move**, plain / HSL, ms:

| Brush | 200 | 250 | 300 | 350 | 400 | 500 | 600 | 750 | 1000 |
|---|---|---|---|---|---|---|---|---|---|
| Blur | **10.3 / 10.1** | **11.2 / 11.2** | **13.5 / 13.5** | **15.2 / 15.0** | 17.8 / 17.4 | 26.1 / 26.9 | 37.0 / 36.7 | 29.0 / 28.9 | 30.1 / 30.3 |
| Noise | **8.1 / 8.1** | **9.6 / 9.2** | **11.2 / 11.0** | **12.3 / 12.0** | **14.5 / 14.4** | 19.6 / 18.7 | 33.2 / 32.5 | 26.5 / 26.4 | 28.4 / 28.6 |
| Erase | **6.9 / 6.9** | **7.3 / 7.4** | **9.9 / 10.1** | **10.4 / 10.8** | **11.5 / 12.3** | **15.1 / 15.3** | 28.3 / 30.3 | 21.5 / 21.5 | 24.6 / 26.9 |
| Smudge | **11.2 / 11.5** | **9.9 / 10.5** | **13.4 / 13.6** | 17.2 / 17.4 | 21.7 / 21.6 | 24.6 / 24.7 | 33.3 / 33.8 | 48.2 / 47.4 | 68.8 / 69.6 |
| Blur tip | **11.8 / 11.3** | **12.3 / 12.5** | **15.9 / 15.8** | 17.3 / 17.5 | 21.0 / 21.1 | 30.8 / 32.0 | 45.7 / 44.9 | 40.3 / 40.4 | 42.2 / 39.5 |
| Erase tip | **8.2 / 8.2** | **9.5 / 9.6** | **12.3 / 12.2** | **13.3 / 13.1** | **15.4 / 15.6** | 20.9 / 20.9 | 37.9 / 35.7 | 32.2 / 30.3 | 35.2 / 33.5 |

**press**, plain / HSL, ms:

| Brush | 200 | 250 | 300 | 350 | 400 | 500 | 600 | 750 | 1000 |
|---|---|---|---|---|---|---|---|---|---|
| Blur | 18.3 / 15.8 | 22.1 / 22.5 | 30.9 / 26.6 | 31.8 / 36.4 | 42.2 / 38.7 | 59.1 / 54.3 | 79.2 / 73.0 | 110.5 / 104.0 | 149.5 / 134.2 |
| Noise | 11.3 / 13.3 | 14.5 / 14.0 | 17.6 / 16.4 | 18.5 / 18.8 | 23.6 / 26.7 | 36.3 / 28.9 | 37.8 / 40.3 | 54.9 / 50.6 | 73.9 / 62.1 |
| Erase | 10.4 / 10.0 | 10.7 / 12.8 | 15.1 / 14.0 | 15.6 / 18.0 | 18.2 / 23.3 | 22.8 / 25.3 | 29.5 / 30.8 | 38.8 / 41.8 | 50.8 / 58.8 |
| Smudge | 20.2 / 22.6 | 31.4 / 31.7 | 37.6 / 47.6 | 54.2 / 55.5 | 73.6 / 75.4 | 95.4 / 102.8 | 124.6 / 136.3 | 170.4 / 184.5 | 265.8 / 277.1 |
| Blur tip | 22.2 / 21.8 | 28.6 / 30.9 | 36.2 / 36.8 | 45.3 / 45.9 | 55.5 / 61.0 | 79.4 / 82.1 | 106.8 / 114.8 | 155.0 / 153.7 | 227.6 / 224.1 |
| Erase tip | 18.1 / 17.3 | 21.0 / 20.3 | 24.0 / 28.6 | 27.3 / 31.9 | 34.6 / 39.0 | 47.8 / 51.8 | 66.8 / 67.3 | 89.8 / 88.3 | 146.7 / 145.9 |

Read: a move's cost follows the dab's canvas pixels, so the size squared, until about 820 px on screen, where the dab (5 canvas pixels to a screen pixel at 20%) is wider than the 4096² canvas and every dab works all of it. A dab falls every few moves (10% spacing; the bench's moves are 50 canvas px), so past about 600 the p95 counts fewer of the moves that lay one and falls below the dab's own cost (Blur's max is 135 ms at 750); the max column in the bench's tables is the dab. At 350 Blur tip (17.3–17.5 ms) and Smudge (17.2–17.4) miss rule 1, at 400 Blur too (17.4–17.8), so 300 is where every brush held it.

**The press at 300 predates this issue** and was unmeasured until now: Erase's is 14–15 ms, as Erase big's 12–17 at 300 before [400], and Noise's 16–18, but Blur's 27–31, Erase tip's 24–29, Blur tip's 36–37 and Smudge's 38–48 ms are past rule 6. The slider went to 300 before [400] too; the bench had only run those brushes at their opening sizes (45–115 px, presses 4–17 ms). *On the Surface, 4 cores and each perhaps 2–3× slower, every brush but perhaps Erase should be expected under 60 fps at 500 on a fitted 4096² canvas, and Blur tip under 30.*

### Surface Laptop 3

*Not yet measured: the author runs `zyme-z --bench` on the Surface (on screen, under Wayfire) and its table goes here, and with it a run with `ZYME_BENCH_SPACING=1`, which decides whether Spacing's minimum stays at 1% ([286]).*

### The compositor's blur ([305], #522): owed

*Not yet measured, and not yet seen: the switch and the generated config were built and tested headless, on a machine with neither the Surface nor a booted image. Nothing below is a number. Until the two rows are filled the blur is neither kept nor dropped.*

**The bar** (§1, §2 rule 1): 60 fps, 16 ms a frame, on the Surface Laptop 3, with a see-through Zyme window over a moving one. Held with the switch on, the blur stays; missed, it goes (the switch, `windows_blur`, the base's `[blur]` section and `Overlay::load_plugin`).

**What moves, and what counts the frames.** Wayfire 0.9 has no frame-time log of its own and trixie's package has no `bench` plugin, so the count comes from a client: `weston-simple-egl` (`sudo apt install weston`; not on the image) draws on every frame callback and prints its rate every 5 seconds (`N frames in 5 seconds: … fps`). A compositor that takes longer than a frame to composite sends callbacks late, so the rate under 60 is the compositor's miss. It is also the moving window.

1. Settings ▸ Background & Themes ▸ TRANSPARENCY: Windows at 50, Blur off. In `foot`: `weston-simple-egl`.
2. Open Files, maximise it (drag its title bar to the top edge) so it covers `weston-simple-egl`'s window, the triangle turning behind its ground. Leave the pointer still for 30 seconds and note the six rates `foot` printed.
3. Blur on. `grep '^plugins' ~/.config/zyme/wayfire.ini` ends in `blur` within a second, and the triangle behind Files is frosted with no restart: this is the issue's "done when", so say if either fails. Note the next six rates.
4. Blur off: `blur` gone from the line, the triangle sharp again.
5. The worst case, once each way: two maximised Zyme windows at 50% over the triangle (Files and Z), and a Zyme window dragged about by its title bar while the triangle turns.

**What else to look at:** `sudo intel_gpu_top` (`intel-gpu-tools`) on the Surface for the render engine's busy share on and off, which says how much room is left when both hold 60; how the frost looks at 50% and at 90%, and at the title bar's edge; whether only Zyme's windows are blurred (`foot` at its own opacity is not). For per-frame times rather than a rate, `weston-presentation-shm` (same package) reports each frame's presentation through `wp_presentation`; untried under Wayfire.

**In `zvm`** the same steps run, but the GPU is the host's through virgl (or llvmpipe with `ZVM_GL=0`), so a rate there says only that the switch works, not what integrated graphics pays. A `zvm` row is labelled as one and doesn't decide the bar.

| Machine | Scene | Blur off | Blur on | 60 fps |
|---|---|---|---|---|
| Surface Laptop 3 | Files at 50%, maximised, over `weston-simple-egl` | owed | owed | owed |
| Surface Laptop 3 | Files and Z at 50%, maximised, over it | owed | owed | owed |
| Surface Laptop 3 | a 50% window dragged over it | owed | owed | owed |
| `zvm` (virgl; not the bar) | Files at 50%, maximised, over `weston-simple-egl` | owed | owed | — |

### Where each gesture stands

The table later issues update: a gesture's line changes when an issue moves it.

| Gesture | 60 fps on the Surface | Dev box offscreen, 4096², p95 | What's in the way | Issue |
|---|---|---|---|---|
| Brush strokes (Blur, Noise, Erase) | not measured | 4–8 ms at 10% spacing (was 4–8 at 17.5%), 6–11 at 1%; press 4–17 ms | Blur's press, its first tiles blurred: 12–17 ms as the first gesture at 4096² | [286] #500 |
| Brush strokes with a mask tip (Blur, Erase) | not measured | 5–9 ms at 10% (was 4–8 at 25%), 5–11 at 1%; press 8–17 ms | Blur tip's press, 13–17 ms: its first tiles blurred and the tip scaled | [286] #500 |
| The largest soft brush (Erase, 300 px on screen) | not measured | 10 ms at 10%, 15.3–15.9 at 1%; press 12–15 ms | 1% spacing: 0.8 ms of room on the dev box, so the Surface is expected to miss it | [286] #500 |
| Smudge | not measured | 10–12 ms (was 27); press 6–10 ms | — (its dabs, four times as many, on threads) | [180] #305 |
| The largest size (500 px, every brush; the author's ruling) | not measured | 15–32 ms at 4096² fitted, only Erase within 16.7 (Blur tip 31–32); press 23–103 ms; at 2048² 7–12 ms | rules 1 and 6 knowingly exceeded at the top on the largest canvas: 300 is where every brush held 60 fps | [400] #691 |
| Move | not measured | 4–5 ms (was 28–31) | — (the press, 17–19 ms, and the release, 28 ms, carry the full-resolution work) | [179] #304 |
| Resize | not measured | 7–8 ms (was 33–34) | — (its release resamples at full size: 85–150 ms) | [179] #304 |
| Pan | not measured | 5–6 ms (was 7–8) | — | [178] #303 |
| Turn, distort, warp | not measured | not in the benchmark | — (drawn at the view's pixels as a resize is, [179]) | [179] #304 |
| Deck's drags (`zyme-deck --bench`, 2400 × 3000: the mask brush, Bruise, Smieer and Reverberate at their largest, Gwarp, Move and its handle, four sliders) | not measured | 4–13 ms at 2400 × 3000 (Smieer was 65, Gwarp 25, the Hue and Bruise sliders 35–36); press 0–44 ms | Smieer's dabs on the Surface's 4 cores: per-pixel arithmetic on the rows' threads (`apps/deck.md`, "Under the hand") | [452] #806 |

## 7. MVP

Built ([177], #302): the timing log (`zyme_canvas::perf`, opened by Z with `ZYME_PERF=1`), `zyme-z --bench`, and this file. [178] (#303): rule 2 (the view at its own pixels, `zyme_canvas::view`) and rule 5 (paced frames, `zyme_canvas::pace`) for every canvas app. [179] (#304): rule 4 for the drags (Move, resize, turn, distort, warp at the view's pixels, `zyme_canvas::overlay`, flattened once on release). [180] (#305): rules 3 and 6 for the brushes (by tile, `zyme_canvas::tiles`, dabs on threads, nothing heavy at the press). [452] (#806): Deck on the same routes, measured by `zyme-deck --bench` (its table in `apps/deck.md`): an app's own drag at the view's pixels (`Piece::hold_view`), Smieer's and Reverberate's rows on threads. Next: the Surface's table, then the fixes the rules call for, each with its gesture's line in §6 updated and a timing test.

## 8. Connects to

- `crates/zyme-canvas/src/tiles.rs`, `reveal.rs`, `smudge.rs` and `brush.rs` (the brushes by tile and on threads, [180]), `crates/zyme-canvas/src/perf.rs` (the timings), `crates/zyme-canvas/src/glue.rs` (the rows), `crates/zyme-canvas/src/view.rs` (the canvas on screen), `crates/zyme-canvas/src/overlay.rs` (drags at the view's pixels), `crates/zyme-canvas/src/pace.rs` (frame pacing), `crates/zyme-z/src/perf.rs` (the log's file and the benchmark), `crates/zyme-deck/src/bench.rs` (Deck's benchmark, [452]).
- `core/canvas.md` (the canvas's own measurements: `adjustment_timing`, `move_timing`), `core/drag-and-drop.md` §6.10 (Z's frame times through Qt, `frame_times_at_4096`), `apps/z.md`.
- `CONTEXT.md` §2.10 (the core runs on cheap hardware), §4.5 (every app on Slint's Qt backend, canvases drawn on the CPU).
