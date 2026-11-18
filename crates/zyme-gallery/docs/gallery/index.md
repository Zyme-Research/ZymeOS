# Gallery

Gallery is a room you walk around in. The pictures in a folder arrive as canvases piled on the floor; you pick them up, carry them, hang them on the walls and resize them there. The room remembers where everything is, so the next time you open it your wall is as you left it.

It is an experiment. For now two versions ship side by side, so they can be compared on the same machine with the same pictures: **Gallery**, this one, the room rewritten in Rust and drawn straight on the graphics card in a window of its own, and **Gallery (web)**, the same room as its author first wrote it, for a web browser. One of them may go, or both may move to the extras.

## Moving

Click anywhere in the room to start. The mouse pointer disappears and the mouse turns your head.

- **W A S D** walk forward, left, back and right.
- **The mouse** looks around.
- **Space** jumps.
- **Esc** gives the mouse pointer back. Click the room again to carry on.

## Hanging pictures

A small mark in the middle of the view is where you're looking.

- **Click a canvas** within reach to pick it up. It floats in front of you as you walk.
- **Look at a wall** while carrying one: a faint outline shows where it would hang. **Click** to hang it there.
- **Click** anywhere else while carrying it to drop it.
- **Click a hung picture** to take it down again.
- **Scroll** while looking at a hung picture to make it bigger or smaller.

**F3** shows how fast the room is drawing.

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files, not those in folders inside it. A picture you put in the folder while the room is open appears without reopening it; one you delete disappears.

To show another folder, wire Gallery's input to it in **Nodes**, or set it from the terminal:

```
zyme-io set gallery in ~/Pictures/wall
```

Gallery follows the change while it's open: the old pictures go and the new folder's arrive in piles.

## Measuring

From the terminal, `zyme-gallery --bench ~/Zyme` walks a fixed path through the room for 20 seconds with the folder's pictures and prints how long the frames took. `zyme-gallery --help` lists the rest.

## Where things are kept

- Where every canvas is, and which are hung: `~/.config/zyme/gallery-room.json`.
- Smaller copies of the pictures, made so the room loads quickly: `~/.cache/zyme/gallery/`. They are safe to delete; they're made again as needed.

Gallery never changes or moves your pictures.
