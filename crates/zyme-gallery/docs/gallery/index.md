# Gallery

Gallery is a room you walk around in. The pictures in a folder arrive as canvases piled on the floor; you pick them up, carry them, hang them on the walls and resize them there. The room remembers where everything is, so the next time you open it your wall is as you left it.

It is an experiment: a test of whether a room is a good way to look at pictures. It is drawn straight on the graphics card in a window of its own, and on a machine without a graphics card of its own it may run slowly; Hello says so.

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

**F3** shows how fast the room is drawing, and the quality it is drawn at.

**Right-click** the room while you have the mouse pointer for a menu: look around, the frame times, the Quality levels, and close. Gallery's window has the same title bar and frame as every other Zyme window, in the look chosen in Settings: drag the bar to move it, an edge or corner to resize it, double-click the bar to make it fill the screen.

## Quality

How much detail the room is drawn with is one choice, in **Settings**, under **Gallery**, or in Gallery's own right-click menu under **Quality**:

- **Auto**, to begin with, picks for you from the computer's graphics: **High** on a graphics card of its own, **Medium** on graphics built into the processor or in a virtual machine, **Low** where there is no graphics hardware at all. Settings says which it picks on this computer.
- **High** is the room at its best: smooth edges, sharp pictures and floor, drawn at the window's full size.
- **Medium** draws the room a little smaller and scales it up, with a softer floor.
- **Low** draws it at half size with no edge smoothing, and shows smaller copies of the pictures up close. It is visibly softer, and is there for a computer that can't keep up.

An open Gallery follows the choice within half a second: the room is drawn again where you stand, and a canvas you were carrying is put down. Nothing about your pictures or your wall changes.

The levels are first guesses. They haven't yet been measured on a slow computer, so what Medium and Low turn down may change.

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files, not those in folders inside it. A picture you put in the folder while the room is open appears without reopening it; one you delete disappears.

To show another folder, type it in **Settings**, under **Gallery**, in the **Pictures folder** field (`~` stands for your home folder; a path that isn't a folder you can read is refused), or wire Gallery's input to it in **Nodes**, or set it from the terminal:

```
zyme-io set gallery in ~/Pictures/wall
```

Gallery follows the change while it's open: the old pictures go and the new folder's arrive in piles.

## Measuring

From the terminal, `zyme-gallery --bench ~/Zyme` walks a fixed path through the room for 20 seconds with the folder's pictures and prints how long the frames took. It measures **High** unless you name a level: `zyme-gallery --bench --quality low ~/Zyme`.

`zyme-gallery --quality low` (or `auto`, `high`, `medium`) also opens the room at that level for one run, whatever Settings says. `zyme-gallery --help` lists the rest.

## Where things are kept

- Where every canvas is, and which are hung: `~/.config/zyme/gallery-room.json`.
- Smaller copies of the pictures, made so the room loads quickly: `~/.cache/zyme/gallery/`. They are safe to delete; they're made again as needed.
- The quality you chose: `~/.config/zyme/settings.json`, with the rest of Settings.

Gallery never changes or moves your pictures.
