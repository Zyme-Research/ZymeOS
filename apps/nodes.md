---
type: app
status: building
priority: P3
constraint: other
platforms: linux, mac, windows
connects: [io-config, file-browser, promise, app-template]
updated: 2026-11-17
---

# Nodes

## 1. Purpose

A picture of how the apps feed each other. Every app's input and output folders are set in one file, `<config>/zyme/io.json` (`zyme_io::config`, #53); Nodes draws that file as a node graph: one node per app, one per folder, a wire for each input and output. Every installed app with folders is on it from the start, as what it would be, even before it is first opened. A chain such as `~/Zyme` → Promise → `~/Promise` → another app can be seen at a glance, and rewired by hand: drag a wire, and `io.json` (and so every app) follows as it is let go. *A node view of the file system, there to encourage chaining (`decisions-log.md`, 16 November 2026).*

## 2. Decided

*22 October 2026 (`decisions-log.md`; spawned by the rumination #56, built in #66).*

- **Its own app,** `zyme-nodes`, in `zyme-desktop`, launched from the start menu like any app (its `.desktop` file, glyph `No`). Named Connections until [255] (#436), when the crate, binary, package and start-menu entry were renamed together; the `zyme-nodes` package replaces and conflicts with `zyme-connections` so apt swaps it in, and the old command isn't kept. It isn't in `io.json` itself: it has no input and no output. Drawn in Slint on its Qt backend, as every app since #176 (no GPU canvas), in the `@zyme` language. *Files already shows the config folder by folder (the library did, until it merged into Files); a graph needs a canvas of its own.*
- **Wiring by hand, written as the wire is dropped** ([257], #438; `decisions-log.md`, 16 November 2026, replacing "view-only first"). A wire is pressed out of a port and let go of; `io.json` is written there and then through `Watch::set`, with no Apply step, and every app follows as it already does. What a wire means is worked out apart from drawing (`src/wiring.rs`: a start port and the node under the pointer give one change to one app's entry, or a refusal):
  - **App → folder:** from an app's left port the folder becomes its input, from its right port its output. Let go of anywhere on the folder's box (its ports included).
  - **App → app:** an app's output dropped on another app, or an app's input dropped on another app, and the reading app's input becomes the other's current output folder. The folder node stays between them.
  - **Folder → app:** the reverse, from a folder's right port (an input) or its left (an output).
  - **App → empty space:** a new folder. A strip under the toolbar asks its name, as Files' New folder does ("NEW FOLDER for Promise's output, in Home", prefilled "New folder" and selected; create, cancel); it's made in Home, beside `~/Zyme` where the default outputs are, wired, and put where the wire was let go of. A name already there is wired to as it is. A name that can't be (empty, a slash: `zyme_filing::ops::check_name`) or a refused folder keeps the question and says why in the alarm hue.
  - **Refused, the wire snapping back:** an input wire to an app with no input; an app's output set to the folder that's its own input; folder → folder. Reading its own output is allowed (the layout breaks the cycle). Let go of over its own node, or a folder's wire over empty space, is no wire at all.
  - **One input and one output each:** a new wire is the entry's new value, so it replaces the old one.
  - **The folder wired to is made if it isn't there**, so a hand-drawn wire never draws a fresh alarm.
  - **Wiring a possible app commits it:** its entry is written at the defaults it was drawn on, then the new wire; its other default folder is made when it first runs, as today.
  - **Drawn:** a wire in flight is a hairline cubic in `Theme.ink` from the port to the pointer, over the nodes; the node under the pointer has an ink border if it would take the wire, an alarm border if it would refuse it. Ports show a crosshair. Ctrl+Z doesn't undo a rewiring: a wire is redrawn as easily, and no other view onto `io.json` (Files' "Use as…", the apps' settings) undoes either.
  - **Pointer shape:** ports report the pointer's offset on the screen from where they were pressed; Rust adds it to the port's place on the screen, reads that back into graph coordinates through the camera (`Camera::to_graph`) and hit-tests the nodes there (`layout::hit`, topmost first, a port's reach past the edge), so zoom and pan only change that conversion. A graph change on the tick mid-wire drops the wire.
- **One node per app**, titled with its name from the slug as in Files' menus (`brush-designer` reads Brush designer). A port on its left if it takes an input, on its right for its output.
- **Every installed app with folders, from the start** ([256], #437). Each app declares its folders in its `.desktop` file, beside `X-Zyme-Glyph`: `X-Zyme-Input=true` if it draws from an input, `X-Zyme-Output=true` if it saves to an output (Z, Promise, Matte and Shotgun both; Viz an output only). Nodes reads them once on opening through `zyme_io::installed`, the same walk of the XDG data directories the start menu's list comes from (debug builds read `crates/*/*.desktop` first), and the slug is the file's name without `zyme-`. *Nodes can't ask an app that has never run, and the `.desktop` file is already how the desktop learns what is installed.* An app declared but not in `io.json` is a **possible** node, wired to the defaults it would get on joining (`~/Zyme` in, `~/<App>` out; `Config::defaults`). An app in `io.json` is drawn from its entry whatever it declares, and one in `io.json` that declares nothing is still drawn. A folder only possible apps use and that isn't on disk is possible too, not missing; one a real app uses that isn't there is in the alarm hue as before; one that exists is real whoever uses it. **Showing them writes nothing:** no `io.json` entry, no folder. An app turns real as before, when it is opened and joins, and the graph follows on the next tick. Possible is a property of the model (`Node::possible`, `Wire::possible` in `src/graph.rs`), apart from drawing, so wiring by hand can commit a possible app. An app installed while Nodes is open shows the next time it is opened.
- **One node per folder, however many apps use it**, with several wires. Its name, and its path beneath in mono `text-xs` with the home folder as `~` (as Promise's settings show it). A folder some app writes to has a port on its left, one some app reads a port on its right. A folder whose path doesn't exist is drawn in the alarm hue (border, name, path and ports), checked on every tick.
- **Wires:** folder → app for an input, app → folder for an output, from the right-hand port to the left-hand one: a hairline cubic (`Path`) leaving and arriving level, in `Theme.muted`.
- **Possible is drawn fainter, in the theme's quieter tokens:** no wash behind an app, its hairline border in `Theme.line`, its name (and a folder's name and path) in `Theme.muted`, its ports ringed in `Theme.muted`, and its wires in `Theme.line` rather than `Theme.muted`. No opacity: a node's ground still hides the wires behind it.
- **Laid out automatically, then placed by hand.** The layout is layered left to right by the longest path: folders that only feed apps first, each app one column past the furthest folder feeding it, each output one past its app, so a folder that's one app's output and another's input sits between them. An app with no input goes in the apps' column. A cycle (an app reading its own output) is broken where a depth-first walk comes back on itself (walking from what nothing feeds, then from folders before apps), and the rest is laid out as usual. Within a column, nodes are ordered by the average row of what they're wired to in earlier columns (those wired to nothing earlier last; ties: apps by slug, folders by path), evenly spaced and centred on the tallest column. Nodes are 184 × 52px, columns 280px apart, rows 84px.
- **Dragging a node moves it,** at any zoom: it moves the zoom's share of the pointer's step in the graph, so it stays under the hand. Where a node is put is kept in the app's own settings, `<config>/zyme/nodes.json` (`{"apps": {slug: [x, y]}, "folders": {path: [x, y]}, "view": {"zoom": z, "pan": [x, y]}}`, places in whole pixels of the graph at 100%, so the same at any zoom), never in `io.json`, written when a node is let go (positions saved under the old name, before [255], aren't carried over: the layout places everything afresh). A node with no saved position is placed by the layout. A position whose node has gone is kept, so it comes back where it was. **Re-arrange** (the toolbar's button, View ▸ Re-arrange) forgets every position, lays everything out again and fits it.
- **Zoom and pan** ([258], #439; `src/camera.rs`). The canvases' camera on a plane with no edge, as Viz's is: its core is `zyme_canvas::camera`'s (the wheel's rate and step cap, zoom toward the cursor's screen point, a pan measured from the press). **Ctrl/Cmd + wheel** zooms toward the cursor, and a **pinch** toward its middle where Slint reports one (touchscreens; the trackpad on macOS); a **plain wheel pans** (Shift turns a mouse's wheel sideways), and so does a drag of **empty space**, the **middle button** anywhere (on a node or a port too) and anything with **Space** held, which arms on key-down, stands every node and port down until it's let go, and disarms when the window loses the keys. **0** or View ▸ Fit the graph frames every node at 0.9 of the window, centred, never past 100%; **1** or View ▸ Actual size is 100% about the window's middle. The zoom runs **20%–200%**. The view is kept in `nodes.json` when the window closes (and with any position written), and the next run opens there; the first run opens at 100% with the graph's origin at the top left, as before. The menu bar (`@zyme`'s `ZMenuBar`, F10) has the one View menu. *Plain wheel pans, unlike the canvases', where it does nothing: a graph is scrolled round, and there's no brush to keep it from.*
- **Text stays legible:** the nodes are drawn at the zoom (type, padding and ports scale; ports no smaller than 5px, and a port reaches at least 4 screen pixels past a node's edge for a wire let go of, `Camera::reach`), hairlines and wires stay a hairline. Below **70%**, where a folder's path (mono 11px) is under 8px, paths hide and names remain (`camera::PATHS_FROM`). Slint draws the graph's own coordinates through `zoom`, `pan-x` and `pan-y`, so a pan or a zoom touches no model.
- **It follows the config** through `zyme_io::Watch`, polled on a one-second tick (one `stat` when nothing changed), so a change made in Promise's settings or Files' "Use as…" menus shows within a second. Nodes that come and go keep the saved positions of the rest. Only when no app with folders is installed or in `io.json` does the window say "No apps have declared their folders yet."

## 3. Leaning

- A folder node opening in Files on double-click, and how many pictures it holds ([259]).

## 4. Open questions

- Should a wire be cut (an app's input removed) by dragging it off? Not while every app needs its entry's folders.

## 5. Ideas

- Show how many pictures sit in each folder, or which app last wrote to it.

## 6. Research

- Node editors (Blender's, TouchDesigner's, Houdini's): left-to-right flow, ports on the edges, wires as level-leaving curves.

## 7. MVP

**Built 22 October 2026** (0.1.0, #66); every installed app shown as possible since 0.4.0 ([256], #437); wiring by hand since 0.5.0 ([257], #438); zoom and pan since 0.6.0 ([258], #439). `src/graph.rs` (the model: entries plus declarations, possible apps and folders), `src/wiring.rs` (what a dropped wire means, and the refusals), `src/layout.rs` (the layering, places, wire curves and hit test), `src/camera.rs` (zoom, pan, fit, and the screen read into the graph), `src/positions.rs` (`nodes.json`), `src/main.rs` (models and pointer), `ui/app.slint`; the declarations are read by `zyme_io::installed`. Tests cover the graph from declarations alone (a fresh home), from declarations beside a partial `io.json`, a possible folder made on disk, Nodes on a fresh home writing nothing until Promise joins and turns real, each wire kind and refusal, Shotgun's input dropped on Promise (written to `io.json` and read back by Shotgun's own `AppIo`), a new folder named and wired in one gesture, a possible app committed with only the folder it's wired to made, the screen read into the graph for hit-testing boxes and ports at 25%, 50% and 200%, a node dragged and a wire dropped zoomed out, and the view fitted and kept between runs.

## 8. Connects to

- **io-config:** reads `io.json` through `zyme_io::Watch`, and the installed apps' declarations through `zyme_io::installed`; writes it through `Watch::set` (and `Config::change` to commit a possible app).
- **start menu:** the same `.desktop` files (`zyme_io::installed::desktop_files`), its list read from them.
- **file-browser:** Files, whose name prompt and name check (`zyme_filing::ops::check_name`) the new-folder strip shares; the other view onto `io.json` (badges, "Use as input/output for ▸"; the library's until #74); app names from slugs the same way.
- **promise:** the first app with both an input and an output.
- **canvas:** `zyme_canvas::camera`'s wheel-and-drag core, which Look's and Viz's cameras share too (`core/canvas.md`, `core/app-feel.md` §3.1).
- **app-template:** started with `build/zbuild new connections`, renamed to `zyme-nodes` by hand in [255].
