# Hello

Hello shows what this computer is made of, and tells you which installed apps may run badly on it and why. Nothing in it can be changed; it reads the machine once when it opens.

## Starting

Open **Hello** from the start menu. From a [Terminal](terminal), run `zyme-hello --window`.

## This machine

The top of the window lists the hardware:

- **CPU:** the processor's name and how many cores it has.
- **Memory:** how much RAM the system can use. This is a little less than the size on the box (an 8 GB machine shows about 7.6 GB).
- **Home disk:** the free space on the disk your Home folder is on.
- **Graphics:** each graphics card (GPU) the system can draw with, how it is reached (such as `Vulkan`), and whether it is a real **graphics card** or **software rendering**. Software rendering means there is no card and the processor draws everything, which is slow.

A line is left out when the system can't tell Hello that fact.

## Apps

Under the hardware, every installed app has one of three verdicts:

- **runs well:** this machine has what the app asks for.
- **may be slow:** the app will open, but slowly. The line says why, for example `no graphics card: drawn in software` or `3.7 GB of memory: it wants 8 GB`.
- **won't run:** the app needs something this machine doesn't have, for example `1 GB of memory: it needs 2 GB`.

Apps with a warning come first, in the bright warning colour. If no app has one, a single line says every app runs well.

The verdicts come from simple rules, not from timing anything. Each app states what it needs, and Hello compares that with the hardware above. An app that states nothing is taken to run well. "May be slow" is a caution about the heaviest work, such as very large canvases, and small jobs may still be quick.

## From the command line

```
zyme-hello [--window]
```

With no arguments, `zyme-hello` prints the GPUs the system can see and exits, without opening a window. Developers use this to check that an installed Zyme can reach the graphics. `--window` prints the same list and opens the window.

## Keys

- `Ctrl + Q` closes Hello.
