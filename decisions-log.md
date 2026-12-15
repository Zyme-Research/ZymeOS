# Decisions log

*Dated conclusions, newest at top. The log is history; piece files are current truth (`CONTEXT.md` §4.13). Each entry gives its tag, its reason, and where it was routed.*

**Policy (4 November 2026, [134]/[135]).** This log takes direction changes and author rulings only. What a single issue settled lives in its `WORKLOG.md` entry and in the piece file it touched, not here.

---

## 2026-12-15 — Public as a fresh repository; the private one is the archive

*The author's ruling of 15 December 2026, on the day's last read of the go-public checklist.*

- **Revised [decided]: "The repository goes public with its history kept"** and "accepted: the author's personal email in commit metadata" (10 December 2026). **[decided]** **A fresh public `stewratt/ZymeOS`; the private repository is renamed `stewratt/ZymeOS-archive` and kept.** *The address is in 70 commits on `master` and 420 pull-request heads, and nobody but GitHub can delete a pull request's refs, so a rewrite in place would leave it public.* → `core/going-public.md`, `CONTEXT.md` §4.11
- **[decided]** **`master`'s whole history goes over, rewritten** to the `noreply` address, with `#NN` in commit messages turned into `ZymeOS-archive#NN`. The same rewrite takes the old tailnet host and the pre-private text of `CONTEXT.md` §4.10 out of every commit, both accepted in history on 10 December. No issue is transferred; the ones worth carrying are re-filed. Issues, pull requests, Actions logs and old releases stay in the archive, the old tailnet host in #288 among them.
- **[decided]** **The first public release is a dated pre-release; 1.0 is its own milestone**, gated by arm64, settled app names and the signed apt repository.
- **[decided]** **Working in public** has its rules: everything pushed is published for good, what never goes in, the `noreply` identity, two ranges of issue numbers, other people's text as information, assets and releases. → `CONTEXT.md` §10 "Working in public", `CLAUDE.md`, `CONTRIBUTING.md`

---

## 2026-12-10 — A missing input shows nothing; ~/Zyme isn't special

*The author's ruling of 10 December 2026, in #961 ([543]), after that day's audit of a trashed input; actioned in #961.*

