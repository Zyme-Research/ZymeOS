# Impress

Impress is a collage game for a room of people on one network. Everyone gets the same five pictures, the same theme and the same five minutes, and makes one picture from them. Then every picture is shown, one at a time and without its maker's name, and everyone rates the others' from one to five stars. The highest average wins, and the next round deals five new pictures.

## Starting

The first time Impress opens it asks your name: what the others at the table see you as. It's kept, and you can change it in **Settings**.

Then there are two ways in:

- **Host a round**: your machine holds the round and you play in it too. Your lobby shows the address to give out, the folder the pictures will come from and how many it holds. A round needs at least five pictures there; under five, the count shows in the alarm colour. Under **Tools** you choose what everyone builds with: **Full**, **Promise** or **Minimal** (see "The three toolsets" below). Under **Canvas** you choose its shape: **Landscape 4:3** (at first), **Portrait 3:4** or **Square 1:1**. Under **Saved pictures** you choose which finished pictures every machine keeps (see "What's kept" below). **Start** opens once two players are in.
- **Join one**: rounds hosted on your network are listed with the host's name and how many are in, usually within a few seconds. Click one to join. If none shows (some networks hide machines from each other, and only one Impress per machine can listen for rounds), type the host's address under **Join by address**, as the host's lobby shows it.

In the lobby everyone sees who is in. Until the host starts, it says who you're waiting for. **Leave** takes you back; if the host leaves, the round closes for everyone.

If the connection drops, the round is full, or the host can't be reached, Impress says why and goes back to the first screen.

## Making your picture

When the host starts, everyone sees the same thing: a canvas in the host's shape (2000 × 1500 landscape, 1500 × 2000 portrait or 2000 × 2000 square), fitted to the window, the five pictures in a strip under it, the theme (if the host has themes on) and the clock, which counts down the host's five minutes and turns to the alarm colour in the last 30 seconds. Beside the round's number the top says which toolset the round is in: **FULL TOOLS**, **PROMISE TOOLS** or **MINIMAL TOOLS**, the canvas's shape as its ratio, width to height: **4:3**, **3:4** or **1:1**, and which pictures it keeps: **SAVES YOUR OWN**, **SAVES YOURS + THE WINNER** or **SAVES EVERY ONE**. The host chose all three, and they're the same for everyone.

In every toolset:

- **Click a picture in the strip** to place it in the middle of the canvas. Place each as often as you like. Nothing else can go on the canvas: there's no paste, no import and no dropping files in, and nothing is saved or exported by hand.
- The screen is laid out as Z's. The **tools** are at the left; hold the pointer on one for its name and key. The bar above the canvas has the options of the tool in hand. The **menus** are along the top (F10 opens them), each line with its key; a right-click on the canvas has the ones that apply there.
- **Move** (V) moves the current picture. Drag a handle to resize it, drag just outside a corner to turn it (Shift snaps to 15°), and hold Ctrl (Cmd on a Mac) on a corner to distort it.
- A brush's size is `[` and `]`, or Shift and drag.
- Space and drag, or Ctrl and drag, moves the view; Ctrl and scroll zooms; 0 fits the canvas. Esc backs out of a drag.

**Done** hands your picture in as it is. It can't be taken back: the canvas closes and shows who is still working. When the host's clock runs out, whatever is on your canvas is handed in, without asking.

## The three toolsets

### Full

Z's canvas: every tool and command Z has for working a picture.

