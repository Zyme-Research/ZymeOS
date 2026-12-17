---
type: app
status: building
priority: unranked
constraint: other
platforms: linux, mac, windows
connects: [app-template, title-bar, distro, settings, shell]
updated: 2026-11-19
---

# Terminal

*Issue [316] (#556), 19 November 2026: Zyme's own terminal replaces Debian's foot (`decisions-log.md`, 2026-11-19).*

## 1. Purpose

A command line in the desktop language: the person's shell in a window that is a Zyme app like the others, themed live, with the Slint title bar ([317], `core/title-bar.md`), the same on macOS and Windows. Until [316] the terminal was foot with Zyme's colours (`build/meta/zyme-terminal/`), the main foreign window left in the image.

## 2. Decided

*From the issue's spec (#556).*

- **`zyme-terminal` is a Slint app crate** (`crates/zyme-terminal/`, started with `build/zbuild new terminal`), linking `zyme-app` and running on Slint's Qt backend through `zyme_app::init`. It took over foot's package name, app id, start-menu entry (Terminal, glyph `Te`, in `System;TerminalEmulator;`) and the Super+T bind (`command_terminal = zyme-terminal` in `zyme-session`'s base `wayfire.ini`; it ran bare `foot` before). `build/meta/zyme-terminal/` (foot) is gone, and `zyme-desktop` no longer pulls foot in.
- **The emulation is `alacritty_terminal`** 0.26 (Apache-2.0, without its `serde` feature): escape codes, the cell grid, 10,000 lines of history, the PTY and the thread that reads it. It passed `cargo deny check bans licenses sources` with `deny.toml` unchanged. The shell is the person's own (`$SHELL`, else the password database), started as foot started it (not a login shell).
- **The colours are the theme's:** the default ground and ink are `Theme.ground` and `Theme.ink`, followed live, and an unset background paints nothing, so a see-through window stays see-through; the 16 ANSI colours are foot.ini's greys, with red (and bright red) the alarm, `#a9ff00`. 256 colours (xterm's cube and grey ramp) and truecolor as programs ask; a program's own palette changes (OSC 4, 10, 11) are kept, and asked colours (vim asks the ground's) are answered with the theme's. The selection and a block cursor invert like a Zyme text field: ground on ink.
- **The type is foot's:** JetBrains Mono at 14 px (foot's 10.5 pt at 96 dpi), the regular face embedded by `zyme-app`, bold and italic from `fonts-jetbrains-mono` (a dependency). 12 px padding, opening at 100 × 30 cells. A cell is a digit's advance, measured as the width of 1010 digits less 10, over 1000: a `Text`'s preferred width carries about a pixel more than its glyphs' advances, and measured from ten digits alone that put the cell 8.5 px wide at 14 px for text drawn 8.4 px apart, so the cursor drifted a cell right of the text by column 100 ([557]). Measured this way the cell is within 0.001 px of 0.6 em at 8–40 px.
- **First version handles:** 256 colours and truecolor, the alternate screen, mouse reporting (X10, normal, button and any-motion; SGR and UTF-8 encodings), resizing (the emulator reflows, the program gets SIGWINCH), scrollback with the wheel (three lines a notch; on the alternate screen the wheel sends arrow keys, as xterm's alternate scroll), mouse selection (drag, double-click a word; Shift held when the program reads the mouse), Ctrl+Shift+C / Ctrl+Shift+V (and Shift+Insert), bracketed paste.
- **Not in the first version:** tabs, splits, ligatures, images (sixel, kitty), a settings page.

## 3. Leaning

*The executor's choices for #556, consistent with the codebase; open to change.*

- **The grid is drawn as Slint elements, one row of runs a line** (`src/screen.rs`, `ui/app.slint`): neighbouring cells with one look are one `Text` on a `Rectangle` for its background, placed at its column; blank stretches with no background are no element at all. Rust keeps the lines as last drawn and sets only the model rows that changed. A character JetBrains Mono hasn't got (braille, CJK, emoji) is a run of its own, so a fallback font's advance can't push the rest of the line out of its columns. The numbers are in §6; painting the grid into an image is the next step if a booted session lags.
- **Keys are xterm's** (`TERM=xterm-256color`, which every Debian has, `COLORTERM=truecolor`): cursor keys `CSI`/`SS3` by the program's mode with xterm's modifier parameter, F1–F12, Home, End, Insert, Delete, Page Up and Down, Backspace as DEL (Ctrl+Backspace as BS), Shift+Tab as `CSI Z`, Ctrl with letters and xterm's punctuation as control characters, Alt as a leading Escape. Super's combos are the session's and send nothing. The kitty keyboard protocol is off.
- **The terminal's own keys:** Ctrl+Shift+C, Ctrl+Shift+V, Shift+Insert, Shift+Page Up / Down, Ctrl+Shift+N (another window), Ctrl+= / Ctrl+- / Ctrl+0 (type larger, smaller, as it was), the ones foot had and the docs promised.
- **The cursor is a block, not blinking,** as foot's was; a program can ask for a bar or an underline (vim's insert mode does). Without the keyboard it is a box. *Known gap:* Slint gives an app no window-activation state, so the box shows only when the grid has lost the keyboard inside the window, not when another window has it.
- **The clipboard goes through a `TextInput` nobody sees** (`copy-text`, `paste-text` in `ui/app.slint`): Slint's only public way to the platform clipboard, the same on every backend.
- **The window closes when the shell ends,** as foot's did.
- **`--bench` and `--screenshot FILE [--after SECONDS]`** (`src/bench.rs`), as Z's `--bench` and Gallery's `--screenshot`: run where no one sits at the window (`QT_QPA_PLATFORM=offscreen` needs no display), so the numbers below can be taken in the VM and on the reference machine. `ZYME_PERF=1` prints each redraw's time. `-e COMMAND [ARGS…]` runs a command instead of the shell.

## 4. Open questions

- [open] Painting the grid into an image instead of elements, if a booted session (the VM, the Surface) lags in btop or under a flood (§6): a glyph cache on the CPU, handed to Slint as one image, as Z's canvas is.
- [open] Input methods (compose, CJK): the grid's `FocusScope` takes key text only, with no preedit.
- [open] The 16 greys are dark-ground colours; on a light theme (Custom) several are pale on the ground. A palette that follows the ground's lightness, as `Theme.ink` does, would fix it.
- [open] Focus reporting (`CSI ?1004`), the bell, hyperlinks (OSC 8), selecting by line (triple-click), scrolling while a selection is dragged past the edge.

## 5. Ideas

- [idea] Open a terminal at Files' current folder (`zyme-terminal --dir`).

## 6. Research

**Drawing the grid** (the issue's measurement). On the build host (Ryzen 9 3900X, Arch, Qt 6, release build, `QT_QPA_PLATFORM=offscreen`, 100 × 30 cells, `zyme-terminal --bench`, two runs agreeing within a few per cent). "Rows to model" is the Rust side: the screen read from the emulator, compared with what was drawn, the changed rows set; "paint" is Qt painting the whole window (`take_snapshot`, `QWidget::grab`), the cost of a full-screen redraw.

| What | Rows to model, p50 | Paint, p50 / p95 |
|---|---|---|
| Blank screen | 0.22 ms | 2.5 / 2.6 ms |
| Full screen, a colour a line (a log, `ls`: 30 runs) | 0.23 ms | 15.0 / 16.0 ms |
| Full screen, a colour a cell (worst case: 3,000 runs) | 0.65 ms | 133 / 136 ms |
| btop (`--screenshot`, about 670 runs) | — | 20 ms |
| nvim on a Rust file (about 140 runs) | — | 6–11 ms |
| less on a Markdown file (25 runs) | — | 10 ms |

The flood: `cat` of 100,000 lines (9.4 MB, a colour every fourth line) took 170–200 ms, about 50 MB/s, in 50–60 redraws (the PTY thread coalesces wakes into one redraw at a time), each 1.1 ms p50 and under 6 ms at worst on the Rust side. So a flood never waits on drawing; what costs is Qt's text painting, about 40 µs an element and 4 µs a glyph, which is why runs are joined and blanks dropped. A colour a cell is the case elements can't carry at 60 fps; nothing seen so far draws that.

**Seen on the build host** (Hyprland, not Wayfire, so not the session; screenshots with `--screenshot`, offscreen and once on Wayland): bash's output with colours, bold, inverse, underline, truecolor and 256-colour backgrounds; `ls --color`; box drawing, braille and wide CJK characters in their columns; btop's full screen (graphs, boxes, colours); nvim with a truecolor theme on the alternate screen, its status line and line numbers; less with its prompt in reverse video; on Wayland the window opened at 100 × 30 and, once Hyprland tiled it, the shell saw 145 × 34 (`tput`). Through the window in tests (Slint's testing backend, a real PTY): typing reaches the program and Ctrl+C interrupts it, a drag selects and Ctrl+Shift+C copies exactly the cells, the wheel scrolls back three lines a notch. Not seen: anything typed by hand, mouse reporting in a live program, a live resize by dragging.

**Owed, not seen in a booted session** (`zvm`): the start menu's Terminal opening this terminal with the Slint bar (switch on) and with Wayfire's (switch off); bash, vim, btop and less used by hand as above; no visible lag in btop or a fast `cat` of a large file (`zyme-terminal --bench` in the guest gives the VM's row of the table); Super+T; the theme changed in Settings repainting an open terminal.

## 7. MVP

What [316] built is the MVP: §2 and §3. Tested headless (`cargo test -p zyme-terminal`): keys to bytes, the colours, the grid to runs (styles, wide and fallback characters, the cursor, the alternate screen, the history, the selection and its text), mouse reports and the wheel, the grid's fit and a point's cell, a real PTY round trip (output, colours, input, resize, exit), the window's minimum, and through the window: typing, Ctrl+C, selecting, copying, the wheel.

## 8. Connects to

`crates/zyme-terminal/` (the app), `core/title-bar.md` (its bar), `core/distro.md` (the image, the session's binds), `crates/zyme-settings/src/title_bars.rs` (Wayfire's bar off for it), `build/meta/zyme-tools/` (the shell set-up it reads through `~/.bashrc`).
