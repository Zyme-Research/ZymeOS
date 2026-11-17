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

A picture of how the apps feed each other. Every app's input and output folders are set in one file, `<config>/zyme/io.json` (`zyme_io::config`, #53); Nodes draws that file as a node graph: one node per app, one per folder, a wire for each input and output. A chain such as `~/Zyme` → Promise → `~/Promise` → another app can be seen at a glance, and later rewired by hand.

## 2. Decided

*22 October 2026 (`decisions-log.md`; spawned by the rumination #56, built in #66).*

- **Its own app,** `zyme-nodes`, in `zyme-desktop`, launched from the start menu like any app (its `.desktop` file, glyph `No`). Named Connections until [255] (#436), when the crate, binary, package and start-menu entry were renamed together; the `zyme-nodes` package replaces and conflicts with `zyme-connections` so apt swaps it in, and the old command isn't kept. It isn't in `io.json` itself: it has no input and no output. Drawn in Slint on its Qt backend, as every app since #176 (no GPU canvas), in the `@zyme` language. *Files already shows the config folder by folder (the library did, until it merged into Files); a graph needs a canvas of its own.*
- **View-only first.** Nothing it does writes `io.json`. Editing the wiring is planned, so the graph model (`src/graph.rs`: nodes, ports, wires, each wire knowing its app and `Role`) is kept apart from drawing, and ports are their own hit targets in the window (`Port`, reporting `port-pressed`), so a wire dragged from a port to a folder can be added and written through `Watch::set` without restructuring.
- **One node per app**, titled with its name from the slug as in Files' menus (`brush-designer` reads Brush designer). A port on its left if it takes an input, on its right for its output.
- **One node per folder, however many apps use it**, with several wires. Its name, and its path beneath in mono `text-xs` with the home folder as `~` (as Promise's settings show it). A folder some app writes to has a port on its left, one some app reads a port on its right. A folder whose path doesn't exist is drawn in the alarm hue (border, name, path and ports), checked on every tick.
- **Wires:** folder → app for an input, app → folder for an output, from the right-hand port to the left-hand one: a hairline cubic (`Path`) leaving and arriving level, in `Theme.muted`.
- **Laid out automatically, then placed by hand.** The layout is layered left to right by the longest path: folders that only feed apps first, each app one column past the furthest folder feeding it, each output one past its app, so a folder that's one app's output and another's input sits between them. An app with no input goes in the apps' column. A cycle (an app reading its own output) is broken where a depth-first walk comes back on itself (walking from what nothing feeds, then from folders before apps), and the rest is laid out as usual. Within a column, nodes are ordered by the average row of what they're wired to in earlier columns (those wired to nothing earlier last; ties: apps by slug, folders by path), evenly spaced and centred on the tallest column. Nodes are 184 × 52px, columns 280px apart, rows 84px.
- **Dragging a node moves it; dragging empty space pans.** Where a node is put is kept in the app's own settings, `<config>/zyme/nodes.json` (`{"apps": {slug: [x, y]}, "folders": {path: [x, y]}}`, whole pixels), never in `io.json`, written when a node is let go (positions saved under the old name, before [255], aren't carried over: the layout places everything afresh). A node with no saved position is placed by the layout. A position whose node has gone is kept, so it comes back where it was. **Re-arrange** forgets every position, lays everything out again and puts the pan back. The pan isn't saved; there's no zoom yet.
- **It follows the config** through `zyme_io::Watch`, polled on a one-second tick (one `stat` when nothing changed), so a change made in Promise's settings or Files' "Use as…" menus shows within a second. Nodes that come and go keep the saved positions of the rest. With no apps in `io.json` the window says "No apps have declared their folders yet."

## 3. Leaning

- **Wiring by hand next:** drag from an app's port to a folder node to set that input or output (`Watch::set`), refused where the app has no input.

## 4. Open questions

- Zoom, once graphs outgrow a window.
- Should a folder node open the folder (in Files) on double-click?

## 5. Ideas

- Show how many pictures sit in each folder, or which app last wrote to it.

## 6. Research

- Node editors (Blender's, TouchDesigner's, Houdini's): left-to-right flow, ports on the edges, wires as level-leaving curves.

## 7. MVP

**Built 22 October 2026** (0.1.0, #66): everything in §2. `src/graph.rs` (the model), `src/layout.rs` (the layering, places and wire curves), `src/positions.rs` (`nodes.json`), `src/main.rs` (models and pointer), `ui/app.slint`.

## 8. Connects to

- **io-config:** reads `io.json` through `zyme_io::Watch`; will write it through `Watch::set`.
- **file-browser:** Files, the other view onto `io.json` (badges, "Use as input/output for ▸"; the library's until #74); app names from slugs the same way.
- **promise:** the first app with both an input and an output.
- **app-template:** started with `build/zbuild new connections`, renamed to `zyme-nodes` by hand in [255].
