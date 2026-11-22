# Deck

Deck is card-deck collage. A session deals cards from a deck, and each card is the one tool you have for that round. You work inside it, then draw the next card, which commits what you made for good. A Coda ends the piece. It is Zyme Draw rebuilt small, on the same canvas as [Z](z).

Deck is an experiment. Its house deck holds the cards built so far: Ghost, Stain, Stamp, Blur, Dust and Hue, with Searcher, Skim and Delay. [The deck editor](deck/editor), opened from the opening page, builds a deck of your own from them.

## A session

Deck opens on [the opening page](deck/opening): your input and output folders, the card faces, and **Begin session**. **← setup** at the top of the panel goes back to it at any time, letting go of the piece in progress.

- **The opening:** 24 pictures from your input folder. Click one to place it and a second to stash it, or click the stashed one again to place both. Then **Continue: begin placement**.
- **Placement:** drag the picture to move it, its handles to scale it, just outside a corner to turn it. **E** erases it with the mask brush, **R** brings erased parts back, **W** arranges again. Double-click a picture to arrange that one.
- **The deck is the button.** Click it, or press **Enter**: what's on the canvas is flattened for good and the next card turns over. Undo (**Ctrl+Z**) works inside a card, never past the deck.
- **The cards:** Ghost and Stain deal eight pictures to take one from, laid over the piece so only its light (Ghost) or its dark (Stain) survives. Stamp cuts the subject out of one of six. Blur and Dust are brushes. Hue shifts the whole piece's colour, its influence how strongly.
- **Searcher** takes any card from the deck. **Skim** turns up the top card to keep on top or bury. **Delay** lets you set the Coda aside once.
- **The Coda** finishes the piece and writes it as a PNG into Deck's output folder (`~/Deck` unless the opening page or Nodes says otherwise). The canvas is always 2400 × 3000.
- **The Plinth:** the finished piece stands on its own where the canvas was, and the panel says where it was saved, with **Open output folder** beside it. Press **C** to step back through the piece as it was after each round, from the opening on, and again to come back to the finished piece. Nothing there changes or saves anything. **Start a new composition**, or **Enter**, deals again from the same folders and the same deck.

Stamp's cutout downloads its model (4.6 MB) the first time. Without a network then, Stamp places the whole picture and the erase brush is your scissors.

## Dealing a session in a terminal

```
zyme-deck --deal [SEED]
```

deals a whole session from the house deck, making every choice at random, and prints each round. The same seed deals the same session; with no seed, Deck picks one. [Command line](shell/command-line) has more on running Zyme's tools from a terminal.

**What is permanent:** every card, once you draw the next one. You never see what is coming.
