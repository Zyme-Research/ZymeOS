# Gallery

Gallery is a room you walk around in. The pictures in a folder arrive as canvases piled on the floor; you pick them up, carry them, hang them on the walls and resize them there. The room remembers where everything is, so the next time you open it your wall is as you left it.

It is an experiment: a test of whether a room is a good way to look at pictures. It is drawn straight on the graphics card in a window of its own, and on a machine without a graphics card of its own it may run slowly; Hello says so.

## Moving

Click anywhere in the room to start. The mouse pointer disappears and the mouse turns your head.

- **W A S D** walk forward, left, back and right.
- **The mouse** looks around.
- **Space** jumps.
- **Esc** gives the mouse pointer back and opens Gallery's menu. **Esc** again, or a click outside the menu, takes you back into the room.

## Hanging pictures

A small mark in the middle of the view is where you're looking.

- **Click a canvas** within reach to pick it up. It floats in front of you as you walk.
- **Look at a wall** while carrying one: a faint outline shows where it would hang. **Click** to hang it there.
- **Click** anywhere else while carrying it to drop it.
- **Click a hung picture** to take it down again.
- **Scroll** while looking at a hung picture to make it bigger or smaller.

**F3** shows how fast the room is drawing, and the quality it is drawn at.

**Gallery's menu** opens with **Esc**, and **Esc** again closes it and gives you back the view (a right-click opens nothing): look around, the frame times, **Quality ▸** (the levels below), **Space ▸** (the spaces below), **Save exhibition…** and **Open exhibition…** (exhibitions, below), and close. Gallery's window has the same title bar and frame as every other Zyme window, in the look chosen in Settings: drag the bar to move it, an edge or corner to resize it, double-click the bar to make it fill the screen.

## Spaces

Gallery has two spaces to hang pictures in, chosen in its menu (**Esc**) under **Space**:

- **Room**, where Gallery began: a low white gallery with walls standing in it, lit by a ceiling of panels.
- **Skylit hall**, a long, tall hall lit from a glazed skylight down its middle, with a T-shaped wall standing in it. You start by its door, looking down the hall.

Each space keeps its own hanging. Hang pictures in one, go to the other and hang them differently, and going back finds each just as you left it; nothing is lost by switching, so Gallery doesn't ask. A picture new to a space lands in a pile on its floor. A picture you delete from the folder leaves the walls of every space, leaving a gap where it hung. Gallery opens in the space you were last in.

## Exhibitions

An exhibition is a hanging you can give to someone: a `.gal` file holding Gallery's own copies of the pictures hung in a space, where each one hangs and how big, and a few words about it.

- **Save exhibition…** in Gallery's menu saves the space you're in. Gallery asks for a description (optional; **Enter** saves, **Esc** cancels) and writes `exhibition-` and the date and time, ending `.gal`, into Gallery's output folder, `~/Gallery` to begin with (set it in **Files** with **Use as output for ▸ Gallery**). Only hung pictures go in; the piles stay at home.
- **Open exhibition…** in the menu chooses a `.gal` in Files; or double-click one in **Files**, where it shows Gallery's icon.

An exhibition opens as a visit. It hangs exactly as it was saved, in its own space, whatever is in your folder, and it can't be changed: nothing can be picked up, moved, resized, added or taken down. Its description heads Gallery's menu while you're there. **Leave exhibition** in the menu takes you back to your own room and space, as you left them. Opening an exhibition never touches your folder or your own wall.

## Quality

How much detail the room is drawn with is one choice, in Gallery's menu (**Esc**) under **Quality**:

- **Auto**, to begin with, picks for you from the computer's graphics: **High** on a graphics card of its own, **Medium** on graphics built into the processor or in a virtual machine, **Low** where there is no graphics hardware at all. **F3** says which it picked on this computer.
- **High** is the room at its best: smooth edges, sharp pictures and floor, drawn at the window's full size.
- **Medium** draws the room a little smaller and scales it up, with a softer floor.
- **Low** draws it at half size with no edge smoothing, and shows smaller copies of the pictures up close. It is visibly softer, and is there for a computer that can't keep up.

An open Gallery follows the choice within half a second: the room is drawn again where you stand, and a canvas you were carrying is put down. Nothing about your pictures or your wall changes.

The levels are first guesses. They haven't yet been measured on a slow computer, so what Medium and Low turn down may change.

## Which pictures

It shows the pictures directly in its folder, `~/Zyme` to begin with: PNG, JPEG and WebP files, not those in folders inside it. A picture you put in the folder while the room is open appears without reopening it; one you delete disappears.

To show another folder, right-click it in **Files** and choose **Use as input for ▸ Gallery**, as for any app, or wire Gallery's input to it in **Nodes**, or set it from the terminal:

```
zyme-io set gallery in ~/Pictures/wall
```

Gallery follows the change while it's open: the old pictures go and the new folder's arrive in piles.

## Measuring

From the terminal, `zyme-gallery --bench ~/Zyme` walks a fixed path through the room for 20 seconds with the folder's pictures and prints how long the frames took. It measures **High** unless you name a level: `zyme-gallery --bench --quality low ~/Zyme`.

`zyme-gallery --quality low` (or `auto`, `high`, `medium`) also opens the room at that level for one run, whatever the menu says, and `zyme-gallery --space hall` (or `room`) opens in that space. `--bench` walks through the room unless you add `--space hall`. `zyme-gallery --help` lists the rest.

## Where things are kept

- Where every canvas is, and which are hung, in both spaces, and the space you were last in: `~/.config/zyme/gallery-room.json`.
- Smaller copies of the pictures, made so the room loads quickly: `~/.cache/zyme/gallery/`. They are safe to delete; they're made again as needed.
- The quality you chose: `~/.config/zyme/settings.json`, with the desktop's settings.
- Exhibitions you save: Gallery's output folder, `~/Gallery`. One you visit is unpacked into `~/.cache/zyme/gallery/visits/` and removed when you leave it.

Gallery never changes or moves your pictures.
