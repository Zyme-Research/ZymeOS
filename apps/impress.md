---
type: app
status: building
priority: P2
constraint: social
platforms: linux, mac, windows
connects: [io, canvas, app-template, file-format]
updated: 2026-11-17
---

# Impress

*Named by the author 17 November 2026. The social layer of `CONTEXT.md` §4.8, built for a live event one to three months out: first across machines on one network. Issues [277] (the round, no window), [278] (the window and lobby), [279] (the building phase on `zyme-canvas`), [280] (the showing and stars).*

## 1. Purpose

**A collage game for a room of people.** Everyone gets the same 5 pictures, the same theme and the same 5 minutes, and makes one picture from them. Then every picture is shown, one after another and without its maker's name, and rated 1 to 5 stars by everyone else. The highest mean wins; the next round deals 5 new pictures. *Identical source material makes the comparison about seeing, not about who has better images* (§4.8, after *Dress to Impress*).

## 2. Decided

*17 November 2026 ([277], #477), the issue's spec.*

- **Its own app, `zyme-impress`, built on Z's canvas architecture (`zyme-canvas`)**, not a mode of Z. The round is a library (`zyme_impress`, `src/lib.rs`) with no Slint in it, so the window ([278]), the building ([279]) and the showing ([280]) drive it rather than hold it.
- **The LAN round comes first**, ahead of single-player time-attack (the author's ruling, `decisions-log.md` 17 November 2026): the live event is the people.
- **One machine hosts and also plays.** The host owns the round's state and the clock; every other machine joins it. Plain TCP on the local network, messages length-prefixed; no internet, no server, no accounts. The host's own player joins it over loopback like anyone else, so there is one path for every player.
- **A player is a name**, typed once and kept in the app's settings: `name` in `<config>/zyme/impress.json` (`zyme_impress::player_name`, `keep_player_name`). Names are trimmed to 24 characters; a name already at the table gets a number after it (`ann 2`).
- **A round's phases, in order:** lobby (players listed; the host starts with at least 2) → deal (the host draws 5 different pictures at random from its input folder, `io.json` entry `impress`, `~/Zyme` by default, with `zyme_io::Draw`, and one theme from the built-in list, and sends both to every player) → compose (5 minutes on the host's clock; it says the time left every second) → time's up (each machine hands in whatever is on its canvas, flattened to a PNG) → showing (every picture handed in, to everyone, in one shuffled order, without names, one at a time) → vote (1 to 5 stars each, never your own: the host refuses it) → results (each picture's mean, names revealed, the highest mean wins, a tie shares the win) → the host starts the next round from there.
- **Compose ends early when every player has hit Done.**
- **People coming and going.** Someone who joins mid-round waits in the lobby for the next one (listed as waiting, dealt nothing, their hand-in and stars refused, though they see the showing). A player whose machine drops is taken off the list; a picture they had already handed in still shows, with their name in the results; the round goes on while at least 2 of its players remain, and ends for all ("Too few players are left") below that. If the host drops, the round ends for everyone with a plain message ("The host has gone, so the round is over.").
- **Finding a round:** the host says itself on the local network and joining machines list the rounds they hear (`find`); a round can also be joined by the host's address and port, which the host shows (`Host::reachable`).
- **Each player's own picture is kept** in their output folder (`~/Impress` by default; Home when unlinked, as every app's export) as `impress-<stamp>.png` when it's handed in, even if the host has gone.

## 3. How it's built

*[277]. Constants and limits are the code's; this section says why.*

