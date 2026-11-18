# Look

Look shows one picture properly, in a window or the whole screen, zoomed and panned, with the rest of its folder a key away. It reads PNG, JPEG and WebP, and shows a `.zyme` piece flattened, as a PNG of it would look.

## Starting

In [Files](files), double-click a picture or press `Enter` on it: Look opens on that picture and steps through the folder in the order Files shows it. Look is also the default app for pictures.

From the start menu, **Look** asks for a picture in Files' picker. From a [Terminal](terminal), run `zyme-look PICTURE`.

You see the picture fitted to the window, and under it a strip with its name, its place in the folder (like `3 / 41`), the zoom and the keys.

## From the command line

```
zyme-look [--fullscreen] [<picture>]
```

With no picture, Look asks for one in Files' picker. `--fullscreen` starts it fullscreen; `F` or `Esc` leaves it.

## Keys

- `Left` and `Right` step to the previous and next picture.
- `F` turns fullscreen on and off.
- `Esc` leaves fullscreen, or else closes Look.
- `+` (or `=`) and `-` zoom; the scroll wheel zooms toward the cursor.
- `0` fits the picture; `1` shows it at 100%.
- Drag to pan.
