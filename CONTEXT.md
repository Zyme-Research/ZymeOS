# Zyme OS — Project Context

*Context seed for the repository. Consolidated 13 October 2026 from the pre-build thinking space: the master map (`zyme-os.md`, last updated 25 September 2026), `decisions-log.md`, `core/file-format.md`, `apps/_catalogue.md` and `apps/composter.md`.*

> **Read this first.** This is the single starting point for anyone working in this repo, human or agent. It covers what Zyme OS is, every decision made so far with its status, and a ranked queue of the decisions still to make.

---

## 0. How to read this

Every claim carries a status tag. Where there is a reason, it follows in italics.

| Tag | Meaning |
|---|---|
| **[decided]** | Settled. If something new contradicts it, flag the contradiction explicitly before changing anything. Never quietly overwrite it. |
| **[leaning]** | The probable direction, not locked. |
| **[open]** | Still to decide. |
| **[idea]** | Loose and unranked. |
| **[unrouted]** | Not yet sure where it belongs. |
| **[suggested]** | *New in this document.* Proposed during consolidation and not yet discussed. Treat it as a prompt for a decision, not as a decision. |

**Map**

1. What Zyme OS is
2. Principles (the pushback list)
3. What already exists
4. Decisions register, by area
5. App catalogue
6. Roadmap
7. Known weaknesses
8. **Decision queue**: the working part, ranked
9. Gaps and inconsistencies found while consolidating
10. Working conventions for this repo
11. Reference and lineage
12. Parked ideas

---

## 1. What Zyme OS is

Zyme OS is an opinionated Linux distribution whose entire purpose is making images. It is not a general-purpose computer with art software installed. It is a dedicated machine, the kind you cobble together from old hardware and keep in the studio next to the scanner. Turning it on means making something.

The working method is **reductive collage**, not drawing. You begin with source material and then erase, blur, smudge, cut, blend, threshold, recolour and recombine it. Almost nothing originates from a blank canvas. Everything is a resampling of something that already exists.

It also ships as a **contained world**: a single macOS/Windows application that presents its own faux operating system (§4.6).

Two governing rules:

> **Nothing is finished until it becomes physical.** Every output is material for the next composition. A completed collage is just a layer waiting to be imported somewhere else. Only a print, or something else you can hold, ends the loop.

> **This is closer to painting than to computing.** Recoverability (undo, revert, restore points) is a facet of computing, not of art. Painting has no undo.

---

## 2. Principles — the pushback list

These are the tests every new idea is measured against. If an idea conflicts with one of them, say so.

1. **Nothing is finished until it's physical.** The machine is a pass-through device: scan in, work, print out.
2. **Destruction is a value.** The mark you can't take back is part of the work.
3. **Build the apps first, wrap them second.** The apps are the part that's actually yours.
4. **Portability rule.** Nothing Linux-specific goes into an application, ever. Write against a portable graphics layer.
5. **Read broadly, write narrowly.** Everything is source material, including someone else's file. Zyme writes only its own formats.
6. **Simplest viable MVP first.** Harder features get layered on later.
7. **Breadth of ideas is welcome; quality of what ships is not negotiable.** Rank ruthlessly.
8. **The anti-distraction property is cultural, not technical.** Don't build architecture to enforce it. Out-of-the-box is the whole product.
9. **Constraint is a generative engine.** Aim for a diversity of personalities around one purpose, plus a few robust tools that go deep in a narrow domain.
10. **The core runs on cheap hardware.** *(13 October 2026.)* The core OS and core apps must work on something like a Raspberry Pi or a small, inexpensive desktop: no ML runtimes (ONNX, CUDA, LLMs), no heavy GPU work, as few external dependencies as possible. Anything heavier is an optional extra that adds to the experience but is never needed for it. Build the light version first and scale up from there (§4.2).

---

## 3. What already exists

| Thing | State | Notes |
|---|---|---|
| **Recursion server** | Built, running 24/7 | A headless Ubuntu server in the studio. It makes roughly one image a minute via image-to-image recursion, driven by a ComfyUI JSON pipeline with a web dashboard of tunable parameters. It has a loaded image pool, an ingestion portal for uploads, and a browser-based square-grid curatorial view. It predates the OS concept, which grew out of it. |
| **Zyme (desktop)** | Shipped | A card-deck collage tool. TypeScript (three.js + Canvas API) in Electron, built over four to five months. Each card is a constrained Photoshop-like operation (an erase brush, a blur brush, adding an image with a threshold), plus deck-building cards that manipulate draw order. It includes a deck builder and a card designer, with a carefully considered card set and deck balance. The server supplies its source material. |
| **Zyme (iOS)** | Shipped | Mobile sketching in Swift. It pulls an image from the server as a layer, and a radial menu applies manipulations. Pressing *pull* again commits to the canvas and fetches a new random image. No layers, no undo: purely destructive, accumulative and blend-mode-driven. |
| **Zyme Draw** | Built (separate repo) | Some features need the ONNX runtime and CUDA. When the machine can't run them they're switched off, and the universal features still work. *The model of graceful degradation for the extras tier (§4.2).* |
| **Zyme Research** | Exists, underused | The existing blog. It's owned infrastructure. |
| **Project docs** | `decisions-log.md`, `core/file-format.md`, `apps/_catalogue.md`, `apps/composter.md` | These are consistent with this document as of 25 September 2026. |

The two shipped apps already define the house style. The polarity between them, **destructive and fast** versus **deliberate and deep**, is the aesthetic spine of the whole system.

---

## 4. Decisions register

### 4.1 Philosophy

- **[decided]** The machine is a pass-through device, not a destination. *Scan in, work, print out.*
- **[decided]** No social feed, timeline or attention economy ships by default. It's not technically enforced, since anyone can `apt install` a browser. *Not shipping it is enough.*
- **[decided]** Printing, not sharing online, is the default terminal state of a piece of work.
- **[decided]** Destructive workflow is a named value of the system, not a limitation to apologise for.
- **[leaning]** Switching undo off entirely should be available as a creative choice, per tool and possibly OS-wide. *This generalises iOS Zyme's existing no-undo behaviour.* The mechanism isn't designed yet (see §8). *24 October 2026:* **[decided]** for canvas apps: **undo is a switch** in `zyme-canvas`, implemented once and turned on or off by each app built on it (Promise: off). OS-wide stays **[open]**.
- **[decided]** Provenance splits into two jobs. **Genealogy** (the family tree: what is this made of, what did it descend from) is first-class. **Recoverability** (undo, revert, restore points) is not a design goal; where it falls out of the format for free, it's a convenience. *Recoverability is a facet of computing, not of art.* *Revised 24 October 2026: the canvas base (`zyme-canvas`) implements undo as a switch, so recoverability is available to an app that turns it on; it's still never a default the format promises, and the no-undo apps turn it off (`decisions-log.md`).*
- **[decided]** Broken lineage is aesthetically legitimate. A flatten, a destructive tool or the Composter may sever a line. Genealogy doesn't aim for completeness. *Gaps lost to time are part of the family tree.*
- ⚠️ *Superseded on 25 September:* the earlier wording that lineage "should be recoverable rather than lost on flatten", and an earlier leaning toward "last-write-wins with full recoverable history". History is a side effect, not a guarantee.

