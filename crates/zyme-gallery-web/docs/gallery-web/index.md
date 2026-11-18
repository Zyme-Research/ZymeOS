# Gallery (web)

Gallery (web) is a room you walk around in. The pictures in a folder arrive as canvases piled on the floor; you pick them up, carry them, hang them on the walls and resize them there. The room remembers where everything is, so the next time you open it your wall is as you left it.

It is an experiment. It's the author's 3D gallery, written for a web browser, running here in a plain window with its web code unchanged. It may run slowly on a modest machine, and it may move to the extras or go away. **Gallery**, the same room rewritten in Rust, ships beside it for now, so the two can be compared.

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

**F3** shows how fast the room is drawing (frames a second and the time each one takes).

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files, not those in folders inside it. A picture you put in the folder while the room is open appears without reopening it; one you delete disappears.

To show another folder, wire Gallery (web)'s input to it in **Nodes**, or set it from the terminal:

```
zyme-io set gallery-web in ~/Pictures/wall
```

The new folder is used the next time Gallery (web) opens.

## Where things are kept

- Where every canvas is, and which are hung: `~/.config/zyme/gallery-web.json`.
- Smaller copies of the pictures, made so the room loads quickly: `~/.cache/zyme/gallery-web/`. They are safe to delete; they're made again as needed.

Gallery (web) never changes or moves your pictures.
