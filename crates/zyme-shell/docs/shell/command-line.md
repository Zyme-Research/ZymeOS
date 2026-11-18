# Command line

Zyme's tools hand pictures to each other through folders: each app reads from its [input folder and saves to its output folder](files/input-output-folders), so one app's output can be the next one's input. There are three ways to build such a chain, and they all change the same list of folders.

## Three ways to chain tools

- **By hand, in Files and the apps' settings.** Right-click a folder in [Files](files) and choose **Use as input for** or **Use as output for**, or set the folders in an app's **Settings**. Then you run each app yourself, one after the other.
- **By hand, in Nodes.** [Nodes](nodes) draws the same wiring as a graph and lets you rewire it by dragging. It is a map, not a machine: you still run each app yourself.
- **From the terminal, for sequences that run themselves.** Open a [Terminal](terminal). `zyme-io` reads and changes the folders, and some tools run with no window at all, so a shell loop can run a whole sequence while you do something else.

A change made one way shows in the others within a second, open windows included.

## zyme-io

`zyme-io` reads and changes each app's folders. An app is named by its short name (`matte`, `shotgun`, `promise`), and a folder by `in` or `out`.

```
zyme-io list [--json]
zyme-io get <app> in|out
zyme-io set <app> in|out <folder>
zyme-io unset <app> in|out
zyme-io reset <app>
```

- `list` shows every app's folders, one line each; `-` is an unlinked folder. `--json` prints them as JSON.
- `get` prints that one folder's full path, or nothing if it is unlinked.
- `set` points it at a folder, making the folder if it isn't there.
- `unset` leaves the app with no folder for that, as removing its wire in Nodes does.
- `reset` puts both back: `~/Zyme` in, a folder named after the app out.

## The tools that run without a window

Each prints the path of every picture it writes on its own line, so one can feed the next. Give `-` instead of a file or folder to read names from standard input, one a line.

```
zyme-shotgun --run <file|folder|-> [--out <folder>] [--count <n>] ...
zyme-matte --run <file|folder|-> [--out <folder> | --library <name>] [--mask] [--no-trim]
```

Without `--out` each writes into its own output folder. Every flag is on the tool's own page: [Shotgun](shotgun) and [Matte](matte).

## Shotgun's crops into Matte

Blast a picture into four crops and cut the subject out of each:

```
zyme-shotgun --run picture.png --count 4 | zyme-matte --run -
```

The crops land in Shotgun's output folder and the cutouts in Matte's.

## A new output folder on each pass

Run Shotgun three times, each pass into a folder of its own:

```
for pass in 1 2 3; do
  zyme-shotgun --run picture.png --out ~/Shotgun/pass-$pass
done
```

`--out` changes only that one run. To move Shotgun's output folder itself, so an open Shotgun window, Files and Nodes follow it, set it with `zyme-io` on each pass instead:

```
for pass in 1 2 3; do
  zyme-io set shotgun out ~/Shotgun/pass-$pass
  zyme-shotgun --run picture.png
done
zyme-io reset shotgun
```

The last line puts Shotgun's folders back to their defaults.