### 4.2 Base platform and distro

- **[decided]** Debian stable, not Arch. *Rolling releases break a creative user's tools on a random Tuesday, and Debian's boredom is the feature. A netinst image strips down as far as Arch does. The machine is mostly offline, so Arch's package advantages don't matter. Hardware support and security updates keep flowing without maintenance work.*
- **[decided]** Fedora was considered and rejected. *It has newer Mesa and good colour-management work, but it moves faster than this project wants.*
- **[decided]** There is no image-optimised kernel. Pixel work happens in userspace, so performance comes from Mesa, Vulkan and the apps themselves. *Debian's older graphics drivers only bite on very new GPUs, and backports fix that. The target is modest hardware anyway.*
- **[decided]** "Building an OS" means building a **Debian derivative**: a preseeded install, a metapackage pulling in the Zyme apps, an opinionated session configuration, and an ISO built with `live-build` (*decided 13 October 2026 over `debos`; see `core/distro.md`*). *The work is curation and packaging, not systems programming.*
- **[decided]** The reason for a distro at all is that it makes this a **world** rather than a folder of applications. *Coherence is part of the art.*
- **[decided]** The session is a minimal Wayland compositor configured into an opinionated session. *A full desktop environment is the wrong shape.* *13 October 2026:* the compositor is **Wayfire**, over River (and labwc, a late third candidate). *A floating window manager fits the Windows-style taskbar and start menu; it's packaged in trixie (River isn't); and it supports both protocols the shell needs (`wlr-layer-shell`, `wlr-foreign-toplevel-management`). Its effects are plugins, so the session simply doesn't load them.* → `crates/zyme-session/`
- **[decided]** *4 November 2026 ([77]):* **Settings is its own app, `zyme-settings`**, the one place for what belongs to the session. It applies changes live from `<config>/zyme/settings.json`, from which `zyme-session` generates the user's Wayfire config over the packaged base. *Wayfire reads one file, so the packaged config becomes a base that updates still reach.* → `decisions-log.md` 2026-11-04
- **[decided]** *13 October 2026:* **Zyme builds its own desktop shell** (launcher, top bar, dock, shutdown ritual) rather than restyling and stripping down GNOME or KDE. The compositor manages the windows and the shell draws everything on top. *Restyling a big desktop environment is a constant fight with its defaults and still looks like that desktop in disguise. A bar, dock and launcher on Wayland's layer-shell are small programs. The contained world (§4.6) needs a shell anyway, so one shell serves both: the Linux session on the compositor, and the full-screen app on macOS and Windows.* The shell's look comes from the design system. The Linux-specific part (layer-shell surfaces, talking to the compositor) stays in a thin platform layer, so the rest of the shell obeys the portability rule. *13 October 2026:* the shell is built in **Slint**, using its wgpu renderer (`renderer-femtovg-wgpu`), so it meets the portability rule as written. → `crates/zyme-shell/`
- **[decided]** *13 October 2026:* **Two tiers: a lightweight core and optional extras.** *A small, intact core can run on cheap hardware, could be sold pre-installed (a Pi 5 or a small desktop as a bundle), and scales up from there; heavy software can't scale down.*
  - **Core** (`zyme-desktop`): the session, the shell, and Zyme's own simple apps and utilities. Core apps avoid ML runtimes and intense GPU work and keep external dependencies to a minimum. No Blender, no third-party apps.
  - **Extras**: apps that need ONNX, CUDA or a strong GPU, and third-party software such as Blender. Offered at first install, for machines that can run them. The core never depends on an extra, and an extra that finds the hardware lacking turns those features off rather than failing (as Zyme Draw already does).
  - This extends §4.7's "the OS stays CUDA-free and light" from the recursion server to every app.
- **[idea]** Hardware targets: a **Raspberry Pi 5** or a small affordable desktop, sold with Zyme OS pre-installed. The author's **Raspberry Pi 4B**s are the stress test. *That's ARM (arm64). Packages and a live ISO are built for arm64 too since 23 October 2026; the Pi's SD-card image is still open (§8).*
- **[decided]** Development can happen on any host (Arch, Mac). Only packaging needs Debian, done in a container or chroot (`sbuild`, `pbuilder`). The preview loop is: write the recipe → build the ISO → boot in QEMU or VirtualBox → see what broke → repeat. GPU passthrough comes later. *13 October 2026: made concrete in `core/distro.md`. The baseline is Debian 13.7 trixie, shipped code is built in a trixie container with `cargo-deb` (rootless Podman, **[leaning]** over `sbuild`), the VM is QEMU/KVM, the model is repository-first, and passthrough turns out to need a second GPU.*

### 4.3 Architecture

