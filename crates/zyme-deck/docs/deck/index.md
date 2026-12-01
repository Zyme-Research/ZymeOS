# Deck

Deck is card-deck collage. A session deals cards from a deck, and each card is the one tool you have for that round. You work inside it, then draw the next card, which commits what you made for good. A Coda ends the piece. It is Zyme Draw rebuilt small, on the same canvas as [Z](z).

Deck is an experiment. Its house deck holds the cards built so far: Ghost, Stain, Stamp, Blur, Dust and Hue, with Searcher, Skim and Delay.

## The guide

- [The opening page](deck/opening): Deck opens on it. Your input and output folders, the card faces, the deck, and **Begin session**.
- [A session](deck/session): the arc from the opening pick to the Coda, the brush, the cards, and finding your way. It opens by itself the first time you begin a session, and from **guide** at the top right of the window at any time.
- [The deck editor](deck/editor): build a deck of your own and save it. It opens by itself the first time you open the editor, and from its **guide** at any time.
- [Foundry](deck/foundry): make a card face. A commission, a plate, a picture under its window, the type, the Press, the working deck and the Proof that casts it. It opens by itself the first time you open Foundry, and from **guide** there at any time.

## Dealing a session in a terminal

```
zyme-deck --deal [SEED]
```

deals a whole session from the house deck, making every choice at random, and prints each round. The same seed deals the same session; with no seed, Deck picks one. [Command line](shell/command-line) has more on running Zyme's tools from a terminal.

**What is permanent:** every card, once you draw the next one. You never see what is coming.
