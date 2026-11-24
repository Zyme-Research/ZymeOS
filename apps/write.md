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

*Spawned from [252] (#433); built as [260] (#441), with find and replace, line numbers and word wrap in [261] (#442). Revises [113] (#174), which packaged mousepad; the author ruled on 16 November 2026 (`decisions-log.md`): Zyme builds its own.*

## 1. Purpose

**Plain text in the Zyme design:** notes, prompts and configs, in a window that feels like the rest of the OS rather than a restyled GTK app. Several files in one window as tabs. Not a code editor and not a word processor.

## 2. Decided

*16–17 November 2026 (#441, #442).*

- **A Zyme app like any other, `zyme-write`**, made with `zbuild new write`, on `zyme-app` and Slint's Qt backend through `zyme_app::init`, with the `@zyme` menu bar; ported with the rest. Glyph `Wr`.
- **Plain UTF-8 text only.** New, Open… (Files' picker), Save, Save as…, and files named on the command line (`zyme-write FILE…`).
- **Edit:** undo and redo, cut, copy, paste, select all. JetBrains Mono.
- **Tabs:** Ctrl + T new, Ctrl + W closes the tab, Ctrl + Tab cycles; a file already open goes to its tab; a changed tab is marked.
- **Unsaved changes** are asked about through `@zyme`'s close sheet, on closing a tab or the window, so it answers the shell's save prompt at Power off as Z and Promise do.
- **A file that isn't valid UTF-8, or is very large, is refused** with a plain message rather than opened wrongly.
- **No input or output folder:** it isn't in `io.json`.
- **Find (Ctrl + F) and Replace (Ctrl + H)** in a bar inside the window: find next and previous, replace and replace all; plain text, case-insensitive unless the bar's case switch is on. **Replace all is one undo step.**
- **Line numbers** in a gutter and **word wrap**, each switched from the View menu, both on by default and remembered between runs. Off, long lines scroll sideways; on, a wrapped line has one number.
- **The image's text editor** ([262], #443): in `zyme-desktop`'s depends and the start menu (`Wr`), and the session's default (`zyme-mimeapps.list`) for plain text, Markdown, JSON and TOML, so Files and the desktop open them in Write. mousepad, and the GTK theming shipped for it, left the image.

## 3. Leaning

*The executor's choices for #441, consistent with the codebase; open to change.*

- **The editing widget is Slint's own `TextInput`,** multi-line, in a `Flickable`, drawn in `@zyme`'s tokens (ink on the window's ground, selection inverted as `ZField`'s is), not the std-widgets `TextEdit`, which takes the platform style (Qt's, on Qt). `TextInput` brings the clipboard, select all and IME.
- **Undo is Write's, not the widget's** ([261], `src/history.rs`). The widget records only single inserts and removals, and a text set from outside wipes its history, so Replace all couldn't be one step on it. The page reports every edit as its whole text; the tab's history takes the one span that differs from the text before as an edit, and undo, redo, replace and replace all go to Rust (`act`) and hand the page its new text, the caret after what came back. Typing runs together as the widget's did (inserts one after another up to a new line; deletions one after another); typing over a selection is one step, not the widget's two. Up to 1000 steps a tab.
- **A page per tab, kept while the tab is open:** each tab's `TextInput` is made once and hidden when another tab shows, so every tab keeps its own caret and scroll (and Rust its undo). Rust keeps the files (`src/tabs.rs`, `src/doc.rs`) and the window's rows follow them by id, so a page is only replaced when its tab is. The menu bar's Edit items and the find bar reach the page shown through a command and a counter.
- **The find bar** sits under the text, above the status strip: FIND, its field, what it says (`3 of 12`, `No matches`, `Replaced 12`), the case switch `Aa`, ‹ and ›, and ×; Ctrl + H adds a REPLACE row with Replace and Replace all. It finds as it's typed (from the selection's start), Enter finds the next and Shift + Enter the one before, Enter in REPLACE replaces, Esc closes it and hands the keys back to the text; F3 and Shift + F3 (and the Edit menu) find again from anywhere. The match found is *selected*, so it shows inverted like any selection; the other matches aren't marked (the widget can't colour spans). Replace replaces the selection when it is a match, then selects the next; otherwise it only finds. Replace all hands the keys back to the text, so Ctrl + Z takes it back at once; in the bar's fields Ctrl + Z is the field's own. Matches don't overlap and are counted from the start (`src/find.rs`); case-insensitive compares each character's lower case, so `É` finds `é` but `ß` doesn't find `SS`.
- **The gutter** numbers each line once, in the text's font and size, muted, right-aligned, with a hairline at its edge; it's sized for at least three figures. Its rows sit in the text's `Flickable`, so they scroll with it, and hold still sideways (on the window's ground, so text scrolled sideways passes under). Rust keeps each tab's lines in a model (`src/lines.rs`), changing only the rows an edit touched (afresh past 256 lines at once). **With wrap on, each row is as tall as its line wraps to:** `TextInput` doesn't say where it wraps, so each row measures its line in a hidden `Text` of the same font, width and wrap, which the same backend lays out the same way. With the numbers off, the gutter's rows aren't made at all. *A row per line is a few items each, so a 1 MiB file of short lines is thousands of them: not measured on the reference machine yet.*
- **The View switches** are kept in Write's settings file, `write.json` beside `io.json` (`zyme_io::settings`), as `"view": { "numbers": true, "wrap": true }`, written as each is switched; a file that can't be read gives both on. The View menu shows each with ✓.
- **The size limit is 1 MiB.** Slint's `TextInput` lays the whole text out again on each edit, and the suite is built for modest hardware (`CONTEXT.md` §2, principle 10). Measured: not yet on the reference machine; raise it if a few MB edit smoothly.
- **Line endings are the file's:** a file whose every line ends in CRLF is edited with LF and written back with CRLF; any other (LF, or mixed) is edited as it is, so an untouched file saves byte for byte. A UTF-8 byte-order mark is kept the same way; a NUL counts as not text (binary files). The status strip says `UTF-8 · LF` or `· CRLF`.
- **The window, under the four tiers** (`core/app-feel.md` §3.7): the top bar has the WRITE mark, the menu bar's titles (**File**: New Ctrl + T, Open… Ctrl + O, Save Ctrl + S, Save as… Ctrl + Shift + S, Close tab Ctrl + W; **Edit**: Undo, Redo, Cut, Copy, Paste, Select all, Find… Ctrl + F, Replace… Ctrl + H, Find next F3, Find previous Shift + F3, Keys…; **View**: Line numbers, Word wrap; **Tabs**: Next, Previous; F10 opens it), the file's name (a dot while changed) and Save. Under it the tabs (the name, a dot while changed, ×; a middle-click closes one too; up to 180px each, sharing the width down to 96px each; past that the bar scrolls, the tab shown kept in view), then the gutter and the text with a 16px margin, then the find bar while it's open, then a strip with the status line and the encoding. **At its minimum** (0.3.0, `core/app-feel.md` §3.15, [303]): the window can't be made smaller than 371 × 199 (240 high with the find bar, 280 with REPLACE under it, 492 × 515 while the Keys sheet is up), the top bar, the find bar and the strip whole, the name and the status eliding; the text keeps 96 px and scrolls. The Keys sheet is `@zyme`'s and places itself by hand, so Write keeps room for it in a layout of its own, its height worked out from the row count and a line of its text. Write's test asks `zyme_app::testing::assert_fits_at_minimum` with one tab, fifteen, the find bar, REPLACE and each sheet. Known limit: trixie's Wayfire 0.9 does not yet hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- **Opening:** a blank untitled tab shown is taken over by the next file opened, as the first file from the command line takes the window's one tab. A path on the command line that doesn't exist yet opens empty and Save makes it. A file is one tab by its real path (`canonicalize`), so two names for it still meet in one tab.
- **Saving** writes in place; an untitled tab, or Save as…, asks through Files' save picker, offering `untitled.txt` (or the file itself). *The picker keeps its offered extension, so Save as… on a `.txt` offers only `.txt` names; another kind is renamed in Files.*
- **Closing:** a changed tab asks with the close sheet (UNSAVED TEXT, naming the file; `ZCloseSheet` takes a `heading` and `line` of its own since `zyme-app` 0.28.0). Closing the window asks about each changed tab in turn, shown as it's asked about: Save or Don't save closes it and asks about the next; Cancel stops, leaving the rest open; when none is left the window goes. A Save as that's cancelled keeps the tab and the window. The last tab closed leaves an untitled one: Ctrl + W never closes the window.
- Tab types a tab.

## 4. Open questions

- Should Write follow a file changed on disk while it's open?
- Remember the open tabs between runs?

## 5. Ideas

- Recent files in File.

## 6. Research

- mousepad (#184), which it replaced in [262]: the shape of a small editor with tabs.
- Slint's `TextEdit` (`std-widgets`), whose caret-following scroll the page's follows.

## 7. MVP

**Built 17 November 2026** (`crates/zyme-write/` 0.2.0, `zyme-app` 0.28.0; #441, #442):

- **Files:** open from the command line or Files' picker, edit, save and save as, line endings and byte-order mark kept; refused with a plain message when not UTF-8, binary or over 1 MiB.
- **Tabs:** new, close, cycle, choose; one tab per file; a changed tab marked in its tab, the top bar and the window title.
- **The close sheet** on a tab and on the window, tab by tab.
- **Find and replace** in the find bar; **undo** Write's own, Replace all one step; **line numbers** and **word wrap** from the View menu, remembered.
- **Tested** (`src/tests.rs`): byte-for-byte round trips (LF, CRLF, mixed, BOM, empty); refusals; open, edit, save and reopen through the window; the mark coming and going with the text; a path made by Save; tabs (several files, one already open, a blank tab taken over, cycling, closing); Ctrl + T, Ctrl + Tab and Ctrl + W reaching the window from the text; the close sheet on a tab (cancel, save, don't save) and on the window (each changed tab in turn, cancel, then gone); matching (case-blind and with the switch, beyond ASCII, a dot as a dot, no overlaps, next and previous round the ends); find, replace and replace all across a file; Replace all as one undo step, and redo; typing run together as the widget ran it; the find bar from the keys (Ctrl + F, typed, Enter, Shift + Enter, Esc, Ctrl + Z, Ctrl + Shift + Z, Ctrl + H); the gutter's lines following edits, a big paste and an undo; the View switches remembered between runs, keeping the rest of the file.
- **Gaps:** not in `zyme-desktop` yet ([262]); not driven by hand on the reference machine yet, so the wrapped gutter's heights on Qt and a large file's gutter cost aren't seen; other matches than the one found aren't marked.

## 8. Connects to

- **app-template:** made with `zbuild new write`, on `zyme-app`; its close sheet is `@zyme`'s `ZCloseSheet`.
- **files:** Open… and Save as… go through Files' picker (`zyme_app::pick_file`, `save_file`).
- **shell:** Power off and Restart ask every window to close; Write's close sheet answers as Z's and Promise's do (`core/shell.md`).
- **session:** the session's default for text, in [262].
