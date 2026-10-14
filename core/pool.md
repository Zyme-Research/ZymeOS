---
type: core
status: building
priority: P1
platforms: linux, mac, windows
connects: [promise, library, recursion-server, file-format, file-browser]
updated: 2026-10-14
---

# The Pool

## 1. Purpose

One folder, always present, that every random pull in Zyme comes from. Apps never talk to a server: they draw from the Pool, which is local, so every pull is instant and works offline. A manager keeps the Pool stocked by fetching from servers in batches up to a size you choose, and you can add your own material by hand or turn the servers off entirely. The Pool is where routing and curation happen: what comes in, from where, how much, and what's thrown out. *It's the "local pool" the sync client was going to fill (`CONTEXT.md` §6, Phase 6), made the centre of the system instead of an afterthought.*

## 2. Decided

*14 October 2026.*

- **The Pool is a key folder that always exists.** It's part of the OS, not of any one app.
- **Every app's random pull comes from the Pool by default**, never straight from a server. *Pulls are instant and offline; network trouble is the manager's problem, never the app's.*
- **Servers fill it in batches, as a cache whose size you set.**
- **You can add your own material by hand, and choose not to pull from any server.** A Pool with no servers is a plain folder of your things.
- **There's a manager**, and routing and curation are its job.
- **`~/Pool`, visible in the home folder.** `~/Pool/` itself and any folders you make in it are **yours**: the manager never deletes or moves anything there. Server images live in **`~/Pool/.sources/<source>/`**, the cache, which only the manager fills and empties. *You're meant to drop things into it, so it sits where you'd look. And the one rule that makes a cache safe beside your own files: eviction can only touch what the manager fetched.*
- **A layer pulled from the cache points at the server, not the Pool.** Its `derived_from` is the image's server URL or ID; a path is used only for your own material. *Lineage then survives the cache turning over.*
- **Pulling uses nothing up.** An image stays in the Pool after it's pulled, and a session gets no repeats until it has seen everything once.
- **Browsing and curating happen in the library**, where the Pool is always in the sidebar. The manager app is settings only: sources, the cap, how full it is, the last sync, "sync now". *One tool per job: the library already shows a folder as a grid.*

## 3. Leaning

Each **[suggested]** below is a default to accept, reject or argue with.

**Where and what shape**

- **[suggested] Files only: PNG, JPEG and WebP** for the MVP. `.zyme` and `.zb` can join later.
- **Everything in `~/Pool` counts for now**, subfolders included, and the cache with it; other hidden files and folders are skipped. *The simplest rule until there's a reason to turn parts off (§4).*

**Pulling**

- **[suggested] A shared crate, `zyme-pool`, reads the folder directly:** `pull(n)` returns paths. No daemon to talk to, no socket. *Same idea as the library: the files are the truth, and any app can pull even if the manager isn't running.*
- **[suggested] A pull is uniform random across everything enabled**, with a per-source weight added only when there's a need.

**Filling (the manager)**

- **[suggested] A source is an HTTP folder**: `index.json` or a plain directory listing, the protocol Zyme Draw already uses. *It's what the public repository server needs to be (`CONTEXT.md` §4.7), and any web server can serve one.*
- **[suggested] The cap is a size on disk** (say 2 GB by default), per source or overall. *Disk is what you actually run out of.*
- **[suggested] When full, the oldest fetched image goes first.** *The Pool keeps turning over, which answers the "firehose" caution (`CONTEXT.md` §4.7) with a fixed size, and the "recursion converges" one by bringing in fresh material.*
- **[suggested] A sync runs on a timer and on demand.** `zyme-pool sync` as a command; on Linux a systemd user timer runs it, in the contained world the host does.

**Curation**

- **[suggested] Keep:** moving a cached image into your part of the Pool keeps it for good. *Curating is just moving a file.*
- **[suggested] Reject:** deleting a cached image adds its hash to a reject list, so the manager won't fetch it again.
- **[suggested] Provenance lives in the cache**, in a small `.zyme-pool.json` per source folder: each file's source URL, its server ID and when it was fetched. *That's where `zyme-pool` finds the URL a pulled layer's `derived_from` needs, and a kept image takes its entry with it.*

## 4. Open questions

- **What the library does with a URL in `derived_from`.** It shows it as text today (a dead end); it could fetch a thumbnail, or find the image if it's still in the cache.
- **One Pool or several?** Could a piece of work use a named pool ("only scans", "only this week's server output") instead of the whole thing?
- **Does an app choose a part of the Pool?** For example, Promise pulling only from your own material for one piece.
- **Subfolders of yours:** they all count for now (§3). Should you be able to turn some off?
- **Private pairing** with the recursion server over Tailscale: a source with credentials. Where those live.
- **macOS and Windows:** where `~/Pool` lives, and who runs the sync when the contained world isn't open.

## 5. Ideas

- **Consuming pulls:** an app can take an image out of the Pool once it's used, so material is spent like a deck.
- **Scans land in the Pool.** Scanning goes straight into your part, which is where fresh entropy comes from.
- **A Pool diet:** caps per source, so the server can't drown out your scans.
- **Sharing:** someone else's Pool as a source.

## 6. Research

- **Zyme Draw's image source** (`backend/image-source.js`): local folder or HTTP folder, `index.json` or directory listing, a 30-second listing cache, stale listing reused when the server is down.
- **The recursion server's own pool and ingestion portal** (`CONTEXT.md` §3): the server side of the same idea.
- **Steam's download cache, Syncthing:** background batch fetching to a local folder.

## 7. MVP

Built in stages, each useful on its own:

1. **The folder and the pull.** `~/Pool` exists (made by the session and by `zyme-pool` if missing). The `zyme-pool` crate's `pull(n)` returns random images from it, with no repeats per session. Promise imports through it. No server yet: you fill the Pool by hand.
2. **The manager, from the command line.** `zyme-pool sync` fetches from HTTP folder sources into `.sources/`, keeps under the cap, evicts the oldest first and keeps provenance. Sources and the cap live in `~/.config/zyme/pool.json`. A systemd user timer runs it on Linux.
3. **Curation.** Keep and reject; the Pool always in the library's sidebar.
4. **The manager app.** The settings window in the desktop language.
5. **Private pairing** with the recursion server (Phase 6).

Stage 1 is a day; stages 2 and 3 come before Promise ships; 4 and 5 can wait.

**Stage 1 built 14 October 2026** (`crates/zyme-pool/`). `zyme_pool::ensure()` makes `~/Pool`, and `zyme-session` calls it at login. `Pool::open()` then `pull()` gives a random image as a `Pull` with its path and the `derived_from` a layer should record (the path, until stage 2 gives cached images their server URL). The folder is read on every pull, so anything dropped in is in the next one. A session sees every image once per round, and a new round never starts on the image the last one ended on. Gaps: no app pulls through it yet (Promise will be the first); the Pool isn't yet a place in Files or the library's sidebar.

## 8. Connects to

- **promise:** its import is a blind pull from the Pool.
- **library:** shows the Pool and is where you curate it.
- **recursion-server:** the main source; the Pool replaces the sync client.
- **file-format:** what `derived_from` points at when a layer came from the Pool.
- **file-browser:** the Pool as a place in its sidebar.
