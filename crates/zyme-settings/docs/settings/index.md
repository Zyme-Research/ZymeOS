# Settings

Settings is the one place for what belongs to the whole desktop rather than to one app: displays, network, Bluetooth, the date and time, the background and theme, sound, the keyboard and pointer, the desktop's keys, and updating Zyme OS. An app's own options stay in that app; Gallery's quality is the one exception.

Every change applies at once; there is no OK or Apply.

## Starting

Open **Settings** from the start menu, or run `zyme-settings`. You see the areas down the left and the chosen area's page on the right.

## The areas

- **Displays:** each screen's resolution, refresh rate, scale and on or off; with several, drag them into place and choose the primary one. A risky change goes back after 15 seconds unless you choose **Keep**.
- **Network:** wired and Wi-Fi connections and their addresses; Wi-Fi on or off, networks in range, joining and forgetting. At the bottom, the **Pull server** that [Files](files) pulls pictures from.
- **Bluetooth:** on or off, paired devices and devices in range; pair, connect, disconnect and forget.
- **Date & Time:** network time on or off, and the time zone.
- **Background & Themes:** three groups on one page. **THEME** shows every theme as a small picture: **Original** (the default), **Tight bevel** (metal frames, raised buttons and drawn icons) and the custom themes, whose chrome is cut from one picture, a PNG in `~/Themes`. Click one to use it; open windows change at once, their title bars when opened again. The last card, **New theme**, opens Z on a template showing where each part goes, and exporting it as PNG there makes a new theme; **Edit** opens the chosen custom theme in Z again, **Duplicate** copies it, **Delete** moves your own to the Trash, and **Show in Files** opens `~/Themes`. Under the themes, **COLOUR** picks Grey, Research blue or a colour of your own; with a custom theme it reads **TINT**, and its switch, off at first, re-tints the theme by that colour (off shows it exactly as made). See [Themes](settings/themes). **BACKGROUND** sets the picture or colour and how the logo shows, and **TRANSPARENCY** how transparent the bars and windows are. **Bars Blur** turns see-through bars into frosted glass: the background behind them is blurred.
- **Sound:** the output and input devices, volume and mute.
- **Input:** keyboard layout and repeat; pointer speed and natural scrolling; touchpad tap-to-click.
- **Windows & keys:** the desktop's key binds, each changed by clicking it and pressing the new keys, with **Restore defaults**; and where new windows open (Centre or Cascade). Windows float where you put them.
- **Gallery:** the **Pictures folder** [Gallery](gallery) shows, typed as a path (`~` is your home folder) and applied when you press Enter or leave the field; a path that isn't a folder you can read is refused and nothing changes, and empty leaves Gallery with no folder. Under it, how much detail Gallery draws its room with: **Auto** (it picks from this computer's graphics, and the page says which level that is), **High**, **Medium** or **Low**. An open Gallery follows the change. Gallery is the one app with a page here.
- **Updates:** the Zyme OS version you have, and **Check for updates**. Nothing is checked until you press it. A check lists what would change (each package, the version you have and the new one, and the download), then **Update now** installs it all, showing each step as it goes; the page ends on "Zyme OS is up to date". If something stops it (no network, the update server down or not trusted, another program installing, a full disk), the page says so in plain words, with apt's own lines under them. Closing Settings mid-update asks first: it can close by itself once the update is over. After an update to the kernel, the session or the shell, the page offers a restart; it never restarts by itself. See [Updating Zyme OS](update).
- **About:** the Zyme OS version, the computer's name, processor, memory and graphics.

## Keys

Settings itself has no keys of note. The desktop's keys, as they start out (change them under **Windows & keys**):

- `Super + Space` opens the start menu. `Super` on its own does nothing.
- `Super + /` shows every one of these keys as it's set now, over the middle of the screen; **Change keys…** there opens this page.
- `Print` or `Super + Shift + S` takes a picture of the whole screen, saved in **Screenshots** in your home folder and put on the clipboard. See [Screenshots](screenshots).
- `Shift + Print` or `Super + Shift + A` takes a picture of just the area you drag out, saved and copied the same way.
- `Alt + F4` or `Ctrl + Q` closes the window.
- `Alt + Tab` switches windows.
- `Super + Left` and `Super + Right` snap a window to half the screen.
- `Super` held while you drag a window by its middle moves it.
- Every app in the start menu but Hello has a key, `Super` and a letter: `Super + B` Brushes, `Super + D` Deck, `Super + E` Files, `Super + G` Gallery, `Super + H` Docs, `Super + I` Impress, `Super + L` Look, `Super + M` Matte, `Super + N` Nodes, `Super + O` Orb, `Super + P` Promise, `Super + R` Print, `Super + S` Settings, `Super + T` the Terminal, `Super + V` Viz, `Super + W` Write, `Super + X` Shotgun, `Super + Z` Z.
- `Super + 1` to `Super + 5` go to a workspace; with `Shift`, they take the window there.
