# Terminal

Terminal is a command line in the desktop's look: Zyme's own terminal, in greys, where red is kept for errors. It follows the theme you pick in Settings, as every Zyme app does.

## Starting

Open **Terminal** from the start menu, press `Super + T`, or run `zyme-terminal` from another terminal. It opens your shell (bash) in your home folder. `zyme-terminal -e COMMAND` runs a command in a new window instead, which closes when it ends.

## Command-line tools

Zyme OS comes with a set of command-line tools:

- **Making images:** `ffmpeg`, ImageMagick (`magick`), `exiftool`, `pngquant` and libvips' tools (`vips`).
- **A nicer terminal:** `z` jumps to a folder by a word of its name, `btop` shows what is running, `fzf` finds things, `rg` searches text in files, `fd` finds files, `bat` shows a file with colour, and `jq` reads JSON.
- **Fetching:** `yt-dlp`, `gallery-dl`, `rsync`, `git` and `curl`.

Every Zyme app can be started from here too, by its command: `zyme-z`, `zyme-files`, `zyme-write` and the rest.

## Selecting, copying and pasting

Drag across text to select it; double-click selects a word. `Ctrl + Shift + C` copies the selection, `Ctrl + Shift + V` (or `Shift + Insert`) pastes. When a program reads the mouse itself (vim with the mouse on, btop), hold `Shift` to select instead.

## Keys

- `Ctrl + Shift + C` copies, `Ctrl + Shift + V` pastes.
- `Ctrl + Shift + N` opens another Terminal window.
- `Ctrl + =` and `Ctrl + -` make the text larger and smaller; `Ctrl + 0` resets it.
- The mouse wheel, or `Shift + Page Up` and `Shift + Page Down`, scroll back through what came before. Typing goes back to the bottom.
- `Ctrl + R` searches the commands you ran before, `Ctrl + T` finds a file, `Alt + C` goes to a folder.
