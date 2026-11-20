# Deck

Deck is card-deck collage. A session deals cards from a deck, and each card is the one tool you have for that round. You work inside it, then draw the next card, which commits what you made for good. A Coda ends the piece. It is Zyme Draw rebuilt small, on the same canvas as [Z](z).

Deck is an experiment. Its deck holds the cards built so far: Ghost, Stain, Stamp, Blur, Dust and Hue, with Searcher, Skim and Delay.

## A session

- **The opening:** 24 pictures from your input folder. Click one to place it and a second to stash it, or click the stashed one again to place both. Then **Continue: begin placement**.
- **Placement:** drag the picture to move it, its handles to scale it, just outside a corner to turn it. **E** erases it with the mask brush, **R** brings erased parts back, **W** arranges again. Double-click a picture to arrange that one.
- **The deck is the button.** Click it, or press **Enter**: what's on the canvas is flattened for good and the next card turns over. Undo (**Ctrl+Z**) works inside a card, never past the deck.
- **The cards:** Ghost and Stain deal eight pictures to take one from, laid over the piece so only its light (Ghost) or its dark (Stain) survives. Stamp cuts the subject out of one of six. Blur and Dust are brushes. Hue shifts the whole piece's colour, its influence how strongly.
- **Searcher** takes any card from the deck. **Skim** turns up the top card to keep on top or bury. **Delay** lets you set the Coda aside once.
- **The Coda** finishes the piece and writes it as a PNG into Deck's output folder (`~/Deck` unless Nodes says otherwise). The canvas is always 2400 × 3000.

Stamp's cutout downloads its model (4.6 MB) the first time. Without a network then, Stamp places the whole picture and the erase brush is your scissors.

## Dealing a session in a terminal

```
zyme-deck --deal [SEED]
```

deals a whole session from the house deck, making every choice at random, and prints each round. The same seed deals the same session; with no seed, Deck picks one. [Command line](shell/command-line) has more on running Zyme's tools from a terminal.

**What is permanent:** every card, once you draw the next one. You never see what is coming.
