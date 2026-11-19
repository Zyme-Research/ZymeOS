---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [files, app-template, thumbnails, file-format, session]
updated: 2026-11-03
---

# Look

*Asked for by the author 3 November 2026 (issue [111], #172): an image preview application, so a picture can be clicked, opened and viewed fullscreen.*

## 1. Purpose

**One picture, and the rest of its folder a key away.** Files shows pictures as a grid and has a quick look over its pane (Space); Look is where a picture opens to be looked at properly: in a window or, on F, the whole screen, zoomed and panned, stepped through in the order Files showed it.

## 2. Decided

*3 November 2026 (#172).*

- **A new app, `zyme-look`**, made with `zbuild new look`, on `zyme-app`.
- **Files opens a picture in it on a double-click or Enter;** Space keeps Files' own large view (the quick look, [42]). It's also the session's default app for pictures.
- **It opens in a window; F toggles fullscreen both ways** ([126], 4 November 2026). **Esc closes the window; in fullscreen it leaves fullscreen first.** *Until [126] it started fullscreen when opened from Files, so a glance took two Esc to close; now only someone who chose fullscreen pays the second.*
- **Left/Right step through the folder's pictures in Files' order;** the wheel zooms to the cursor, + and − zoom, 0 fits, 1 is 100%, a drag pans.
- **It reads what Files' large view reads:** PNG, JPEG, WebP, and a `.zyme` flattened (`zyme_thumbs::picture`), **cropped to its canvas**: the frame, nothing that hangs outside it, as a PNG of the piece would show. Files' thumbnails read it through the same call (checked in [228], with tests in `zyme-thumbs` and Look).

## 3. Leaning

*The executor's choices for #172, consistent with the codebase; open to change.*

- **The order travels over standard input.** Files starts `zyme-look --order PICTURE` and writes the pictures its listing shows (sort, filter, a tag view's pictures from every folder), in order, each path ended by a NUL (`zyme_filing::look`). *Not arguments: a folder of thousands would pass Windows' 32K command line. Not a sort key: Files' order also depends on its filter, hidden files and tag views, which Look would have to re-implement.* Opened on its own (`zyme-look PICTURE`), Look lists the picture's folder as Files does by default: by name, the way people count, dot files left out.
- **The ground, as Files' large view:** `Theme.ground`, the work carrying the colour.
- **Captions outside the art** (`core/app-feel.md` §3.6): a solid strip under the picture with its name, its place in the order (`3 / 41`), the zoom and the keys. Always shown, fullscreen too; no key toggles it, since none was asked for.
- **The canvas's camera feel, a viewer's fit:** the wheel rate, step cap, zoom toward the cursor's screen point and the 96px soft clamp are `zyme-canvas`'s; the fit fills the whole window rather than 0.9 of it and stops at 100%, so a small picture shows at its own size. 100% is one picture pixel to one device pixel. Range 0.1× (lower when that's the fit) to 8×; + and − step by 1.25 about the middle. A resize refits a fitted picture and keeps a zoomed one's zoom, its middle staying the window's middle. *Its own small camera, not `zyme_canvas::Camera`: the fit and the 100% differ, and the canvas camera refits at 0.9 on every resize.*
- **Pixels show as squares past 100%,** smooth at or below it: for looking at a picture's pixels.
- **Neighbours are read ahead:** the picture showing, then the next, then the one before, each on a thread of its own (`zyme_thumbs::picture`, the decoder Files' grid uses); only those three are kept, so a long folder costs three pictures of memory.
- **The plain wheel zooms** (no Ctrl/Cmd, as the canvas wants): there's nothing else in the window to scroll.
- **The opening window is 1200×800** (logical px; the window's preferred size, which the compositor may adjust), the picture fitted inside, whoever opens it ([126]). *Not fitted to the picture: Look steps through pictures of every shape, and a window that changed size on each step would jump around.* `--fullscreen` still starts it fullscreen from a command line; nothing in Zyme passes it.
- **With no picture** (the start menu), it asks for one in Files' picker; cancelling closes it.
- **The session's default** is a freedesktop `zyme-mimeapps.list` in `/etc/xdg`, shipped by `zyme-session` and read by xdg-open and GLib only where `XDG_CURRENT_DESKTOP` is Zyme; a person's own `~/.config/mimeapps.list` still wins. Look's `.desktop` names PNG, JPEG and WebP. A `.zyme` opens in Z (a board in Viz, #320); Look shows one flattened when stepping through a folder, or when Files can't start Z.

## 4. Open questions

- Very large pictures: the whole picture becomes one texture, as in Files' large view; past the GPU's texture limit (8192 or 16384 px a side) it may not draw. Decode a capped size and tile at 100%?
- Should it follow the folder while open (a picture added or deleted, as Files does on its one-second tick)?
- Delete, rename, tag or "show in Files" from Look?
- Should the caption strip hide in fullscreen until the pointer moves?

## 5. Ideas

- A slideshow.
- Lineage and metadata from Files' inspector, on a key.
- Compare two pictures side by side.

## 6. Research

- Files' large view ([42]; `crates/zyme-files/src/main.rs`), which Look grew from.
- `zyme-canvas`'s camera ([55]; `crates/zyme-canvas/src/camera.rs`) and `core/app-feel.md` §3.1.

## 7. MVP

**Built 3 November 2026** (`crates/zyme-look/` 0.1.0, Files 0.18.0, `zyme-session` 0.1.11, in `zyme-desktop` 0.3.4; #172):

- **Files:** a double-click or Enter on a picture starts Look (in a window since [126]) with the listing's pictures in order, the picture selected in Files; where Look can't be started, the large view shows it. Space is still the large view.
- **The window:** the picture on the ground, then a hairline and the caption strip. Read on a thread of its own; `…` until it arrives, `can't show <name>` if it can't be read. **At its minimum** (`core/app-feel.md` §3.15, [303]): the window can't be made smaller than 495 × 160, the width the caption strip needs with its position, zoom and key hints whole; the name elides and the picture area takes what is left. Look's test asks `zyme_app::testing::assert_fits_at_minimum` before the picture arrives, with it showing and when it can't be read. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **Keys:** Left/Right step (at either end it stays), F toggles fullscreen, Esc leaves fullscreen or else closes, + / = and − zoom about the middle, 0 fits, 1 is 100%. The wheel zooms toward the cursor; a drag pans.
- **Tested** (`src/tests.rs`, `src/camera.rs`, `zyme_filing::look`): the folder's order when opened alone; the command line; stepping through a handed order with a picture that can't be read and neighbours read ahead and let go; fit, wheel to the cursor, 1, +, −, 0, a drag and a resize; F and Esc. In Files, a double-click and Enter hand Look the listing's order, sorted both ways.
- **Gaps:** on Slint's Qt backend since #176, but nothing takes drops or starts drags yet; not driven by hand yet; very large pictures (§4).

## 8. Connects to

- **files:** opens pictures in Look and hands it the order; Look reads folders through `zyme_filing::listing`.
- **thumbnails:** `zyme_thumbs::picture` decodes every picture, the one decoder stack.
- **file-format:** `.zyme` pieces are flattened (through `zyme-thumbs`).
- **session:** `zyme-session` makes it the default for pictures.
- **app-template:** made with `zbuild new look`, on `zyme-app`.
