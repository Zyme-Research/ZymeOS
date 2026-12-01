# zyme-matte

Cuts the subject out of a picture, on the device. A library that Z and
Promise call, a window to review cutouts before exporting them, and a
headless command line, the auto-cutter end of the photobashing direction
([80], #133). One binary: with no arguments it opens the window
(`apps/matte.md`); with `--run` it never starts the window's toolkit.

```text
zyme-matte
zyme-matte --run <file|folder|-> [--out <folder> | --library <name>] [--mask] [--no-trim]
```

## The window

Pictures come in by Open image…, Open folder…, a drop on the window, or
Import (a picture at random from Matte's input folder). They're cut one
after another on a worker thread and each shows in a grid as it's done, on a
checkerboard; a click leaves a cutout out of the export. On the right: Trim,
Write the mask, and the mask's edge (the level under which the alpha is
dropped; 0 by default, where a cutout is exactly `--run`'s), redrawn live from the kept masks; and where Export
writes, Matte's output folder or a cutout library `~/Zyme/cutouts/<name>`.
Export writes the kept cutouts through the same code as `--run`
(`run::deliver`): the same names, part-files and `derived` records. Settings
holds the input and output folders.

## The command line

`--run -` reads files and folders from stdin, one a line, so Matte takes
another command's output:

```sh
find ~/Pictures -name '*.jpg' -newer ~/last-run | zyme-matte --run - --library birds
```

A line that's neither a file nor a folder is reported and counts as a
failure. Every picture (PNG, JPEG, WebP, or a `.zyme` piece, flattened) is written as a
PNG with alpha, trimmed to its subject, named `<source>-<UTC stamp>.png`
(`-2`, `-3`… when the name is taken) into `--out`, or into Matte's output
folder in `io.json` (`matte` → `~/Matte`). A folder is walked as
an app's input is (subfolders included, hidden files skipped), leaving out
anything inside the output folder. `--mask` writes the greyscale mask beside
each cut-out as `<source>-<stamp>-mask.png`; `--no-trim` keeps the picture's
full size. Every file goes through a hidden part-file renamed in, so a folder
watcher (Relay, #84) never sees half a file. Each file written is printed on
its own line; messages go to stderr. Exit 0 when every picture was cut out
(a picture with no subject found is reported and skipped), 1 if any failed,
2 on a usage error.

The library:

```rust
let matte = zyme_matte::Matte::open(zyme_matte::Model::default(), |line| eprintln!("{line}"))?;
let mask = matte.mask(&rgba)?;                 // GrayImage, the picture's own size
let cutout = zyme_matte::cut(&rgba, &mask, true); // None if no subject
```

## The model

**U²-Net, small variant (`u2netp`)**, Xuebin Qin et al., *U²-Net: Going
Deeper with Nested U-Structure for Salient Object Detection* (2020).
Licence: **Apache-2.0** ([xuebinqin/U-2-Net](https://github.com/xuebinqin/U-2-Net)).
The ONNX export is the one [rembg](https://github.com/danielgatis/rembg)
(MIT) publishes:

- URL: `https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx`
- SHA-256: `309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8`
- 4,574,861 bytes; input 1 × 3 × 320 × 320.

Preprocessing follows rembg: the picture is resampled to 320 × 320
(CatmullRom), scaled so its brightest channel is 1, and normalised with the
ImageNet mean and standard deviation. The first output is stretched to 0–255
and resampled back to the picture's size (CatmullRom). Alpha in the input is
ignored for the mask and multiplied into the cut-out's.

*Why u2netp:* it's the smallest permissively licensed general-purpose
salient-object model with a maintained ONNX export (4.6 MB, about a second
on a laptop CPU for one picture). Its edges are soft and it can miss thin
parts; ISNet (`isnet-general-use`, Apache-2.0, 176 MB) or BiRefNet (MIT) cut
better and are the obvious next models. Adding one is a new `Model` variant
(URL, checksum, size, input side, normalisation); the API doesn't change.

## Weights

Nothing is bundled: the `.deb` holds only the binary and its `.desktop`. The weights download
on first use into `<cache>/zyme/matte/u2netp.onnx` (`~/.cache` on Linux,
`~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows) with a one-line
message, through a part-file that's renamed in only once its SHA-256
matches. A cached file is checked on every start, and one that doesn't match
is downloaded again. With no network and no cached weights, the run fails
with a message saying to connect once.

## Runtime

On the CPU, on [ONNX Runtime](https://onnxruntime.ai) (MIT) alone, through
the suite's `zyme-onnx` crate and the [`ort`](https://crates.io/crates/ort)
crate with `load-dynamic`: its library is opened at run time from
`ORT_DYLIB_PATH`, else `libonnxruntime.so.1`, which `zyme-onnxruntime`
installs (the package depends on it), and nothing is fetched at build time,
so the workspace builds with no runtime. Where the library can't be loaded,
the cutout can't run and says so (`Error::Unavailable`; `--run` exits 1).
Until [459] the same binary fell back to [`tract`](https://github.com/sonos/tract),
about 2.8× slower at 2400 × 3000 (`apps/matte.md` §7). GPU isn't used.

To measure it: `cargo run --release -p zyme-matte --example bench --
<u2netp.onnx> [width] [height] [threads]`.

## Tests

`cargo test -p zyme-matte` runs offline: the cut and trim at an edge, the
names, the folder walk, `--run -`'s stdin, `.zyme` flattening, the download
(once, cache reused, offline error, checksum mismatch, damaged cache)
against a local server, and the window's review and export with a stand-in
mask and no window (`src/review/tests.rs`), and a missing runtime said in
words (`src/subject.rs`). The model's own tests need the real weights, the
network the first time, and ONNX Runtime's library:

```sh
ORT_DYLIB_PATH=<libonnxruntime.so.1.x> cargo test -p zyme-matte --release -- --ignored
```
