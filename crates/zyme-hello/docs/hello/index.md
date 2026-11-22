# Hello

Hello shows what this computer is made of, and tells you which installed apps may run badly on it and why. It reads the machine once when it opens.

The first time you log in, Hello opens by itself with a short welcome.

## The welcome

The welcome walks through a few first choices, one step at a time. **next** moves on, **back** goes back, and **skip** closes the welcome and shows the rest of Hello.

1. **Pick a colour:** the theme every Zyme window is painted on. More colours are in [Settings](settings) ▸ Background & Themes.
2. **Floating or tiled:** how windows sit on the screen. In **Floating mode** windows float where you put them. In **Tiled mode** a window that opens takes the whole screen, and each new one splits the screen with the ones already open, which make room for it; closing one gives its room back. The windows open now follow your choice at once. In either, `Super + Space` opens the start menu and `Super` held while you drag a window moves it. Change it any time in [Settings](settings) ▸ Windows & keys.
3. **Get online:** **open network settings** opens Settings on its Network page, where you join a Wi-Fi network.
4. **Pull your first pictures:** Zyme comes with no pictures of its own. **show me in Files** opens [Files](files) on your Zyme folder with **pull** marked on the right. Press it, and pictures from the server land in that folder. Do it again whenever you want more.
5. **A tour is coming:** a short guided tour will start here once it exists.

The welcome shows once for each account. To see it again, press **welcome** at the bottom of Hello.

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
zyme-hello [--window] [--welcome]
```

With no arguments, `zyme-hello` prints the GPUs the system can see and exits, without opening a window. Developers use this to check that an installed Zyme can reach the graphics. `--window` prints the same list and opens the window. `--welcome` opens the window on the welcome if this account hasn't seen it yet, and otherwise does nothing; the session runs it at every login.

## Keys

- `Ctrl + Q` closes Hello.
