---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [app-template, shell, files, z, promise]
updated: 2026-11-18
---

# Docs

*Spawned from [253] (#434); built as [263] (#444). The author ruled on 16 November 2026 (`decisions-log.md`): documentation is opened from the thing itself. Borrowed from TouchDesigner's right-click ▸ operator snippets.*

## 1. Purpose

**Documentation for people, opened from the thing itself.** An offline reader for the pages each package ships: what an app is for, how to start it, its keys. The right-click "Show documentation" item opens it at a thing's own page: on the start menu and the desktop's pieces since [264], Z's and Promise's tools since [265], Zyme's kinds of file in Files and on the desktop since [266], and every other folder, opening the file manager's page, since [297].

## 2. Decided

*16–17 November 2026 (#434, #444).*

- **A Zyme app like any other, `zyme-docs`**, made with `zbuild new docs`, on `zyme-app` and Slint's Qt backend through `zyme_app::init`. Glyph `Do`. In `zyme-desktop` and the start menu. Works offline.
- **The window:** the entries on the left, grouped by app, the page on the right.
- **An entry is a Markdown file a package installs at `/usr/share/zyme/docs/<group>/<entry>.md`**, written by hand for people. These are not the piece files, which are design records. Its first heading is its title; `<group>/index.md` is the group's own page.
- **Entry ids are `<group>/<entry>`**, and `<group>` alone means `<group>/index`. A group is usually an app's slug, but needn't be: `shell` ([264]) and `files` ([266]) are groups too. Each part is lowercase letters, digits, `-` and `_`; a trailing `.md` is dropped.
- **`zyme-docs <id>` opens at that entry**; with no id, at Docs' own page (`docs/index`); an unknown one opens the list and says the entry wasn't found.
- **The subset shown:** headings, paragraphs, lists, bold, italic, inline code, code blocks, links between entries and pictures.
- **`zyme_app::docs`** is the API for other apps: `show(id)` starts `zyme-docs <id>`, `exists(id)` says whether there is such an entry (a few file checks), `find(id)` gives its file, `normalize(id)` checks an id, `roots()` and `entries_in(roots)` list what's installed.
- **Every app in the start menu ships an `index.md`**, and Docs one of its own.
- **The item is "Show documentation" everywhere**, from `@zyme` ([264]): an existing right-click menu ends with `ZDocs.line, ZDocs.item` (last, under a line) and its `chosen` takes `ZDocs.id`; a thing with no menu gets `ZDocsMenu`, a ZMenu holding that one item (`open(entry, x, y)`, `show(entry)`, which the app hands to `zyme_app::docs::show`). Offer it only where `exists(entry)`.

## 3. Leaning

*The executor's choices for #444, consistent with the codebase; open to change.*

- **Rendering:** pulldown-cmark (already in the tree through Slint's `StyledText`, `default-features = false`) cuts a page into blocks (`src/page.rs`): headings, code blocks and a picture alone in its paragraph are blocks of their own, and every paragraph or list is handed as its own Markdown to Slint's `StyledText`, which draws bold, italic, inline code, lists and links. Markdown `StyledText` can't take (a table, a quote, a picture mid-sentence) is shown as plain text rather than lost. A test reads every shipped page and fails if one would fall back.
- **Links name entries**, as `zyme-docs` does: `[Files](files)`, `[Z's brushes](z/brush)`. A link to the web goes nowhere: Docs works offline. A test checks every shipped link names an entry that's there.
- **Pictures** sit beside the page in its group's folder, written by a path relative to it (`![The canvas](canvas.png)`), drawn at their own size or narrower to fit.
- **Where pages are found:** `$XDG_DATA_HOME/zyme/docs`, then `zyme/docs` under each of `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share`), the first holding an id winning. Debug builds look in the source tree first, as `zyme_io::installed` finds `.desktop` files, so tests and `cargo run` need nothing installed.
- **In source**, a crate keeps its pages in `docs/`, laid out as they install (`crates/zyme-z/docs/z/index.md`), shipped by a cargo-deb asset line per group (`["docs/z/*", "usr/share/zyme/docs/z/", "644"]`); a `build/meta` package keeps them at their installed path (`build/meta/zyme-terminal/usr/share/zyme/docs/terminal/index.md`).
- **One window per call.** On Wayland an app can't bring its own window forward without the compositor's say-so, so handing an entry to a Docs window behind others would look like nothing happened, and std has no local socket on every platform. Opening a second window is cheap and always seen.
- **The list:** each group under its own page's title (in capitals, opening that page; a group with no `index.md` has a heading that opens nothing), its other entries under it by title; groups in their titles' order. **FIND** narrows it to entries whose title or id holds what's typed, ignoring case. `Ctrl + F` puts the caret there.

## 4. Open questions

- Should a Docs window already open take the entry instead, once the shell can bring a window forward (it knows the windows through Wayfire's IPC)?
- Back and forward between pages followed by link?

## 5. Ideas

- Search inside pages, not only their titles.

## 6. Research

- TouchDesigner's operator snippets: an example opened from the operator itself, by right-click.
- Slint's `StyledText` (1.18): CommonMark without headings or pictures, drawn by the Qt backend through its shared text layout.

## 7. MVP

**Built 17 November 2026** (`crates/zyme-docs/` 0.1.0, `zyme-app` 0.29.0; #444):

- **The window:** the list grouped by app with FIND, the page beside it, links followed, a line when an entry isn't there. **At its minimum** (0.2.0, `core/app-feel.md` §3.15, [303]): the window can't be made smaller than 480 × 240, from its layout (the 480 × 320 set by hand is gone): the list is 240 px wide and the page keeps 240 × 240, both scrolling, the page's text wrapping to the width it has. Docs' test asks `zyme_app::testing::assert_fits_at_minimum` with no entries, with an entry that isn't there and with every shipped page open. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **The pages:** Brush Designer, Docs, Files, Hello, Install Zyme OS, Look, Matte, Nodes, Promise, Settings, Shotgun, Terminal, Viz, Write and Z. **Command line** (`shell/command-line`, [275]) is the system's page for the terminal: the three ways to chain tools (Files and the apps' settings, Nodes, the terminal), `zyme-io`, each tool's `--run` line and two worked examples, linked from the desktop's page. An app whose flags are for people (Matte, Shotgun, Look) lists them under **From the command line** on its own page; flags that are plumbing between apps (`zyme-files --pick`, `zyme-look --order`, Settings') aren't listed.
- **Tested** (`src/tests.rs`, `zyme-app`'s `docs`): ids (a group alone, `.md` dropped, nothing that climbs out); a page cut into blocks and its title; entries found in two roots, the first winning, grouped and filtered; opening at an entry, following a link, a web link going nowhere; an unknown entry and a path that climbs out opening the list with the line; every app with a start-menu `.desktop` having a page; every shipped page read whole, its links all there.
- **Gaps:** not yet seen on the reference machine or a booted image; cargo-deb's handling of the `docs/<group>/*` asset lines not yet seen in a `zbuild` run.

## 8. Connects to

- **app-template:** made with `zbuild new docs`; `zyme_app::docs` is how other apps open it.
- **shell:** "Show documentation" on the start menu's apps and the desktop's pieces, entries under `shell/` (built, [264], `core/shell.md`).
- **z, promise:** "Show documentation" on their toolbar tools, entries `z/<tool>` and `promise/<tool>` ([265]).
- **files:** "Show documentation" on Zyme's kinds of file in Files and on the desktop, entries `files/piece`, `files/board`, `files/brush`, `files/input-output-folders` and `files/cutout-library` ([266]), and `files/file-manager` for any other folder ([297]).