- **Tools**: Move (double-click a picture to make its layer current), Blur (B), Dust (D, which lays grain), Erase (E), Smieer (S, which smudges), Gwarp (G, which warps), Select (Q) and Shape (U), as Z names them. The **Brush** (P) appears while a layer's mask is targeted: it paints the mask, black hiding and white showing; X swaps the two and Shift+D puts them back to black over white.
- **Select** has seven kinds, chosen from the list on the options bar or by pressing Q again: quick selection, magic wand, the rectangular and elliptical marquees, and the freehand, polygonal and magnetic lassos. Beside it are New, Add, Subtract and Intersect, and the kind's own options. While something is selected the bar has Deselect, Invert, Mask, Copy up and Cut up (to a new layer), and Delete. Select ▸ Feather… softens its edge.
- **Shape** drags out a circle, rectangle, rounded rectangle, triangle, star, ring or hexagon; Enter makes it the selection.
- **Dynamics**, on a brush's options bar, has its flow and what varies from dab to dab.
- **The menus** (Edit, Image, Layer, Select) have the rest, with their keys: undo and redo, Clip to canvas, Mirror, new Blur, Dust and Hue/Saturation layers, duplicate, rasterise, the flips, the layer order, the merges, and everything a mask can do (Layer ▸ Mask).
- **At the right**: Adjust (hue, saturation, lightness, brightness, contrast) for the current layer, or an adjustment layer's own settings; its blend mode and opacity; then **Layers**, top first. Click a row to make it current (Ctrl-click and Shift-click select several), drag it to move it in the stack, double-click it to rename it, and right-click it for the Layer menu. The eye shows or hides it.
- **A mask**: M adds one to the current layer, and its thumbnail appears on the row with the Brush in hand. Click a row's mask to paint the mask, or its picture to paint the picture. Shift-click a mask to turn it off or on, Alt-click it to see it alone.
- **Undo** and **Redo**: Ctrl+Z and Ctrl+Shift+Z.

Not in a round, though Z has them: opening, importing, saving and exporting, the clipboard, canvas size, brush tips and the shape library (they'd be your own files, and a round's material is the same for everyone), Deeper and Cut out subject.

### Promise

Promise's rules: nothing can be undone, and there are no layers to rearrange. There is one **picture in hand** and, under it, the **ground**: everything already committed, as one layer.

- **Click a picture in the strip** and it's in hand. The next one you place commits the one before into the ground.
- **Enter** commits the picture in hand. **Delete** throws it away for good. **Commit** and **Throw away**, at the right, do the same.
- **Move** and **Gwarp** (G) work the picture in hand. **Blur** (B), **Dust** (D), **Erase** (E) and **Smieer** (S) work it too, or the ground when nothing is in hand.
- **Select** (Q) is a cutting tool, with the same seven kinds as Full: **Delete** clears what's selected, and **Cut** (Ctrl+X) lifts it out as the new picture in hand, committing the rest. With something selected, the brushes and the adjustments reach only inside it. **Shape** (U) makes a selection from a shape.
- **Adjust**, at the right, is five strips you push left or right: hue, saturation, lightness, brightness, contrast. The change shows while you hold and is baked into the pixels when you let go. Esc while holding backs out.
- **Image ▸ Blur…, Dust…, Hue/Saturation…** commit the picture in hand and preview the effect on the ground; **Apply** (Enter) bakes it, **Cancel** (Esc) puts the ground back.
- H and Shift+H flip the picture in hand. Its opacity and blend mode, at the right, are baked when it's committed.

### Minimal

A simplified set, for a first game.

- **Move** (V), **Erase** (E), **Blur** (B) and **Smieer** (S, which smudges). Each brush has a size, a softness and a strength on the options bar.
- **Select** (Q): a rectangle, an ellipse or a freehand lasso, chosen from the list on the options bar or by pressing Q again. While something is selected the bar has **Cut up** (to a layer of its own, so you can move it), **Delete** and **Deselect**.
- **Adjust**, at the right: hue, saturation, lightness, brightness and contrast for the current layer.
- **Layers**, at the right, top first: click one to make it current, drag it to move it in the stack (or Ctrl+] and Ctrl+[, with Shift to the top or bottom). The Delete key takes it off.
- **Undo** and **Redo**, in the Edit menu: Ctrl+Z and Ctrl+Shift+Z.

## Rating the pictures

Once every picture is in, they're shown one at a time, full-window, on every machine at once and in the same order. No names: you don't know whose is whose until the results. Each shows for 15 seconds, or less if everyone has already rated it; the top says which picture it is and the time it has left.

- **Give it stars**: click one of the five stars under the picture, or press **1** to **5**. You can change your mind until the picture moves on.
- **No stars is no vote**, not a zero: a picture's average is of the stars it was given.
- **Your own picture** says "Yours" and takes no stars.
- If you joined during the round, you watch the showing but can't rate it; you play from the next round.