- **[decided]** Separate applications sharing a file layer, rather than one shared-canvas process with plugins. *This is robust (one crash doesn't take everything down), language-agnostic, and lets third parties build tools. The friction at each handoff is acceptable and arguably part of the constraint. It's Unix philosophy applied to art tools.*
- **[decided]** The genuinely hard part is making transitions between apps cheap, not the apps themselves.
- **[leaning]** A **project is a directory plus a manifest**. Any tool can open it, so moving between tools is a click rather than an export.
- ~~**[decided]** The library holds things *you made*, so lineage matters more than tags.~~ *Revised 14 October 2026:* **[decided]** **tags organise, lineage explains.** Both are first class (`apps/library.md`).
- **[leaning]** The library and the provenance graph are the same object.
- **[decided]** *14 October 2026:* **The library's truth is the files.** Lineage is read from each `.zyme` manifest's `derived_from`; any index (SQLite, say) is a cache rebuilt from the files and safe to delete. Library-only data (ratings, tags, annotations), when it arrives, lives on disk beside the files, never only in the index. *A library whose state lives in a database stops being "project = directory + manifest": copy the folder elsewhere and the history is gone. Eagle keeps its truth in its own library folder, and that's the lock-in this avoids.*
- *23 October 2026:* **[decided]** **The library merged into Files** (`decisions-log.md`, 2026-10-23; `zyme-library` retired in #74). There is one app for folders: Files' media grid, inspector (tags, lineage, Pull, input/output), TAGS and tag views, in your own folders. "The library" in the entries above now names those features of Files; its truth is still the files (`.zyme-library.json` beside them).

### 4.4 File format

*Full working spec: `core/file-format.md`.*

**Decided**

- **[decided]** There are two tiers. **Flat** means JPEG, PNG and other standard rasters, which any app can consume. **Layered** means `.zyme`, Zyme's own format. Apps that accept it get the full structure; apps that don't flatten it on read.
- **[decided]** The layered format is Zyme's own, with the extension `.zyme`. *A distinct format makes the ecosystem legible. That's how formats normally work, not vanity.*
- **[decided]** Read broadly, write narrowly. Zyme reads layered files from Photoshop, Krita, GIMP, Affinity and others where feasible. It writes only `.zyme` plus standard flat rasters.
- **[decided]** Zyme never writes PSD. *Reading a foreign format is bounded work. Writing one faithfully is a bottomless pit that props up an ecosystem this project stands apart from.*
- **[decided]** Destructive versus non-destructive is a property of the tool, not the format.
- **[decided]** Every `.zyme` layer can carry a lineage reference, so a collage imported into a new composition brings its ancestry with it.

**Leaning**

- **[leaning]** The structure is **immutable content-addressed chunks** (pixel data, one per layer state, named by the hash of their contents) plus a **small mutable manifest** (dimensions, layer order, the chunk hash per layer, blend mode, opacity, lineage). *The manifest is the brain and the chunks are the body. This is Git's object model applied to pixels.*
- **[leaning]** Commits happen at three speeds. (1) **Live**: the stroke happens in memory or on the GPU and never touches chunks. (2) **Commit**: on save or an autosave heartbeat, each changed layer is hashed and written as a new chunk, while unchanged layers keep theirs. (3) **Manifest update**: the pointer to the new arrangement is rewritten. Chunks are never overwritten.
- **[decided]** *14 October 2026:* On disk, a `.zyme` is a directory plus a JSON manifest for the MVP, zipped later by a pack step. Chunks are named by BLAKE3 hash; layers are positioned; blend modes are normal, multiply, screen, darken, lighten.

**MVP (as specced)**

A `.zyme` bundle containing a manifest plus one PNG chunk per layer, named by content hash, with layer order, blend mode, opacity and an optional lineage string. It reads PNG and JPEG and writes `.zyme`, PNG and JPEG. Foreign layered formats, autosave and garbage collection are deferred.

**Open**: see §8. These cover manifest serialisation, single file versus directory, lineage reference targets, flatten semantics, the no-undo switch, garbage collection, concurrent access, and which foreign formats are readable.

### 4.5 Implementation

- **[decided]** **Rust is the default for new applications.** The reasons, in order of weight:
  1. Memory safety without a garbage collector, so there are no GC pauses mid-brushstroke.
  2. Fearless refactoring: the compiler marches you through every consequence, which matters for a project that will be reshaped for years.
  3. It cross-compiles cleanly, which §4.6 depends on.
  4. It suits AI-assisted development. The compiler is strict enough that quiet memory bugs can't slip past an author who isn't reading every line.
- **[decided]** The caveats are accepted. Rust's GUI story is rough compared to Qt. Lifetime errors need manual intervention. **A strict compiler guarantees safety, not quality.** AI-written Rust tends to take the escape hatches: scattered clones, `unwrap` calls, bloated types. These are architectural problems rather than lurking crashes, so they can be tidied at leisure.
- **[decided]** The tidying strategy is to **lint continuously (Clippy), refactor deliberately, and have a human review the architecture periodically.** *Repeated automated tidying passes drift: each one is a local improvement, while the whole quietly loses coherence.*
- **[decided]** **The portability rule:** the real constraint is the graphics layer, not the language. ~~Write against **wgpu** (Rust) or **Qt** (C++), never directly against Wayland or X.~~ *Revised 16 October 2026:* ~~**[decided]** Write against **wgpu** (Rust) or **Qt** (C++), never directly against Wayland or X. **A Rust app that needs native drag and drop may run on Slint's Qt backend instead of winit**, chosen per app (`zyme-app`'s `qt` feature and `zyme_app::init_qt`; `zyme-files` is the first). An app that needs a GPU canvas inside Slint stays on winit, since the Qt backend has no wgpu surface.~~ *Revised 3 November 2026 ([115], #176):* **[decided]** Write against **wgpu** (Rust) or **Qt** (C++), never directly against Wayland or X. **Every Rust app runs on Slint's Qt backend**: `zyme_app::init` selects it (`zyme-app`'s `qt` feature, on by default), falling back to winit with `femtovg-wgpu` where Qt can't start. *Slint's winit backend can't drag between windows or programs; its Qt backend can, with the same markup (`core/drag-and-drop.md` §2, §6.9), so every app can take drops and start drags today. Qt is a portable graphics layer, and the app still touches neither Wayland nor X. The Qt backend has no wgpu surface, so GPU work, where an app wants it, runs on its own wgpu device off-screen and hands Slint an image (the brush designer's pattern); the canvases of Z and Promise are drawn on the CPU and handed over the same way. Re-check winit's drag and drop at each Slint bump (winit PR #4571, Slint PR #11966).*
- **[decided]** C++ with Qt is the fallback if Rust's UI ecosystem proves painful.
- **[decided]** Python + Rust is downgraded. *Bundling an interpreter plus native extensions for three platforms is a known misery.*
- **[decided]** Don't refactor desktop Zyme now. *It works. Rewriting a finished thing to chase efficiency is how projects die.*
- **[decided]** When the time comes, desktop Zyme migrates from Electron to **Tauri**. *That keeps the TypeScript, uses the system webview instead of a bundled Chromium (hundreds of megabytes down to a handful), and gives a Rust backend as the natural home for pixel work. Electron is fine for one app and fatal as a house style.* The timing is **[open]**.
- **[decided]** Mixed languages are fine. *A shell that launches processes doesn't care what's inside each one.* Only three things must be consistent: **the file format, the visual language, and cross-platform capability.**
- **[decided]** The design system is a thorough, **machine-readable** guideline that the model reads, rather than something re-explained in every prompt. *This prevents drift.* **[leaning]** It should live in a tool with native read/write MCP (paper.design is one example).
- **[decided]** The designer should codify **what Zyme already is**, extracted from the two working apps, and then extend it. *A design bible written before the apps exist will be beautiful and wrong.*
- **[decided]** The design system is where money goes first. *Coherence is what makes it feel like a world.*

### 4.6 Product forms — the contained world

- **[decided]** There are two shipping forms from one codebase:

| Form | Platform | Audience |
|---|---|---|
| **The ISO** | Linux | Purists and dedicated studio machines. The "real" article. |
| **The contained world** | macOS, Windows | Everyone else, and the commercial product. |

- **[decided]** The contained world is a single application containing a faux OS. It launches full-screen, presents its own desktop and icons, launches the sub-apps inside itself, and has its own shutdown ritual distinct from quitting the app. *It follows the Hypnospace Outlaw / Her Story lineage, but it's stronger here because the fake desktop isn't cosplay: it represents a real system that exists as an ISO.*
- **[decided]** It must commit fully. It must be deliberately *not* a Mac window, but its own thing: a machine you peer into. *A tentative fake desktop is uncanny.*
- **[leaning]** The contained world is the **better first product**. *It has a vastly larger market, and it makes the Linux version a statement of intent rather than a commercial dependency.*
- **[decided]** This is why every application must run on all three desktop platforms from day one.

### 4.7 Source material — the recursion server

- **[decided]** The OS stays **CUDA-free and light** so it runs on modest hardware. Anything needing a real GPU lives on a paired server.
- **[decided]** A reduced server can run without CUDA; the ML and generation parts need it. The full server *can* be bundled into the OS for single-machine setups that have a GPU.
- **[decided]** Private pairing happens over Tailscale.
- **[decided]** A **public repository server** ships first: a big pile of media, no Tailscale needed, available to anyone. *It's simpler.* Private pairing is the advanced path.
- **[decided]** Standing caution 1: **recursion converges.** Enough passes and everything drifts toward the same palette, mush and texture. The useful question is what injects fresh entropy. *Scans are the obvious answer, which ties back into physical input.*
- ~~**[decided]** *14 October 2026:* **The Pool.**~~ *Retired 22 October 2026 (`decisions-log.md`; removed in #50): each app draws from its own input folder and saves to its own output folder, named in the central `<config>/zyme/io.json` (`zyme-io`, #53; ~~`~/Zyme/Default` and `~/Zyme/<app>_output` by default~~ *revised 3 November 2026 ([118], #178): `~/Zyme` itself is every app's default input and `~/Zyme/<App>`, named after the app, its default output; a walk of an input skips every app's output and `~/Zyme/shapes`; the live user is `user`*), and the library pulls from the server by hand.* Was: ~~`~/Pool` is a key folder that always exists~~ *Revised 15 October 2026: the Pool is a label on a folder, `~/Pool` unless you move it to another (`zyme-pool use`, or "Use as Pool" in the library). The server cache follows the label, and a folder it leaves is frozen as it was,* and every app's random pull comes from it, never straight from a server. A manager fills it from servers in batches, up to a size you set; you can add your own material and turn the servers off. Routing and curation are the manager's job. *Pulls are instant and offline, and a fixed size is a form of curation.* → `core/pool.md`
- **[decided]** Standing caution 2: **a firehose is its own distraction.** The scarcity of a limited deck is what makes the card tool work. The server needs curation built in, not just volume.

### 4.8 Social layer

- **[decided]** It's deferred, because it needs a user base, but it's worth designing toward.
- **[decided]** The format is a **shared deck and a shared clock**, modelled on *Dress to Impress* (Roblox). Everyone gets the same deck of source images, the same clock and a per-round theme. Everyone makes a collage, then rates everyone else's from **one to five stars** (never their own). *Identical source material makes the comparison about seeing, not about who has better images, the same reason chess puzzles work.* The pacing is blitz chess.
- **[decided]** Build order: single-player time-attack first, then voting once there are people.
- **[leaning]** Infrastructure:
  - **Peer-to-peer** for images. One player's machine hosts the round, LAN-game style, so the bill stays flat.
  - A **minimal always-on matchmaking service**, which is just a list of open rounds, on a roughly $5/month VPS or a free tier.
  - **Stateless** by design: if it falls over, it restarts empty and nobody loses anything.
- **[idea]** Release it standalone online ahead of everything else as an interest generator, then fold it back into the OS.
- **[open]** There's a tension with "nothing is finished until it's physical". The current position is that it's optional, opt-in, and oriented around *making together* rather than *publishing*.

### 4.9 Automated collaborators

*This area is mostly parked (§12), but the reasoning so far is worth keeping.*

- **[idea]** A **personality engine**. You author a character sheet describing a temperament, and that character runs the apps, making the subjective calls the tools leave open. With a card deck, many choices are pre-made by the draw, so the agent's job is *judgement within constraint*. *The character sheet is the authored artefact: you're writing scores for performers rather than making images. Very Fluxus.*
- **[decided]** Raw pixel values are rejected as agent input. *A megapixel canvas is a million unstructured numbers, and the agent would drown.*
- **[leaning]** **Structural summaries** are the promising path. *Descriptions like "this region is dark and busy, the composition is bottom-heavy" reduce the canvas to a short list of typed choices.* An agent working from crude summaries would make genuinely **alien** compositions, which is more interesting than competent ones.
- **[leaning]** A hybrid: a vision-language model as art director, and a fast typed-decision model as the hand. The candidate recorded on 19 September is **Jev** (TypeSafe AI, launched 15 September 2026). It outputs only typed decisions (choices, scores, yes/no). *Caveat: its demos run on structured state as text, so it can't look at a canvas.*
- **[idea]** Use deliberately **old and weak** vision models for their characteristic failure modes.
- **[idea]** **Historical constraint packs**, such as a Vera Molnár deck or a Nam June Paik deck. Each is a set of rules and a temperament, not a filter, and serves as both homage and benchmark.

### 4.10 Sustainability

Kept privately by the author.

### 4.11 Visibility

- **[decided]** Document, don't market. Post the weird intermediate outputs, the failed brushes and the card designs. *Marketing won't be sustained; documentation will. Process is more interesting than product.*
- **[decided]** Roughly one post a week. Not a campaign.
- **[decided]** **Zyme Research** is the core channel. *It's owned infrastructure, and it's where serious people will find the work.*
- **[leaning]** Add a newsletter to Zyme Research. It's a weekend's work.
- **[idea]** An experimental **TikTok** design-research account, not necessarily tied to personal identity. **[decided]** If it happens, it's *capture, not production*: twenty-second screen recordings with no voiceover, as exhaust from the work. *Video eats exactly the hours that building eats.*
- **[decided]** An audience gathered along the way becomes the first users and first maintainers.

### 4.12 Team

- **[decided]** Hold off on a team. *The project lives in the author's head as taste, and taste can't be delegated before it's externalised.* Build the brush designer and library personally; then a collaborator has something to imitate.
- **[decided]** The designer is the exception: bring them in early. *Two shipped apps are already enough material to interpret.*
- **[idea]** The ideal hire is a designer, UX person and social-media person in one, someone whose style is genuinely liked, paid properly to own the visual language and the documentation output together.

### 4.13 Project process

- **[decided]** The structure is a master map + a decisions log + per-piece files. *The log is history; piece files are current truth.*
- **[decided]** Don't shatter the master map up front. Extract pieces into their own files as they're actually worked on. *The split is for status legibility, not context savings, since agents can grep and read slices.*
- **[decided]** Per-session snapshot files are rejected. *Current state would be smeared across a timeline. The log already carries the lineage.*
- **[decided]** *13 October 2026:* the project moves into a GitHub repository on the local machine, with this file as its seed. The pre-build period (decisions, research and specs) ends here; implementation can begin.

---

## 5. App catalogue

*The registry is now `components.md` (13 October 2026). It covers every component (core libraries, shell, apps, distro, network), not just apps, and it supersedes `apps/_catalogue.md`. Keep it in sync with each piece file's front matter. The table below is kept for reference.*

| App | Pitch | Constraint | Status | Priority | File |
|---|---|---|---|---|---|
| Zyme (desktop) | Card-deck collage. Each card is a constrained Photoshop-like operation, plus deck-building cards that bend draw order. | chance | shipped | P1 | — |
| Zyme (iOS) | Mobile sketching. Pull a server image, manipulate it via a radial menu, pull again to commit. No layers, no undo. | time | shipped | P2 | — |
| Brush designer | A simple shader tool that builds brush *masks* from noise or image inputs. Apps decide what a brush does (13 October 2026). | depth | idea | P1 | — |
| ~~Library / curatorial tool~~ | An Eagle-like hub for things *you made*: tags organise, lineage explains. Auto-imports from the server. *Merged into Files, 23 October 2026.* | depth | retired | P1 | `apps/library.md` |
| Promise | Collage with no undo and a wearing-down budget per tool. Menus as in Photoshop. The first app that makes `.zyme` pieces (14 October 2026). | other | specced | P1 | `apps/promise.md` |
| Z | Zyme's Photoshop, for collage: the daily workstation for blurring, smudging and melding images in layers, colour changes and post-processing, and adjustment layers as in Photoshop (whole-canvas blur and noise, colour, HSV, brightness/contrast), any time. Collage, not drawing: no drawing tools at all, only brushes that blend, blur, smudge and erase. Also the master canvas: derivations (Promise, a Rust Zyme Draw) are separate apps on its `zyme-canvas`, each adding a limit. | depth | specced | P1 | `apps/z.md` |
| Texture engine | Paper and scan substrate textures from modulated noise seeded with real paper scans. | depth | idea | P2 | — |
| Time-based collage tool | Collage under a clock, e.g. five seconds per action. | time | idea | P3 | — |
| Social time-attack | Shared deck, shared clock, then everyone votes one to five stars. Single-player first. | social | idea | P3 | — |
| The Composter | The recycle bin as a creative app. Trashed files slowly blend and glitch into each other. | chance | idea | unranked | `apps/composter.md` |

Blender isn't a Zyme app. *It's a known quantity and integrates in interesting ways.* *13 October 2026:* it moves from the core distro to the **extras** (§4.2), offered at first install on machines that can run it.

### App notes

**Brush designer** *(probably first)*. In a reductive workflow, a brush isn't a mark-maker; it's a **lens** that decides how material gets revealed or destroyed. A brush is not just a shape and falloff but a small operator: what it samples, how it displaces, whether it erases softly or tears. It's used for erasing, blurring and smudging, not drawing. **Every other tool consumes the brush format, so it's worth designing properly.** This makes it the signature component. (See §8, item 3: the brush format has no spec yet.)
- ⚠️ *Superseded on 13 October 2026:* a brush is **a mask, not an operator**. The brush designer is a simple shader tool that builds greyscale masks from noise or image inputs, and saves them in their own format, as Photoshop brushes are images. What a brush does (erase, smudge, displace, tear) is decided by each app that uses it, and differs between them. → `core/brush-format.md`

**Library / curatorial tool.** *Retired 23 October 2026: its features are Files' (`decisions-log.md`, 2026-10-23; `apps/library.md`). Kept as history.* This is a personally designed equivalent of Eagle (eagle.cool), which organises assets by subject, style, shape, colour and rating, with smart folders, queries, tags, annotations, auto-import, and search by colour, shape, size and resolution. There are two deliberate divergences, both **[decided]**:
- **Steal auto-import:** a watched folder the server dumps into.
- **Change the premise:** Eagle is for found things; this is for things you made, so lineage matters as much as tags. *Revised 14 October 2026 from "lineage beats tags": tags organise, lineage explains (`apps/library.md`).*
- *14 October 2026:* the library is **the folders you add** to its sidebar, from anywhere on the machine; the server's auto-import folder becomes one of them.

The square grid view is the natural default (**[leaning]**), since it's already how server output is reviewed. It becomes the hub where every export lands.

**Texture engine.** Modulated noise combined with raster scans of real paper used as seed material. The aim is genuinely usable substrate texture, not filter grain.

**The Composter** (`apps/composter.md`). Files dropped in the trash aren't deleted. Over time they slowly blend into each other: manifests get cross-wired, layers swap between files, chunks get gently glitched. You reopen something from the bin and find it has collaged itself with everything else. *Deletion is inverted into generation.*
- **[decided]** The bin is a creative app, not a deletion mechanism.
- **[decided]** Breaking provenance inside the bin is acceptable.
- **[leaning]** The simplest mechanism is **manifest blending**: swapping layer references and interleaving layer order. *It's cheap and safe, because every pointer still resolves to real pixels.* Chunk-level glitching (bit-flipping tuned to stay readable) is the spicier layer on top.
- **MVP:** a watched folder as the bin, and a background job on a simple timer that picks two `.zyme` files at random and swaps one layer reference between their manifests. No pixel corruption, no UI, nothing deleted.
- **[idea]** Blend probability rises the longer files have sat together, like compost maturing. A "turn the heap" action forces a pass. The bin can pull in occasional server images as fresh entropy.
- **[open]** Timescale and trigger; copies versus originals; how far corruption goes; whether rescued files remember the bin; how flat files are handled (pixel blending, or wrapping them as single-layer `.zyme` on entry); whether the bin can be emptied; whether you can watch it change; how it behaves in the contained world versus the ISO.

---

## 6. Roadmap (as recorded)

| Phase | Scope |
|---|---|
| **1 — Tools (now)** | The `.zyme` MVP (pulled forward from Phase 2, §8 item 1), the brush designer and the library, in Rust, against a portable graphics layer. Material lives in a plain local folder; the server is a later plumbing problem. Nail the local experience first. Start posting to Zyme Research in parallel. |
| **2 — Format and glue** | Formalise `.zyme` (chunks + manifest, genealogy). Define *project = directory + manifest*. Make transitions between apps cheap. |
| **3 — Design system** | Bring in a designer. Extract guidelines from the working apps. Build the machine-readable source. Add the newsletter. |
| **4 — More tools** | Texture engine. Time-constrained editor. Further constraint personalities. |
| **5 — The contained world** | The faux-OS shell for macOS and Windows. The probable first commercial product. |
| **6 — Material pipeline** | Public repository server first, private Tailscale pairing second. ~~A sync client that pulls into the local pool.~~ *14 October 2026: the Pool (`core/pool.md`) replaces the sync client, and its first stages move into Phase 1 because Promise needs them.* |
| **7 — Distro** | `live-build` recipe, metapackage, preseed, opinionated session. A QEMU preview loop throughout. The purist edition. |
| **8 — Social** | Single-player time-attack first; voting and matchmaking once there are players. Possibly released standalone online ahead of everything else. |

*§9 flags two places where this ordering conflicts with decisions made elsewhere.*

---

## 7. Known weaknesses

| Weakness | Position |
|---|---|
| **Scanning and printing on Linux are miserable.** SANE and CUPS are the weak point of the stack, and the pass-through philosophy rests on exactly that. | **[decided]** Accepted. Offer a diversity of options and guarantee nothing. *Worth testing before writing a single brush* (see §8, item 4). |
| **Distro maintenance burden.** Hardware breakage makes people abandon a distro in ten minutes. | **[decided]** Accepted. It's experimental and nobody is paying for the ISO. The Debian-derivative framing removes most of the burden, and the contained world sidesteps it for most users. A community could maintain it if one forms. |
| **"Users will fix it with AI agents" is slightly self-contradicting.** It assumes a browser and an API key on a machine whose point is not having those. | **[open]** Unresolved. Noted. |
| **The anti-distraction property is cultural, not technical.** It's one `apt install` from being an ordinary computer. | **[decided]** That's correct and fine. |
| **Scale.** The apps alone are a year or more of serious part-time work: five or six apps, plus a format, plus a session. | **[decided]** Noted. There is time and financial space to pursue it full-time for a while. |

---

## 8. Decision queue

*This is the working part. It's ranked by what blocks building. Each item says what's open and, where useful, a **[suggested]** default with the reasoning, so you can accept it, reject it or argue with it.*

### Now — these block Phase 1

**1. Pull the `.zyme` MVP into Phase 1.** *14 October 2026: **[decided]**, all three defaults accepted, plus BLAKE3 chunk hashes, positioned layers and five blend modes. Spec in `core/file-format.md`. As first raised:*
Both Phase 1 apps depend on the format, which the roadmap puts in Phase 2. The brush designer is recorded as "the first real consumer of the layered format", and the library's whole premise is lineage-first. Building them against flat PNG folders means retrofitting lineage later, which is the hardest thing to retrofit. The specced MVP (§4.4) is already small enough to build first. This also needs three smaller calls:
- **Manifest serialisation.** **[suggested] JSON.** *Every language in the stack reads it natively: serde in Rust, built in for TypeScript, Codable in Swift. TOML is nicer to hand-edit, but nested per-layer data like lineage gets awkward. Humans will rarely edit manifests; programs always will.*
- **Single file or directory.** **[suggested] A bare directory for the MVP, zipped later as a "pack" step.** *You can inspect it with `ls`, diff it, and debug it without a zip library. It matches project = directory + manifest. OpenRaster shows the zipped form works when you need it.*
- **Lineage reference.** **[suggested]** Keep it a free string in the MVP, as specced, and defer the semantics to "Next". *That way the field exists from day one and nothing needs migrating.*

**2. The Rust GUI stack for the brush designer.** **[leaning] Slint** *(13 October 2026)*. *The **shell** is decided as **Slint** (§4.2). The app template (`zyme-app`, `build/template/`) builds apps on Slint too, for one house style from day one. The canvas question stays open: the brush designer's spike below can still pick egui or iced for a custom wgpu canvas, and the template would follow.*
The portability rule fixes the graphics layer (wgpu) but not the UI toolkit. The candidates to evaluate are egui, iced, Slint, or **Tauri** (a web front end with a Rust core). The fallback is C++/Qt. The criteria:
- Custom-canvas performance.
- How fully the UI can be custom-drawn. *The contained world (§4.6) needs chrome that is deliberately not native.*
- Whether it can share a visual language with desktop Zyme. *Tauri scores here, since desktop Zyme is already heading there. That would make one house style possible across old and new apps.*

**[suggested]** A one-day spike: the same tiny canvas and one erase brush in two candidates. Decide on feel, not on docs.

**3. What is a brush, as data?** *13 October 2026: answered in `core/brush-format.md`. A brush is a greyscale mask: a `.zb` bundle with a manifest, the mask and the brush designer's recipe. Behaviour belongs to each app. The operator framing below, and the card question, no longer apply. The questions as first raised:*
The notes establish that a brush is an *operator* (what it samples, how it displaces, soft erase versus tear) and that every tool consumes the format. Nothing says what the format is. The questions are:
- Is a brush a fixed parameter set, a composable chain of operators, or a small shader or script?
- Where do brush files live?
- Do brushes carry lineage?
- How do desktop Zyme's cards relate to brushes? Is a card a brush plus a constraint?

**[suggested] MVP:** a brush is a declarative parameter file (JSON, matching the manifest) over a fixed set of operator types: erase, blur, smudge, displace. One shared Rust crate executes them, and every app links it. Programmable brushes come later. **[suggested]** Because every app consumes it, the brush format is cross-cutting. It should get `core/brush-format.md` rather than living inside `apps/brush-designer.md`.

**4. Scan and print smoke test.** **[suggested]**
§7 says to test SANE and CUPS "before writing a single brush". It costs an afternoon: a Debian stable live USB with your actual scanner and printer. If it fails badly, it changes the pass-through story before any code depends on it.

**5. The no-undo switch: format flag or tool behaviour?** **[open]** *24 October 2026: app behaviour, through `zyme-canvas`'s undo switch; the manifest flag stays an idea.*
**[suggested]** Make it tool behaviour only for the MVP. *The format records state, not policy, and that keeps the MVP small.* There is an interesting later idea, though: a manifest flag meaning *this piece was made without undo, and stays that way wherever it's opened*. That would turn a tool setting into a property of the work.

**6. Repo conventions.** **[open]** See §10. Decide these before the second commit, not the fiftieth.

### Next — before Phase 2–3

- **Lineage reference target.** **[open]** Does it point at a chunk hash, a composition ID or a server image ID? How does it meet the recursion server's genealogy? *14 October 2026, partly answered: a layer pulled from the Pool's server cache points at the server's URL or ID (`core/pool.md`). Everything else stays open.*
- **Flatten.** **[open]** Does it preserve a lineage summary, or is it a deliberate severing? *Answered for Z (3 November 2026, #164): a deliberate severing. Merge selected, Merge visible and Flatten image leave the merged layer no lineage; Merge down keeps the lower layer's (`decisions-log.md`). Open for the format and other apps.*
- **Garbage collection** of unreferenced chunks. **[open]** Who deletes them, and when? *This interacts with the Composter, which wants orphaned material to stay around.*
- **Concurrent access.** **[open]** The default assumption is that other apps see nothing until a commit, and the last manifest write wins. Let it emerge in production.
- **Foreign formats.** **[open]** Which are realistically readable: PSD, KRA, XCF, Affinity (proprietary, possibly out of reach)? Survey the Rust crates and study OpenRaster as prior art and a possible read target.
- **Designer timing.** **[open]** See §9, item 5.
- ~~**Library data model.**~~ *Decided 14 October 2026: the files are the truth. Any index is a cache rebuilt from them and safe to delete. See §4.3.*
- **Catalogue ranking pass.** **[open]** Current priorities just mirror the roadmap and aren't yet ruthlessly ranked.

### Later

- **Core and extras (§4.2).** **[open]** How extras are offered at first install: a choice in the installer, a `zyme-extras` metapackage, or both? **[open]** A resource budget for the core (idle RAM, disk, GPU features), measured on a Pi. *First data point: the shell uses ~340 MB in panels mode (debug build); a release build on a Pi is the real number.* **[open]** Which tier desktop Zyme (Electron, later Tauri) belongs to. **[leaning]** SANE and CUPS stay in the core: they're drivers, not apps, and the pass-through principle depends on them.
- **ARM.** Building for arm64 and making a Raspberry Pi image. ~~Step 1, arm64 packages; step 2, an arm64 live ISO.~~ *Done 23 October 2026 (#90): `ZARCH=arm64 build/zbuild iso` builds both in an arm64 container, and the UEFI-only ISO boots to the Zyme session in an arm64 VM (UTM on Apple Silicon, `core/distro.md`).* **[open]** Step 3, the Raspberry Pi image: a Pi boots from an SD-card image, not this ISO. *Needed before the Pi 4B tests.*
- **Contained-world shell.** *Partly settled on 13 October: it's Zyme's own shell, shared with the Linux session (§4.2).* ~~Which UI toolkit?~~ *Slint, decided 13 October.* **[open]** How do sub-apps run inside it on macOS and Windows: separate processes behind one full-screen surface, or embedded? How does desktop Zyme (Electron, later Tauri) live inside it?
- **Distro tooling.** ~~`live-build` or `debos`?~~ *`live-build`, decided 13 October.* ~~Wayfire or River?~~ *Wayfire, decided 13 October (§4.2).*
- **The Composter's open questions** (§5).
- **Social infrastructure**, agents, and constraint packs.
- **Newsletter build.**

### Standing tensions — no deadline, keep them visible

- **Social sharing versus "nothing is finished until it's physical".** The current position is opt-in and about making together.
- **AI-agent maintenance versus a browserless machine.**
- **Contained world first versus the ISO as the "real article".** The current position is that the Linux build is a statement of intent, and possibly free.

---

## 9. Gaps and inconsistencies found while consolidating

*These are flagged, not fixed. Nothing here overwrites a decision.*

1. ~~**Phase ordering versus format dependency.**~~ *Resolved 14 October 2026: the `.zyme` MVP moved into Phase 1 (§8, item 1).*
2. *(Resolved 13 October 2026: `core/brush-format.md`.)* **The brush format has no home.** It's called the signature component that every tool consumes, but it has no spec and no open questions recorded. → §8, item 3.
3. **The in-person event is missing from the master map.** **[unrouted]** Earlier context describes Zyme's ultimate shape as an *in-person event*: many people using the collage tool on many machines, all pointed at the server as the shared source pile. §4.8 only describes online peer-to-peer play. They may be the same idea. The social layer's "one machine hosts the round, LAN-game style" design is literally a LAN event, and it needs no matchmaking service at all. If so, the event could be the social layer's **first form**, ahead of anything online. Is it the same thing or a separate one?
4. **iOS Zyme and the portability rule.** iOS Zyme is Swift and iOS-only. The rule says every app must run on all three desktop platforms. Is iOS a companion that sits outside the rule? `core/file-format.md` lists `ios` as a platform. Does iOS Zyme read or write `.zyme`? Relatedly, retrofitting `.zyme` support into either shipped app isn't on the roadmap.
5. **Designer timing.** §4.12 says bring the designer in *early*, since two shipped apps are enough to interpret. The roadmap puts it in Phase 3. Which wins?
6. **iOS Zyme's constraint tag** is `time` because a composition "emerges through time". The catalogue already flags this as a possibly wrong read. *Pull-to-commit is arguably chance.*
7. **Core topics without files.** The process names `design-system`, `portability`, `recursion-server`, `distro`, `agents` and `sustainability` as core topics, but none has a file yet. That's correct under "create a file the first time something needs to go in it". Their content currently lives in §4 of this document.

---

## 10. Working conventions for this repo

### Layout

```
/
├── CLAUDE.md               ← short pointer loaded by Claude Code at session start
├── CONTEXT.md              ← this file: master map + process + decision queue
├── components.md           ← build registry: every component, its status, where it lives
├── decisions-log.md        ← dated raw conclusions, newest at top (pre-build entries not yet merged)
├── apps/                   ← per-app piece files                       (not yet in repo)
│   └── composter.md
├── core/                   ← cross-cutting piece files
│   ├── distro.md
│   └── file-format.md
├── crates/                 ← Cargo workspace, one crate per component (zyme-<slug>)
├── build/                  ← zbuild: crates → .debs → dist/repo
└── vm/                     ← zvm: the QEMU preview loop
```

- **[decided]** *13 October 2026:* `components.md` is the single registry of what needs building. Folders are created when work on a component starts, never in advance. *An empty folder can't say "in progress" versus "done", git doesn't track empty folders, and an empty directory in `crates/` breaks the Cargo workspace.*

- **[suggested]** This file replaces `zyme-os.md` as the master map, so there's one top-level document to keep from drifting. The four existing files carry over unchanged.
- **[decided]** *13 October 2026 (adopted in practice; `CLAUDE.md` and `components.md` are built around it):* **Code goes in a monorepo.** These docs sit alongside a Cargo workspace (`crates/zyme-<slug>`). The alternative was a docs repo plus separate code repos. *The shared crates (format, brush engine) are consumed by every app, and agents can then grep the specs and the code together.* The shipped TypeScript and Swift apps stay in their own repos until they're migrated or adopt `.zyme`.

### Piece files

Every app lives at `apps/<app-slug>.md` (lowercase, hyphenated). Any file in `apps/` is an app. Cross-cutting topics live at `core/<topic-slug>.md`. A new app idea gets a catalogue row first, and its own file once there's more than a paragraph to say about it. **Don't pre-create empty files.**

Front matter:

```yaml
---
type: app | core
status: idea | exploring | specced | building | shipped | parked
priority: P1 | P2 | P3 | unranked
constraint: chance | time | social | depth | other   # apps only
platforms: linux, mac, windows, ios
connects: [file-format, design-system, ...]
updated: YYYY-MM-DD
---
```

Each piece file has the same eight sections:

1. **Purpose:** one paragraph on what it is and why it exists.
2. **Decided:** settled calls, each with a one-line reason.
3. **Leaning:** the probable direction, not locked.
4. **Open questions**
5. **Ideas:** loose and unranked.
6. **Research:** references, prior art, links.
7. **MVP:** the simplest version that could work.
8. **Connects to**

Keep the catalogue in sync whenever status or priority changes.

### Routing rules

- If it's about one app, it goes in that app's file (or a new catalogue row).
- If it's about several apps or the whole ecosystem, it goes in the relevant `core/` file.
- If it changes priorities across apps, update `apps/_catalogue.md`.
- If it changes the big picture, also update this file.
- If you're unsure, put it in `decisions-log.md`, flagged **[unrouted]**.
- **If something contradicts a Decided item, point it out explicitly before changing anything.**
- Rewrite and edit files in place so they stay clean specs; don't just append.

### Session behaviour

- Voice chats are for thinking out loud. In text, or on "distill", summarise the session as dated decision-log entries, propose where each item routes (file and section), then write the updates once they're confirmed.
- Mark every item decided, leaning or open.
- At the start of a session, briefly surface the open questions in the area being discussed.
- *4 November 2026 ([134]):* `decisions-log.md` takes direction changes and author rulings only, not an entry per issue; what an issue settled lives in its WORKLOG entry and the piece file. Piece files are rewritten in place, never appended with dated addenda, and measurements go in the piece file.

### Issues

**[decided]** *15 October 2026:* The work queue lives in GitHub issues. *The many small pieces can then be stacked and worked through in order, by the author or by an agent, without a session having to rebuild the queue from the docs.*

- **Labels.** Every issue carries three: a **scope** (`small`, `large`, `rumination`), a **priority** (`p1`–`p5`) and a **status** (`proposed`, `approved`, `experiment`). The labels already exist on the repo; don't recreate them.
- **Priority.** `p1` means other work depends on it; `p5` is nice to have and may not make it.
- **Scope decides the route.** ~~`small` is committed straight to `master`. `large` gets a branch and a PR.~~ *Revised 28 October 2026* (`decisions-log.md`, #143): **every issue that changes the repo lands through a PR that passes CI** (`.github/workflows/check.yml`, `core/distro.md` §7): `small` on a `fix/NN-…` branch, `large` on `feature/NN-…`, each squash-merged once its checks pass. *A commit straight to `master` is only checked after it lands.* `small` still means little design and no rumination, not unreviewed. `rumination` is a conversation, and what it produces is new issues rather than code.
- **Status.** Only the author promotes `proposed` to `approved` or `experiment`. *Agents may propose work, but never sign it off.*
- **Order and dependencies.** Titles carry an order prefix, as in `[03] Short title`. Dependencies go in the body as `Depends on: [02], [05]`.
- **The work log.** Each completed issue gets an entry at the top of `WORKLOG.md`, in the same commit or PR as the work. *It's the compact history a fresh session reads instead of `git log`.* *4 November 2026 ([134]):* the entry is written first and is the PR body (`gh pr create --body-file`); its shape (`What`, `Where` the branch, at most 5 `Choices`, `Files`; no Verified lists or measurement tables) is in `CLAUDE.md` "Records".
- **Issues and `components.md`.** The registry still records what each component *is* and its status; issues hold the *work*. When an issue changes a component's status, the same commit updates `components.md`. *Otherwise the registry drifts from the queue.*

### Git-specific conventions — **[open]**, with suggestions

- **Keep the decisions log.** **[suggested]** *Commits record what changed; the log records why, and at what confidence.* Commit messages that change a Decided item should reference the log entry date. *4 November 2026 ([134]):* the log is for direction changes and author rulings; each issue's PR body is its WORKLOG entry.
- **Keep `updated:` in front matter.** **[suggested]** *Agents read a file without running `git log`.*
- **Open questions versus GitHub issues.** **[suggested]** Open questions live in piece files, which remain the single source of truth. Issues are for build work, meaning things you can close by doing work. *Otherwise every question has two homes, and they drift.*
- **The filename.** **[decided]** *13 October 2026:* `CLAUDE.md` is a short pointer to this file and `components.md`, and Claude Code loads it automatically at session start. Keep `README.md` as the short public-facing page.

### How the author likes to work

- Default to the simplest viable MVP, with harder features layered on later.
- Breadth of ideas is welcome; quality of what ships is not negotiable. Rank ruthlessly.
- Explain the *why* of the architecture, not just the code. Learning matters as much as output.
- Push back when an idea conflicts with the principles in §2.
- The author works across Arch Linux (programming), Windows (applications) and macOS (laptop), with decent local GPU resources.

---

## 11. Reference and lineage

- **Fluxus event scores:** instruction-based art. The same spirit as the card deck, older and weirder.
- **Oblique Strategies** (Brian Eno and Peter Schmidt): literally a deck of cards for breaking creative deadlock.
- **Oulipo:** constraint as a generative engine; the novel written without the letter E.
- **Dada photomontage:** reductive, recombinant, found material.
- **Surrealist exquisite corpse:** nobody sees the whole picture. The Composter's direct ancestor.
- **Pen plotter history and early generative art:** precedent for machine-executed constraint. Vera Molnár, Nam June Paik.
- **Hundred Rabbits:** tiny, weird, offline-first creative tools built for old hardware. The closest living relative in spirit.
- **Hypnospace Outlaw / Her Story:** the faux-OS-as-application lineage.
- **Eagle (eagle.cool):** the library's starting point, and its point of departure.
- **Git's object model:** content-addressed objects plus moving refs, the analogue for `.zyme`.
- **OpenRaster (`.ora`):** an open layered format (a zip of stack XML plus PNG layers). Prior art and a possible read target.
- **Glitch art and databending:** corrupting bytes while keeping files decodable. The research for the Composter.
- **Dwarf Fortress, Procreate, Rive, Blackmagic, KidPix:** precedents for sustainability.
- **Dress to Impress (Roblox):** the social format's model.

---

## 12. Parked ideas

- **[idea]** Character sheets and the personality engine as a designed artefact (§4.9). They need more building before they're actionable.
- **[idea]** Recursive self-improvement of the OS (automated bug-fixing loops). Interesting, and explicitly not critical.
- **[idea]** Historical constraint packs as both homage and benchmark.
