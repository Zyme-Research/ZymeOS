# Terminal

Terminal is a command line in the desktop's look: the foot terminal, in greys, where red is kept for errors.

## Starting

Open **Terminal** from the start menu, press `Super + T`, or run `zyme-terminal` from another terminal. It opens a bash shell in your home folder.

If you keep your own foot settings in `~/.config/foot/foot.ini`, Terminal uses those instead of Zyme's.

## Command-line tools

Zyme OS comes with a set of command-line tools:

- **Making images:** `ffmpeg`, ImageMagick (`magick`), `exiftool`, `pngquant` and libvips' tools (`vips`).
- **A nicer terminal:** `z` jumps to a folder by a word of its name, `btop` shows what is running, `fzf` finds things, `rg` searches text in files, `fd` finds files, `bat` shows a file with colour, and `jq` reads JSON.
- **Fetching:** `yt-dlp`, `gallery-dl`, `rsync`, `git` and `curl`.

Every Zyme app can be started from here too, by its command: `zyme-z`, `zyme-files`, `zyme-write` and the rest.

## Keys

- `Ctrl + Shift + C` copies, `Ctrl + Shift + V` pastes.
- `Ctrl + Shift + N` opens another Terminal window.
- `Ctrl + +` and `Ctrl + -` make the text larger and smaller; `Ctrl + 0` resets it.
- `Shift + Page Up` and `Shift + Page Down` scroll back.
- `Ctrl + R` searches the commands you ran before, `Ctrl + T` finds a file, `Alt + C` goes to a folder.
