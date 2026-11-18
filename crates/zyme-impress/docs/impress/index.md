# Impress

Impress is a collage game for a room of people on one network. Everyone gets the same five pictures, the same theme and the same five minutes, and makes one picture from them. Then every picture is shown, one at a time and without its maker's name, and everyone rates the others' from one to five stars. The highest average wins, and the next round deals five new pictures.

## Starting

The first time Impress opens it asks your name: what the others at the table see you as. It's kept, and you can change it in **Settings**.

Then there are two ways in:

- **Host a round**: your machine holds the round and you play in it too. Your lobby shows the address to give out, the folder the pictures will come from and how many it holds. A round needs at least five pictures there; under five, the count shows in the alarm colour. **Start** opens once two players are in.
- **Join one**: rounds hosted on your network are listed with the host's name and how many are in, usually within a few seconds. Click one to join. If none shows (some networks hide machines from each other, and only one Impress per machine can listen for rounds), type the host's address under **Join by address**, as the host's lobby shows it.

In the lobby everyone sees who is in. Until the host starts, it says who you're waiting for. **Leave** takes you back; if the host leaves, the round closes for everyone.

If the connection drops, the round is full, or the host can't be reached, Impress says why and goes back to the first screen.

## Making your picture

When the host starts, everyone sees the same thing: a square canvas, the five pictures in a strip under it, the theme and the clock, which counts down the host's five minutes and turns to the alarm colour in the last 30 seconds.

- **Click a picture in the strip** to place it in the middle of the canvas as a new layer. Place each as often as you like; nothing else can go on the canvas.
- **Move** (V) moves the current layer. Drag a handle to resize it, drag just outside a corner to turn it (Shift snaps to 15°), and hold Ctrl (Cmd on a Mac) on a corner to distort it. Double-click a picture to make its layer current.
- **Erase** (E) rubs out the current layer. `[` and `]` change its size, or Shift and drag.
- **Layers**, at the right, top first: click one to make it current; **Up** and **Down** move it in the stack (Ctrl+] and Ctrl+[, with Shift to the top or bottom), **Delete** (or the Delete key) takes it off.
- **Undo** and **Redo**: Ctrl+Z and Ctrl+Shift+Z.
- Space and drag, or Ctrl and drag, moves the view; Ctrl and scroll zooms; 0 fits the canvas.

**Done** hands your picture in as it is. It can't be taken back: the canvas closes and shows who is still working. When the host's clock runs out, whatever is on your canvas is handed in, without asking.

## Rating the pictures

Once every picture is in, they're shown one at a time, full-window, on every machine at once and in the same order. No names: you don't know whose is whose until the results. Each shows for 15 seconds, or less if everyone has already rated it; the top says which picture it is and the time it has left.

- **Give it stars**: click one of the five stars under the picture, or press **1** to **5**. You can change your mind until the picture moves on.
- **No stars is no vote**, not a zero: a picture's average is of the stars it was given.
- **Your own picture** says "Yours" and takes no stars.
- If you joined during the round, you watch the showing but can't rate it; you play from the next round.

## The results

After the last picture, everyone sees the same results: every picture with its maker's name, its average and how many voted, highest first. The winner is marked (in a tie, each of them), and so is yours. At the right are the wins so far for everyone at the table.

The winning picture is kept in your output folder (`~/Impress` at first) as `impress-win-` and the date. If yours won, it isn't kept twice: it was kept when you handed it in.

Then the host chooses:

- **Next round**: five new pictures and a new theme, for everyone at the table, including anyone who joined during the last round.
- **End**: everyone goes back to the lobby, which shows each player's wins. The host can start again from there, or **Leave** to close the round.

Everyone else waits for the host.

## Settings

- **Your name**: press Enter to keep it. A round you're already in knows you by the old one.
- **Input folder**: where a round you host draws its five pictures from (`~/Zyme` at first, with its subfolders).
- **Output folder**: where your own picture, and each round's winner, is kept (`~/Impress` at first).

## How a round goes

- One machine **hosts** the round and also plays. The others **join** it, either from the list of rounds heard on the network or by the host's address and port.
- The host starts a round once at least two players are in. The five pictures come at random from the host's input folder (`~/Zyme` at first), and a theme comes with them.
- Compose lasts five minutes on the host's clock, or until everyone has hit **Done**. When time's up, whatever is on your canvas is handed in.
- Your own picture is kept in your output folder (`~/Impress` at first) when you hand it in.
- The pictures are shown in one shuffled order for everyone, and rated as each shows. You can't rate your own.
- The highest average wins, a tie shares the win, and the winner is kept on every machine. The host goes on to the next round or ends the game.
- Someone who joins during a round waits for the next one. If a player's machine drops, the round goes on while two remain. If the host drops, the round is over for everyone.
