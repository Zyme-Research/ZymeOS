# Nodes

Nodes shows how the apps feed each other. Every app that reads pictures from an input folder or saves to an output folder is a node, every folder is a node, and a wire runs from each folder to the app that reads it and from each app to the folder it writes. You can see a chain like `~/Zyme` → Promise → `~/Promise` at a glance, and rewire it by hand.

## Starting

Open **Nodes** from the start menu, or run `zyme-nodes`. You see the graph, laid out left to right. Apps you have not opened yet are drawn fainter, at the folders they would use. A folder that does not exist is drawn in the alarm colour. Each folder shows how many pictures are in it.

## Using it

Nodes is a map: it shows where each app reads and saves, and lets you change that. Nothing runs inside it, and a wire never moves a picture.

- **Rewire** by pressing on a port and dragging a wire to another node. From an app's left port to a folder makes it the app's input; from its right port, its output. Every folder has both ports: drag from its right port to an app and the app reads from it; from its left port, the app saves into it. Let go on another app to read that app's output. The change takes effect at once, in every app.
- **Hover a port** to see what it does; while you drag, the line at the bottom says what letting go would do. An app reads from one folder and saves into one, so a new wire replaces the old one, and Nodes says so.
- **A new folder:** drag a wire from an app into empty space, then name it: it is made in your Home folder. Or press **Choose a folder…** to pick or make one anywhere in Files.
- **Add a folder** by double-clicking empty space, right-clicking it and choosing **Add folder…**, or with **Add folder…** in the toolbar. Files opens in your Home folder: choose any folder, or make one with New folder. It appears where you clicked, with no wires, ready to wire to an app, and stays there the next time you open Nodes. A folder that is already there isn't added twice; Nodes shows it instead.
- **Remove an added folder** by right-clicking it and choosing **Remove from Nodes**. Only Nodes forgets it: the folder and its pictures are untouched. A folder an app uses can't be removed this way; remove its wires first.
- **Remove a wire** by clicking it (it turns dark) and pressing `Delete` or `Backspace`, or by right-clicking it and choosing **Remove wire**. The app is then unlinked: it has no folder for that, as if none had been chosen. Its port stays, so you can wire it again. An unlinked app says so when it needs the folder: Import has nothing to draw from, and Save opens in your Home folder. A faint wire (an app you haven't opened yet) can't be removed.
- A wire that can't be made snaps back. Rewiring has no undo; just draw the wire again.
- **Drag a node** to move it; Nodes remembers where you put it. **View ▸ Re-arrange** lays the graph out again.
- **A folder inside another** is joined to it by a dotted line. An app reading the outer folder also reads the folders inside it, except any that is some app's output (and Z's shape library, and hidden folders): those are skipped, so an app never draws its own results back in. A skipped folder's line has a small bar and a break where it meets the outer folder. Hover the line, or either folder, and the line at the bottom says which: "Inside ~/Zyme, and read with it", or "Inside ~/Zyme, but skipped: it is Promise's output". Only folders already on the graph are joined, and a folder reached through a link counts as a different folder.
- **Double-click a folder** to open it in [Files](files).
- Changes made elsewhere, in an app's settings or in Files' **Use as input for**, show within a second.

## Keys

- `Ctrl + scroll` zooms toward the cursor; a plain scroll pans.
- `Space + drag` pans.
- `0` fits the graph; `1` shows it at actual size.
- `Delete` or `Backspace` removes the wire you clicked; `Escape` lets it go.
- `F10` reaches the menu bar.
