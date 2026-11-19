---
type: core
status: building
priority: unranked
platforms: linux, mac, windows
connects: [design-system, shell, settings, app-feel]
updated: 2026-11-19
---

# Title bar

## 1. Purpose

The bar along the top of a Zyme app's window: its title and the minimise, maximise and close buttons. By default Wayfire draws it on every window (`core/distro.md`, "Title bars"), restyled as far as Wayfire 0.9's stock plugin lets it be. Behind a switch, Zyme's own apps draw it themselves, in Slint, as ordinary UI ([317], #557, from [315], #555): themed live with the rest of the app, in the desktop language Wayfire's plugin can't take (ink, mono, uppercase, flat glyphs), and the same on macOS and Windows. It ships off, to be tried on a booted ISO before it becomes the default.

## 2. Decided

- **The bar is `zyme-app`'s, in `AppWindow`** (`crates/zyme-app/ui/theme.slint`: `TitleBarRow`, `TitleButton`, the `TitleBar` sizes), so every app on `AppWindow` has it with no code of its own. *One place for its look, and an app can't drift from it.*
- **Behind one switch, off by default:** Settings ▸ Background & Themes ▸ TRANSPARENCY ▸ **OWN TITLE BARS**, beside the blur switches, kept as `settings.json`'s `"title_bars": {"apps_draw": true}` (`zyme_settings::title_bars`, mirrored by `zyme_app::title_bar`). Off is exactly the old behaviour: no frameless window, nothing drawn, the app filling the window as before.
- **Read as a window opens:** `zyme_app::theme::follow`, which every app already calls for its window before it shows, turns the bar on (`title_bar::fit`). A window keeps the bar it opened with; the switch says so under it. *Wayfire's config follows at once, an open window doesn't: switched off, an open window that drew its own may get Wayfire's as well until it's reopened.*
- **Wayfire's bar off for Zyme's apps:** on, the session's generated `wayfire.ini` sets `[decoration] ignore_views = app_id contains "zyme-" & !(app_id is "zyme-gallery" | app_id is "zyme-orb")` (the base says `none`). *An app's id is its package name (`zyme_app::init`). Gallery and Orb are winit and wgpu, not `AppWindow`, so they keep Wayfire's bar, as a Debian app and Calamares do. The terminal kept it too while it was foot under Zyme's id; since [316] it is an `AppWindow` app (`apps/terminal.md`) and draws its own.* `[workarounds] force_preferred_decoration_mode` stays `true`: every window is still told "server", Wayfire just draws nothing on these. The matcher's `&`, `|` and `!` are wf-utils' (`and_condition_t`, `or_condition_t`, `not_condition_t`, read from trixie's `libwf-utils.so.0.4.0`).
- **What it looks like** (Wayfire's bar's content, only who draws it changes): one row 20px tall, what Wayfire's took above an app (a 4px border over a 16px title), so an app sits where it sat; the title in ink, JetBrains Mono at `text-xs`, uppercase and tracked like a label, eliding; then minimise, maximise (restore while maximised) and close in Wayfire's `button_order`, each a 28 × 20 area with a flat 10px ink glyph (a line, a square, two squares, a cross), washed under the pointer, never red, green or yellow. The focused window's bar is its own ground (nothing painted), so it runs into the app; another window's is washed (`Theme.wash`), its title muted. A 1px border (`Theme.line`) round the window, over the app's outermost pixel so the app keeps its coordinates across. The menu bar stays on its own row below, the app's.
- **What it does:** a drag on the bar moves the window (Slint's `WindowMoveArea`, which on the Qt backend calls `QWindow::startSystemMove`); a double-click maximises and restores; the buttons set the window's `minimized` and `maximized` and call its `close()`, which runs the app's `close-requested` as Wayfire's close did (Z's sheet for unsaved work). Minimise sets `minimized` afresh each time: Wayland never says a window came back, so Slint may still think it's minimised.
- **Resizing from an invisible 4px margin inside every edge,** each corner an L reaching 12px along both edges, with the matching cursors; off while maximised or full screen, with the border. Slint's Qt backend has no resize call, so `zyme_app::title_bar` adds a few lines of C++ (the `cpp` crate Slint's own Qt backend uses, behind the `qt` feature and `cfg(zyme_qt)`): an event filter on the application sees a left press, or a pen's, inside the margin of a frameless top-level window that isn't maximised and calls `QWindow::startSystemResize(edges)` on it. *The window is the one the press came to, found through Qt, not through Slint's private types.* Which edges a point is on is Rust (`title_bar::edges`, tested); the cursors are Slint's touch areas. On winit, the fallback where Qt can't start, Slint resizes a frameless window itself (`resize-border-width`).
- **The bar counts in the window's minimum** ([299]): the app's own elements sit in a layout under the bar, so its 20px add to the minimum the layouts give. `zyme_app::testing::assert_fits_at_minimum` checks every window both ways, bar off and on, so every app's minimum test covers it.
- **The portability rule holds:** everything goes through Slint and Qt, never Wayland (`CONTEXT.md` §4.5).

## 3. Leaning

- **[leaning]** Becoming the default once it's been used on a booted ISO and the checks in §7 are seen.
- **[leaning]** How `zyme-app` reaches Slint's state stays as it is until Slint gives a public way: the switch and the focus go through a hidden `TouchArea` that is `AppWindow`'s first (`pressed` is whether the bar is on, `has-hover` whether the window has the focus, bound to Slint's own record), set through `i-slint-core`, pinned to the Slint release. *An app's window type is generated for it, so `zyme-app` can't name the app's properties, only Slint's items; and a property nothing in the markup sets is folded into a constant Rust then can't change, which a touch area's output properties never are.*

## 4. Open questions

- **[open]** Does dragging a window to the top edge still maximise when the move is started by the client (`startSystemMove`), as it does from Wayfire's own bar (`core/distro.md`, "Windows float, and snap to halves")? Not seen in a booted session.
- **[open]** Does a pen on the Slint bar move the window (#550, [313])? Qt turns an unaccepted pen press into a mouse press, which `WindowMoveArea` takes; the resize filter takes a pen's press itself. Not seen in a booted session; the result goes on #550.
- **[open]** Is the client's minimum respected while resizing from the Slint margin (#539, [311])? The resize is the compositor's, as from Wayfire's border, and Qt passes the window's minimum to it. Not seen in a booted session.
- **[open]** An app's own top-level element sized to `parent` (an overlay: `width: parent.width; height: parent.height`) is sized to the whole window, because Slint resolves `parent` where it's written, not where `@children` puts it: with the bar on it is centred on the app's room and the bar's height taller, so its top and bottom 10px fall outside that room. Menus, sheets and flyouts place themselves from their own position and land right; something anchored to an overlay's bottom edge would sit 10px low. Whether any app has such a thing, and whether `@zyme`'s overlays should size themselves instead, is to be seen with the switch on.

## 5. Ideas

- [idea] The window's icon or the app's glyph before the title.
- [idea] The menu bar on the title bar's row, macOS-style, to give the app 20px back.

## 6. Research

- Slint 1.18.1: `WindowMoveArea` (`i-slint-core` `items/input_items.rs`; Qt: `qt_window.rs` `start_window_move`, `QWindow::startSystemMove`); `Window`'s `no-frame`, `minimized`, `maximized`, `close()`, `resize-border-width` (winit only) (`i-slint-compiler` `builtin_elements.rs`). The Qt backend has no resize call.
- Wayfire 0.9.0 (trixie): `decoration.xml`'s `ignore_views` (default `none`); the view matcher's grammar in wf-utils.
- Qt 6: `QWindow::startSystemMove`, `QWindow::startSystemResize(Qt::Edges)` (since 5.15).
- Superseded: [314] (#554), a decoration plugin of our own (`zyme-decor`), closed.

## 7. MVP

What [317] built is the MVP. Checked headless (`cargo test`): the switch's area, Wayfire's line on and off, the bar's 20px in every app's minimum both ways, the app's elements under the bar, the focus followed, the margins' edges. Seen once outside the VM: Files opened on a Hyprland host (not Wayfire) with the switch on drew the bar (FILES in mono capitals, the three flat glyphs, restore showing since Hyprland had tiled it); nothing was moved or resized there. **Owed, not seen in a booted session** (`zvm`, with the switch on): Files, Settings and Z show the Slint bar and no Wayfire bar, and are moved, resized from every edge and corner, minimised, maximised (by the button and by a double-click) and closed (Z asking first with unsaved work); the terminal ([316]) has the Slint bar like the others; a stray (Gallery) still has Wayfire's bar; with the switch off nothing differs; and the three questions in §4.

## 8. Connects to

`core/distro.md` (the session, Wayfire's bar), `core/app-feel.md` (§3.15, the minimum size), `apps/settings.md` (the switch), `crates/zyme-app/` (`AppWindow`, `title_bar`), `crates/zyme-settings/` (`title_bars`, `wayfire`), `crates/zyme-session/wayfire.ini`.
