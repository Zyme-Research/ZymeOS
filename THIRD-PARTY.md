# Third-party notices

ZymeOS's own code is **GPL-3.0-or-later** (see `LICENSE`). This file lists
what the repository bundles that is not the project's own work, with its
source, author and licence, and points at the licence text beside each where
one exists. Rust crate dependencies are not listed here: `cargo deny check
licenses` holds them to an allow-list, and `Cargo.lock` names them.

Where a source rests on the author's word and not on a record kept at the
time, the entry says so.

## Made for the project (GPL-3.0-or-later)

These are the author's own work and are covered by the GPL like the code:

- the SVG icons under `crates/zyme-app/ui/icons/`;
- the Zyme logo and its copies (`crates/zyme-shell/ui/assets/`, the
  installer's `branding/zyme/` and the Plymouth splash frames in
  `build/meta/zyme-splash/`), with the logo's source picture at the
  repository's root, `zymeOS_logo_only.png`;
- the README's screenshot (`screenshots/desktop.png`), taken from a running ZymeOS;
- the brush stamps under `crates/zyme-brushes/brushes/`;
- the test sheets (`crates/zyme-app/fixtures/`, `crates/zyme-upscaler/tests/`,
  `crates/zyme-gallery/testdata/`);
- Deck's flip sound (`crates/zyme-deck/sounds/cardflip.mp3`), its card plates
  `01.png` to `08.png` (`crates/zyme-deck/plates/`) and its 29 card faces
  (`crates/zyme-deck/faces/`). The sound and plates were first made for Zyme
  Draw, the author's earlier JavaScript version.

The author confirmed on 15 December 2026 that the brush stamps, the test
sheets and Deck's sound, plates and faces are their own; no earlier record of
it was kept.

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

Zyme Lite's models are not in the repository or in any package. The app
fetches them at first use from a release of this repository, where they stay
under their sources' licences, not the GPL:

| Asset | Source | Licence |
|---|---|---|
| The UNet, the VAE encoder (both converted to ONNX), the text encoder and the tokenizer's two files | Stable Diffusion 1.5, Robin Rombach, Patrick Esser and contributors; Hugging Face `stable-diffusion-v1-5/stable-diffusion-v1-5` | CreativeML Open RAIL-M, with use restrictions (its paragraph 5 and Attachment A) |
| The LCM LoRA, fused into the UNet | Hugging Face `latent-consistency/lcm-lora-sdv1-5` | CreativeML Open RAIL++-M, with the same use restrictions; the model card names the licence without its text, so the text carried is the one published with SDXL |
| The decoder (converted to ONNX) | TAESD, `madebyollin/taesd` | MIT |

The three texts are in `blendbench/tools/onnx_release/`, in the app's window
before a download, and among the release's assets beside `NOTES.md`, which
gives the pinned revisions, says what was changed and repeats the use
restrictions.

ONNX Runtime (`zyme-onnxruntime`, fetched at build time from the PyPI wheel)
is Microsoft's, under the MIT licence; the package installs its `LICENSE` as
`/usr/share/doc/zyme-onnxruntime/copyright` and its `ThirdPartyNotices.txt`
beside it.

## Textures

| Asset | Where | Source | Licence |
|---|---|---|---|
| `Planks034B` (colour, normal, roughness, ambient occlusion) | `crates/zyme-gallery/textures/Planks034B/` | ambientCG, by the author's account (15 December 2026) and by the files' names; the download page and date were not recorded | CC0-1.0 |
| `Plaster002` (colour, normal, roughness) | `crates/zyme-gallery/textures/Plaster002/` | ambientCG, on the same footing | CC0-1.0 |

## Video

The intro video's music, voice and archive film (`screenshots/zymeos-intro.mp4`)
are listed with their sources and licences in `CREDITS.md`.

## Shell

The issue names `crates/zyme-shell/ui/assets/wallpaper.png`. That file is not
in the repository at the time of writing (the shell's assets are the Zyme logo
copies, covered above). If a wallpaper is added, list its source here.

## Bootloader

`build/live/config/bootloaders/isolinux/isolinux.bin` and `ldlinux.c32` are
symbolic links, to `/usr/lib/ISOLINUX/isolinux.bin` and
`/usr/lib/syslinux/modules/bios/ldlinux.c32`: the repository holds no
bootloader binary. When the ISO is built they resolve inside the Debian trixie
container to the files of Debian's `isolinux` and `syslinux-common` packages
(SYSLINUX, GPL-2.0-or-later), which the ISO then carries.

## Debian packages

`cargo deb` generates `/usr/share/doc/<package>/copyright` from each crate's
`license` and `authors` fields. The no-code packages under `build/meta/` ship
a DEP-5 `copyright` file of their own.
