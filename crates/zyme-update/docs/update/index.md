# Updating Zyme OS

Zyme OS updates when you ask it to, and never by itself: nothing checks in the background, nothing downloads at login, and a machine that stays offline stays as it is. One update brings everything up to date together: Zyme's apps and the Debian system beneath them.

## Checking

In a terminal:

```
sudo zyme-update check
```

It reads the newest package lists from Zyme's release repository and Debian's, then lists what would change: each package, the version you have and the one that would replace it, and how much there is to download. Nothing is installed. No password is asked: `zyme-update` is the one command the machine lets you run as root without one.

## Updating

```
sudo zyme-update apply
```

It installs everything `check` listed, asking nothing on the way, and shows each step as it goes. A new version may need a package you haven't got, or take one away it no longer needs; that is done too. If you changed a settings file under `/etc`, yours is kept, and the package's new one is left beside it ending in `.dpkg-dist`.

Run `check` first: `apply` installs what the last check found, without looking again. Keep the machine on and plugged in while it runs. Open apps carry on as they were; an app that was updated runs its new version the next time it opens, and a restart brings in everything at once.

## What it changes

- **Zyme's apps, the session and the shell**, from Zyme's release repository. Releases only: you get a new version when one is published, never every change on the way to it.
- **Debian's packages**: security fixes and Debian's point releases for trixie, the Debian release Zyme OS is built on.

What it doesn't change: the Debian release itself. **A new Debian release comes as a new Zyme OS ISO**, installed fresh; `zyme-update` never moves a machine from one Debian release to the next.

## For scripts and windows

`sudo zyme-update check --json` says the same as one line of JSON: `status` (`none`, `updates` or `error`), and `changes`, each with `package`, `action` (`upgrade`, `install` or `remove`), `installed`, `new` and `size` in bytes, and `download`, the total. `sudo zyme-update apply --json` says each step as a line of its own: `progress` (with `stage`, `download` or `install`, and `percent`), `log` for apt's other lines, `error`, and last `done`, with `ok`.

`zyme-update` takes nothing else: no package names, no files, no options for apt. To install or remove one package, use `sudo apt` as on any Debian system.

## Exit codes

- `0`: done, or nothing to update.
- `10`: `check` found updates waiting.
- `1`: apt couldn't finish; what it said is shown. Without a network connection `check` can't read the lists and says so.
- `2`: it was asked for something it doesn't do.
