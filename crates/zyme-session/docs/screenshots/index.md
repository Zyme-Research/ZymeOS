# Screenshots

A picture of the whole screen, every display at once, or of just the part you drag out, saved and on the clipboard in one press.

## Taking one

- `Print` takes one.
- `Super + Shift + S` takes one too, for a keyboard without a `Print` key.
- In a [Terminal](terminal), `zyme-screenshot` takes one and prints where it went.

Nothing pops up: the shot is simply there.

## Just an area

- `Shift + Print` lets you drag out a rectangle with the pointer, and only that is taken.
- `Super + Shift + A` does the same, for a keyboard without a `Print` key.
- In a [Terminal](terminal), `zyme-screenshot --area` does it too.

Press `Esc`, or right-click, while dragging to change your mind: nothing is saved or copied.

## Where it goes

- Each shot is saved in **Screenshots** in your home folder, made the first time, as a PNG named for when it was taken: `screenshot_20261207_143005.png` is 7 December 2026 at 14:30:05. Open it from [Files](files).
- It's on the clipboard too, so `Ctrl + V` pastes it straight into [Z](z), [Promise](promise) or [Viz](viz).

## Keys

- `Print` or `Super + Shift + S` takes the whole screen.
- `Shift + Print` or `Super + Shift + A` takes an area you drag out.

All four can be changed in [Settings](settings) under **Windows & keys**, and `Super + /` lists them with the desktop's other keys.
