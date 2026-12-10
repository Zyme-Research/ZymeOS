---
type: core
status: specced
priority: P1
platforms: linux, mac, windows
connects: [design-system, app-template, promise, brush-format, file-browser, io]
updated: 2026-11-24
---

# How apps feel

*Harvested from Zyme Draw (`github.com/stewratt/zymeDraw`, the author's earlier JavaScript version; private; its docs, its design history in `archive/`, 183 commits and the editor code) on 24 October 2026, and settled the same day. The author confirmed the camera and pixel rules one by one and struck two; for the rest, the author asked for the rules that hold for both Zyme Draw and Promise, with **Promise's ethos winning wherever they conflict**: commitment to a destructive workflow, no undo, a finite number of uses per tool.*

*So: every rule in §3 is **[decided]** for every app, unless it's marked **Zyme Draw only** (an opinion of that app, not carried over) or listed as struck (§3.17). Where Promise already has the component a rule is about, the rule is Promise's to adopt, through the issues in §7.*

## 1. Purpose

Zyme Draw took months of back-and-forth to feel right: how the canvas moves, how a brush behaves, which key does what, where the commit button sits, what a notice says. Most of those answers aren't about cards. They're about how any image-making app should behave in the hand. This file holds those answers once, so a new app starts from them instead of rediscovering them, and so the crates that carry them have a spec to be checked against.

It covers **behaviour and feel**: input, camera, brushes, keys, commitment, panels, feedback, words, files. It does not cover the look: colours, type, line weights and radii are Desktop language v0, in `zyme-app/ui/theme.slint` (§2).

**What stays out.** Zyme Draw is one opinion of one tool. Cards, decks, draw order, chance, acts and the Coda stay with it (§3.16). Where a card mechanic hides a general principle, the principle is stated here on its own terms.

## 2. Decided elsewhere

- **The look is Desktop language v0** (`decisions-log.md`, 13 October 2026): ground `#1A1A1A`, ink `#E9E9E3`, one 1px line, zero radius, interaction on the border, one alarm hue `#A9FF00`, Inter and JetBrains Mono, in `crates/zyme-app/ui/theme.slint`. *Zyme Draw's own values (`#252527`, Work Sans, DM Mono, a paper texture under translucent panels) are not imported. Its methods are: every value a named token, colour only where it carries meaning.*
- **Every theme colour comes from `Theme`** ([218]). Its only literals are `ground`, the two inks and `alarm`; `line`, `wash` and `scrim` are the roots at 22%, 8% and 72%, and the shades are the roots moved in Oklch lightness, keeping their hue and chroma: `muted` is ink moved 0.284 towards the ground (`#8F8F8A` on Grey) unless that would bring it under 4.5:1 ([221], below), `pasteboard` (Z's canvas void, Shotgun's void, Viz's default board, and the crop's dimming at 62%) is ground −0.054 (`#0E0E0E`). *A ground with a hue ([219]) then gives shades of that hue.* The literals that stay outside `Theme`, each marked where it stands:
  - **Black and white drawn over pictures:** the marching ants and the outline being drawn, guides, Mirror's axis, the grips' frame and the `Grip` handle, the brush ring, the drop frame, `TurnCursor` (`zyme-app/ui/canvas.slint`); Viz's selection edges and drop frame; Shotgun's holes and their numbers; the colour picker's two markers (`ZColourPicker`, [229]). *They must show on any picture or colour, whatever the theme.*
  - **The colour picker's own colours** (`zyme-app/ui/controls.slint`, [229]): the hue strip's six hues, and the white and black laid over the saturation square. *They are the colours being chosen from, not the theme's.*
  - **Hex as text, not a colour:** Background's default hex (`"#1a1a1a"`), Viz's default board hex (`"#0e0e0e"`). *Rust (`zyme_settings::background`, Viz's board) sets them from the theme before the window shows, so these are only Grey's.*
  - **Colours a person chooses or a picture holds:** Settings' and Viz's swatches (Settings' first is the theme's ground), Custom's first colour (`#2e5e3a`, until Rust sets it), Viz's board colour once set, and Z's mask greys come from Rust, not from `Theme`.
- **Themes** ([219], the author's ruling, 10 November 2026; `decisions-log.md`): `Theme.ground` is set at run time from `settings.json`'s `theme` area (`{"ground": "#rrggbb", "custom": "#rrggbb"}`, absent is Grey), one of two curated masters or, since [229] (#396), the third choice, Custom, a colour of one's own from the colour picker; the alarm never moves. `zyme_app::init` reads it once, and each app gives its window's `Theme` the ground before it shows and **follows a change while it runs** ([230], #397) with one line, `zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground))` (its main `.slint` exporting `Theme`; Slint gives each window its own global and reaches only exported ones). The watch is `zyme-app`'s alone, as the shell follows the background: one Slint timer per process looks at `settings.json`'s stamp (modified time, length, inode) every 500 ms, reads the file only when the stamp moved and paints a window only when its ground did, so an unchanged file costs one `stat` and no redraw; a window gone is let go. Only the file is watched, so it holds on macOS and Windows. Every Zyme app started through `zyme_app::init` follows within about half a second; the shell and Settings also set their own at once; the title bars follow when Wayfire reloads; non-Zyme programs (the terminal, other GTK or Qt apps) keep theirs until next opened. Rust's own defaults follow too, repainted in the app's closure: the desktop's plain colour (the ground) and Viz's default board (`Theme.pasteboard`, read from the window, presented again on a change); the canvas apps' pasteboard is a `Theme` binding and moves with the ground. The resolved tokens (Slint's Oklch, checked against an independent Oklab conversion):

  | Token | Grey | Research blue |
  |---|---|---|
  | `ground` | `#1A1A1A` | `#0047AB` |
  | `muted` | `#8F8F8A` | `#C1C1BB` (since [221]) |
  | `pasteboard` | `#0E0E0E` | `#003699` |
  | `line` | `#E9E9E3` at 22% | the same |
  | `wash` | `#E9E9E3` at 8% | the same |
  | `scrim` | `#1A1A1A` at 72% | `#0047AB` at 72% |
  | title bar, focused / not | `#1A1A1A` / `#2B2B2A` | `#0047AB` / `#1354AF` |

  Contrast on Research blue (WCAG): ink 6.9:1, the alarm 6.8:1; muted was only 2.6:1 under [219] and is 4.7:1 since [221].
- **Ink and muted follow the ground** ([221], #374, so a theme can be any colour). `Theme.ground-luminance` is the ground's WCAG relative luminance, worked out in Slint; `Theme.light` is true above 0.179, where pure white and pure black meet the ground at the same contrast (about 4.6:1), so whichever side a ground is on, a colour reaching 4.5:1 against it exists. `ink` is `#E9E9E3` on a dark ground (Grey's, unchanged) and `#1A1A1A` (Grey's ground) on a light one. `muted` is ink moved 0.284 in Oklch lightness towards the ground, but never closer to it than the lightness 4.5:1 needs (the cube root of the luminance, as for a grey, plus a 0.01 margin on a dark ground and 0.02 on a light one for ink's chroma); on a mid ground that can make muted as strong as ink or stronger. `line` and `wash` follow the ink. The shell's desktop icons are ground-and-ink tiles and follow on their own; the desktop logo keeps its own grey on a dark ground and takes the dark ink on a light one (`colorize`). `zyme_settings::theme::ink` mirrors the rule for the title bars' wash. Wayfire 0.9's title text is always white (`core/distro.md`), so on a light theme the title bars' text is white on a light bar: out of reach without our own decoration plugin. Checked by a test reading Settings' window over every grey and 216 colours. Resolved:

  | Ground | `ink` | ink contrast | `muted` | muted contrast |
  |---|---|---|---|---|
  | Grey `#1A1A1A` | `#E9E9E3` | 14.3:1 | `#8F8F8A` | 5.4:1 |
  | Research blue `#0047AB` | `#E9E9E3` | 6.9:1 | `#C1C1BB` | 4.7:1 |
  | a light one, `#E8E4D8` | `#1A1A1A` | 13.7:1 | `#616161` | 4.9:1 |
  | a dark green, `#1F3D2B` | `#E9E9E3` | 9.8:1 | `#A2A29D` | 4.7:1 |
- **Windows can be see-through** ([244], #419, the author, 12 November 2026): Settings ▸ Background & Themes ▸ TRANSPARENCY's **Windows** slider, beside the bars' ([243]), from 100% (solid, the default) down to 50% and never lower, stored as `settings.json`'s `transparency.windows_opacity` (whole percent; absent, or not a number, is solid). A cosmetic choice: only the window's own ground goes see-through. `Theme.windows-opacity` (0.5 to 1) is set from it and `Theme.window-ground` is the ground at that opacity; `AppWindow` is painted with `window-ground`, so the bars, panels and sidebars that are bare ground let the desktop through. Everything drawn on the ground stays opaque: text, icons and controls are ink; `Theme.line`, ink at 22% on a solid ground, becomes the opaque colour it reads as there (`ink.mix(ground, 0.22)`) while the ground is see-through, as the shell's bars' hairlines did in [243]; menus, sheets, tips, settings panels and Files' large view keep `Theme.ground`, solid, as they lie over other things (*reading surfaces are solid*, §3.6). **Every picture stays solid:** an app draws each picture it shows as `@zyme`'s `ZPicture`, the image on a `Theme.ground` rectangle exactly under what it draws (its own shape when contained), so even a picture's transparent pixels never show the desktop (Files' grid, large view and inspector, Look's image, Z's layer thumbnails, Brushes' mask, Settings' recent pictures); the canvases need nothing, as they already sit on solid ground: `CanvasView`'s pasteboard (Z, Promise), Viz's board colour, Matte's and Shotgun's void. Solid draws exactly as before (`window-ground` *is* `ground`, `line` ink at 22% again). Each app follows it as it follows the theme, one line beside that one, on the same 500 ms tick: `zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity))`; `zyme_app` reads the field itself, as it reads the ground, since `zyme-settings` links it. Settings' own window takes a change at once. **How:** Slint's Qt backend makes every window translucent (its widget sets `WA_TranslucentBackground` and fills the palette's window brush, the window's `background`), so Wayfire composites the ground's alpha with what's under the window; nothing is asked of Wayland, X or Wayfire. **The title bar** is Wayfire's decoration and stays solid: making it see-through would be a Wayfire setting, which the portability rule keeps apps out of. **On macOS** the same Qt path applies and should work (untested). **On Windows** Qt gives only a frameless window a translucent background, so `zyme_app::transparency::SEE_THROUGH` is false there and every window stays solid: the setting does nothing. The winit fallback asks for a transparent surface too (untested). *Not the struck "translucent chrome over the canvas" (§3.17): nothing is laid over the canvas see-through; the ground beside it shows the desktop, and solid stays the default.*
- **The portability rule** (`CONTEXT.md` §4.5): everything below is written for wgpu/Slint on three platforms. Where Zyme Draw's answer was a browser workaround, the port note says what replaces it.
- **Every Slint app links two `tiny-skia`s, 0.11.4 and 0.12.0, and has to** ([390], #677, read in the sources on 23 November 2026; nothing changed). Neither is asked for by a Zyme crate; both come through Slint 1.18.1. **0.12.0** is Slint's SVG rendering (`resvg 0.48.1` ← `i-slint-core`, `i-slint-common`, `i-slint-compiler`), which every icon goes through. **0.11.4** is winit drawing a window's frame itself on Wayland where the compositor draws none (`sctk-adwaita 0.10.1` ← `winit 0.30.13` ← `i-slint-backend-winit`), reached only on the winit fallback of `zyme_app::init`. It can't go by a feature choice: the workspace's `slint/backend-winit` is `i-slint-backend-selector`'s `backend-winit-x11` + `backend-winit-wayland`, and `i-slint-backend-winit`'s `wayland` feature names `winit/wayland-csd-adwaita` outright, so winit on Wayland and the Adwaita frame are one switch in Slint. The only feature that drops the frame is `backend-winit-x11` alone, which takes Wayland out of the fallback (it would reach Wayfire through Xwayland, if at all): that is losing the fallback on the session's own display, against `CONTEXT.md` §4.5, so it stays. 0.12.0 can't go either (`resvg 0.48` needs it, and winit 0.30 pins `sctk-adwaita 0.10`, which needs 0.11). So every app that links `zyme-app`, and the shell, carries both; Gallery's binary (its own winit with winit's default features, no Slint) carries 0.11.4 alone; the tools without a window carry neither. *Trimming Gallery's winit to `default-features = false` would leave `Cargo.lock` as it is (Slint pulls the same winit for every other crate, and Gallery's tests link Slint), so it isn't done here.* `cargo deny` allows duplicate versions (`deny.toml`'s `multiple-versions = "allow"`), so it names none. **Re-check at each Slint bump:** one `tiny-skia` comes when Slint makes winit's Adwaita frame a feature of its own, or when winit takes an `sctk-adwaita` on `tiny-skia` 0.12; then `cargo tree -d | grep tiny-skia` shows one.
- **Undo is each app's own call, and there's no house rule.** Promise has none, as its point (`apps/promise.md` §2). Zyme Draw had undo inside a tool and none across a commit. Rules here never assume an undo exists.

## 3. The rules

*Each rule carries its reason in italics. **Hard-won** marks one Zyme Draw reached only after trying something else first. Sources are in Zyme Draw unless they say otherwise.*

### 3.1 The canvas and the camera

*Confirmed by the author, rule by rule.*

- **A pasteboard, not a porthole.** The artboard sits fixed in a dark void and the camera roams over it. The camera moves the view, never the document. *The Photoshop and PureRef feel: drag it around, zoom it to fill, never lose it.* **Hard-won:** a fixed canvas, then a lens clamped to 0.5–8×, then this (`canvasNav.js`, b6b7265).
- **Zoom with Ctrl/Cmd + scroll, toward the cursor.** Plain scroll does nothing. Zoom is multiplicative and continuous (`zoom *= 1 − Δy × 0.0018`, tuned for a trackpad), from **0.1× to 8×** of the canvas's own pixels. The point kept still is the cursor's *screen* point, not its scene point. *Using the scene point was a latent bug that only matched at 1×.* **Port note:** winit gives line deltas for a mouse wheel and pixel deltas for a trackpad; normalise them before the 0.0018.
- **Pan with Space + drag or Ctrl/Cmd + drag.** One modifier is the navigation key for zoom and pan both. *Space is Photoshop's hand; Ctrl is already the zoom key, so one habit covers both.* **Hard-won** (f2fbb28), with these details, each one a bug first:
  - **Arm on key-down, not mouse-down.** By the press, the hit test has already chosen what you grabbed.
  - **Holding the key changes nothing.** Only a drag pans.
  - **While armed, every other pointer consumer stands down:** a pan never also paints, moves or warps, and never spends a use.
  - **Ignore Space's key-repeat**, and stay armed until *both* keys are up.
  - **Losing window focus disarms.** *Alt-Tab and Cmd-Tab swallow the key-up and leave a stuck hand.*
  - **On macOS, suppress the context menu only while the modifier is held** (Ctrl+click opens it).
  - **One exception, on a layer's corner:** in an app that turns on `Canvas::transforms` (Z), with Move in hand, a Ctrl/Cmd press within 14 px of the current layer's corner distorts that corner instead of panning. Everywhere else Ctrl/Cmd + drag still pans, and Space always does. *Photoshop's Ctrl + corner distort is the habit worth keeping there; a pan from exactly a corner is rare. Decided 28 October 2026 ([90]).*
  - **A second exception, inside the selection:** in Z, with Move in hand and a selection made, a Ctrl/Cmd press inside the selection (at least half selected: inside its marching ants) lifts what's selected of the current layer out of Z as a PNG, a drag past 8 px carrying it to Files or the desktop ([117]); nothing in Z changes. The corner still wins (a Ctrl/Cmd press on a corner distorts, even inside the selection), and outside the selection, with Space, with no selection or with any other tool, Ctrl/Cmd + drag still pans. *A clean split: a pan from inside a selection, with Move, is the rarest place to start one, and Ctrl + drag is how Photoshop drags a selection's pixels (there, onto another document). Decided 3 November 2026 ([117]).* The cursor there still shows the hand (the view doesn't know where the selection is until the press).
- **A soft clamp keeps the artboard findable:** at least **96 screen px** of it stay in the window on each axis. *It replaced a hard edge-pin, so the void around the page is usable.* Tune the feel by using it; don't ship the first constant.
- **`0` fits and centres** the artboard at **0.9** of the window (*"a breath of void, so it reads as a floating page"*). It's the one re-fit entry point: the key, a window resize and every change of context (New, opening a piece) all call it.
- **Content off the artboard shows the crop live:** the outside dimmed (`rgba(18,18,20,0.62)`, one even-odd fill so no seams) plus a hairline edge. Never hard-clip. *The edge line matters because overhanging content covers the page's edge exactly when the boundary matters most.*
- **Overlays are a screen-only pass.** *What hangs off the canvas shows, under the matte, only while Clip to canvas is off (C, with any tool; #252, [150], replacing #123 [76]'s Move-only rule); on, the default, every tool sees the piece clipped.* The crop matte, the brush ring, guides and lattice nodes are drawn over the scene and never reach a save or an export.

### 3.2 Pixels: what you see and what you keep

*Confirmed by the author, rule by rule.*

- **A full-resolution master is the truth; the screen is a proxy.** Saves and exports read the master, never the screen, and every one goes through one choke point. *Zyme Draw's first export upscaled the screen 3×, which went blurry after the first flatten.* Promise already works this way: the canvas buffer is the master, and Save flattens from the layers.
- **Preview cheap, commit once.** While a gesture runs, preview at display scale (sharper at rest, coarser under the hand); the full-resolution result is made once, at release. The shape never changes on release, only its sharpness. *Mid-drag you're steering, and frame rate is worth more than sharpness.* Adjustment layers ([133]) follow it: a Blur's radius dragged is drawn from what's below averaged down near the display scale, and so is its mask painted once the blur reaches past 24 px; both are drawn exactly at the release.
- **The preview must match the export.** Detail generated finer than the preview shows gets averaged away on screen, so the saved piece looks different from the one you made. Generate detail at a scale that survives the preview, and test that preview equals output. **Hard-won** (7cb44d3: grain per master pixel, shown at ⅓ scale, made exports grainier than the editor). *That was Zyme Draw's browser canvas, which averages when it scales down; Slint's Qt and femtovg renderers sample bilinearly instead, so pixel grain shows a grain per screen pixel at about two thirds of its amplitude ([128], #211). Model the screen the app actually has.*
- **A commit and the next state land in one frame.** Never paint the empty in-between.
- **New images land fitted within 65% of the artboard**, aspect kept, centred; when several land, each cascades 36 px down and right of the last *so every one stays grabbable*. Each keeps its native-resolution source however small it's shown.
- **Snap pixel copies to the master grid** (marquees, stamps) so a commit lands 1:1 without resampling. A drag under 6 px a side is a click, not a selection.

### 3.3 Brushes

*Promise already carries the engine's numbers (`apps/promise.md` §3, §6): 35% dab spacing, dabs piling up within a stroke but never past its strength, one falloff curve. These are the rules around them.*

- **Brush size is in screen pixels; zoom is the precision control.** The zoom is divided out in exactly one place. *"Zoom is the precision control, the slider the coarse one." Before, zooming in grew the stroke, defeating the reason to zoom.* **Hard-won** (0e59b42). Promise moves to this when it gets a camera.
- **Size from 6 to 500**, one range for the slider, the keys and the drag-resize, for every brush. Open each tool at the size it's actually used at. *The author's ruling of 24 November 2026 ([400], #691), chosen knowing the cost: he asked for 1000 (a texture tip that large works as a stamp), saw it measured and ruled it too heavy, then chose 500 over the 300 at which every brush held 60 fps. On a fitted 4096² canvas only Erase holds 60 fps at 500; the others run at about 19–32 ms a move (`core/performance.md`, "The largest size"). Smaller canvases and closer zooms are comfortable.* The Size slider's travel is squared (`ZSlider`'s `curve: 2`), so 6–100 takes 44% of it and 6–300 77%: *the small sizes are the ones set finely; linear, 6–100 would be a fifth.*
- **The sliders describe the brush in your hand, not the picture:** settings snapshot at the press and lock at release.
- **One falloff curve everywhere.** Solid core `0.25 × (1 − softness)` of the radius, then alpha `(1 − t)^(1 + 2 × softness)`. *Otherwise "soft" means two things.* One seeded generator for anything random in a stroke.
- **Dabs are ellipses in the target's space** (radius ÷ scale on each axis), wherever a layer can be scaled: *a squashed image must not squash the brush.*
- **Express rates per radius travelled**, converted to per-dab in one place, so spacing can be retuned without changing the feel. Deposit a **fraction** per dab. **Hard-won:** full-strength dabs banded at the dab interval (6a6ebe8). Floor smudge spacing at 0.08 of the radius in 8-bit (*below ~0.05 the change rounds away*).
- **A brush's cost scales with the brush, not the canvas:** dab-sized work, no full-canvas reads per dab. An expensive effect is made once per stroke and warmed at the defaults, so the first stroke doesn't pay at the press.
- **Open faint and let strokes build.** **Hard-won:** an influence went 15% → 30% (*"too faint"*) → back to 15% (*"30% settles too much grain on the first stroke to build up from"*). Every tuning commit says the felt reason. *This matters more with a budget: a stroke that overshoots can't be taken back, and it cost a use.*
- **A warp lattice keeps the gesture:** guides drawn along the real surface, not node to node, *or they promise a crease the warp doesn't have*; a change of density resamples the current shape rather than resetting it. Keep the Catmull-Rom surface and the normal-direction skirt (`warpMesh.js`).
- **No pressure, smoothing or stabiliser.** Raw points joined by straight segments. Left out on purpose until an app asks for them.
- *Zyme Draw only:* **the brush circle chooses the target** (topmost layer within the radius). *Promise works on the current layer, which is its own decided rule.*
- *Zyme Draw only:* **mask erasing with conceal, restore and soften.** *Restore is an undo by another name; Promise's erase writes pixels for good.* **Leaning (24 October 2026, parked with adjustment layers):** an adjustment layer's mask in Z would take every brush, restore included, since Z has undo and no limits; a derivation may leave restore out.
- *Zyme Draw only:* **tools opening on a random setting** (a hue ±20°, a seed).

### 3.4 Keys

- **One hand on the keys, one on the mouse.** The mouse makes the art; keys change tools and fire the primary action. No key should need a look away from the canvas.
- **One dispatcher, scoped:** most specific scope first (an open panel, then the tool, then global). No key has two meanings in one context. A handler can decline a key so it falls through; only the one that acts consumes it.
- **Borrow artists' conventions over logical first letters**, and never steal keys the shell or the compositor owns.
- **Mod is Cmd on macOS and Ctrl elsewhere.** Match keys that change under Shift by physical key where the toolkit allows (`[`, `]`).
- **Alt is allowed.** ~~Never dispatch Alt combinations (macOS Option characters).~~ *Amended 29 October 2026 ([96]):* the ban came from Zyme Draw, where Alt clashed with some other hotkey system, and it cost Z Photoshop's Alt habits (subtract, Alt-click a mask, Alt-click Add mask). Alt as a pointer modifier (click, drag) is free on every platform. Alt + a key works with Mod; a bare Alt + letter is a last resort, because on macOS Option types characters. The key dispatcher still declines Alt key combinations until a key needs one; a scope that takes one must check `alt`. *The first (4 November 2026, [139]): Z's Mod + Alt + Shift + W for Export layer as PNG (Photoshop's Export As), taken in Z's own dispatcher after its panels and before the shared one.* *Re-assess if the old conflicts come back: note where and with what.*
- **A focused text field gets every key**; the check lives in the dispatcher, not in each handler.
- **Shift + a key is the bigger or inverse version of it**, never something unrelated.
- **Brush size keys, everywhere a brush exists:** `[` / `]` size ±5 (Shift ±10, in screen px), the step times the size in hundreds, rounded, from 150 px (±15 at 300, ±25 at 500; [400]), so the large end is crossed in fewer presses. **Shift + drag** on the canvas resizes: the ring anchored at the press, 1 px dragged = 1 size unit, right grows, the slider following. A resize is never a stroke and never spends a use.
- **Keys and the panel share one setter**, so the panel always shows what the keys did.
- **Esc backs out one level and never commits.** A panel open: it closes. A drag in progress that hasn't marked anything: it's abandoned. Otherwise the key falls through.
- **Destructive actions never sit on a bare letter.** **Hard-won:** Restart on R was *"too cheap"* for something that destroys the piece and moved to Shift+R. *"It destroys the piece, so it takes two keys."*
- **Weighty, irreversible choices are click-only**, never Enter, *so a fast double-press can't confirm them* (1addaa8). In Promise: New, which ends the piece and its budgets.
- **Leave ceremonial moments unbound**, and don't bind keys nobody asked for (digits for strength were proposed and rejected).
- **Discoverable without a tutorial:** every control's hover names its key ("Blur — B", "Gwarp — G"), and one Keys sheet lists them. The sheet is modal and swallows keys; Esc or a click closes it.
- *Zyme Draw only:* **the mask grammar** (E erase, R restore, S soften, W arrange, X swap, H hard/soft). *Promise's and Z's tools keep their own letters (V, B, D, E, S, G, I). Amended 30 November 2026 ([470], #822), the author's ruling: Warp, Smudge and Noise became Deck's Gwarp, Smieer and Dust, and their keys followed the names, N and W giving way to D and G ("there are no users, so there are no habits"). In Z, D is Dust on a mask too, and the mask Brush's reset moved to Shift + D (1 December 2026, amending [153]).*
- *Zyme Draw only:* **arranging keys** (arrows nudge, `,` `.` rotate, `-` `=` scale). *Promise moves layers freely by hand; add these only if layers gain rotation and scale.*

### 3.5 Commitment and the irreversible

*The most relitigated area in Zyme Draw, and the heart of Promise. The card version ("the deck is the button") stays with Zyme Draw; these are the principles under it.*

- **A destructive step needs a felt boundary, and it can be motion rather than friction.** *Zyme Draw tried a second press, then nothing, then a reveal overlay, before the flip itself became the boundary.* In Promise the boundary is the release: the stroke is in the pixels, and the tool's button wears down as it's spent.
- **Every unit of work ends the same way.** A tool never inverts the universal gesture. **Hard-won** (942030e, f608f4b, f7c8e89). In Promise every mark ends at release.
- **Spend only what was used.** A press that never moved, a press away from a warp node, a pan, a resize: none of them is a gesture, and none costs a use. An import is spent only once its picture lands (Promise already does both).
- **The primary action sits in one fixed place**, and stays physically away from other controls. **Hard-won:** a commit button a few px from another made a near-miss fire the wrong one (4ec02f8).
- **A slow step shows its correct partial result at once** and says, beside the canvas, what it's still waiting for. No spinner.
- *Zyme Draw only:* one action that commits and deals the next card; Enter as "advance"; the review beat held after a commit; previewing a returning image before it goes live; pulling prints of earlier states. *Promise has no rounds to advance and no earlier states to show.*

### 3.6 Panels and controls

- **Canvas takes the elastic space; a fixed side panel holds the controls.** Its order: a small uppercase header, the tool's name, its controls. The panel never scrolls as a whole; one region inside it does.
- **The panel knows nothing about specific tools.** Each tool declares its controls and defaults, and the panel renders what it's given. A tool never flattens the image itself; the host does.
- **One shared brush block**, never copied into a tool: *"a private copy would be the same block, drifting."* A shared component takes plain props, with no "which app am I in" flag.
- **A control row is three columns:** label, control, value (mono, with its unit: `40px`, `15%`, `12°`). Values from 0 to 1 show and edit as whole percentages.
- **Hide controls that don't apply; don't disable them.** But a disabled control that still carries information stays readable. *A spent tool in Promise is the decided exception: it stays, faded, as the record of what was spent.*
- **Modes are icons with hover names**, plus a hint line saying what the active one does. *"The words were hard to teach."*
- **One behaviour is one tool**, not a mode in a dropdown. A global effect always has an amount control. *Z's Select is the exception ([166]): its selection tools take too much of the bar and the keys as tools of their own.*
- **Related tools can be one tool with kinds** *([166], replacing [130]'s flyout on the bar)*: one bar slot and one key; the options bar starts with a dropdown of the kinds (`@zyme`'s `ZFlyout`: glyph, name), the one in hand on its face; the key again goes to the next kind, Shift + the key to the previous, and the kind last used is remembered. In the settings it's one entry. Z's Select (Q) is the first.
- **A colour is picked, not typed** ([229]): wherever a colour is chosen, curated swatches (where there are any) and then `@zyme`'s `ZColourSwatch`, marked in its corner, which opens `ZColourPicker`: a small panel with a saturation and lightness square (saturation across, lightness up), a hue strip, and a swatch of the colour beside its hex for an exact value, each following the others. A drag is taken when it's let go, hex on Enter, so the app takes one colour per gesture; Escape or a press outside closes it. One picker serves a page, told which swatch opened it. Settings' Custom theme and background colour and Viz's board use it.
- **A value that stays is a slider; a change that's baked is a jog strip** ([236]). `@zyme`'s `ZSlider` holds a value: a handle on a track, the value beside it (Z's ADJUST, the options bars, Promise's Image sheets until Apply). `@zyme`'s `ZJogStrip` holds none: an endless strip of ticks with no handle, no centre mark and no position, pressed and dragged left or right to push (a unit a pixel, clamped at the row's range, where the ticks stop), the push beside it only while held (+12, -4) and nothing at rest. Let go, the push is over and the strip looks as it did before, so nothing snaps back. *A slider that springs back to 0 after a bake doesn't say that something permanent happened; a strip with nothing to return to does.* Promise's ADJUST rows use it.
- **A text field never hides what's typed** ([239]): `@zyme`'s `ZField` scrolls its text with the caret, as a line edit does, so the arrow keys, Home and End reach both ends; it says when the pointer is over it (`has-hover`) and when its text is wider than it (`overflows`), so a page can show the whole value: Settings' Pull server shows it in a solid tip under the field, as Files' badges show what they list. A field that holds a long value takes the column's width rather than a fixed one.
- **A reset appears only once its value has moved off the default.**
- **Keep the work visible while deciding anything about it.** Resolve the choice beside the canvas. If an overlay must cover it, the overlay shows the current work.
- **A full-screen decision owns its one action;** the other primary controls go rather than sitting inert.
- **Captions go outside the art**, never on it under a scrim. **Reading surfaces are solid.**
- **Handles get a fat hit area:** 14 screen px.
- **On-canvas guides read on any ground:** a light line over a dark one, at a width independent of zoom. (Promise's brush ring already does this.)
- **Mark a selected swatch with an outline outside it**, not a border change: *the chip is its colour.*
- *Zyme Draw only:* undo and redo as the last row of a tool's controls.

### 3.7 Visibility tiers

*Decided by the author, 3 November 2026 ([119], from [99]): "we need some kind of UI/UX rule to be put in place that doesnt just keep adding single buttons for each new requested feature". Every feature had been getting its own always-visible button, and conditional ones (Z's mask buttons, mirror and flip) were taking the space the everyday ones need.*

- **A control's visibility follows how often it's needed.** Four tiers, most visible first:
  1. **Always:** used every session: the tool list, the layers, Save. Few, and each one needs a reason.
  2. **Contextual:** shown only while it applies (a selection exists, the layer has a mask, a tool is chosen) and gone otherwise, as §3.6's "hide controls that don't apply" asks. In a canvas app it lives in an **options bar** under the top bar (Photoshop's), not in panels that stack up beside the canvas.
  3. **Menus:** a menu bar (File, Edit, Image, Layer, Select… as the app needs) and right-click, for occasional actions.
  4. **Keys only.**
- **A new feature starts in tier 3:** a menu item, plus a key if it's frequent. It's promoted to tier 2 or 1 only with a stated reason, written where the feature is specced. *The default is the least visible place that still lets it be found; the burden of proof is on visibility, not on hiding.*
- **A control is never in two visible tiers at once.** A menu item and its key are fine (keys aren't visible); a button and a panel, or a button and a menu item, for the same action aren't. *Two places for one action is the clutter this rule exists to stop.* Example: Files' bottom-right buttons (new folder, rename, copy, cut, paste, trash) were removed in [109]; those actions live in the right-click menu and the keys, and the bottom right holds only the size slider.
- **Where it's going.** The menu bar is `@zyme`'s `ZMenuBar` ([120]): drawn in the window, titles in the top bar, F10 to open from the keys, no Alt mnemonics (§3.4's dispatcher declines Alt); Z's application of the rule is [121] (menu bar, options bar, layers-only right side, built 3 November 2026, #181): Duplicate and Delete went into the Layer menu and a row's right-click, the selection's actions into the options bar's right end, and the eyes, blend modes and Opacity stayed in LAYERS as the layers' own properties (tier 1). Promise's is [204] (#338, 10 November 2026): Z's window with less in it, a File and an Edit menu, an options bar, and the right side down to the picture in hand's blend and opacity.
- **Exceptions the author asked for.** Z's **Adjust** section ([131], #214, 4 November 2026): hue, saturation, lightness, brightness and contrast moved from the menu tier (Layer ▸ Hue/Saturation…'s sheet, [122]) to always visible at the top of Z's right panel, because they're everyday utilities, not occasional ones. The Layer menu item and Mod + U stay, and now only focus the section rather than doing the adjusting again elsewhere, so the action itself is still in one visible place. *A promotion by the author's word, recorded here so it reads as an exception, not a precedent.*

### 3.8 Choosing images

*Zyme Draw only, for now: Promise's import is blind. Kept for the next app that shows images to choose from.*

- Images being chosen get the largest cells the area allows and never scroll; the shape follows the count (≤ 3: one row; ≤ 8: two; else three). *"The images are the entire decision."*
- Click to take, click again to put back, then confirm; selected tiles carry a small uppercase badge; a footer reads the selection back.
- A preview with nothing to compare shows the image whole.

### 3.9 Feedback, notices, motion

- **Nothing changes out of sight.** When something is used up or goes, a one-line notice says so. **Hard-won:** a quietly spent token read as a bug (*"the thumbnail was gone"*). In Promise: a tool running out.
- **A notice is one-shot and cleared by the user's next action, not a timer**, *so it can't be missed*. One slot; the newest wins. It slides in over 320 ms from −6 px.
- **Motion has weight: a press, a print. Never arcade.** No confetti, no bounce, 0% overshoot: *"motion that flatters is wrong."* 120–150 ms for hover and borders (`Theme.border-motion`), ~320 ms for a notice, ~400–560 ms for the one big transition. Every animation has a reduced-motion version with none.
- **The commit is the moment that most needs choreography.** *The most consequential moment in the app was visually a no-op.* Play it after the frame is drawn, never over a half-drawn one.
- **Sound, if any, rides the motion, not the input**, attached to the animation so every surface gets it.
- **Things arriving stay quiet:** *a supply line, not a feed with badges.*

### 3.10 Words

- **Plain mechanics first, then at most one short clause of flavour.** **Hard-won:** "poetic, not literal" overshot, and 44 strings were rewritten.
- **The legibility clause: the register isn't total.** Creative surfaces can carry flavour; utility and navigation are named plainly. **Hard-won:** "Fitting the machine tools" *actively obscured an error*.
- **Pick one register and hold it.** Name tools for the gesture, not the algorithm. A name should be understood from watching someone use it once. Design-conversation vocabulary never reaches the UI.
- **Commitments take active verbs:** "Keep it", not "Leave it". Buttons are verbs.
- **Busy labels are a verb and a real ellipsis** ("Importing…"). Never personify (*"The folder is empty"*, not *"…has nothing to offer"*). Degraded copy says what failed and what to do next.
- **Titles are short and uppercase; hints are full sentences about what happens next.** Lists use a middle dot. One name per moment. Tooltips are literal.
- **Ids are permanent; display names are free.** A rename of an id is its own commit, ending with a grep for the old id that comes back empty.
- **All of an app's copy in one place**, with `{token}` placeholders. *How, in Slint, is open (§4).*

### 3.11 Files, folders and settings

*Mostly Zyme OS's already (`zyme-io`, `io.json`, Files' pickers); where Zyme OS has its own answer, it wins.*

- **Never hard-code folders.** Keep them per machine; a missing settings file means "nothing saved yet". A partial save merges. Store the resolved path.
- **Settings are hot:** re-read at the next boundary, never mid-gesture, never needing a restart.
- **Validate per field, in plain words, under the field.**
- **Re-read input folders on every draw**, *so a folder still filling feeds later picks.* A dead source fails as one broken item, never a dead session.
- **Saves never overwrite by surprise**, and the output folder is checked when it's written to. A done state says where the file went.
- **A stale saved file degrades:** unknown ids dropped, never a crash.
- **State you can `ls` is state you can trust.**

### 3.12 Optional machinery, loading and errors

- **Optional heavy dependencies degrade; they never block.** Offer them, install in the background, let declining be fine. Mark them installed only after every step succeeded.
- **Nothing hangs forever on "Loading…".** Every surface has an error state that prints the error.
- **Load heavy pieces when they're first needed**, and say the first use is slow.

### 3.13 Performance and measuring

- **Measure before adding a degraded mode.** Rendering the same way at every moment avoids a *settle-pop on release*.
- **Coalesce input to one render per frame** (Promise: #51).
- **Measure where the work actually happens.** On Canvas2D, per-stage timings lied twice. **Port note:** on wgpu, time GPU work with timestamp queries.
- **Keep scaling near 1:1:** downscale once per size (a mip level) and draw at about its own size.
- **Ship compressed assets, keep originals** (`pngquant --quality=70-95`, lower only after a visual check).

### 3.14 Working method

- **Fill in a spec sheet before code.** The lines that resist an answer are the remaining design work.
- **Build hollow end-to-end first** so pacing is cheap to tune; put the risky technology early.
- **Tuning knobs live in one place** (Promise: `tools.rs`), and every tuning commit says the felt reason. Change one thing per try.
- **The debug loop:** health check → drive the real app → triage (crash > error > broken behaviour > visual > cosmetic) → fix the root cause → prove it with before/after pixels → log it. It never "fixes" a designed mechanic.
- **Read-audit shared code for one-app assumptions.**
- **Release checks assert what was published.** *Exit 0 proves nothing.*

### 3.15 Windows: a window stops at its minimum size

*The author's ruling, 18 November 2026 ([293], #510; `decisions-log.md`), laid in [299] (#516). It replaces §3.8's line "things that must stay legible scroll instead of shrinking past a minimum size", which was Zyme Draw's and about one grid. This one is every app's; the apps take it one by one ([300] Files, [301] Z, [302] Promise, [303] the rest).*

- **Nothing in an app is ever hidden behind a window that is too small.** Every window has a minimum size, worked out from its contents, and can't be dragged smaller. Above the minimum, lists and pages scroll; nothing is clipped; nothing scales. *It's what macOS, Windows, GNOME and KDE all do. Repacking or shrinking the contents was the other answer and costs more for less: a control that moves or shrinks under the hand is harder to use than a window that stops.*
- **The minimum comes from the layout, not a number.** A window whose root is built from Slint layouts reports its own minimum: Slint adds up what the layouts need (each row's and column's minimums, their padding and spacing, a text's own size) and gives the window the result. So an app writes no `min-width` and no `min-height`, and the minimum is right again by itself when a panel opens or a label gets longer. *A hand-set number is wrong the day the contents change, and nothing says so.*
- **What the minimum counts** (Slint 1.18.1, `i-slint-compiler`'s `default_geometry` pass, checked by `zyme-app`'s tests): the window takes the largest minimum among its direct children that are placed by the window, not by hand. A layout counts, and so does anything holding a layout; a child given an `x` or a `y` does not, and neither does a `Rectangle` with nothing in it. So:
  - **The window's content is one layout at the root** (or a few, each filling the window). Overlays that fill the window (`ZMenu`, `ZMenuBar`, a sheet's scrim) stay beside it, as they are.
  - **What's placed by hand must sit inside something the layouts size.** A label at `x: 340px` on the root is not in the minimum, and is the first thing cut off.
  - **What can outgrow the window scrolls:** a list, a page of settings, a long row of tools go in a `Flickable` (or the app's own scrolling page), whose own minimum is small. That is where "above the minimum, lists and pages scroll" is decided: by what is put in a scroller and what is not.
  - **A window's own `min-width` or `min-height` replaces the layouts' minimum,** it doesn't add to it, so one set too small lets the window shrink past its contents. Don't set them. *Settings did until [303] (520 × 320, from before this rule); its minimum is now each page's own, from its layout (`apps/settings.md`).*
- **`AppWindow` has a floor: 240 × 160.** An empty `Rectangle` with that minimum, in `AppWindow` itself (`zyme-app/ui/theme.slint`), under everything the app adds. It paints nothing and takes no room; it only counts towards the minimum, so a window with no layout to count still can't be dragged to nothing, and a layout that needs more wins. *A floor, not a size: no app is meant to be 240 × 160. Every app inherits `AppWindow`, so every app has it, and one from `build/template/` gets the whole rule without doing anything: its root is a layout.*
- **The check is a test, in every app:** `zyme_app::testing::assert_fits_at_minimum(&app)` (the `testing` feature, asked for from the app's dev-dependencies). On Slint's testing backend it reads the minimum the window reports, sizes the window to it, and fails if anything the window paints (text, pictures, paths, a rectangle with a fill or a border) is drawn outside it, naming each and where it is. What a `Flickable` or a `clip: true` cuts is judged by what shows, so a row scrolled out of view passes and a button past the window's edge fails; what is invisible or paints nothing (a touch area reaching past the edge) isn't looked at. It also fails a window that reports no minimum at all. An app calls it once for each state that shows more (a panel open, a sheet up): the minimum is read again each time. The template's `nothing_is_cut_off_at_the_minimum_size` is the model. *The testing backend measures text by its own rule, not by the fonts, so the test proves the layout (everything is inside the minimum the window reports), not the number of pixels on screen.*
- **How the minimum reaches the platform** (read in Slint 1.18.1's source, not changed by us): `i-slint-core` hands the backend the root's constraints when the window shows and again whenever they change (`WindowProperties::layout_constraints`, behind a property tracker). The Qt backend, which every app runs on, calls `QWidget::setMinimumSize` with it, rounded to whole pixels (`i-slint-backend-qt`'s `update_window_properties`); the winit fallback calls `set_min_inner_size`. From there it's the platform's: on macOS and Windows the window manager holds a window at its minimum. On Wayland Qt sends it to the compositor as `xdg_toplevel.set_min_size` (QtWayland 6.8.2, `QWaylandXdgSurface::setSizeHints`). No app touches Wayland for any of it (`CONTEXT.md` §4.5).
- **In the Linux session it is read, not seen, and what was read is that it doesn't hold yet.** Nothing here was run in a booted session. From the sources:
  - **Wayfire 0.9.0, the one trixie ships (0.9.0-5), keeps the client's minimum but doesn't use it when a window is dragged smaller.** `xdg_toplevel_t::get_min_size` returns it; the `resize` plugin's `input_motion` (`plugins/single_plugins/resize.cpp`) only stops at 1 × 1. The clamp came later: "resize: Respect client minimum and maximum sizes" (WayfireWM/wayfire #2434, commit `788996085`, February 2025), in 0.10.0 as `calculate_min_size`. None of Debian's patches on 0.9.0-5 carries it.
  - **Qt doesn't hold the line itself.** QtWayland 6.8.2 takes the size the compositor sends as it is (`Toplevel::applyConfigure` → `QWaylandWindow::resizeFromApplyConfigure` → `setGeometry`, with no bound to the minimum), and xdg-shell lets a compositor ignore the hint.
  - So, by reading: in today's session a window dragged past its minimum keeps shrinking and its contents run off the edge, as before; on macOS and Windows, and on a Wayfire from 0.10, it stops. The apps' side of the rule (the minimum is reported, nothing is cut off at it) is done and tested either way; holding it is the session's (§4).
  - **To look at in a booted session:** `wayfire --version`; then drag the bottom-right corner of Settings inwards (its minimum is each page's own since [303]; 311 × 386 on Displays before the outputs are read) and of an app from the template (240 × 160), and see whether each stops. `WAYLAND_DEBUG=1 zyme-settings 2>&1 | grep set_min_size` shows the minimum being sent. Then snap a window to half the screen (Super + ←) on a narrow output: a snapped or maximised window is sized by the compositor, on any Wayfire, and a half narrower than the app's minimum will cut it off.

### 3.16 Stays with Zyme Draw

- The deck as the button; dealing; the flip as the turn separator; the opening pick of two; Stash Return; acts, death cards and the Coda; Delay tokens; deck sizes.
- No undo across commits as a *mechanic of rounds*, history cleared at commit.
- "Not a game": the ban on play, win, score and turn exists because Zyme Draw borrows game mechanics. The general part is §3.10's "pick one register".
- Set knowledge free, order never shown.
- Place green and stash amber, the card corner, the flip and its sound.

### 3.17 Struck

- **A tool constrains the shared camera with a zoom band** rather than owning the view (Zyme Draw's `focusRect`, `setZoomBounds`). *Struck by the author, 24 October 2026.*
- **The artboard is not the buffer: pass the document size explicitly to all geometry.** *Struck by the author, 24 October 2026.*
- **No standing progress meters.** *Promise's wearing buttons are a standing meter of what's left, and that's decided.*
- **Errors need no colour.** *Zyme OS has the alarm hue for exactly that.*
- **Translucent chrome over the canvas.** *Desktop language v0 is opaque.* (Still struck: [244]'s see-through windows let the desktop through the window's own ground, beside the canvas, never over it, §2.)

## 4. Open questions

- **The copy file in Slint.** One place for an app's strings: Slint's `@tr` translations, a TOML file loaded by `zyme-app`, or Fluent? Not needed until a second app shares wording.
- **Sound.** Does Zyme OS have sound at all, and is it the shell's or each app's?
- **Machine-readable.** The design system is decided to be machine-readable (`CONTEXT.md` §4). Is this file its behaviour half, beside the Paper page's visual half, and in what form?
- **Where the camera lives** once a second app has one: `zyme-app`, or a canvas crate of its own.
- **Holding a window at its minimum in the Linux session** (§3.15). Trixie's Wayfire 0.9.0 doesn't, by its source; 0.10 does. Move the session to a Wayfire that has the change (0.10.0 is in Debian unstable, not trixie), carry that one commit as a patch on our own package, or leave it until the base moves? And what should snapping to a half do with a window whose minimum is wider than the half? The session's to answer (`core/distro.md`), after a look in a booted one.

*Settled 24 October 2026:* brush size is in screen pixels (§3.3); Promise keeps its own tool letters and takes only the size keys from the brush grammar (§3.4); undo is each app's call (§2); zoom runs 0.1–8× of the canvas's own pixels (§3.1); no translucent chrome (§3.17); pressure, smoothing and the rest stay out until an app asks (§3.3).

## 5. Ideas

- **Each rule gets a check:** a test in the crate that carries it (the preview equals the save, Esc never marks, a pan never spends), so the doc and the code can't drift.
- **A `zyme-app` keymap** with scopes and the focused-field check built in, once a second app needs one.
- **A copy editor for Slint apps**, Zyme Draw's `tools/copy-editor.html` rebuilt over the one copy file.
- **The debug loop as a skill**, driving apps through the same paths their tests use.

## 6. Research

Zyme Draw, where each part came from:

- `hotkeys.md` (the key system and its reversals), `ui_design_notes.md`, `CLAUDE.md` (tone and the legibility clause), `WORKLOG.md`.
- `to_do/canvas_pasteboard_plan.md` (the camera), `to_do/copy_audit.md` (the copy rewrite), `to_do/app_plan.md`, `to_do/server_plan.md`.
- `archive/` (v3, v4 and the redesign; `ui_flexibility_audit.md`; `debug_loop.md`), `card_anatomy.md` (the spec sheet).
- Code: `frontend/src/editor/canvasNav.js`, `brushCore.js`, `smieerSession.js`, `warpMesh.js`, `masterRaster.js`, `artboardMatte.js`, `keymap.js`, `sessionBindings.js`, `cards/maskControls.jsx`, `cards/registry.jsx`, `GridPicker.jsx`, `copy/uiText.js`, `backend/image-source.js`.
- The commits most often cited: 1fbf955 (one action commits), f2fbb28 (one navigation modifier), b6b7265 (the pasteboard), 0e59b42 (screen-constant brush), b619793 (preview resolution, measuring, warp), 7cb44d3 (preview equals export), f7c8e89 (every unit ends the same way).

## 7. MVP

**How this file is used.** A new app starts by reading §3 and saying, per section, where it differs and why; those differences go in its own piece file. A shared crate cites the rules it implements.

**Promise first.** Each rule that touches a component Promise already has becomes Promise's, built in Promise and lifted into a shared crate only when a second app needs it (*simplest viable first*):

| Issue | Rules | Promise before | Landed |
|---|---|---|---|
| [55] The camera | §3.1 | A fixed fit at 0.94; no zoom, no pan; strokes start only on the canvas; layers clipped at its edge | PR #98, 0.5.0 |
| [56] Brush size in screen pixels | §3.3, §3.4 size keys | Canvas px 10–600; `[ ]` ±20; no Shift + drag | 47ceccd, 0.5.1 |
| [57] Keys | §3.4 | Bare letters in one `key-pressed`; no Keys sheet; hovers don't name keys; Esc only closes Settings | b66ab26, 0.5.2 |
| [58] Warp previews at display scale | §3.2, §3.3 lattice, §3.6 handles | ~60 ms per drag step on a 1000 px layer; nodes drawn without the surface | PR #99, 0.6.0 |
| [59] Grain that survives the preview | §3.2 | Grain per canvas pixel, softened on screen at fit | 01e4813, 0.6.1 (4 × 4 cells); back to pixel grain in [128] (#211, `zyme-canvas` 0.18.2) |
| [60] Imports cascade | §3.2 | Each import lands at the same centre | 8de8578, 0.6.2 |
| — | §3.9 notices, §3.4 New click-only | Already: "Blur is spent." on the status line, cleared by the next mark; New is a button, asked twice on an unsaved piece | already |

The card app is rebuilt later, on top of what these leave behind.

## 8. Connects to

- **design-system:** the behaviour half of it; the visual half is Desktop language v0 (`theme.slint`, the Paper file).
- **app-template:** `AppWindow` carries the window's floor and `zyme_app::testing` the check that nothing is cut off at the minimum (§3.15); `build/template/` starts an app with both. It should carry the keymap, the camera and the copy file once they're shared.
- **promise:** the first app to take each rule (§7).
- **brush-format:** brushes and their size keys.
- **file-browser, io:** §3.11 is mostly theirs already.
