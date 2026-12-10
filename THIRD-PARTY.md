# Third-party notices

Zyme OS's own code is **GPL-3.0-or-later** (see `LICENSE`). This file lists
what the repository bundles that is not the project's own work, with its
source, author and licence, and points at the licence text beside each where
one exists. Rust crate dependencies are not listed here: `cargo deny check
licenses` holds them to an allow-list, and `Cargo.lock` names them.

Anything marked **Source unknown** has no provenance recorded in the
repository. It is listed so the author can supply the source and licence, or
replace or remove the asset. Nothing below is guessed.

## Drawn for the project (GPL-3.0-or-later)

The SVG icons under `crates/zyme-app/ui/icons/`, the Zyme logo and its
copies (`crates/zyme-shell/ui/assets/`, the installer's `branding/zyme/` and
the Plymouth splash frames in `build/meta/zyme-splash/`), the brush stamps
under `crates/zyme-brushes/brushes/` and the test sheets
(`crates/zyme-app/fixtures/`, `crates/zyme-upscaler/tests/`,
`crates/zyme-gallery/testdata/`) are the project's own and are covered by the
GPL like the code.

## Fonts

| Font | Where | Author | Licence | Licence text |
|---|---|---|---|---|
| Inter | `crates/zyme-app/ui/fonts/` | The Inter Project Authors (rsms) | OFL-1.1 | `Inter-OFL.txt` beside it |
| JetBrains Mono | `crates/zyme-app/ui/fonts/` | The JetBrains Mono Project Authors | OFL-1.1 | `JetBrainsMono-OFL.txt` beside it |
| Cinzel Bold | `crates/zyme-deck/fonts/mtg/title/` | The Cinzel Project Authors | OFL-1.1 | `Cinzel-OFL.txt` beside it |
| EB Garamond | `crates/zyme-deck/fonts/mtg/body/` | The EB Garamond Project Authors | OFL-1.1 | `EBGaramond-OFL.txt` beside it |
| Cabin Bold | `crates/zyme-deck/fonts/pk/title/` | The Cabin Project Authors | OFL-1.1 | `Cabin-OFL.txt` beside it |
| Hind | `crates/zyme-deck/fonts/pk/body/` | Indian Type Foundry | OFL-1.1 | `Hind-OFL.txt` beside it |
| Jost | `crates/zyme-deck/fonts/pk/body/` | The Jost Project Authors | OFL-1.1 | `Jost-OFL.txt` beside it |
| M PLUS Rounded 1c Bold | `crates/zyme-deck/fonts/jp/title/` | The M+ FONTS Project Authors | OFL-1.1 | `MPLUSRounded1c-OFL.txt` beside it |
| Kosugi Regular | `crates/zyme-deck/fonts/jp/body/` | See the licence text | Apache-2.0 | `Kosugi-LICENSE.txt` beside it |

The Deck package installs the Deck fonts' licence texts under
`/usr/share/doc/zyme-deck/fonts/`.

## Models

| Asset | Where | Source | Licence |
|---|---|---|---|
| `realesr-general-x4v3.onnx`, `realesr-general-wdn-x4v3.onnx` (Real-ESRGAN weights converted from `.pth` to ONNX) | `crates/zyme-upscaler/models/` | xinntao/Real-ESRGAN v0.2.5.0, Xintao Wang et al.; exact files, hashes and conversion in `manifest.json` | BSD-3-Clause, `LICENSE-Real-ESRGAN` beside them |

ONNX Runtime (`zyme-onnxruntime`, fetched at build time from the PyPI wheel)
is Microsoft's, under the MIT licence; the package installs its `LICENSE` as
`/usr/share/doc/zyme-onnxruntime/copyright` and its `ThirdPartyNotices.txt`
beside it.

## Textures

| Asset | Where | Source | Licence |
|---|---|---|---|
| `Planks034B` (colour, normal, roughness, ambient occlusion) | `crates/zyme-gallery/textures/Planks034B/` | ambientCG naming; **unconfirmed**, the download page and date are not recorded | CC0 if confirmed |
| `Plaster002` (colour, normal, roughness) | `crates/zyme-gallery/textures/Plaster002/` | ambientCG naming; **unconfirmed**, the download page and date are not recorded | CC0 if confirmed |

## Deck: sound, plates and faces

| Asset | Where | Source | Licence |
|---|---|---|---|
| `cardflip.mp3` | `crates/zyme-deck/sounds/` | Copied unchanged from Zyme Draw. **Source unknown: the author to supply, or replace** | Unknown |
| Card plates `01.png` to `08.png` | `crates/zyme-deck/plates/` | Copied unchanged from Zyme Draw. **Source unknown: the author to supply, or replace** | Unknown |
| Card faces (29 images) | `crates/zyme-deck/faces/` | **Source unknown: the author to supply, or replace** | Unknown |

Issue #874 (the plates' likeness to published card games) was closed as not
planned, so the author's word on provenance is the only record.

## Shell

The issue names `crates/zyme-shell/ui/assets/wallpaper.png`. That file is not
in the repository at the time of writing (the shell's assets are the Zyme logo
copies, covered above). If a wallpaper is added, list its source here.

## Bootloader

`build/live/config/bootloaders/isolinux/isolinux.bin` and `ldlinux.c32` are
SYSLINUX binaries. **Source unknown: the author to confirm where they came
from** (and so their licence, believed GPL-2.0-or-later).

## Debian packages

`cargo deb` generates `/usr/share/doc/<package>/copyright` from each crate's
`license` and `authors` fields. The no-code packages under `build/meta/` ship
a DEP-5 `copyright` file of their own.
