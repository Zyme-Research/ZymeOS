# Foundry

Foundry makes card faces. A cast is one session for one face: you choose the card it's for, take a plate, lay a picture under the plate's window, set the card's type over it, and press it. The face is 745 × 1040, the size every card wears, made at three times that.

**Foundry**, beside **Begin session** on [the opening page](deck/opening), opens it. It checks your input and output folders first, as Begin session does. **← setup**, at the top left, goes back to the page, and the cast is let go. Foundry and a session never cross: the deck you chose stays with the session. **Shift+R** starts the cast again from the commission, from anywhere in it.

## The commission

Every cast opens on a commission: the card this face is for. Every card has a tile, and the Coda and the Stash Return have one too. Click one to cast it, or press **Deal me a commission** and let the deck decide. The card's name, its type line and its rarity go with it. The top of the window then says what you're casting.

## The plate

Every plate in the plates folder is on the table, face up. You choose one; plates are never dealt. Its frame becomes the card's border, and its window, clear through to white, is where the picture will go. Deck comes with Zyme Draw's eight plates. If the folder can't be read or holds none, **Choose plates folder** points Foundry at another, and it's remembered.

**Run**, in the panel, is how many versions this cast will make. Each starts from the same sealed face and only changes after the Press. Use **−** and **+** to set it. It's fixed when you take the plate.

## The panel

Twelve pictures are dealt over the face from your panel-art folder, or from your input and output folders together until you choose one with **Choose panel art folder…**. **Re-deal the images** (or **N**) deals twelve more from the same pool. Choose one, then **Choose card image** (or **Enter**).

The picture is placed under the plate, fitted whole inside the face. The plate's window crops it, whatever its edge. Arrange it with the same brush as a placement: **W** to arrange (drag it, scale it by its corners, turn it by its top handle, or use the arrow keys, `, .` and `- =`), **E** to erase, **R** to restore and **S** to soften an erased edge, **X** to swap erasing and restoring and **H** for soft or hard. **Ctrl+Z** undoes, and **Ctrl+Shift+Z** redoes. **Put it back and re-pick** puts the picture back with the same twelve on the table.

**Hue** and **Saturation**, under the panel's tools, recolour the plate's frame. The picture keeps its own colour. **As printed** puts the plate back. The tint stays live until the Press.

**Continue to the type** (or **Enter**) sets the type. Nothing is sealed yet: the picture can still be moved.

## The type

The card's name sits at the top left, its type line at the top right, and its description in a box below the window, with the rarity mark at the bottom right. The name and type line come from the commission and the description from the card's text. The type is set in a dealt pair of fonts: Cinzel with EB Garamond, Cabin with Jost or Hind, or M PLUS Rounded with Kosugi. **Re-deal the fonts** (or **N**) deals another pair. The words, places and sizes stay.

Click a slot to select it. Drag it to move it, or drag a corner to resize it. The description's box also has handles on its sides: drag one to make the box wider or narrower, and its text wraps again to fit at the same size, the box growing taller or shorter with its lines. A word too long for the box stands out past its edge rather than being split. The corners still resize the type. The arrow keys nudge the selected slot and `- =` resize it. **Double-click** a slot to edit its words. **Enter** ends an edit of the name or type line, **Esc** ends any edit, and so does a click elsewhere. **Esc** with nothing being edited lets the slot go. Click past the type to select the picture again.

**Ink** colours the selected slot, or every slot when none is selected: choose a colour, or press **ink** for near black or **bone** for off-white. Dark plates want light type. The plate's **Hue** and **Saturation** stay live too.

## The Press

**Press: seal the foundation** flattens the picture, the plate and the type into one picture, exactly as you see them. After it the type is pixels for good and nothing before can be undone. The sealed face is kept as the base each impression of the run starts from. Where you left the type is remembered for that plate, so the next card cast on it starts there.

## The working deck

After the Press, a small deck of 14 cards marks up the sealed face, one card a round, as a session's deck does: Stamp three times, Char and Rails twice, and Dust, Bruise, Blur, Smieer, Steep, Hue and Cure once each. The deck is the button: click it (or press **Enter**) to turn the first card. Each card works as it does in a session, with its own tools, keys and undo. Click the deck again when the round is done: it bakes into the face for good and the next card turns over. The panel says which round you're on.

## The Proof

After three rounds, two Proofs are shuffled into what's left of the deck. The first one that comes up ends the cast at once: the face is cast. Foundry writes two pictures into your casts folder, `foundry` in your output folder: the face at 745 × 1040 and the full-size master beside it, each with its corners rounded. They're named by the card and the moment, such as `ghost_20261129_143005.png` and `ghost_20261129_143005_master.png`, with `_i2` and so on for each impression of a run.

To play with the face, copy it into a set in your card faces folder, named as the panel says (`ghost.png`, or `ghost.2.png` for a second impression), and choose that set on [the opening page](deck/opening). **Open output folder** shows where it was written.

With impressions left in the run, **Next impression: return to the base** (or **Enter**) starts the next one from the sealed face, with a fresh working deck. When the run is done, **Cast another** (or **Enter**) goes back to the commission.
