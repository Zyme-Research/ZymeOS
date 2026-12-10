---
type: core
status: idea
priority: unranked
platforms: linux, mac, windows
connects: [lite, matte, terminal, distro, file-format, canvas]
updated: 2026-12-09
---

# Terminal: creative commands over folders of pictures

*The catalogue asked for by #920 ([525]), first drafted 9 December 2026. Design only: nothing here is built, and none of it is promised before 1.0. The tools themselves are #911 ([516], after 1.0); #909 ([514]) would draw its random chains from this list. Not to be confused with `apps/terminal.md`, the terminal emulator these commands would run in.*

## 1. Purpose

**[leaning]** A second way into the pictures, beside the apps. Pictures sit in folders, and `zyme <verb>` commands change them: `zyme hue-shift ~/Pics --by 30 --out ~/Lite`. Every command reads a folder and writes a folder, so commands chain one after another, pipe into each other, and loop back on their own output to see a folder drift over generations. Every run takes a `--seed` and writes down what it did, so a result that turns out well can be made again, or made again differently with a new seed. The operations underneath are the same image core the apps would call (#911), so `hue-shift` in the terminal and a hue shift in Z behave the same, and the same operations become MCP tools later (#911) without a second implementation.

*Why a terminal layer at all: the apps are for hands, one picture at a time. A folder of two hundred scans run through `pick | pixel-sort | stack` is a different kind of making, closer to chance than to drawing (`CONTEXT.md` §2, principle 9: constraint as a generative engine). It also feeds Zyme Lite, which can only be as varied as its input folder (`apps/lite.md`).*

## 2. Decided

- **The catalogue lives here, about 30 commands, design only** (the author, 9 December 2026). The file as a whole is **[leaning]**; every command in §5 is an **[idea]**.
- **Nothing before 1.0.** The build is #911's, which is marked for after 1.0.

## 3. Leaning: shared rules

Every command follows the same rules, so learning one teaches all of them.

- **In and out.** A command reads a folder (or one file, or paths on stdin, §4) and writes its results to `--out`. It never changes a picture in place unless given `--in-place`. *The source folder is usually someone's scans; destruction is a value (principle 2), but it should be chosen, not stumbled into.*
- **Shared flags,** the same name and meaning on every command:

  | Flag | Meaning |
  |---|---|
  | `--seed N` | Seeds every random choice. Without it a seed is drawn, printed on stderr and logged, so any run can be repeated. |
  | `--percent P` | The share of the folder the command acts on, chosen by the seed. |
  | `--step A..B` | Replaces the command's main value with one stepped evenly from A to B across the files in name order (`hue-shift --step 0..180`). |
  | `--out DIR` | Where results go; made if missing. |
  | `--max N` | The most pictures the run may write, across every generation of a loop. It has a default (say 200) and the run stops with a message on stderr when it's reached. *Required by the firehose caution (`CONTEXT.md` §4.7): a loop can fill a disk.* |

- **Shapes.** Each command has one of four shapes, which says how many pictures it writes: **1→1** (one out for each in), **N→1** (many in, one out), **1→N** (one in, many out) and **reorder** (only picks, reorders or renames; pixels untouched).
- **Names.** Outputs keep their source's name with the verb appended (`scan-04.hue-shift.png`); N→1 outputs are named after the verb and seed (`collage-s7.png`). Reorder commands rename with a number prefix (`001-scan-04.png`) so name order is the new order.
- **The log.** Every run appends one JSON line to `zyme-log.jsonl` in the output folder: time, verb, version, seed, arguments, source paths, output paths and the generation in a loop. This is #909's format (seed, sources, each op and its arguments), so a random chain from #909 and a hand-typed one read the same, and #910's ([515]) action log can be written out as the same lines.

## 4. Leaning: chaining

Both folders and pipes, because they suit different moments.

- **Folder to folder** is the plain way and the one to build first: `zyme pick ~/Pics --percent 20 --out t1/ && zyme hue-shift t1/ --by 30 --out t2/`. Every step leaves a folder to look at.
- **Real pipes.** Every command prints the paths it wrote on stdout, one per line, and reads paths from stdin when given no folder (or `-`, as Matte's `--run -` does). Messages go to stderr, so a pipe carries only paths. A middle step with no `--out` writes to a run folder under the cache (`~/.cache/zyme/runs/<date>-<verb>-<seed>/`), which is cleared on a schedule; only the last step's `--out` is meant to be kept.

  ```
  zyme pick ~/Pics --percent 20 | zyme hue-shift --by 30 | zyme collage --out ~/Lite
  ```

- **Loops.** `--loop N` on a 1→1 command feeds each generation's output back in as the next one's input, writing `gen-01/`, `gen-02/`… under `--out`; the seed for generation k is the run's seed plus k, and each is logged. `zyme repeat N -- <chain>` does the same for a whole chain. *Recursion converges (`CONTEXT.md` §4.7, caution 1): a loop is a way to watch a folder turn to mush, and also a way to find where it gets interesting first. `generations` (§5.8) lays them side by side.*
- **Recipes.** A recipe is a small text file, one command per line without its input folder, in the order they run:

  ```
  # grain.recipe
  pick --percent 30
  pixel-sort --threshold 0.6
  posterise --levels 5
  stack --layers 3 --blend random
  ```

  `zyme run grain.recipe ~/Pics --seed 12 --out ~/Lite` replays it; a new `--seed` gives a new result from the same recipe. Any `zyme-log.jsonl` can be turned back into a recipe (`zyme recipe-from zyme-log.jsonl`), which is how a lucky random chain from #909 gets kept.

## 5. Ideas: the catalogue

33 commands in eight families. Each is **[idea]**. ★ marks the first-dozen candidates (§7). Every command also takes the shared flags in §3.

### 5.1 Colour

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `hue-shift` | Turns every picture's hues round the colour wheel. | 1→1 | `--by DEG` | `zyme hue-shift ~/Pics --step 0..360 --out spin/` |
| ★ `posterise` | Cuts each channel down to a few flat levels, like a cheap screen print. | 1→1 | `--levels N` | `zyme posterise ~/Pics --levels 4 --out flat/` |
| ★ `duotone` | Maps each picture's lightness onto two inks on a paper colour. | 1→1 | `--ink COLOUR`, `--paper COLOUR` (or `random`) | `zyme duotone scans/ --ink '#e03c31' --paper '#f2ead8' --out riso/` |
| `channel-swap` | Swaps the red, green and blue channels round. | 1→1 | `--order rgb\|gbr\|…\|random` | `zyme channel-swap ~/Pics --order random --percent 40 --out swapped/` |
| `palette-from` | Recolours each picture with the few main colours of another one. | 1→1 | `--from FILE`, `--colours N` | `zyme palette-from ~/Pics --from sunset.png --colours 6 --out borrowed/` |

### 5.2 Geometry

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `shuffle-tiles` | Cuts each picture into a grid and puts the tiles back in a shuffled order. | 1→1 | `--grid COLSxROWS`, `--keep P` (share of tiles left in place) | `zyme shuffle-tiles ~/Pics --grid 6x6 --keep 30 --out jumbled/` |
| `mirror` | Folds each picture onto itself along an axis, or into four. | 1→1 | `--axis x\|y\|quad` | `zyme mirror faces/ --axis x --out kaleido/` |
| `crop` | Takes one random crop from each picture, so a folder of wholes becomes a folder of details. | 1→1 | `--size P` (share of the side), `--square` | `zyme crop ~/Pics --size 25 --square --out details/` |
| `slant` | Shears each picture sideways and fills the corners with its own edges. | 1→1 | `--by DEG`, `--axis x\|y` | `zyme slant ~/Pics --step -20..20 --out lean/` |

### 5.3 Texture

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `pixel-sort` | Sorts runs of pixels by brightness along rows or columns, above a threshold, so pictures smear into streaks. | 1→1 | `--threshold 0..1`, `--axis x\|y`, `--by lightness\|hue` | `zyme pixel-sort ~/Pics --threshold 0.6 --axis y --out rain/` |
| `dither` | Reduces each picture to a few colours with an ordered or error-diffusion dither. | 1→1 | `--levels N`, `--pattern bayer\|floyd` | `zyme dither scans/ --levels 2 --pattern bayer --out onebit/` |
| `noise` | Adds grain, coloured or grey. | 1→1 | `--amount 0..1`, `--mono` | `zyme noise ~/Pics --amount 0.3 --mono --out grain/` |
| `scatter` | Moves each pixel a random short distance, so edges fizz. | 1→1 | `--radius PX` | `zyme scatter ~/Pics --radius 6 --out fizz/` |

### 5.4 Collage and compositing (many in, one out)

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `collage` | Lays pieces cut from several pictures onto one ground, each piece recoloured a little. | N→1 | `--pieces N`, `--size P`, `--ground FILE\|random`, `--count N` (collages to make) | `zyme collage ~/Pics --pieces 12 --count 5 --out ~/Lite` |
| ★ `stack` | Layers several pictures on top of each other, each with its own blend mode. | N→1 | `--layers N`, `--blend multiply\|screen\|difference\|…\|random`, `--count N` | `zyme stack ~/Pics --layers 3 --blend random --count 10 --out stacks/` |
| ★ `mask-merge` | Merges two pictures through a mask: a gradient, a shape, or a third picture's lightness. | N→1 (2→1) | `--mask gradient\|circle\|stripes\|luma:FILE\|luma:random`, `--count N` | `zyme mask-merge ~/Pics --mask luma:random --count 8 --out merged/` |
| `cutout-paste` | Lays Matte cutouts over pictures, each cutout with its own hue and saturation (#909's Matte collage). | N→1 | `--cutouts NAME` (a library in `~/Zyme/cutouts/`), `--count N` (cutouts per picture) | `zyme cutout-paste ~/Pics --cutouts hands --count 4 --out handed/` |
| `stripes` | Interleaves strips of several pictures, like a slit-scan of a folder. | N→1 | `--strips N`, `--axis x\|y`, `--sources N` | `zyme stripes portraits/ --strips 40 --sources 4 --out woven/` |
| `average` | Averages a folder into one ghost picture: what the folder looks like on the whole. | N→1 | `--mode mean\|median\|max\|min` | `zyme average ~/Pics --mode median --out ghost/` |

### 5.5 Splitting (one in, many out)

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| `tiles` | Cuts each picture into a grid of separate tile pictures. | 1→N | `--grid COLSxROWS` | `zyme tiles big-scan.png --grid 4x4 --out bits/` |
| `variations` | Makes several copies of each picture with one command's value jittered round where it was. | 1→N | `--count N`, `--op VERB`, `--spread P` | `zyme variations best/ --count 6 --op hue-shift --spread 20 --out tries/` |
| `channels` | Splits each picture into its red, green, blue and lightness as greyscale pictures, ready to be masks. | 1→N | `--only r,g,b,l` | `zyme channels ~/Pics --only l --out masks/` |

### 5.6 Ordering and selection (pixels untouched)

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `pick` | Takes a random share or count of a folder. | reorder | `--count N` (or the shared `--percent`) | `zyme pick ~/Pics --percent 20 --out today/` |
| ★ `sort-by-colour` | Renames a folder into colour order, so name order runs through the spectrum (or dark to light). | reorder | `--by hue\|lightness\|saturation`, `--reverse` | `zyme sort-by-colour ~/Pics --by hue --out rainbow/` |
| `shuffle` | Renames a folder into a random order. | reorder | none | `zyme shuffle ~/Pics --seed 3 --out dealt/` |
| `pick-far` | Picks the pictures least like the rest by colour, to put fresh entropy back into a folder that has converged. | reorder | `--count N` | `zyme pick-far gen-09/ --count 10 --out outliers/` |

### 5.7 Generative and sequence

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `step` | Runs any 1→1 command with one value stepped across the files in order: the long form of `--step`, for a value that isn't the main one. | 1→1 | `VERB`, `--arg NAME`, `--from A`, `--to B`, `--ease linear\|in\|out` | `zyme step posterise --arg levels --from 12 --to 2 ~/Pics --out descent/` |
| `drift` | Nudges each picture by one small random op from the chosen families; built to be looped. | 1→1 | `--families colour,geometry,texture`, `--strength 0..1` | `zyme drift ~/Pics --strength 0.1 --loop 20 --out drifting/` |
| `echo` | Lays a picture over a slightly turned and shrunk copy of itself, again and again, like a feedback loop between camera and screen. | 1→1 | `--times N`, `--scale F`, `--turn DEG` | `zyme echo ~/Pics --times 8 --scale 0.92 --turn 4 --out tunnel/` |
| `between` | Makes in-between frames from one picture to the next, through the folder in order. | N→N | `--frames N`, `--via fade\|mask\|tiles` | `zyme between rainbow/ --frames 6 --via tiles --out flipbook/` |

### 5.8 Sheets

| Verb | What it does to a folder | Shape | Own arguments | Example |
|---|---|---|---|---|
| ★ `contact-sheet` | Lays a folder out as one sheet of small pictures with their names, to see a run at a glance (and print it, principle 1). | N→1 | `--columns N`, `--names`, `--paper a4\|a3` | `zyme contact-sheet stacks/ --columns 6 --names --out sheets/` |
| `grid` | Lays a folder edge to edge in square cells with no gaps or names: the sheet as a picture in its own right. | N→1 | `--cells COLSxROWS` | `zyme grid rainbow/ --cells 8x8 --out mosaic/` |
| `generations` | Lays a loop's `gen-NN/` folders side by side, one row a picture, one column a generation, to see the drift. | N→1 | `--every K` (every k-th generation) | `zyme generations drifting/ --every 2 --out sheets/` |

Two more commands belong to chaining, not to the catalogue: `zyme repeat` and `zyme run` (§4), plus `zyme recipe-from`.

## 6. Example chains

Short ones, to show the layer's character.

1. **A day's Lite food.** Fresh, varied pictures into `~/Zyme`, Zyme Lite's default input, every morning.
   ```
   zyme pick ~/Pics --percent 10 | zyme collage --pieces 9 --count 12 --out ~/Zyme
   ```
2. **Rainbow flipbook.** Sort a folder by hue, then fill the gaps between neighbours.
   ```
   zyme sort-by-colour ~/Pics --by hue | zyme between --frames 4 --via fade | zyme grid --cells 12x12 --out ~/Prints
   ```
3. **Twenty generations of drift, and the sheet that shows them.**
   ```
   zyme pick ~/Pics --count 8 | zyme drift --strength 0.15 --loop 20 --max 160 --out drift/ \
     && zyme generations drift/ --every 2 --out drift-sheet/
   ```
4. **Riso-ish.** Masks from one folder's lightness, two inks, merged.
   ```
   zyme channels scans/ --only l --out masks/
   zyme duotone ~/Pics --ink random --paper '#f2ead8' | zyme mask-merge --mask luma:masks/ --count 10 --out riso/
   ```
5. **Undoing convergence.** After a long Lite run, keep the outliers and shake them.
   ```
   zyme pick-far ~/Lite --count 20 | zyme shuffle-tiles --grid 5x5 --keep 40 | zyme pixel-sort --threshold 0.7 --out ~/Zyme/fresh
   ```
6. **A recipe, replayed.** The same steps, five seeds, five sheets to choose from.
   ```
   for s in 1 2 3 4 5; do zyme run grain.recipe ~/Pics --seed $s --out grain-$s/; done
   ```

## 7. MVP: the first dozen

**[leaning]** If #911 is built, the first dozen are the ★ commands: `hue-shift`, `posterise`, `duotone`, `shuffle-tiles`, `pixel-sort`, `collage`, `stack`, `mask-merge`, `pick`, `sort-by-colour`, `step`, `contact-sheet`. *They cover every shape (1→1, N→1, reorder) and the families most likely to surprise (texture, collage), and the utilities that make chains possible (`pick`, `step`, `contact-sheet`) are kept to three.* The simplest first version is smaller still, per #911: three or four of these, folder to folder only, with `--seed`, `--out`, `--max` and the log. Pipes, loops and recipes come after.

**Engine.** #909 lays out the options: pure Rust (`image` for decoding, encoding and the simple ops, `imageproc` for blur, transforms, drawing and masks, `fast_image_resize` for resizing), libvips through `libvips-rs` (streaming and memory-light on big folders, but a C dependency), GMIC's CLI (hundreds of ready filters, but a large opinionated package of its own), or ImageMagick, which `zyme-tools` installs and nothing calls. **[leaning]** A pure Rust core, the same one #911 describes, shared with the apps: one binary, no system packages, and an op behaves the same in the terminal and in Z. *The cost is that every op and blend mode is ours to write; that's affordable for 33 small, well-understood operations, and libvips can come in later behind the same verbs if big folders turn out too slow.*

## 8. Open questions

- **Where the core lives:** a new crate beside `zyme-canvas`, or pulled out of it (#911).
- **Default `--out` for a pipe's middle steps:** a cache run folder (§4), or a folder in `~/Zyme`, where every app's input walk would see it?
- **`--percent` and the rest of the folder:** do untouched pictures pass through to `--out` (so a chain keeps the whole folder) or are they left behind (so a chain narrows)? Passing through suits loops; leaving behind suits pipes.
- **Lineage:** should outputs get a `derived` record in the folder's `.zyme-library.json`, as Matte's and Lite's do (`core/file-format.md`), as well as the log line? Probably yes, so Files can show where a picture came from.
- **Recipes:** the file's name and extension (`.recipe`?), and whether a recipe can hold random choices (`blend random`) that the seed settles, or only fixed values.
- **The `--max` default,** and whether a run also stops on free disk space.
- **How this sits with Relay** (#84, [50]), which chains apps by their folders and already uses a `--run` contract with `-` for stdin: are the `zyme` verbs Relay nodes, or is Relay a GUI for recipes?
- **`zyme-tools`** (#218, [143]): should it stop installing ImageMagick while nothing calls it, and does the `zyme` command ship in it or in `zyme-desktop`?
- **Pixels on stdout:** pipes carry paths here; would carrying picture streams (as `ffmpeg` does) ever be worth it?
- **Which commands are just utilities.** `pick`, `shuffle`, `tiles` and `channels` are near the line; they earn their place only if chains need them.

## 9. Connects to

- #911 ([516]): builds the image core, the `zyme` command and the MCP server this catalogue feeds.
- #909 ([514]): random auto-collage chains drawn from these verbs, its JSONL log the format here.
- #910 ([515]): the action log whose lines could replay as `zyme` commands.
- `apps/lite.md`: the main consumer of a varied input folder.
- `apps/matte.md`: cutout libraries for `cutout-paste`, and the `--run -` stdin contract.
- `apps/terminal.md`: the terminal these run in.
- `core/distro.md` and `zyme-tools` (#218, [143]): what ships on the path.
- Relay (#84, [50]): chaining apps by their folders.
