---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [app-template, files, shell, session]
updated: 2026-11-17
---

# Write

*Spawned from [252] (#433); built as [260] (#441). Revises [113] (#174), which packaged mousepad; the author ruled on 16 November 2026 (`decisions-log.md`): Zyme builds its own.*

## 1. Purpose

**Plain text in the Zyme design:** notes, prompts and configs, in a window that feels like the rest of the OS rather than a restyled GTK app. Several files in one window as tabs. Not a code editor and not a word processor.

## 2. Decided

*16–17 November 2026 (#441).*

- **A Zyme app like any other, `zyme-write`**, made with `zbuild new write`, on `zyme-app` and Slint's Qt backend through `zyme_app::init`, with the `@zyme` menu bar; ported with the rest. Glyph `Wr`.
- **Plain UTF-8 text only.** New, Open… (Files' picker), Save, Save as…, and files named on the command line (`zyme-write FILE…`).
- **Edit:** undo and redo, cut, copy, paste, select all. JetBrains Mono.
- **Tabs:** Ctrl + T new, Ctrl + W closes the tab, Ctrl + Tab cycles; a file already open goes to its tab; a changed tab is marked.
- **Unsaved changes** are asked about through `@zyme`'s close sheet, on closing a tab or the window, so it answers the shell's save prompt at Power off as Z and Promise do.
- **A file that isn't valid UTF-8, or is very large, is refused** with a plain message rather than opened wrongly.
- **No input or output folder:** it isn't in `io.json`.
- **Find and replace, a line-number gutter and a word-wrap toggle** follow in [261]; Write replaces mousepad (the menu, `zyme-desktop`'s depends, the session's default for text) in [262].

## 3. Leaning

*The executor's choices for #441, consistent with the codebase; open to change.*

- **The editing widget is Slint's own `TextInput`,** multi-line, in a `Flickable`, drawn in `@zyme`'s tokens (ink on the window's ground, selection inverted as `ZField`'s is), not the std-widgets `TextEdit`, which takes the platform style (Qt's, on Qt). `TextInput` brings undo and redo, the clipboard, select all and IME. *Enough for [261]: `set-selection-offsets` selects a find's match from Rust, and a gutter can sit in the same `Flickable` as the text, scrolling with it, a line per `font-metrics` line height while the text doesn't wrap. A gutter beside wrapped text would need where each line wraps, which `TextInput` doesn't say; a wrapped view may number only the first row of each line, or none.*
- **A page per tab, kept while the tab is open:** each tab's `TextInput` is made once and hidden when another tab shows, so every tab keeps its own undo, caret and scroll. Rust keeps the files (`src/tabs.rs`, `src/doc.rs`) and the window's rows follow them by id, so a page is only replaced when its tab is. The menu bar's Edit items reach the page shown through a command and a counter.
- **The size limit is 1 MiB.** Slint's `TextInput` lays the whole text out again on each edit, and the core runs on cheap hardware (§2.10). Measured: not yet on the reference machine; raise it if a few MB edit smoothly.
- **Line endings are the file's:** a file whose every line ends in CRLF is edited with LF and written back with CRLF; any other (LF, or mixed) is edited as it is, so an untouched file saves byte for byte. A UTF-8 byte-order mark is kept the same way; a NUL counts as not text (binary files). The status strip says `UTF-8 · LF` or `· CRLF`.
- **The window, under the four tiers** (`core/app-feel.md` §3.7): the top bar has the WRITE mark, the menu bar's titles (**File**: New Ctrl + T, Open… Ctrl + O, Save Ctrl + S, Save as… Ctrl + Shift + S, Close tab Ctrl + W; **Edit**: Undo, Redo, Cut, Copy, Paste, Select all, Keys…; **Tabs**: Next, Previous; F10 opens it), the file's name (a dot while changed) and Save. Under it the tabs (the name, a dot while changed, ×; a middle-click closes one too; up to 180px each, sharing the width beyond that), then the text with a 16px margin, no wrap, then a strip with the status line and the encoding.
- **Opening:** a blank untitled tab shown is taken over by the next file opened, as the first file from the command line takes the window's one tab. A path on the command line that doesn't exist yet opens empty and Save makes it. A file is one tab by its real path (`canonicalize`), so two names for it still meet in one tab.
- **Saving** writes in place; an untitled tab, or Save as…, asks through Files' save picker, offering `untitled.txt` (or the file itself). *The picker keeps its offered extension, so Save as… on a `.txt` offers only `.txt` names; another kind is renamed in Files.*
- **Closing:** a changed tab asks with the close sheet (UNSAVED TEXT, naming the file; `ZCloseSheet` takes a `heading` and `line` of its own since `zyme-app` 0.28.0). Closing the window asks about each changed tab in turn, shown as it's asked about: Save or Don't save closes it and asks about the next; Cancel stops, leaving the rest open; when none is left the window goes. A Save as that's cancelled keeps the tab and the window. The last tab closed leaves an untitled one: Ctrl + W never closes the window.
- **No wrap** until [261]'s toggle; Tab types a tab.

## 4. Open questions

- Should Write follow a file changed on disk while it's open?
- Remember the open tabs between runs?

## 5. Ideas

- Recent files in File.

## 6. Research

- mousepad (#184), which it replaces: the shape of a small editor with tabs.
- Slint's `TextEdit` (`std-widgets`), whose caret-following scroll the page's follows.

## 7. MVP

**Built 17 November 2026** (`crates/zyme-write/` 0.1.0, `zyme-app` 0.28.0; #441):

- **Files:** open from the command line or Files' picker, edit, save and save as, line endings and byte-order mark kept; refused with a plain message when not UTF-8, binary or over 1 MiB.
- **Tabs:** new, close, cycle, choose; one tab per file; a changed tab marked in its tab, the top bar and the window title.
- **The close sheet** on a tab and on the window, tab by tab.
- **Tested** (`src/tests.rs`): byte-for-byte round trips (LF, CRLF, mixed, BOM, empty); refusals; open, edit, save and reopen through the window; the mark coming and going with the text; a path made by Save; tabs (several files, one already open, a blank tab taken over, cycling, closing); Ctrl + T, Ctrl + Tab and Ctrl + W reaching the window from the text; the close sheet on a tab (cancel, save, don't save) and on the window (each changed tab in turn, cancel, then gone).
- **Gaps:** not in `zyme-desktop` yet ([262]); no find, gutter or wrap ([261]); not driven by hand on the reference machine yet.

## 8. Connects to

- **app-template:** made with `zbuild new write`, on `zyme-app`; its close sheet is `@zyme`'s `ZCloseSheet`.
- **files:** Open… and Save as… go through Files' picker (`zyme_app::pick_file`, `save_file`).
- **shell:** Power off and Restart ask every window to close; Write's close sheet answers as Z's and Promise's do (`core/shell.md`).
- **session:** the session's default for text, in [262].
