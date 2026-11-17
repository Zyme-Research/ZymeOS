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

A picture of how the apps feed each other. Every app's input and output folders are set in one file, `<config>/zyme/io.json` (`zyme_io::config`, #53); Nodes draws that file as a node graph: one node per app, one per folder, a wire for each input and output. Every installed app with folders is on it from the start, as what it would be, even before it is first opened. A chain such as `~/Zyme` → Promise → `~/Promise` → another app can be seen at a glance, and later rewired by hand. *A node view of the file system, there to encourage chaining (`decisions-log.md`, 16 November 2026).*

## 2. Decided

*22 October 2026 (`decisions-log.md`; spawned by the rumination #56, built in #66).*

- **Its own app,** `zyme-nodes`, in `zyme-desktop`, launched from the start menu like any app (its `.desktop` file, glyph `No`). Named Connections until [255] (#436), when the crate, binary, package and start-menu entry were renamed together; the `zyme-nodes` package replaces and conflicts with `zyme-connections` so apt swaps it in, and the old command isn't kept. It isn't in `io.json` itself: it has no input and no output. Drawn in Slint on its Qt backend, as every app since #176 (no GPU canvas), in the `@zyme` language. *Files already shows the config folder by folder (the library did, until it merged into Files); a graph needs a canvas of its own.*
- **View-only, for now.** Nothing it does writes `io.json` or makes a folder. Editing the wiring is next ([257]; `decisions-log.md`, 16 November 2026, revised this from "view-only first"), so the graph model (`src/graph.rs`: nodes, ports, wires, each wire knowing its app and `Role`) is kept apart from drawing, and ports are their own hit targets in the window (`Port`, reporting `port-pressed`), so a wire dragged from a port to a folder can be added and written through `Watch::set` without restructuring.
- **One node per app**, titled with its name from the slug as in Files' menus (`brush-designer` reads Brush designer). A port on its left if it takes an input, on its right for its output.
- **Every installed app with folders, from the start** ([256], #437). Each app declares its folders in its `.desktop` file, beside `X-Zyme-Glyph`: `X-Zyme-Input=true` if it draws from an input, `X-Zyme-Output=true` if it saves to an output (Z, Promise, Matte and Shotgun both; Viz an output only). Nodes reads them once on opening through `zyme_io::installed`, the same walk of the XDG data directories the start menu's list comes from (debug builds read `crates/*/*.desktop` first), and the slug is the file's name without `zyme-`. *Nodes can't ask an app that has never run, and the `.desktop` file is already how the desktop learns what is installed.* An app declared but not in `io.json` is a **possible** node, wired to the defaults it would get on joining (`~/Zyme` in, `~/<App>` out; `Config::defaults`). An app in `io.json` is drawn from its entry whatever it declares, and one in `io.json` that declares nothing is still drawn. A folder only possible apps use and that isn't on disk is possible too, not missing; one a real app uses that isn't there is in the alarm hue as before; one that exists is real whoever uses it. **Showing them writes nothing:** no `io.json` entry, no folder. An app turns real as before, when it is opened and joins, and the graph follows on the next tick. Possible is a property of the model (`Node::possible`, `Wire::possible` in `src/graph.rs`), apart from drawing, so wiring by hand can commit a possible app. An app installed while Nodes is open shows the next time it is opened.
- **One node per folder, however many apps use it**, with several wires. Its name, and its path beneath in mono `text-xs` with the home folder as `~` (as Promise's settings show it). A folder some app writes to has a port on its left, one some app reads a port on its right. A folder whose path doesn't exist is drawn in the alarm hue (border, name, path and ports), checked on every tick.
- **Wires:** folder → app for an input, app → folder for an output, from the right-hand port to the left-hand one: a hairline cubic (`Path`) leaving and arriving level, in `Theme.muted`.
- **Possible is drawn fainter, in the theme's quieter tokens:** no wash behind an app, its hairline border in `Theme.line`, its name (and a folder's name and path) in `Theme.muted`, its ports ringed in `Theme.muted`, and its wires in `Theme.line` rather than `Theme.muted`. No opacity: a node's ground still hides the wires behind it.
- **Laid out automatically, then placed by hand.** The layout is layered left to right by the longest path: folders that only feed apps first, each app one column past the furthest folder feeding it, each output one past its app, so a folder that's one app's output and another's input sits between them. An app with no input goes in the apps' column. A cycle (an app reading its own output) is broken where a depth-first walk comes back on itself (walking from what nothing feeds, then from folders before apps), and the rest is laid out as usual. Within a column, nodes are ordered by the average row of what they're wired to in earlier columns (those wired to nothing earlier last; ties: apps by slug, folders by path), evenly spaced and centred on the tallest column. Nodes are 184 × 52px, columns 280px apart, rows 84px.
- **Dragging a node moves it; dragging empty space pans.** Where a node is put is kept in the app's own settings, `<config>/zyme/nodes.json` (`{"apps": {slug: [x, y]}, "folders": {path: [x, y]}}`, whole pixels), never in `io.json`, written when a node is let go (positions saved under the old name, before [255], aren't carried over: the layout places everything afresh). A node with no saved position is placed by the layout. A position whose node has gone is kept, so it comes back where it was. **Re-arrange** forgets every position, lays everything out again and puts the pan back. The pan isn't saved; there's no zoom yet.
- **It follows the config** through `zyme_io::Watch`, polled on a one-second tick (one `stat` when nothing changed), so a change made in Promise's settings or Files' "Use as…" menus shows within a second. Nodes that come and go keep the saved positions of the rest. Only when no app with folders is installed or in `io.json` does the window say "No apps have declared their folders yet."

## 3. Leaning

- **Wiring by hand next** ([257]): drag from an app's port to a folder node to set that input or output (`Watch::set`), refused where the app has no input; wiring a possible app commits it (writes its entry).

## 4. Open questions

- Zoom, once graphs outgrow a window.
- Should a folder node open the folder (in Files) on double-click?

## 5. Ideas

- Show how many pictures sit in each folder, or which app last wrote to it.

## 6. Research

- Node editors (Blender's, TouchDesigner's, Houdini's): left-to-right flow, ports on the edges, wires as level-leaving curves.

## 7. MVP

**Built 22 October 2026** (0.1.0, #66); every installed app shown as possible since 0.4.0 ([256], #437). `src/graph.rs` (the model: entries plus declarations, possible apps and folders), `src/layout.rs` (the layering, places and wire curves), `src/positions.rs` (`nodes.json`), `src/main.rs` (models and pointer), `ui/app.slint`; the declarations are read by `zyme_io::installed`. Tests cover the graph from declarations alone (a fresh home), from declarations beside a partial `io.json`, a possible folder made on disk, and Nodes on a fresh home writing nothing until Promise joins and turns real.

## 8. Connects to

- **io-config:** reads `io.json` through `zyme_io::Watch`, and the installed apps' declarations through `zyme_io::installed`; will write it through `Watch::set`.
- **start menu:** the same `.desktop` files (`zyme_io::installed::desktop_files`), its list read from them.
- **file-browser:** Files, the other view onto `io.json` (badges, "Use as input/output for ▸"; the library's until #74); app names from slugs the same way.
- **promise:** the first app with both an input and an output.
- **app-template:** started with `build/zbuild new connections`, renamed to `zyme-nodes` by hand in [255].
