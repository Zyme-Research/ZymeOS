---
type: core
status: retired
priority: P1
platforms: linux, mac, windows
connects: [promise, library, recursion-server, file-format, file-browser]
updated: 2026-11-04
---

# The Pool

> **Retired 22 October 2026** (`decisions-log.md`, 2026-10-22; removed in #50). The Pool is gone as a concept and a word: no `~/Pool`, no server cache, no cap or eviction, no keep and reject, no "Use as Pool", no `zyme-pool` crate or command, no sync at login. Apps draw from per-app input folders (every app draws from `~/Zyme` by default, through the `zyme-io` crate, which keeps the Pool's random draw), and the server becomes something the library pulls from by hand ([33]). An existing `~/Pool` and its `.sources/` are left on disk as they are; the library still reads their `.zyme-pool.json` files, so old pulls keep their lineage. Everything below is history, kept as it was. *Moved to `archive/` on 4 November 2026 ([135]).*

## 1. Purpose

One folder, always present, that every random pull in Zyme comes from. Apps never talk to a server: they draw from the Pool, which is local, so every pull is instant and works offline. A manager keeps the Pool stocked by fetching from servers in batches up to a size you choose, and you can add your own material by hand or turn the servers off entirely. The Pool is where routing and curation happen: what comes in, from where, how much, and what's thrown out. *It's the "local pool" the sync client was going to fill (`CONTEXT.md` §6, Phase 6), made the centre of the system instead of an afterthought.*

## 2. Decided

*14 October 2026.*

- ~~**The Pool is a key folder that always exists.**~~ *Revised 15 October 2026:* **The Pool is a label that always sits on one folder**, and you can move it to any folder. It's part of the OS, not of any one app. *If you've curated a folder and want to try it as the Pool, you move the label instead of dragging images in and out.*
- **The server cache is a spout attached to the label.** *15 October 2026.* A sync fills, and evicts from, only the `.sources/` of the folder the label is on, and the cap applies only there. A folder the label leaves keeps its images and its cache exactly as they were, frozen: the manager never touches it again unless the label comes back. *A move is then free to try and free to undo.*
- **Every app's random pull comes from the Pool by default**, never straight from a server. *Pulls are instant and offline; network trouble is the manager's problem, never the app's.*
- **Servers fill it in batches, as a cache whose size you set.**
- **You can add your own material by hand, and choose not to pull from any server.** A Pool with no servers is a plain folder of your things.
- **There's a manager**, and routing and curation are its job.
- **`~/Pool`, visible in the home folder, unless the label has been moved.** *Revised 15 October 2026:* the Pool's folder is a machine setting, `"root"` in `<config>/zyme/pool.json`; absent, it's `~/Pool`. If the folder it names is gone (unmounted, moved, deleted), the Pool falls back to `~/Pool`, made if missing, and `zyme-pool status` says so; the setting is kept, so the label goes back when the folder does. The Pool's folder itself and any folders you make in it are **yours**: the manager never deletes or moves anything there. Server images live in **`<Pool>/.sources/<source>/`**, the cache, which only the manager fills and empties. *You're meant to drop things into it, so it sits where you'd look. And the one rule that makes a cache safe beside your own files: eviction can only touch what the manager fetched.*
- **A layer pulled from the cache points at the server, not the Pool.** Its `derived_from` is the image's server URL or ID; a path is used only for your own material. *Lineage then survives the cache turning over.*
- **Pulling uses nothing up.** An image stays in the Pool after it's pulled, and a session gets no repeats until it has seen everything once.
- **Browsing and curating happen in the library**, where the Pool is always in the sidebar. *One tool per job: the library already shows a folder as a grid.*
- **The views are for looking, not for choosing what's pulled.** *15 October 2026.* The library shows the Pool three ways: everything, **kept** (what you dropped in or kept from a server) and one view per server's cache. Apps always pull from everything; turning a server off in the Pool's options is how you stop it supplying pictures. *One switch for what's pulled, in one place, and the views stay free to be about browsing.*
- **"Yours" is renamed "kept".** *15 October 2026.* *"Kept" describes what's there whether you dropped a picture in or kept it from a server, and it reads as the opposite of the server views, which turn over.*
- **`.zyme` pieces aren't Pool material yet.** *15 October 2026.* The Pool stays PNG, JPEG and WebP, and never goes inside a `.zyme` or `.zb` bundle (#19). *A pull hands an app one picture; a piece can join once it can be flattened for a pull.*
- **A folder the label has left still shows its frozen server cache** in the library. *15 October 2026; built 15 October 2026 (#26, zyme-library 0.4.0):* beneath the folder in the sidebar, one **from <server>** entry per cache with pictures, with a count; the folder's own entry stays its top level. Keep moves a picture to that folder's top level with its provenance and tags; Reject deletes it and marks it gone, so it isn't fetched again if the label comes back. The manager never touches it. A server URL in `derived_from` is looked for in the Pool first, then in the listed folders, so a frozen copy is still found. When the label comes back, the entries are the Pool's server views again.
- **The Pool's options live on the Pool, not in a separate manager app.** *Revised 14 October 2026.* When the library is on the Pool and nothing is selected, the right-hand panel shows how full it is, the last sync, "sync now", its servers (on or off), the cap and the batch. *The Pool is a folder with options of its own, like a smart folder: the options belong to the folder, so they sit beside it rather than in another window.*

## 3. Leaning

Each **[suggested]** below is a default to accept, reject or argue with.

**Where and what shape**

- ~~**[suggested] Files only: PNG, JPEG and WebP** for the MVP. `.zyme` and `.zb` can join later.~~ *Decided 15 October 2026 (§2): PNG, JPEG and WebP only, until pieces can be flattened for pulls.*
- **Everything in `~/Pool` counts for now**, subfolders included, and the cache with it; other hidden files and folders are skipped, and so is the inside of a `.zyme` or `.zb` bundle (its chunks aren't separate pictures). *The simplest rule until there's a reason to turn parts off (§4).*

**Pulling**

- **[suggested] A shared crate, `zyme-pool`, reads the folder directly:** `pull(n)` returns paths. No daemon to talk to, no socket. *Same idea as the library: the files are the truth, and any app can pull even if the manager isn't running.*
- **[suggested] A pull is uniform random across everything enabled**, with a per-source weight added only when there's a need.

**Filling (the manager)**

*Built this way on 14 October 2026 (stage 2), so these are **[leaning]** until they've been lived with.*

- **[leaning] A source is an HTTP folder**: an `index.json` beside the images (`{"images": [{"file", "source"}]}`, or a list of names), or else the server's directory listing. The protocol Zyme Draw already uses. *It's what the public repository server needs to be (`CONTEXT.md` §4.7), and any web server can serve one. The recursion server's favourites folder, served through a Tailscale funnel, already publishes the index.*
- **[leaning] One cap, a size on disk across every source**: 2 GB by default. *Disk is what you actually run out of.*
- **[leaning] Each sync fetches a random batch** (50 by default) of images not yet seen from each source. *Random, so a big server fills the Pool with a sample, not its first files in name order.*
- **[leaning] When over the cap, the oldest fetched image goes first**, and it's forgotten, so a later sync may bring it back. *The Pool keeps turning over, which answers the "firehose" caution (`CONTEXT.md` §4.7) with a fixed size, and the "recursion converges" one by bringing in fresh material.*
- **[leaning] A sync runs at login and on demand.** The session starts `zyme-pool sync --wait` once; `zyme-pool sync` runs it any time. *`--wait` tries an unreachable server again for up to 90 s, because the login sync starts in the same instant as the network. "Sync now" doesn't wait: it reports at once.* *A timer can come later; one batch per login is a pace you can feel.*
- **The Pool's folder, the sources and the cap are a machine setting,** in `<config>/zyme/pool.json`, not in the Pool and not in this repo. *A server's address is yours, not the OS's.*
- **[leaning] One sync at a time, and each leaves a record.** A running sync holds `.sources/.sync.lock` (broken after 30 minutes, as a sync that died). The last one leaves `.sources/.zyme-sync.json`: when it finished, how many it fetched and let go, and what went wrong. *The sync at login and a "sync now" can't fetch into the same cache at once, and any app can show how the sync is doing without talking to it.*
- **The favourites funnel is a stand-in.** The recursion server's favourites folder is the one server for now; a different server infrastructure comes later. *So the Pool treats a server as one HTTP folder and nothing more: no discovering folders, no accounts.*

**Curation**

- **[leaning] Keep:** moving a cached image into your part of the Pool keeps it for good. *Curating is just moving a file.* The library's "keep" moves it to the Pool's top folder and takes its provenance and tags with it (stage 3). Moving it by hand anywhere else keeps the file but loses where it came from.
- **[leaning] Reject:** deleting a cached image. An image that leaves the cache without the sync removing it (kept or rejected) is marked `gone` in the provenance and never fetched again. *By name, not by hash, for now: it's what the listing gives without downloading.*
- **[leaning] Provenance lives in the cache**, in a `.zyme-pool.json` per source folder: each image's URL, the server's own name for it (the index's `source`), when it was fetched, and whether it's gone. *That's where a pull finds the URL a layer's `derived_from` records.* A kept image doesn't take its entry with it yet (stage 3).

## 4. Open questions

- ~~**What the library does with a URL in `derived_from`.**~~ *Answered 14 October 2026 (stage 3): it links to the Pool's copy, kept or cached, while there is one, and otherwise shows "on the server, not in the Pool". Fetching a thumbnail from the server is still open.*
- **One Pool or several?** Could a piece of work use a named pool ("only scans", "only this week's server output") instead of the whole thing?
- ~~**Does an app choose a part of the Pool?** For example, Promise pulling only from your own material for one piece.~~ *Answered 15 October 2026 (§2): no, apps pull from everything; the views are for looking, and a server is switched off in the Pool's options.*
- **Your own subfolders:** they all count for now (§3). Should you be able to turn some off?
- **Private pairing** with the recursion server over Tailscale: a source with credentials. Where those live.
- **macOS and Windows:** where `~/Pool` lives by default, and who runs the sync when the contained world isn't open.

## 5. Ideas

- **Consuming pulls:** an app can take an image out of the Pool once it's used, so material is spent like a deck.
- **Scans land in the Pool.** Scanning goes straight into your part, which is where fresh entropy comes from.
- **A Pool diet:** caps per source, so the server can't drown out your scans.
- **Sharing:** someone else's Pool as a source.

## 6. Research

- **Zyme Draw's image source** (`backend/image-source.js`): local folder or HTTP folder, `index.json` or directory listing, a 30-second listing cache, stale listing reused when the server is down.
- **The recursion server's own pool and ingestion portal** (`CONTEXT.md` §1): the server side of the same idea.
- **Steam's download cache, Syncthing:** background batch fetching to a local folder.

## 7. MVP

Built in stages, each useful on its own:

1. **The folder and the pull.** `~/Pool` exists (made by the session and by `zyme-pool` if missing). The `zyme-pool` crate's `pull(n)` returns random images from it, with no repeats per session. Promise imports through it. No server yet: you fill the Pool by hand.
2. **The manager, from the command line.** `zyme-pool sync` fetches from HTTP folder sources into `.sources/`, keeps under the cap, evicts the oldest first and keeps provenance. Sources and the cap live in `~/.config/zyme/pool.json`. The session runs it at login.
3. **Curation.** Keep and reject; the Pool always in the library's sidebar.
4. **The Pool's options.** In the library, beside the Pool (§2).
5. **Private pairing** with the recursion server (Phase 6).

Stage 1 is a day; stages 2 and 3 come before Promise ships; 4 and 5 can wait.

**Stage 1 built 14 October 2026** (`crates/zyme-pool/`). `zyme_pool::ensure()` makes `~/Pool`, and `zyme-session` calls it at login. `Pool::open()` then `pull()` gives a random image as a `Pull` with its path and the `derived_from` a layer should record (the path, until stage 2 gives cached images their server URL). The folder is read on every pull, so anything dropped in is in the next one. A session sees every image once per round, and a new round never starts on the image the last one ended on. Promise is the first app to pull through it. Gap: the Pool isn't yet a place in Files or the library's sidebar.

**Stage 2 built 14 October 2026** (`crates/zyme-pool/`, 0.2.0, packaged and in `zyme-desktop`):
- **The command:** `zyme-pool` with `sync`, `status`, `add URL [NAME]`, `remove NAME` and `cap MB`.
- **The library stays light.** The fetching is behind a `sync` feature, so apps that only pull never link the HTTP client (`ureq`, with rustls).
- **Pulls know their origin.** A pull from the cache now gives the image's server URL as `derived_from`.
- **How it fetches:** an image is downloaded beside its target and renamed in, so the Pool never holds half a file. Images over 64 MB are refused, and only plain image file names are accepted from a listing.
- **First source:** the recursion server's favourites folder (597 images), added on this machine; the first sync fetched 50.
- **Gaps:**
  - No timer, only the sync at login.
  - Sources and the cap are changed through the command, with no app for it yet (stage 4).
  - A kept image loses its provenance when it's moved out (stage 3).
  - Not yet run from a real Zyme session.

**The Pool on the desktop, 14 October 2026.** A Pool folder sits at the desktop's top left, and a double-click opens the library on the Pool. *The library, not Files: Files hides the server cache, so the Pool would look nearly empty there.* The live ISO carries the build machine's sources (below), so a live session fills its Pool at login.

**Stage 3 built 14 October 2026** (`zyme_pool::curate`, `crates/zyme-library/`):
- **The Pool in the library's sidebar.** A POOL section sits above FOLDERS: everything, kept (called "yours" until 15 October 2026), and one row per server's cache, each with a count. The library opens on the Pool when no folders are added.
- **Keep and reject** appear in the selection panel whenever the selection holds pictures from a server. They act on all of those at once and never on your own pictures.
  - **Keep** moves a picture to the Pool's top folder (with ` 2`, ` 3`… if the name is taken). Its provenance goes into a `.zyme-pool.json` there, and its tags move with it.
  - **Reject** deletes it and drops its tags.
  - Either way, the cache remembers it as gone, so it isn't fetched again.
- **Lineage reaches the server.** A server URL in a piece's lineage links to the Pool's copy while one exists, and a picture from a server shows a "fetched from" strip with the server's own name for it.
- **Pulls know kept images too.** A pull from a kept image gives its server URL as `derived_from`, as a cached one does.
- **Gaps:**
  - The Pool isn't yet a place in Files.
  - There's no undo for reject, by design: it's the server's copy that remains.
  - Not clicked through by hand: keep, reject and the counts were driven through the library's own code in tests, and the sidebar was checked in a live window.

**Stage 4 built 14 October 2026** (zyme-pool 0.3.0, zyme-library 0.2.0):
- **The Pool's options panel.** On the Pool with nothing selected, the library's right panel shows the cache against its cap as a hairline gauge, the last sync ("synced 3 min ago · 50 new", or what went wrong, in the alarm hue), "sync now", each server with an on/off switch and its URL, and sliders for the cap (1–32 GB) and the batch per sync (10–200).
- **"Sync now" runs the `zyme-pool sync` command**: the one beside the library, else the one on the path. *The library still links no HTTP client.*
- **The library follows any sync**, its own or the one at login: once a second it looks for the lock. While a sync runs the counts follow it; when it ends, the grid shows what came.
- **The settings moved out of the `sync` feature** (`zyme_pool::config`), with the sync's state (`zyme_pool::status`), so the library can read and change them. `zyme-pool status` shows the cache's size and the last sync.
- **Tested:** one sync at a time, the cache measured without its records (2 tests in `zyme-pool`). The panel's wording, and the library following a sync it didn't start through to showing what came (2 tests in `zyme-library`). Clippy clean. Two real syncs from the favourites (100 more, 98 MB). A second sync started during the first was turned away. The panel was checked in a live window, during a sync and after one.
- **In the VM** (live ISO, `ZVM_GL=0 ./zvm live`): the first boot showed the panel, and it caught a real fault, the login sync failing on name resolution before the network was up. So the login sync now waits (`--wait`, zyme-pool 0.3.1, zyme-session 0.1.7). On the next boot it fetched 100 at login, and the library opened on the Pool with the panel reading "64 MB of 1.0 GB · synced just now · 100 new".
- **Gaps:**
  - "Sync now" wasn't clicked by hand. The sliders were moved on the host, and the ISO carried the result.
  - Adding or removing a server is still only `zyme-pool add` and `remove`.
  - Lowering the cap lets pictures go only at the next sync.

**The movable Pool, 15 October 2026** (zyme-pool 0.4.0, zyme-library 0.3.0, zyme-promise 0.1.2; #8):
- **The label.** `zyme_pool::dir()` and `ensure()` read `"root"` from the settings each time they're called, falling back to `~/Pool`. `zyme_pool::locate()` also says when the named folder is missing. `zyme_pool::assign(dir)` moves the label: it resolves `dir` to an absolute path (links and `..` too), refuses one that doesn't exist, isn't a folder or is inside any `.sources/`, and stores `~/Pool` as no setting at all.
- **A move during a sync is refused** ("a sync is filling …: move the Pool once it's done"), so a batch never lands in a folder the label has already left. Each folder keeps its own `.sources/.sync.lock`, so nothing else changes.
- **The command:** `zyme-pool use DIR` moves the label; `zyme-pool status` starts with where the Pool is, and with the fallback when there is one.
- **Apps follow the label on their next pull.** `Pool::open()` looks the label up again on every `pull()`, and a move starts a fresh round. The library looks once a second, alongside its sync check. Everything else (the session at login, the desktop's drops, `zyme-library --pool`, `zyme-pool sync`) resolves through `ensure()` when it acts.
- **In the library:** right-click a folder in the sidebar for the shared menu's **Use as Pool**. The POOL section stays at the top, with the name of the folder it's on beneath it. That folder leaves FOLDERS, and the one the label left joins it as an ordinary folder. The library remembers the last folder it saw the Pool on (`"pool"` in `library.json`), so this works for a move made while it was closed too. Keep moves into the current Pool.
- **Tested:** the fallback, the checks on a new folder, the setting's absence round-tripping (3 tests in `zyme-pool`); the library swapping the folder lists and leaving the old cache alone (1 test). With scratch `HOME` and `XDG_CONFIG_HOME`: a sync into `~/Pool` from a local HTTP folder, then `zyme-pool use ~/Pictures/curated` (relative, with `..`), then a sync. It filled `curated/.sources/box/` and left every file in `~/Pool` byte-identical. A program holding `Pool::open()` pulled from the new folder on the pull after the move. A running library followed a `zyme-pool use` within a second (seen in a screenshot).
- **Gaps:** "Use as Pool" wasn't clicked by hand, because input can't be sent to the machine's session. The Desktop's Pool icon still reads "Pool", not the folder's name. Pictures fetched into an earlier Pool's cache are fetched again into the new one: each cache keeps its own record.

## 8. Connects to

- **promise:** its import is a blind pull from the Pool.
- **library:** shows the Pool and is where you curate it.
- **recursion-server:** the main source; the Pool replaces the sync client.
- **file-format:** what `derived_from` points at when a layer came from the Pool.
- **file-browser:** the Pool as a place in its sidebar.
