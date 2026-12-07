---
type: core
status: draft
priority: unranked
platforms: linux, mac, windows
connects: [shell, app-feel]
updated: 2026-11-25
---

# ZymeOS UX gap scout: charter (draft)

Draft from a voice conversation with the author on 25 Nov 2026. Living copy: Claude Doc "ZymeOS UX gap scout: charter".

## Purpose

ZymeOS's desktop, file system and apps were built from scratch, and only what was asked for exists. Many small, standard UX conveniences are still missing. Choosing them is often less a creative decision than a routine check an agent can run.

The scout runs on a schedule, finds standard UX features that are missing, tests each one against the ZymeOS philosophy, and builds the ones that pass as reviewable pull requests. The default is that these conveniences should exist, and the author chooses to remove the ones they don't want.

Example: right-clicking an app in the taskbar shows only Show documentation (plus Unpin for a pinned app). Close or Quit is missing.

## Philosophy to test against

Source of truth: `CONTEXT.md` (§1, §2 and §4), `core/shell.md` for the desktop and `core/app-feel.md` for how apps behave.

- ZymeOS is a machine for one thing, making images, on old studio hardware. Scan in, work, print out.
- Simplest working version first, harder features later.
- Rank ruthlessly: only what's good ships.
- Constraint drives creativity.
- No social feed or attention economy.
- Stay light: one suite that runs on modest machines with as few dependencies as possible.

### In the author's words (25 Nov)

- **Computing as the experience, not a hurdle.** On most machines people are so disconnected from computing itself that it's just something to fuss with on the way online, and they get frustrated when it gets in the way. ZymeOS is fundamentally different: the machine is the experience.
- **Productivity is situated, not general.** Many standard UX features exist for abstract, general-purpose productivity. Those are still welcome, but productivity on ZymeOS is opinionated: it's about making Zyme and integrating the existing apps. Every small UX decision should ask how it more tightly integrates what's already in the ecosystem, treated as a contained world. New pieces added later get designed into that world too.
- **Standard conventions are optionality, not productivity.** Closing an app from the taskbar with a right click is an established best practice that gives several ways to do the same thing without bloating the system, and that's why it belongs.
- **Insulated, not a surface for other people's input.** ZymeOS uses the network only for Zyme-specific things, like pulling images from the server, the online game, or downloading model files. It has no pathways to general outside opinion: no web browser, social media or email. Avoid any feature that needs a browser or shows things inside one, because ZymeOS is computing-forward, not internet-forward.
- **Discovery is welcome.** Beyond standard quality-of-life gaps, also look for new, highly specific UX that only makes sense in Zyme's opinionated ecosystem and would never ship in a general-purpose OS. The benchmark is the file browser's Pull button: from any folder, even root or /etc, you can pull a chosen number of images from the server into that path. Cover the simple, useful basics first, then explore ideas like this.

## The tests each idea must pass

1. **Is it standard?** The reference is whatever most desktops (Windows, Mac, KDE, GNOME) have in common, not any single one.
2. **Does it clash with the app it lives in?** Clashes are judged per app, not globally. Undo, for example, is normally fine. Hold back only where an app's own theme is built against a feature. Today that's Promise, which is designed around having no undo.
3. **Is it light?** A small new dependency is acceptable, but ZymeOS should stay very light on dependencies wherever possible.
4. **Does it bloat the system?** Small conventions usually don't. Anything heavy is rejected.

## What to look at, in order

Both the shell and the apps, working from general to specific:

1. The general desktop and window experience: taskbar, desktop, windows, files and folders.
2. Then individual apps and their own UX patterns.

## How gaps are found

- Find gaps by reading the code and docs.
- Boot ZymeOS in a VM to check each built feature works, and put before and after screenshots in the pull request. (Suggested split; to be confirmed.)

## Output

- **Batch:** two or three features per run, all sharing one UX idea, in one pull request, so the whole batch can be accepted or rejected together.
- **Target:** straight against master. Rebase if master moves while it waits. Undo a merged one by reverting it.
- **Documentation:** only for novel, ZymeOS-specific interactions, mostly app-specific patterns. Standard, widely understood actions (quitting from the taskbar, general window and file behaviour) get no docs entry and no Show documentation item.
- **Tagging:** every pull request from the nightly run gets a coloured GitHub label, ux-scout, and a title prefix, [UX Scout], so it's clear at a glance and can be filtered in one click.

## Schedule and limits

- Runs nightly.
- Keeps opening new pull requests even if earlier ones aren't reviewed yet, up to five open at once.
- At five open, it pauses, since that means the author is away. It resumes when some are closed. This prevents runaway production.
- A rejected idea isn't blocked forever. It can come back later in a different form.

## Still open

- Confirm the code-first, VM-to-verify split.
- Setting up the nightly run itself.
