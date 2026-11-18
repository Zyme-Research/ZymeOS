# Impress

Impress is a collage game for a room of people on one network. Everyone gets the same five pictures, the same theme and the same five minutes, and makes one picture from them. Then every picture is shown, one at a time and without its maker's name, and everyone rates the others' from one to five stars. The highest average wins, and the next round deals five new pictures.

## Starting

The first time Impress opens it asks your name: what the others at the table see you as. It's kept, and you can change it in **Settings**.

Then there are two ways in:

- **Host a round**: your machine holds the round and you play in it too. Your lobby shows the address to give out, the folder the pictures will come from and how many it holds. A round needs at least five pictures there; under five, the count shows in the alarm colour. **Start** opens once two players are in.
- **Join one**: rounds hosted on your network are listed with the host's name and how many are in, usually within a few seconds. Click one to join. If none shows (some networks hide machines from each other, and only one Impress per machine can listen for rounds), type the host's address under **Join by address**, as the host's lobby shows it.

In the lobby everyone sees who is in. Until the host starts, it says who you're waiting for. **Leave** takes you back; if the host leaves, the round closes for everyone.

If the connection drops, the round is full, or the host can't be reached, Impress says why and goes back to the first screen.

Making the picture and the stars come next: for now a started round shows in the lobby as one line, with its theme and the time left.

## Settings

- **Your name**: press Enter to keep it. A round you're already in knows you by the old one.
- **Input folder**: where a round you host draws its five pictures from (`~/Zyme` at first, with its subfolders).
- **Output folder**: where your own picture is kept each round (`~/Impress` at first).

## How a round goes

- One machine **hosts** the round and also plays. The others **join** it, either from the list of rounds heard on the network or by the host's address and port.
- The host starts a round once at least two players are in. The five pictures come at random from the host's input folder (`~/Zyme` at first), and a theme comes with them.
- Compose lasts five minutes on the host's clock, or until everyone has hit **Done**. When time's up, whatever is on your canvas is handed in.
- Your own picture is kept in your output folder (`~/Impress` at first) when you hand it in.
- The pictures are shown in one shuffled order for everyone. You can't rate your own.
- Someone who joins during a round waits for the next one. If a player's machine drops, the round goes on while two remain. If the host drops, the round is over for everyone.