- **`rules`: the table, with no sockets and no clock.** Every call is given the time and answers with what to say to whom (`Say::All`, `Say::Round` for the round's players only, `Say::One`), so the rules are tested alone and the host only carries the words.
- **`wire`: one frame per message.** `u32 head length | JSON head | u32 picture count | (u32 length | bytes)…`, big-endian. The head is tagged by `kind`; pictures ride beside it as bytes, so a scan isn't sent as JSON numbers. A frame claiming more than 1 MB of head, 16 pictures or 256 MB a picture is refused before anything is allocated. A player of another wire version is refused at hello.
- **Threads, no async runtime.** The host has an accepting thread, a reader and a writer per connection, and one table thread through which everything that changes the round passes, in order, woken by the clock. A writer is fed by a channel, so a slow machine taking a deal never holds up the table.
- **Quiet means gone.** A writer with nothing to send pings every 2 s; a reader that hears nothing for 10 s takes the other end as gone. That catches a machine switched off, whose connection never says it closed.
- **The deal:** raw file bytes for a PNG, JPEG or WebP; a `.zyme` piece flattened to a PNG, so a player's machine needn't open layers. A folder with fewer than 5 pictures can't deal. The host keeps one `Draw` for its run, so a round's pictures aren't seen again until the folder has been gone through.
- **Time's up waits a moment:** after the clock, the host waits up to 10 s for every canvas before it shows what it has. Each picture shows for 15 s, or until everyone who can rate it has. A round where nothing was handed in ends.
- **Ports:** TCP 47277 (any free port if it's taken; the host shows which), UDP 47278 for the beacon: a small JSON datagram broadcast once a second (`game`, `version`, the host's name, its port, how many are seated, whether joining now plays the next round). A round not heard for 5 s leaves the list. Plain broadcast needs only std; mDNS would need a crate and a responder.
- **At most 12 players**, so a showing takes about three minutes.
- **The themes:** 40 plain words and short phrases (`themes.rs`), open enough that five unrelated pictures can answer them.

### The window ([278])

- **One window, one screen at a time**, a Slint `Screen` enum (`name`, `opening`, `lobby`, `building` since [279]): [280] adds the showing, one more value and one more block in `ui/app.slint`. What it shows is `src/game.rs`'s `Game`, with no Slint, so the screens' rules are tested without a display; `src/window.rs` draws it and hands it the clicks.
- **First run asks a name**, kept under `name` in `impress.json`; Settings changes it (a table already joined keeps the old one). Settings also has the input and output folders, Impress's `io.json` entry, as every app's panel.
- **The opening screen:** Host a round; the rounds heard (the host's name, how many are in, "a round is on" when joining now waits for the next), each joined with a click; Join by address, an address alone taking port 47277. *The list refreshes twice a second:* the finder listens on a thread of its own, half a second at a time, and hands each list to the window. If the beacon port is taken (another Impress on this machine), the list says so and points at Join by address.
- **Joining never blocks the window.** A join can wait seconds on a host that doesn't answer, so it runs on a thread and the window's tick (every 100 ms) picks up how it went, and the table's events after it. Hosting opens the `Host`, then seats this machine's player at it over loopback.
- **The lobby** lists who is in, the host first (its own player is always seated first) and marked, you marked. The host's also shows the address to give out (`Host::reachable`), the input folder and how many pictures it holds (counted on entering, when `io.json` changes, and every 2 s while the lobby shows; in the alarm hue under 5, which Start would refuse) and **Start**, enabled from 2 players; everyone else's says "Waiting for <host> to start". Leave goes back to the opening screen; the host leaving closes the round for all.
- **Going back with a reason:** a lost connection ("The host has gone, so the round is over."), a full round, another version or a host that can't be reached is said on the opening screen in the alarm hue, in the library's own words.
- **A round not yours to build** (joined while it runs, so dealt nothing) shows in the lobby as one line (the round, its theme, the time left or the phase), and so does everyone's after time's up until [280] gives the showing a screen.

### The building ([279])

- **Z's canvas, cut down** (`src/building.rs`): `zyme-canvas` as Z builds it (undo on, Move's turn and distort, its double-click pick, kept poses) with a tool set of two, **Move** (move; its handles resize; just outside a corner turns, Shift snapping to 15°; Mod on a corner distorts) and **Erase** (Z's, `[ ]` and Shift + drag size it). No other brush, no selections, no adjustment layers, no import, no paste, no drops (`takes-drops` stays off), no opening or saving. *Only the five pictures reach the canvas:* a layer comes only from a click on the strip, by the picture's place in the deal (`Building::layer_of`), centred, as often as wanted, each a layer above the current one with the dealt file's name as its lineage.
- **One square for everyone, 2000 × 2000**: Z's default canvas's long side, so a picture lands at the size it would in Z (65% of the canvas at most, `piece::fit`) and a hand-in stays a few megabytes.
- **The screen, in Z's places:** along the top the round, the theme, the clock and **Done**; the tools at the left (Move, Erase, Undo, Redo); LAYERS at the right, top first (a click makes one current; Up, Down, Delete); under the canvas the strip of the five pictures, each its thumbnail. A picture that can't be read shows as unreadable and places nothing.
- **Z's keys that carry over:** V and E, Mod + Z and Mod + Shift + Z, Mod + ] and Mod + [ (with Shift, to the top and bottom), Delete or Backspace for the selected layers (Z's clears a selection; there is none here), `[ ]`, Space or Ctrl/Cmd to pan, Ctrl/Cmd + scroll to zoom, `0` to fit, Esc to back out of a drag.
- **The clock is the host's:** the time the host last said (every second), rounded up to `m:ss`, in the alarm hue from 0:30. A machine never ends its round by its own time: the canvas shuts only when the host says time's up, and then hands in what's on it as it stands, without asking (a drag under way lands first).
- **Done** flattens the canvas to a PNG (every layer, untrimmed, its alpha) and hands it in through `Player::done`, which keeps it in the output folder first; it can't be taken back. The canvas then shuts under "Waiting for the others" with who is still working, from the host's list of who has handed in.

## 4. Leaning

- **Stars are given while a picture shows**, not after them all: each picture is one beat of the showing, as on a runway. A vote can be changed while its picture shows.
- **A waiting player watches the showing.** They can't rate it, but seeing it is the best lobby.

## 5. Open questions

- Only one program on a machine can listen for beacons (std can't share the UDP port), so a second window on one machine joins by address. Enough for a room of machines; worth a look if it bites.
- Whether a dropped player can come back into the round they left (today they rejoin as a new player, waiting).
- The online form: the matchmaking list and peer-to-peer images of §4.8, after the event.

## 6. Ideas

- Single-player time-attack: the same deal and clock with nobody to rate it (§4.8's first step, now after the LAN round).
- The showing as a slideshow on one big screen for the room, the host's.

## 7. MVP

**[277], 17 November 2026** (`crates/zyme-impress/` 0.1.0): the round as a library, played end to end between a host and two joiners over loopback in its tests (the deal, a time's up, the showing in one order, a refused self-vote, a winner and a tie; a late joiner, a dropped player and a dropped host). A Docs page (`docs/impress/index.md`) says how a round goes, since every app with a start-menu glyph needs one.

**[278], 17 November 2026** (0.2.0): the window up to the start of a round, through `zyme_app::init` in `@zyme`, in `zyme-desktop` (0.13.0) and the start menu with the glyph `Im`. Its tests seat a host and a joiner by address over loopback and check both lobbies list both, the host's picture warning, and the joiner sent back with the host's reason when it leaves. Not yet tried across two machines (two VMs, or the VM and the host): that is [278]'s Done-when, for the author.

**[279], 17 November 2026** (0.3.0): the building on Z's canvas, five pictures and the host's clock. Its test plays a round between a host and a joiner over loopback: the same five pictures and theme on both, clocks within a second, the host placing pictures (nothing past the deal), pressing Done and waiting, the joiner cut off at time's up, both pictures in the showing and kept at 2000 × 2000. Not yet tried by hand across two machines.
