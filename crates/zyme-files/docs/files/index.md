# Files

Files is where you find, open and organise your files. In your own folders it is a picture browser too: a grid of pictures you can scale, tags, where a picture came from, and pulling new pictures from the image server. Every Zyme app uses it to open and save files.

## Starting

Open **Files** from the start menu, or run `zyme-files`. Give it a folder, `zyme-files FOLDER`, to open there; `zyme-files --trash` opens the trash.

You see the places down the left (`Zyme`, Home, Desktop and the others, drives, tags), the path along the top and the folder's files in the middle.

## Using it

- **Open** a file with a double-click or `Enter`. Pictures open in [Look](look), stepping through the folder in this order; a `.zyme` piece opens in [Z](z), a board in [Viz](viz); text opens in [Write](write).
- **Look quickly:** `Space` shows a picture large over the pane; `Left` and `Right` step, `Space` or `Esc` closes it.
- **The grid** scales with the SIZE slider. The open, folder and save dialogs have it too: they start at the size you set in Files, and a size you set in one lasts only until it closes.
- **The inspector** (`I`) shows the selection's tags, where a picture came from, and a picture's metadata. With nothing selected, it can **pull** a number of random pictures from the server into the folder.
- **Tags:** a tag in the sidebar shows its pictures from every folder.
- **Tag with a key:** right-click a tag in the sidebar, choose **Set key…** and press a number, `1` to `9` or `0`. The number shows beside the tag. Press it to put that tag on the selected pictures, or with nothing selected on the picture under the pointer, or on the one shown large; press it again to take the tag off. If some selected pictures have the tag already, the key adds it to the others; if all of them have it, the key takes it off. Giving a number to a second tag moves it there. **Clear key** takes it away. The keys are the same in every folder, and they don't work in the trash, in the open and save dialogs, or while you're typing.
- **Input and output:** folders marked `in` or `out` feed or receive some app's pictures ([more](files/input-output-folders)); **Use as input for** and **Use as output for** in the right-click menu change that.
- **Move and copy** by dragging onto a folder, a place or a step of the path; hold `Ctrl` to copy instead.
- **Zyme's own kinds of file:** right-click one and choose **Show documentation** to read about it: a [piece](files/piece), a [board](files/board), a [brush](files/brush), a folder that is some app's [input or output](files/input-output-folders), and a [cutout library](files/cutout-library).
- **Folders:** right-click any other folder, or empty space in one, and choose **Show documentation** to read about [the file manager](files/file-manager): moving around, the sidebar, list and grid, new folder, rename, copy, move, trash.
- **Drives** plugged in show under DRIVES, with Eject.
- Right-click an item or empty space for the menu: new folder, rename, copy, cut, paste, move to trash.

## Keys

- `Enter` opens; `Backspace` or `Alt + Up` goes up a folder.
- `Alt + Left` and `Alt + Right` go back and forward.
- Arrows, `Page Up`, `Page Down`, `Home` and `End` move; with `Shift` they select.
- `Space` shows the picture large.
- `I` shows or hides the inspector.
- `F2` renames, `Ctrl + Shift + N` makes a new folder.
- `Ctrl + C`, `Ctrl + X` and `Ctrl + V` copy, cut and paste.
- `Delete` moves to the trash.
- `Ctrl + A` selects all; `Ctrl + F` filters the folder.
- `Ctrl + 1` shows a list, `Ctrl + 2` the grid.
- `Ctrl + H` shows or hides hidden files.
- `F3` splits the window in two panes; `Tab` switches between them.
- `F5` refreshes.
- `1` to `9` and `0` put a tag on, or take it off: each number is the tag it's set on in the sidebar.
- `?` shows every key, and which tag each number is on.
