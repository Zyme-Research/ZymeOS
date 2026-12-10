---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [design-system, title-bar, app-feel, shell]
updated: 2026-11-22
---

# Tight bevel

## 1. Purpose

One of Zyme's two **looks** ([354]): a window in a thin metal frame with a flat title row, controls shaped as keys and channels. Both looks draw the same Plain icons (§3.4). The other is **Original**, the flat Desktop language v0 (`decisions-log.md`, 13 October 2026) every window had before, and the default. The author designed Tight bevel in the Paper file "ZymeOS Desktop Design", page "Theme — Tight bevel (locked)", and locked it on 19 November 2026; it was built on the integration branch `burn/2026-11-19-tight-bevel` ([335]–[353]) and, since [354], is chosen in Settings rather than replacing Original, so both ship on one install.

The name: a squared rectangle with a few-pixel corner, no slants and no pills.

## 2. Decided

- **[decided]** Two looks, one setting ([354], the author's ruling): `look` in `settings.json`'s `theme` area, beside the theme's colours, `"original"` or `"tight-bevel"`; absent is **Original**, so a fresh install and every existing one look as before. Set in Settings ▸ Background & Themes (APPEARANCE, above the theme). → `decisions-log.md`, 20 November 2026.
- **[decided]** Icons are part of the Tight bevel look; type glyphs remain the Original look's. Both ship; there is no separate icon switch. → `decisions-log.md`, 20 November 2026.
- **[decided]** Gallery is inside it, drawing it itself ([383], #663; `decisions-log.md`, 22 November 2026): still its own winit window and wgpu renderer, with the frame, the bar, the rail, the menus and the type drawn in its overlay to `AppWindow`'s measures (`apps/gallery.md` §2). Orb is inside it, a Slint window since [363] (#628) with its panel and status rail since [365] (#630). *Until [383] this line read "Gallery is outside it: its own window, as before"; the author's issue rewrote it.*

### 2.1 Where a look lives

For whoever designs the next theme or look: every place a look has to be drawn, and why there is more than one.

- **`zyme-app`'s `AppWindow` and shared widgets (Slint):** every ordinary app, and Orb, which is a Slint window showing its own wgpu picture. `crates/zyme-app/ui/theme.slint` (`Theme`, `TitleBar`, `AppWindow`, `StatusRail`), `corner-mark.slint`, `controls.slint` (keys, channels, menus, fields, sliders), `icons.slint`. One switch, `Theme.look`, reaches all of it.
- **Gallery's own overlay (wgpu):** the frame, the bar, the rail, the menus, the start card and the type, drawn by hand in `crates/zyme-gallery/src/frame.rs`, `menu.rs`, `overlay.rs` and `palette.rs` (the tokens worked out from the ground in Rust), because a walkable 3D room keeps its own window and renderer for speed and pointer hold. The comparison test (`src/likeness.rs`, against `AppWindow` rendered on Qt) is what catches drift: a new look, or a changed measure, needs its reference pictures rendered again and the overlay made to match.
- **The shell (Slint, its own surfaces):** the top bar, the taskbar, the start menu and the desktop's icons, `crates/zyme-shell/ui/` with its own `Metrics` and the shared `Theme` (§3.5); the wallpaper's logo is still pre-scaled PNGs.
- **Wayfire's restyled bar, for windows that aren't Zyme's** (a Debian app, Calamares, and any Zyme app while OWN TITLE BARS is off): `[decoration]` in `crates/zyme-session/wayfire.ini` and the colours the session's generated config writes from the theme (`zyme_settings::theme`). It takes a colour for the focused and the unfocused bar, a font, the title's height, the border's width and the buttons' order, and nothing more: no metal gradient, no corner mark, no mono caps or tracking, its own button shapes, no status rail. A look reaches it only as far as those keys go.

*The rule behind it:* an app that draws 3D at frame rate keeps its own renderer, and takes the look by drawing it itself (Gallery, [383]) or by sitting inside a Slint window only where that was measured and accepted (Orb, [363]).

The spec below carries [leaning], as the look's details may still move.

## 3. Leaning

### 3.1 Anatomy

- **[leaning]** **Frame:** 3px of metal on the left, right and bottom of the window. A vertical gradient `#323231` (top), `#242423` (50%), `#212120` (bottom). A 1px lit top edge (ink at 20%), a 1px dark bottom edge (black at 60%), a 1px outline `#0A0A0A`. Outer corner radius 3px.
- **[leaning]** **Bar:** 22px, flat (no sunken title channel), the same metal as the frame. The title is in mono caps, 10px/12px, letter-spacing 0.08em, ink, starting 25px from the window's left edge. Minimise, maximise and close are plain glyphs (– ▢ ×) in muted, 10px, at the right with 8px padding.
- **[leaning]** **Corner mark** ([352], the "04 Shell" board, approved 20 November 2026): Zyme's logo, the source-of-truth vector (`crates/zyme-app/ui/icons/logo.svg`, one evenodd path on a 24-unit grid, traced from the favicon), scaled 1.75 with its centre on the window's top-left corner, so only the bottom-right quarter shows, clipped to a 24 × 22px box at (0,0). Etched: the logo filled `#060606` (`Theme.etch`), with the same shape drawn 1px lower in ink at 10% as the lit lip (5% while the window hasn't the focus). It is the window-menu button. `corner-mark.slint` draws it through a viewbox from the logo's centre (24 / 1.75 × 22 / 1.75 units), the lip's a pixel higher; it keeps its own copy of the path (it can't import the icons, which import `Theme`, which imports it), and `zyme_app::icons`' test checks the copy is `logo.svg`'s. Until [352] it was an older, rounder approximation of the logo's rings.
- **[leaning]** **Body:** ground `#1A1A1A` with a 1px inset dark edge. Panes divide with 1px rules `#0A0A0A`. The work area (the canvas well) is `#111111`.
- **[leaning]** **Channel** (section headers, hints, fields, the status channel): fill `#131313`, 3px corner radius, a 1px inset shadow on the top edge (black at 80%). **Section header:** 14px tall, 8px side padding, text 9px/12px caps +0.08em in ink, left-aligned, as wide as its text.
- **[leaning]** **Status rail:** 18px, in the frame below the body, in place of the frame's 3px there. One channel 12px tall, running from the body's left edge to 7px before the resize grip. State text on the left and a place or save word on the right, both 9px/12px caps in muted. While the pointer is on something with a hint, the hint takes the state text's place in ink ([488]): ink marks what is live, muted what is at rest. A 5px dot leads the state text only where the window has a document: filled ink means unsaved changes, a hollow 1px muted ring means saved, and no dot otherwise.
- **[leaning]** **Resize grip:** three 1.8px muted dots in a corner triangle, 8px, at the rail's right end. Nothing on the left.

### 3.2 Controls

All have a 3px corner radius.

- **[leaning]** **Button:** a raised key, gradient `#3A3A39` to `#2A2A29`, a 1px lit top edge (ink at 20%), a 1px outline `#0A0A0A`, text in ink, 10px caps +0.1em, padding 3px 10px.
- **[leaning]** **Primary button** (at most one per window): solid ink `#E9E9E3` with dark text `#131313`.
- **[leaning]** **Tool key:** 24 × 22px. At rest a sunken channel (`#131313`) with the icon in ink at 70%. Active is solid ink with the icon in `#1A1A1A`.
- **[leaning]** **Segmented choice:** a channel holding the options. The chosen one is a raised key (`#4A4A49` to `#2A2A29`) with ink text; the others are muted.
- **[leaning]** **Selection** (rows, layers, list items): a 1px ink outline with a 3px corner, never a fill.
- **[leaning]** **Slider:** a 4px square track (channel colour, inset top shadow) and a 3 × 10px ink knob. Tracks stay square.
- **[leaning]** **Field:** a channel, 22px tall, with a muted placeholder.

### 3.3 Colour and type

- **[leaning]** Ink `#E9E9E3`, muted `#8F8F8A`, ground `#1A1A1A`, work area `#111111`, channel `#131313`, key `#4A4A49` to `#2A2A29`, outline `#0A0A0A`. No accent colour.
- **[leaning]** These hex values are the look under the default Grey theme. The rule of `core/app-feel.md` §2 stands: colours derive from `Theme`'s roots (`crates/zyme-app/ui/theme.slint`, [218], [219]), so they are written as derived shades, not fixed greys, wherever `Theme` already derives.
- **[leaning]** **The shade rule** ([335], [336]): every Tight bevel grey is the ground with an Oklch lightness offset, keeping the ground's hue and chroma, so a ground with a hue gives shades of that hue. From Grey's `#1a1a1a`: `metal-top` +0.099 (`#323232`), `metal-middle` +0.043, `metal-bottom` +0.030; `key-high` +0.191 (`#4a4a4a`), `key-top` +0.131 (`#3a3a3a`), `key-bottom` +0.067 (`#2a2a2a`); `channel` −0.031 (`#131313`), `well` −0.040 (`#111111`, the work area `CanvasView` paints), `outline` −0.073 (`#0a0a0a`), `etch` −0.096 (`#060606`). The spec's whites and blacks at an alpha are ink and the darkest shade: `lit` is ink at 20%, `inset` (a channel's top shadow, the spec's black at 80%) is `etch` at 80%. `Theme.corner` is the 3px corner. The spec's faint warm tint (`#3A3A39`) is Grey's lack of chroma; the derived greys are neutral.
- **[leaning]** JetBrains Mono for titles, headers, menus and values; Inter for names and prose, as today.

### 3.4 Icons (Plain, both looks)

- **[decided]** **One icon set, Plain, drawn in both looks** (the author's ruling of 4 December 2026, which replaces [354]'s "icons belong to this look"). Under Original the same icons show where the glyphs were: the taskbar's cells, the start menu's rows and Z's and Promise's tool tiles. → `decisions-log.md`, 4 December 2026.
- **[decided]** **The set is the Paper page "Icons — Plain (locked)"**: 21 apps (Lite, the Upscaler and the installer have icons for the first time) and the 9 canvas tools. Each is the plain object for what the app does (Z layers, Files a folder, Brushes a flat brush, Matte scissors, Impress a four-point sparkle). It replaces the Pebble set ([338]), which took the logo's contour too literally to tell apart. The logo stays only on the start key and the corner mark.
- **[decided]** Drawing: a 24-unit viewBox drawn inside 2–22, a 2-unit stroke with round caps and joins, corners of 1–2, one ink (`currentColor`), with fills only where a solid part says something (Deck's pip, Shotgun's centre, Smieer's blob, Dust's grains, the mask Brush's half). No cut-outs.
- **[leaning]** Sizes in use: 16px in tool keys (Tight bevel), 20px in the taskbar, the start menu and Original's tool tiles. Dust (seven grains) and Gwarp (one bend each way) are drawn for 16px.
- **[open]** At 20px a 2-unit stroke is 1.67px, so straight edges are soft. Keep it so, or draw a pixel-snapped 20px master.
- **[leaning]** **How they are embedded and coloured** ([338]): the SVGs are committed in `crates/zyme-app/ui/icons/apps/` and `icons/tools/` as `<path>` elements only (a circle or a rounded rect written as a path), their ink `currentColor`. `build/gen-icons` writes `crates/zyme-app/ui/icons.slint` from them: each icon is its SVG's own paths as Slint `Path` elements, in order, each filled or stroked in `ink` (or in `ground`, for an SVG with `class="ground"` cut-outs, which the Plain set doesn't use). `ZIcon { name, ink, ground }` draws one, square at its width (20px unless set). A stroked `Path` is made a stroke larger than the icon, since Slint fits the viewbox inside the stroke. `zyme_app::icons` holds the names on the Rust side (`APPS`, `TOOLS` with their keys, `is_app`); its test checks that every SVG is listed, has its layers in `icons.slint` and is drawn with its own paths, and `build/gen-icons --check` says if `icons.slint` is stale.
- **[leaning]** **Where they show:** an app names its icon in its `.desktop` file (`X-Zyme-Icon=z`, beside `X-Zyme-Glyph`); the shell draws it where `zyme_app::icons` knows the name, and the glyph otherwise (`core/shell.md` §2), in either look. Z's and Promise's tool bars draw `@zyme/controls.slint`'s `ZToolKey`, which finds a tool's icon by its key (`ZIcons.tool`: V move, B blur, D Dust, E erase, S Smieer, G Gwarp, Q select, U shape, P the mask brush; the files keep the identifiers `noise`, `smudge`, `warp`, `brush`) and shows the key letter for a tool with none. Under Tight bevel the icon is ink at 70% over the channel at rest (100% under the pointer) and in the ground's colour on solid ink while active; under Original it is ink over the tool's name.
- **[leaning]** Apps with no icon (Print, Debian's apps) keep their two-letter glyph in both looks. The installer's is an arrow into a drive (`installer`, 4 December 2026).
- **[decided]** **The desktop's icons are the Plain set's, in both looks** (the author's ruling of 4 December 2026): a folder, the Trash, and the Trash full with its lid tipped, flat ink at 48px (`ui/icons/desktop/`, drawn through `ZDesktopIcon`'s mask). **The Files launcher is the plain folder**, no glyph and no mark: Files' own icon is a folder, and its name, its place first on the desktop and its menu (Open, no Move to Trash) set it apart. Original's hairline folder with `Fi` in it and Pebble's folder with Files' mark cut in are gone.
- **[leaning]** **The logo** ([352]): `ui/icons/logo.svg`, a third group beside `apps/` and `tools/`, generated into `icons.slint` as the icon named `logo` (after the tools), so `ZIcon { name: "logo" }` draws it in any ink. It is not an app's icon (`zyme_app::icons::is_app` says no). The shell's start key draws it at 22px; the corner mark draws the same path. The desktop's wallpaper logo is still its pre-scaled PNGs (`core/shell.md`).

### 3.5 The shell

The "04 Shell" board ([352], approved by the author on 20 November 2026). Every measure is `Metrics`' in `crates/zyme-shell/ui/theme.slint`, and every shade `Theme`'s, so one switch of look can move them all ([354]).

- **[leaning]** **Top bar, 28px:** the frame's metal gradient (`metal-top` → `metal-middle` → `metal-bottom`), a 1px lit top edge, a 1px dark edge and a 1px outline along its foot; 6px in at each side.
  - **Workspaces:** one channel at the left, 2px padding, five cells 22 × 16px, 2px apart, a 2px corner, their numbers in 10px mono. The current one is solid ink, its number in the channel's colour and bold; one holding windows is a raised key with an ink number; an empty one has no key and its number muted at 40%. Hover rings a cell in the 1px line (ink 22%).
  - **Right:** one 16px channel, 8px in: the battery (muted; the alarm hue at 10% and below; the charging arrow), a 1 × 8px divider (ink 22%), the clock in ink; 10px mono caps, +0.08em.
- **[leaning]** **Taskbar, 40px:** the same metal, a 1px outline along its top and the lit edge under it; 5px in at each side, 6px between the start key, the rule and the cells.
  - **Start key:** a 44 × 30px raised key, the logo at 22px in ink (brighter key under the pointer); while the menu is open, solid ink with the logo in the ground's colour.
  - **Rule:** 1 × 22px dark (`outline`) with a 1px lit edge on its right.
  - **Cells:** 38 × 30px, 3px apart, the icon at 20px. A pin with no window is the bare icon at 60% (hover: the 1px line, and the icon in ink). Running: a raised key (`key-top` → `key-bottom`, `#3A3A39` → `#2A2A29` under Grey). Focused: the lit key (`key-high` → `key-bottom`, `#4A4A49` → `#2A2A29`) ringed in ink. The underline marks are gone: the key carries the state. An app with no icon keeps its glyph in the same states. The icon's cut-outs take the key's middle shade (or the metal's, bare). Crowded, the cells shrink to 28px and then scroll between two 20 × 30px raised-key arrows.
- **[leaning]** **Start menu, 380px:** a window's frame (3px of metal all round, the 3px corner, the outline, a drop shadow as the menus') with no bar and no status rail, 4px above the taskbar and 4px from the screen's left edge (and 4px short of the top bar, when it's as tall as the room). The body is the ground, its edge inset 1px.
  - **Search:** a 24px channel in 8px padding (6px below it), the `›` prompt in muted mono, the placeholder "Type to find an app" in muted at 40%.
  - **Apps:** the shared section header (14px), 8px from the left.
  - **Rows:** 26px, 2px apart, 8px in from the body and 8px padding inside, a 3px corner; a 24px icon slot (the icon at 20px, ink at 70% unless hovered or picked), 10px, the name in Inter 12px ink. Hover is the wash (ink 8%). The pick is the 1px ink outline, never a fill, with an ENTER raised key (mono 9px caps) at the right.
  - **Scroll bar:** a 4px square channel track at the right, in the rows' padding; a 4px muted thumb, ink while dragged.
  - **Foot** (the session only): a 1px dark rule above, 8px padding, a POWER section header at the left and the keys at the right: Sleep, Restart and Power off as 22px raised keys (`ZButton`'s 10px mono caps, +0.1em), 6px apart. They follow the last app in the keyboard's order (Down from the last app goes into the foot, Up back out), so Restart and Power off are its last two stops, picked with the same ink outline as a row.
- **[leaning]** **The bars' transparency** ([243], [304]) applies to the metal: the gradient drawn at the bars' opacity, over the frosted strip when there is one. Channels, keys, edges, rules and text stay solid.

## 4. Open questions

- **[open]** Which look goes with which mode, and whether two looks out of the box is the right number: [325] (#566) is still a rumination.
- **[decided]** `core/title-bar.md` describes both looks' bars, and each counts in every window's minimum size ([299]).

## 5. Ideas

None yet.

## 6. Research

- The Paper file "ZymeOS Desktop Design", page "Theme — Tight bevel (locked)": the spec board, all 17 app icons, one window at 3x, the corner mark and the icon SVGs.

## 7. MVP

[335]–[353] built this spec; [354] made it one of two looks.

- **The switch** ([354]). *Why this shape:* the look is a property of the `Theme` global (`Theme.look`, of the enum `ThemeLook`, `original` or `tight-bevel`, and `Theme.bevel`; not `Look`, which Look and Viz name already), and every measure and shade the two looks disagree on is taken from it inside `zyme-app` (`Theme.corner`, `Theme.edge`, the sheets' shadow, `TitleBar.height` and `button`, the canvas well) or the shell's `Metrics`, so apps keep using `AppWindow` and the shared controls and name no look. Where a component's structure differs (the frame, the tool key's tile, a slider's track, the shell's bars and start menu), that one component branches on `Theme.bevel` inside, Original's side being exactly what it drew before. An app crate branches only where it fills the status rail (Z's and Brushes' status line comes back under Original; Files' bottom bar says what's selected again) or picks its tool column's width (Z, Promise).
  - *How a window gets it:* Slint gives each window its own copy of a global, which only the app's own generated code can name, so `zyme-app` can't set it directly. `AppWindow` has a second hidden touch area (`look`, after the title bar's `state`), `zyme_app::look::show` sets it, and `AppWindow` hands it on to its `Theme` (a `changed` handler, run at once). `zyme_app::theme::follow`, which every app already calls, reads `theme.look` and follows it on the theme's own 500 ms tick, so open windows change at once and no app has a line for it. The shell sets its own `Theme.look` from its settings follower, and resizes its panels' layer surfaces when the bars' heights change.
  - *What waits for a reopen:* whether a window is frameless and draws its own bar is fixed as it opens (`core/title-bar.md`); Settings says so in one line under the choice. A window already drawing its own bar switches between Original's bar and the Tight bevel frame live.
  - *Proved:* offscreen renders (Qt offscreen) of Z (and its keys sheet), Files, Settings (its first page and Background & Themes), Terminal, Brushes, Promise, Hello and the shell (start menu closed, open, its foot, a crowded taskbar), each app without and with its own title bar, with the look unset on this branch and from `master`: pixel-identical, but for Settings ▸ Background & Themes, where the APPEARANCE row is new and moves the page under it 76px down. Each app's ignored `the_window_rendered_in_each_look` test (`zyme_app::testing::render_each_look`, `ZYME_LOOK_SHOT`) and the shell's `the_shell_rendered` make them. `assert_fits_at_minimum` checks every window in both looks.

- **The frame and the bar** ([335]): `AppWindow`, `core/title-bar.md`.
- **The shared controls** ([336]), in `crates/zyme-app/ui/controls.slint`, so every app has them with no change of its own:
  - `ZButton` is a raised key, 22px tall inside the 30px it takes (so no row changes size), its text in 10px mono caps. `active` (the current choice) is the brighter key ringed in ink; the new `primary` is solid ink with dark text, used by the sheets' leading action (Save, Feather, Make or Resize).
  - `ZField` is a 22px channel in the same 30px, ringed in ink while the caret is in it.
  - `ZSlider`'s and `ZJogStrip`'s tracks are 4px square channels; the slider's knob is 3 × 10px ink, the stretch from its `origin` faintly inked. The jog strip keeps its ticks and has no knob, as [236] has it.
  - Menus, submenus, the flyout, the sheets, the Brushes, Brush settings and Shapes menus and the colour picker have the 3px corner, the `outline` edge and a drop shadow. Their rules are `outline`, and their headings are `ZSectionHeader`s.
  - Highlight and selection in menu rows, flyout lines, the menu bar's titles, brush tips and shape tiles are a 1px ink outline with the 3px corner, never a fill. Under the pointer the outline is a hairline.
  - `ZCombineButton` is a 24 × 22 tool key. The size sheet's anchor cells are channels, and the anchor is solid ink.
  - New shared controls, for apps to adopt: `ZChannel` (a sunken channel that holds anything, for an app's own hint strip or status channel), `ZSectionHeader` (the 14px header) and `ZSegmented` (a channel of options, the chosen one a raised key).
- **The status rail** ([337]), in `AppWindow` (`StatusRail` in `crates/zyme-app/ui/theme.slint`), so every app has it with no change of its own. Drawn whenever the Slint bar is: kept while maximised (the channel then starts at the window's edge), dropped in full screen. Its 18px count in the window's minimum as the bar's 22px do (`assert_fits_at_minimum`). An app fills it through four properties of `AppWindow`:
  - `rail-state` (string): the left text, what's in hand or what the last thing done said;
  - `rail-place` (string): the right text, where it is, or the save word; it elides at half the channel so the state keeps room;
  - `rail-save` (`SaveState`, exported beside `AppWindow`: `none`, `unsaved`, `saved`): the dot before the state, none, filled ink or a hollow muted ring;
  - `rail-hint` (string, [488]): the hint for what the pointer is on. While it isn't empty the left text shows it in place of `rail-state`, in ink rather than muted, upper-cased and elided as the state is; the dot and the right text stay, and a long hint never pushes the save word or the grip. So the left text is the hint for what the pointer is on, otherwise what the last thing done said, otherwise what's in hand. *The author's ruling of 4 December 2026: the rail is where usage hints belong.*

  The rail upper-cases both texts, so an app passes its words as written. An app that sets nothing shows an empty channel and the grip. The grip is three 1.8px muted dots in an 8px corner triangle, its foot on the channel's, a frame's width from the window's right edge; the grip is a picture; resizing is the invisible margins' job (`zyme_app::title_bar`), and at this corner an 18 × 18px square from the window's outer corner ([350], `core/title-bar.md`), so a press on the dots, beside them or on the frame there resizes. Filled so far:
  - **Z and Promise's hints:** `rail-hint` is bound to their `hover-name`, the string their floating label beside the pointer shows, so every control that sets a hover name (the tool keys, the options bar's controls, Save, Z's layer rows) shows it in the rail too, with no per-control work. The floating label stays in both looks: Original has no rail, so it's the only hint there; removing it under Tight bevel is the author's call for a later issue. Apps that set no hover name keep their rails as they are.
  - **Z:** the tool, the canvas's size, the zoom and the layer count (`MOVE · 1600 × 2000 · 23% · 1 LAYER`), or what the last thing done said in their place until the next press or tool; UNSAVED or SAVED on the right with the dot; a piece never saved and unchanged has neither. Its 24px status line under the panels is gone.
  - **Files:** the active pane's count, selection and the space free on its disk (`1 OF 14 ITEMS SELECTED · 9.9 KB · 419 GB FREE`, free space from `df -Pk` as Hello reads it, read again with the folder), or a note in their place; the folder on the right (`~/PICTURES`, TRASH, or the tag). The bottom bar keeps failures (alarm hue), the questions, the pickers' buttons and the SIZE slider.
  - **Brushes:** the brush's name (UNTITLED before it has one), its step count and its size, or what the last thing done said; UNSAVED or SAVED with the dot, unsaved while the recipe differs from the one last opened, saved or started, while the name differs from the one saved, or once its bundle was deleted while open; a new untouched brush has neither. Its status and size row under the mask is gone.
- **The icons** ([338]; the Plain set since 4 December 2026), as §3.4 has them: the 30 icon SVGs and 3 desktop SVGs in `crates/zyme-app/ui/icons/` and the logo's (`ui/icons.slint` is generated from them and `icons.rs`' lists by `build/gen-icons`; `--check` says if it is stale), `ZIcon` in `@zyme/icons.slint`, `ZToolKey` in `@zyme/controls.slint`.
  - **The shell:** the 20 apps' icons at 20px in the start menu and the taskbar, in both looks (the installer's too), and the desktop's Plain folder, Trash and launcher in both looks; Print and Debian apps keep their glyph.
  - **Z and Promise:** under Tight bevel the tool column is 40px of 24 × 22 tool keys, 3px apart, icons only, as the reference window has it; a tool's name and key are in its hover tip and the keys sheet. The column no longer sets either window's minimum height. Under Original each tile is the icon at 20px over the tool's name.
  - Seen in offscreen renders (Qt offscreen): the shell's bars and start menu, and Z's window, in each look. None of it in a booted session.
- **The shell** ([352]), as §3.5 has them: `crates/zyme-shell/ui/bar.slint`, `taskbar.slint`, `start-menu.slint` and `bar-ground.slint`, from `@zyme/controls.slint`'s `ZChannel`, `ZSectionHeader`, `ZButton` and `ZKey` (the raised key, exported for it, with a `radius` for the workspace cells' 2px). Seen in offscreen renders (Qt offscreen, `ui_tests::the_shell_rendered`): the top bar, the taskbar's states, the start menu with a picked row and its foot, and the corner mark on an app window. Not yet seen in a booted session.
- **Still to come:** the apps' own one-off widgets.

## 8. Connects to

`core/title-bar.md` (the bar this one reshapes), `core/app-feel.md` §2 (colours derive from `Theme`), `crates/zyme-app/ui/theme.slint`, `decisions-log.md`.