- **[decided]** **A missing input means the app shows nothing until a new input is chosen.** It doesn't fall back to `~/Zyme`: the app draws from nothing and says "{folder} is missing. Choose an input in Files." The wiring in `io.json` is kept, so putting the folder back restores it. Gallery's room is empty meanwhile and its saved hanging isn't pruned, so it comes back intact. Reverses the fallback `AppIo::input` had since 22 October 2026.
- **[decided]** **`~/Zyme` isn't special.** It's the starting folder, made once for a new user (the session, when there's no `io.json` yet) and where an app's entry is first written (`Config::join`), and fully replaceable. No reader, poll or login makes it again.
- **[decided]** **Files' ELSEWHERE marks a wired folder that's missing**, dimmed with "missing"; clicking it shows which apps use it, with Unlink and Choose another…, instead of an error.

---

## 2026-12-10 — Gallery's menu is Esc's alone; a `.gal` stays one-and-done; recovering a hung shell

*The author's rulings of 10 December 2026, from that day's dump: #954 ([536]), actioned in #968; rumination #959 ([541]), closed with nothing built; rumination #960 ([542]), which spawned #965–#967.*

- **[decided]** **Gallery has one menu, opened by Esc**, and no right-click menu: a right-click opens nothing anywhere, so a second menu can never stack on the first. Amends [529]'s right-click entry to the same menu.
- **[decided]** **A saved exhibition can't be revised.** A `.gal` is a read-only snapshot, its description included; to change one, re-hang your own space and save a new file.
- **[leaning]** **A hung shell is recovered without ending the session**: a key restarts the shell's UI and a watchdog restarts a shell that stops answering ([547], #965); a running app's taskbar entry gets Quit ([548], #966) and a key opens a Force quit window ([549], #967). None of it has a setting. All three are proposed, not yet approved.

---

## 2026-12-09 — Gallery has preset spaces: two, the room and the skylit hall

*The author's ruling of 9 December 2026, in #915 ([520]), amended the same day; actioned in #930 ([532]).*

- **[decided]** **Gallery gets preset spaces**, each a character you return to, not one generated afresh each time. **Each keeps its own hanging**, saved with the room and restored exactly on a switch, with no "are you sure" since nothing is lost. Pictures that arrive while another space is shown land in the piles; a picture that leaves the folder leaves a gap in every space it hung in. The space is chosen from Space ▸ and remembered. → `apps/gallery.md` §2, [532] (#930)
- **Amended the same day: two spaces, not three.** Today's room and the **skylit hall**, the geometry of the author's earlier Blender gallery (`gallery24.blend`, measured in #930; its geometry only, no bake, textures or models). *The long corridor and the tall white cube first proposed are dropped.* The wall height becomes per space (room 6 m, hall 8.5 m, its lantern about 10.8 m). → `apps/gallery.md` §2, [532] (#930)

---

## 2026-12-09 — Settings ▸ Gallery goes; Quality and Space live in Gallery's menu, which Esc opens

*The author's ruling of 9 December 2026, in #918 ([523]), actioned in #929 ([529]).*

- **Reverses [decided]: "Quality: one choice … set in the Settings app"** ([309], #529, 18 November 2026) **and "the folder … set in Settings ▸ Gallery"** ([347], #600). **[decided]** **Settings has no Gallery page.** *Gallery was the only app with a page of its own in Settings, and its folder field repeated what Files already sets for every app.* Gallery's input folder is its `io.json` entry, set from Files or Nodes like every other app's; the page had written that same entry, so an install keeps its folder. → `apps/settings.md` §1–§2, `apps/gallery.md` §2, [529] (#929)
- **[decided]** **Quality is set in Gallery's own menu** (Quality ▸), still one choice saved per machine in `settings.json`'s `gallery` area; the menu gains **Space ▸**, the one room until [532]. **Esc opens the menu** while the pointer is held and lets the pointer go; Esc again or a click outside closes it and takes the pointer back. Right-click while the pointer is free still opens it. → `apps/gallery.md` §2, [529] (#929)

---

## 2026-12-09 — The working records ship publicly; §4.10 stays private

*The author's ruling of 9 December 2026, in #878 ([499]), actioned in #922 ([526]).*

- **[decided]** **Everything ships as it is**, as part of building in the open: the worklogs, this log, the piece files, `blendbench/` and `archive/` stay in the public tree. Two things are tidied first.
- **[decided]** **`CONTEXT.md` §4.10 "Sustainability" is private.** Its text lives in the author's `WHY-LEDGER.md`; §4.10 holds one line, and §4.11 onwards keep their numbers.
- **[decided]** **The private `stewratt/zymeDraw` and `stewratt/zymeGallery` links stay**, each marked at its first mention per file: "(the author's earlier JavaScript version; private)". `WORKLOG.md` is history and is not edited. → `CONTEXT.md`, `components.md`, `apps/`, `core/app-feel.md`

---

## 2026-12-09 — One thin desktop icon set in both looks; Print gets its icon

*The author's ruling of 9 December 2026, in #914 ([519]), with #913 ([518]) folded in. Paper, *ZymeOS Desktop Design*, "Icons — Print, three drafts [518]".*

- **Revises [decided]: "Original's desktop icons are lighter 2px outlines; Tight bevel keeps Plain"** ([512], #896, 8 December 2026) **and "The desktop's icons are Plain too"** ([477], #867, 4 December 2026). **[decided]** **The icons are two full sets, the same drawings at two weights: the small set (the Plain icons) for menus, the start menu, the taskbar and tool bars, and a thin desktop set for the desktop, one set in both looks.** Each desktop icon is its Plain drawing at twice the coordinates on a 48-unit viewbox with the same 2px stroke, outline only, round ends and joins, on whole units. It covers the folder (Files' launcher too), the Trash, the Trash full and every app icon, so a pinned app ([511]) draws thin too; an app with no icon keeps its glyph. Cut B retires. *Thin icons look much better on the desktop than thick ones, in Tight bevel too.* → `core/shell.md` §7, [519] (#914)
- **[decided]** **Print's icon is draft A, the front view**, in both weights; Print no longer shows its glyph. → `core/shell.md` §2, [519] (#914, from #913)

---

## 2026-12-08 — Original's desktop icons are lighter 2px outlines; Tight bevel keeps Plain

*The author's rulings of 7 and 8 December 2026, in #894 ([510]) and #896 ([512]). Paper, "Icons — Original desktop (draft)", cut B.*

- **Partly revises [decided]: "The desktop's icons are Plain too"** ([477], #867, 4 December 2026: the Plain drawings in both looks). **[decided]** **Under Original (and a custom theme) the desktop's folder, Files' launcher and the Trash, empty and full, are 2px outlines at 48px: outline only, round ends and joins, the folder's corners at a 2px radius (cut B).** Tight bevel keeps the Plain drawings, and the small Plain icons elsewhere don't change. Chosen from three cuts on Paper without a booted trial, so no switch between cuts was built. → `core/shell.md` §7, [512] (#896)

---

## 2026-12-07 — Impress: the host picks the canvas's shape, landscape 4:3 by default

*The author's ruling of 7 December 2026, in #892 ([508]).*

- **Revised [decided]: "One square for everyone, 2000 × 2000"** ([279], `apps/impress.md` §3). **[decided]** **The host picks the canvas's shape for a round: landscape 4:3 (2000 × 1500, the default), portrait (1500 × 2000) or square (2000 × 2000)**, the same for every player, sent with the deal. The long side stays 2000 px, Z's default canvas's. *Most pictures people bring, and most screens they're shown on, aren't square.* → `apps/impress.md`, [508] (#892); the results fitted to pictures that aren't square → [509].

---

## 2026-12-07 — Pull's server is public: an R2 bucket at pull.zymeresearch.com

*The author's ruling of 6–7 December 2026, getting the repository ready to be made public.*

- **Revised [decided]: "The favourites funnel on the zymebox is the one server for now"** (a stand-in for a server to come). **[decided]** **Pull's default server is `https://pull.zymeresearch.com/favorites/`**, a Cloudflare R2 bucket behind the author's domain. *The stand-in was a host on the author's tailnet: nobody else could reach it, and it named the tailnet in a repo about to be public.* → `apps/settings.md`, [492] (#871)
- **[decided]** **The public pictures are published from the recursion server by hand**, named by the hash of their metadata-stripped bytes and tagged afresh with their parents' public names, so no run or file name of the author's leaves the server. The saved pictures go up first, in one flat folder.
- **[leaning]** **The whole pool follows in 256 folders by name prefix**, once Pull reads that shape ([505], #889).

---

## 2026-12-04 — The desktop's icons are Plain too; the Files launcher is a plain folder

*The author's ruling of 4 December 2026, after seeing the Plain icons in the live ISO: Original's launcher still held "Fi" and Tight bevel's still carried Pebble's mark. Paper, "Icons — 03 Desktop".*

- **Revised [decided]** ([366], 21 November 2026): **The desktop's folder and Trash are the Plain set's, in both looks**, as the apps' and tools' icons are. Original's hairline folder and bin, and Pebble's seamed drawings, go.
- **[decided]** **The Files launcher is the plain folder**, no glyph and no mark. *Files' own icon is a folder, so a folder with Files on it said one thing twice.* Its name, its place first on the desktop and its menu (Open, no Move to Trash) set it apart. The author weighed a solid folder and a folder with contents lines and chose the plain one.
- **[decided]** **The installer has an icon:** an arrow into a drive (`installer`), where its glyph `In` was.

---

## 2026-12-04 — One icon set, Plain, in both looks

*The author's ruling of 4 December 2026, from the Plain icon set's design session (Paper, "Icons — Plain (locked)").*

- **Revised [decided]: "Icons are part of the Tight bevel look; type glyphs remain the Original look's"** (20 November 2026, [354]). **[decided]** **Both looks draw the same icons, the Plain set:** the taskbar, the start menu and Z's and Promise's tool tiles show an app's or a tool's icon under Original too, and the glyph only where there is no icon. *The Pebble set read as the logo's contour more than as what each app does; a plain, legible set has no reason to belong to one look.* → `core/tight-bevel.md` §3.4
- **[decided]** **The Plain set replaces Pebble:** 20 app icons (Lite and the Upscaler included) and 9 tool icons, on a 24-unit grid with a 2-unit round stroke, one ink, no cut-outs. The logo stays on the start key and the corner mark. The desktop's folder, launcher and Trash stay as they are for now.
- **Left open:** soft or pixel-snapped edges at 20px.

---

## 2026-12-04 — Brush designer is Brushes

*The author's ruling of 4 December 2026, made during the Plain icon set's design session.*

- **[decided]** **Brush designer is Brushes:** `zyme-brushes`, slug `brushes`, `Super+B`. It is a full rename under the rule of 16 November 2026 (crate, binary, package and slug together). The package Replaces and Conflicts `zyme-brush-designer`, as Nodes did `zyme-connections`. The default output is now `~/Brushes`. An `io.json` entry or a `wayfire.ini` bind under the old slug is left as it was; pre-1.0, nothing migrates it. Dated entries below keep the old name.

---

## 2026-12-01 — Z and Promise: Warp, Smudge and Noise become Gwarp, Smieer and Dust, on G, S and D

*The author's ruling of 30 November 2026, from #812 ([460])'s side-by-side list, and of 1 December 2026 on the D key, on #822. Carried out by [470] (#822). Amends the [decided] tool names and keys in `apps/z.md`, `apps/promise.md` and `core/app-feel.md` §3.4, and [153]'s D.*

- **[decided]** **In Z and Promise, Warp is Gwarp (`G`), Smudge is Smieer (`S`) and Noise is Dust (`D`)**: Deck's names, everywhere a person reads them (tool bar, options bar, menus, the Keys sheet, Settings' tool list, the status strip, new adjustment layers' names, docs pages). *"There are no users, so there are no habits": the keys follow the names.* W and N are free. Nothing else is renamed; Soften stays Deck's alone.
- **[decided]** **D is Dust everywhere in Z, on a mask or off it;** the mask Brush's reset to black over white moves from D to **Shift + D**.
- **[decided]** **Only what's shown changes.** Identifiers, crate and module names, menu ids, saved settings (`z.json`, `promise.json`) and the `.zyme` format keep `warp`, `smudge` and `noise`, so a file or setting saved before reads exactly as it did. The plain word is said once, in its docs page's first line. *Amended by the author on 1 December 2026, after trying the ISO ([473], #847): the hover tip had carried it in brackets ("Gwarp (warp) — G"), which read as non-committal; a tip is the name and its key, "Gwarp — G", in Z, Promise and Impress. "People will figure it out."*

---

## 2026-11-30 — Every AI tool on ONNX Runtime alone; `tract` and candle leave

*The author's ruling of 30 November 2026: "let's plan on moving everything to the ONNX runtime." Carried out by [459] (#803), once [455] (#804) measured Matte's cutout on both engines (1.04 s on `tract`, 0.38 s on ONNX Runtime at 2400 × 3000, the same mask).*

- **[decided]** **Every AI tool in the suite runs its models on ONNX Runtime alone:** Zyme Lite, the Upscaler, and Matte's cutout (in Matte, Z, Promise and Deck), with Deeper's restore through the Upscaler's library. `tract` and candle leave the workspace with their `--engine` choices, fallbacks and comparison tests. *This amends the ruling of 24 November 2026 ("candle stays beside `ort` in Zyme Lite", "Matte runs on `tract`") and that of 27 November 2026 ("`tract` stays in the binary as the fallback" for the Upscaler).* *Why: on Zyme OS the library is always there once the apps depend on it; ONNX Runtime was 2.1–3.2× quicker than `tract` on the Upscaler's model and about 3× quicker than candle on Zyme Lite's; two engines meant two code paths, a test comparing them and `tract`'s square power-of-two workaround; both were heavy to compile.* → `apps/lite.md` §2, `apps/upscaler.md` §2, `apps/matte.md` §2, `apps/deck.md` §2
- **[decided]** **Every package that runs a model depends on `zyme-onnxruntime`** (`zyme-lite`, `zyme-upscaler`, `zyme-matte`, `zyme-z`, `zyme-promise`, `zyme-deck`), not recommends it. Where the library can't be loaded a tool stays in the suite and says plainly that it can't run here and why (principle 10); a headless `--run` exits 1 with the same words.
- **[decided]** **One shared crate, `zyme-onnx`,** finds the library (`ORT_DYLIB_PATH`, then `libonnxruntime.so.1`, then `libonnxruntime.so`), holds the minimum version (1.17), the thread count's default and the session's setup, for all three.
- What stays: amd64 only; nothing is downloaded that wasn't before. ONNX Runtime has official builds for arm64 Linux, macOS and Windows, so those targets need the library packaged when they return, not a second engine.

---

## 2026-11-30 — Modes: 1.0 ships Floating only

*The author's ruling of 30 November 2026, from the talk on #742 ([421]). Carried out by [466] (#818). Amends [355] (#608), which made Floating and Tiled both offered.*

- **[decided]** **1.0 ships Floating only.** Tiled is hidden, not removed: its code and tests stay, behind one switch, `"offer_tiled": true` in `settings.json`'s `"mode"` area, off by default. Off, Settings and Hello offer no choice of mode, the generated Wayfire config carries no `[simple-tile]` binds, and a saved Tiled starts Floating with the saved word left alone. *Tiled is not yet seen in a running session, and one well-made mode is a smaller 1.0 to stand behind.* → `apps/settings.md` (the `"mode"` area), `apps/hello.md` §2
- **[leaning]** Tiled returns after 1.0; #654 ([374]), #566 ([325]) and #539 ([311]) wait for it.

---

## 2026-11-30 — Updates: a signed apt repository, releases only, asked for by hand

*The author's rulings of 30 November 2026, from the talk on #740 ([419]). To be carried out by [462] (#814), [463] (#815) and [464] (#816).*

- **[decided]** **An installed Zyme OS gets new versions from a signed public apt repository on GitHub Pages**, its key and source shipped in the ISO. *Debian's own route; no server to keep.* → `core/distro.md`
- **[decided]** **1.0 users get releases only**, never every merge; the author signs and publishes by hand, and the key is never in CI.
- **[decided]** **One update brings Zyme's packages and Debian's together**, and **nothing checks by itself**: no timer, no notice. *A quiet OS that works offline.*
- **[decided]** **The control is an Updates page in Settings**, with a documented `zyme-update` command behind it, run without a password through a sudoers rule for that one command. *One person per machine.* Hello only points to it.
- What stays: a new Debian release comes as a new ISO.

---

## 2026-11-30 — Hello: no guided tour in 1.0

*The author's ruling of 30 November 2026, settling the tour slot of [341] (#589) from [420] (#741). Carried out by [465] (#817).*

- **[decided]** **1.0 has no guided tour.** Hello's welcome ends on the Pull step, and that last page points to Docs with one line and a button. A tour may return after 1.0. *This drops the "slot for a simple tutorial" of the ruling of 19 November 2026.* → `apps/hello.md` §2
- **[decided]** **Nothing more is owed on Hello for 1.0.**

---

## 2026-11-30 — Deck: Lift is parked

*The author's ruling of 30 November 2026: Lift stops working after its box is drawn in a booted session, and isn't interesting enough to keep. Carried out by [453] (#807).*

- **[decided]** **Lift is parked:** out of the pool, the deck builder and every session; a saved deck naming it loads with it dropped. Its code, face and tests stay in the crate (`card::lift`, `cards::PARKED`); the drag-after-box bug is not fixed. *This reverses Lift's place in [332] and, for Lift only, the ruling of 19 November 2026 that every light Zyme Draw card comes in.* → `apps/deck.md` §2, §3, §4

---

## 2026-11-29 — Deck: the rest of Zyme Draw comes over, and three calls taken on the assistant's recommendation

*The author's direction of 29 November 2026, after the Deck run of 28 November (PR #781): "finish off the remaining deck tasks and take recommended actions for all … all opinions are already set in zyme draw, port over to deck as faithfully as possible … without radically altering the structure of our existing app/os to accommodate. Close as possible fit to the original concept, while conforming to our new designs and structures." The calls below were the assistant's recommendations, taken on that word.*

- **[decided]** **The `.zyme` format's optional layer `filter` stands** ([433]): hue-rotate, saturate, brightness and contrast on the CSS maths; old files read and write as before, the version stays 1. → `core/file-format.md`
- **[decided]** **Deeper comes into Deck on the Upscaler's ONNX Runtime engine** ([333], #577), no longer an experiment through `tract`. *This amends the ruling of 19 November 2026 that nothing needing the ONNX runtime comes into Deck, for Deeper only: since the ruling of 27 November below the runtime is in the suite and the ISO.* Splatt and the Transfers stay out. → `apps/deck.md` §2
- **[decided]** **The PR check's test job may run 90 minutes** (it was 60): a cold build of the workspace takes about 48 of them. → `.github/workflows/check.yml`
- What stays: Deck's kept differences from Zyme Draw (undo reaching moves and sliders, a draw that doesn't repeat, the suite's colour picker, Docs as the guide), a web input folder out of 1.0 (#758), and Bruise's brush in Z unbuilt (#786, proposed).

---

## 2026-11-27 — the Upscaler runs on ONNX Runtime by default, tract as the fallback

*The author's ruling of 27 November 2026, after using Zyme Lite on ONNX Runtime on a laptop: "everything's working with the ONNX runtime, and that's the way to go … the upscaler's default should also run on the ONNX runtime." Settles the "the Upscaler's default is the author's to rule after [407]" of the ruling of 24 November below. Carried out by [415] (#730).*

- **[decided]** **The Upscaler's default engine is ONNX Runtime,** from the suite's shared `zyme-onnxruntime`, in the library and in `zyme-upscaler --run`. *2.1–3.2× quicker than `tract` on its model in [407]'s measurement, the pictures within 1 in 255; [407]'s reason to hold back, a 29 MB library in the `.deb`, went when [409] put that library in the ISO for Zyme Lite, so the Upscaler shares it at no extra size.* → `apps/upscaler.md` §2, §6; [415]
- **[decided]** **`tract` stays in the binary as the fallback:** when ONNX Runtime's library can't be loaded, the Upscaler runs on `tract` and says so; nothing is downloaded, so no one is asked. `--engine ort|tract` chooses one outright. → `apps/upscaler.md` §2
- What stays: Matte runs on `tract`, not moved by this ruling.

---

## 2026-11-25 — Zyme Lite's ONNX engine files are hosted as GitHub release assets

*The author's direction of 25 November 2026, written into #718 and carried out by [410]. Settles the **[open]** "where Zyme Lite's ONNX export is hosted" of the ruling of 24 November below, and replaces the plan to host it on Hugging Face.*

- **[decided]** **The files Zyme Lite's ONNX Runtime engine reads are hosted as the assets of a GitHub release of this repo, beside the ISO, and `zyme-lite` fetches them at a pinned tag and pinned SHA-256s.** They are attached once, to the next ISO release (the first whose `zyme-lite` fetches them); later releases keep pointing at that release's tag until the export changes, and the files are not attached again to every ISO. *One place for the ISO and its models, one service fewer; the export is SD 1.5 with the LCM LoRA fused plus TAESD's decoder, converted, not a new model, and is hosted only because nobody else publishes the combination.* → `apps/lite.md` §2, §3; [410]
- **[decided]** **A mirror on the author's server, and Hugging Face, are both left for later.**
- What stays: **[open]** the licence (`apps/lite.md` §4). While the repo is private the release reaches only the author; the day it goes public SD 1.5's weights are redistributed, so the licence is read before then. GitHub refuses an asset of 2 GiB or more, so the UNet's 3.44 GB of weights go up in two parts.

---

## 2026-11-24 — ONNX Runtime is the suite's shared runtime for its heavier models

*The author's ruling of 24 November 2026, after [405]'s desktop measurement (#709, #714: Zyme Lite on ONNX Runtime at 0.97× PyTorch's time a picture, candle at 2.9×) and [407]'s (#712: the Upscaler's model 2.1–3.2× faster on ONNX Runtime than on `tract`). Carried out first by [409] (#715).*

- **[decided]** **ONNX Runtime is the suite's shared runtime for its heavier models, shipped as one package (`zyme-onnxruntime`) in the ISO that every app needing it depends on.** An app never downloads the runtime at first open. *One copy for every app, no network needed for an app whose model is small, updates through apt, and no executable code fetched at run time.* → `apps/lite.md` §2, [409]
- **[decided]** **A small model ships in its app's package; a large one is fetched by the app at first open, at pinned hashes, into its own folder.** Zyme Lite's are fetched; the Upscaler's ships. **[open]** where the line falls, and where Zyme Lite's ONNX export is hosted.
- What stays: Matte runs on `tract` and is not moved by this ruling; each app's engine is still chosen by measurement (the Upscaler's default is the author's to rule after [407]); candle stays beside `ort` in Zyme Lite (`apps/lite.md` §2).

---

## 2026-11-23 — one suite, no core and extras

*The author's ruling of 23 November 2026, from the discussion on #696, carried out by [402] (#697). Replaces the [decided] item "Two tiers: a lightweight core and optional extras" (13 October 2026, `CONTEXT.md` §4.2) and principle 10's "the core runs on cheap hardware"; the open questions on how extras are offered at first install and which tier Deck belongs to go with it. #314 (the Extras shelf) is the author's to close.*

- **[decided]** **Zyme OS has no two tiers. There is one suite of tools, `zyme-desktop`, built to suit most machines,** and Hello's compatibility check at first boot ([308]) tells each person what will and won't run on theirs. An app a machine can't run stays in the suite and says so; an app that finds the hardware lacking turns the feature off rather than failing. No third-party apps (Blender) ship in it. *The apps once thought heavy turned out not to be, especially once optimised: Matte's on-device model, and the CPU blend benchmarked for #696 (two pictures blended 50/50, then SD 1.5 with an LCM LoRA as image-to-image at 512×512, about 10 s a picture and a 5.4 GB peak on a Surface Laptop 3), which is to become Zyme Lite, in the suite, CPU first.* → `CONTEXT.md` §2 (principle 10), §4.2, §4.7, §8; `core/distro.md`; `components.md` (the Extras and Extras shelf rows removed); `apps/hello.md`, `apps/gallery.md`
- **[decided]** **Nothing in the suite requires CUDA; an app may use a GPU where one exists.** Generation of the size #696 measured runs on a CPU; the recursion server's own generation still needs a GPU, and anything needing a real GPU still lives on a paired server. → `CONTEXT.md` §4.2, §4.7
- What stays: **[open]** a resource budget, now for the suite.

---

## 2026-11-23 — dynamics belong to the brush

*The author's ruling of 23 November 2026, carried out by [398] (#689). Replaces two [decided] lines of `core/brush-format.md` §2 (13 October 2026): "How brushes are used differs across apps … Nothing in the format describes them" and "No usage hints". Replaces [286]'s each tool's spacing, flow and dynamics kept in the app's settings file.*

- **[decided]** **A brush carries a preset of its dynamics:** its spacing, flow and each dynamic, in the `.zb`'s own `dynamics.json` (`zyme_brush::Preset`, versioned on its own), never a size. A brush without one is valid and reads as the plain defaults. *Spacing, flow, turn, size and scatter were designed with no memory of which brush they belong to, so a brush made to be laid loose and turned came out as a plain stroke in every app until set by hand, every time.* → `core/brush-format.md`
- **[decided]** **Choosing a brush in Z or Promise (any app on `zyme-canvas`'s tips) sets the tool to its preset; a change in the panel is that brush's for the session only,** still there after another brush and back, forgotten at quit, and put back by Back to preset. **Nothing an app does writes to the `.zb`.** The app keeps only which tip each tool has. Authoring a preset is the brush designer's ([399]). → `core/canvas.md`, `apps/z.md`, `apps/promise.md`
- What stays: **a brush is still a mask**, an app may ignore the preset, and what a brush *does* (erase, reveal, blur) is still each tool's.

---

## 2026-11-23 — the taskbar shows one cell for each window; Move does nothing without handles

*Two author rulings of 23 November 2026, from a booted session. [391] (#678) replaces the 13 October 2026 line "One cell per app" and [307]'s single shared cell for a pinned app's further windows. [385] (#672) extends [129] (#212).*

- **[decided]** **Every window gets its own taskbar cell,** and a click raises that cell's own window. An app's cells sit together in the order its windows opened; a pinned app's pin is its oldest window and each further window gets a cell after it; the hover tag shows the window's title. *Two Terminal windows shared one cell, and a click picked one with no way to tell which.* → `core/shell.md`
- **[decided]** **With Move and no layer's handles showing, a click or a drag changes nothing.** Handles show on a double-click on a layer. The rule is `zyme-canvas`'s own, with no per-app switch (`picks` is gone), so Z, Promise, Deck and Impress all follow it. *Move is also the tool in hand when nothing is happening, so with nothing selected it must do nothing.* → `core/canvas.md`

---

## 2026-11-22 — Gallery keeps its own window and draws the desktop's look itself

*The author's issue [383] (#663), on the ruling of 21 November 2026 that performance comes before matched chrome unless a way exists that isn't a trade-off. Replaces the route of [364] (#629, Gallery into Slint) and the experiment [370] (#647); #629, #645 and #650 are left for the author to close.*

- **[decided]** **Gallery stays its own winit window with its own wgpu renderer and device choice** (Vulkan or OpenGL, `WGPU_BACKEND` honoured), with nothing of Slint between the room and the screen. *[370] found Slint's wgpu renderer Vulkan-only, so in the VM (virgl, OpenGL only) the room fell to the CPU; [364] found Slint on Qt can't hold the pointer for mouse-look.* It adds no exception to the portability rule: Gallery already was one. → `apps/gallery.md`
- **[decided]** **It takes the look by drawing it:** `AppWindow`'s frame and title bar in both looks, its menus' look and the design system's type (Inter and JetBrains Mono, the bitmap face gone), in its own overlay, following the look, the theme and OWN TITLE BARS as the apps do; Wayfire draws no bar on it (`title_bars::KEEP_WAYFIRES` is empty). *The frame's shapes now exist twice, in `zyme-app` and in Gallery: the known cost of this route, caught by a test that holds Gallery's frame to `AppWindow`'s.* → `core/title-bar.md`, `core/tight-bevel.md`
- **[decided]** `core/tight-bevel.md`'s "Gallery is outside it" becomes "Gallery is inside it, drawing it itself"; the places a look has to be drawn are listed there ("Where a look lives"). *The rule behind it: an app that draws 3D at frame rate keeps its own renderer, and takes the look by drawing it itself or by sitting inside a Slint window only where that was measured and accepted (Orb, [363]).*

---

## 2026-11-21 — Foundry comes into Deck, as Zyme Draw's own arrangement

*Settled with the author on 21 November 2026 from [359] (#612), the rumination [348] (#601) having reversed "Foundry and the Plinth stay with the JS app". Carried out from [367] (#633) on, with [368] and [369] to follow.*

- **[decided]** **Foundry, Zyme Draw's card maker, is built inside Deck**, as it is inside Zyme Draw: one binary, one start menu entry and one icon, its door on the opening page beside Begin session, both past the same check of the folders, and back to that page by "← setup". A session and a cast never cross, and the deck chosen isn't passed to Foundry. → `apps/deck.md` §2, §4
- **[decided]** **Zyme Draw's code is the source; where `card_maker.md` and the code disagree, the code wins**, and what the document only plans (procedural plates, Ghost, Stain and Deeper as graffiti, direct-to-Deck export, a Recast card, a forced-Press card, a user font folder, bleed export) isn't built. → `apps/deck.md` §4
- **[decided]** **All of it is Deck's own code:** nothing is added to `zyme-canvas`, Z or Promise for it.

---

## 2026-11-21 — Two modes: Floating and Tiled, tiling on or off, live

*The author's issue [355] (#608), settled from [340] (#588) on 20 November and amended on 21 November after [360] (#625). Replaces [78] (#121)'s tiling switch; drops [325] (#566)'s pairing of a look with each mode.*

- **[decided]** **A mode is whether windows tile, and nothing else.** Floating (the default, the session as it was) or Tiled (Wayfire's own `simple-tile` loaded), one choice in Settings ▸ Windows & keys and in Hello's welcome, both writing `settings.json`'s `mode.preset`. No second setting under it and no Custom. → `apps/settings.md`, `apps/hello.md`
- **[decided]** **Tiled, in the author's words, is the acceptance line:** an app that opens takes the most space available; a new app splits the space and the windows already open yield room to it; closing one gives its space back. → `core/distro.md`
- **[decided]** **A mode sets no key and chooses no look.** Super+Space opens the start menu in both ([360]); Super+drag in a window's middle moves it in both; every other key is the same in both, so `simple-tile`'s own keys are bound to nothing. Original or Tight bevel ([354]) is its own setting, and [325]'s pairing of a look with each mode is dropped.
- **[decided]** **A change applies at once, with no restart:** the windows already open tile or float at that moment, through Wayfire's IPC, since the plugin alone would tile only new windows. Zyme still writes no Wayfire plugin of its own. → `apps/settings.md`

---

## 2026-11-21 — Super+Space is the start menu's only key

*The author's issue [360] (#625). Reverses [216] (#363) "Super opens the start menu" and the Ctrl+Space default (13 October, below); amends [355] (#608) Modes.*

- **[decided]** **The Super key never does anything on its own.** Super is held with another key so often that a lone tap opening the start menu fired by accident whenever it was released without a second key. *Held, tapped or released, Super alone is nothing.*
- **[decided]** **The start menu's key is Super+Space, and only that, in every mode.** Ctrl+Space and the lone Super tap go, with no alternative bind; Ctrl+Space is left to apps. The key can still be moved in Settings ▸ Windows & keys like every bind, its default Super+Space. A `settings.json` that saved a start key keeps it as the person's choice. → `core/shell.md`, `core/distro.md`, `apps/settings.md`
- **[decided]** **A mode doesn't set the start menu's key.** [355] (#608) is amended to match: Floating and Tiled differ in how windows sit, not in how the menu opens. → `apps/hello.md`

---

## 2026-11-20 — Two looks: Original and Tight bevel, both shipped

*The author's issue [354] (#607), so the Tight bevel branch can merge to `master`. Restates [334]'s ruling below ("on the branch only") as the author's ruling of this issue.*

- **[decided]** **One setting, `look`, two values: Original and Tight bevel.** Kept beside the theme's colours (`settings.json`'s `theme.look`) and chosen in Settings ▸ Background & Themes, above the colours. Absent is **Original**, so a fresh install and every existing one look as `master` did. Open apps and the shell follow a change at once; only whether a window carries its own title bar waits for it to open again. → `core/tight-bevel.md`, `apps/settings.md`
- **[decided]** **Icons are part of the Tight bevel look; type glyphs remain the Original look's.** Both ship; there is no separate icon switch. Under Original "glyphs are type, not icons" (Paper principle 06) holds everywhere it did. → `core/tight-bevel.md` §3.4
- **[decided]** **Each look keeps its own title bar default:** OWN TITLE BARS is off until switched under Original ([317]) and on under Tight bevel, whose frame is the bar ([335]). → `core/title-bar.md`
- **[open]** Which look goes with which mode, and whether two is the right number: [325] (#566) and [319] (#559) stay proposed.

---

## 2026-11-19 — Tight bevel and the Pebble icons, as an experiment

*The author locked the theme in Paper on 19 November 2026 (page "Theme — Tight bevel (locked)") and asked for a branched ISO with it. Issue [334] (#579). Amends "glyphs are type, not icons" (Paper principle 06), which already carried "until the author designs the icons"; the Pebble set is those icons.*

- **[leaning]** **Tight bevel and the Pebble icons are adopted as an experiment on the integration branch `burn/2026-11-19-tight-bevel`.** Drawn icons replace the two-letter glyphs for the 17 apps and Z's 9 tools there. → `core/tight-bevel.md`
- **[decided]** **`master` keeps the flat look and "glyphs are type, not icons"** until the author rules, after seeing the ISO built from the branch. *An experiment is not a ruling; the branch can be dropped.*

---

## 2026-11-19 — Hello is the first-boot welcome

*The author's issue [341] (#589), built there; the mode it offers is [340] (#588).*

- **[decided]** **Hello opens once on first boot as a welcome:** the system theme, Floating or Tiled mode, a button to Settings ▸ Network, then where Files' Pull is, so a new person learns that pictures come from the server, and a slot for a simple tutorial. After that it is the "this machine" page it was. *Getting online and the first pull are what a new person must do to get anything from Zyme, and pulling isn't a path anyone is used to.* Routed to `apps/hello.md` §2.
- **[open]** What a mode sets, and when the stored choice starts to apply: [340].

---

## 2026-11-19 — Deck replaces desktop Zyme's Tauri migration, and the JS app retires

*The author's rulings of 19 November 2026, closing rumination [320] (#561); recorded in [327] (#571). Revises two [decided] lines in `CONTEXT.md` §4.5 and settles #107's last point, where Zyme Draw's rebuild fits.*

- **[decided]** **Desktop Zyme's Rust rebuild is Deck, and the Tauri migration is dropped.** Deck replaces both "don't refactor desktop Zyme now" and "desktop Zyme migrates from Electron to Tauri". *The rebuild is a port, not a rewrite: the feel was already in `core/app-feel.md` and half the house deck in Z's crates; and as a Slint app, Deck leaves nothing needing a webview.* → `CONTEXT.md` §4.5
- **[decided]** **The canvas is fixed at 2400 × 3000**, Zyme Draw's. **The card set is every Zyme Draw card that needs no external package or runtime:** the house deck and the light pool cards (Gwarp, Smieer, Lift, Fracture, Subliminal Etch). Nothing that needs the ONNX runtime, Python or torch; Stamp's cutout is Matte's. **Deeper is an experiment through `tract`** ([333]). → `apps/deck.md` §2
- **[decided]** **The full JS app retires once Deck is good**, Splatt, Transfer and Shattered Transfer with it; it isn't kept as the `zyme-draw` extra for them. → `apps/deck.md` §2, `components.md`

---

## 2026-11-19 — Zyme Draw's Rust rebuild starts, as Deck

*The author's ruling of 19 November 2026, after the read of 18 November (inventory in `apps/deck.md` §3). Opens rumination [320] (#561).*

- **[decided]** **The slim Rust Zyme Draw is named Deck** (`zyme-deck`). *Zyme Draw called itself Deck inside; `zyme-draw` stays the full JS app's package.*
- **[decided]** **It's a separate app on `zyme-canvas`, staged in this workspace on `experiment/320-deck`**, with the essential tools only and no heavy runtime. zymeDraw (the author's earlier JavaScript version; private) is left as it is, as the source to port from. → `apps/deck.md`, `components.md`
- **[open]** What it revises in `CONTEXT.md` §4.5 ("don't refactor desktop Zyme now"; "migrates to Tauri"), the essential set, the canvas size and the JS app's future: [320]. *Settled the same day: the entry above.*

## 2026-11-19 — The terminal is built in-house, on alacritty_terminal

*The author's issue [316] (#556), built there. Reverses `components.md`'s Terminal row, "Not built in-house" (Debian's foot with Zyme's colours, `build/meta/zyme-terminal/`).*

- **[decided]** **Zyme's terminal is its own Slint app, `zyme-terminal`,** on `AppWindow` and Slint's Qt backend like every app, so it follows the theme live, draws the Slint title bar and is the same on macOS and Windows. *foot was the main foreign window left in the image, and one that only Linux has.* It took over foot's package name, app id, start-menu entry and Super+T; foot is no longer installed.
- **[decided]** **The emulation is `alacritty_terminal`**, Alacritty's core as a library (Apache-2.0; Zed's terminal is built on it): escape codes, the grid, the history, the PTY. What Zyme writes is the front end. *The hard, well-trodden part is borrowed; the part that makes it Zyme's is ours.* Routed to `apps/terminal.md`.

---

## 2026-11-19 — Zyme's apps draw their own title bar, behind a switch

*From [315] (#555), built in [317] (#557). Reverses #216 ([142]) "one title bar for every window, drawn by Wayfire" (`core/distro.md`); supersedes [314] (#554, `zyme-decor`, a decoration plugin of our own), closed.*

- **[decided]** **A Zyme app's title bar is ordinary Slint UI, drawn by `zyme-app`'s `AppWindow`,** and Wayfire draws none on it (`[decoration] ignore_views`). *Wayfire 0.9's stock plugin can't take the desktop language (white titles, its own coloured buttons), and a plugin of our own is C++ against one compositor; a bar in the app themes live with everything else and is the same on macOS and Windows.* Wayfire's restyled bar stays for every other window: a Debian app, Calamares, and Zyme's own windows that aren't `AppWindow` (Gallery, Orb, the terminal).
- **[decided]** **It ships behind a switch, off by default** (Settings ▸ Background & Themes ▸ OWN TITLE BARS), so it can be tried on a booted ISO before it becomes the default. Off is exactly the old behaviour.
- **[decided]** **`zyme-app` carries its first C++**, a few lines calling Qt (`QWindow::startSystemResize`), because Slint's Qt backend has no resize call. The portability rule holds: the call goes through Qt, never Wayland (`CONTEXT.md` §4.5). Routed to `core/title-bar.md`.

---

## 2026-11-18 — A window stops at its minimum size

*The author's ruling of 18 November 2026, from [293] (#510), recorded in [299] (#516), which laid the rule and the shared tools. Replaces `core/app-feel.md` §3.8's line on scrolling instead of shrinking, which was Zyme Draw's only.*

- **[decided]** **Nothing in an app is ever hidden behind a window that is too small.** A window has a minimum size and can't be dragged smaller; above it, lists and pages scroll; contents never scale. *It is what macOS, Windows, GNOME and KDE all do.* The rule is every app's (`core/app-feel.md` §3.15); the apps take it one by one ([300]–[303]).

---

## 2026-11-18 — The Rust port is the Gallery; Gallery (web) and WebKitGTK go

*The author's ruling of 18 November 2026, recorded in [291] (#508), which removed the web wrap. Ends the side-by-side experiment of [282] and [283] (`apps/gallery.md`).*

- **[decided]** **The Rust port, `zyme-gallery`, is the one Gallery, and the web wrap, `zyme-gallery-web`, is removed** with its web engine (WebKitGTK) and its Node build step. *The port works well and goes ahead as the main one; the wrap showed a web-built app can join unrewritten, at 293 MB of engine in an image that ships no browser.*
- **[decided]** **Gallery (web)'s exception to the portability rule ends with it; the port's own remains** (a winit window drawn with wgpu, not Slint on Qt; `CONTEXT.md` §4.5), for this experiment only and no precedent. The rule itself is unchanged.
- Gallery stays an experiment: whether a 3D room is the way to view and rate pictures, and whether it holds on middling hardware, are still open. Routed to `apps/gallery.md`.

---

## 2026-11-17 — The social layer is Impress, and the LAN round comes first

*The author's ruling of 17 November 2026, recorded in [277] (#477), which built the round. Changes `CONTEXT.md` §4.8's build order, which was [decided].*

- **[decided]** **The LAN round comes before single-player time-attack.** A live event one to three months out is the people §4.8 was waiting for, so the shared deck, the shared clock and the stars are built first, across machines on one network. Single-player time-attack follows. *§4.8 had "single-player time-attack first, then voting once there are people".*
- **[decided]** **The game is its own app, Impress** (`zyme-impress`), built on Z's canvas architecture (`zyme-canvas`), not a mode of Z. One machine hosts and plays; the others join it over plain TCP on the local network: no internet, no server, no accounts.

---

## 2026-11-17 — A wire can be removed, leaving the app unlinked

*The author's ruling of 17 November 2026, built in [270] (#470). Answers `apps/nodes.md`'s open question on cutting a wire.*

- **[decided]** **A wire in Nodes can be removed,** and the app is then simply unlinked: no folder for that role, exactly as if none had been chosen in its settings. The app says so when the folder is needed (an input: "no input folder" on a random draw; an output: Save opens in Home). *Every app no longer needs its entry's folders; it needs to say when one is missing.*
- **[decided]** **An `io.json` entry may lack its input or its output,** and joining no longer puts a missing one back. Whether an app takes an input is its declaration (what it passes to `join`, `X-Zyme-Input`), never which fields its entry has.

---

## 2026-11-17 — Nodes is a map, and runs nothing

*The author's ruling of 17 November 2026, recorded in [269] (#469), which built what follows from it.*

- **[decided]** **Nodes is a map of the file system's input and output folders that can be rewired, and nothing runs inside it.** Running chains is a separate idea (#84), not part of Nodes. *A wire is where an app reads or saves; it moves no picture.*
- **[decided]** **Every folder node has both ports,** used or not, so an app's output folder can be pulled straight on into the next app. Folder to folder stays refused: a wire never copies or moves a file. One rule for an app using one folder both ways: allowed whichever wire made it so (`apps/nodes.md` §2).

---

## 2026-11-17 — Promise's constraint is forward motion

*The author's ruling of 17 November 2026 ([267], #466), after [250] narrowed "No Copy, no Paste". No code changes.*

- **[decided]** **The constraint that matters in Promise is forward motion: commitment, no going backwards.** A rule that only removes a feature, with no bearing on going back, is a constraint for constraint's sake. *Some of the rebuild's rules leaked in that way, without direction on which constraints matter.* Promise's design should look for meaningful ways to engage with commitment to a destructive, forward-moving workflow.
- **[leaning]** **Copy and Paste are not against Promise;** only undoing a paste would be. "No Copy; Paste only from Files" stays as built until an issue takes it up (`apps/promise.md` §3).

---

## 2026-11-17 — Promise pastes a picture copied in Files

*The author's ruling in [250] (#431, approved): a picture copied in Files or on the desktop pastes into Z, Promise and Viz. Built by [250].*

- **Revised: "No Copy, no Paste"** (`apps/promise.md` §2, 10 November 2026). **No Copy; Paste only from Files.** Promise's Paste takes a picture copied in Files or on the desktop and lands it in hand as a drop would; it has no copy of its own. *The reason for no Paste was that a copy of the canvas pasted back is undo by another name; a picture from Files is another way in, as a drop already is.*

---

## 2026-11-16 — Names and commands move together; Nodes edits the wiring; our own editor; documentation from the thing itself

*The author's rulings of 16 November 2026, from the ruminations [251] (#432), [252] (#433), [253] (#434) and [254] (#435). Built by [255]–[266].*

- **[decided]** **An app's command is `zyme-<name>`, and the name and the command always correspond.** No short aliases or symlinks, and no display name apart from the slug. *Short names collide with Debian's (`look`), and a command that differs from the name is one more thing to learn.* So a rename is always a full rename (crate, binary, package, slug), cheap now and a migration after 1.0: **names are settled before the public 1.0.**
- **[decided]** **Connections is Nodes** ([255], #436).
- **Revised [decided]: "View-only first"** (`apps/connections.md`, 2026-10-22). **[decided]** **Nodes shows every installed app with its possible inputs and outputs, and edits the wiring:** a wire dragged and dropped writes `io.json` at once. Nothing is made on disk until an app is used or wired. *It is a node view of the file system, there to encourage chaining; a folder per app up front would fill Home with folders nobody used.*
- **Revised [decided]: "The text editor is Debian's mousepad, packaged, not built"** ([113], #174). **[decided]** **Zyme builds its own plain-text editor, Write,** and mousepad leaves the image when it is in. *A simple thing, worth owning so the OS is coherent.*
- **[decided]** **Documentation is opened from the thing itself:** "Show documentation" on right-click opens Docs, an offline reader app, at that thing's entry; entries are Markdown each package ships, written for people. *Borrowed from TouchDesigner's operator snippets.*
- **Left open:** the stem player ([233], #400; leanings in its comments) and the second-monitor pass ([232], #399), which waits on hardware.

---

## 2026-11-12 — Apps' default outputs move out of `~/Zyme` into Home

*The author's ruling of 12 November 2026, built by [241] (#416). Default outputs at `~/Zyme/<App>` filled `~/Zyme`'s top level with app folders beside the author's own.*

- **Revised [decided]: "Default outputs are `~/Zyme/<App>`"** (2026-11-03, [118], #178). **[decided]** **An app's default output is `~/<App>` in Home**, named as before (`~/Promise`, `~/Z`, `~/Brush designer`), made when the app joins. `~/Zyme` stays every app's default input. **Only defaults change:** an entry already in `io.json`, under `~/Zyme` or anywhere, keeps working as set, and no folder is moved, deleted or migrated. The input walk still skips every app's output, for outputs set inside `~/Zyme` by hand or left from before. → `crates/zyme-io/`, `CONTEXT.md` §4.7, `components.md`, `apps/files.md` and the apps' piece files

---

## 2026-11-11 — Promise says when it commits; the desktop logo gets three looks

*[231] (#398) and [234] (#401), ruminations from the author's notes of 11 November. Built by [236] (#404), [237] (#405) and [238] (#406).*

- **[decided]** **Promise's ADJUST rows are jog strips:** endless strips pushed left or right, with no handle, no centre and no number at rest. *A slider that springs back to 0 looks like a value that was reset; there is no value, only pushes, and the control should say so. Z keeps its sliders, since its adjustments are values that stay.*
- **[decided]** **Promise's status strip names every commitment as it happens,** one quiet line replaced by the next. *The permanence is the app's point, so each commitment is said in words, without colour or a dialog.*
- **[decided]** **The desktop logo is Light, Dark or Glass, chosen by hand.** Glass is worked out once per background, not drawn live. *The wallpaper is a still picture, so glass costs nothing while idle and needs no shader in the shell.*
- **[idea]** **The logo as an eyeball that follows the cursor** is parked until after 1.0 ([235], #402). *If it returns: frames pre-rendered from the GLB at a grid of angles, no 3D in the shell.*
- **Set aside:** scaling above 100% ([220], #367). *On a second look it redraws sharp after a moment.*

---

## 2026-11-10 — The Composter rots the files themselves, quietly, after a grace period

*[226] (#384), the author's ruling of 10 November 2026 on the direction drawn from bokashi, which had leaned toward leaving originals untouched.*

- **Revised [leaning]: "originals stay untouched; the compost is what the trash shows."** **[decided]** **The rot changes the trashed files themselves;** Put back returns what a file has become. *What goes in the bin is pictures, not important documents, and people rarely change their minds about what they throw away.* The [leaning] that a composted copy could be taken out as a new file goes with it.
- **[decided]** **A grace period of about two days** before anything happens. *Time to change your mind.*
- **[decided]** **No fanfare:** no stage, badge, diary or notification is shown; **the stage names are internal only.** *It should just happen.* The [idea] of a "turn the heap" action and the open question of watching the bin change go with it.
- **[decided]** **Names rot too, on the files themselves;** Put back returns a picture under its rotted name.
- Routed to `apps/composter.md` §1–§5.

---

## 2026-11-10 — Promise: eight rulings on what Z has that the rebuild hadn't covered

*[222] (#376). Every feature of Z was checked against the rebuild's issues ([201]–[209]); the author took all eight recommendations for what was left ("Yes, all eight"). The test is 9 November's: where Z offers a chance to commit, Promise commits.*

- **[decided]** **Enter commits the picture in hand.** *The commit is the routine end of every unit of work; click-only stays for New.*
- **[decided]** **The picture in hand can be thrown away** with Delete. *It destroys and recovers nothing, and it's the way out of a blind draw.*
- **[decided]** **Save commits the picture in hand and writes one flattened layer.** *Saving is a chance to commit, and a piece is never reopened.* Revises [202]'s two-layer save; [209] no longer asks what a saved piece is.
- **[decided]** **No Copy, no Paste;** Cut stays. *A copy made before a risky gesture and pasted after is undo by another name.*
- **Revised [decided]: "Promise keeps 1600 × 2000 as one of its limits"** (25 October). **Any size, chosen once at New;** no Canvas size afterwards. *A size isn't a non-destructive option; the fixed page was a limit from the budgets' time.*
- **[decided]** **No Mirror for now.** *Z's twins are linked layers; a Promise form is an idea until the ground is in use.*
- **[decided]** **What keeps no choice open comes across as Z has it:** Shape as a cutter, Export layer as PNG and the drag out, the tool bar list in Settings, `zyme-promise PICTURE`.
- Routed to `apps/promise.md` §2–§5, `apps/z.md` §2; issues [202], [204], [208], [209] amended, [223]–[225] proposed.

---

## 2026-11-10 — Themes: the ground may take a hue, one of a short curated list

*[219] (#366), the author's ruling of 10 November 2026, settling the main question of #311 ([183]). It bends Desktop language v0's "colour only where it carries meaning" (13 October 2026, below).*

- **[decided]** **A theme is a master colour for the ground,** chosen in Settings from **a short list the author curates**, not freely: **Grey** (`#1a1a1a`, the default) and **Research blue** (`#0047AB`). Ink, muted and the alarm are the same in every theme; every shade of the ground keeps its lightness offset from the master and takes its hue. *The ground itself now carries a hue in Research blue: an exception the author chose, not a meaning.*
- **[decided]** Every Zyme app, the shell and the title bars follow it; GTK apps, the terminal's palette and the installer don't. #311 stays open for a light scheme, type size and per-app overrides.
- Routed to `core/app-feel.md` §2, `apps/settings.md` §2, `core/shell.md`, `components.md`.

---

## 2026-11-10 — The 9 November ruminations: hardware tried, the server's levels, scan and print later

*[198] (#331), writing up the author's rulings on ruminations #326 ([194]), #327 ([195]) and #328 ([196]), talked through on 9 November 2026. A change of order: scan and print leaves "Next".*

- **Bare metal (#326).** The corded Logitech G-series mouse worked on a second try, so no fault was found and no general fix is built. Findings on real machines go in one standing table, `core/distro.md` §6 "Hardware tried".
- **[leaning]** **The server's levels of engagement (#327)**, each optional, cascading gracefully: a public pile of pictures on the author's VPS; making more of your own; running your own server from its public repository, paired easily. **Nothing is built now:** the author is settling the user experience before the server. **[open]** Pairing, and what level 2 means. **[idea]** The server as a Docker image on RunPod, people paying for credits to run a live instance.
- **Scan and print (#328).** The SANE and CUPS packages go into the image now, untested ([199], #332); the smoke test on a real scanner and printer waits for hardware time, so `CONTEXT.md` §8 moves it from Next to Later.
- Routed to `core/distro.md` §3 and §6, `CONTEXT.md` §4.7, §4.10, §8.

---

## 2026-11-10 — Five workspaces, not one

*[191] (#323), the author's approved issue. Supersedes "one workspace" in the session's config (2026-10-13, below): the top bar's cells were static and Wayfire ran one workspace.*

- **[decided]** **The session has five workspaces in a row**, with Omarchy's basic keys: Super+1–5 goes to one, Shift+Super+1–5 takes the focused window there and follows it. Clicking a top-bar cell switches; the cells show the current one and those holding windows; the taskbar shows the current one's windows. The binds are in the base and in Settings ▸ Windows & keys. No slide. Linux session only. *Quality of life, not a tiling mode: #121 ([78]) keeps tiling alone.*
- Routed to `core/distro.md` §2, `core/shell.md` §2, `apps/settings.md`.

---

## 2026-11-09 — Promise unparked: Z's companion, every commitment taken

*The author, after weeks on Z: "take every part of the identity of Z and remove anything that allows for any kind of non-destructive optionality… when there's an opportunity to create a commitment, then you take it." For sketching, fluid, nothing precious; the destructive app beside the non-destructive one.*

- **Revised [decided]: "Promise is parked"** (24 October). It's rebuilt now as Z's mirror on `zyme-canvas`.
- **Revised [decided]: stroke budgets and fading buttons** (14 October). Dropped; budgets are an idea again. *A counter makes each stroke precious, against the looseness Promise is for.*
- **Revised [decided]: "the work is a layered `.zyme`"** (14 October). **A picture in hand and a ground:** the next picture in merges the last one down; no layer stack. *Lineage across a merge is open (`core/file-format.md` §4).*
- **Revised [decided]: "import is a blind random drop, no choosing"** (14 October). The blind draw stays, and drops onto the canvas land too; no Open image dialog.
- **[leaning]** How each of Z's features reads once committed (Adjust baking on release, applied whole-canvas effects, no masks, compounding transforms, the edge cropping) is `apps/promise.md` §3, settled an issue at a time.
- Routed to `apps/promise.md`, `apps/z.md`, `components.md`.

---

## 2026-11-09 — The smoothness rules: 60 fps on the Surface Laptop 3

*[177] (#302). Z's brushes and drags were choppy on the bare-metal Surface; the author set one bar and seven rules before any rendering path changes.*

- **[decided]** **The reference machine is the Surface Laptop 3**; every interactive gesture holds 60 fps there, measured by `zyme-z --bench`. Never hand the screen more pixels than it shows; work per frame follows what changed; a fast preview during a gesture, full quality on release; at most one redraw per displayed frame, no input dropped; nothing heavy at the press; a timing test for every interactive path.
- Routed to `core/performance.md` §2, `CONTEXT.md` §4.5.

---

## 2026-11-06 — Z's selection tools are one Select tool on Q, its kind in the options bar

*[166] (#273). Replaces [130]'s flyout on the tool bar: the selection tools took too much of Z's bar and keys. Shape (U) is parked as its own tool.*

- **[decided]** **One Select tool, one slot, key Q.** The options bar starts with a **dropdown of its kinds** (quick selection, magic wand, rectangular and elliptical marquee, lasso, polygonal and magnetic lasso); **quick selection** is the default on first launch, and the **last kind used is remembered** in `z.json`.
- **[decided]** **Q again** goes to the next kind, **Shift + Q** to the previous. **M, L and A are freed** (M for [167]'s mask keys).
- **[decided]** After the dropdown, **New, Add, Subtract, Intersect**; Shift, Mod and Shift + Mod override them for a gesture. Each kind's options follow. Cut out subject and the Select menu unchanged.
- Routed to `apps/z.md` §"Selections", `core/app-feel.md` §3.6.

---

## 2026-11-07 — amd64 only until 1.0

*Author's ruling ([170], #290). The emulated arm64 ISO costs about two hours a release, and the author now tests by emulating the amd64 ISO in UTM on the Mac.*

- **[decided]** **No arm64 builds, ISOs or releases until the 1.0 public release.** Testing and pre-releases are amd64 only. `ZARCH=arm64` stays in `zbuild`, unused.
- Routed to `CLAUDE.md` "Repo layout", `core/distro.md` §"arm64".

---

## 2026-11-06 — Window snapping stays Wayfire's stock behaviour

*Author's ruling in rumination [157] (#264). [152] found that Wayfire 0.9's `move` always maximises on a drag to the top edge and takes the bottom half on the bottom edge, with no option for either.*

- **[decided]** **Keep it:** the top-edge maximise and bottom-half snap are fine, as on Windows and GNOME.
- **[decided]** **No compositor plugin of Zyme's own:** snapping and window layout use only what Wayfire's stock plugins allow. A C++ plugin isn't worth its upkeep and packaging.
- Routed to `core/distro.md` §"Windows float, and snap to halves".

---

## 2026-11-06 — Adjustment layers cover the whole canvas; Hide all to paint them in

*Author's ruling in rumination [154] (#256), built in [155] (#257). Reverses [133]/[140]'s "a new adjustment layer starts empty, its mask black": it did nothing until painted, which isn't how Photoshop or Affinity behave.*

- **[decided]** **A new adjustment layer covers the whole canvas**: its mask all white, above the current layer, current, its settings shown, the tool in hand unchanged. **One menu entry per kind.**
- **[decided]** **With a selection, the selection becomes the mask** (its feather included), and the selection is dropped, as in Photoshop.
- **[decided]** **Hide all, to paint it in:** Alt + click on the menu entry adds it with a black mask; Mod + I on an adjustment layer's mask inverts it (one undo step, as on any mask). Either way the Brush ([153]) is put in hand with white.
- **[decided]** **No clipping for now:** an adjustment affects everything below it. Affinity-style clipping to one layer is an [idea] in `apps/z.md`.
- The format keeps [132]'s meaning (an absent mask is black), so a whole-canvas layer is saved with an explicit white mask.
- Routed to `apps/z.md` §7 "Adjust", `core/file-format.md` §2a "Adjustment layers", `core/canvas.md`.

---

## 2026-11-04 — CI runs once per merge, advisories go daily, dev builds are stamped

*[138] (#236), from the 4 November audit: 42 of 99 CI runs re-tested on `master` the tree the PR had just passed, both real failures were advisories aging onto unrelated PRs, and hand version bumps touched `Cargo.toml` in 80 of 93 PRs only so apt in the VM would see a build.*

- **[decided]** **CI runs on PRs only**; branch protection requires `fmt, clippy, test` and `cargo deny` on an up-to-date branch. **Advisories are checked daily** on `master` and filed as a `proposed` issue, not on the PR path. **A guard job** checks the PR's `Closes #N`, the top WORKLOG entry and `components.md`'s versions.
- **[decided]** **The bump rule:** a crate's version moves only when its behaviour or API changes in a way worth naming. `zbuild` stamps dev builds `<version>~git<commits>.<sha>` (`ZBUILD_RELEASE=1` for a plain one); `components.md`'s version stays `Cargo.toml`'s.
- Routed to `CLAUDE.md`, `core/distro.md` §7 "CI", `vm/README.md`.

---

## 2026-11-04 — The audit's verdict, and CLAUDE.md as the one-page contract

*[134] (#233), from the 4 November audit of the repo and its methods. The larger re-cut of the docs is [135].*

- The verdict: **the queue, CI and the code are healthy** (green PRs, the order followed, Clippy clean). **The cost is per-issue record-keeping and the whole-file read**: every session read `CONTEXT.md` and `components.md` whole (~33k tokens, 60–90k for a Z issue, against a ~450-token spec), and each issue was written into five places.
- **[decided]** **`CLAUDE.md` is the contract an executor reads**, under ~60 lines: a **targeted read** (`CONTEXT.md` §2, §4.5 and §10 "Issues"; the issue's own `components.md` row(s), searched for; the piece files it names; the top three WORKLOG entries; nothing else unless pointed there), **the four CI check lines**, **the version-bump rule** (patch for a fix, minor for new behaviour; `build/meta/zyme-desktop` when its list changes; *`zbuild` names the `.deb` by it and the VM's apt loop needs a monotonic number*) and **the WORKLOG entry shape** (`What`, `Where` the branch, at most 5 `Choices`, `Files`; no Verified lists or measurement tables).
- **[decided]** **The WORKLOG entry is written first and is the PR body.** **This log takes direction changes and author rulings only**, not an entry per issue. **Piece files are rewritten in place**, never appended with dated addenda; measurements go in the piece file. `[NN]` is the order prefix, `#NN` the GitHub issue.
- The open issues were renumbered on 4 November (127→139 through 143→148; the `#N` are unchanged); references in the docs follow.
- Routed to `CLAUDE.md` and `CONTEXT.md` §10.

---

## 2026-11-04 — The adjustment-layer engine in `zyme-canvas`, and Z reopening a piece whole

*[133] (#118). Builds on [132]'s format; [140] is Z's interface.*

- **[decided]** `Piece` holds adjustment layers in the stack behind a switch on `Canvas` (`adjustments`), on in Z and off in Promise. Add one of the three types above the current layer (current after, mask black), change its settings live and exactly on release, reorder and delete it; Move and Warp don't apply. Every brush paints its mask; painting never touches pixels; undo covers mask strokes and settings.
- **[decided]** Z saves a piece with adjustment layers as any piece, and **Open image… on a `.zyme` with an empty canvas opens it as the piece**, layers, masks and adjustment layers whole, Save writing back to it. Onto a canvas with layers a `.zyme` still lands as one flattened picture, and a Viz board with transformed pictures still opens flattened.
- The executor's choices: **Noise paints the effect in** (white, at the brush's size, softness and strength) since Z has no paint brush, Erase takes it out (Restore flips it), Blur softens the mask's edge, Smudge drags it. A blur reaching past **24 px** (`EXACT_REACH`) is mixed in from an averaged-down effect while its mask is painted; a settings drag draws a blur averaged down by the display scale (and to about 24 px at that size); HSV and Noise are drawn exactly as they move. Merge down bakes an adjustment layer into the layer below alone (which grows as far as a blur spreads it); nothing merges down onto one; apply mask, delete mask, flip and Mirror duplicate don't apply. `zyme-format` 0.7.1 threads the noise/HSV pass and the mix (same bytes) and adds `mix_effect`.
- Measured at 4096² (release, 24 threads): painting the mask 3–11 ms a frame at any radius; an exact full flatten 0.5 s for a radius-8 blur, 1.6 s at 24, 8.8 s at 100, 78 s at 400 ([132]'s Gaussian is O(radius) a pixel), 0.1 s for HSV; a settings drag about 0.1 s a frame. ~~**[open]** the exact blur's cost at large radii on large canvases (the release after a radius drag, a reopen, an undo): a faster exact-consistent blur is a format decision.~~ Settled by [156] (#263): from radius 8 up `zyme-format` 0.9.1 draws the blur as three extended boxes within 4 bytes a channel of the Gaussian, a 4096² flatten about 0.45 s at any radius; `.zyme` unchanged. → `core/canvas.md`, `core/file-format.md`
- Routed to `components.md`, `apps/z.md`, `core/app-feel.md` §3.2.

---

## 2026-11-04 — Adjustment layers in `.zyme`: Blur, Noise and HSV, brushed on

*[132] (#117). Picks up [73]'s parked adjustment layers (rumination [70], #114) for three brushed effects.*

- **[decided]** A layer may be `"kind": "adjust"`, holding an effect instead of pixels: **`blur`** (Gaussian, `radius` in canvas pixels), **`noise`** (`amount`, the Noise brush's grain after [128], seeded and deterministic), **`hsv`** (the per-layer HSL's model). It keeps `name`, `blend`, `opacity` and `visible`, covers the whole canvas, and applies to **everything below it** through a **mask that starts all black** (absent is black too); white is where it applies. A layer with no `kind` is unchanged, byte for byte.
- **[decided]** `flatten_area` and `composite_area` match `flatten`; a blur's area reads a margin of its radius. Readers skip unknown kinds and types. Every save writes a flattened `preview.png`. `zyme-format` 0.7.0; the manifest stays `"zyme": 1`.
- The executor's choices: the settings' key is **`effect`** (not `adjust`, to stay clear of the layer's own `Adjust`); a **true separable Gaussian** with σ = radius / 3 rather than a box approximation (exact at fractional radii, margin = kernel reach, the reference for [133]); noise's **`seed` is a `u32`**, hashed with the canvas cell (SplitMix64's finaliser), `size` optional (1); the mix **moves the premultiplied pixel towards the effect by mask × opacity**, equal to source-over wherever the composite is opaque but not thickening a half-clear one; the preview is written with fast PNG compression.
- Routed to `core/file-format.md`, `apps/z.md`, `components.md`.

---

## 2026-11-04 — Z's right panel: Adjust always visible, then blend and opacity, then layers

*[131] (#214). Changes [121]'s layers-only right side and [122]'s Hue/Saturation sheet; an exception to [119]'s tiers the author asked for.*

- **[decided]** **Hue/saturation and brightness/contrast are everyday utilities, so they're always visible**: Z's right panel reads **Adjust** (hue, saturation, lightness, brightness, contrast), then **blend mode and opacity**, then **Layers** down to the bottom. Promoted from the menu tier by the author; recorded in `core/app-feel.md` §3.7 as an exception, not a precedent.
- **[decided]** The section shows and edits the **current layer** only, live as a slider drags and exact on release; a double-click on a slider resets it, Reset all clears the five. **Mod + U** and **Layer ▸ Hue/Saturation** stay and focus the section; there's no dialog.
- **[decided]** **Brightness and contrast are per-layer properties** in `.zyme` beside the HSL, applied after it in the flatten (so merge, export and drag-out too); left out at 0, so old pieces are byte for byte the same. `zyme-format` 0.6.0.
- The executor's choices: **GIMP's Brightness-Contrast** (not the legacy one): brightness mixes towards black or white by `b/200` (halfway at ±100), contrast scales about mid-grey by `tan((c/100 + 1)·π/4)` (−100 flat grey, 100 a threshold); one `Adjust` struct for all five values (`Hsl` renamed); sliders 26 px high, the ink running from 0 (`ZSlider` `origin`, `double-clicked`, zyme-app 0.13.0); with the section focused Up/Down pick a slider, Left/Right nudge it (Shift by 10), Esc hands the keys back; the row badge reads `adj`.
- Routed to `apps/z.md` §7, `core/file-format.md`, `core/app-feel.md` §3.7, `components.md`.

---

## 2026-11-04 — Z's selection tools share one tool bar slot with a flyout

*[130] (#213). Photoshop's tool groups; changes [105]'s bar, where each selection tool had its own slot.*

- **[decided]** **One Select slot** on Z's bar shows the **last selection tool used**, with a corner mark that says it's a group. A **click** picks it; a **held press** or a **right-click** opens a **flyout** beside the bar listing every selection tool (glyph, name, key); a choice picks it and becomes the face; Esc or a press elsewhere closes it.
- **[decided]** **The keys still pick the tools; a key shared by several cycles** through them when pressed again, as in Photoshop. The last one used is **remembered across launches** in Z's settings.
- **[decided]** In the settings' tool bar list the group is **one entry**, moved or hidden as one. The flyout is a **`@zyme` control** (`ZFlyout`), for other groups later.
- The executor's choices: the hold is **300 ms**; the mark is a **5 px triangle** in the tile's bottom-right corner (ink when a selection tool is in hand, muted otherwise); members are the hand's tools, so **Marquee's shapes and Lasso's ways are members of their own** (seven in all), and picking one sets the tool and its mode; the face shows its key large and a short name; **members can't be hidden one by one** (the flyout always lists all seven); **Cut out subject stays an action**, out of the flyout; the face lives in `z.json` under `select`, apart from `toolbar`, so Reset keeps it; an old `toolbar` reads with the group at the first selection tool's place, hidden only if all four were.
- Routed to `apps/z.md` §7, `core/app-feel.md` §3.6, `components.md`.

---

## 2026-11-04 — Z's Move picks by double-click and hides its handles off every layer

*[129] (#212). Photoshop's and Affinity's habits.*

- **[decided]** **A double-click with Move makes the topmost visible layer showing under the cursor the current layer**, alone (a multi-select gives way), with its handles at once. Hidden layers are skipped (adjustment layers too, once they exist).
- **[decided]** **A click without a drag where no layer shows** (the paper, the pasteboard) **puts Move's handles away**; the current layer stays current. A press on its pixels, or taking Move up again, brings them back; a drag anywhere still moves the layer.
- The executor's choices: a layer shows where its alpha is **more than 25 of 255** (just under 10%) after its mask **and its opacity**; read straight from the layers at the double-click, no cached hit map; what hangs off the canvas counts, as Move shows it; a click is under 6 screen px (`outline::CLICK`); the press that brings the handles back is on any selected layer's pixels; it's `zyme-canvas`'s `picks` switch, on in Z, off in Promise.

---

## 2026-11-04 — Noise grain is one canvas pixel

*[128] (#211). Changes [59] (#96): its 4 × 4 cells go. One piece of the open rumination [69] (#111).*

- **[decided]** **Noise lays one ±90 grey offset per canvas pixel**, white noise, seeded and monochrome, in `zyme-canvas`, so Z and Promise both have it. *"The noise in Z is very large, and should be much smaller grains."*
- **[decided]** **It opens at strength 0.15** (was 0.11), Zyme Draw's own: 4 × 4 cells at 0.11 showed at fit at about 0.10, and pixel grain at 0.15 shows the same there.
- [59]'s cells assumed the screen box-averages the canvas when it shows it small. It doesn't: Slint's Qt renderer and femtovg both scale bilinearly without mipmaps, so pixel grain survives at about two thirds of its amplitude at fit, drawn a grain per screen pixel (measured through Qt 6 offscreen; held by `grain_survives_the_screen_at_fit`). No separate screen-scale preview was needed.
- The executor's choices: white noise (blue noise would cancel more in the screen's 2 × 2 mix), no grain-size constant kept (`GRAIN_CELL` removed; one pixel needs none), 0.15.

---

## 2026-11-04 — Z's Export as PNG writes the whole canvas

*[139] (#210). Changes [91] (#138): its behaviour moves to a second item.*

- **[decided]** **File ▸ Export as PNG (Mod + Shift + W) writes the whole canvas flattened**, at canvas size, with alpha, untrimmed, named `<piece name, or untitled>-<UTC stamp>.png`. *Someone who reaches for "Export as PNG" expects the whole picture, not the current layer.*
- **[decided]** **[91]'s layer export becomes File ▸ Export layer as PNG**, unchanged: the selection from the current layer, or the layer, trimmed. Both write straight into the output folder, no dialog.
- The layer export's key is **Mod + Alt + Shift + W** (the executor's choice: Photoshop's Export As key, Z's first Alt key under `core/app-feel.md` §3.4); an unsaved piece's file is `untitled-<stamp>.png`, as the save dialog offers `untitled.zyme`.

---

## 2026-11-04 — Look opens in a window

*[126] (#209). Changes [111]'s "starts fullscreen when opened from Files".*

- **[decided]** **Look opens in a normal window, from Files and as the default app alike; F toggles fullscreen both ways.** Esc closes the window; in fullscreen Esc leaves fullscreen first. *Opening a picture to glance at it should be quick: starting fullscreen made every close two Esc presses. Now only someone who chose fullscreen pays the second.* → `apps/look.md`, `components.md` (Look, File browser)
- The opening window is 1200×800 (the executor's choice, Look's existing preferred size), the picture fitted; not sized to the picture, since stepping would resize it each time.

---

## 2026-11-04 — A Settings app, and the command-line tools in the image

*Ruminations [77] Settings (#120) and [137] terminal tools (#217).*

- **[decided]** **Settings is its own app, `zyme-settings`:** a sidebar of areas, one page each, changes applied live with no OK or Apply. *One place for what belongs to the session rather than to one app.* → [144] #219
- **[decided]** **Session settings live in `<config>/zyme/settings.json`**, written atomically like `io.json`. `zyme-session` generates the user's `wayfire.ini` from the packaged base plus the settings, and Wayfire reloads it live. *Wayfire reads one config file, so the packaged file becomes a base that updates still reach.* → [144], `apps/settings.md`
- **[decided]** **The first areas:** Displays (with a 15-second revert on risky changes), Network (NetworkManager through `nmcli`), Background and Sound (PipeWire through `wpctl`), and Input and Windows & keys (session binds on Super or Ctrl+Space). Night light, VPN and the rest wait until there is evidence of use. → [145]–[148] #220–#223
- **[decided]** **A `zyme-tools` metapackage** ships the image-making command-line core (ffmpeg, imagemagick, exiftool, oxipng, pngquant, libvips-tools), a nicer terminal (zoxide, btop, fzf, ripgrep, fd, bat, jq) and fetching (yt-dlp, gallery-dl, rsync, git, curl), with zoxide and fzf wired into bash. → [143] #218

---

## 2026-11-03 — A packaged text editor: mousepad

*[124] (#184), spawned from [113] Text editor (#174).*

- **[decided]** **The text editor is Debian's mousepad (GTK3), packaged, not built.** It's in `zyme-desktop`'s depends, listed in the start menu as Text Editor, and the session's default for text in `/etc/xdg/zyme-mimeapps.list`, beside Look's pictures. *Small, and enough for notes, prompts and configs; building Zyme's own is revisited only if it earns a place.* → `components.md` (Text editor)
- **[decided]** **The contained world on macOS and Windows uses the platform's editor for now**, through the platform's opener; mousepad is Linux only, as foot is. → `components.md`
- Files and the desktop open a file that isn't a folder or a picture through `zyme_files::opener`: on Linux it reads the MIME apps lists and `.desktop` files itself, the 13 October "Zyme's own registry" (the ISO still has no `xdg-utils`), a type by extension or sniffed as UTF-8, every textual type falling back to `text/plain`; elsewhere, and where no default is listed, the platform's opener (`open`). The shell reads a `.desktop` file's `StartupWMClass` as the app's id, so a packaged app whose Wayland app_id can't be chosen (mousepad's is `org.xfce.mousepad`) still matches its taskbar cell. *Executor's choices.* → `crates/zyme-files/src/opener.rs`, `crates/zyme-shell/src/apps.rs`

---

## 2026-11-03 — Viz, a reference board, saved as `.zyme` with layer transforms

*[123] (#183), spawned from [112] Reference board (#173).*

- **[decided]** **Viz (`zyme-viz`) is its own app:** a reference board, pictures gathered on one board with no edge and arranged while you work, in its own window beside Z. Zyme's own app with the mechanics reference boards share, not a copy of any one product's look or name. The first version is the core board: drop, paste and import pictures; select, move, scale, turn, flip, reorder and delete them, each one undo step; the canvas apps' camera. → `apps/viz.md`
- **[decided]** **A board is a `.zyme` piece:** each picture a layer holding its original pixels, its `derived_from` the source path, the canvas the union of the pictures. *A reference board must keep each picture at full resolution however often it's scaled, so nothing is baked in.* → `apps/viz.md`, `core/file-format.md`
- **[decided]** **`.zyme` layers gain an optional `transform`** (`scale`, `rotation` in degrees, `flip_x`, `flip_y`, about the layer's centre; plus `scale_y` when stretched, the executor's addition for Shift's free scale), left out at the identity; older readers ignore it and the `zyme` version stays 1. `zyme-format`'s flatten applies it to the layer's pixels as they show (HSL, then mask), before opacity and blend, so Files' thumbnails, Promise and Look see the board as it was arranged; a piece without transforms flattens byte for byte as before. *Until now Z baked rotations into pixels ([90]) because the format had no transform; Z still does, since its model is pixels, and a board opened in it comes flattened with its transforms baked in, the status line saying so.* → `core/file-format.md`, `crates/zyme-format/`, `apps/z.md`

---

## 2026-11-03 — Hue, saturation and lightness are a live property of each layer

*[122] (#182), spawned from [104] HSV per layer (#165).*

- **[decided]** **Hue, saturation and lightness are a live property of each layer, like opacity**: editable any time, applied to that layer alone when it's drawn and flattened, before its mask, opacity and blend. *Not the parked adjustment layers ([73]–[75], #117–#119), which act on everything beneath; those stay parked.* → `core/file-format.md`, `apps/z.md`
- **[decided]** **The model is Photoshop's Hue/Saturation (HSL):** hue −180–180°, saturation −100–100 (−100 grey), lightness −100–100 (−100 black, 100 white), all 0 by default. The maths follows Photoshop as GIMP models it (built as such in #182: saturation scales HSL saturation, lightness mixes towards black or white after); no Colorize. → `core/file-format.md`
- **[decided]** **In `.zyme`, the layer's entry gains optional `hue`, `saturation` and `lightness`**, left out at 0; older readers ignore them and the `zyme` version stays 1. `zyme-format`'s flatten applies them, so Z, Promise and Files' thumbnails agree, and a stack with none flattens byte for byte as before. → `core/file-format.md`, `crates/zyme-format/`
- **[decided]** **In Z: Layer ▸ Hue/Saturation… (Mod + U, as Photoshop)** opens a sheet (three sliders and fields, live preview, Reset, OK, Cancel; one undo step per OK) that sets the same values on every selected layer; an adjusted layer shows a badge on its row, whose double-click opens the sheet (the layer's own state, fine on the row under the tiers, `core/app-feel.md` §3.7). → `apps/z.md`

---

## 2026-11-03 — Four visibility tiers; new features start in menus

*[119] (#179), spawned from [99] UI rule (#160). The author: "we need some kind of UI/UX rule to be put in place that doesnt just keep adding single buttons for each new requested feature, and instead thinks logically about what level of visibility relative to what kind of priority that button has. for instance, the mask buttons and the mirror x/y flip/ mirror duplicate are taking up very valuable real estate for such a conditional capability. they should be meaningfully hidden until they are required to use."*

- **[decided]** **A control's visibility follows how often it's needed, in four tiers:** (1) **always**, used every session (the tool list, layers, Save), few and each with a reason; (2) **contextual**, shown only while it applies (a selection exists, the layer has a mask, a tool is chosen) and gone otherwise, in a canvas app in an **options bar** under the top bar (Photoshop's), not in panels that stack up; (3) **menus**, a menu bar (File, Edit, Image, Layer, Select… as the app needs) and right-click, for occasional actions; (4) **keys only**. → `core/app-feel.md` §3.7
- **[decided]** **A new feature starts in tier 3** (a menu item, plus a key if it's frequent) and is promoted only with a stated reason. **A control is never in two visible tiers at once:** a menu item and its key are fine; a button and a panel for the same action aren't. *Files' bottom-right buttons, removed in [109], are the example.* The menu bar control is [120]; Z's application, sorting the Duplicate/Delete buttons and Opacity slider [102] and [103] added to its right side, is [121]. → `core/app-feel.md` §3.7
- app-feel's §3.7–§3.15 are renumbered §3.8–§3.16 to make room; no reference outside the file pointed past §3.6.

---

## 2026-11-03 — Home layout: user `user`, `~/Zyme` as the default input

*[118] (#178), spawned from [98] Home folder (#159). The author: "the default input is `/home/zyme/Zyme/Default`, which feels clunky."*

- **[decided]** **The live user is `user`** (`build/live/auto/config`: `username=user`; the hostname stays `zyme`). The author, settling #159: "user `user`; `~/Zyme` is the default input (no `Default`; a fresh ISO has nothing in it, so no migration); outputs at `~/Zyme/<App name>`; input walks skip other apps' output folders." *Names can be sorted out at install later; the baseline VM's hand-made `zyme` user (`vm/README.md`) is a separate machine and unchanged.* → `vm/README.md`, `core/distro.md`
- **Revised [decided]: "`~/Zyme/Default` and `~/Zyme/<app>_output` by default"** (22 October 2026, `CONTEXT.md` §4.7, `components.md` I/O config). **`~/Zyme` itself is every app's default input**, and the folder a missing input falls back to; no `Default` folder is made anywhere; people add subfolders to split it for one app. **Default outputs are `~/Zyme/<App>`**, the app's display name from its slug (`zyme_io::app_name`: `~/Zyme/Z`, `~/Zyme/Promise`, `~/Zyme/Brush designer`). An `io.json` input that is exactly `~/Zyme/Default` reads as `~/Zyme` (written so with the next change), the folder left alone; existing outputs aren't changed. → `crates/zyme-io/`, `components.md`
- **[decided]** **An input walk skips every app's output.** `zyme_io::images` and `Draw::draw` leave out any subfolder that is some app's output in `io.json`, and `~/Zyme/shapes` (`Config::skipped`), unless it's the input being walked, so `~/Zyme` as an input never draws Z's or Promise's results back in. `~/Zyme/cutouts` stays ordinary material. *Outputs inside the input would otherwise feed back on the next draw.* → `crates/zyme-io/`
- **Revised [decided]: `zyme-session` "makes `~/Zyme/Default`"**: it makes `~/Zyme`. → `components.md` (Session)

---

## 2026-11-03 — Every app on Slint's Qt backend

*[115] (#176), spawned from [97] Drag and drop in every app (#158). Slint's winit backend can't take drops from, or start drags to, other programs on any platform until winit's drag-and-drop API lands (winit PR #4571, Slint PR #11966); its Qt backend can.*

- **[decided]** **Every Zyme app runs on Slint's Qt backend.** The author, in #158: "**go with option 1.** Move Z and Promise to Slint's Qt backend now (`zyme_app::init_qt`, as Files), so drops work today. Where GPU work is wanted, use wgpu off-screen and hand Slint the result as an image (the brush designer's pattern). Re-test the winit backend at every Slint bump (winit PR #4571 / Slint PR #11966 bring cross-app drag and drop to winit) and move canvas apps back only if a GPU-drawn canvas inside Slint becomes necessary." Settled the same day: "every app on Slint's Qt backend (`zyme_app::init` picks Qt, winit as fallback)". *Rejected for now: Wayland data-device code of our own in `zyme-app` (bends the portability rule) and waiting on upstream (its timeline isn't ours).* Built in zyme-app 0.4.0: `init` selects Qt, falling back to winit with `femtovg-wgpu` where Qt can't start, `SLINT_BACKEND` overriding; the `qt` feature is on by default; `init_qt` is removed (Files calls `init`). Every app's package depends on `qt6-wayland`, and so does `build/template/`. → `CONTEXT.md` §4.5, `core/drag-and-drop.md` §2, §6.10, `crates/zyme-app/`
- **Revised [decided]: the portability rule's "an app that draws a GPU canvas inside Slint stays on winit"** (`CONTEXT.md` §4.5, 16 October). *Z's and Promise's canvases are drawn on the CPU and handed to Slint as images (`zyme-canvas/src/piece.rs`), so nothing is lost today; GPU work runs on its own wgpu device off-screen.* → `CONTEXT.md` §4.5
- **Revised [decided]: "Every other app stays on `init` and winit"** (`core/drag-and-drop.md` §2, #41) and **`init` names `femtovg-wgpu`** (13 October): it does now only on the winit fallback. → `core/drag-and-drop.md` §2
- **[decided]** **On Qt the canvas keeps Shift and Alt from the window's key events** (zyme-canvas 0.16.0): `follow_winit_modifiers` never fires there. A Caps Lock going up lets Shift go (`shift:both_capslock_cancel`). Whether Qt reports that release at all is unchecked by hand. → `core/drag-and-drop.md` §6.10

---

## 2026-11-03 — Flat pictures keep their lineage in the folder's sidecar

*[114] (#175), spawned from [80] Cutouts (#127). Matte's parts, like Shotgun's crops, forgot where they came from: lineage was read only from `.zyme` manifests.*

- **[decided]** **A part is a plain PNG with alpha; its lineage lives in its folder's `.zyme-library.json`, under `derived`:** file name → `{"from": <path relative to the folder, or absolute>, "how": <short text>}`, walked by Files' lineage as `derived_from` is. *One fix for Matte, Shotgun and anything else that writes flat files; the PNG stays readable everywhere and the record travels with the folder, as `fetched` already does.* Written through `zyme_io::record_derived` (read-modify-rename, every other field kept), so the writers need not link Files. Routed to `core/file-format.md` §2.
- **[decided]** **Cutout libraries are folders, `~/Zyme/cutouts/<name>`,** filled by `zyme-matte --run … --library <name>` and sorted in Files with tags. Routed to `components.md` (Matte).

---

## 2026-11-03 — Flatten severs lineage, in Z

*[103] (#164) built Merge down, Merge selected, Merge visible and Flatten image in Z. §8's open "Flatten" question asked whether a flatten keeps a lineage summary; the issue answered it for Z under §4.2's [decided] "broken lineage is aesthetically legitimate".*

- **[decided]** **In Z, a merge or a flatten is a deliberate severing.** The merged layer of Merge selected, Merge visible and Flatten image has no `derived_from`; Merge down keeps the lower layer's, since the result is that layer. *A summary string ("a + b + c") would grow without bound and say little; the piece's own lineage is untouched.* Other apps and the format itself stay open. → `CONTEXT.md` §8, `apps/z.md`
- **[decided]** **Mod + E is Merge down in Z, and Export as PNG moves to Mod + Shift + W** (Photoshop's Export As without Alt). *Photoshop's hands win on the more frequent act; Export also has its button along the top.* → `apps/z.md`

---

## 2026-10-29 — Alt is allowed

*Testing Z's selections and masks, the author found them clunky next to Photoshop's. Many of Photoshop's habits sit on Alt, which `core/app-feel.md` §3.4 banned. The author: the key "was probably interfering with some other hotkey system when I was working on zymedraw. i would rather amend that rule in favor of better functionality and then see if the same issues arise".*

- **[decided]** **Alt may be used**, as a pointer modifier and with Mod. A bare Alt + letter stays a last resort (macOS Option types characters). *A rule carried over from one app shouldn't cap another; if the old conflict comes back, the rule is re-assessed with the evidence.* On Linux neither the author's Hyprland binds nor Zyme's Wayfire session take Alt + click or Alt + drag (Wayfire moves windows with Super). → `core/app-feel.md` §3.4, [96] (#156)

---

## 2026-10-28 — Ctrl/Cmd on a layer's corner distorts

*[90] (#137) asked for Mod + drag a corner to distort; `core/app-feel.md` §3.1 makes Ctrl/Cmd + drag a pan, with nothing else taking the pointer while it's armed. The executor narrowed the distort to a press on a corner; asked, the author kept that.*

- **[decided]** **Ctrl/Cmd + press within 14 px of the current layer's corner distorts it** when Move is in hand and the app turns on `Canvas::transforms` (Z). Everywhere else Ctrl/Cmd + drag pans, and Space always pans. *Photoshop's Ctrl + corner habit wins on the corner; a pan that starts exactly on one is rare.* → `core/app-feel.md` §3.1, `apps/z.md`

---

## 2026-10-28 — CI, phased in before the repo goes public

*The author: "the repo will go public in a few months after some more work has been done internally", and "i am totally ok with revising the execute command to make small issues go through PRs to make the system work".*

- **[decided]** **GitHub Actions runs the workflows; the runner is a per-job choice.** *Blacksmith and the like are runners under Actions, not a replacement for it, so a job can move to one later without its logic changing. Actions is what contributors already know.* No self-hosted runner for PRs from forks.
- **[decided]** **Workflows call the repo's own scripts (`cargo`, `build/zbuild`)** and contain little logic of their own, so a CI failure reproduces locally.
- **[decided]** **CI comes in phases.** While the repo is private, a Linux PR check ([92]), then packages built on merge ([94]). macOS and Windows builds, native arm64, ISOs, a boot test and contributor setup wait until the repo is close to going public ([95]). *macOS minutes cost 10× on a private repo; the first job of CI is checking `/execute`'s own merges, not strangers' PRs.*
- **[decided]** **Every issue lands through a PR that passes CI**, `small` included, once CI exists ([93]). *Revises `CONTEXT.md` §10 ("`small` is committed straight to `master`"): a commit straight to `master` is checked only after it lands.* `/execute` waits on `gh pr checks` and stops on a failure.
- Spawned, proposed: [92] (#142), [93] (#143), [94] (#144), [95] (#145).

---

## 2026-10-25 — any canvas size in Z

*The author: "there's no particular reason why I chose that as the canonical aspect ratio … the choice to have a sort of fixed aspect ratio was due to the fact that the image server generates 1024 squares", and stray batch images of odd shapes gunked it up. "I don't think that that's a problem anymore." Then, asked: decided for Z.*

- **[decided]** **Z's canvas is any size, Photoshop's way.** New asks for width × height, with presets (4:5 1600 × 2000 among them) and the last choice remembered; a **Canvas size** command changes it at any point, around an anchor, layers keeping their pixels and what falls off overhanging as it does now. *The 4:5 came from Zyme Draw and was kept for being near enough square to crop into one; it was never a principle.* → `apps/z.md` §2
- **[decided]** **Promise keeps 1600 × 2000 as one of its limits.** *Limits belong to derivations (24 October).* → `apps/promise.md` §3
- The format already stores each piece's size (`core/file-format.md`); the fixed size is `zyme-canvas`'s constants. Spawned, proposed: [79] (part of rumination [65]).

---

## 2026-10-24 — adjustment layers, not finishing layers (parked)

*The author, right after [70]: "i am not so sure about the finishing layer concept just yet … you should be able to just add adjustment layers and do total canvas blurs and noise layers and color and hsv and brightness contrast to the canvas like normal photoshop … the idea of a 'finishing layer' is something that happens at the very end when you have committed to the composition … this doesnt make sense for Z, which is designed to have no constraints. the ios app has constraints of its own, of which this is one."*

- **[leaning]** **Z has ordinary adjustment layers, as Photoshop's, usable any time:** whole-canvas blur and noise, colour, HSV, brightness/contrast. → `apps/z.md` §2a
- **[decided]** **"Finishing layers" are not Z's.** A layer applied only once the composition is committed is a constraint (iOS Zyme's); a derivation could take it up.
- **Parked:** the [70] design below and its issues #117–#119 (kept proposed, retitled to adjustment layers). The [decided] items below revert to a starting point, not decisions. → `core/file-format.md` §3

---

## 2026-10-24 — finishing layers (rumination [70]) *(parked the same day; see above)*

*Talked through with the author, from #114.*

- **[decided]** **Finishing layers are live layers in `.zyme`** (`"kind": "adjust"`): settings, not pixels, applied at flatten to the composite of **everything below**, editable forever. *Rejected: baking Zyme Draw-style, which in a layered piece means merging everything beneath; and live-plus-bake.* They keep `blend`, `opacity` (the amount) and `visible`. → `core/file-format.md` §2
- **[decided]** **Every brush paints their mask**, erase, blur (feathering), noise, smudge, **and a restore op** that paints the effect back in. *Allowed in Z, which has undo and no limits; a derivation may leave restore out.* → `core/app-feel.md` §3.3
- **[decided]** **Unknown layer kinds are skipped, and every save writes `preview.png`**, the flattened piece, so any reader can show it exactly. *Rejected: bumping the manifest version so old readers refuse the file.*
- **[decided]** **The engine lives in `zyme-canvas`;** Z turns it on, and derivations choose. *Rejected: Z only, lifted later.*
- **[leaning]** First adjustments, as direction: hue/saturation/value, a colour wash, curves/levels. LUTs not first.
- Spawned, proposed: [73] the format (#117), [74] the canvas engine (#118), [75] Z's UI (#119).

---

## 2026-10-24 — what Z is for (north stars)

*The author, describing Z's purpose beyond being the master canvas, and then: "don't take my words as hard-coded … these are the North Stars." Directional, not a spec; decisions come feature by feature in production.* → `apps/z.md` §2a

- **[leaning]** **Zyme's Photoshop, for collage:** the main workstation for making collages, used daily. It takes in images and blurs, smudges and melds them in layers, with colour changes, post-processing and modulations. Collage, not drawing.
- **[leaning]** **Brushes that work the pictures, no drawing tools:** blending, blurring, smudging, erasing; no pencil or pen. *An earlier reading allowed pencils and pens; the author corrected it.*
- **[leaning]** **Finishing layers over the whole composition** (HSV, LUTs and the like), in the spirit of Photoshop's adjustment layers. **[open]** How they'd live in `.zyme`, whose layers are only pixels today, and how a live adjustment sits with principle 2, "destruction is a value". → `apps/z.md` §4, rumination [70] (#114)
- **[decided]** **Z has no limits;** limits belong to derivations. Undo is on in Z.
- **[leaning]** **Z's sources are Zyme Draw and iOS Zyme** (the author's Swift app, with a similar flow). **[open]** The iOS source isn't on this machine yet (#115).
- **[open]** Whether Z ships with the OS, and whether it's ever limited.

---

## 2026-10-24 — the master app is called Z

- **[decided]** The master canvas app is named **Z** (`crates/zyme-z`, `apps/z.md`, its `io.json` entry `z`). Replaces the working title Workbench.

---

## 2026-10-24 — a master canvas app, and its derivations

*The author's idea after the Promise fixes ([55]–[64]): most of what was settled while building Promise had nothing to do with its opinion. Build one canvas app with everything, and derive the opinionated apps from it.*

- **[decided]** **A master canvas app, named Z**: every canvas feature Zyme wants, no limits attached, where the feel is settled first. Promise, a Rust Zyme Draw and later apps are **derivations** that add constraints. → `apps/z.md`, `components.md`
- **[decided]** **A shared crate, separate apps:** `zyme-canvas` holds the canvas; Z and every derivation are separate binaries on it. *Keeps `CONTEXT.md` §4's [decided] "separate applications sharing a file layer"; the rejected alternative was one app with opinion presets.*
- **[decided]** **Undo is a switch** in `zyme-canvas`, implemented once, turned on or off per app; Promise off. *Revises `CONTEXT.md` §4.1's "recoverability is not a design goal" for canvas apps (available, never a default the format promises), and answers §8 item 5 for now: app behaviour, not a format flag. The rejected alternatives were no undo in the base, and undo in the master only.* → `CONTEXT.md` §4.1, §8
- **[decided]** **Promise is parked:** it keeps working as it is; `zyme-canvas` is extracted from it, and it's rebuilt as a thin layer on top later. → `apps/promise.md`
- **[open]** What's base and what's opinion, how a derivation is built, undo's shape, and where Zyme Draw's rebuild fits: rumination [65] (#107). Spawned, proposed: [66] extract `zyme-canvas` (#108), [67] Z's MVP (#109), [68] undo as a switch (#110); and [69] the noise brush's feel (#111).

---

## 2026-10-24 — how apps feel, harvested from Zyme Draw

*Phase 1 of rebuilding Zyme Draw in Rust: before porting code, pull out the design decisions that took months of back-and-forth, so no app has to rediscover them.*

- **[decided]** **`core/app-feel.md` holds the behaviour and feel rules for every app**, harvested from Zyme Draw's docs, history, commits and code: the camera, preview vs master, brushes, keys, commitment, panels, feedback, words, files, performance, working method. The look stays Desktop language v0 (`theme.slint`); Zyme Draw's colours and fonts are not imported. *Most of Zyme Draw's hard-won answers are about any image-making app, not about cards.*
- **[decided]** **Promise's ethos wins where the two apps conflict:** a destructive workflow, no undo, finite uses per tool. Undo-shaped rules (undo inside a tool, the restore brush), dealing and advancing, and image grids are marked Zyme Draw only; "no standing progress meters" is struck, since Promise's wearing buttons are one. The author confirmed the camera and pixel rules one by one and struck two (tool zoom bands; passing the artboard size explicitly), then delegated the rest on that principle.
- **[decided]** **Undo is each app's call; there's no house rule.** **Brush size is in screen pixels** (6–300) once an app has a camera. **Promise keeps its own tool letters** and takes only the size keys and Shift + drag from Zyme Draw's brush grammar.
- **[decided]** **Promise takes each rule that touches a component it has**, built in Promise and lifted into a shared crate only when a second app needs it: issues [55]–[60] (#92–#97), proposed.
- **[open]** The copy file in Slint, sound, the machine-readable form, and where the camera lives once shared. → `core/app-feel.md` §4
- **Not yet decided:** the Rust rebuild of Zyme Draw itself, which reverses two [decided] items in `CONTEXT.md` §4 ("don't refactor desktop Zyme now"; "migrates to Tauri"). It needs its own entry when it starts.

---

## 2026-10-23 — arm64 builds and an arm64 live ISO

*Issue #90, steps 1 and 2 of `CONTEXT.md` §8 "ARM": the first use is booting Zyme at native speed in UTM on an Apple Silicon Mac.*

- **[decided]** **One switch, amd64 the default:** `ZARCH=arm64 build/zbuild [iso]`. *An environment variable, like `ZVM_*` for `zvm`, so every subcommand takes it without argument parsing.* arm64 gets its own container image (`zyme-build:trixie-arm64`), cargo target dir (`target/debian-arm64`) and live-build tree (`target/live-arm64`); amd64 keeps its old names, so its caches carry over.
- **[decided]** **Emulated arm64 builds** (qemu-user on x86, native on Apple Silicon), not cross-compiled. *No sysroot to keep in step with Qt and Debian's libraries. The cost is time: ~56 min for the packages from scratch on the dev host, ~48 min for the ISO.* Cross-compiling stays a later optimisation.
- **[decided]** **One flat `dist/repo` for both architectures.** File names carry the architecture, `Packages` indexes both, and `zbuild iso` takes only `_<arch>.deb` and `_all.deb`.
- **[decided]** **ISO names carry the architecture:** `zyme-os-DATE-amd64.iso` and `zyme-os-DATE-arm64.iso`. *Unambiguous when both sit in `dist/` or a release.* `zvm live` picks the newest one that isn't `-arm64`.
- **[decided]** **The arm64 ISO boots UEFI only (GRUB).** Per-architecture live-build options live in `auto/config`, keyed on `ZARCH`; the one GRUB template guards its x86-only modules.
- **Graphics:** a virgl guest (UTM's) gets OpenGL, no Vulkan, exactly as the amd64 VM does, so the existing setup holds: the shell's panels on wgpu's GL backend, Slint windows on lavapipe (`SLINT_WGPU_CPU=1`). No renderer change. Checked under emulated `qemu-system-aarch64` with and without virgl; not yet on a Mac. → `core/distro.md` §2, §6, §7
- **[open]** The Raspberry Pi SD-card image (step 3). → `CONTEXT.md` §8

## 2026-10-23 — the library merges into Files

*From a design conversation, after the live ISO's first click-through: a folder added to the library, moved away in Files and back, left the library reading a stale path. Any list of folders the library keeps for itself drifts from the disk.*

- **[decided]** **There is one app for folders: Files.** The library's features become part of Files, and `zyme-library` is retired once they're in. *Eagle exists because Finder and Explorer are general-purpose; Zyme is media-first from the bottom, so the split has no reason here. Tags, pulled-picture lineage and input/output assignments are already data on folders (`.zyme-library.json`, `io.json`), so they belong to the app that shows folders. Two apps over the same folders each keep a listing, a disk check, a sidebar and a grid, and drift apart.* Files also brings native drag and drop (Qt backend), which the library on winit never had. Revises the [decided] library entries (`apps/library.md`) and "the library's sidebar" decisions of 22 October.
- **[decided]** **What Files gains:** a media grid (the library's on-screen-only grid and size slider), a large view stepped with the arrow keys, an **inspector** panel on the right (the selection's lineage, tags and "fetched from"; with nothing selected, the open folder's Pull and its input/output assignments), a TAGS section in the sidebar (tag views gathered across `~/Zyme`), input/output badges and "Use as input/output for ▸" menus, and a sidebar section for `io.json` folders outside `~/Zyme`. `Zyme` heads the places. Box selection in list and grid.
- **[decided]** **A folder shows its own pictures**, not its subfolders'. **Tags stay**; their interface (hotkeys for tagging) is refined later.
- **[decided]** **The inspector is shown by default inside `~/Zyme`** and hidden elsewhere until toggled. **List or grid is remembered per folder.**
- **[decided]** **Media features appear only in your own folders** (under home, outside hidden folders): elsewhere Files is a plain file browser. **The picker and save dialogs stay lean**: no inspector, Pull, tags or badges in `--pick` and `--save`.
- **[decided]** **The name stays Files.** The desktop's top-left icon opens Files on `~/Zyme` once the library is retired.
- **Built (#69):** the first step. zyme-files 0.9.0: the library's media grid (size slider, sharp-size thumbnails, rows only for what's on screen and a screen either side), the large view stepped with Left/Right, and list or grid remembered per folder in `<config>/zyme/files.json` (never set: a grid inside `~/Zyme`, a list elsewhere). The library is untouched until [47]. → `components.md`
- **Built (#70):** the second step. zyme-files 0.10.0: the inspector, a 280px column on the right (the info button, I), shown by default inside `~/Zyme`, a toggle holding for the session; in your own folders (under home, outside hidden folders) the selected pictures' tags and one picture's lineage and "fetched from"; elsewhere name, kind, size and modified only. The library's `tags`, `provenance` and `lineage` modules moved into the `zyme-files` library crate; zyme-library 0.10.1 uses them from there. → `components.md`
- **Built (#71):** the third step. zyme-files 0.11.0: TAGS under the places, every tag in `~/Zyme`'s tree with its count of existing pictures (the tree walked once a second, capped at 2000 folders, only changed tag files read); a tag opens a tag view, its pictures from every folder in the media grid, with the large view and the inspector ("show in folder" for one picture), and no new folder, paste or drops. Not in the pickers. → `components.md`
- **Built (#72):** the fourth step. zyme-files 0.12.0: Pull in the inspector with nothing selected, in your own folders (not the trash, tag views or the pickers): a number (50, 1–500) and **pull**, behaviour as the library's (#52): random server images not in the folder or its subfolders, into its top level, provenance in `fetched`, progress and Cancel, one at a time, going on into the folder it started on ("into <folder>"). The library's `pull` module moved into the `zyme-files` lib crate behind a default `pull` feature: Files and the library link `ureq`; the desktop (zyme-shell 0.8.2) turns it off and links no HTTP client. zyme-library 0.10.2 uses the moved module. → `components.md`
- **Built (#73):** the fifth step. zyme-files 0.13.0: input/output badges (`in`/`out`, the library's #54) after a folder's name in your own folders' listing (list; the grid cell's top right corner) and on sidebar rows; **Use as input for ▸** / **Use as output for ▸** in the menu of one selected folder of your own, or of empty space in one (the open folder), and as the inspector's buttons with nothing selected, writing one field through `zyme_io::Watch::set`; ELSEWHERE under the places, the `io.json` folders outside `~/Zyme`. Followed on the one-second tick; not in the pickers. → `components.md`
- **Built (#74):** the last step. `zyme-library` is retired: the crate, its package and `.desktop` entry are gone, and `zyme-desktop` 0.3.0 no longer depends on it. zyme-files 0.14.0: `Zyme` heads the places, above Home, and browsing with no path opens on `~/Zyme` (made if missing). zyme-shell 0.9.0: the desktop's launcher is labelled Files, drawn with Files' glyph `Fi`, and opens `zyme-files ~/Zyme`; its cell keeps the layout key `"library"`. → `apps/library.md` (retired), `components.md`

## 2026-10-22 — Connections: the I/O node graph, built

- **[decided]** **Its own app, Connections** (`zyme-connections`), in `zyme-desktop`, not a view inside the library. *The library shows the config folder by folder; a graph of every app needs a canvas of its own.* Drawn in Slint on winit; it has no input or output, so it isn't in `io.json`.
- **[decided]** **View-only first; editing the wiring later.** *The author will want to rewire by hand, so the graph model (nodes, ports, wires, each wire naming its app and role) is apart from drawing and ports are hit targets of their own: a wire dragged to a folder can be written through `Watch::set` without restructuring.*
- **[decided]** **One node per folder, however many apps use it**, with several wires. *A shared folder is the point of the picture: two apps reading `Default` should meet at one node.* A missing folder is drawn in the alarm hue.
- **[decided]** **Laid out automatically, then placed by hand.** Layered left to right by the longest path (a cycle broken, not hung on); a dragged node stays where it's put, kept in `<config>/zyme/connections.json` by app slug and folder path, never in `io.json` (*moving a node changes the drawing, not the config*); **Re-arrange** forgets the positions.
- **Built (#66):** zyme-connections 0.1.0, `zyme-desktop` 0.2.1. Follows `io.json` through `Watch` on a 1 s tick. → `apps/connections.md`, `components.md`.

## 2026-10-22 — All files dropped; `Zyme` tops the sidebar

- **[decided]** **All files is dropped.** Revises the same day's [decided] "All files is every picture in the home folder and mounted drives" and #50's "the library opens on All files". *It causes more trouble than it's worth: the home-wide index (#55) crawled every mount under `/mnt`, which on the author's workstation is a huge SATA drive and in the VM is the repo shared from the host over 9p; neither may be touched.* Bringing All files back is parked in [39].
- **[decided]** **`~/Zyme` itself is FOLDERS' first row, `Zyme`:** its loose pictures (not its subfolders'), its folders nested beneath it. A folder view in every way (Pull, badges, an app's input or output); its menu has New folder and Show hidden folders but not Rename, Remove from sidebar or Move to trash. *Without All files its loose pictures still need a home.*
- **[decided]** **The library opens on the last folder that was open** (remembered in `library.json`), else `Zyme`; the desktop's launcher opens it the same way, with no argument.
- **Built (#63):** zyme-library 0.10.0. #55's index (`src/index.rs`, `<cache>/zyme/library-index.json`, its rescan thread) is reverted; tags and lineage read the sidebar's trees again, all the way down, with #51's 2000-folder cap. Kept from #55: the grid makes cells and thumbnails only for what's on screen and a screen either side. The last folder is `last_folder` in `library.json`. → `apps/library.md` §2, `components.md`

## 2026-10-22 — All files' home-wide index: built

- **Built (#55):** step 6 of the order below. zyme-library 0.9.0: All files is every PNG, JPEG, WebP and `.zyme` piece in the home folder, on the mounted drives (`/media`, `/mnt`, `/run/media`; `/Volumes`; other drive letters) and in any added folder, newest first, kept by `src/index.rs` on a thread: built at start, saved in `<cache>/zyme/library-index.json` (JSON), shown at once on the next start, rescanned by folder modification times every 10 s (or ten times the last rescan's length, if longer) and at once after the library changes something. Skipped: dot names, the inside of bundles, app data at the home folder's top (`snap`, `~/Library`, `AppData`), Windows' system folders, icon themes (`icons`/`pixmaps` inside a `share`) and package trees (`node_modules`, `site-packages`, `dist-packages`); links to folders aren't followed. The tag list and lineage read the folders the index found records in, replacing [32]'s 2000-folder walk. The grid makes cells and keeps thumbnails only for what's on screen and a screen either side. → `apps/library.md` §2, `components.md`

## 2026-10-22 — Input/output badges in the library: built

- **Built (#54):** step 5 of the order below. zyme-library 0.8.0 reads `io.json` through `zyme-io` 0.3.0's new `Watch` (every entry, re-read on change; writes one field of one app's entry). A folder that's an app's input shows an `in` badge after its name in FOLDERS, an output an `out` badge (mono, hairline box); hovering lists "Input for Promise" and so on. A folder's menu has **Use as input for ▸** and **Use as output for ▸**, each a second `ZMenu` of the apps with the current one checked. Changes made elsewhere show on the 1-second tick. → `apps/library.md` §2, `components.md`

## 2026-10-22 — The I/O config and Promise's settings: built

- **Built (#53):** step 4 of the order below. `<config>/zyme/io.json`, owned by `zyme-io` 0.2.0 (`config.rs`): slug → `{"input"?, "output"}`, an entry added at the defaults when an app first runs, one entry changed per write and the file renamed in whole, re-read when its mtime or size changes. `zyme_files::ops` renames and moves follow into it. A missing input reads `~/Zyme/Default`, a missing output opens Save in the home folder, the setting kept. `.zyme` pieces are drawn whole; Promise (0.4.0) flattens them, `derived_from` the piece's path. Promise's top bar has **Settings**: Input folder and Output folder, each with Choose…. → `apps/promise.md`, `components.md`

## 2026-10-22 — Pull: built

- **Built (#52):** step 3 of the order below. zyme-library 0.7.0: with a folder open, a number (50, 1–500) and **pull** in the header fetch that many random server images whose names aren't anywhere in the folder or its subfolders (case-insensitive, no hashes) into its top level, on a thread of its own, with "Pulling 12 of 50", **cancel** keeping what arrived, and the grid working throughout; disabled on All files and tags ("Open a folder to pull into it"). The server is `pull::SERVER`, the favourites funnel for now. The library links `ureq` (rustls). → `apps/library.md` §2, `components.md`
- **Confirmed [leaning] → built: the provenance record**, changed in shape: `"fetched": {"<file name>": {"url": "<server URL>", "name": "<the server's name>"}}` in `.zyme-library.json`; a bare URL (the #50 shape) is still read. Written by the UI thread as each picture lands, so it never races the tags; an entry whose file has gone is dropped when the file is next saved. *It describes what's present, as decided.* → `apps/library.md` §2

## 2026-10-22 — `~/Zyme`, the library's home: built

- **Built (#51):** step 2 of the order below. zyme-library 0.6.0 makes `~/Zyme` at start (zyme-session 0.1.9 at login too); FOLDERS is `~/Zyme`'s folders as a tree, then the added folders as trees; New folder makes `~/Zyme/untitled folder` and opens its name for renaming; a folder's `ZMenu` offers Rename, Remove from sidebar and Move to trash; All files gathers `~/Zyme`'s loose pictures and every folder in the trees. → `apps/library.md` §2, `components.md`
- **[leaning]** **Remove from sidebar hides a folder inside `~/Zyme` by path** (`"hidden"` in `library.json`), and "Show hidden folders" brings back all of them at once, from the menu of `~/Zyme`'s folders and of the FOLDERS heading. *One entry rather than one per folder keeps the menu short; the heading's copy means they can come back even when every folder is hidden.* A folder below an added one is hidden the same way. → `apps/library.md` §2

## 2026-10-22 — the Pool retired: built

- **Built (#50):** step 1 of the order below. `zyme-pool` is deleted and no crate links an HTTP client; its random draw moved into a new crate, `zyme-io` 0.1.0, and Promise 0.3.0 draws from `~/Zyme/Default` (made if missing). The desktop's Pool icon is the library's launcher (zyme-shell 0.8.0: glyph `Li`, Open only, no drops, its cell under `"library"` in `.zyme-desktop.json`, an old `"pool"` cell read in its place). The library 0.5.0 opens on All files, its sidebar reads All files / FOLDERS / TAGS, and a server URL resolves only through the listed folders' provenance: a new `fetched` map in `.zyme-library.json`, and the old `.zyme-pool.json` files. zyme-files 0.7.0 loses its Pool place, zyme-session 0.1.8 its sync at login, `zbuild iso` its Pool sources, zyme-desktop 0.2.0 its `zyme-pool` dependency. Existing `~/Pool` folders are left as they are. → `core/pool.md` (marked retired), `apps/library.md`, `components.md`
- **[leaning]** **The provenance record is `"fetched": {"<file name>": "<url>"}` in `.zyme-library.json`**, beside the tags; saving tags keeps it, and the file goes only when both are empty. Chosen in #50 so lineage had something to read; [33] (Pull) writes it and may revise the shape. → `apps/library.md` §2

## 2026-10-22 — the Pool is retired: the library pulls from the server, and `~/Zyme`

*From a design conversation. The piece files (`core/pool.md`, `apps/library.md`, `components.md`) are rewritten when the rest of the redesign (input and output folders) is settled; until then this entry is the current truth where they disagree.*

- **[decided]** **The Pool is retired as a concept and a word.** `~/Pool`, `.sources/`, the cap and oldest-first eviction, keep and reject, the "kept" view, "Use as Pool", the Pool's options panel, the sync at login and the `zyme-pool` command all go. The desktop's Pool icon becomes a launcher for the library; Files loses its Pool place. *An app's pictures will come from folders you point it at (next decision), so one OS-wide folder with its own vocabulary has nothing left to do.* Revises every [decided] Pool entry from 14 and 15 October. Promise's random draw (no repeats per session) survives; where it draws from is the input-folder decision, still open.
- **[decided]** **The server is one big flat folder of images on a static VPS**, served with a directory listing and nothing else. The production machine dumps into it now and then; the OS never talks to the production machine. *An air gap, and a server with nothing to set up or keep in step with the OS.* Until the VPS exists, the recursion server's favourites folder stands in for it.
- **[decided]** **One server address, built in, defaulting to the author's VPS**, changeable later in the OS settings (not built yet). The address may sit in the public repo. This revises "a server's address is yours, not the OS's" (14 October).
- **[decided]** **Pulling is a library feature, done by hand.** With a folder open, you choose a number and press Pull: that many random server images that aren't already in the folder or its subfolders, matched by file name, land straight in the folder's top level. Progress shows, you can keep browsing, and a cancel keeps what arrived. Pull is disabled on All files and tag views. No cap, no eviction, no memory of what was pulled: a deleted picture can come back. *Hashes would need the server to publish them and stay in step with the OS; a renamed picture coming back as a duplicate is the lesser problem.*
- **[decided]** **The library links an HTTP client.** Revises "the fetching stays out of apps" (14 October) for the library alone; Promise and the session still carry no networking.
- **[leaning]** **A pulled picture keeps its server URL** as an entry in the folder's `.zyme-library.json`, so lineage still reaches the server and the "fetched from" strip keeps working. It describes what's present, and goes when the file does.
- **[decided]** **`~/Zyme` is the library's home folder**, on every platform. FOLDERS shows its folders as a tree, then any added from elsewhere ("Add folder", as now). "New folder" makes `~/Zyme/untitled folder`. Pictures loose in `~/Zyme` show in All files only. A folder's menu offers **Remove from sidebar** (stop watching) and **Move to trash** (stop watching and trash it). *`~/Library` collides with macOS's own.* Revises "the library has no folder of its own" (`apps/library.md` §2).
- **[decided]** **Each app has one input folder and one output folder, declared in one central config file** (in `<config>/zyme/`). The file is the only truth: an app's own settings, the library ("Use as input for…", "Use as output for…", and a badge on such folders) and the future node graph all read it, write only their own change, atomically, and follow it when it changes. An app with no image input (Promise has one; the brush designer may later, for textures) has no input entry. Each app adds its entry, at the defaults, the first time it runs.
- **[decided]** **The defaults:** every input is `~/Zyme/Default`; each app's output is `~/Zyme/<app>_output` (`~/Zyme/promise_output`). Any folder can be chosen instead. An input reads the folder's subfolders too.
- **[decided]** **An output folder is where Save opens by default**, not where an app writes on its own.
- **[decided]** **Renames follow; a vanished folder falls back.** A folder renamed or moved inside Zyme (library, Files, desktop) is renamed in the config. One that's gone missing outside Zyme falls back to `~/Zyme/Default` for an input, and the app says so; the setting is kept, so it comes back with the folder.
- **[decided]** **`.zyme` pieces can be opened by apps.** An app that understands layers opens them as layers; one that doesn't flattens the piece (`zyme_format::flatten`) and opens the result. So a `.zyme` piece is input material too. Revises "`.zyme` pieces aren't Pool material yet" (15 October). *There's little point in a format of our own if the other apps can't open it.*
- **[decided]** **All files is every picture in the home folder and mounted drives**, `.zyme` pieces included as their flattened thumbnails (as a `.psd` shows in Finder or Explorer), skipping hidden folders and system and app icons. It's kept in a background index rather than rescanned. Revises "a folder is scanned when it's opened, no index" (`apps/library.md`).
- **[idea]** **An I/O node graph app**: a canvas drawing the central config as nodes, one per app with an input on its left and an output on its right, wired to folders, so chains (a folder → Promise → `promise_output` → another app) can be seen and rewired. It edits the same config.
- **Order of the work, agreed:** 1. the library's cleanup (desktop launcher; sidebar All files / FOLDERS tree / TAGS; the Pool removed), 2. `~/Zyme` and New folder, 3. Pull, 4. the config and Promise's settings menu, 5. badges and "Use as input/output for…" in the library, 6. All files' home-wide index, 7. the node graph, later.

## 2026-10-16 — drag and drop: `zyme-files` on the Qt backend, built

- **[decided]** **`zyme-files` runs on Slint's Qt backend** (decided by the author on 16 October from the #39 findings; built in #41). zyme-app 0.3.0 has a `qt` feature (Slint's `backend-qt`) and `zyme_app::init_qt`, which selects Qt and falls back to winit with `femtovg-wgpu` when Qt can't start: built without Qt (a host without Qt's dev files), or no Qt platform plugin for the session, which Qt would abort on. `SLINT_BACKEND` overrides it. `init` itself is unchanged, and every other app stays on it: *a separate function rather than `init` changing with the feature, because a `cargo build` of the workspace unifies features, and the other apps would then run on Qt too.* zyme-files 0.6.0 turns it on and depends on `qt6-wayland` (Qt loads its Wayland plugin with `dlopen`, so cargo-deb can't see it). The build container has `qt6-base-dev`. *Slint builds the Qt backend without Qt when qmake isn't found and fails only when a window opens*, so zyme-app's build script reads qttypes' `DEP_QT_FOUND` and fails a build under `ZYME_REQUIRE_QT`, which `zbuild` sets. → `core/drag-and-drop.md` §2, §7, `crates/zyme-app/`
- **Revised [decided]: the portability rule.** Slint's Qt backend becomes a per-app choice for apps that need native drag and drop; apps still never touch Wayland or X themselves. → `CONTEXT.md` §4.5
- **Revised [decided]: `init` names `femtovg-wgpu`** (13 October). It still does, but that pins only the apps on `init`; Qt-backend apps call `init_qt`. → `crates/zyme-app/src/qt.rs`
- **Revised [decided]: Slint renders through wgpu** (13 October). True for the shell and winit apps. A Qt-backend app has no wgpu surface, so an app that needs a GPU canvas inside Slint stays on winit.
- **[decided]** **Drops from outside a `zyme-files` window move**, as the desktop's do (§2 of the doc); inside one window, move and Ctrl copies as before. *Slint 1.18.1's `DropEvent` gives only Qt's proposed action, and Qt proposes copy for every drag from another process, Ctrl or not.* So Ctrl can't copy a drop from outside, on macOS and Windows either, and a copy-only source (a browser's download) is refused. Both wait on Slint passing modifiers or allowed actions to `can-drop`. → `core/drag-and-drop.md` §2

## 2026-10-15 — drag and drop: `zyme-files` on the Qt backend, run

- **Found (#39):** `zyme-files` on Slint 1.18.1's Qt backend, with its markup unchanged, drags between two of its windows, out to Thunar and in from it, and onto the wallpaper, under Wayfire 0.9 in the VM. `@zyme` looks the same; only the client-side title bar differs. Drops into it copy, because Qt proposes copy for a drag from another program and the target never sees a modifier under wlroots. Preferring move for drags from outside fixes it (tried). Qt 6.8.2 adds about 32 MB to the ISO (xz squashfs; 112 MB installed), once; the package grows 0.1 MB. Start-up and memory are no worse. The Qt backend has no wgpu: no renderer choice, no `require_wgpu_30`, no rendering notifier. → `core/drag-and-drop.md` §6.9
- **[suggested]** **Move `zyme-files` to the Qt backend through a `qt` feature on `zyme-app`** (`init` tries Qt, falls back to winit + `femtovg-wgpu`). The other apps follow when they get drop targets. Drops from outside `zyme-files` prefer move. *It touches the portability rule (Qt is paired with C++), the decision that `init` names `femtovg-wgpu`, and "Slint renders through wgpu"; flagged, not decided.* → `core/drag-and-drop.md` §4, §6.9, §7 step 2

## 2026-10-15 — drag and drop: Slint's Qt backend has it

- **Corrected:** the spike (#24) said only Slint's testing backend implements native drag and drop. **Slint 1.18.1's Qt backend implements both directions** (`QDrag` with the file paths as URLs out, `mime->urls()` into `DropArea`s in; `internal/backends/qt/qt_window.rs`). The spike had read only the winit backend. *The gap is winit's, shared by every winit toolkit (egui, iced, Bevy, Xilem), not Slint's.* From #38. → `core/drag-and-drop.md` §1, §6.1, §6.8
- **[suggested]** **The apps that need drag and drop could run on Slint's Qt backend** instead of waiting for the winit one. Tried in the next spike (#39). → `core/drag-and-drop.md` §4, §7 step 2

## 2026-10-15 — the Pool's views

- **[decided]** **The views are for looking, not for choosing what's pulled.** The Pool stays three views in the library: everything, one for your own material, one per server. Apps always pull from everything; turning a server off in the Pool's options is how you stop it supplying pictures. *One switch for what's pulled, in one place.* Answers "does an app choose a part of the Pool?". → `core/pool.md` §2, §4, `apps/library.md` §2
- **[decided]** **"Yours" is renamed "kept".** *It describes what's there whether you dropped a picture in or kept it from a server, and it reads as the opposite of the server views, which turn over.* → `core/pool.md` §2, `apps/library.md` §2
- **[decided]** **`.zyme` pieces aren't Pool material yet.** The Pool stays PNG, JPEG and WebP, and never goes inside bundles (#19). Revisit once pieces can be flattened for pulls. This settles the [suggested] "files only" (14 October). → `core/pool.md` §2, §3
- **[decided]** **A folder the Pool label has left still shows its frozen server cache** in the library. Built in #26 (zyme-library 0.4.0). → `core/pool.md` §2, `apps/library.md` §2
- **Built:** zyme-library 0.3.2 (the sidebar reads everything / kept / <server>; the empty SERVERS line reads "None: everything in the Pool is kept."), zyme-pool 0.4.2 (`zyme-pool status` says "kept"). From #20, in #25.

## 2026-10-15 — the Pool is a label you can move

- **[decided]** **The Pool is a label on a folder, and you can move it to any folder.** This revises the [decided] "`~/Pool` is a key folder that always exists" (14 October). *If you curate a folder and want to try it as the Pool, you move the label instead of dragging images in and out.* The folder is `"root"` in `<config>/zyme/pool.json`; absent, it's `~/Pool`; a named folder that's gone falls back to `~/Pool`, and `zyme-pool status` says so. → `core/pool.md` §2, `CONTEXT.md` §4
- **[decided]** **The server cache is a spout on the label.** Sync and eviction only touch the current Pool's `.sources/`, and the cap applies only there. A folder the label leaves keeps its images and cache, frozen. → `core/pool.md` §2
- **[leaning]** **Moving the label is refused while a sync is filling the Pool**, so no batch lands in a folder the label has left. A folder inside any `.sources/` can't be the Pool. → `core/pool.md` §7
- **[leaning]** **Apps follow the label on their next pull**, not live: the setting is read on each pull, and the library looks once a second. *The simplest thing that's never stale when it matters.* → `core/pool.md` §7
- **Built:** zyme-pool 0.4.0 (`locate`, `assign`, `zyme-pool use`, `status` shows where), zyme-library 0.3.0 ("Use as Pool" in a folder's right-click menu; the Pool's folder named under POOL; the folder it left joins FOLDERS), zyme-promise 0.1.2 (the empty-Pool message names the folder). 4 new tests. Clippy clean. A real sync into a moved Pool from a local HTTP folder left `~/Pool` byte-identical. "Use as Pool" wasn't clicked by hand. → `core/pool.md` §7

## 2026-10-14 — the Pool, stage 4: its options, on the Pool

- **[decided]** **The Pool's options live on the Pool, in the library**, not in a separate manager app: when nothing is selected, the right panel shows how full it is, the last sync, "sync now", its servers and its limits. *The Pool is like a smart folder, with options of its own; they belong beside it.* This replaces the [decided] "the manager app is settings only" (same day). → `core/pool.md` §2, `apps/library.md` §2
- **[decided]** **The favourites funnel on the zymebox is the one server for now**, a stand-in for a different server infrastructure to come. So no discovering a server's folders. → `core/pool.md` §3
- **[leaning]** **One sync at a time, and each leaves a record** in the cache (`.sync.lock`, `.zyme-sync.json`), so the sync at login and "sync now" can't collide, and any app can show how it's going. → `core/pool.md` §3
- **[leaning]** **The login sync waits for the network** (`zyme-pool sync --wait`: an unreachable server is tried again for up to 90 s). *In the VM it lost the race with the network and failed on name resolution; the panel showed it.* "Sync now" doesn't wait. → `core/pool.md` §3
- **Built:** zyme-pool 0.3.1 (`config` and `status` outside the `sync` feature; lock; last-sync record; `status` shows both; `sync --wait`), zyme-session 0.1.7 (syncs with `--wait`), zyme-library 0.2.0 (the panel; "sync now" runs `zyme-pool sync`; follows any sync once a second). 4 new tests. Clippy clean. Two real syncs from the favourites; the panel was seen live during and after. `--wait` was tested against a server that came up 8 s late. In the live ISO the login sync fetched 100 and the library showed the panel. "Sync now" wasn't clicked by hand. → `core/pool.md` §7

## 2026-10-14 — everything in the ISO, and the Pool on the desktop

- **[decided]** **A Pool folder on the desktop.** It sits at top left on the wallpaper, in the session and the contained world alike, and a double-click opens the library on the Pool (`zyme-library --pool`). *The library, not Files, because Files hides the server cache.* → `core/pool.md` §7, `components.md`
- **[decided]** **`zbuild iso` puts the build machine's Pool sources in the live user's home**, so a live session fills its Pool at login. *The address stays out of the repo but is in the ISO, so an ISO built this way isn't for sharing.* `ZBUILD_POOL_CONFIG=none` leaves them out. → `core/distro.md` §2
- **Built and booted:** zyme-shell 0.4.2 (desktop icons), zyme-library `--pool`. The live ISO booted in `zvm live`. It synced 50 favourites at login, Library showed them under POOL, and Promise imported from them. The folder was seen on the host (the shell's window) and in the VM; its double-click hasn't been tried anywhere yet. → `core/distro.md` §7

## 2026-10-14 — the Pool, stage 3: curating in the library

- **[decided]** **Provenance lives beside the file.** The Pool's top folder gets a `.zyme-pool.json` too, recording where kept images came from, in the same format as a source cache's. *So a kept image still knows its server, and a pulled layer still records the server URL.* → `core/pool.md` §3
- **[leaning]** **Keep** moves a picture from a server's cache to the Pool's top folder, taking its tags along. **Reject** deletes it and drops its tags. Both mark it gone in the cache, and both act only on pictures from a server. → `core/pool.md` §3, `apps/library.md` §2
- **[decided]** **A server URL in `derived_from` leads into the Pool**: to the Pool's copy while there is one, otherwise "on the server, not in the Pool". This answers the open question in `core/pool.md` §4. → `apps/library.md` §2
- **Built:** `zyme_pool::curate` (`keep`, `reject`, `find`, `origin_of`, `source_of`); the library's POOL section and keep and reject; lineage through URLs. Versions: zyme-pool 0.2.1, zyme-library 0.1.1, zyme-promise 0.1.1. Tested: keep with a name clash, provenance and the gone mark; reject; your own pictures untouchable (3 tests in `zyme-pool`, 14 in all). Lineage: a URL into the Pool, a URL that isn't there, and a picture's "fetched from" strip (1 test). Through the library's own code: the Pool's counts, keep moving tags and keeping the selection, reject leaving your own alone (3 tests, 17 in the crate). Clippy clean. The sidebar was checked in a live window against a Pool of the server's favourites. Not yet clicked through by hand.

## 2026-10-14 — the Pool, stage 2: syncing from servers

- **[decided]** **The first source is the recursion server's favourites**, served through a Tailscale funnel. It's added on this machine, in `~/.config/zyme/pool.json`, not in the repo. → `core/pool.md` §3
- **[leaning]** Built as suggested, with refinements:
  - a source is an HTTP folder, read through its `index.json` or else its directory listing;
  - one 2 GB cap across all sources;
  - each sync fetches a random batch of 50 per source;
  - when over the cap, the oldest fetched goes first and is forgotten;
  - an image that leaves the cache any other way is marked `gone` and never fetched again;
  - the session syncs once at login rather than on a timer.

  → `core/pool.md` §3
- **[decided]** **The fetching stays out of apps:** it's behind `zyme-pool`'s `sync` feature, so Promise and the session link no HTTP client.
- **Built:** `zyme-pool` 0.2.0, the command and the provenance file; `zyme-session` 0.1.4 runs a sync at login; `zyme-desktop` 0.1.5 installs `zyme-pool`. Tested: an index in every shape, a directory listing with links that must be skipped, naming sources from their URL, eviction oldest first, kept or rejected images remembered, a cached image deriving from its server (6 new tests, 11 in the crate); Clippy clean; a real sync from the favourites (597 listed, 50 fetched, 31 MB) and a scratch sync with a tiny cap to watch eviction. Not yet run from a real Zyme session.

## 2026-10-14 — the Promise MVP

- **[decided]** **Pixels are worked on the CPU, a gesture at a time, and only what changed is flattened again.** Slint draws the result through wgpu. *Each gesture touches a small area, so the CPU is the simplest thing that works; a GPU path can come later for slow machines.* `zyme-format` gains `flatten_area` for it. → `apps/promise.md` §7, `core/file-format.md` §7
- **[leaning]** First budgets: blur 12, noise 6, erase 16, smudge 10, warp 5, imports 8. A 1600 × 2000 canvas on white paper. → `apps/promise.md` §3
- **[decided]** Dabs pile up within a stroke (source-over) but never past its strength. *Taking the strongest dab instead left a beaded line.*
- **Built:** `crates/zyme-promise/`, in `zyme-desktop` 0.1.4. Tested: budgets running out, dab shape and even spacing, blur, noise and erase, smudge doing nothing when pressed still and carrying colour when dragged, an unbent warp changing nothing, the surface passing through a dragged node, a pushed edge growing the layer, a warp costing a stroke only if it bends, moving costing nothing (17 tests); `flatten_area` matching `flatten` (1 test); Clippy clean. A real session of every gesture, on pictures from a scratch Pool, rendered and checked by eye; the window checked empty. Not yet clicked through by hand.

## 2026-10-14 — the Pool

- **[decided]** **`~/Pool` is a key OS folder that always exists, and every random pull comes from it.** A manager fills it from servers in batches, as a cache whose size you set. You can add your own material by hand and choose not to pull from any server. Routing and curation are the manager's job. → `core/pool.md`, `CONTEXT.md` §4.7
- **[decided]** The Pool replaces the Phase 6 sync client, and its first stages move into Phase 1, since Promise imports from it. → `CONTEXT.md` §6, `components.md`
- **[decided]** **`~/Pool` is visible; the cache is `~/Pool/.sources/<source>/`**, and the manager never touches anything outside it. → `core/pool.md` §2
- **[decided]** **A layer pulled from the cache gets the server's URL or ID as `derived_from`**, not a Pool path. *This answers the open lineage-target question for server images only.* → `core/pool.md` §2, `CONTEXT.md` §8
- **[decided]** **Pulling uses nothing up**, with no repeats per session. **Browsing and curating happen in the library**; the manager app is settings only. → `core/pool.md` §2
- **Built, stage 1:** `crates/zyme-pool/`, the folder and the pull. `zyme-session` makes `~/Pool` at login (0.1.3). Everything in `~/Pool` counts for now, subfolders and the cache included. Tested: what counts and what's skipped, an empty Pool, every image once per round with no back-to-back repeat, a single image, a file dropped in mid-session (5 tests); Clippy clean. Not yet tried at a real login.
- **[suggested]** The rest: HTTP folder sources, a size cap with oldest-first eviction, a sync timer, keep by moving and reject by hash, provenance in `.zyme-pool.json`. → `core/pool.md` §3

## 2026-10-14 — Promise: how it decays

- **[decided]** A use is a stroke; budgets reset per composition; a spent tool is disabled for the rest of the piece without ending it; blend modes and layer moves are free; import is a blind random drop from the Pool. → `apps/promise.md` §2
- **[idea]** The tool itself getting worse as it wears, not just its button. Noted, not for the MVP. → `apps/promise.md` §5

## 2026-10-14 — Promise, a collage tool with no undo

- **[decided]** **A new app, Promise** (working title): a collage tool with no undo, where each tool has a limited number of uses per composition and its button wears away. *It's also the first app that makes `.zyme` pieces, which gives the library real lineage.* → `apps/promise.md`
- **[decided]** **Its tools, ported from Zyme Draw without ML:** one blur brush, noise, erase to transparency, smudge, warp on the current layer, random import as a new layer, and blend modes. All are menu items on screen, as in Photoshop. → `apps/promise.md` §2
- **[decided]** **Blend modes stay the format's five.** *Zyme Draw's overlay, color and soft-light would change `core/file-format.md`'s fixed set.* → `apps/promise.md` §2
- **[leaning]** No-undo as tool behaviour, as `CONTEXT.md` §8 item 5 suggests. → `apps/promise.md` §3
- **[open]** How the decay works: what counts as a use, per piece or for life, how wear shows, whether running out ends the piece. And the constraint tag: it's `other` for now. → `apps/promise.md` §4

## 2026-10-14 — tags in the library

- **[decided]** **A tag is a plain word**, up to 64 characters, matched without regard to case and kept in its first spelling. No groups, hierarchy or colour yet. → `apps/library.md` §2
- **[decided]** **A tag gathers its pictures from every folder.** The sidebar lists every tag in use, with a count of existing pictures. → `apps/library.md` §2
- **[decided]** **Tags apply to a multi-selection** (Ctrl/Shift-click as in Files, Ctrl+A, Esc); a tag only some of the selection has shows as "n of m".
- **[decided]** **The tag file is removed once a folder has no tags**, and **a newer tag file is never written over.** *A folder you stop tagging is left as it was; a newer library's data isn't lost to an older one.*
- **[decided]** **The size control moves to the status line at the bottom right**, as in Eagle. *In the header it squeezed the right panel off a tiled window.*
- **Built:** `crates/zyme-library/src/tags.rs` and the tag UI. Tested: plain words, add and remove across case, the file appearing and disappearing, newer files left alone, counts across folders that skip missing pictures, gathering from every folder (6 new tests, 13 in the crate); Clippy clean; the folder view with a multi-selection and the tag view across two folders rendered in a live window. Not yet clicked through by hand: typing a tag, the × buttons, Ctrl/Shift-click.

---

## 2026-10-14 — the library's data model

- **[decided]** **The files are the truth; any index is a cache.** The library reads lineage from the manifests and can rebuild everything else from the folder. Ratings, tags and annotations, when they come, live on disk beside the files; their exact form (a sidecar per item or per folder) is open until the library needs them. *Closes `CONTEXT.md` §8 "Library data model". Moving or backing up a folder moves its history with it.* → `CONTEXT.md` §4.3
- **[decided]** **Tags organise, lineage explains**, revising the 25 September **[decided]** "lineage beats tags". *Eagle's way of organising is right; what Zyme adds is ancestry.* → `CONTEXT.md` §4.3, §5, `apps/library.md`
- **[decided]** **The library is the folders you add** to its sidebar, from anywhere; nothing is imported or copied. Thumbnails scale from icons to large, as in Eagle. → `apps/library.md`
- **Built:** `zyme-thumbs`, the thumbnailer moved out of `zyme-files` so the library can share it. It now makes the spec's `large` (256px) and `x-large` (512px) sizes as well as `normal`, returns a plain `RgbaImage` rather than a Slint buffer (no UI toolkit in the crate), and owns `is_bundle`, since it's the crate that knows every kind of Zyme picture. → `crates/zyme-thumbs/`
- **Built:** `zyme_app::pick_folder`, on `zyme-files --pick --folder`: only folders are shown, a double-click goes in, and **choose** returns the selected folder or else the open one, as macOS folder pickers do. *The library adds folders to its sidebar through it.* → `crates/zyme-app/src/lib.rs`, `crates/zyme-files/src/main.rs`
- **Built:** `zyme-library`, the first cut: folders added through `pick_folder` and kept as a setting, a grid scaling from 64 to 512px with thumbnails at the matching cache size, a large view read on a worker thread, and a lineage panel with one strip for the piece and one per sourced layer. It joins `zyme-desktop` (0.1.3): it's light, with no GPU work of its own. → `crates/zyme-library/`, `build/meta/zyme-desktop/`
- Tested: settings round trip, which files a scan picks up, lineage through relative and absolute paths, dead ends, loops and layer strips (7 tests); Clippy clean; the grid with the lineage panel and the large view rendered in a live window from a sample folder. Not yet clicked through by hand: adding and removing folders, and the size control.
- **[decided]** It shows `.zyme` and flat images; `derived_from` is tried as a path and otherwise shown as text; tags (second cut) live in a hidden `.zyme-library.json` per folder; thumbnails are shared with `zyme-files` through one crate and cache.

---

## 2026-10-14 — the `.zyme` MVP moves into Phase 1

- **[decided]** **The `.zyme` MVP is Phase 1 work, not Phase 2**, closing `CONTEXT.md` §8 item 1 and §9 item 1. *Both Phase 1 apps need it, and the library's premise is lineage, which is the hardest thing to retrofit.* → `CONTEXT.md` §6, `core/file-format.md`
- **[decided]** **The manifest is JSON, the MVP bundle is a bare directory (zipped later by a pack step), and lineage is a free string, `derived_from`.** *These were the [suggested] defaults, and `.zbrush` already works this way, so both formats share one set of habits.* → `core/file-format.md` §2
- **[decided]** **Chunks are named by their BLAKE3 hash.** *Fast on a Pi, a small pure-Rust crate, with Swift and TypeScript ports.*
- **[decided]** **Layers are positioned**: their own size plus an `x`/`y` offset. *A small cut-out stays small, and moving a layer rewrites only the manifest.*
- **[decided]** **Blend modes are `normal`, `multiply`, `screen`, `darken`, `lighten`**; an unknown mode reads as `normal`.
- **[leaning]** Chunks are 8-bit RGBA PNGs, sRGB, straight alpha; the hash is over the PNG file's bytes; layers carry `visible`; flattening happens in sRGB space with the W3C formulas; saving writes new chunks, then renames a temp manifest into place. → `core/file-format.md` §3
- **Written:** `core/file-format.md`, the spec referenced since the consolidation but never brought into the repo.
- **Built:** `zyme-format`: the types, `load_manifest`, `load`, `save`, `flatten`, `open` (a `.zyme`, or a PNG/JPEG as one layer with its path as lineage) and `export`. → `crates/zyme-format/`
- **[decided]** **A layer's pixels are only reachable through `pixels_mut`/`set_pixels`, which forget its chunk.** *Saving then knows what changed without a dirty flag every app would have to remember to set.*
- **[decided]** **Loading checks every chunk against its hash, and chunk names must be 64 hex characters.** *A damaged chunk is refused instead of shown wrong, and a manifest can't name a path outside the bundle.*
- **[decided]** **JPEG export flattens onto white.** *JPEG has no alpha, and the colour under a transparent pixel is arbitrary; white is the paper.*
- **[decided]** **`zyme-files` treats `.zyme` and `.zbrush` bundles as single files**, closing that part of the 13 October [open] item. A directory with one of those extensions and a `manifest.json` is listed among the files (size: everything inside it), picked, copied, moved and trashed whole, and never gone into; a paste onto a taken name gives `collage 2.zyme`. A directory with the extension but no manifest stays a folder. *A chunk folder of hash names is nothing a person should navigate; macOS treats `.app` bundles the same way.* → `crates/zyme-files/src/listing.rs`
- **[decided]** **Bundles get thumbnails**: a `.zyme` flattened, a `.zbrush` showing its stored mask (white is full effect), cached like any other file. A bundle's time is its directory's, which moves whenever a save renames a new manifest or mask into it. *Answers the 13 October [open] item on bundle thumbnails; the 256px size and the `fail/` record are still open.* → `crates/zyme-files/src/thumbs.rs`
- Opening a bundle with a double-click still goes to the platform's default app, which sees a directory. Zyme's own "open with" (13 October, [leaning]) is what fixes that, once an app opens `.zyme`.
- **[leaning]** **Brush bundles take the extension `.zb`, not `.zbrush`**, which reads as Maxon's ZBrush, a well-known 3D sculpting tool. Every mention of `.zbrush` above and in earlier entries now means `.zb`. The manifest key `zyme_brush` and the crate name `zyme-brush` stay. *No brushes had been saved yet, so nothing needed migrating.* → `core/brush-format.md`, `crates/zyme-brush/`
- Tested: round trip, unchanged layers keeping their chunk, shared chunks, save-as, missing and unknown fields, version, bad names, damaged chunks, blends with clipping, opacity, flat import and JPEG export (12 tests); Clippy clean. In `zyme-files`: bundles listing as files, bundle paste names and decoding both bundle kinds, plus the list view checked by eye in a live window. The grid with bundle thumbnails wasn't clicked through by hand; the thumbnails themselves were rendered and checked.

---

## 2026-10-13 — Files, and foot as the terminal

- **[decided]** **The terminal is Debian's `foot`, themed, not built.** *A terminal is a large, solved problem (PTYs, escape sequences, Unicode width, font shaping) and not where Zyme differs. foot is in trixie (1.21), Wayland-native and small, and everything visible is set from one `foot.ini`.* It isn't a Zyme app, so the portability rule doesn't apply: the terminal is Linux-only, and the contained world leaves terminals to the host. → `build/meta/zyme-terminal/`
- **[decided]** **`zyme-terminal` is a no-code package in `build/meta/`**: a launcher (`zyme-terminal`, which runs `foot --app-id=zyme-terminal`), a start-menu entry (glyph `Te`) and `foot.ini`. A person's own `~/.config/foot/foot.ini` wins over Zyme's. *Extends "metapackages are bare control files": `build/meta/` now holds any package with no code.* → `core/distro.md`, `build/zbuild`
- **[leaning]** **The terminal's palette is monochrome plus the alarm.** All eight colours are greys between ground and ink except red, which is `#A9FF00`, so errors and deleted lines are the only colour. *The desktop is monochrome and spends its one hue on failure (Paper principles 01, 05).* The font is JetBrains Mono (`fonts-jetbrains-mono`), as for every changing value.
- **[decided]** **Zyme builds its own file browser, `zyme-files`**, closing the [idea] of the brush designer entry. *A themed GTK or Qt file manager would pull a toolkit into the core and still look like that toolkit; `pick_file` needs one that's the same on every platform.* Its behaviour is deliberately conventional: places, breadcrumbs, back/forward/up (Alt+arrows, Backspace), list and grid views (Ctrl+1/2), sortable columns with folders first and natural order (`scan 2` before `scan 10`), a filter (Ctrl+F), click, Ctrl- and Shift-selection, arrow keys, Enter, F2 rename, Ctrl+Shift+N new folder, Ctrl+C/X/V, Delete to trash, Ctrl+H hidden files, F5 refresh. → `crates/zyme-files/`
- **[decided]** **`pick_file` opens `zyme-files --pick` on every platform.** The picker prints the chosen path and exits 0, or exits 1 on cancel; it shows folders and matching files only. The platform dialog (rfd) remains only as a fallback where `zyme-files` isn't installed. *This makes picking work on the live ISO, which has no portal.* → `crates/zyme-app/src/lib.rs`
- **[decided]** **No typed path**, keeping "files are chosen with a button": you move with places, breadcrumbs and double-clicks. The breadcrumbs keep the deep end visible.
- **[decided]** **Nothing floats here either.** Rename and new folder ask in a fixed strip under the toolbar, and an error stays in the status line, in the alarm hue, until the next action replaces it.
- **[decided]** **The browser never overwrites.** A rename onto a taken name is refused; a paste onto one gets a free name (`scan 2.png`). Delete moves to the platform's trash (`trash` crate: freedesktop on Linux); there's no permanent delete yet. Copies and moves run on a worker thread.
- **[decided]** **A folder is a drawn hairline folder, an exception to "glyphs are type, not icons" (Paper principle 06)** until the author designs the icons. In the grid a file shows its extension as type (`PNG`); in the list it gets the start menu's `—`.
- **[decided]** **`ZField` gains `focus-input()`, and its selected text inverts (ink on ground)** rather than taking the platform's blue. → `crates/zyme-app/ui/controls.slint`
- **[open]** Opening a file goes to the platform's default app (`open`: `xdg-open` on Linux). The ISO has no `xdg-utils` and no Zyme app declares a `MimeType`, so on the ISO double-clicking a file does nothing yet beyond an error. **[leaning]** Zyme's own "open with": Files reads the same `.desktop` registry as the shell, apps declare `MimeType=`, and it's the same on every platform. Worth doing once an app opens images (a viewer, the library).
- **[open]** Thumbnails for `.zyme` and `.zbrush` (render the stored mask), a "large" 256px size, and a `fail/` record so an unreadable file isn't retried every visit.
- **[decided]** **The grid shows thumbnails**, made on worker threads (half the cores, at most four, so two on a Pi) only while the grid is on, first-on-screen first; a new folder drops the old queue. They're cached the freedesktop way: 128px PNGs in `<cache>/thumbnails/normal/`, named by the MD5 of the file URI, with `Thumb::URI` and `Thumb::MTime`, so Linux tools share them and a changed file is redone. PNG, JPEG, GIF, WebP, TIFF and BMP. *The work carries the colour (Paper principle 01): the grid is where it should show.* → `crates/zyme-files/src/thumbs.rs`
- **[decided]** **No `xdg-utils` in the core.** *`xdg-open` only consults `.desktop` MimeType entries, which no Zyme app declares yet, and the ISO installs Recommends, which here means Perl modules and X11 utilities. It would find nothing.* Opening files will go through Zyme's own registry instead.
- **[open]** A context menu, drag and drop, a trash place, watching the folder for changes, a system clipboard, and `.zbrush` bundles shown as files rather than folders. The list isn't virtualised, so folders with many thousands of entries will be slow.
- Tested: unit tests for ordering, labels, paste, rename, new folder, the URI encoding, the spec's MD5 example and the cache round trip; Clippy clean; the four states (list, grid, picker, rename with an error) and the grid with real thumbnails rendered offscreen and checked against the Paper language; `foot.ini` checked with `foot --check-config`. Not yet clicked through by hand in the session or the VM.

---

## 2026-10-13 — the brush designer MVP

- **Built:** `zyme-brush` (the format: manifest, 16-bit mask, load/save, the XDG brush directories; no GPU) and `zyme-brush-designer` (brushes on the left, the mask in the middle, the step stack on the right). It's in `zyme-desktop`: it's a light app (small compute passes, no ML), so it belongs to the core. → `crates/zyme-brush/`, `crates/zyme-brush-designer/`
- **[decided]** **The designer renders on its own wgpu device and reads the mask back**, rather than sharing Slint's. *A 512 × 512 mask is a 1 MB copy, and it keeps the renderer independent of the UI toolkit (`CONTEXT.md` §8, item 2 is only [leaning]).* One compute pass per step, each writing a fresh buffer, in `steps.wgsl`.
- **[decided]** **The recipe is a source plus a list of steps**, so "a source comes first" can't be broken. Noise is value or Perlin, and fBm is just octaves above one. The shape is a centred ellipse.
- **[decided]** **Brushes are listed and saved without a file dialog**: the designer lists the brush directories and saves into yours.
- **[decided]** **Files are chosen with a button, never a typed path.** Every app goes through `zyme_app::pick_file`, the one place **Zyme's own file browser** will plug in once it's designed. Until then it opens the platform's dialog (rfd: the XDG portal on Linux, native on macOS and Windows). *The live ISO has no portal, so the button finds nothing there yet; adding a portal would pull GTK into the core.* → `crates/zyme-app/src/lib.rs`
- **[decided]** **Choices are rows of toggles, one selected**, not buttons that cycle: the source kind, the noise type and the combine mode all show every option.
- **[decided]** **Noise and image sources have a vignette** (on by default, 0.4), fading to black inside the mask's inscribed ellipse, so an exported brush never has square edges. The outermost pixels are always fully black. → `core/brush-format.md`
- **[decided]** **Saving builds the bundle beside the old one and swaps it in**, so a failed save leaves the old brush intact. Image sources are copied into `inputs/`. Saving an opened brush under a new name sets `derived_from` to the old name.
- **[decided]** **`ZButton`, `ZSlider` and `ZField` live in `@zyme/controls.slint`**, the first shared controls. *The next app gets them for free; the shell can move onto them later.*
- **[idea]** A Zyme file browser, which `pick_file` would open on every platform, the contained world included.
- **[open]** Masks are fixed at 512 × 512. Opening a brush re-renders its recipe rather than showing the stored mask, which leaves "recipe versus mask drift" (`core/brush-format.md` §4) live.
- Tested on Hyprland: the window opens and renders. A GPU test renders every step and an image source, another checks the vignette blacks out the edges, then saves, reopens and re-renders to the identical mask, with the image found inside the bundle. Clicking through the UI by hand hasn't been done yet.

---

## 2026-10-13 — the brush format: a brush is a mask

- **[decided]** **A brush is a greyscale mask, not an operator.** The brush designer is a simple shader tool that builds masks from noise or image inputs; brushes are images in their own format, as in Photoshop. *Supersedes `CONTEXT.md` §5's "a small operator: what it samples, how it displaces", and a first draft of the spec written the same day (an operator chain over named inputs, run as dabs with per-dab jitter), which described how an app uses a brush rather than what a brush is.* → `core/brush-format.md`, `CONTEXT.md` §5, §8
- **[decided]** **What a brush does is each app's call**, and differs between apps: erase, smudge, displace, stamp, spacing, pressure. The format carries none of it.
- **[decided]** **Desktop Zyme (the card app) is one opinion of one tool, not a model for the stack.** Its concepts don't shape other tools. The card question in §8, item 3 is struck rather than answered.
- **[decided]** A brush file holds **the rendered mask plus an optional recipe** (so the designer can reopen it); **one mask per brush**; a **bundle like `.zyme`** (manifest, mask, recipe); the designer builds masks as a **linear stack of steps** (node graph later); lineage is an optional free string, `derived_from`.
- **[decided]** **No usage hints** in a brush, not even defaults apps may ignore; **masks are 16-bit greyscale** for now; **no importing** Photoshop, GIMP or Krita brushes (images still come in as a recipe source). *A hint is where behaviour creeps into the format.*
- **[leaning]** `.zbrush` bundles with a JSON manifest (`"zyme_brush": 1`, name, size), a 16-bit greyscale `mask.png` (white = full effect), `recipe.json` owned by the designer, and copied-in `inputs/`. Noise steps store their seed so recipes re-render the same mask. A small `zyme-brush` crate (format only, no GPU) for every app; the recipe renderer lives in the designer.

---

## 2026-10-13 — the app template: zyme-app and `zbuild new`

- **[leaning]** **Apps are built on Slint, like the shell** (`CONTEXT.md` §8, item 2, was [open]). *One house style from the first app; the tokens already exist in .slint. The canvas spike for the brush designer can still overturn it.* → `CONTEXT.md` §8
- **[decided]** **`zyme-app` is the crate every app links.** Its `ui/` is a Slint library imported as `@zyme`: `Theme` (the desktop-language tokens), `AppWindow` (the base window: ground, Inter) and the embedded fonts, moved from the shell so there's one copy. `zyme_app::init(env!("CARGO_PKG_NAME"))` comes first in `main`. *One name everywhere: crate, package, binary, `.desktop` file and `app_id`.* → `crates/zyme-app/`
- **[decided]** **The library's path reaches each app's build script through Cargo's `links` metadata** (`DEP_ZYME_APP_UI`), which the app maps to `@zyme`. *A shared build helper would need zyme-app as a build-dependency, compiling Slint twice.*
- **[decided]** **`init` selects the winit backend with the `femtovg-wgpu` renderer by name** before setting the app id. *`set_xdg_app_id` fails with "No default Slint platform was selected" before a platform exists (zyme-hello only worked by calling it after creating its window), and ~~naming the renderer pins every app to wgpu whatever features Cargo unifies~~.* *Revised 16 October 2026: naming the renderer pins every app on `init` to wgpu whatever features Cargo unifies. An app with `zyme-app`'s `qt` feature calls `init_qt` instead, which runs on Slint's Qt backend and falls back to `init` (see 16 October).*
- **[decided]** **The shell takes the shared tokens from `@zyme`** and keeps its own measurements (bar, taskbar, start menu, micro cell) in a `Metrics` global. Slint and its features are now `[workspace.dependencies]`.
- **[decided]** **`build/zbuild new <slug> [name] [glyph]`** copies `build/template/` to `crates/zyme-<slug>/`: a Cargo.toml with deb metadata, the build script, a `main.rs`, an `AppWindow` with the name as its label, and a `.desktop` entry. The defaults give `brush-designer` the name "Brush Designer" and the glyph `Br`. *The template lives outside `crates/` so it never joins the workspace.* `zbuild` now packages only crates with `[package.metadata.deb]`, so libraries are skipped. → `build/template/`, `build/zbuild`
- **Checked: Slint 1.18.1 (the latest) still creates its wgpu instance with `display: None`** on every path (`i-slint-core/graphics/wgpu_30.rs`), so GL-only machines still need `SLINT_WGPU_CPU=1`. Closes the [open] from the session entry for this release. *A fix at app level would mean supplying our own instance (`WGPUConfiguration::Manual`) on a second Wayland connection to winit's, which EGL doesn't support.* Recheck on each Slint upgrade.
- Tested on Hyprland: a generated `zyme-brush-designer` and `zyme-hello` both open in the desktop language with the embedded fonts, under their own `app_id`s. Clippy clean. The test crate was removed afterwards.

---

## 2026-10-13 — build philosophy: a lightweight core, optional extras

- **[decided]** **Build the light, essential version first and scale up from there.** The core (session, shell, Zyme's own simple apps and utilities) must run on cheap hardware. Core apps avoid ML runtimes (ONNX, CUDA, LLMs), intense GPU work and external dependencies. *A small core can run on cheap hardware and be sold pre-installed; heavy software can't scale down.* → `CONTEXT.md` §2 (principle 10), §4.2
- **[decided]** **Heavier apps are optional extras**, offered at first install on machines that can run them. The core never depends on them. An extra that finds the hardware lacking turns those features off and keeps the rest, as Zyme Draw already does with its ONNX and CUDA features. → `CONTEXT.md` §4.2, `components.md`
- **[decided]** **Blender moves from the core distro to the extras.** This overrides "Blender ships with the distro" (§5). → `CONTEXT.md` §5, `core/distro.md`
- **[idea]** A **Raspberry Pi 5** or small affordable desktop sold with Zyme OS pre-installed; the author's **Pi 4B**s as the stress test. **[open]** That needs arm64 builds and a Pi image. → `CONTEXT.md` §8, `core/distro.md`
- **[leaning]** SANE and CUPS stay in the core: they're drivers, and the pass-through principle depends on them.
- **[open]** How extras are offered at install, a resource budget for the core, and which tier desktop Zyme (Electron) belongs to. → `CONTEXT.md` §8

---

## 2026-10-13 — the session: Wayfire, zyme-session and zyme-desktop

- **[decided]** **The compositor is Wayfire**, closing the [open] "Wayfire or River?". *A floating window manager fits the Windows-style taskbar and start menu. Wayfire 0.9 is packaged in trixie, while River isn't (we'd be packaging Zig and River ourselves). It supports `wlr-layer-shell` and `wlr-foreign-toplevel-management`. Its effects are plugins, so the session doesn't load them.* labwc (also in trixie, Openbox-style) was the strongest alternative and stays the fallback. → `CONTEXT.md` §4.2, `core/distro.md`
- **[decided]** **`zyme-session`** is a small launcher plus Wayfire's config. It sets `XDG_CURRENT_DESKTOP=Zyme`, logs to `~/.local/state/zyme/session.log`, and becomes Wayfire with `/usr/share/zyme-session/wayfire.ini`. The config loads only window management (autostart, command, foreign-toplevel, decoration, move/resize/place, Alt+Tab), one workspace, wf-shell off, Ctrl+Space bound to `pkill -USR1 -x zyme-shell`. → `crates/zyme-session/`
- **[decided]** **The session starts from a console login on tty1** (`/etc/profile.d/zyme-session.sh`), not a display manager. *The live ISO already autologs in there; SSH and other consoles keep a plain shell; quitting the session falls back to one.* A `wayland-sessions/zyme.desktop` is shipped for a greeter later.
- **[decided]** **`zyme-desktop` is a bare `DEBIAN/control` in `build/meta/`**, built by `dpkg-deb` in `zbuild`. *A metapackage has no code, so a Rust crate would be an empty program.* The ISO's package list names only `zyme-desktop`. Blender and SANE/CUPS are left out for now so the ISO stays small.
- **[decided]** **The session sets `SLINT_WGPU_CPU=1`.** Slint's window renderer creates wgpu without the Wayland display connection, and wgpu's OpenGL backend needs it there, so on a GL-only GPU (the VM's virgl) a Slint app finds no adapter and never draws. Slint also refuses CPU adapters unless this variable is set. With it, apps fall back to lavapipe (Mesa's CPU Vulkan, already a dependency); wgpu ranks CPU adapters last, so Vulkan GPUs are unaffected. *Rejected: a per-app fallback in code (every app would carry it) and forcing `WGPU_BACKEND` (would override real GPUs).* **[open]** The app template (step 5) should check whether a newer Slint passes the display, so GL-only machines get the GPU.
- Wayfire sends everything it autostarts to `/dev/null`, so the shell's autostart line redirects to `$ZYME_SESSION_LOG`.
- Tested in `zvm live` from a fresh ISO: boots into the session on virgl and on llvmpipe; Ctrl+Space, typing, Enter (zyme-hello opens centred, taskbar cell appears focused), Alt+F4 (cell goes) and Esc all work. **[open]** Wayfire's own title bars don't match the shell's look.

---

## 2026-10-13 — the shell's layer-shell mode

- **[decided]** **`zyme-shell --panels` puts each piece on its own `wlr-layer-shell` surface:** the wallpaper on the background layer; the top bar and taskbar on the top layer, with their height reserved so windows keep clear; the start menu on the overlay layer, only while open, holding the keyboard. The default (no flag) stays the one ordinary window, which is the contained world's shape and the quick dev loop. *This is how the session will run on River or Wayfire, and it works on the Hyprland dev host today.* → `crates/zyme-shell/src/panels.rs`
- **[decided]** **It's a small custom Slint platform, still drawing through wgpu.** winit can't make layer surfaces. smithay-client-toolkit talks to the compositor, and Slint's FemtoVG wgpu texture renderer (`unstable-wgpu-30`) draws each surface. *Same renderer as the windowed mode, so the portability rule holds; the Linux-only part stays in the thin platform layer (§4.2).* Rejected: `layer-shika` (AGPL, and a second abstraction over Slint) and a software renderer (would leave wgpu).
- **[decided]** **One `ShellState` global is the shell's state, owned by Rust.** Every surface has its own copy and Rust keeps them in step, so the start menu (its own surface) and its button (on the taskbar) agree. The Slint side only asks (`set-start-open`, `launch`, `activate`).
- **[decided]** **The start-menu shortcut belongs to the compositor.** A layer-shell client can't grab global keys, so the session binds Ctrl+Space to `pkill -USR1 -x zyme-shell`; SIGUSR1 toggles the menu in either mode.
- The taskbar surface is 36px taller than the bar and transparent above it, so a cell's hover tag has room; only the bar's 44px take input or space. Apps the shell started are now reaped once a second, with no thread per process.
- The build container adds **`libxkbcommon-dev`** (sctk's keymaps). → `build/Containerfile`
- Tested on Hyprland: the panels map and windows keep clear of them; the window list, hover tag, SIGUSR1 toggle, typing to filter, Enter to launch and Esc all work. Mouse clicks weren't driven by the tests. **[open]** All panels go on one output (the first one a panel lands on); one set per monitor comes later. Memory: ~340 MB resident in panels mode against ~200 MB windowed (debug build; GPU driver and the full-screen wallpaper surface).

---

## 2026-10-13 — the taskbar follows the compositor's windows

- **[decided]** **The taskbar shows every open window's app, from the compositor's window list** (`wlr-foreign-toplevel-management`), not only what the shell launched. One cell per app (grouped by the window's Wayland `app_id`) in order of its first window; the rule marks the app holding focus; a click asks the compositor to focus that app's newest window. *A taskbar that only knew its own children would miss every window opened another way, and couldn't tell which one has focus.* The listener runs on its own Wayland connection and thread, in `toplevels.rs`, the thin Linux platform layer that §4.2 set aside. → `crates/zyme-shell/src/toplevels.rs`
- **[decided]** **An app's `.desktop` file name is its `app_id`.** Each Zyme app sets its window's `app_id` to that name (`slint::set_xdg_app_id`), so the shell matches windows to registry entries and their glyphs. Apps without a Zyme entry still get a cell, with a glyph from their `app_id` (`foot` reads `Fo`). Start-menu and taskbar callbacks now pass this id, not the display name. The shell's own window (`zyme-shell`) is left out.
- **[decided]** **Fallback:** where the protocol is missing (macOS, Windows, X11, GNOME's compositor), the taskbar keeps tracking the processes the shell started, as before. *The contained world has no compositor, so it needs this path anyway.*
- Tested on the Hyprland dev host: cells appeared for windows already open; a window opened outside the shell got its cell and the rule; closing it removed the cell; activating a cell moved compositor focus and the rule followed. **[open]** Clicking the focused app's cell does nothing yet (Windows minimises); there is no close from the taskbar yet; the list covers every workspace.

---

## 2026-10-13 — how the shell finds and starts apps

- **[decided]** **Apps are registered with freedesktop `.desktop` files**, installed by each app's `.deb` into `/usr/share/applications/`. The shell reads the XDG data directories in priority order (`$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`). *It's the Linux standard, so packaging stays boring: one extra asset per app. An app appears in the start menu by being installed.* Only entries with a **`X-Zyme-Glyph`** key (the two-letter taskbar glyph) are listed. *The start menu offers Zyme apps, not every program the host has.* Debug builds also read `crates/*/*.desktop`, so `cargo run` offers apps straight from source. → `crates/zyme-shell/src/apps.rs`
- **[decided]** **The shell starts apps as child processes.** A bare program name is looked up beside the shell's own executable first (`/usr/bin` when installed, `target/debug` in development), then on `PATH`. Each process is reaped on its own thread. When the last process of an app exits, its taskbar cell goes. Focus and window state still need the compositor's window list (`wlr-foreign-toplevel-management`), which is the next step. Support for that protocol is now a requirement in the River vs Wayfire choice.
- **[decided]** **`zyme-hello` is the first launchable app.** `zyme-hello --window` opens its GPU list in a window; plain `zyme-hello` still prints and exits, so the ISO's console boot test is unchanged. Its window uses Slint because that's already in the workspace. *It's a smoke test, not a decision on the apps' toolkit (§8, item 2, stays [open]).*
- **[decided]** The build container installs **`libfontconfig-dev`**. *Slint links fontconfig, so neither `zyme-shell` nor the new `zyme-hello` could be packaged without it. Found the first time `zyme-shell` went through `zbuild`.* → `build/Containerfile`

---

## 2026-10-13 — desktop language v0 and the taskbar

- **[decided]** **The desktop's visual language is "Desktop language v0"**, a page in the Paper file *ZymeOS Desktop Design*. It cherry-picks the atoms of the v1 web-tool spec (page 1 of that file) and restates them for a whole machine. The atoms: two values (ground `#1A1A1A`, ink `#E9E9E3`), one 1px line weight, zero radius, interaction on the border, and one alarm hue (`#A9FF00`). *v1 was written for one dense web tool; the desktop keeps its atoms and leaves its app-specific parts (rails, sliders, the inverted primary action) to the apps.* The shell's `ui/theme.slint` mirrors the page's token section one to one. → `crates/zyme-shell/ui/theme.slint`
- **[decided]** **A full-width taskbar replaces the floating dock**, in the shape of the Windows 10 taskbar. It is 44px tall, with the Zyme logo (recoloured to ink) as the start button at bottom left. The launcher became the **start menu**: it stands on the taskbar at bottom left, with no scrim. The top bar lost its "zyme" menu word. → `components.md`
- **[decided]** **Nothing is pinned.** A taskbar cell exists only while its app runs; it appears when the app is launched from the start menu. **[open]** Whether a user can ever pin an app, and where the bin (the Composter's door) lives now that the dock no longer holds it.
- **[leaning]** **Inter** for UI text and **JetBrains Mono** for glyphs, numbers and the clock. Inter is a default that hasn't been confirmed. Both are **embedded in the shell binary** (OFL; licences in `ui/assets/fonts/`). *The shell then looks the same on Linux, macOS, Windows and the Debian VM, with no font packages to depend on.*

---

## 2026-10-13 — shell UI toolkit

- **[decided]** **The shell (bar, dock, launcher, contained world) is built in Slint.** *Its look-and-feel loop suits a shell: live preview, declarative `.slint` markup, and states and animation built in. Retained mode suits UI that sits mostly idle. egui redraws every frame and tends to look like egui; iced was the other real contender.* Settles the toolkit half of §8 "Contained-world shell". The apps' toolkit (§8, item 2) stays **[open]**. → `CONTEXT.md` §4.2, §8, `components.md`
- **[decided]** Slint renders through **wgpu** (`renderer-femtovg-wgpu`, Slint 1.18), not its default OpenGL FemtoVG. *That keeps the portability rule exactly as written (§4.5). It's the same wgpu 30 that `zyme-hello` uses, and ~~`unstable-wgpu-30` leaves a door open to embedding wgpu canvases later~~.* *Revised 16 October 2026: `unstable-wgpu-30` leaves that door open for the shell and every winit app. An app on Slint's Qt backend (`zyme-files`) draws with QPainter and has no wgpu surface, so an app that needs a GPU canvas inside Slint stays on winit (see 16 October).* → `crates/zyme-shell/Cargo.toml`
- **[decided]** **Licence:** Slint is available under GPLv3, its royalty-free licence (with attribution) or a commercial licence. GPLv3 fits Zyme's GPL-3.0-or-later. **[open]** Revisit for the contained world if that ships as a closed commercial product (Phase 5).
- **[decided]** **Shell work is pulled forward ahead of Phase 1.** *A working desktop to populate is the motivation to build the apps into it.* First form: the whole shell in one ordinary window, which is also the contained world's shape. Each piece is its own Slint component, so a Linux `wlr-layer-shell` mode can later put the bar and dock in their own surfaces. That mode works on the Hyprland dev host as well as on River or Wayfire. → `components.md`

---

## 2026-10-13 — ISO tooling

- **[decided]** **The ISO is built with `live-build`**, not `debos`. *It's Debian's own tool for live images, its recipe is plain files (`auto/config` plus `config/` overlays), and it runs in the same trixie build container.* Resolves the §4.2 / §8 open item. → `core/distro.md`, `CONTEXT.md` §4.2
- **[decided]** **MVP ISO built and booted.** `dist/zyme-os-20261013.iso` is 934 MB. It boots unattended in `zvm live` in 7.6 s, auto-logs in as `zyme` on tty1, and `zyme-hello` sees the host GPU through virgl. The first build takes ~10 min; rebuilds take ~3 min with the bootstrap cache. It builds in **rootless Podman** (`--privileged`), so no sudo is needed. → `core/distro.md`
- **[decided]** **Recommends stay on** (`--apt-recommends true`). *Turning them off silently dropped `user-setup` (no live user, so autologin failed), `dbus` and `libpam-systemd` (no logind, so no GPU access and wgpu fell back to the CPU). Recommends cost only 30 MB, and they match what the netinst baseline installs.* → `build/live/auto/config`
- **[decided]** The boot menus wait 3 s, then boot. *live-build's stock GRUB and isolinux menus wait forever.* The stock `grub-pc` and `isolinux` templates are copied into `build/live/config/bootloaders/` (isolinux binaries kept as symlinks). They're also where boot theming will go.
- **[decided]** The live system keeps live-config's default of **no password SSH**. *Every live image shares the well-known password "live".* Testing goes through the console instead (`zvm screenshot live`, keystrokes over the QEMU monitor, output written to the 9p share).
- **[decided]** The recipe lives in `build/live/`, and `build/zbuild iso` builds it. For now the Zyme `.deb`s go into the image through `config/packages.chroot` (an offline local repo inside the build). The installed system doesn't yet point at a Zyme apt repo, because no public one exists yet. → `core/distro.md`

---

## 2026-10-13 — first build session: VM baseline and the packaging loop

**Baseline**

- **[decided]** The baseline is **Debian 13.7 "trixie"**, amd64 netinst, installed with only *SSH server* and *standard system utilities* and no desktop environment. *Zyme adds its own session and shell (§4.2), so we never inherit a desktop we'd have to strip back out.* The ISO's checksum and the GPG signature on `SHA256SUMS` (Debian CD signing key `DF9B…BE9B`) were both verified. → `core/distro.md`
- **[decided]** The preview VM is **QEMU/KVM** with UEFI (OVMF) and virtio disk, network and GPU, driven by `vm/zvm`. *QEMU, not VirtualBox: it's already on the host, scriptable, and has virgl.* → `core/distro.md`, `vm/README.md`

**How code reaches the OS**

- **[decided]** **Workbench and target are separate.** Apps are developed natively on the Arch host. Anything that ships is compiled inside a Debian trixie container. *Debian stable's "no maintenance" value is about the target machine, not the workbench. The one thing that leaks across is glibc. Measured: an Arch build needs `GLIBC_2.44`, which trixie (2.41) doesn't have; the container build needs only `GLIBC_2.34`.* This refines §4.2 ("only packaging needs Debian") without contradicting it. → `core/distro.md`
- **[decided]** **Three loops:** (1) *develop* with `cargo run` on the host, in seconds; (2) *integrate*: `.deb` → local apt repo → `apt upgrade` in the VM, in minutes; (3) *release*: ISO built from the same repo → fresh boot in QEMU. → `core/distro.md`
- **[decided]** **Repository-first.** The dev VM, and eventually real installs, get Zyme software through an apt repository. The ISO is Debian plus that repository plus a metapackage. *A fix reaches the test VM and a studio machine by the same `apt upgrade`; the dev loop and the distribution mechanism are one thing.* → `core/distro.md`
- **[leaning]** Build tooling is **rootless Podman + `cargo-deb`**, run by `build/zbuild`. *§4.2 named `sbuild`/`pbuilder`; those build Debian source packages, which pure Rust crates don't need yet. Podman needs no daemon and no docker group.* Revisit if we ever submit packages to Debian proper. → `core/distro.md`
- **[decided]** The Rust toolchain is pinned in `rust-toolchain.toml` to the host's version (1.98.1), so native and Debian builds use the same compiler. → `CLAUDE.md`
- **[decided]** The dev repo is unsigned (`Trusted: yes` in the guest's `zyme.sources`). **[open]** A public repo needs a signing key, and where that key lives is undecided. → `core/distro.md`
- **[decided]** **Monorepo.** The new Rust work lives in this repo as a Cargo workspace under `crates/`, alongside the docs. *This was §10's [suggested] default; it's been adopted in practice since `CLAUDE.md` and `components.md` are both built around it.* → `CONTEXT.md` §10

**Graphics in the VM (measured, RTX 3090 Ti host, nvidia-open 610.57)**

- **[decided]** Default VM graphics is **virgl**: OpenGL 4.2 core and GLES 3.2 with compute shaders. glmark2 at 1080p off-screen scores **2619**. 2D image work runs at 900–4400 fps. CPU→GPU buffer uploads are the slow path (~500 fps). *Fine for integration testing. It's not a performance reference.* → `core/distro.md`
- **[decided]** **Venus (Vulkan in the guest) is unusable on this host for now.** The device enumerates, but rendering aborts on memory import. wgpu *prefers* the broken Venus adapter, so app testing runs without it. Kept behind `ZVM_VENUS=1` for retesting after driver updates. → `vm/README.md`
- **[decided]** So in the VM, **wgpu runs on its GL backend**, not Vulkan. *This is a useful proxy for old GPUs with weak Vulkan support, and a blind spot for Vulkan-only bugs, which surface natively on the host.*
- **[decided]** Performance on modest hardware is judged on **real old hardware booting the ISO from USB**, not in the VM. *A virgl VM on a 3090 Ti has a different bottleneck shape from a 2015 integrated GPU.* That's also where the scan-and-print smoke test (§8, item 4) happens.
- **[decided]** GPU passthrough ("comes later", §4.2) **needs a second GPU**. The host's 3090 Ti is its only display GPU. **[idea]** A cheap used older card would serve as both the passthrough card and a modest-hardware stand-in.

**Surfaced, not decided**

- ~~**[suggested]** `live-build` over `debos`.~~ Decided the same day; see below.
- **[open]** Wayfire or River. *The own-shell decision (§4.2) changes the question: the compositor only has to manage windows, support `wlr-layer-shell`, and stay out of the way.* Try both in the VM. → `core/distro.md`
