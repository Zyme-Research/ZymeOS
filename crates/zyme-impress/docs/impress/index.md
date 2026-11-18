# Impress

Impress is a collage game for a room of people on one network. Everyone gets the same five pictures, the same theme and the same five minutes, and makes one picture from them. Then every picture is shown, one at a time and without its maker's name, and everyone rates the others' from one to five stars. The highest average wins, and the next round deals five new pictures.

## Starting

Impress isn't finished: its window comes next. The rules of a round and how machines talk to each other are in place underneath it.

## How a round goes

- One machine **hosts** the round and also plays. The others **join** it, either from the list of rounds heard on the network or by the host's address and port.
- The host starts a round once at least two players are in. The five pictures come at random from the host's input folder (`~/Zyme` at first), and a theme comes with them.
- Compose lasts five minutes on the host's clock, or until everyone has hit **Done**. When time's up, whatever is on your canvas is handed in.
- Your own picture is kept in your output folder (`~/Impress` at first) when you hand it in.
- The pictures are shown in one shuffled order for everyone. You can't rate your own.
- Someone who joins during a round waits for the next one. If a player's machine drops, the round goes on while two remain. If the host drops, the round is over for everyone.