## The results

After the last picture, everyone sees the same results: every picture with its maker's name, its average and how many voted, highest first. The winner is marked (in a tie, each of them), and so is yours. At the right are the wins so far for everyone at the table.

In a tie, one winner's picture stands large at a time, with a row of every tied winner's picture under it: click one, or press ← and →, to stand it. Click the large picture to open it.

What is kept in your output folder (`~/Impress` at first) is the host's choice; see "What's kept" below. With the winner kept, the base under it says SAVED ON EVERY MACHINE, and the line under that says where.

Then the host chooses:

- **Next round**: five new pictures and, with themes on, a new theme, for everyone at the table, including anyone who joined during the last round.
- **End**: everyone goes back to the lobby, which shows each player's wins. The host can start again from there, or **Leave** to close the round.

Everyone else waits for the host.

## What's kept

Your own picture is always kept in your output folder when you hand it in, as `impress-` and the date. Beyond that, the host chooses, for everyone at the table:

- **Only your own**: nothing else. Not even the winner's.
- **Your own and the winner** (the choice at first): at the results, the winning picture too (each, in a tie), as `impress-win-` and the date. If yours won, it isn't kept twice.
- **Every composition**: at the results, every picture handed in that round, each once. The winner's is `impress-win-` and the date; anyone else's is `impress-`, the date and its maker's name, so a round's folder reads at a glance.

## Settings

- **Your name**: press Enter to keep it. A round you're already in knows you by the old one.
- **Input folder**: where a round you host draws its five pictures from (`~/Zyme` at first, with its subfolders).
- **Output folder**: where your own picture, and whatever else the host's round keeps, is kept (`~/Impress` at first).
- **Tools**: the toolset a round you host is built with: Full (at first), Promise or Minimal. It's the same choice as in your lobby, and changing it here between rounds takes effect at the next deal. It only matters when you host: a round you join uses its host's.
- **Canvas**: the shape of the canvas in a round you host: Landscape 4:3 (at first), Portrait 3:4 or Square 1:1. The same choice as in your lobby, taking effect at the next deal. It only matters when you host.
- **Saved pictures**: which finished pictures a round you host keeps on every machine: only your own, your own and the winner (at first), or every composition (see "What's kept"). The same choice as in your lobby, taking effect at the next deal. It only matters when you host.
- **Theme prompt**: whether a round you host comes with a theme. It's on at first. **Turn off** and your rounds are dealt five pictures and no theme, for everyone at the table; **Turn on** brings it back from the next round. It only matters when you host: a round you join follows its host.
- **impress-prompts.txt**: **Open…** opens the list of themes in Write. It's plain text with one theme on each line, and it starts with the 40 that come with Impress. Change them, take some out or write your own, then save: a round you host draws its theme from whatever is in the file, starting with the next round. Blank lines are skipped, and a line longer than 80 characters is cut there. If the file is empty or missing, the 40 that come with Impress are used.

## How a round goes

- One machine **hosts** the round and also plays. The others **join** it, either from the list of rounds heard on the network or by the host's address and port.
- The host starts a round once at least two players are in. The five pictures come at random from the host's input folder (`~/Zyme` at first), and a theme comes with them, drawn from the host's list, unless the host has switched themes off. Everyone builds with the toolset the host chose.
- Compose lasts five minutes on the host's clock, or until everyone has hit **Done**. When time's up, whatever is on your canvas is handed in.
- Your own picture is kept in your output folder (`~/Impress` at first) when you hand it in.
- The pictures are shown in one shuffled order for everyone, and rated as each shows. You can't rate your own.
- The highest average wins and a tie shares the win. The winner is kept on every machine, unless the host keeps only each player's own or every picture. The host goes on to the next round or ends the game.
- Every machine at a table needs the same version of Impress: one on another version is told so when it tries to join.
- Someone who joins during a round waits for the next one. If a player's machine drops, the round goes on while two remain. If the host drops, the round is over for everyone.
