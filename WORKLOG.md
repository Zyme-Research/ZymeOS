# Work log

A compact history of completed GitHub issues, newest first. Each entry is written first and is the PR body (`CLAUDE.md` "Records"). Entries [01]–[100] are in `WORKLOG-2026-10.md`.

**Two repositories' numbers.** Entries up to [562], and [557], were written in the private archive (`stewratt/ZymeOS-archive`), and their `#` numbers are its issues and pull requests, which can't be opened. From [563] on, `#` numbers are this repository's.

```
## [NN] #<issue> — <title> (<date>)
What: 1–2 lines on what was done.
Where: the branch name (or spawned #N, #N / closed-no-action).
Choices: at most 5, the decisions the executor made on its own.
Files: the main files touched.
```

## [577] #76 — README: the ZymeOS intro video (2026-12-29)

What: The README opens with the intro video (1:26), and the video itself is in the repository.

Where: fix/577-readme-video

Choices:
- The player is GitHub's own attachment, because a README can't play a video from a path in the repository. It is a 9.5 MB copy: the organization's plan stops at 10 MB. The file in `screenshots/` is the 23 MB one.
- The video sits in `screenshots/`, beside the README's picture, so the PR counts as text and pictures only.
- The credits are in `CREDITS.md`, linked from the README's last line; `THIRD-PARTY.md` points there. The IBM 1620 clip is CC BY and needs its credit.
- The music is not under the GPL, and `CREDITS.md` says so.

Files: `README.md`, `CREDITS.md`, `THIRD-PARTY.md`, `screenshots/zymeos-intro.mp4`

## [575] #73 — Records: the release of 28 December 2026 (2026-12-28)

What: The records say what is live since the signed release and the new ISO of 28 December, and what is left of #59 and #37.

Where: fix/575-release-records

Choices:
- #59 and #37 stay open: no installed machine has taken an update from the new address yet, and the crash line on the console wasn't confirmed.
- The 17 packages that changed without a new version are listed where the release steps are, so they are bumped before the next release.
- Putting the ISO on GitHub is now a step of the release, with the reason the 17 December release must stay.

Files: `core/distro.md`, `core/going-public.md`, `components.md`

## [574] #71 — cargo-deny advisories: a dependency has a RustSec advisory (2026-12-28)

What: `zbus` goes from 5.19.0 to 5.19.1, which fixes RUSTSEC-2026-0724: a message with an unknown header field could cut a program off from D-Bus. It comes in through Slint's winit backend and its accessibility crates.

Where: fix/574-zbus-advisory

Choices:
- Only `zbus` and its `zbus_macros` move in `Cargo.lock`. `cargo update` also re-pointed `windows-sys` and `getrandom` for other crates; those lines are put back.
- The five withdrawn (yanked) versions the same run warns about are left: `field-offset`, `owned_ttf_parser`, `serde`, `serde_core` and `serde_derive`. They don't fail the check.
- No crate's version changes: nothing of Zyme's own does.

Files: `Cargo.lock`

## [556] #42 — Impress: the workspace rebuilt on Z's Layers panel, toolbar, masks, adjustments and undo (2026-12-23)

What: Impress's composing screen is now laid out as Z's and built from Z's own parts: LAYERS, ADJUST, blend and opacity, the tool bar, options bar, menus and right-click menus. Full has all of it, Minimal the same panels with what it has, and Promise's toolset the Promise app's right side.

Where: burn/2026-12-22-displays-impress via PR #68

Choices:
- Z's window can't be linked, so what both apps need moved out of it: the panels to `@zyme/workspace.slint`, the tools' names, lines, effect settings, thumbnails and rows to `zyme-canvas`. Z looks and behaves as before.
- The menus are the one list written again in Impress, because a toolset takes lines out of them. A test reads Z's `app.slint` and fails when Full's words, keys or order differ.
- Minimal has a menu bar now, and undo, redo and the layer order are in the menus and on keys, as in Z, instead of buttons.
- The menu bar moved to the top bar, so the theme has room beside the clock and Done at the minimum width (802 px).
- Left out: files and the clipboard, a layer dragged out as a PNG, brush tips, the shape library, Deeper, Cut out subject, Canvas size, the tool bar's arrangement, the Keys sheet and a tool's link to its documentation.

Files: `crates/zyme-app/ui/workspace.slint`, `crates/zyme-canvas/src/{tools,hints,effects,thumb,layers,glue}.rs`, `crates/zyme-z/{src,ui}`, `crates/zyme-impress/{src,ui,docs}`, `apps/impress.md`, `apps/z.md`, `components.md`

## [571] #59 — Move the repository to a Zyme Research organization (2026-12-23)

What: The packages' `Source:` lines, Zyme Lite's model downloads, the export notes and the records name `Zyme-Research/ZymeOS` as the project's home. The records also say that machines installed with keyring 0.2.0 can't update since the transfer. The issue stays open for the author's steps: a signed release with `zyme-archive-keyring` 0.2.1, a way back for the machines already installed, a new ISO, the DNS CNAME, the links on the website and blog, and an installed machine seen updating from the new address.

Where: burn/2026-12-22-displays-impress via PR #69

Choices:
- `zyme-branding`, `zyme-splash`, `zyme-tools` and `zyme-installer` go up a patch version: `core/distro.md` says a `build/meta` package bumps whenever its contents change, and theirs were already published. `zyme-desktop` 0.24.0 and `zyme-archive-keyring` 0.2.1 are above what is published, so they stay.
- `zyme-lite` is 0.6.1: 0.6.0 is published, and installed machines only take the new download address under a higher version. The old address still redirects.
- `core/distro.md` no longer says the first apt address redirects to the new one; it ends in a 404. What restores those machines is listed there as outstanding.
- Dated decisions keep `stewratt/ZymeOS` as written, with a line on where it lives now. The README needed no change: its links are relative.

Files: `build/meta/*/usr/share/doc/*/copyright`, four `DEBIAN/control`, `crates/zyme-lite/src/models.rs`, `crates/zyme-lite/Cargo.toml`, `Cargo.lock`, `blendbench/tools/onnx_release/NOTES.md`, `CONTEXT.md`, `core/distro.md`, `core/going-public.md`, `components.md`

## [555] #41 — Impress: selection and transform frames with handles stay on screen (2026-12-23)
What: Every frame, handle, outline and lattice now goes when its gesture ends, the tool or the picture changes, or the round leaves composing. [554] had already fixed the frames left behind while composing in Full and Minimal; still failing were Promise's toolset, which framed the whole canvas with handles whenever nothing was in hand, and every toolset once the picture was handed in, the time was up or the table was left.
Where: burn/2026-12-22-displays-impress via PR #67
Choices:
- The clearing at the round's end is in Impress (`Game::shut`) and acts on the canvas, not only on what the window shows, because a frame a late move asked for would draw the handles again. The shared canvas gains one switch, `Canvas::handles`, on for every other app; `zyme-canvas` keeps its version.
- A finished selection's ants stay when the tool or the picture changes, as in Z: Cut, Delete and Promise's brushes work inside it. They go on Deselect and when the round leaves composing.
- Move's handles and Gwarp's lattice stay on the current picture while their tool is in hand, as in Z; in Promise's toolset only over a picture in hand. The Promise app itself still shows them over its ground and isn't changed.
- The window's tick is now a function (`window::poll`), so the tests run the same steps as the window; they cover all three toolsets, and check that a hand-in is the layers alone.
- [554]'s Gwarp test asked for a selection by an id that doesn't exist, so its "selected" case selected nothing; corrected. `zyme-impress` 0.11.2 to 0.11.3.
Files: crates/zyme-impress/src/{game,bench,window,window_tests}.rs, crates/zyme-canvas/src/canvas.rs, crates/zyme-canvas/src/canvas/{poses,tests}.rs, crates/zyme-impress/Cargo.toml, Cargo.lock, apps/impress.md, components.md

## [554] #40 — Impress: Gwarp works only some of the time (2026-12-23)
What: Impress didn't show Gwarp's lattice until a drag had already hit one of its nodes, and then left it where that drag ended while the picture moved. Gwarp takes only a press on a node, so most drags missed. The lattice now shows as soon as Gwarp is in hand and follows the picture, as in Z and Promise.
Where: burn/2026-12-22-displays-impress via PR #66
Choices:
- The fix is in Impress (`show_canvas` calls the shared `show_lattice`, which Z and Promise already call and Impress never did); `zyme-canvas` is unchanged, so their Gwarp is too.
- A drag that starts away from every node still does nothing, as in Z.
- The test works the window's own callbacks and presses where the window shows a node, in Full and Promise (Minimal has no Gwarp): placed, warped, moved, scaled, turned, selected, flipped, under another picture, another picked, and a clock tick mid-drag.
- The same call also clears a lattice or frame left on the canvas when the tool changes, which overlaps #41; #41 isn't otherwise touched or checked.
- `zyme-impress` 0.11.1 to 0.11.2.
Files: crates/zyme-impress/src/window.rs, crates/zyme-impress/src/window_tests.rs, crates/zyme-impress/Cargo.toml, Cargo.lock, apps/impress.md, components.md

## [553] #39 — Files: right-click in an empty folder opens the folder menu (2026-12-23)
What: A folder emptied while scrolled down (files trashed or moved) kept its scroll past the end, so its empty space took no right-click; the listing now comes back into view. A folder already empty when opened was not reproduced as failing, so the issue stays open for a check in a booted session.
Where: burn/2026-12-22-displays-impress via PR #64
Choices:
- The pane's scroll is clamped when the listing's scroll range shrinks, rather than moving the TouchArea or changing the "Empty." text: the text doesn't block clicks, the stale scroll does.
- The clamp is in the pane, so it covers list and grid, and folders that shrink without emptying.
- `zyme-files` 0.39.0 to 0.39.1.
Files: crates/zyme-files/ui/app.slint, crates/zyme-files/src/tests.rs, crates/zyme-files/Cargo.toml, Cargo.lock, apps/files.md, components.md

## [552] #38 — Displays: the wallpaper on every display, the logo on the main one (2026-12-23)
What: In the session every connected display shows the background Settings ▸ Background sets, each picture fitted to its own size; the logo, the icons and the bars stay on the main one. A display connected or disconnected gains or loses its wallpaper at once, and a change in Settings reaches all of them.
Where: burn/2026-12-22-displays-impress via PR #65
Choices:
- One layer surface per other display, drawn by Slint like every other piece of the shell, made and dropped as displays come and go; it takes no keyboard, menu or drops.
- One request to the wallpaper's thread covers every display: the picture is decoded once and fitted once for each different size, and a display of the main one's size shares its picture unless the logo is Glass.
- The bars' frost is cut from the main display's wallpaper only, as the bars are only there.
- Two guards for displays that go: a display that has gone is never given a new surface, and a scale that arrives before a new surface's first configure is kept rather than drawn at. Neither is shown to be the cause of the two-display crashes.
- Checked in headless sway with virtual outputs; not yet under Wayfire or on real displays, so the issue stays open for that.
Files: crates/zyme-shell/src/{panels,wallpaper,main,ui_tests}.rs, crates/zyme-shell/ui/{wallpaper,panels,desktop}.slint, crates/zyme-shell/Cargo.toml, Cargo.lock, core/shell.md, components.md

## [551] #37 — Session: the last 5 session logs survive a crash, with how Wayfire ended and a core dump (2026-12-23)
What: The last five logins' logs are kept (`session.log`, `.1` to `.4`), each starting with the time, versions and displays and ending with how Wayfire ended. After a crash the next login says so in one line on the console, and a core dump is left for `coredumpctl`. Tested with stand-ins for Wayfire and the console; the check in the VM is still to do.
Where: burn/2026-12-22-displays-impress via PR #63
Choices:
- Wayfire 0.9.0 catches SIGSEGV, SIGFPE and SIGABRT, prints a backtrace and exits with code 255, so it would leave no core and no signal. `zyme-session` preloads a small library of its own into Wayfire alone that lets the signal through after the backtrace. The alternative was packaging our own Wayfire.
- The hook runs `zyme-session --ended STATUS` rather than writing the log itself, so what counts as a crash is the same rule as for the shell ([197]). The shell's own crashes already get a line in the log; nothing is added there.
- The console line stays for 3 seconds, or Wayfire would cover it at once.
- The header's displays are the connected ones with the mode and scale the Wayfire config asks for, since Wayfire isn't running yet.
- A session cut off with no last line (a power cut) is noted in its log only: it can't be told from a Power off that stopped the login shell first.
Files: crates/zyme-session/{src/log.rs, src/coredump.rs, src/main.rs, src/supervise.rs, zyme-session.sh, tests/hook.rs, docs/session/index.md, Cargo.toml}, build/meta/zyme-desktop/DEBIAN/control, core/distro.md, components.md, Cargo.lock

## [572] #60 — The release repository at apt.zymeresearch.com (2026-12-18)
What: The Pages site serves on the custom domain `apt.zymeresearch.com` with HTTPS enforced, so the release repository is at `https://apt.zymeresearch.com/apt`; the old `stewratt.github.io/ZymeOS/apt` address redirects there. `zyme-archive-keyring` 0.2.1 names the new address, and `zbuild publish` writes the `CNAME` file. Closes #60.
Where: fix/572-apt-domain
Choices:
- `zyme-archive-keyring` goes to 0.2.1, a patch bump: only the source's address changes, not the key.
- The domain was set through the Pages API, so GitHub committed the `CNAME` file to the `pages` branch itself; nothing was pushed there by hand.
- `zbuild publish` writes `CNAME` next to `.nojekyll`, with a comment on why it must be there.
- `zyme-settings` and `zyme-update` test fixtures that quote the old address in sample apt output are left as they are: they test parsing, not the address.
- The old address is not named anywhere as current; `core/distro.md` records it as the first one, redirecting.
Files: build/meta/zyme-archive-keyring/etc/apt/sources.list.d/zyme.sources, build/meta/zyme-archive-keyring/DEBIAN/control, build/zbuild, core/distro.md, components.md

## [570] #58 — The name is one word: ZymeOS (2026-12-18)
What: Every "Zyme OS" in the repository is now "ZymeOS" (247 in 118 files: records, docs, UI text, package metadata, `os-release`, the installer's branding), and "ZYME OS" is "ZYMEOS". The README opens with one shorter sentence: ZymeOS's whole purpose is reconfiguring images. Closes #58.
Where: fix/570-zymeos-one-word
Choices:
- Records are changed too, old WORKLOG entries and `decisions-log.md` included, so a search for the name finds one spelling.
- Identifiers are left alone: `zyme-os-DATE-ARCH.iso`, the release tag `zyme-os-20261217`, and lowercase `zymeOS` paths.
- The archive signing key's name stays "Zyme OS archive signing key": changing it means a new key.
- The apt repository's `Origin` and `Label` stay "Zyme OS" too: apt refuses a repository whose Origin or Label changed, so installed machines' update checks would fail.
- No version bumps: installed machines keep the old spelling (in `os-release`, Settings' Updates page, the welcome line) until each package's next bump; a new ISO has the new one.
Files: README.md, build/meta/zyme-branding/usr/lib/os-release, build/meta/zyme-installer/…/branding.desc, crates/zyme-settings/src/update_page.rs, crates/zyme-settings/ui/app.slint

## [569] #55 — Records: the repository is public, with a signed apt repository and the release's ISO (2026-12-17)
What: The repository went public on 17 December 2026. Its security settings are on, the first signed set of packages is served from Pages, and the release holds an ISO that takes Zyme's updates. The records say so. Closes #55.
Where: fix/569-public-records
Choices:
- The first ISO was taken off the release before going public: it had the placeholder key, so an install from it could never take Zyme's updates without a step by hand.
- The apt repository is published before the ISO is built, since the ISO build fails while the source answers 404; `core/distro.md`'s release steps now say so.
- The release's ISO is built from release-versioned packages, not dev-stamped ones, so a fresh install has nothing to update.
- `stewratt.github.io` redirects to the author's own domain; left as it is, on the author's word, since apt follows it over HTTPS.
- Open on the checklist: the noreply address on the author's other machines, the social preview image, the contributor CI issue and 1.0.
Files: core/going-public.md, core/distro.md, components.md, apps/lite.md

## [568] #53 — CI: a pull request that changes only text and pictures skips the Rust jobs (2026-12-17)
What: `check.yml` gains a first job that lists the PR's changed files; when all are records or pictures, `fmt, clippy, test` and `cargo deny` are skipped and report as passed. Closes #53.
Where: fix/568-ci-text-only
Choices:
- A list of what is safe (root Markdown and pictures, `apps/`, `core/`, `archive/`, `screenshots/`, `vm/`, `LICENSE`), not a list of what is code: a path nobody thought of runs everything.
- Markdown under `crates/` is left off: `zyme-docs` tests the apps' pages. The one test that reads outside its crate reads `crates/` and `build/meta` only.
- The jobs are skipped by a job-level `if`, which branch protection counts as passed; they run when the first job fails or says nothing, so a broken list fails toward the full check.
- The file list comes from the pulls API, so the first job needs no checkout; a renamed file counts under both names.
- `guard` is untouched and still runs on every PR.
Files: .github/workflows/check.yml, core/distro.md, CONTRIBUTING.md

## [567] #51 — README: don't say the macOS and Windows app ships, and a fuller leading screenshot (2026-12-17)
What: The README no longer says ZymeOS ships as a "contained world" app on macOS and Windows, which isn't built. `CLAUDE.md` and `CONTEXT.md` §1 say it is planned. The leading screenshot is the author's own, of the desktop with Orb, Files, Z and Terminal open. Closes #51.
Where: fix/567-contained-world-not-yet
Choices:
- The README drops the sentence outright, on the author's word; the two working records keep the plan and say it isn't built, since `CONTEXT.md` §4.6 still has it as [decided].
- §4.6, the piece files' `platforms:` lines and the code's portability comments are left: they describe the design, not what ships.
- The new picture replaces `screenshots/desktop.png` under the same name, its text chunks dropped as [562] did; the Brushes picture is dropped, on the author's word.
Files: README.md, CLAUDE.md, CONTEXT.md, screenshots/

## [566] #49 — Archive keyring: the release signing key replaces the placeholder (2026-12-17)
What: `zyme-archive-keyring` 0.2.0 holds the public half of the author's release signing key, so an ISO built from now on has Zyme's apt source enabled and an install from it can take Zyme's packages through `zyme-update`. Closes #49.
Where: fix/566-archive-key
Choices:
- The key's name is the project's alone, "ZymeOS archive signing key", with no address: a key's name ships in every ISO.
- No expiry: apt refuses an expired key, and `core/distro.md` already has the rotation for replacing one on purpose.
- The placeholder path stays in `zbuild`; it costs nothing and covers a tree whose key is taken out.
- Until Pages serves the first release, the enabled source answers 404 and `zyme-update check` fails on it; the checklist now says to publish as soon as the repository is public.
Files: build/meta/zyme-archive-keyring/, core/distro.md, components.md, core/going-public.md

## [565] #47 — Records: the first pre-release is published (2026-12-17)
What: The pre-release `zyme-os-20261217` is on this repository, still private: the ISO built from `master`, its `SHA256SUMS` and Zyme Lite's 13 model files. `core/going-public.md` section 6 is ticked for it. Closes #47.
Where: fix/565-release-records
Choices:
- One release holds the ISO and the models, as [564] set up; the notes say which files are which and that the models are not GPL, with their use restrictions.
- The ISO was checked by booting it in the VM (desktop up, no failed service, Brushes open); the installer was not run.
- The upload was checked by comparing GitHub's SHA-256 digest of each of the 15 files with the local copy, and by `zyme-lite --fetch` with a token, which downloaded the models from the release and passed them against their pins.
- Section 7's Zyme Lite item is narrowed to the `apps/lite.md` rewrite, which waits for the repository to be public.
Files: core/going-public.md, WORKLOG.md

## [564] #45 — Zyme Lite: fetch the models from this repository's first release (2026-12-16)
What: `models::RELEASE` names `zyme-os-20261217`, the first release here, in place of a tag that exists only in the private archive.
Where: fix/564-lite-release-tag
Choices:
- The tag is the release's date, 17 December, when the ISO is built from the merged `master`; it holds the ISO and the model files together, as the ruling of 25 November has them.
- No version bump: one pinned word changed.
- The files and their SHA-256 pins are unchanged, so the bundle made on 25 November is uploaded as it is.
Files: crates/zyme-lite/src/models.rs, apps/lite.md

## [563] #43 — Records: the switch to this repository, and where the archive's numbers end (2026-12-16)
What: The history is rewritten and pushed to a new private `stewratt/ZymeOS`; the old repository is `stewratt/ZymeOS-archive`. `core/going-public.md` is ticked for what is done and this file says where the numbers change.
Where: fix/563-switch-records
Choices:
- ZymeOS-archive#990 was merged in the archive first, on the author's word, so no pull request was stranded; its issue dropped out of the list, leaving 42 to file.
- The issues were filed in the archive's order, so they are #1 to #42 here.
- Three settings GitHub refuses on a private repository (secret scanning, private vulnerability reporting, approval for fork PRs) are listed to turn on the moment it is public.
- The wiki and Projects are off; branch protection is the archive's, admins not included.
- CI's first cold run here installed no system libraries and cached the empty result: the runner's package lists were stale. `check.yml` now runs `apt-get update` first, and the cache's version is 2. Topics were set; the social preview image is left to the author.
Files: core/going-public.md, WORKLOG.md, .github/workflows/check.yml

## [557] #985 — Terminal: the cursor drifts right of the text as a line gets longer (2026-12-15)
What: The cell width is measured as 1010 digits' width less 10 digits', over 1000, so it is the text's own spacing and the cursor, selection and clicks line up with the text at any length and size. Closes #985.
Where: fix/557-terminal-cursor-drift
Choices:
- Measured a longer sample rather than placing each glyph at its own column: one more hidden `Text`, laid out once per font size, against up to ten times the elements per frame (`apps/terminal.md` §6). The difference cancels the about-a-pixel extra a `Text`'s preferred width carries; the thousand digits make what's left (a whole-pixel round-up at some sizes, 0.01 px a cell) under 0.001.
- The long sample wraps (`char-wrap`), so its minimum width is a digit's: unwrapped, its 8,500 px became the window's minimum.
- The window's preferred width rounds up to a whole pixel, so it opens with the hundredth column now the cell isn't a round number.
- The test checks the cell against JetBrains Mono's 0.6 em at six sizes, at most a quarter pixel off by column 150; it failed by 15 px before the fix.
Files: crates/zyme-terminal/ui/app.slint, crates/zyme-terminal/src/tests.rs, apps/terminal.md

## [562] #993 — README screenshots, and the logo's source picture tracked (2026-12-16)
What: The README shows the desktop under Tight bevel and Brushes open on it; `zymeOS_logo_only.png` is tracked, and the start-up animation's rendered frames are ignored. The checklist's items before the rewrite are ticked, but for the `noreply` address on the author's other machines.
Where: fix/562-readme-screenshots-logo
Choices:
- The pictures are from `zyme-os-20261212-amd64-folders.iso`, the newest built, run headless with GL and captured in the guest with `grim` at 1600 × 900; `screendump` gives nothing while virgl draws. They live in `screenshots/` at the root.
- Brushes is the app shown: it opens with something to look at and needs no files.
- The animation's 201 frames stay out of git, as `core/distro.md` already said (the author, 16 December 2026): the build reads only the splash pictures made from them.
- The look was set by writing `theme.look` to `settings.json`, and Hello's welcome closed, not clicked through.
- Blender had written its source file's path, a home path, into the logo pictures' text chunks. Those chunks are dropped from the new file and from Deck's `faces/zymeOS_logo_only.png`, pixels unchanged; the rewrite does the same through history.
Files: README.md, screenshots/, zymeOS_logo_only.png, .gitignore, crates/zyme-deck/faces/zymeOS_logo_only.png, THIRD-PARTY.md, core/going-public.md

## [561] #991 — Zyme Lite: say the models' use restrictions before a download, and list the models in THIRD-PARTY.md (2026-12-16)
What: SD 1.5's licence is read against Zyme Lite's release: it allows it. The window's download prompt and `zyme-lite`'s fetch now say that SD 1.5's and the LCM LoRA's licences restrict what the models may be used for, and `THIRD-PARTY.md` lists the three sources.
Where: fix/561-lite-licence-notice
Choices:
- One sentence in each place, naming paragraph 5 and Attachment A; the full texts were already a press away in the window.
- The command line says it only when something is about to come down, beside the size.
- No version bump: the words changed, not the behaviour.
- The three terms that read as unclear stay [open] in `apps/lite.md` §4; nothing is written into the `.onnx` files, whose pins would change.
- `core/going-public.md` rides along: the issue list of 15 December and the second rewrite run, with gitleaks clean. [560] is kept for the flaky-test issue when it is filed publicly.
Files: crates/zyme-lite/src/app.rs, crates/zyme-lite/src/main.rs, THIRD-PARTY.md, apps/lite.md, core/going-public.md
## [559] #988 — THIRD-PARTY.md: the author's word on every asset marked Source unknown (2026-12-15)
What: `THIRD-PARTY.md` has no "Source unknown" left: Deck's sound, plates and faces, the brush stamps and the test sheets are the author's own; Gallery's two textures are ambientCG's; the isolinux entries are symbolic links. Records only.
Where: fix/559-third-party-sources
Choices:
- Each entry that rests on the author's word of 15 December says so, since no record was kept at the time.
- The textures are entered as CC0-1.0 on the author's account and the files' names; they were not checked against ambientCG's downloads.
- Deck's assets move into the "Made for the project" list, and the note on #874 goes with their old section.
- The bootloader entry now says the repository holds no binary: the two files are links that resolve to Debian's packages in the build container.
Files: THIRD-PARTY.md, core/going-public.md

## [558] #986 — Records: public as a fresh repository, and the rules for working in public (2026-12-15)
What: The go-public checklist is rewritten for a fresh public `stewratt/ZymeOS` with `master`'s history rewritten to the `noreply` address, this repository kept as the private `stewratt/ZymeOS-archive`; `CONTEXT.md` §10 gains "Working in public". Records only, no code.
Where: fix/558-public-fresh-repo
Choices:
- The rewrite was dry-run with `git filter-branch` (env, tree and message filters), since `git filter-repo` isn't installed; the result is recorded in `core/going-public.md` §5.
- The old tailnet host becomes `tailnet-host.example`, here in `WORKLOG-2026-10.md` and in the rewrite, so the two tips stay equal.
- The public rules name no last archive number; `WORKLOG.md` marks the boundary on the day.
- The README's Install and VM sections and `core/distro.md`'s fourth loop, from the author's working tree, ride along.
Files: core/going-public.md, CONTEXT.md, decisions-log.md, CLAUDE.md, CONTRIBUTING.md, README.md, core/distro.md, WORKLOG-2026-10.md

## [546] #964 — Files leaves a vanished folder, Impress follows a rewire, a note when input = output (2026-12-10)
What: A pane whose open folder is removed moves up to the nearest folder that still exists; Impress reads `io.json` again before reading its input; Files (Use as input/output) and Nodes say plainly when an app's input and output are the same folder or one is inside the other.
Where: `burn/2026-12-10-folders` via PR #976, branch `fix/546-folder-edges`.
Choices:
- The vanished-folder check also runs at the top of `follow_disk`, because an empty folder that is removed leaves the same stamp as before and would otherwise never be noticed.
- Impress already refreshed on its one-second tick; the gap was `Game::input()` (Start and the picture count), which now calls `io.refresh()` first.
- The note's wording lives in `zyme_io::overlap_notice` (one wording for both apps): "X's input and output are both ~/F.", "X's output ~/F/o is inside its input ~/F.", or the reverse. Files shows it as the pane's note; Nodes adds it to the status line after a full stop.
- Allowed, never refused; nothing about ELSEWHERE, the missing-input notice or Put back is touched. Outside the listed footprint: `crates/zyme-io/src/{config,lib}.rs` for the shared wording.
Files: crates/zyme-files/src/{browser,panes,roles,tests}.rs, crates/zyme-impress/src/{game,window_tests}.rs, crates/zyme-nodes/src/main.rs, crates/zyme-io/src/{config,lib}.rs

## [544] #962 — Files: Put back keeps apps wired to a folder that comes back under another name (2026-12-10)
What: `ops::put_back` calls `zyme_io::follow_rename(original, landed)` when a trashed folder lands under another name ("Name 2"), so apps wired to it follow it; Files says so in its note.
Where: `burn/2026-12-10-folders` via PR #975, branch `fix/544-put-back-follows`.
Choices:
- The call lives in `ops::put_back`, shared, so Files and any other caller get it. The desktop has no Put back of its own, so `desktop.rs` is untouched.
- Only directories are followed (a file can't be an app's folder), and only when the landing path differs from the original.
- Files tells the person: "put back as Name 2" for one item, "put back N things, some under a new name" for several.
- The test calls an internal `put_back_following` with a scratch config, so it needs no environment variable and can't race the other tests' `XDG_*` use.
Files: `crates/zyme-filing/src/ops.rs`, `crates/zyme-files/src/browser.rs`

## [543] #961 — A missing input shows nothing, not ~/Zyme; Elsewhere marks a missing folder (2026-12-10)
What: A missing input (`Input::missing`) draws nothing and every reader says "{folder} is missing. Choose an input in Files."; `~/Zyme` is made only by `join` writing a new entry and by the session for a new user. Gallery empties its room without pruning the hanging; Files' ELSEWHERE marks a missing folder, with Unlink and Choose another….
Where: `burn/2026-12-10-folders` via PR #974, branch `feature/543-missing-input`.
Choices:
- One wording for every app, `zyme_io::missing_notice`; `Input` is now `{ folder, missing: bool }` and `Draw` returns nothing for a missing folder. The canvas glue's settings note (Z and Promise) changed with it, in the `crates/zyme-canvas` hotspot. zyme-io goes to 0.18.0.
- `Config::join_with` for Orb and Brushes, whose entries have no output; the session calls `Config::make_home_for_new_user` (only when no io.json exists).
- Gallery holds saves with `zyme::HeldStore`, which checks io.json at each save; the window checks the input every 500 ms and rebuilds the room from the store when the folder is back. gallery-core needed no change.
- ELSEWHERE also lists missing folders inside `~/Zyme` (`~/Zyme` itself included). Choose another… uses Files' own folder picker and points every app that used the missing folder at the choice.
- Put back gets no Unlink (left to [544]). Deck shows its own "INPUT FOLDER MISSING" state; Impress refuses Start with the notice; Orb says it in its status line.
Files: crates/zyme-io/src/{config,lib}.rs, crates/zyme-session/src/main.rs, crates/zyme-files/src/{roles,panes,wire,tests}.rs, crates/zyme-files/ui/app.slint, crates/zyme-gallery/src/{zyme,window,main}.rs, crates/zyme-canvas/src/glue.rs, the Z, Promise, Matte, Upscaler, Shotgun, Brushes, Impress, Orb and Deck readers, decisions-log.md, CONTEXT.md, components.md, core/distro.md, apps/{files,gallery,orb,promise}.md

## [545] #963 — zyme-io: inputs skip unreadable subfolders instead of failing the whole draw (2026-12-10)
What: The folder walk now passes over a subfolder or entry it can't read and carries on; only an unreadable input root fails. The skipped count is available as `images_counted` and `Draw::unreadable()`.
Where: `burn/2026-12-10-folders` via PR #972, branch `fix/545-walk-skips-unreadable`.
Choices:
- Additive API: `images` keeps its signature and delegates to the new `images_counted`, which also returns the count; `Draw::unreadable()` reports the last draw's count. No other crate edited, so no caller shows the count yet.
- Counted: an unreadable subfolder, an entry that fails to read, or an entry whose type can't be read. Each counts once; a skipped folder's contents aren't counted.
- The test chmods a subfolder to 000 and returns early if it's still readable (running as root), as no libc dependency was wanted.
- No version bump: callers compile unchanged.
Files: `crates/zyme-io/src/lib.rs`

## [540] #958 — Files: the open folder's Use as input/output card stays in the info pane while files are selected (2026-12-10)
What: The inspector's card (FOLDER, its name, its app roles, use as input/output ▸) now leads the pane whether or not anything is selected, and always acts on the open folder; a selection's details follow under a line.
Where: `burn/2026-12-10-folders` via PR #973, branch `fix/540-folder-card`.
Choices:
- The card is divided from the selection by the inspector's usual hairline and a SELECTED heading, not a box; it doesn't collapse on short panes but scrolls with everything above Pull.
- Above a selection the card is headed FOLDER with the open folder's name (`info-here`, set in `Panes::present_roles` so it holds wherever the inspector is shown).
- The card's target is a new `Panes::here_target` (the open folder, whatever is selected); the right-click menu keeps `io_target`, so a selected folder's own menu still acts on it.
- `app-menu` and `use-as` gained a bool ("for the open folder"), set when the app list opens from the card.
- Outside the listed footprint, all in zyme-files: `panes.rs`, `wire.rs`, `tests.rs`; `inspector.rs` ended up unchanged.
Files: `crates/zyme-files/ui/app.slint`, `crates/zyme-files/src/panes.rs`, `crates/zyme-files/src/wire.rs`, `crates/zyme-files/src/tests.rs`, `apps/files.md`

## [537] #955 — Gallery: the visit notice loses "look, don't touch"; CLAUDE.md forbids flavour text (2026-12-10)
What: The visit notice now reads "Visiting {name} (Esc ▸ Leave exhibition)". CLAUDE.md gains a UI-text rule: plain statements, no flavour text unless the author asked.
Where: `burn/2026-12-10-folders` via PR #971, branch `fix/537-visit-notice`.
Choices:
- The notice text lived in `crates/zyme-gallery/src/window.rs`; capitalised it as a sentence.
- The rule is its own bullet ("UI text") under "Rules that matter most".
- `apps/gallery.md` has no mention of the notice, so it is unchanged.
- The sweep (a grep of `.rs` and `.slint` string literals for exclamations and chatty words) found two doubtful strings, left for the author: Impress's "that's you!" (`crates/zyme-impress/ui/app.slint:1268`) and zyme-z's benchmark "please don't touch this window" (functional).
Files: `crates/zyme-gallery/src/window.rs`, `CLAUDE.md`

## [538] #956 — Files: a .gal's Kind reads "Gallery" (2026-12-10)
What: A `.gal` file's Kind reads "Gallery" instead of the bare "gal", in the list's Kind lane and the inspector ("GALLERY"); the pickers reuse the list's rows. A unit test checks it.
Where: `burn/2026-12-10-folders` via PR #970, branch `fix/538-gal-kind`.
Choices:
- Only `.gal` gets a name; every other kind keeps its extension, as the issue's default says.
- `exhibition::kind_label` is the one place the name lives; the row builder (`browser.rs`) and the inspector both call it. Sorting and the pickers' extension filters still use the raw extension.
- A folder named `x.gal` keeps its plain kind, matching `is_exhibition`.
- Small edit outside the listed footprint: `crates/zyme-files/src/inspector.rs` (it uppercases the kind itself).
Files: `crates/zyme-files/src/exhibition.rs`, `crates/zyme-files/src/browser.rs`, `crates/zyme-files/src/inspector.rs`, `apps/files.md`

## [536] #954 — Gallery: one menu, opened by Esc; no right-click menu (2026-12-10)
What: Gallery has one menu, toggled by Esc from any state (looking around, pointer free, menu open); a right-click opens nothing anywhere, so no second menu can stack on Esc's.
Where: `burn/2026-12-10-folders` via PR #968, branch `fix/536-gallery-one-menu`.
Choices:
- Right-click in the room gets no other job (the issue's default).
- Esc and right-click both go through a small pure `menu::State::after` (Looking, Free, Open), which `window.rs` applies; its test drives Esc, right-click, Esc from each state and finds at most one menu and no change from a right-click.
- Esc while the pointer is free with no menu now opens the menu too ("toggles from any state"), always at the crosshair; closing it takes the pointer back. Save exhibition… and Open exhibition… still leave it free.
- `open_menu` lost its position and `recapture` arguments, since every menu is now Esc's.
- Outside the footprint, wording only: `crates/zyme-gallery/src/args.rs` (`--menu` help) and `crates/zyme-gallery/docs/gallery/index.md`.
Files: `crates/zyme-gallery/src/menu.rs`, `crates/zyme-gallery/src/window.rs`, `crates/zyme-gallery/src/overlay.rs`, `crates/zyme-gallery/src/args.rs`, `crates/zyme-gallery/docs/gallery/index.md`, `apps/gallery.md`

## [535] #952 — Gallery: the room's ceiling tiled into panes like the hall's lantern (2026-12-10)
What: each room cell's ceiling panel is drawn as 3 × 3 panes, about 1.1 m with 0.1 m mullions, and the beams between cells are 0.4 m over the walls' lines. The light and the hall are unchanged.
Where: burn/2026-12-10-gallery via PR #953.
Choices:
- Drawing and light are split: `Level::ceiling_panes` is what's drawn, `ceiling_panels` still feeds the bounce, so no brightness moves.
- The beam is `WALL_THICK`, so the beams run over the walls.
- No version bumps; gallery-core 0.3.0 and gallery-render 0.3.0 aren't on master yet.
Files: crates/zyme-gallery-core/src/level.rs, crates/zyme-gallery-render/src/mesh.rs, apps/gallery.md

## [534] #932 — Gallery: .gal exhibition files, opened as a read-only visit (2026-12-10)
What: Gallery's menu can save the hung pictures, the space, every position and an optional description as a `.gal` zip in its output folder, and open one again. Files opens a `.gal` in Gallery on a double-click. A visit is read-only, leaves the input folder alone, and removes its unpacked copy when you leave.
Where: burn/2026-12-10-gallery via PR #950.
Choices:
- The pictures are Gallery's own copies at the current Quality (1024 px, or 512 at Low).
- The manifest records format, version, space, description and each picture's file, size, position, rotation and scale.
- A `.gal` is untrusted: names are checked before anything is written; it allows at most 2,000 pictures, 32 MB each and 512 MB in all; magic bytes are checked.
- Gallery's io.json entry now has an output folder, but entries written earlier still save to Home.
- zyme-gallery-core 0.3.0, zyme-gallery 0.6.0, zyme-files 0.39.0; adds `zip` 9 (MIT).
Files: crates/zyme-gallery-core/src/exhibition.rs, crates/zyme-gallery (exhibition, sheet, menu, window, overlay, zyme), crates/zyme-files (exhibition, browser, ui), apps/gallery.md, apps/files.md, components.md

## [532] #930 — Gallery: the skylit hall, a second space with its own hanging (2026-12-10)
What: Gallery has two spaces, the Room and the Skylit hall, switched from Space ▸. Each keeps its own hanging, saved at once, and a restart opens the last space. The hall is 40 × 20 m with an 8.5 m ceiling, a two-bay lantern of 98 glowing panes, a T divider, pilasters and a closed west door. A picture removed from the folder leaves a gap in every space.
Where: burn/2026-12-10-gallery via PR #949.
Choices:
- One save document for both spaces; a room-only file stays version 1 byte for byte.
- The divider's stem starts at the bar's middle; pilasters are 8 m apart; corners are square; mullions and rails are left out.
- The panel uniform grew from 64 to 128 slots.
- Draw order is panels, walls, then floor, which also sped up the room.
- zyme-gallery-core 0.2.0, zyme-gallery-render 0.3.0, zyme-gallery 0.5.0.
Files: crates/zyme-gallery-core (level, state, piles, space_tests), crates/zyme-gallery-render, crates/zyme-gallery, apps/gallery.md, decisions-log.md, components.md

## [533] #931 — Gallery: emissive ceiling panels with a fake bounce (2026-12-10)
What: the ceiling panels glow and light the room. Walls, floor and hung pictures brighten towards them, with no shadows and no baking, and every Quality stays within 5% of its earlier frame time.
Where: burn/2026-12-10-gallery via PR #948.
Choices:
- The level's bounce is worked out once on the CPU and stored per vertex, rather than in the shader as the spec said; per-pixel doubled the frame. The pictures still compute it in the shader.
- The falloff is (1/(1+d²/r²))² with r = 3 m, eased.
- The ambient fell from 1.43 to 0.73.
- No version bumps.
Files: crates/zyme-gallery-core/src/level.rs, crates/zyme-gallery-render (lighting, mesh, lib, shaders/bounce.wgsl), apps/gallery.md

## [529] #929 — Gallery: Quality and Space in Gallery's menu, Esc opens it; Settings ▸ Gallery goes (2026-12-10)
What: Settings has no Gallery page. Gallery's menu holds Quality ▸ and Space ▸, and Esc opens it while the pointer is held. This reverses [309] and [347], recorded in decisions-log.md.
Where: burn/2026-12-10-gallery via PR #947.
Choices:
- No migration: the old page already wrote the folder to io.json's gallery entry.
- The Esc menu opens at the window's centre, and any choice takes the pointer back.
- zyme-gallery 0.4.0, zyme-settings 0.47.0.
Files: crates/zyme-gallery (menu, window, overlay), crates/zyme-settings, apps/gallery.md, apps/settings.md, decisions-log.md, components.md

## [528] #924 — Workspace: prune merged remote branches and delete head branches on merge (2026-12-10)
What: 139 remote branches whose PRs were merged were deleted (167 → 28), and "Automatically delete head branches" is on. 25 branches with neither a merged PR nor their tip in master are listed on #924 for the author.
Where: GitHub only (no files), with the author's go-ahead in chat on 10 December 2026.
Choices:
- Kept: master, burn/zyme-lite and this run's burn branch.
- No branch's tip was an ancestor of master (everything is squash-merged), so the merged-PR rule did all the deleting.
Files: none

## [527] #923 — core/going-public.md: the go-public checklist (2026-12-10)
What: the go-public checklist is now a file to tick off, in three parts (Before, Settings, After), carried over from #879. It shows what has already landed, and CONTEXT.md §4.11 points to it.
Where: burn/2026-12-10-public-prep via PR #945.
Choices:
- [499] is folded into the [526] line.
- "Accepted with history kept" is left unticked, to confirm before the flip.
- The asset sources are one item pointing at THIRD-PARTY.md.
Files: core/going-public.md, CONTEXT.md

## [531] #927 — Files: Pull keeps to its server and keeps only real pictures (2026-12-10)
What: Pull follows at most 3 redirects, by hand, and refuses https→http and any hop onto a private or local address, unless the server itself is local. A file is kept only if its first bytes are a PNG, JPEG or WebP. A pull stops when less than 1 GB is free.
Where: burn/2026-12-10-public-prep via PR #944.
Choices:
- Each hop is checked by hand rather than through ureq's config.
- Hostnames are resolved before the check.
- The 1 GiB margin uses the existing `disk_free`.
- No version bumps.
Files: crates/zyme-io/src/pull.rs, crates/zyme-files/src/{pull,browser}.rs, apps/files.md

## [530] #926 — Impress: limits on what a peer can send before it says hello (2026-12-10)
What: an unseated peer's first frame must be a hello of at most 4 KiB with no pictures. A seated player may send one picture of up to 32 MiB. The host keeps at most 24 open connections and drops an unseated one after 5 s. Picture buffers grow as bytes arrive, and a player saves each round's results once.
Where: burn/2026-12-10-public-prep via PR #943.
Choices:
- The limits are a `wire::Limits` passed to `read`.
- A held connection that sends anything more is closed.
- Frames from a connection that's already closed are ignored.
- A host can still invent new round numbers (noted in apps/impress.md).
Files: crates/zyme-impress/src/{wire,host,join,game,tests}.rs, apps/impress.md

## [526] #922 — Workspace: the records ship publicly; §4.10 kept private (2026-12-10)
What: CONTEXT.md §4.10 now reads only "Kept privately by the author"; its text moved to the author's private ledger. The first link to the private zymeDraw or zymeGallery repo in each piece file carries a note, and the ruling is in decisions-log.md.
Where: burn/2026-12-10-public-prep via PR #942.
Choices:
- The note reads "(the author's earlier JavaScript version; private)".
- Mentions without a link stay unmarked.
Files: CONTEXT.md, decisions-log.md, components.md, apps/{gallery,z,promise,deck}.md, core/app-feel.md

## [519] #914 — Icons: one thin desktop set in both looks, and Print's icon (2026-12-09)
What: the desktop draws one thin set in both looks: each Plain drawing at twice the coordinates on a 48 viewBox, stroke 2. That covers the folder, Files, the Trash, Trash full and every app pin. Cut B is removed. Print gets its own icon (draft A, from #913) at both weights. The crate template inherits workspace lints (a follow-up to [497]).
Where: burn/2026-12-09-public-and-grids via PR #940.
Choices:
- The thin set sits flat in `icons/desktop/`, with its masks in `cut/`.
- Half-unit points were rounded at 48 in Brushes, Deck, Impress, Matte, Nodes and Orb; circle starts were left as they were.
- Three small solid marks stay filled.
- A test fails if an app icon has no desktop twin.
- zyme-app is now 0.50.0, zyme-shell 0.39.0 and zyme-print 0.2.1.
Files: crates/zyme-app/ui/icons/{apps,desktop}/, build/gen-icons, build/template/Cargo.toml, crates/zyme-shell/ui/desktop-icons.slint, crates/zyme-print/zyme-print.desktop, core/shell.md, decisions-log.md, components.md

## [525] #920 — Terminal: a first catalogue of creative folder commands (2026-12-09)
What: `core/terminal.md` drafts the terminal layer: 33 `zyme` verbs in eight families, the shared flags, chaining (folders, pipes, loops, recipes) and twelve first picks. It is design only, marked [leaning].
Where: burn/2026-12-09-public-and-grids via PR #933.
Choices:
- The log is `zyme-log.jsonl`.
- `--max` defaults to about 200 across a loop's generations.
- Recipes are `.recipe` files, one command per line.
- There is no components.md row.
Files: core/terminal.md

## [497] #876 — Workspace: undocumented_unsafe_blocks on for every crate (2026-12-09)
What: Clippy's `undocumented_unsafe_blocks` is on workspace-wide: `[workspace.lints]` in the root, and `[lints] workspace = true` in 30 crates. The history scan for secrets had already run (#912) and was not repeated.
Where: burn/2026-12-09-public-and-grids via PR #938.
Choices:
- Orb, Gallery, gallery-core and gallery-render keep their own lint tables, which differ (`unsafe_code` deny vs forbid), and name the lint there.
Files: Cargo.toml, crates/*/Cargo.toml

## [524] #919 — Grids fill the pane's width at every SIZE (2026-12-09)
What: grid cells stretch to `max(target, room / columns)`, so each line ends at the pane's edge; column thresholds are unchanged. This covers Files and its pickers, the Upscaler and Matte.
Where: burn/2026-12-09-public-and-grids via PR #939.
Choices:
- The rule stays local in each app, not in zyme-app.
- Matte was added: it has the same grid as the Upscaler.
- The right margin keeps today's gap.
- The Upscaler and Matte tiles keep their shape as they widen.
- Matte's and the Upscaler's build.rs emit Slint debug info in debug builds, for the tests.
Files: crates/zyme-files/ui/app.slint, crates/zyme-upscaler, crates/zyme-matte, apps/files.md, apps/upscaler.md, apps/matte.md

## [493] #872 — Workspace: a LICENSE file and THIRD-PARTY.md (2026-12-09)
What: the GPL-3.0 text at the root, `THIRD-PARTY.md` for every bundled asset, and a DEP-5 `copyright` file in each build/meta package. Assets whose source isn't recorded are listed for the author.
Where: burn/2026-12-09-public-and-grids via PR #937.
Choices:
- Sources still unknown: Deck's cardflip.mp3, plates and faces; Gallery's two textures (ambientCG names); the ISO's isolinux binaries.
- The crates' cargo-deb copyright is left to cargo-deb's default.
- The wallpaper named in the issue no longer exists.
Files: LICENSE, THIRD-PARTY.md, build/meta/*/usr/share/doc/*/copyright

## [517] #912 — Settings: documentation-range addresses in the network test fixture (2026-12-09)
What: the fixture's tailnet and LAN addresses are now 100.64.0.7 and 192.0.2.10, in the fixture and in its three assertions. The old values appear nowhere in the tree.
Where: burn/2026-12-09-public-and-grids via PR #935.
Choices: none.
Files: crates/zyme-settings/src/tests.rs

## [494] #873 — README, CONTRIBUTING and SECURITY.md, and the guard warns on fork PRs (2026-12-09)
What: the three public docs are added. On a fork PR the guard's record checks now warn instead of failing; the components.md version check still fails for everyone. This includes #875 ([496]).
Where: burn/2026-12-09-public-and-grids via PR #934.
Choices:
- Outside PRs are welcome for fixes and small changes before 1.0.
- There is no code of conduct.
- The README marks where screenshots go.
- Fork PRs are detected from the head repository's name, passed to the guard as `PR_FORK`.
- `.github/test_guard.py` has 6 tests, not yet run in CI.
Files: README.md, CONTRIBUTING.md, SECURITY.md, .github/guard.py, .github/workflows/guard.yml, .github/test_guard.py

## [488] #864 — Status rail shows the hover hint in ink, in Z and Promise (2026-12-09)
What: `AppWindow.rail-hint` replaces the rail's state text while it isn't empty, drawn in ink; the state stays muted. Z and Promise bind it to `hover-name`. The floating label and the Original look are unchanged.
Where: burn/2026-12-09-public-and-grids via PR #936.
Choices:
- The hint is a separate property, not a flag on `rail-state`.
- No version bumps.
- There is no Promise test; its binding is the same as Z's.
Files: crates/zyme-app/ui/theme.slint, crates/zyme-app/src/testing.rs, crates/zyme-z, crates/zyme-promise, core/tight-bevel.md, apps/z.md, apps/promise.md

## [473] #846 — zvm: hide the host's pointer over the VM window (2026-12-09)
What: zvm's three QEMU GTK displays use `show-cursor=off`, so only the guest's pointer shows. The installer stages haven't been checked by hand.
Where: burn/2026-12-09-public-and-grids via PR #921.
Choices: no reason for `show-cursor=on` was recorded anywhere, so it was changed.
Files: vm/zvm, vm/README.md

## [449] #801 — Workspace: remove dependencies nothing uses (2026-12-09)
What: `serde` is removed from zyme-gallery-core. `smithay-client-toolkit` in zyme-app stays, now commented as a feature pin.
Where: burn/2026-12-09-public-and-grids via PR #925.
Choices:
- sctk is kept: dropping it changes its features between `-p zyme-hello` and `--workspace`, which would rebuild Slint.
- machete's `md-5` hit in zyme-thumbs is a false positive.
Files: crates/zyme-gallery-core/Cargo.toml, crates/zyme-app/Cargo.toml, Cargo.lock

## [448] #796 — Files: tags only where the sidebar can show them (2026-12-09)
What: outside ~/Zyme, the inspector shows a picture's tags but takes no input: no field, no ×, no drops or tag keys. A line says why. Inside ~/Zyme nothing changes.
Where: burn/2026-12-09-public-and-grids via PR #928.
Choices:
- Option A, the issue's recommendation.
- "Inside" means any path under ~/Zyme.
- Removing a tag counts as input.
- The refusal message now names ~/Zyme.
Files: crates/zyme-files/src/{tagged,inspector,panes,tests}.rs, crates/zyme-files/ui/app.slint, apps/files.md

## [512] #896 — Desktop: lighter 2px outline desktop icons under the Original look (cut B) (8 December 2026)
What: Under Original (and a custom theme) the desktop's folder, Files' launcher and the Trash, empty and full, draw as cut B's 2px round outlines from new 48-unit sources in `ui/icons/desktop/original/`, written out as masks by `build/gen-icons`; Tight bevel keeps the Plain drawings, and `ZDesktopIcon` follows the look live. zyme-app 0.49.0, zyme-shell 0.38.0. Seen in offscreen renders, not yet in a booted session.
Where: feature/512-original-desktop-icons
Choices:
- The folder is `original/`, its masks in `original/cut/`; `gen-icons` reads each source's viewbox, so one `cut()` serves the 24-unit and 48-unit sets.
- `ZDesktopIcon` reads the look from the `Theme` global (`Theme.bevel`), as the rest of `@zyme` does: it is now a 48px box holding `ZDesktopPlainIcon` under Tight bevel or `ZDesktopOriginalIcon` otherwise, so a test can see which set is drawn.
- Tests: `ui_tests::the_desktop_icons_follow_the_look` counts each set's drawn icons through Original, Tight bevel, Custom and back; `zyme_app::icons`' `the_original_desktop_icons_are_cut_b` checks the sources hold the board's paths at 2px, round, unfilled, and their masks. `the_shell_rendered`'s `desktop` shot already covered the icons, so only its comment changed.
- Apps pinned to the desktop ([511]) keep their Plain icon in both looks: they are app icons, outside this Spec.
- zyme-shell is bumped with zyme-app (0.38.0), as #631 did for the cut icons, since the shell's desktop is where the change shows.
Files: `build/gen-icons`, `crates/zyme-app/ui/icons/desktop/original/`, `crates/zyme-app/ui/icons.slint`, `crates/zyme-app/src/icons.rs`, `crates/zyme-shell/{src/ui_tests.rs,ui/desktop-icons.slint}`, `crates/zyme-{app,shell}/Cargo.toml`, `Cargo.lock`, `core/shell.md`, `components.md`, `decisions-log.md`

## [511] #895 — Desktop: pin an app from the start menu (Add to desktop) (8 December 2026)
What: Right-click an app in the start menu ▸ Add to desktop (after Pin to taskbar, above Show documentation; Remove from desktop once there, the menu staying open) puts it on the desktop as its Plain icon at 48px (its glyph where it has none), kept in a new `desktop` area of `settings.json` (`zyme_settings::desktop`). It opens or raises its app as a taskbar pin does; its menu is Open, Remove from desktop, Show documentation, and Delete removes it too. zyme-shell 0.37.0, zyme-settings 0.46.0. Not yet seen in a booted session.
Where: feature/511-desktop-app-pins
Choices:
- The area's field is `pins` (`"desktop": { "pins": ["zyme-files"] }`), as `taskbar.pins`. In the layout file a pin's cell is kept under a new `apps` map by `.desktop` id, beside `library` and `trash` (version stays 1; an older shell ignores the field).
- Order: launcher, Trash, pinned apps in the order added, then `~/Desktop`'s files. At the shell's start the pins are laid out in that order with nothing written; a pin added while it runs takes the first free cell, column-first, and the layout is saved.
- A selection mixing pins and files: Delete (or the menu's Move to trash) takes the pins off the desktop and trashes the files. Copy, Cut and drags out carry only the files, and a drag holding a pin goes into no folder.
- Show documentation on a pinned app opens the app's own entry, the one the start menu offers. Its glyph, where it has no icon, is drawn in ink rather than a file's muted.
- `PinMenu` gains `open-app` (the start menu's, with the desktop item) beside `open` (the taskbar's, without). The user docs (`shell/start-menu`, `shell/index`) say how to add and remove one.
Files: `crates/zyme-settings/src/{desktop.rs,lib.rs}`, `crates/zyme-shell/src/{desktop.rs,arrange.rs,pins.rs,wallpaper.rs,main.rs,ui_tests.rs}`, `crates/zyme-shell/ui/{desktop-icons.slint,pin-menu.slint,desktop.slint,panels.slint,state.slint,theme.slint}`, `crates/zyme-shell/docs/shell/{start-menu.md,index.md}`, `crates/zyme-{shell,settings}/Cargo.toml`, `Cargo.lock`, `core/shell.md`, `components.md`

## [509] #893 — Impress: the results show every tied winner and every name whole (8 December 2026)
What: A tie now stands one winner at a time at the plinth's full size, in the canvas's shape, with a row of every tied winner's thumbnail under it; a click or ← and → (only with no picture open) switches which stands, however many tie. Names are never elided on the results, the opening or the lobby: the side's names shrink 2 px at a time and wrap past 18 px, the rest's names shrink to 11 px then break, the WINS line has a line of its own and wraps. The reported cut-off picture did not reproduce: rendered on Qt at 1280 × 800 and at the minimum, in both looks, every tied picture stood whole. What was cut was the names (the side's, elided, and anyone past a third winner reduced to "and 2 more") and the WINS line, elided at the minimum. zyme-impress 0.11.1.
Where: fix/509-impress-results-ties
Choices:
- The thumbnail row sits under the base's band, as wide as the plinth: 42 px high in the canvas's shape (56 × 42 for landscape), 8 px apart, shrinking so any number keeps to the plinth's width. Each has a 3 px lime foot to mark it a winner, and the one standing has a lime frame. The plinth takes its shape from the picture handed in (4:3 before one comes).
- Names: the side shrinks the winners' names to 18 px, then wraps between names. A row in THE REST shrinks from 14 to 11 px, then breaks onto a second line. "yours" and "View larger" move under the name, and the mean keeps a 72 px column. Names are measured by hidden texts at 100 px with no least size, so the window's minimum never counts them.
- A tie of 4 or more sets every name together, "ann, bo, cy, di and eli". "and 2 more" is gone.
- The WINS line moves above End and Next round so it can wrap. The results' minimum height grows 24 px (658 → 682 in Original, 698 → 722 in Tight bevel), and more only when wins or names wrap at the least width. The minimum width is unchanged at 826. Settings' 912 px is untouched.
- Names in the lobby, in the opening's rounds and on the opened picture wrap instead of eliding. Version 0.11.0 → 0.11.1 (a behaviour change, no API).
Files: `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/src/{window.rs,showing.rs,window_tests.rs}`, `crates/zyme-impress/docs/impress/index.md`, `crates/zyme-impress/Cargo.toml`, `Cargo.lock`, `apps/impress.md`, `components.md`

## [508] #892 — Impress: the host picks the canvas shape, landscape 4:3 by default, portrait 4:3 or square (8 December 2026)
What: The host picks the canvas's shape beside the toolset, in the lobby and Settings under CANVAS: Landscape 4:3 (2000 × 1500, the default), Portrait 3:4 (1500 × 2000) or Square 1:1 (2000 × 2000). It is kept as `canvas` in `impress.json` (missing reads as landscape) and sent with the deal on wire version 5, so a version-4 machine is refused at hello. Every machine builds and hands in that size; the building says the ratio, the lobby line the words. zyme-impress 0.11.0. Replaces the [decided] "one square for everyone" by the author's ruling (decisions-log, 7 December 2026). Not yet looked at on a display.
Where: feature/508-impress-canvas-shape
Choices:
- Words: the choosers say "Landscape 4:3", "Portrait 3:4", "Square 1:1" (width to height, so portrait is 3:4). The lobby line says them lower-cased, between toolset and keep: "Full tools · landscape 4:3 · saves your own". The building's top bar says only the ratio ("4:3", "3:4", "1:1"), between FULL TOOLS and the SAVES label: "LANDSCAPE 4:3" widened the window's least by 60 px in Full, the ratio by 20 px and only once "Handed in" shows (826 → 846).
- The CANVAS chooser sits between TOOLS and SAVED PICTURES, a single row like the toolset's (the labels fit at 452 px). Settings open now needs 912 px of height (822 before). The minimum-size test passes, but that is taller than a 1280 × 800 screen; the Settings panel wants to scroll (not done here).
- A portrait canvas is framed like any canvas: `Camera::fit` at 0.9 of the view, centred, pasteboard either side. `set_up` now takes the old camera's view size rather than the whole camera, since the camera holds the canvas's size.
- The results' 36 px list thumbnails go from `cover` to `contain` on the pasteboard tone. The plinth was already `contain` in a square, so a non-square picture is letterboxed there until [509]. `building::SIDE` gives way to `wire::Shape::size()` (`wire::LONG`, `SHORT`).
- The headless test is `window_tests::the_host_picks_the_canvas_shape_and_every_hand_in_has_it`, two `Game`s over loopback, one round in each shape. There is also a bench test of every toolset × shape (Promise's ground at that size, a landing centred), and library tests for the deal's field, the version-4 refusal and `impress.json`.
Files: `crates/zyme-impress/src/{wire.rs,deal.rs,rules.rs,join.rs,lib.rs,building.rs,bench.rs,game.rs,window.rs,rehearsal.rs,tests.rs,window_tests.rs}`, `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/docs/impress/index.md`, `crates/zyme-impress/Cargo.toml`, `Cargo.lock`, `apps/impress.md`, `components.md`, `decisions-log.md`

## [507] #891 — cargo-deny advisories: a dependency has a RustSec advisory (8 December 2026)
What: `Cargo.lock` moves serde_json 1.0.154 → 1.0.157, the patched release for RUSTSEC-2026-0649 and RUSTSEC-2026-0650, and pin-project-lite 0.2.17 → 0.2.19, off the yanked version the same run warned about. `cargo deny check advisories` and `cargo deny check bans licenses sources` both pass.
Where: fix/507-serde-json-advisory
Choices:
- Updated by `cargo update -p serde_json -p pin-project-lite` rather than `--precise`, so each takes its newest compatible release. No other crate moved.
- The yanked pin-project-lite was fixed in the same PR: it was a warning in the issue's log, and the fix is the same one-line lockfile update.
- No `ignore` in `deny.toml`: a patched version exists. No crate version bumps, since no behaviour or API changed.
Files: `Cargo.lock`

## [510] #894 — Icons: a desktop set for the Original look, drawn in Paper (8 December 2026)
What: A rumination settled with the author on 7 December. Under Original, the desktop's large icons (the folder/Files launcher, Trash and Trash full) get a 2px outline at 48px with no fills. Tight bevel keeps Plain. Three corner and line-end cuts are drawn in Paper on the page "Icons — Original desktop (draft)": A, square with butt ends; B, slightly round with round ends; C, square with round ends.
Where: closed, spawned #896
Choices:
- Desktop icons only, not the panel or the apps.
- A 2px stroke.
- Outline only, with no fills.
- Try all three corner cuts in a booted session before choosing. #896 ([512]) builds them behind a temporary trial switch in Settings, and a follow-up removes the switch and the cuts not kept.
Files: none

## [506] #890 — Impress: the host chooses which compositions are saved: only your own, your own and the winner, or every one (7 December 2026)
What: The host now chooses which finished pictures every machine saves: **Only your own**, **Your own and the winner** (the default, as before) or **Every composition**. The choice is stored as `keep` in `impress.json` (zyme-impress 0.10.0) and travels as a field of the deal on wire version 4, so a version-3 player is refused at hello. It is set under SAVED PICTURES in the host's lobby and in Settings. The building and the lobby line name it, and the plinth's base says SAVED ON EVERY MACHINE only when the winner is saved. Under `all`, other players' pictures are saved as `impress-<stamp>-<maker>.png`. Tests: a three-machine loopback round under each choice checks every output folder, plus a version-3 refusal and a window test of two `Game`s. Not yet looked at on a display.
Where: fix/506-impress-keep
Choices:
- The heading is SAVED PICTURES. The building's label is "SAVES YOUR OWN" / "SAVES YOURS + THE WINNER" / "SAVES EVERY ONE", which sits beside "FULL TOOLS". The lobby line appends "Full tools · saves your own" once a round is dealt.
- The three buttons are stacked one per line, not in a row, using a `stacked` switch on the shared `ToolsetChooser` (which also gained a `title`). At the window's 452 px minimum, the spec's labels don't fit on one row: the minimum-size test cut "Every composition" off. Shortening the labels would have broken the spec's wording.
- File names under `all`: the winner is still `impress-win-<stamp>.png`, saved once, and anyone else's is `impress-<stamp>-<maker>.png`. To make a name file-safe (`join::file_safe`), letters and digits are kept, every other run becomes one `-`, and an empty result becomes "player".
- `join::keep_winners` became `join::keep_results(rows, pictures, you, keep, folder)`, so the library decides what is saved and the loopback test exercises the same code the window uses. The settings functions are `zyme_impress::saving` / `keep_saving` (`keep_keep` read badly).
- The wire version goes 3 → 4 and the crate version 0.9.0 → 0.10.0, with the components.md version column updated to match.
Files: `crates/zyme-impress/src/{wire.rs,deal.rs,rules.rs,join.rs,lib.rs,game.rs,window.rs,rehearsal.rs,tests.rs,window_tests.rs}`, `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/docs/impress/index.md`, `crates/zyme-impress/Cargo.toml`, `Cargo.lock`, `apps/impress.md`, `components.md`

## [513] #902 — CI: optimise Deck and the workspace crates its tests drive, so test builds stop spending 20 minutes at opt-level 0 (8 December 2026)
What: `zyme-deck`, `zyme-upscaler`, `zyme-io` and `zyme-matte` build at `opt-level = 3` in the dev profile, beside zyme-format and zyme-canvas. CI's "fmt, clippy, test" job: 23m07s on this PR (run 47994725071) against 36m55s before; Deck's main tests 218.66 s against 1227.79 s.
Where: fix/513-deck-opt-level
Choices:
- The comment above the per-package tables now names the two groups: the image-heavy path crates the apps share (format, canvas) and the crates whose tests dominate CI time (deck, upscaler, io, matte).
- All four crates kept: the test build grew 5m35s → 8m35s and Clippy 4m22s → 5m10s in all, which the log can't split per crate, against ~17 min saved on Deck's tests alone, so neither zyme-io nor zyme-matte visibly outweighs what it saves.
- No version bumps, no test or workflow changes: no crate's behaviour or API changed.
Files: `Cargo.toml`, `core/distro.md`, `WORKLOG.md`

## [492] #871 — Settings: Pull's default server is the public image server, not the author's tailnet host (7 December 2026)
What: `zyme_settings::pull::DEFAULT` is `https://pull.zymeresearch.com/favorites/`, the public image server's favourites folder, where it was a host on the author's tailnet. Settings ▸ Network preloads it and Files' Pull fetches from it, so a pull works on any machine with a network.
Where: fix/871-pull-default-public-server
Choices:
- The server was up when this was worked (its `index.json` lists 961 pictures, read by `zyme_io::pull::list` as it is), so the Spec's empty-default fallback and Pull's "no server is set" wording weren't needed and aren't built.
- No version bump: the default's value changed, not `zyme-settings`' behaviour or API. A machine with nothing saved follows the new default; one that saved the old address by hand keeps it until Reset.
- A test holds the default to an `https://` folder address that isn't a tailnet host.
- The old host stays in `WORKLOG-2026-10.md`, the decisions log's history and #288, as the issue accepts. A decisions-log entry records the move to the public server.
- This issue and #880 both carry `[492]`; the entry keeps the issue's own title.
Files: `crates/zyme-settings/src/pull.rs`, `crates/zyme-files/src/pull.rs`, `apps/settings.md`, `decisions-log.md`

## [505] #889 — Files: Pull reads a sharded server, so a pull from the public pool never downloads the whole list (7 December 2026)
What: `zyme_io::pull::read` (zyme-io 0.17.0) checks for a `pool.json` first, then falls back to `index.json`, then the listing. A sharded server becomes `Server::Sharded(Pool { count, shards })`, and `shard` reads one shard's `index.json`. Files' Pull (0.38.0) draws shards in a random order, takes a few new pictures from each, and reads no shard list it doesn't need. Each picture lands flat under its server name, and its `fetched` URL includes the shard. Settings ▸ Network's Test (0.45.0) reports a sharded server's size from `pool.json`'s `count`. Flat servers work as before. Tests cover a sharded server on 127.0.0.1 in zyme-files and zyme-settings.
Where: fix/505-sharded-pull
Choices:
- Pictures are spread across shards, not drawn shard by shard for each picture. The shards go in a random order, and each gives at most a count's eighth (`SPREAD = 8`, at least one), picked at random from its new names. So 50 pictures read about eight shard lists of ~1,600 names, and 1 picture reads one. Drawing a fresh shard for every picture would read up to 50 lists for a pull of 50.
- The first shard list that can't be read is reported once as `Failed` and stops the reading. The pictures already taken are still fetched; if none were taken, the pull ends there. This avoids 256 failures, or 256 timeouts, against a server that has gone away after `pool.json`.
- A shard name must be exactly two ASCII letters or digits, and repeats are dropped. A `pool.json` without a numeric `count` or a `shards` array isn't treated as a pool, so the server is read as flat. `v` is ignored.
- `Started.new` for a sharded pull counts the new names in the shards that were read. It is below the count asked only when every shard ran out, so the "only N were new" note still means what it says. A cancel during the shard reads stops further reads.
- Versions bumped: zyme-io 0.16.0 → 0.17.0 (new API), zyme-files 0.37.0 → 0.38.0 and zyme-settings 0.44.0 → 0.45.0 (new behaviour). components.md is updated to match. A flat server now gets one extra request per pull, for `pool.json`, which returns 404.
Files: `crates/zyme-io/src/pull.rs`, `crates/zyme-files/src/pull.rs`, `crates/zyme-settings/src/{pull_page.rs,tests.rs}`, `apps/files.md`, `apps/settings.md`, `components.md`, the three `Cargo.toml`s, `Cargo.lock`

## [504] #888 — Session: drag out an area to screenshot, on Shift+Print and Super+Shift+A (7 December 2026)
What: `zyme-screenshot --area` (zyme-session 0.26.0) has `slurp` draw a selection, then captures only that area with `grim -g`. Like [503]'s full-screen shot, it goes to `~/Screenshots/screenshot_YYYYMMDD_HHMMSS.png` and the clipboard. Esc or a right-click during the drag saves and copies nothing. Shift+Print and Super+Shift+A run it from the base's `[command]`, the deb depends on `slurp`, and the Docs pages, Settings' bind list and the Keys sheet now include the area keys. Not yet seen in a booted session.
Where: fix/504-area-screenshot
Choices:
- `slurp` runs with its default colours. The theme's ground lives in `settings.json`, which a shell script can't read simply.
- slurp runs before anything is made, so a cancelled drag leaves no folder or file and the file name's time is when the drag ended. A cancel prints "cancelled, nothing taken" on stderr and exits 1. Any argument other than a lone `--area` is still refused (exit 2).
- Two more separate bindings, `binding_screenshot_area = <shift> KEY_SYSRQ` and `binding_screenshot_area_second = <super> <shift> KEY_A`, in the same form as [503]'s. In Settings' `BINDS` they are "Area screenshot" and "Area screenshot (second key)" in the SESSION group, so the Keys sheet's left column grows to six and twenty rows, five taller than the right: the balance test now allows five rather than three, and the sheet still fits a 768px screen (its UI test passes). Shift+Print passes the bind check because Print types nothing.
- Version bumps: zyme-session 0.25.0 → 0.26.0 (a new mode, keys and depend) and zyme-settings 0.43.0 → 0.44.0 (two new binds on its page), as [503] did. zyme-shell is unchanged apart from its tests. Settings' window test grows from 460 to 520 px tall, so Terminal's row stays in view.
Files: `crates/zyme-session/{zyme-screenshot,wayfire.ini,Cargo.toml,docs/screenshots/index.md}`, `crates/zyme-settings/{src/keys.rs,src/tests.rs,docs/settings/index.md,Cargo.toml}`, `crates/zyme-shell/src/keys_sheet.rs`, `components.md`, `Cargo.lock`

## [503] #887 — Session: full-screen screenshots on Print and Super+Shift+S, saved to ~/Screenshots (7 December 2026)
What: `zyme-session` 0.25.0 ships `zyme-screenshot`, a shell script that takes the whole screen (every output) through `grim`. Each shot goes to `~/Screenshots/screenshot_YYYYMMDD_HHMMSS.png` and onto the clipboard as `image/png` through `wl-copy`, with no notification. Print and Super+Shift+S run it from the base's `[command]`; the deb now depends on `grim` and `wl-clipboard` and ships a Docs page, `screenshots`.
Where: fix/503-full-screen-screenshots
Choices:
- A POSIX shell script, not Rust, as the Spec allows; [504] can add an area argument to it. Any argument is refused for now (exit 2), and a second shot in the same second is saved as `_2`, then `_3`, rather than overwriting the first. It prints the saved path, for a terminal.
- Two separate bindings, `binding_screenshot = KEY_SYSRQ` and `binding_screenshot_second = <super> <shift> KEY_S`, each running the script, rather than one activator with `|`. Each bind then has its own line, in the same form as the other launch keys.
- Both keys are in Settings' `BINDS` (zyme-settings 0.43.0) as "Screenshot" and "Screenshot (second key)" in the SESSION group, so the Keys sheet (Super+/) and Windows & keys list them and can change them. Print is allowed alone, like the media keys, and reads as "Print". The sheet's left column grows by two rows.
- The Docs group is `screenshots` (`/usr/share/zyme/docs/screenshots/index.md`). The keys are added to Settings' Keys list and the shell's Docs page too.
- Version bumps: zyme-session 0.24.0 → 0.25.0 (new script, keys and depends), zyme-settings 0.42.0 → 0.43.0 (two new binds on its page). zyme-shell is unchanged apart from a comment and its test.
Files: `crates/zyme-session/{zyme-screenshot,wayfire.ini,Cargo.toml,docs/screenshots/index.md}`, `crates/zyme-settings/{src/keys.rs,src/tests.rs,docs/settings/index.md,Cargo.toml}`, `crates/zyme-shell/{src/keys_sheet.rs,docs/shell/index.md}`, `components.md`, `Cargo.lock`

## [502] #883 — Impress: the results as Plinth, a picture opened, and the tool icons (6 December 2026)
What: Impress 0.9.0's results are the author's design A, Plinth. The winning picture stands large on a lime base ("SAVED ON EVERY MACHINE"), a tie's two or three side by side. Beside it are the name, mean and stars ("that's you!" on the winner's machine), the rest in a scrolling list, and the foot. A click on any picture opens it over the results (A′): ← → and the arrow keys step through in rank order, and Esc, ✕ or the scrim close it. The tools column shows the Plain icons through `ZToolKey`, and the opt-in render test now shoots every screen, ties and a table of 12 included.
Where: feature/502-impress-plinth
Choices:
- Sizes below 1280 × 800: the plinth's side is the smallest of three: the height less 150 px, the width less a 360 px side column, and 44% of the width. It never goes under 200 px, and the list keeps four rows (Plinth asks 640 × 568, inside the building's 826 × 735). The page is laid out by hand with a fixed least size, because a layout's child sized from the layout itself is a binding loop.
- A tie divides the single plinth's width (two at 274 px, three at 179 px at 1280 × 800) and stands on one shared base, so both base texts fit. The names are set at 60% size. With nobody rated, the top picture stands alone under NO WINNER.
- The opened picture has no animation (Impress has no `reduced_motion`), and the arrows wrap from the last picture to the first. Its scrim and keys are near-black and light whatever the theme. The base text is `Theme.dark-ink`, so it reads on the lime in a light theme too.
- Each result carries a 1000 px picture beside its 192 px thumbnail (`showing::LARGE`). The rows are put up only when the results change, via a stamp like the menu bar's, and new results close an opened picture. The list is a `Flickable` with `@zyme`'s `ZScrollBar`. The `TallyRow` list gave way to one foot line, `tally_line`.
- Bumped 0.8.0 → 0.9.0 (a new results screen). The name asks for bold, but only Inter Regular ships, so it draws regular unless a bold Inter is installed.
Files: `crates/zyme-impress/{Cargo.toml,ui/app.slint,src/showing.rs,src/window.rs,src/window_tests.rs,src/bench.rs}`, `apps/impress.md`, `components.md`, `Cargo.lock`

## [412] #722 — Core: the UX gap scout charter, kept in the repo (6 December 2026)
What: `core/ux-scout-charter.md` holds the charter for the planned nightly UX gap scout, as drafted from the author's call of 25 November: its purpose, the philosophy and four tests it checks each idea against, its order of work, and how its pull requests are batched, labelled and limited.
Where: docs/ux-scout-charter
Choices:
- Copied word for word; only the repo's front matter added (`status: draft`) and the source files written as code paths.
- Kept the PR of 25 November (#721), rebased onto master, rather than a new `fix/412-…` branch.
Files: `core/ux-scout-charter.md`

## [386] #673 — Settings: the first change to window opacity or blur drops the title bar of apps already open (6 December 2026)
What: A third look, now in a booted live session, recorded and not fixed. The first opacity change and the first Blur toggle kept every open window's bar, with OWN TITLE BARS off and on. The one drop seen: windows opened with the switch off and still open after it went on lose Wayfire's bar at their next maximise or snap, and are left with none. Findings in `core/title-bar.md` §4; #673 closed with them by the author's ruling.
Where: fix/386-title-bar-first-opacity
Choices:
- Reproduced in `zvm live`'s machine rather than headless: the 20261206 ISO, headless with GL plus a QMP socket, a throwaway SSH key copied in from tty2 over 9p, screenshots by `grim`, clicks through the `usb-tablet`; a fresh boot for each of four runs, so each change really was the session's first.
- Drove the changes both ways: written into `settings.json` as Settings writes them, and from Settings' own WINDOWS slider and WINDOWS BLUR switch.
- Changed no code: the bug as reported didn't happen, and the drop that did (Wayfire's `ignore_views` meeting a window drawing no bar of its own, at a tile change) has no simple fix. Making open windows take their own bar live flips Qt's frameless flag on a shown window and undoes "a window keeps the bar it opened with" (§2, decided). Wayfire's matcher can't tell the two kinds of window apart. Both are left for the author.
- Rewrote the piece file's §4 item in place, keeping the earlier headless findings in short, and noted that Wayfire's bar on a Zyme app is faintly see-through at any opacity.
Files: `core/title-bar.md`

## [422] #743 — Deck: what "finished" means for 1.0 (6 December 2026)
What: Closed by the author's ruling: Deck is done for 1.0. Everything it flagged had landed (the cards #572–#576, Deeper #577, Foundry #633–#635, and the fourteen gap issues of 28 November); anything further is ordinary issues.
Where: closed-no-action
Choices: none
Files: none

## [501] #882 — Branding: os-release and /etc/issue name the system ZymeOS, not Debian (6 December 2026)
What: New `zyme-branding` 0.1.0 (a dependency of `zyme-desktop` 0.23.0) ships Zyme's `/usr/lib/os-release`, `/etc/issue` and `/etc/issue.net`, Debian's diverted beside them, so fastfetch ("OS: ZymeOS x86_64"), `lsb_release` and the consoles say ZymeOS. GRUB keeps Debian's name.
Where: fix/501-os-release
Choices:
- A package of its own rather than inside `zyme-splash`, whose name would mislead.
- `ID=zyme` with `ID_LIKE=debian`, Debian's `VERSION_ID` and `VERSION_CODENAME=trixie` kept: nothing Zyme ships reads `ID`, live-build reads only `VERSION_ID`, the installer has its own branding. No URLs until the repository is public.
- Divert by copying to `<file>.debian` then `dpkg-divert --no-rename` (dpkg warns that renaming an essential package's file leaves it missing for a moment); plain files, not conffiles, since `/etc/issue` is `base-files`' conffile and a diverted one made dpkg stop to ask.
- The postinst relinks `/etc/os-release` where it's a plain file: live-build copies Debian's there while building, which would have hidden ours on the ISO and every install from it.
- `/etc/default/grub.d/zyme-distributor.cfg` pins `GRUB_DISTRIBUTOR=Debian`: Debian's default takes it from os-release's `NAME`, and it names `EFI/debian`, where the signed shim and GRUB live; in the container it would otherwise have become "ZymeOS".
Files: `build/meta/zyme-branding/{DEBIAN/{control,conffiles,preinst,postinst,postrm},usr/lib/os-release,etc/issue,etc/issue.net,etc/default/grub.d/zyme-distributor.cfg}`, `build/meta/zyme-desktop/DEBIAN/control`, `core/distro.md`, `components.md`

## [492] #880 — Boot splash: the ZymeOS start-up animation in Plymouth (6 December 2026)
What: New `zyme-splash` 0.1.0 (a dependency of `zyme-desktop` 0.22.0) plays the author's start-up animation as the Plymouth boot splash, on the live ISO and installed systems: the mark wobbles in, "ZymeOS" fades in, and the logo holds, centred at a seventh of the screen's width on `#1a1a1a`, until Wayfire draws.
Where: feature/492-boot-splash
Choices:
- Script plugin: the only Plymouth plugin that plays a sequence once and holds it (the others loop a throbber). The wordmark is one picture faded from a per-frame opacity table, since in the frames it is the finished wordmark at one opacity each; the mark is 152 frames cropped to its 256 px box; the identical hold frames are dropped. 4 MB for all three sizes, from `build/gen-splash`; the 31 MB of source frames stay out of git.
- A seventh of the width, against the desktop logo's default eighth, and never above the 875 px it was rendered at; full, half and quarter sets with the smallest at least as wide drawn, so nothing shrinks by more than half (the wallpaper logo's rule).
- `plymouth quit --retain-splash` (a drop-in on `plymouth-quit.service`) keeps the logo up until Wayfire takes tty1's display; quitting early jumps to the finished logo; passphrase, question and message prompts draw under the logo so a boot never waits unseen.
- `splash` on the live line in `build/live/auto/config`; installed systems through `/etc/default/grub.d/zyme-splash.cfg`, which adds it only when Calamares' grubcfg hasn't. The postinst sets the theme with `plymouth-set-default-theme` (Debian's way; it edits `/etc/plymouth/plymouthd.conf`) and rebuilds the initramfs.
- Rendered at 60 frames a second (`global.fps` in `zyme.script`): 2.8 s to the finished logo. Plymouth refreshes at 50 Hz, so a frame in six is skipped rather than slowing it down. It doesn't follow Settings' logo size or a light ground yet.
Files: `build/gen-splash`, `build/meta/zyme-splash/{DEBIAN/{control,conffiles,postinst,postrm},etc/default/grub.d/zyme-splash.cfg,usr/lib/systemd/system/plymouth-quit.service.d/zyme-splash.conf,usr/share/plymouth/themes/zyme/}`, `build/meta/zyme-desktop/DEBIAN/control`, `build/live/auto/config`, `core/distro.md`, `components.md`

## [491] #869 — Fastfetch: the ZymeOS mark as its logo, in zyme-tools (6 December 2026)
What: `zyme-tools` 0.2.0 depends on `fastfetch` and ships the ZymeOS mark as a 36 × 17 half-block logo (`/usr/share/zyme/fastfetch/logo.txt`) with a system config pointing fastfetch at it (`/etc/xdg/fastfetch/config.jsonc`). Run on demand; the person's own config still wins.
Where: fix/491-fastfetch-logo
Choices:
- The mark alone, not the wordmark: "ZymeOS" in the serif would need about 90 columns to read, wider than the summary beside it, and the title line already names the machine.
- Half-blocks (`▀▄█`) over an ASCII density ramp: they keep the inner ring solid and the centre open at 36 columns; the ramp smudged the ring into `%#`. Made once from the art with Pillow (Lanczos to 36 × 34, threshold 110); the script isn't kept, the steps are in `core/distro.md`.
- White for the logo and the keys, as the art's light grey on black; no accent colour.
- Modules listed in the config (fastfetch prints none without them): OS, kernel, uptime, packages, shell, display, window manager, terminal, CPU, GPU, memory, disks and the colour bars.
- Nothing runs it when a terminal opens; the OS line still says Debian until #300's `os-release` work.
Files: `build/meta/zyme-tools/{DEBIAN/control,DEBIAN/conffiles,etc/xdg/fastfetch/config.jsonc,usr/share/zyme/fastfetch/logo.txt}`, `core/distro.md`, `components.md`

## [490] #863 — Custom themes build on Original, not Tight bevel: layout, metrics and fallbacks follow Original (2026-12-04)
What: Under a custom theme `Theme.bevel` is false, so apps and the shell take Original's layout and measures with the theme's pictures in each element's own place, and anything without a picture is drawn exactly as Original; a custom look with no theme found, and deleting the theme in use, now fall back to Original. Own title bars stay on by default under a custom theme; the template, the gallery thumbnails and the Themes docs page follow Original. Brought up to master on 6 December 2026 (the Plain icons, Brushes): this branch's entries renumbered [478]–[490] after master's [475]–[477], `zyme-app` 0.48.0 and `zyme-shell` 0.36.0.
Where: feature/475-collage-theme
Choices:
- `bevel()` split (zyme-app and Settings' `Look`): `bevel()` is Tight bevel alone (drawing, measures, the grip), and new `own_title_bars()` (Tight bevel and custom) decides the title bars' default in `title_bar::default_for` and `TitleBars::own`.
- Pictures on Original's elements: `ZButton` fills with its picture (no hairline or wash); the shell's Original top bar, taskbar, start button, task cells and scroll arrows take `top-bar`, `taskbar`, `start-key`, `task-cell` and `button` pictures, their text in the picture's ink, the bars washed whole where busy. Original's start menu text takes the panel's ink. Every ink binding resolves to the old `Theme.ink`/`Theme.muted` outside a custom theme.
- Tight-bevel-only elements: the frame (Original has only a 1px border) is drawn behind the whole window, showing under a title bar with no picture, with the app area on the window ground; the occupied workspace keys, Files' tag key caps and the start menu's Enter chip draw the button picture in Original's box; the status rail, corner mark, grip and Tight bevel's channels have no picture and are simply absent, as in Original.
- Template (`ELEMENTS`) set to Original's metrics at 2×: top bar 88 tall, title bar 40, button and button-pressed 60, start key 104 × 88, task cell 88 × 88, taskbar 1696 wide from x 224; frame from y 160. The thumbnail's `MINI` is Original's layout: frame behind the window, panels edge to edge, the taskbar full width under the start key and a cell. Built-in `LookPreview`s are unchanged.
- Before/after: the ignored offscreen renders (Files, Hello, Orb, Promise, Terminal, Brush Designer, Deck, Z, and the shell's `the_shell_rendered`) compared pixel for pixel for Original and Tight bevel. No version bumps.
Files: `crates/zyme-app/src/{look,title_bar,custom_theme,testing}.rs`, `crates/zyme-app/ui/{theme,controls}.slint`, `crates/zyme-files/ui/app.slint`, `crates/zyme-shell/ui/{bar-ground,bar,taskbar,start-menu}.slint`, `crates/zyme-shell/src/{main,wallpaper,ui_tests}.rs`, `crates/zyme-settings/src/{theme,title_bars,background_page,tests}.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/docs/settings/themes.md`

## [489] #862 — Themes: remove sketch (gallery starts with Original, Tight bevel, New theme), clearer Tint, a Themes page in Docs (2026-12-04)
What: No custom theme ships: `sketch.png`, its install and `DEFAULT`/`DEFAULT_CUSTOM` are gone, and a custom look with no theme named (or one not installed, or the one in use deleted) is Tight bevel. The gallery ends in a New theme card, a theme's thumbnail is tinted while its Tint is on with a muted line under TINT saying what it does, each card is one clipped outline round thumbnail and name (the author's VM report: thumbnail past the top edge, outline through the label), and Docs has Settings ▸ Themes.
Where: feature/475-collage-theme
Choices:
- The New button is dropped: the New theme card (a "+" over "New theme", same frame, id empty, `ThemeCard.new`) calls the same `theme-new`; Edit, Duplicate, Delete and Show in Files stay.
- Fallback: `zyme_app::look::stored` and the shell's look check the name is plain and found; `zyme_settings::theme::Theme::look` (no file access) checks only that one is named, and `forget_custom_theme` writes `tight-bevel` when the deleted theme was in use. The debug-build `crates/zyme-app/themes/` folder is no longer searched; `/usr/share/zyme/themes` still is.
- Tests use `zyme_app::testing::fixture_sheet` (plain dark paper, a light line 4px in, `FIXTURE_GROUND` #2b241c), and `fixture_themes()` writes it as `fixture.png` to a temp folder searched last (test builds only); the shell's dev-deps take zyme-app's `testing` feature for it. `busy.png` stays a file, moved with its generator (trimmed to `make-busy.py`, same bytes) to `crates/zyme-app/fixtures/`.
- Card frame: 6px padding, picture 112 × 70, 20px label, the outline drawn last over a clipping card, hairline/hover/2px chosen at one size; a test checks every card's outline is the card and its thumbnail and name sit inside the 2px border. Tint's line sits under the switch, aligned with the controls, wrapping.
- Docs page is `crates/zyme-settings/docs/settings/themes.md` (Settings' group, packaged by the existing glob), linked from Settings' docs page; no Settings ▸ Docs link added, as no Settings page links to Docs.
Files: `crates/zyme-app/src/{custom_theme,look,testing}.rs`, `crates/zyme-app/fixtures/`, `crates/zyme-settings/src/{background_page,theme,sheet,tests}.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/docs/settings/{index,themes}.md`, `crates/zyme-settings/Cargo.toml`, `crates/zyme-shell/{Cargo.toml,src/{main,wallpaper,ui_tests}.rs}`, `components.md`

## [486] #859 — Every app paints its grounds and panels through the shared custom-theme areas; auto ink judges by the worst spots (2026-12-03)
What: All 18 remaining apps set `custom-ground` and draw their side panels as `ZSidePanel`s, their pasteboards giving way to the app ground, and their text on those areas takes the area's ink; Original and Tight bevel draw exactly as before. Auto ink now picks the ink whose worse contrast against the band's lightest and darkest tenth is higher, washing under 3:1 or when busy, so a bright streak under a label counts.
Where: feature/475-collage-theme
Choices:
- Panels: left — Docs' list, Files' places, Brush Designer's brushes, Promise's and Impress's tools, Orb's Tab panel (floating over the wall, the only panel); right — Files' inspector, Brush Designer's recipe, Promise's right side, Impress's dials and layers, Deck's panel, and the option columns of Shotgun, Matte, Upscaler, Lite and Print. Ground — everything else: Look's strip, Viz's bars, Nodes' graph, Hello's page, Write's and Terminal's bars, and every pasteboard or void (made transparent; Deck's pages over the canvas and its full-window opening and editor draw `ZAppGround`, as `CanvasView` does).
- Content stays solid: the terminal's grid and Write's text get a `Theme.window-ground` backing under a custom theme only; pictures, Viz's board, Orb's wall, Print's sheet, Nodes' boxes, cards, the Brush Designer's test sheet, Deck's opening and editor sheets, and Files' large view are untouched.
- Floating sheets stay solid in every look, as Z's settings panel does: Viz's board settings, the settings panels of Shotgun, Matte, Promise and Impress, Upscaler's warning, Promise's Image sheets, Lite's licence, Deck's overlay and zoom, and hover tips; their labels take `Theme.muted` explicitly (`SheetLabel`).
- Worst spots are each tenth's mean luminance (at least one pixel); the new test is a synthetic #707070 band with a 2% #f0f0f0 streak, where the average picked the light ink unwashed and the new reading takes the dark ink, every pixel at 3:1. No fixture PNG added.
- Before/after: the existing offscreen renders (`render_each_look`) for Files, Hello, Orb, Promise, Terminal, Brush Designer and Deck compared pixel for pixel; the other apps change only bindings that resolve to the old values outside a custom theme. No version bumps.
Files: `crates/zyme-app/src/custom_theme.rs`, `crates/zyme-{files,look,viz,promise,deck,shotgun,matte,nodes,orb,write,docs,print,terminal,brush-designer,impress,lite,upscaler}/ui/app.slint`, `crates/zyme-hello/ui/hello.slint`, `components.md`

## [488] #861 — Background & Themes: one Theme gallery (built-in + custom), Tint switch, three groups, fixed scale; Collage renamed Custom theme (2026-12-03)
What: Background & Themes is three groups, THEME (a gallery of Original, Tight bevel and every custom theme as thumbnails, clicking one chooses it live; New, Edit, Duplicate, Delete, Show in Files; COLOUR, or TINT with an off-by-default switch), BACKGROUND and TRANSPARENCY, on shared control sizes with nothing under the scroll bar at 760 × 460. "Collage" is renamed custom theme throughout (`custom_theme.rs`, `global CustomTheme`, `ThemeLook.custom`, `"look": "custom"`, `"custom"`, `custom_made_with`), and themes live in `~/Themes` (PNGs and their `.zyme`s), which Files now lists among its places.
Where: feature/475-collage-theme
Choices:
- `"custom"` already held the Custom colour, so that colour moved to `"own_colour"` (`Theme::own_colour`) to give `"custom"` to the theme's name as the Spec says; the colour swatch's label is now "Custom colour". No migration, as the ISO is rebuilt.
- Tint is per theme and stored as presence in `custom_made_with`: on records the ground in use, off removes it, so every reader (apps, shell) keeps its "nothing recorded: shown as made" path unchanged.
- Thumbnails are 112 × 70 (as many per row as fit, 3 at the default size), drawn on the UI thread by `zyme_app::custom_theme::thumbnail` at 4× and scaled down, cached in memory by sheet path, modified time and ground; built-ins are drawn in Slint (`LookPreview`). The poll now also watches each sheet's modified time.
- Edit and Duplicate take the chosen custom theme (shipped ones too: Edit makes `~/Themes/<name>.zyme`, Duplicate copies into `~/Themes` and chooses the copy); Delete only one's own in `~/Themes`, confirmed inline ("Move <name> to the Trash?"), via the `trash` crate as Files does; a deleted chosen theme falls back to `sketch`.
- Buttons in order New, Edit, Duplicate, Delete, Show in Files, under the gallery with no row label; group headers are `Label` + hairline as on Gallery, descriptions moved to wrapped text; the PICTURE path's fixed 360px became a stretch. The art-practice word "collage" (Impress, Deck, `collage.zyme` fixtures, docs) is untouched.
Files: `crates/zyme-app/src/{custom_theme,look,theme,lib,testing}.rs`, `crates/zyme-app/ui/{theme,controls,canvas}.slint`, `crates/zyme-settings/src/{background_page,sheet,theme,tests}.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/Cargo.toml`, `crates/zyme-shell/{src,ui}`, `crates/zyme-z/{src,ui,docs}`, `crates/zyme-files/src/main.rs`, `components.md`, `Cargo.lock`

## [485] #858 — Z: new documents start with an off-white Paper layer over transparency; alpha shown and exported (2026-12-03)
What: A new Z piece (New and the start) and the custom-theme template are a transparent canvas with one ordinary **Paper** layer (#F2F0EB, `Document::on_paper`); the canvas view shows a checkerboard wherever every layer is clear, and PNG export, layer export and `.zyme` keep alpha, so a button's erased corners draw clear in the collage look. Follow-up: Promise's alpha needs its own design (#336's picture in hand over a ground); it keeps white for now.
Where: feature/475-collage-theme
Choices:
- The ground is the view's, not the piece's: `zyme_canvas::view::Ground` (`Checker` by default, `White`), set by `Canvas::on_ground` and carried through `clear`. The levels now hold premultiplied RGBA and each sample is laid on the ground under its screen pixel, so `White` shows exactly what the view showed before. Deck's studio, Promise and Impress set `White` explicitly; Lite only reads `.zyme`, so it's untouched.
- Checkerboard: #E6E6E6 and #BFBFBF squares, 10 physical pixels, fixed to the view (they don't pan with the canvas), so neither grey reads as Paper.
- An untouched Paper counts as an empty canvas (`Studio::blank`: Paper alone, unsaved false, never saved), so a `.zyme` opened onto a fresh Z still opens whole and the first picture still refits. Z's older tests start from `bare()` (Paper cleared) so they keep counting only their own layers.
- `zyme-format` had no white base of its own; JPEG export still flattens onto white, since JPEG has no alpha. The collage cut and tint already kept alpha, and `ZNineSlice`/`ZKey` draw transparent under a picture; a test now pins it.
- No version bumps; `components.md` unchanged (no status change).
Files: `crates/zyme-format/src/lib.rs`, `crates/zyme-canvas/src/{view,piece,canvas,lib,reveal}.rs`, `crates/zyme-canvas/src/canvas/tests.rs`, `crates/zyme-z/src/{main,tests}.rs`, `crates/zyme-settings/src/{sheet,tests}.rs`, `crates/zyme-app/src/collage.rs`, `crates/zyme-deck/src/studio.rs`, `crates/zyme-promise/src/main.rs`, `crates/zyme-impress/src/bench.rs`, `apps/z.md`, `core/canvas.md`, `core/performance.md`

## [484] #857 — Z and Promise: File ▸ Open recent, the last 10 .zyme files, shared (2026-12-03)
What: File ▸ Open recent in Z and Promise lists the ten `.zyme` pieces opened or saved lately in either app, newest first, from one shared list (`zyme_io::recent`); gone pieces drop out as the menu bar opens, Clear list sits at the foot, and the item greys when empty.
Where: feature/475-collage-theme
Choices:
- Stored in `<config>/zyme/recent.json` (`files`, absolute paths) beside `io.json` via `zyme_io::settings`, as [248]'s recent sizes live in `canvas.json`; only `.zyme` paths are kept. The submenu, its ids (`file.recent.N`, `file.recent-clear`) and the remember-on-save live in `studio_glue!` (`show_recent`, `recent_file`, `remember_opened`) so the two apps can't drift.
- Z: an entry opens as Open image… does (whole onto an empty canvas, else a flattened layer). Promise has no Open, so an entry lands in hand flattened as `zyme-promise PICTURE` does, never reopened as the piece (`apps/promise.md`'s "no reopening" kept).
- Opened means chosen: Open image…, Open recent and a launch on a file (`zyme-z`/`zyme-promise PICTURE`) remember the piece when chosen, before it's read; Import at random, drops and paste don't.
- A clashing name gains its folder as "sunset.zyme — Pictures". No keyboard shortcut.
- No version bumps (zyme-io stays 0.16.0, as [482] kept it).
Files: `crates/zyme-io/src/{recent,lib}.rs`, `crates/zyme-canvas/src/glue.rs`, `crates/zyme-z/{src/main.rs,src/menus.rs,src/tests.rs,ui/app.slint}`, `crates/zyme-promise/{src/main.rs,src/menus.rs,ui/app.slint}`, `apps/z.md`, `apps/promise.md`, `components.md`

## [483] #856 — Z: dragging in the Layers panel always reorders; scroll with the wheel or a draggable scrollbar (2026-12-03)
What: Z's Layers list no longer pans on a press and drag (`interactive: false`; the wheel still scrolls), so a drag on a row is always the layer's. A scroll bar shows at its right while the stack is taller than the panel, and a carried layer held near the top or bottom scrolls the list, the landing line following.
Where: feature/475-collage-theme
Choices:
- Shared: no scroll bar existed in `zyme-app` (only the shell's own in the start menu), so the bar is a new `ZScrollBar` in `@zyme/controls.slint`, the shell's Tight bevel bar generalised (4px square `ZChannel`, muted thumb, ink under the pointer or dragged, 24px least thumb), 8px wide to catch the press, over the rows' 8px right padding so the list keeps its width; it sits beside the Flickable, not in it. Z's panel isn't a shared list component, and Deck's lists have no row drag, so only Z changes.
- Auto-scroll: a 16ms Timer runs while the pointer (as the row under it last reported through `can-drop`) is within one row pitch (46px) of an edge; the step is 2–20px a frame on a square curve of how deep into that zone it is. The Timer also sets `drag-to` from the pointer's content position, since no DragMove comes while the pointer holds still.
- Leaving the list stops the scrolling (no row under the pointer, `drag-to` -1), as before.
Files: `crates/zyme-app/ui/controls.slint`, `crates/zyme-z/ui/app.slint`, `crates/zyme-z/src/tests.rs`, `WORKLOG.md`

## [487] #860 — Background & Themes once custom themes exist (2026-12-03)
What: Rumination settled: one Theme gallery for built-in and custom themes, an opt-in Tint switch, three page groups with fixed scale, and Collage renamed Custom theme in UI and code.
Where: spawned #861.
Choices: tint off by default; New opens a blank template in Z; thumbnails drawn from the sheet.
Files: none (issues only).

## [482] #855 — Collage themes v2: one PNG sheet made in Z from a template, auto ink per element; drop the maker app and .zymetheme (2026-12-03)
What: A Collage theme is one 1920 × 1200 PNG in `~/Zyme/Themes/` (or `/usr/share/zyme/themes/`), cut into 13 fixed elements (now with `app-ground`, `side-left`, `side-right`); every text-bearing element picks dark or light ink by WCAG contrast over its text band, washed only when under 3:1 or busy. Themes are made in Z from a template with a never-exported guide layer; `zyme-collage`, `.zymetheme` and `zip` are gone.
Where: feature/475-collage-theme
Choices:
- Layout: [480]'s places kept, the window's three areas set inside the frame's middle (the only overlap). The template isn't a shipped file: Settings builds it from `zyme_app::collage::ELEMENTS` (`guides()`, a 5 × 7 bitmap font for the names) and saves `~/Zyme/theme-<UTC stamp>.zyme`, so it can't drift from the table. Edit finds `~/Zyme/<name>.zyme` by exact name, else makes it there from the PNG over the guides.
- Guides: Z had no layer kind to skip, so `zyme-format` gains `guide` on a layer (left out when false); Z's Export as PNG and `zyme_format::export` drop guide layers. On a piece with guides Export as PNG opens the save dialog at `~/Zyme/Themes/<piece>.png` (the "choose elsewhere"), not the stamped output-folder write.
- Ink, measured on the UI thread when the sheet is cut and tinted: busy is a band luminance standard deviation over 0.12; the wash is the other ink at 55% (tested at ≥ 3:1 over every pixel of the busy fixture), since `Theme.wash` (ink at 8%) can't carry text on a busy band; muted is the chosen ink at 70%. Panels and the app ground are washed whole, not per text. Ink and wash ride `AppWindow`'s slots in the image's two alignments.
- App areas are opt-in, so nothing else changes: `AppWindow.collage-ground: true` draws `ZAppGround` (also a `CanvasView`'s pasteboard) and gives `Collage.app-ground-ink`, `ZSidePanel { side }` the panels; Settings (areas, pages) and Z (tool strip, top and options bars, pasteboard, inspector) adopt them, `ZMenuBar` titles and `ZSlider`'s `ink`/`muted` follow. Still on Tight bevel's own ground: Files, Look, Viz, Promise, Deck, Shotgun, Matte, Nodes, Orb, Write, Docs, Print, Terminal, Hello, Brush Designer, Impress, Lite, Upscaler.
- `made_with` is `theme.collage_made_with[name]`, recorded when a theme or the Collage look is first chosen; with none, a sheet shows untinted. Kept the two `NoDisplay` test tweaks from [480] (comments no longer name Collage); `zyme-io` stays 0.16.0 so the VM's apt never sees it go back.
Files: `crates/zyme-app/src/collage.rs`, `crates/zyme-app/ui/{theme,controls,canvas}.slint`, `crates/zyme-app/themes/{make-sketch.py,sketch.png,fixtures/busy.png}`, `crates/zyme-format/src/{lib,composite}.rs`, `crates/zyme-z/{src/main.rs,ui/app.slint,docs/z/index.md}`, `crates/zyme-settings/src/{sheet,background_page,theme,tests}.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-shell/{src,ui}/`, removed `crates/zyme-collage/`, `crates/zyme-io/src/zymetheme.rs`, `components.md`, `build/meta/zyme-desktop/DEBIAN/control`, `Cargo.lock`

## [481] #853 — .zymetheme: share a collage theme as one file (export and import) (2026-12-03)
What: A Collage theme travels as one `.zymetheme` zip (`zyme_io::zymetheme`, feature `theme`): Settings' COLLAGE row has Export… per theme and Import…; opening one in Files runs `zyme-collage --import FILE`, which unpacks it into `<data>/zyme/themes/<name>/` (` 2`, ` 3`… on a clash) and opens it.
Where: feature/475-collage-theme
Choices:
- Zip crate `zip` 9 (MIT), default features off, deflate through flate2 only (both new to `Cargo.lock`: no zip crate was there); JSON deflated, PNGs stored. The archive is the folder as is, `recipe.zyme` being a bundle folder (manifest, preview, chunks), so nested paths inside the theme are allowed; hidden files and links are left out.
- Export goes to Settings' output folder in `io.json` (slug `settings`, `~/Settings` at the default, joined the first time a theme is exported), named for the theme's folder, `-2`, `-3`… if taken (`zyme_io::unclaimed`, as every export). The notice under the page says where, or why not.
- Import names the theme after the file's stem; a name is taken if any themes folder has it (a shipped `sketch` too). Checked whole before anything is written: a path out of the folder (`..`, absolute, backslash, `:`), any file but json/png/zyme or a hidden one, no `theme.json`, a name twice, or over 64 MB as the archive declares it and again as it's read; then unpacked into a hidden folder and renamed in.
- File manager wiring, since `zyme-mimeapps.list` and Files' `opener` already type Zyme's own files: `application/x-zymetheme` by extension, default `zyme-collage.desktop` (`Exec=zyme-collage --import %f`, still `NoDisplay`).
- The 64 MB check is tested with the limit as a parameter (`import_within`), not with 64 MB written.
Files: `crates/zyme-io/src/zymetheme.rs` (new), `crates/zyme-io/{Cargo.toml,src/lib.rs}`, `crates/zyme-settings/{Cargo.toml,src/background_page.rs,src/tests.rs,ui/app.slint}`, `crates/zyme-collage/{Cargo.toml,zyme-collage.desktop,src/main.rs,src/tests.rs}`, `crates/zyme-filing/src/opener.rs`, `crates/zyme-session/zyme-mimeapps.list`, `components.md`, `Cargo.lock`

## [480] #852 — Collage theme maker: a focused app, launched from Settings, to collage every element and bake (2026-12-03)
What: `zyme-collage`, a NoDisplay app Settings opens (Collage theme…, or Edit on a theme): one mock-desktop sheet of every element's region with draggable inset guides, pictures dropped, From folder or Random pull as layers on Z's canvas (move, scale, turn, opacity, blend, Foundry's Arrange/Erase/Restore mask brush, raise/lower, undo); Bake writes the theme folder, `recipe.zyme`, and selects it.
Where: feature/475-collage-theme
Choices:
- The sheet is a 960 × 600 desktop drawn at 2× (1920 × 1200), regions not overlapping, so a region's crop of the flattened sheet is its PNG as is; regions are outlined only (nothing dimmed), and clipping happens at the bake.
- From folder lists `~/Zyme` (the input every app starts from, walked by `zyme_io::images` skipping outputs) as names, no thumbnails; Random pull deals 6 from Z's, Promise's and Deck's `io.json` outputs, scattered at random; pictures are fitted to 65% of 1280 × 800 as they land.
- The recipe keeps each picture's pixels inside `recipe.zyme` (copied, not referenced); turns are baked into a layer's pixels by the canvas; the final pass rides as a hidden 1 × 1 layer named "final pass" whose adjustment is the pass; `theme.json`'s `"recipe"` is the string `"recipe.zyme"`. The pass isn't previewed live, only applied at the bake.
- A theme with no recipe (`sketch`) reopens with each PNG nine-sliced onto its region; a bake writes to `<data>/zyme/themes/<slug>/` (lowercase, `-` joined), which shadows a shipped theme of the same name.
- Settings polls once a second (theme area and installed list) and re-shows the page on a change; Collage theme… sits in the APPEARANCE row, Edit beside each installed theme; `zyme-collage` joins `zyme-desktop` (0.21.0).
Files: `crates/zyme-collage/` (new), `crates/zyme-settings/src/{background_page,tests,keys}.rs`, `crates/zyme-docs/src/tests.rs` (start-menu scans skip `NoDisplay`), `crates/zyme-settings/ui/app.slint`, `build/meta/zyme-desktop/DEBIAN/control`, `components.md`, `Cargo.lock`

## [479] #851 — Collage look: draw chrome from baked nine-sliced pictures, hue-shifted live by the ground (2026-12-03)
What: A third look, Collage: Tight bevel whose frame, title bar, buttons, menus, panels, bars, start key and task cells are nine-sliced (`ZNineSlice`) from a theme's baked 2× PNGs, re-tinted in memory by the ground's Oklch hue and chroma; Settings offers it with the installed themes, and `sketch` ships.
Where: feature/475-collage-theme
Choices:
- Apps get the pictures as they get the look: six hidden 0 × 0 images in `AppWindow` (picture, and insets in the four clip fields) that `zyme_app::collage::show` sets and the window copies into its `Collage` global; the shell sets its own `Collage` on every surface. One tinted set per process per theme and ground, on the UI thread (no worker).
- Elements: `title-bar`, `frame`, `button`, `button-pressed` (pressed and the current/primary choice), `menu`, `panel` (flyouts and the start menu), `taskbar`, `start-key`, `task-cell`, `top-bar`; no hover variants. The look reaches `AppWindow` through its look touch area's `has-hover`; `bevel()` is true under Collage, so its title bars default on.
- No theme named is `sketch`; a grey ground greys the pictures (chroma ratio 0), as the spec's ratio says. Debug builds also look in `crates/zyme-app/themes/`, so a `cargo run` finds `sketch` uninstalled.
- `sketch` is generated by `crates/zyme-app/themes/make-sketch.py` (stdlib only, seeded): dark grained paper inside a wobbly pencil line, made with `#2b241c`; packaged by zyme-settings to `/usr/share/zyme/themes/sketch/`.
- Under Collage the start menu's body is clear over the panel picture, menu and flyout lines are always washed, and buttons and title text get a `Theme.wash` lozenge behind them.
Files: `crates/zyme-app/src/collage.rs`, `crates/zyme-app/ui/{theme,controls}.slint`, `crates/zyme-app/src/{look,theme,testing}.rs`, `crates/zyme-app/themes/`, `crates/zyme-settings/src/{theme,background_page,tests}.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-shell/ui/{bar-ground,bar,taskbar,start-menu,theme,desktop}.slint`, `crates/zyme-shell/src/{main,wallpaper,ui_tests}.rs`, `components.md`

## [478] #850 — Theme: collage every UI element from pictures (2026-12-03)
What: Rumination settled into a third look, Collage: chrome drawn from nine-sliced baked pictures, re-tinted live by the ground, plus a focused maker app launched from Settings.
Where: spawned #851, #852, #853 (built on feature/475-collage-theme for testing).
Choices: maker is its own app `zyme-collage`, not in the start menu; inks stay ground-derived; transparency and frost still apply; bakes at 2× and shared as one .zymetheme file.
Files: none (issues only).

The limits hold: `What` at most 2 lines, `Choices` at most 5 bullets, no Verified lists, no measurement tables. CI proves the checks passed; measurements go in the piece file.

## [477] #867 — The desktop's icons Plain in both looks, the Files launcher a plain folder, and the installer's icon (4 December 2026)

**What:** The desktop's folder, Trash and Trash full are the Plain set's, drawn the same in both looks; the Files launcher is the plain folder (no `Fi`, no Pebble mark). Install ZymeOS gets an icon, an arrow into a drive, in place of `In`.

**Where:** `feature/desktop-icons`.

**Choices:**
- Both looks draw `ZDesktopIcon`; Original's hand-built `FolderGlyph` and `TrashGlyph` are removed, along with the `folder-files` drawing and its lookup.
- The mask path (`icons/desktop/cut/`) stays, though the Plain drawings have no seams, so a later drawing with a hole still works.
- The launcher's row keeps its glyph and icon name (used outside the tile); only the tile stops drawing them.

**Files:** `crates/zyme-app/ui/icons/desktop/`, `crates/zyme-app/ui/icons/apps/installer.svg`, `crates/zyme-app/ui/icons.slint`, `crates/zyme-app/src/icons.rs`, `build/gen-icons`, `crates/zyme-shell/ui/desktop-icons.slint`, `build/meta/zyme-installer/`, `core/tight-bevel.md` §3.4, `core/shell.md`, `decisions-log.md`

## [476] #866 — The Plain icons, drawn in both looks (4 December 2026)

**What:** The Pebble icons are replaced by the Plain set from Paper's "Icons — Plain (locked)": 20 apps (Lite and the Upscaler get icons) and the 9 canvas tools. Original now draws them too, in the taskbar, the start menu and Z's and Promise's tool tiles, by the author's ruling that overturns 20 November's "icons are Tight bevel's".

**Where:** `feature/plain-icons`, on top of [475].

**Choices:**
- The SVGs are written as `<path>` elements only (circles and rounded rects converted), since `build/gen-icons` reads paths; `icons.slint` is regenerated from them and `--check` passes.
- Original's tool tile shows the icon at 20px over the tool's name, replacing the large key letter; the key stays in the hover tip and the keys sheet.
- Original's taskbar cell and start-menu row draw the icon where the app has one and the glyph otherwise, the same rule Tight bevel uses (Print keeps `Pr`).
- The desktop's folder, launcher and Trash are left as they were (Pebble, Tight bevel only): their Plain drafts were never picked.

**Files:** `crates/zyme-app/ui/icons/{apps,tools}/*.svg`, `crates/zyme-app/ui/icons.slint`, `crates/zyme-app/src/icons.rs`, `build/gen-icons`, `crates/zyme-app/ui/controls.slint` (`ZToolKey`), `crates/zyme-shell/ui/{taskbar,start-menu}.slint`, `crates/zyme-{lite,upscaler}/*.desktop`, `core/tight-bevel.md` §3.4, `core/shell.md`, `apps/{z,promise}.md`, `decisions-log.md`

## [475] #866 — Brush designer is Brushes (4 December 2026)

**What:** A full rename under 16 November's rule: crate, binary, package and slug are `zyme-brushes` / `brushes`, and every place a person reads the name says Brushes. The package Replaces and Conflicts `zyme-brush-designer`.

**Where:** `rename/brushes`, carried by `feature/plain-icons`.

**Choices:**
- Dated history (`WORKLOG`, older decisions-log entries, `archive/`) keeps the old name.
- No migration for an `io.json` entry or a `wayfire.ini` bind under the old slug, before 1.0.
- `zyme-brushes` 0.11.0 and `zyme-desktop` 0.21.0.

**Files:** `crates/zyme-brushes/` (renamed), every crate that named it, `crates/zyme-session/wayfire.ini`, `crates/zyme-settings/src/keys.rs`, `build/meta/zyme-desktop/DEBIAN/control`, `components.md`, piece files, `decisions-log.md`

## [474] #848 — Hello: say which apps need the network once to set up (1 December 2026)

**What:** In Hello's app list, Zyme Lite and Matte say "needs the network once, to set up" beside their verdict, read from a new `.desktop` key, `X-Zyme-Needs-Network=true`. A note, not a warning: verdicts, order and summary are unchanged.

**Where:** `fix/473-hints-and-hello-network`, with [473].

**Choices:**
- The Upscaler declares nothing: its model ships in its package and it never asks the network. Matte does, since its only feature is the cut and its model downloads at the first one.
- Z, Promise and Deck declare nothing: the cutout is one feature of each, not the core.
- Hello doesn't test for a network; the note is always shown, since a machine online today may not be tomorrow.
- The words are the orchestrator's, shorter than the author's "(requires network connection to initialize)"; muted, after the reason where there is one.

**Files:** `crates/zyme-io/src/installed.rs`, `crates/zyme-hello/` (`verdict.rs`, `main.rs`, `ui/hello.slint`), `crates/zyme-lite/zyme-lite.desktop`, `crates/zyme-matte/zyme-matte.desktop`, `apps/hello.md`, `apps/lite.md`

## [473] #847 — Z, Promise and Impress: a tool's hover tip says its name and key, no plain word (1 December 2026)

**What:** Gwarp's, Smieer's and Dust's hover tips are "Gwarp — G", "Smieer — S" and "Dust — D", as any tool's; the plain word in brackets is gone. The author's word after trying the ISO, amending the 30 November answer.

**Where:** `fix/473-hints-and-hello-network`, with [474].

**Choices:**
- `plain` is removed from all three apps, not left unused.
- Each docs page's first line still says the plain word once: the author spoke of the bracketed form.
- Done by the orchestrator directly, both issues filed as approved on the author's request in conversation.

**Files:** `crates/zyme-z/src/tools.rs`, `crates/zyme-promise/src/tools.rs`, `crates/zyme-impress/src/bench.rs`, the three `ui/app.slint`, `apps/z.md`, `apps/promise.md`, `apps/impress.md`, `core/app-feel.md`, `decisions-log.md`

## [469] #821 — Z: Image ▸ Deeper, crop to a frame and upscale in place (1 December 2026)

**What:** Z gains Image ▸ Deeper, Deck's Deeper card as a command: a frame in the canvas's proportions is laid over it, Enter flattens the visible document, crops it to the frame and brings it back to the canvas's size through the Upscaler's Real-ESRGAN, as one layer and one undo step. Promise's waits.

**Where:** `feature/469-z-deeper`, landed with wave 6.

**Choices:**
- The frame is the canvas's own frame route (Deck's Closer's): 70% each way and centred, upright, scaled by its corners, never past the canvas nor under a quarter of it each way, the most the model's ×4 brings back. `zyme-canvas` gained a least size and an upright frame (`Framing`, `lay_frame_with`) and `Canvas::replace_with`, the document replaced by one layer in one step.
- No key: Image ▸ Deeper only. With the frame laid, Enter commits and Esc drops it, in a key scope ahead of the tool's; a press on the frame lets both through to the tool.
- The work runs on a thread of its own and Esc cancels the wait; the model always enlarges ×4 and the answer is drawn back to the canvas's size with Lanczos3.
- Z links `zyme-upscaler` as a library and its package only recommends it: without the model or ONNX Runtime the crop is enlarged plainly (Lanczos3) and the status line says why. Nothing is downloaded.
- The executor stopped before committing; the orchestrator finished it (two clippy lines in the tests, Z's piece file) and committed. Not seen in a booted session.

**Files:** `crates/zyme-z/` (`src/deeper.rs` new; `main.rs`, `keys.rs`, `menus.rs`, `tests.rs`, `ui/app.slint`, `docs/z/index.md`, `Cargo.toml`), `crates/zyme-canvas/` (`canvas.rs`, `canvas/stencils.rs`, `piece.rs`, `shapes.rs`), `apps/z.md`, `core/canvas.md`, `components.md`, `Cargo.lock`

## [472] #842 — Impress: Gwarp, Smieer and Dust, keys G, S and D, as Z and Promise (1 December 2026)

**What:** Impress shows Z's and Promise's names ([470]) for Warp, Smudge and Noise: Gwarp (`G`), Smieer (`S`) and Dust (`D`), on the tool bar, the menus, the Minimal line and the shipped docs; `W` and `N` are free, `D` is Dust on a mask too and the mask Brush's reset is `Shift + D`.

**Where:** `fix/472-impress-names`, via this PR.

**Choices:**
- Impress keeps its own table in `bench.rs` (with `plain` and `hint`, as [470]'s `tools.rs`): `zyme-z` is a binary, so its table can't be linked.
- Impress had no hover tips, so a tool button's hint ("Gwarp (warp) — G") takes the top status line's place while the pointer is on it, on the building screen only.
- The effect is renamed with the tool, as [470] did in Z and Promise: Image ▸ Dust… and New Dust layer. Their ids (`effect.noise`, `adjustment.noise`) and every `tool.*` id, the wire and `impress.json` are unchanged.
- An adjustment layer's name and Promise's sheet title still come from `zyme_canvas::piece::adjustment_name`, untouched here; they say Dust once [470] lands.
- No Keys sheet in Impress, so none to change; the tool bar is text labels, not `zyme-app`'s key-to-icon table.

**Files:** `crates/zyme-impress/src/{bench,building,window,wire}.rs`, `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/docs/impress/index.md`, `apps/impress.md`, `components.md`.

## [386] #673 — Settings: the first change to window opacity or blur drops the title bar of apps already open (1 December 2026)

**What:** A second look, still recorded and not fixed. Slint's Qt backend is now ruled out: replayed headless, a change of the window's background leaves the native window and its flags untouched. Wayfire 0.9.0's source shows how an open window can lose its bar. Both are in `core/title-bar.md` §4. The issue stays open.
**Where:** fix/386-title-bar-opacity, via this PR
**Choices:**
- Tested suspect (b) with a scratch Qt probe, not kept in the repo: on a shown, translucent `QWidget` (Qt 6.12, offscreen), it replays `update_window_properties` from `i-slint-backend-qt` 1.18.1 call for call, on the first and later opacity changes, with the frameless flag off and on. Nothing was hidden, recreated or re-flagged. A control that flips the flag does all three, so the probe can see a recreation.
- Settled suspect (a) by reading Wayfire 0.9.0's `decoration.cpp`, `blur.cpp` and `plugin-loader.cpp` rather than booting a session. Loading blur never re-initialises `decoration`. A window's bar comes off only when the plugin starts, when the client sends a new decoration mode, or when the window is tiled or untiled, never on a config reload.
- Recorded the remaining lead without acting on it. A window opened with OWN TITLE BARS off, and still open after the switch went on, loses Wayfire's bar at its next maximise or snap and is left with no bar. The steps to check this in `zvm` are in the piece file.
- Changed no code: neither lead can be confirmed without a booted session.

**Files:** `core/title-bar.md`

This branch is based on `land/wave6`, so the diff also shows that landing branch's commits until it lands on `burn/2026-11-28-deck-mirror`.

## [464] #816 — Settings: an Updates page, Check for updates and Update now (1 December 2026)

**What:** Settings gains an Updates page (Linux): the installed ZymeOS version, Check for updates, and the list of what will change with Update now, running `zyme-update check|apply --json` through its sudoers rule on a worker thread, progress line by line, failures in plain words, a restart offered after the kernel, session or shell changed. Hello's last welcome step gains one line pointing to it.

**Where:** `feature/464-settings-updates`, via this PR.

**Choices:**
- Place and layout: after Gallery, before About, so the machine's version and its updates sit together at the foot; the page is Date & Time's shape, with the changes taking what's left of the column and scrolling.
- Update now runs `check`, then `apply` only if something still waits, then `check` and the version again, so the page ends on what apt says ("up to date"). Run as `sudo -n /usr/sbin/zyme-update …`, so sudo never waits on a prompt.
- Closing mid-update keeps the window and shows an UPDATING sheet with Keep open and Close when done; with Settings gone, the pipe would break and take zyme-update and apt-get down mid-dpkg. A check can be closed on.
- A restart is needed for `linux-image-*`, `wayfire`, `zyme-session` and `zyme-shell` (installed or upgraded, read from the plan checked just before apply); Restart… asks a second time, then runs `systemctl reboot`, since the shell has no way yet for another program to ask for its polite Restart.
- Failures are matched against a short table of apt's and sudo's own lines (sudo refused, not installed, dpkg interrupted, apt busy, disk full, clock wrong, not trusted, offline, unreachable); the plain line shows in ink with apt's lines under it. Hello's pointer is a line with no button, on Linux only.

**Files:** `crates/zyme-settings/src/update.rs` (new), `crates/zyme-settings/src/update_page.rs` (new), `crates/zyme-settings/src/main.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/src/tests.rs`, `crates/zyme-settings/docs/settings/index.md`, `crates/zyme-hello/src/welcome.rs`, `crates/zyme-hello/src/main.rs`, `crates/zyme-hello/ui/hello.slint`, `crates/zyme-hello/src/tests.rs`, `apps/settings.md`, `apps/hello.md`, `components.md`, `core/distro.md`

## [424] #745 — Print: scanning, a second mode beside printing (1 December 2026)

**What:** Print gains a Scan mode beside Print (a switch along the top, opening on Print as before): the scanners `scanimage -L` lists, colour or grey, resolution and flatbed or feeder where offered, Preview and Scan with Cancel, one page a scan written as its own PNG in Print's io.json output. SANE through `scanimage` only (`src/sane.rs`), tested against a stand-in; `zyme-print` depends on `sane-utils`.

**Where:** `feature/424-print-scanning`, via this PR.

**Choices:**
- The folder is Print's own io.json output, `~/Print` by default (`Config::join`, joined on the first scan, not on open); the `.desktop` file declares `X-Zyme-Output=true` so Nodes shows it. Files are `scan-YYYYMMDD-HHMMSS.png` (`-2`, `-3`… when taken), written hidden beside their place and renamed in. No lineage: a scan has no source.
- `scanimage -d DEV --format=png [--resolution N] [--mode M] [--source S] -o FILE`, the scanner's own words sent back; no `--batch`, so the feeder takes one sheet. A range of resolutions is offered as the usual stops (75–1200); 300 where offered, else the scanner's default.
- Preview runs at the lowest resolution from 75 dpi up, to a temporary file that's read and removed, and only on the flatbed: from the feeder it would take the sheet.
- The two modes share the window's shape: the middle on the void shows the last preview or scan, each mode has its own 300 px column, status line and rail words; Open image… and Print's keys belong to Print mode. The minimum size is unchanged. SANE is asked nothing until Scan is first chosen.
- **Print this scan** puts the last scan on the sheet in Print mode, so scan in and print out are one window. The scanner last used (preview or scan) is kept in `print.json` as `scanner`.

**Files:** `crates/zyme-print/src/sane.rs`, `desk.rs`, `scanning.rs` (new), `src/main.rs`, `src/tests.rs`, `ui/app.slint`, `Cargo.toml`, `zyme-print.desktop`, `docs/print/index.md`, `apps/print.md`, `core/distro.md`, `components.md`

## [470] #822 — Z and Promise: Warp, Smudge and Noise become Gwarp, Smieer and Dust, keys G, S and D (1 December 2026)

**What:** In Z and Promise the three tools take Deck's names wherever they're read (tool bar, Keys sheet, Settings' list, status strip, menus, new adjustment layers, docs pages) on keys G, S and D; W and N are free. In Z, D is Dust on a mask too, and the mask Brush's reset moved to Shift + D (the author's ruling of 1 December 2026, amending [153]).

**Where:** `feature/470-gwarp-smieer-dust-2`, via this PR.

**Choices:**
- The hover tip is "Gwarp (warp) — G", "Smieer (smudge) — S", "Dust (noise) — D" (others unchanged, "Blur — B"), built in Rust (`tools::hint`, `Tool::hint`) and passed in a new `hint` field on each app's `ToolButton`.
- Docs pages are named as the tool is on screen (`z/gwarp`, `promise/dust`, …) through their own mapping (`tools::page`, `Tool::docs`), so `id()` and the settings files keep `warp`, `smudge`, `noise`. Each page says the plain word once in its first line.
- The adjustment layer name comes from `zyme_canvas::piece::adjustment_name`, which only Z and Promise read (Deck names its own cards), so it now says Dust; a layer saved as "Noise" keeps that name. Menu ids (`layer.new-adjustment.noise`, `image.noise`) stay.
- `zyme-app`'s key-to-icon table maps D and G to the same `noise` and `warp` icons (`icons.rs` `TOOLS`, `icons.slint` regenerated by `build/gen-icons`). The options bar's line on a Blur adjustment layer with Smieer in hand says "Smearing … edge", a verb rather than a tool name.
- Impress and the Brush Designer are left alone. The Brush Designer shows none of these names as tools. Impress keeps its own copy of the tool table (`bench.rs`, Warp on W and Noise on N, with D as its mask reset) and is outside this issue's footprint, so following it is left for its own issue.

**Files:** `crates/zyme-z/src/{tools,toolbar,keys,main,effects,tests}.rs`, `crates/zyme-z/ui/app.slint`, `crates/zyme-z/docs/z/` (`gwarp.md`, `smieer.md`, `dust.md` renamed from `warp`, `smudge`, `noise`; `index.md`, `brush.md`), `crates/zyme-promise/src/{tools,keys,main}.rs`, `crates/zyme-promise/ui/app.slint`, `crates/zyme-promise/docs/promise/` (the same three renamed; `index.md`), `crates/zyme-canvas/src/piece.rs` (and comments in `canvas.rs`, `mask.rs`; a test), `crates/zyme-app/src/icons.rs`, `crates/zyme-app/ui/icons.slint`, `apps/z.md`, `apps/promise.md`, `core/app-feel.md`, `components.md`, `decisions-log.md`.

## [463] #815 — Updates: zyme-update, one command that checks and upgrades everything (30 November 2026)

**What:** A new root tool, `zyme-update` (`/usr/sbin`, in `zyme-desktop`): `check` refreshes the lists and lists each change with its versions and download (exit 0 / 10), `apply` runs `apt-get full-upgrade` asking nothing and keeping changed conffiles, `--json` for a window. A sudoers drop-in lets `%sudo` run exactly its four command lines without a password; a Docs page, "Updating ZymeOS".

**Where:** `feature/463-zyme-update`, via this PR.

**Choices:**
- Rust, a crate made by hand (`crates/zyme-update`, serde_json only, no Slint or `zyme-app`; `zbuild new` scaffolds a windowed app). The plan is read from `apt-get -s full-upgrade`'s `Inst`/`Remv` lines and each download's size from `--print-uris`; `apply --json` turns apt's status fd (`APT::Status-Fd=1`) and every other line of stdout and stderr into one JSON event a line, ending with `done`.
- `check` refreshes with `--error-on=any`: without it an unreachable source is only a warning and apt-get exits 0, so an offline check said "up to date" (seen in the container). `apply` doesn't refresh: it installs what the last `check` showed.
- The grammar is exactly `check|apply [--json]`, and the sudoers rule names those four command lines, not the bare program, so sudo itself refuses anything else. The rule is for `%sudo` (whoever may already sudo: `user`), not `user` by name.
- apt-get runs in an environment of zyme-update's own (`env_clear`; `PATH`, `LC_ALL=C`, `DEBIAN_FRONTEND=noninteractive`, `APT_LISTCHANGES_FRONTEND=none`; stdin closed). As root its `PATH` is the system folders; without root it is the caller's, so a stand-in `apt-get` answers by hand, and zyme-update says it needs sudo when apt-get fails.
- The effective uid is read from `/proc/self/status` rather than adding `libc`. `zyme-desktop`'s `Version` is left for the orchestrator to bump (its Depends gained `zyme-update`).

**Files:** `crates/zyme-update/` (new: `Cargo.toml`, `sudoers`, `src/main.rs`, `src/args.rs`, `src/plan.rs`, `src/status.rs`, `docs/update/index.md`), `Cargo.lock`, `build/meta/zyme-desktop/DEBIAN/control`, `core/distro.md`, `components.md`

This branch is cut from `land/wave4`, which is about to land on `burn/2026-11-28-deck-mirror`; until it does, this diff also shows that landing branch's commits.

## [459] #803 — Workspace: every AI tool on ONNX Runtime alone, tract and candle removed (30 November 2026)

**What:** Zyme Lite, the Upscaler and Matte's cutout (in Matte, Z, Promise and Deck) run on ONNX Runtime alone through a new shared crate, `zyme-onnx`; `tract` and candle leave the workspace with their features, `--engine` choices, fallbacks, comparison tests and the square power-of-two halving. Every package that runs a model depends on `zyme-onnxruntime`, and each tool says plainly that it can't run where the library can't load (`--run` exits 1).


**Choices:**
- The shared crate is `zyme-onnx`: `library_candidates`, `MINIMUM` (1.17), `threads` (Zyme Lite's rule, moved from Lite and the Upscaler's copy), `session(Source::File|Memory, threads)` with the suite's setup, and `Unavailable` with the words a tool shows. Matte keeps its own cap of 4, counted from `physical_cores` (where it took half the hardware threads: the same count with two threads a core).
- Zyme Lite's prompt, which candle encoded for both engines, is now encoded by a CLIP text encoder written out in Rust (`clip.rs`), not a new ONNX file in the release. Checked against candle's on the real weights before candle left: largest difference 1.5e-5 at a scale of 33; a whole blend against the binary before differs by 0.0001 of 255 (89.8 dB). The scheduler on plain f32s keeps candle's arithmetic to the bit.
- The Upscaler mixes its two weight sets in the ONNX file's own bytes (`src/onnx.rs` finds each initializer), so no protobuf library replaces `tract_onnx::pb` and `prost`.
- Zyme Lite still takes `--engine ort` (a no-op) so blendbench's chain L runs unchanged; `--engine candle` is refused in words. `models::FILES` keeps all seven of stack B's pins, as `blendbench/tools/bundle_onnx.py` reads them and Remove clears a copy candle fetched.
- #801 ([449])'s unused-dependency sweep is not folded in beyond what left with the engines (`num_cpus` in Lite and the Upscaler, `prost`); `BlueOak-1.0.0` leaves `deny.toml`, no longer met.

**Files:** `Cargo.toml`, `Cargo.lock`, `deny.toml`, `crates/zyme-onnx/` (new), `crates/zyme-lite/` (`clip.rs` new; `conv.rs`, `vae.rs`, `taesd.rs`, `threads.rs` gone), `crates/zyme-upscaler/` (`onnx.rs`, `session.rs` new; `ort.rs`, `threads.rs` gone), `crates/zyme-matte/` (`ort.rs` gone), `crates/zyme-deck/` (`Cargo.toml`, `card/deeper.rs`), `crates/zyme-z/Cargo.toml`, `crates/zyme-promise/Cargo.toml`, `apps/lite.md`, `apps/upscaler.md`, `apps/matte.md`, `apps/deck.md`, `components.md`, `decisions-log.md`.




## [462] #814 — Build: a signed public apt repository on GitHub Pages, published by hand at each release (30 November 2026)

**What:** `build/zbuild publish` makes the signed release repository (suite `release`, `main`, amd64) from the release `.debs` into `dist/pages`, the Pages branch ready for the author to push, signed with their own gpg and checked against the shipped key. The ISO carries a new `zyme-archive-keyring` package with the key and a `zyme.sources` `Signed-By` it.

**Where:** `feature/462-signed-apt-repo`, via PR #835.

**Choices:**
- Index by `dpkg-scanpackages` (already in the build container), with `Release` written in a few lines of shell (SHA256) on the host and signed there (`InRelease`, `Release.gpg`, SHA-512). The container has no `apt-ftparchive` or `reprepro`, and one suite of one component needs neither.
- Layout: `dist/pages` is the whole Pages branch (`.nojekyll`; `apt/pool/main`, `apt/dists/release`, `apt/zyme-archive-keyring.gpg`), so the URL is `https://stewratt.github.io/ZymeOS/apt`, one constant in `zyme.sources`. It holds only the current release, and a `.git` in `dist/pages` (a worktree of the Pages branch) is kept.
- The key is a committed text placeholder beginning `PLACEHOLDER`. While it is there, `zbuild` builds the package from a staged copy with `Enabled: no` added to its source, so `apt update` on a dev ISO never fails, and `publish` refuses. A real key is committed in its place, so every ISO builds the same way with no setting.
- `publish` checks both signatures with `gpgv` against the shipped keyring alone, so a release the ISO's key can't verify is never left ready to push. It signs with `ZYME_SIGNING_KEY` or gpg's default key, and pushes nothing.
- The ordering rule (`VERSION~git… < VERSION-1`) is checked with `dpkg --compare-versions` for every crate in each package build and again by `publish`. The keyring package is in the live package list, not in `zyme-desktop`, so a dev VM keeps its own unsigned source alone.

**Files:** `build/zbuild`, `build/meta/zyme-archive-keyring/` (new), `build/live/config/package-lists/zyme.list.chroot`, `core/distro.md`, `components.md`




## [457] #810 — Deck: the card back in the system's colour with the Zyme blob, the ZYME png retired (30 November 2026)

**What:** The one card back is now the theme's ground a step lighter with the Zyme blob centred on it, a vector traced from `zymeOS_logo_only.png`; Zyme Draw's ZYME png is gone from the opening page, the header and the back, and `faces/back-mark.png` and `BACK_MARK` are deleted.

**Where:** `fix/457-deck-card-back`, via PR #834.

**Choices:**
- The field is `Theme.ground` at Oklch lightness +0.05 (the pasteboard's step the other way, capped at white): the solid ground, not the window's see-through one, so the back stays opaque.
- The blob is half the card's width, in `Theme.muted`, which holds 4.5 : 1 on the ground in light and dark.
- Traced with potrace (already on the machine) at 2× after a 1.5 px blur: 4 contours, 37 curves, filled even-odd, IoU 0.994 against the source mask. It is a Slint `Path`, so no PNG is embedded. The source PNG is kept in `faces/` but not built in.
- The header's ZYME mark went too, because it was the same file. The header keeps the 42 px the mark gave it, so the window's 700 px minimum (and its test) stands.
- The deck overlay and Foundry draw no back of their own, so `CardBack` is the only back. Nothing else needed changing for them.

**Files:** `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/src/faces.rs`, `crates/zyme-deck/src/main.rs` (the `set_back_mark` call removed), `crates/zyme-deck/faces/back-mark.png` (deleted), `crates/zyme-deck/faces/zymeOS_logo_only.png` (added), `apps/deck.md`, `components.md` (Deck row text only).





## [466] #818 — Modes: 1.0 ships Floating only, Tiled hidden behind a switch (30 November 2026)

**What:** Tiled is held back from 1.0 behind `"mode": {"offer_tiled": true}` in `settings.json`, off by default. Off, Settings has no MODE row, Hello skips its mode step, the generated Wayfire config has no `[simple-tile]` section, and a saved Tiled starts Floating with the word left in the file.

**Where:** `feature/466-floating-only`, on `burn/2026-11-28-deck-mirror` via PR #833.

**Choices:**
- The switch is a key in the `"mode"` area (`Mode::offer_tiled`), not a build-time constant. The author can then try Tiled on a built machine, and Tiled's tests run in every build with the key set. No UI turns it on.
- `Mode::preset()` is now the mode in effect: Floating while Tiled isn't offered. `Mode::saved()` is the stored word. The generator and the follower read the mode in effect, so a saved Tiled loads no plugin and tiles no window, and nothing rewrites it.
- Off, the generator drops the base's whole `[simple-tile]` section, including the comment that introduces it (`wayfire::without_section`). The base file and its section stay as they are for when Tiled returns.
- The Keys sheet never listed a tiling bind (`keys::BINDS` has none), so it is unchanged. Settings' and Hello's shipped docs drop Tiled and the tiling drag.
- The Settings page refuses `tiled` while it isn't offered. Hello's steps are worked out per welcome (`welcome::steps`), so a first boot has three steps on Linux and two elsewhere.

**Files:** `crates/zyme-settings/src/{mode.rs, wayfire.rs, keys.rs, keys_page.rs, tests.rs}`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/docs/settings/index.md`, `crates/zyme-hello/src/{welcome.rs, tests.rs}`, `crates/zyme-hello/docs/hello/index.md`, `apps/settings.md`, `apps/hello.md`, `components.md`, `decisions-log.md`

## [456] #809 — Deck: Skim's turned card shown large in the panel, click to enlarge (30 November 2026)

**What:** While Skim's card is turned, its face lies large in the right-hand panel above Keep and Bury, named under it, and opens in the card zoom on a click; the deck keeps a back on top. A departure from Zyme Draw on the author's word.

**Where:** `fix/456-deck-skim-panel`, via PR #831.

**Choices:**
- The face is at the panel's width (292 × 407 px) where the room allows, else as tall as the room the round's other rows leave above the dock, never under 96 px: about 305 px on Qt at both 700 and 880 px tall, so Keep and Bury never scroll.
- The panel's scroll gets a preferred and maximum size and a width of its own, rather than a Flickable's default of its rows' (which made the face's height a binding loop). Other panels lay out as before; the minimum-size tests pass unchanged.
- The tools block is split into a head, the turned face and a body, the gaps moved into padding so every other panel spaces exactly as before.
- The zoom is a new `studio::Zoom::Turned` (a small edit outside the footprint), so `Zoom::Panel` keeps meaning the Coda and the Stash Return.
- The room test turns Skim's card and tries seeds from 440 until one leaves a card on top to turn, so Skim's tallest form is measured.

**Files:** `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/src/main.rs`, `crates/zyme-deck/src/studio.rs`, `crates/zyme-deck/src/card.rs` (a doc comment), `crates/zyme-deck/src/card/deckwise.rs`, `crates/zyme-deck/src/tests.rs`, `crates/zyme-deck/src/tests/room.rs`, `crates/zyme-deck/docs/deck/session.md`, `apps/deck.md`, `components.md`




## [455] #804 — Matte: the cutout on ONNX Runtime, for Deck's Stamp and Reverberate, Z and Promise (30 November 2026)

**What:** `zyme-matte` now runs U²-Net-p on ONNX Runtime from `zyme-onnxruntime` where the library loads, the same way the Upscaler does (`ort` with `load-dynamic`, behind an `ort` feature). Where it doesn't load, the unchanged `tract` path runs. Matte, Z, Promise and Deck are packaged with the feature and recommend `zyme-onnxruntime`. At Stamp's size a cutout takes 0.38 s instead of 1.04 s, and the masks are identical; the timings are in `apps/matte.md` §7.

**Where:** `feature/455-matte-ort`, on `burn/2026-11-28-deck-mirror` via PR #829.

**Choices:**
- The engine choice is the Upscaler's `choose` rule, and it lives in the library: `Options { engine, threads }` and `Matte::load_with`, with `Matte::engine` and `fell_back` reporting what ran. Only `Error::Engine` falls back to `tract`. The fallback is said once on stderr, by `--run` and by `zyme_matte::subject` (Z, Promise, Deck).
- Threads: half of `available_parallelism`, from 1 to 4 (`default_threads`). `num_cpus` would have been a new dependency of this crate, and past 4 threads the gain at Stamp's size is under 10%. Spinning is off and the CPU arena is off, as in the Upscaler. `tract` stays on the calling thread, as before.
- ONNX Runtime is handed the cached model file itself (`commit_from_file`): same weights, same hash, nothing new downloaded. `ort` is pinned to the Upscaler's `=2.0.0-rc.15`, so `Cargo.lock` only gains one dependency line.
- The packages *recommend* `zyme-onnxruntime` rather than depend on it, since each one still cuts without it. Matte's own package is built with `ort` too. Z's and Promise's new `ort` features turn on Matte's, and Deck's `ort` now turns on both the Upscaler's and Matte's.
- The engine comparison (`onnx_runtime_gives_tracts_mask`, within 1 in 255) is `#[ignore]` like the crate's other model tests, because it needs the downloaded weights. Where the library doesn't load, it is passed over. A `bench` example measures both engines.

**Files:** `crates/zyme-matte/{Cargo.toml,README.md,src/engine.rs,src/ort.rs,src/lib.rs,src/main.rs,src/subject.rs,src/tests.rs,examples/bench.rs}`, `crates/zyme-{z,promise,deck}/Cargo.toml`, `Cargo.lock`, `apps/matte.md`, `apps/deck.md`, `components.md`.




## [454] #808 — Deck: remove Splatt's last traces (30 November 2026)

**What:** Splatt is out of `cards::DESIGNS`, so no list, deck builder, face or deck file offers it; a saved deck naming it loads with it dropped. `apps/deck.md` keeps one line saying it's left out and why.

**Where:** `fix/454-deck-splatt`, via PR #830.

**Choices:**
- Transfer and Shattered Transfer had no leftovers in the crate (never listed, no face, no test); only the doc comment on `DESIGNS` names them, as cards Zyme Draw stashed, and it stays.
- The unbuilt-card path (`editor::available`, the "not on this machine" tag, the turn-back notice) is kept, dormant, since every design is now built: removing it would touch `main.rs` and `ui/app.slint`, outside the issue. Its notice keeps a unit test with a built card standing in.
- The window test that turned a Splatt deck back is now `a_deck_naming_a_card_left_out_begins_without_it`: the carried deck begins, and the editor still fits at the minimum size with an error and an illegal deck.
- The zoom and text-face tests that used Splatt as the one card without art now use Ghost's text face and Foundry's Proof (no face).
- The shipped `deck/editor` page drops its paragraph on cards not on this machine; the other heavy-card mentions in `apps/deck.md` say "the heavy cards".

**Files:** `crates/zyme-deck/src/cards.rs`, `crates/zyme-deck/src/faces.rs`, `crates/zyme-deck/src/tests.rs`, `crates/zyme-deck/src/editor/tests.rs`, `crates/zyme-deck/docs/deck/editor.md`, `apps/deck.md`

## [452] #806 — Deck: smooth strokes and warps while dragging, measured first (30 November 2026)

**What:** `zyme-deck --bench` times Deck's drags at 2400 × 3000 as `zyme-z --bench` times Z's; the four over a frame (Smieer at its largest, Gwarp's node, the Hue and Bruise sliders) now take Z's and Promise's routes, and every gesture measured is within 16.7 ms a move on the dev box, the committed piece unchanged.

**Where:** `feature/452-deck-smooth-drag`, on `burn/2026-11-28-deck-mirror` via PR #828.

**Choices:**
- Gwarp's drag and the Hue and Bruise sliders are shown through [179]'s overlay, exposed as one opt-in route on `Piece`: `hold_view`, `stand_view` and `let_go_view`. With nothing standing in it, the held layer is drawn through its mask with its filter, adjust and opacity put on at the view's size each frame (`Overlay::live`). Z and Promise never call it, a gesture's press lets it go, and no existing canvas test changed.
- Smieer's dabs and Reverberate's impressions work their rows on threads in [180]'s bands (at most 8, at least 64 K pixels). Each row reads and writes only its own, so the pixels are the ones laid one by one, and two tests hold it against the old loops. A Smieer dab no longer keeps its pickup up where the dab is clear, since nothing is ever laid there.
- The bench's shape: a fresh session of the one card per gesture, both opening pictures placed, brushes at their Size slider's top (300 px), a 1 ms tick a move, and a stand-in cutter so no model loads. It plays no sound, opens no guide, prints the table, and `ZYME_BENCH_ONLY` filters the gestures. Lift isn't measured: it's parked ([453]) and no deck deals it.
- The cost moved to the ends, as rule 4 has it: a slider's release flattens the piece whole (about 30 ms, from nothing), and Gwarp's press holds the view (about 20 ms, from nothing).
- The mask brush, Bruise's paint-in, Move and its handle were already on the canvas's routes and within the frame, so they're unchanged.

**Files:** `crates/zyme-deck/src/bench.rs` (new), `src/main.rs`, `src/card/{gwarp,hue,bruise,smieer,reverberate}.rs`; `crates/zyme-canvas/src/{piece.rs,overlay.rs,canvas/tests.rs}`; `apps/deck.md`, `core/performance.md`, `components.md`.




## [467] #819 — Impress: a headless round of 12 over loopback, timed (30 November 2026)

**What:** `rehearsal::run` plays a whole round of twelve over loopback with no window, checks what must hold, and returns the timings. A player drops mid-showing and another joins late. The test `a_round_of_twelve_over_loopback` and `zyme-impress --rehearse` share it, and the timings are in `apps/impress.md` §3.

**Where:** `feature/467-impress-twelve`, on `burn/2026-11-28-deck-mirror` via PR #826.

**Choices:**
- Players run in the same process: one thread each, with its own `Player` over real TCP sockets. Every note is timed against one `Instant`, so the gaps between machines carry no clock skew, and no binary needs building beside the test.
- The tolerances are the clock's ticks on all twelve machines within 250 ms (`CLOCK_TOLERANCE`; the window shows whole seconds) and the whole showing over before one picture's 15 s, so neither the drop nor the late join made any picture wait.
- The drop happens at the fourth picture, before its vote. To keep the late join deterministic, one player holds their stars until the newcomer is seated, so the newcomer always arrives mid-showing and twelve pictures are still shown.
- The bytes are seeded, not images: 1 MB per dealt picture and 4 MB per hand-in, because the wire never decodes. The clock runs 3 s; collecting and showing keep the game's 10 s and 15 s.
- The flag is `--rehearse`, not `--bench`, because `bench.rs` already names the toolsets. It returns before `zyme_app::init` and reads no settings.

**Files:** `crates/zyme-impress/src/rehearsal.rs` (new), `src/lib.rs`, `src/main.rs`, `src/tests.rs`; `apps/impress.md`, `components.md` (row text).




## [465] #817 — Hello: the tour step removed, the last page points to Docs (30 November 2026)

**What:** the welcome's "A tour is coming" step is gone, so it ends on the Pull step. That last page now has one line and an **open Docs** button, which opens Docs' front page. The ruling is recorded in `decisions-log.md` and `apps/hello.md`.

**Where:** `fix/465-hello-no-tour`, on `burn/2026-11-28-deck-mirror` via PR #825.

**Choices:**
- The line: "Every app in Zyme has a page in Docs. Start there whenever you want to know more." The button is "open Docs", lowercase like Hello's other buttons.
- The button opens `docs/index` (Docs' own page, which lists every app), not Hello's own entry. A new person's next question is about the apps.
- The line and button go with whichever step is last (`Welcome::docs`), so outside Linux, where there is no network step, the welcome ends the same way. They sit under Pull's own button and note. Opening Docs leaves the welcome open; **finish** still ends it.
- Docs is started through `zyme_app::docs::show` behind a `start_docs` test seam, as Deck does. The window test presses the button and checks that `docs/index` was asked for, without starting any program.
- `the_welcome_rendered_step_by_step` is an ignored test you run by hand (`ZYME_LOOK_SHOT`). It renders every step offscreen in each look through `zyme_app::testing::render_each_look`, with no new dependency.

**Files:** `crates/zyme-hello/src/{welcome.rs,main.rs,tests.rs}`, `ui/hello.slint`, `docs/hello/index.md`; `apps/hello.md`, `components.md`, `decisions-log.md`.

## [458] #811 — Deck: Foundry's description text re-wraps when its box is reshaped (30 November 2026)

**What:** The description's side handles now reshape its box: its width changes, and the text re-wraps at the same type size, with the height following the lines. A word longer than the box stands out past its edge, whole. The wrap is worked out once, from the face's own advances, and serves the face, the cast and the editing field alike.

**Where:** `feature/458-foundry-text-wrap`, on `burn/2026-11-28-deck-mirror` via PR #824.

**Choices:**
- The editing field never wraps with its own font. Rust gives it the face's lines, with each wrap as U+2028 (a hard break to Slint's layout), which becomes a space again in the text that is kept. After each keystroke the field takes the re-wrapped lines, and its caret is mapped across (`setting::plain_offset`, `shown_offset`).
- A word longer than the box overflows the box's right edge, drawn whole, instead of widening the box as Fabric's `Textbox` does. The minimum width is one em of the description's type, 26 face pixels at scale 1 (`setting::MIN_WIDTH`).
- Old casts: a learned home opens at least as wide as its text's longest word, which is the width Fabric gave it. So a plate sealed before this change opens unchanged. There is no format marker: the width is still the home's `width` in `deck.json`'s `foundry.slot_homes`.
- The side handles are the same squares as the corners. The name and type line keep their corners only, because they are single lines (Zyme Draw's `IText`).
- The corner handles still scale the type, and the lines are kept, since the wrap is worked out at scale 1.

**Files:** `crates/zyme-deck/src/foundry/{setting.rs,tests.rs}`, `src/studio/typeset.rs`, `src/main.rs`, `ui/app.slint`, `docs/deck/foundry.md`; `apps/deck.md`.




## [453] #807 — Deck: park Lift (30 November 2026)

**What.** Lift is parked by the author's word: it's out of the pool, the deck builder, Foundry's commissions and every session, and a saved deck that names it loads without it. Its code, face and tests stay in the crate. The drag-after-box bug is not fixed.

**Where.** `fix/453-deck-park-lift`, via PR #823.

**Choices.**
- Parked designs go in their own list, `cards::PARKED`, rather than carrying a flag in `cards::DESIGNS`. `cards::design` never reads that list, so `resolve`, the editor's `counts_of` and `Chosen::unbuilt` all drop Lift the way they drop a retired id, and every pool index stays as it was.
- Lift is out of `registry::BUILT` and the registry's match, so no id makes the card.
- `tests/pool.rs` plays `card::lift::Lift` directly: the kit makes it in Fracture's place, the way [438] makes its test cards. All the assertions are unchanged.
- Foundry follows the pool, so Lift can't be commissioned. Its tests use Fracture (also scarce) where they used Lift, and now also check that Lift can't be commissioned.
- A saved deck keeps its stored label count (Lift copies included) until it is loaded. Loading drops Lift and shows no notice.

**Files.** `crates/zyme-deck/src/cards.rs`, `crates/zyme-deck/src/registry.rs`, `crates/zyme-deck/src/editor/tests.rs`, `crates/zyme-deck/src/tests/pool.rs`, `crates/zyme-deck/src/foundry/tests.rs`, `crates/zyme-deck/docs/deck/editor.md`, `crates/zyme-deck/docs/deck/session.md`, `apps/deck.md`, `components.md`, `decisions-log.md`

## [443] #783 — Deck: the ground picker (29 November 2026)

**What:** Zyme Draw's `GroundPicker` in the opening's placement: GROUND, its eight swatches and Custom (the suite's colour picker), painted live onto the piece's ground layer and baked in at the opening's commit, so every round and the export carry it.

**Where:** `feature/443-deck-ground-picker`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #799).

**Choices:**
- The ground is the piece's ground layer repainted in place, with no undo step (`Studio::set_ground`), as `fillMaster` floods the master outside the mask history. Nothing new in `zyme-canvas`.
- It isn't kept: Zyme Draw holds it in `useState` and resets it on restart, so each new composition and each return to setup opens on Paper, and nothing goes in `deck.json`.
- The picker sits in the panel's tools under the brush, inside the block `tests/room.rs` checks at the 700 px minimum. Custom reuses the colour row's picker by its target (`"ground"`), so the picker opens on the ground.
- The picker isn't carried by `Panel`, so Foundry's `casting.rs` is left as it is; the window reads `Studio::ground()`.
- Left as Zyme Draw has them: Closer fills past the piece with its own white, and Foundry's face stays white. `Setup.jsx`'s "background" (an install) and `BgTextureSwitcher.jsx` and `tokens.css`'s backdrop aren't the piece's, so they aren't ported.

**Files:** `crates/zyme-deck/src/ground.rs` (new), `src/lib.rs`, `src/studio.rs`, `src/main.rs`, `ui/app.slint`, `src/tests.rs`, `src/tests/ground.rs` (new), `docs/deck/session.md`; `apps/deck.md`.

## [444] #784 — Deck: the card flip's sound, and a reduced-motion flip (29 November 2026)

**What:** each card that turns over plays Zyme Draw's `cardflip.mp3` at half volume through PipeWire's `pw-play`, run as a program and never waited on by the window; `deck.json`'s `reduced_motion` makes the four turns Zyme Draw's `prefers-reduced-motion` blocks drop instant.

**Where:** `fix/444-deck-flip-sound-reduced-motion`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #798).

**Choices:**
- The file ships as Zyme Draw's mp3, unconverted (3 KB), at `/usr/share/zyme/deck/sounds/`, found from the binary with the crate's `sounds/` as fallback (as the plates): trixie's `pw-play` reads mp3 through libsndfile 1.2.2, built with mpg123.
- The sound rides the turn, not the click: `main.rs`'s `flip_sounds` plays once for each rise in the deal count, the panel's beat count, and the top card shown in place, as Zyme Draw's plays on each flip's mount (`DealtCard`, `Card`'s `flip`); a falling count (a new session) is silent. The sound plays with reduced motion on too, as Zyme Draw's does.
- `pw-play` (`pipewire-bin`, already in the image through `pipewire-audio`) is recommended, not depended on: without it the flip is silent and Deck runs. A thread waits on each player so the window never does and no child is left unreaped.
- The suite has no reduced-motion setting, so it's `deck.json`'s `reduced_motion` (false, read when the window opens, nothing in Settings). On, the four animate blocks in `app.slint` that map to Zyme Draw's three CSS blocks take 0 ms: the deal flip, the in-place turn (both `.deal-flip-inner`), the panel's card (`.card--flip`) and the dock's one-shot line (`.dock-notice`).
- One test seam, `play_flip` (as `start_docs`), and an `out` property `dealt-flip` so a test can see the flip is instant.

**Files:** `crates/zyme-deck/src/sound.rs` (new), `crates/zyme-deck/sounds/cardflip.mp3` (new, from Zyme Draw), `crates/zyme-deck/src/lib.rs`, `crates/zyme-deck/src/main.rs`, `crates/zyme-deck/src/tests.rs`, `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/Cargo.toml` (assets, recommends), `crates/zyme-deck/docs/deck/session.md`, `apps/deck.md`.

## [442] #782 — Deck: Soften, the mask brush's third mode (29 November 2026)

**What**: Soften (S) is built into the standing mask brush as `brushCore.js` has it: under the stroke the mask moves towards its own blur, the blur's sigma half the dab's radius. It is in the mode row wherever Zyme Draw's is (placements, the stash's return, the graft and Stencil cards, Fracture, Foundry's panel art), and on the Keys sheet and the hover names.

**Where**: `feature/442-deck-soften`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #795).

**Choices**
- The blur staging lives in `zyme-canvas` as one more reveal effect (`Effect::Soften`), opted into with `Canvas::soften` (off unless an app sets it; Z and Promise never do). It reuses the reveal brush's tiles: the mask's blur is made a tile at a time, only where the brush reaches, from the mask as the press found it. So a stroke costs what a Blur stroke on a mask costs, and nothing is staged for the whole picture. It is one stroke, so one undo step, and it exports as shown.
- The mix is `applyMaskOp`'s three canvas passes worked out in concealment (1 − grey): s·a·b + c·(1 − s·a)·(1 − s·a·b), with nothing past the mask's edge concealed. That is Zyme Draw's `source-over` after its `destination-out`, which is not a plain lerp. A unit test holds `soften` to hand-worked values, and a canvas test holds a whole stroke to it within a level.
- Soften's icon is `zyme-app`'s Blur, because `zyme-app` has nothing like Zyme Draw's feathered dot and an icon of its own would mean editing `zyme-app`. The hint is `brush.soften`, with no subject.
- From Soften, X does nothing, as in `sessionBindings.js`. Every brush's opening and the round's end clear `Canvas::soften`, so it never outlives the mode.
- The Keys sheet's row is now "W  E  R  S", with Zyme Draw's words joined, so the sheet keeps its height.

**Files**: `crates/zyme-canvas/src/{canvas.rs,reveal.rs,canvas/tests.rs}`; `crates/zyme-deck/src/card/{graft.rs,reveal.rs}`, `src/foundry/panel.rs`, `src/main.rs`, `src/tests.rs`, `docs/deck/{session,foundry}.md`; `apps/deck.md`, `core/canvas.md`.

## [447] #790 — Deck: Bruise as an adjustment under a painted mask (29 November 2026)

**What**: Bruise is now what the author describes: the piece flattened into a layer over itself carrying `hsvFilterString`'s CSS filter, its mask black. The mask Brush paints it back in white, the sliders stay live over what was painted, and the deck's flatten bakes it. `Canvas::recolour` and Noise's `Effect::Shift` are removed from `zyme-canvas`, with their tests and their `core/canvas.md` paragraph.

**Where**: `fix/447-deck-bruise-adjustment`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #794).

**Choices**
- The adjustment is Hue's arrangement (a flattened copy with `LayerProps::filter`) plus Fracture's black-to-white mask route (`Card::placed`, the studio's `target_mask`), not a true adjustment layer. The canvas's adjustment layers carry `Effect::Hsv`, not the CSS filter, and making them carry it would be a structural change. So Zyme Draw's numbers hold exactly, and `zyme-canvas` changes only by the removal.
- Bruise keeps Zyme Draw's `BrushControls`, with Influence 0–100% (not the mask brush's Strength 5–100%). `reveal::Brush::effect` now gives Influence whatever the tool. Influence is the mask Brush's strength, capped per stroke as Zyme Draw's `globalAlpha` is.
- Zyme Draw's Bruise has no Erase, so there is no mode row, and X, E and R do nothing. The brush only paints white.
- A slider move sets the layer's filter in place and is not an undo step, as before and as in Zyme Draw. A stroke is one canvas undo step. The sliders now change what is already painted (the issue's spec), where Zyme Draw locks each stroke's shift.
- Restart (cleanup) takes the adjustment layer away, as Hue's does. Nothing is kept beside the layer (no `keep_source`).

**Files**: `crates/zyme-deck/src/card/bruise.rs`, `card/reveal.rs`, `src/tests.rs`, `docs/deck/session.md`; `crates/zyme-canvas/src/{canvas.rs,reveal.rs,canvas/tests.rs}`; `apps/deck.md`; `core/canvas.md`.

## [369] #635 — Deck: Foundry's graffiti rounds, Proof and casts (29 November 2026)

**What**: Foundry finished: after the Press, Zyme Draw's working deck (14 of Deck's own cards) is dealt a round at a time on the face until a Proof ends the cast, which writes the 745 × 1040 face and its master, corners cut, to the casts folder; a run gives its impressions from the one base.

**Where**: `feature/369-deck-foundry-rounds-casts`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #797).

**Choices**
- The rounds reuse the session's round machinery unchanged (`take_up`, `draw_pressed`, `committed`): the studio's phase checks treat a cast's rounds as a session's, and only the deal, the end of a round and the dock are Foundry's (`studio::rounds`). The ten cards are unchanged; none reads the page's size, and their pictures now land fitted to the canvas they're read for (`Work::Pictures`' `size`).
- The working deck is shuffled at the Press rather than when the cast opens (nothing reads it before, and the dealt commission keeps its seed). A cast keeps no Plinth states.
- Casts go to `deck.json`'s `foundry.casts`, else `foundry/` in the output folder, named as Zyme Draw's server names them; a name already taken moves on to `-2` as the composition's does. The face is drawn down by a triangle filter; each corner pixel keeps its coverage of the 5% radius. Open output folder opens the casts folder.
- The Proof's drop-in words point at a set in the card faces folder (`<id>.png`, `<id>.<N>.png` past the first impression), Deck's counterpart of `assets/cards/`. The Proof wears Zyme Draw's text face, the Coda's kind.
- Shift+R already reached the dispatcher in a cast (the earlier test set Shift on the press, not on the canvas); the keys now take the focus back whenever a slot's edit ends. "Continue to the type" lets the picture go, its handles away, since Zyme Draw never picks it by itself.

**Files**: `crates/zyme-deck/src/foundry.rs`, `src/foundry/casts.rs` (new), `src/foundry/tests.rs`, `src/studio.rs`, `src/studio/rounds.rs` (new), `src/studio/casting.rs`, `src/studio/typeset.rs`, `src/faces.rs`, `src/main.rs`, `ui/app.slint`, `src/tests.rs`, `docs/deck/{foundry,index}.md`; `apps/deck.md`.

## [368] #634 — Deck: Foundry's type and the Press (29 November 2026)

**What**: Foundry's THE TYPE and the Press, ported from Zyme Draw's `typeLayer.js`, `fonts.js`, `rarity.js` and `slotHomes.js`: after Continue to the type (or Enter), a dealt style pair sets the name, type line, description and rarity mark over the plate, live (picked, dragged, sized, nudged, edited, inked, re-dealt with N) until the Press seals art, plate and type into the master, keeps the base and remembers the homes per plate.

**Where**: `feature/368-deck-foundry-type-press`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #793).

**Choices**
- The rasterising route: Deck draws each slot itself with `ab_glyph` (already in the workspace) at the master's scale, laid out as Fabric lays `IText` and `Textbox`. The window shows those pictures over the face in a Slint `TypeLayer`, and the Press lays the same pictures into the master. The sealed face matches the screen at 3× because both use the same pictures, so there are no two renderers to keep in step. Nothing is added to `zyme-canvas`.
- A slot is edited in a Slint field in its place, set in the house font at the slot's size and ink, because Slint 1.18's Qt backend has no route to register a face at run time. On Enter, Esc or a press elsewhere the slot is drawn again in its dealt face.
- Not ported: turning a slot (Fabric's `mtr` and `, .`) and its one-axis edge stretch. The issue's spec is drag, resize and edit. `angle` is stored as 0 so the remembered homes keep Zyme Draw's record shape. With no slot picked, the arranging keys move the picture, not Fabric's topmost object (the mark). The type has no undo, as Zyme Draw binds none there.
- Homes live under `deck.json`'s `foundry.slot_homes` by plate file name (Zyme Draw's localStorage). The seven faces ship as package files at `/usr/share/zyme/deck/fonts/<style>/<role>/`, with their licences beside them and again under the package's doc, and fall back to the crate's `fonts/` in a source build, as the plates do.
- The test speed: Foundry's tests cast on a 1× face (`Foundry::master`, kept across Shift+R), and `contain`'s test fits into the face rather than the master. The cast test runs in about 3 s, the panel test went from 14 s to well under 1 s, and the new type test takes about 5 s. The window test that walks a cast now goes on to the Press.

**Files**: `crates/zyme-deck/src/foundry/{fonts,setting}.rs` (new), `src/studio/typeset.rs` (new), `src/foundry.rs`, `src/foundry/{plates,tests}.rs`, `src/studio.rs`, `src/studio/casting.rs`, `src/card.rs`, `src/main.rs`, `src/tests.rs`, `ui/app.slint`, `fonts/` (7 faces and their licences), `docs/deck/{foundry,index}.md`, `Cargo.toml`; `apps/deck.md`; `Cargo.lock`.

## [333] #577 — Deck: Deeper, on the Upscaler's engine (29 November 2026)

**What**: Deeper, Zyme Draw's inward re-frame with detail restored, built as `deeper.jsx` on `frameCardFactory.jsx` has it: Closer's frame session, the crop always smoothed and laid at once, then past a zoom of 1.05 Real-ESRGAN ×4 through `zyme-upscaler`'s library on the worker, drawn back at the master. A pool card with Zyme Draw's face; without the model the plain re-frame stands.

**Where**: `feature/333-deck-deeper-2`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #791).

**Choices**
- The seam is `Kit::upscaler`, a `fn(Options) -> Result<Upscaler, Error>` (`Upscaler::open` in the program). The tests run the library's real tiling through `Upscaler::with_network` on a stand-in network, and stand in for a missing model with `Error::Missing`, so no test loads the model. `zyme-upscaler` needed no new entry.
- The crop is laid in `commit` on the UI thread, as Zyme Draw's `showMaster` comes before the restore is asked for. Only the restore goes to the worker (`commit_work`), so the dock says "Committing…" and the canvas shows `cardHints.deeper.restoring` meanwhile. At 1.05 and under there's no worker job.
- The Upscaler is opened at denoise 1 (`realesr-general-x4v3` alone, the model Zyme Draw's sidecar runs) for each restore, with its own threads, tiles and engine choice (ONNX Runtime, `tract` without it). Both resamples are Lanczos3 where the browser's are its high-quality smoothing.
- Without the model, or when a run fails, nothing more is said: Zyme Draw's `catch` is silent, so Deck writes one line to stderr only. The package recommends `zyme-upscaler` and `zyme-onnxruntime` (Deeper degrades without them) and is built with Deck's new `ort` feature, as the Upscaler's is.
- `closer::reframe` is now `reframe_with(master, frame, smoothing)`, `frameCardFactory.jsx`'s `smoothing(zoom)` knob, with Closer's behaviour unchanged.

**Files**: `crates/zyme-deck/src/card/deeper.rs` (new), `src/card/closer.rs`, `src/card.rs`, `src/registry.rs`, `src/faces.rs`, `faces/deeper.png` (Zyme Draw's), `src/tests.rs`, `src/tests/{frames,registry,room}.rs`, `docs/deck/{session,editor}.md`, `crates/zyme-deck/Cargo.toml`; `Cargo.toml`, `Cargo.lock`; `apps/deck.md`, `apps/upscaler.md`, `components.md`.

## [445] #785 — Deck: an undo step for every stroke; Char's grey on Zyme Draw's weights (29 November 2026)

**What**: every stroke that reaches its target now leaves an undo step in Deck, even one that changes no pixel, as `brushCore.js`'s `onMouseUp` records it; Char's scorch greys toward Rec. 601 as `char.jsx`'s `scorch` does (pure green at the defaults is (37, 101, 37), the JS's numbers).

**Where**: `fix/445-deck-undo-char-grey`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #792).

**Choices**
- The empty step lives in `zyme-canvas`'s history and is opt-in. `Canvas::steps_every_stroke` (off by default, on only in Deck's `Studio::new`) keeps a `Step::Many(vec![])` for a brush stroke whose dabs reached the picture (`touched`) and changed nothing. `Piece::keep_unchanged_step` is public for an app's own strokes, and Smieer's and Reverberate's releases call it when their layer comes back unchanged. Z and Promise leave it off; `Piece::end_step` now returns whether it recorded.
- "Reaches its target" is the canvas's own `touched` (the dabs met the layer as the press found it), the nearest fit to `resolveTarget`. A stroke that reaches nothing is still no step, in Deck as in Zyme Draw. Lift and Etch are left alone because they don't use the stroke engine.
- Char's grey is a weights choice on the layer filter: `zyme_format::Luma` (`Rec709`, CSS's and the default; `Rec601`), the `Filter::luma` field, which only `saturate()` reads and which is left out of a manifest at the default. Only Char sets it. There is no raw copy and no dependence on `Canvas::recolour`. This is an edit to `zyme-format`, outside the issue's Touches: the filter maths lives there, not in `zyme-canvas`.
- The issue says Rec. 601 for `char.jsx`/`shatter.js`, but `shatter.js`'s `computeLum` reads in Rec. 709, so Deck's shatter reading keeps 709. Only the scorch moves.
- The session test's allowance is gone. Every worked card that offers Undo must hold a step after its work, changed or not, and Closer stays the one that offers none.

**Files**: `crates/zyme-format/src/{filter.rs,lib.rs}`; `crates/zyme-canvas/src/{canvas.rs,piece.rs,canvas/tests.rs}`; `crates/zyme-deck/src/{studio.rs,tests.rs,tests/pool.rs,card/stencil.rs,card/smieer.rs,card/reverberate.rs}`, `docs/deck/session.md`; `apps/deck.md`; `core/canvas.md`.

## [440] #765 — Deck: the panel leaves a card's tools almost no room at small window sizes (29 November 2026)

**What**: the window is 700 px tall at its smallest, and under 880 px the dock takes a small form, so every built card's tools show whole above it at the minimum size, no scrolling. A test deals each built card at its tallest and holds it.

**Where**: `fix/440-deck-panel-room`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #789).

**Choices**
- Measured on Qt's fonts, every built card at its tallest (graft cards with Erase in hand): Fracture with its brush is the tallest at 452 px, which needs an 877 px window beside the full dock. That's over what a 1366 × 768 screen holds, so the minimum is 700 px and the dock shrinks below 880 px instead.
- The small form: the deck and the dealt card at 72 px tall, side by side, with the count and the standing line beside them, not under. Delay's token is 32 px wide in it. Every line Zyme Draw's dock carries is still there. Above 880 px the dock is Zyme Draw's, unchanged.
- The dock no longer stretches (`vertical-stretch: 0`): the room past its own goes to the tools. Before, the layout split the spare room between the two.
- The form changes with the window's height (`changed height`) rather than through a binding. A binding loops through the window's minimum, and Slint warns that this may panic.
- The panel's title, card and tools are one block (`tools`), measured by `tools-height` / `tools-room`. The layers list under it may still go below the fold.

**Files**: `crates/zyme-deck/ui/app.slint`, `src/tests.rs` (`table_in`), `src/tests/room.rs` (new); `apps/deck.md`; `components.md`.

## [439] #762 — Deck: --screenshot crashes on exit after saving, and needs QT_QPA_PLATFORMTHEME cleared to run without a display (29 November 2026)

**What**: the crash at exit was the session's fcitx5 Qt input method (`QT_IM_MODULE=fcitx`). It deletes a window from Qt's posted events after Qt's thread data is gone. `zyme_app::init` now clears the input method and the platform theme when `QT_QPA_PLATFORM=offscreen`, so `--screenshot` exits 0 with no other variable set.

**Where**: `fix/440-deck-panel-room`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #789).

**Choices**
- The fix is in `zyme-app` (`qt::headless_alone`) because the cause is shared: Terminal's `--screenshot` dumped core the same way, and it exits 0 now too. Z and Gallery go through the same `init`.
- It applies only when the platform is offscreen, so a window on a real display is untouched. The environment is changed with `set_var`/`remove_var` at the top of `init`, before Qt or any app thread starts.
- `QT_IM_MODULES` (Qt 6.7's list) is cleared along with `QT_IM_MODULE`.

**Files**: `crates/zyme-app/src/qt.rs`; `apps/deck.md`; `components.md`; `crates/zyme-deck/src/tests/room.rs` (its run line).

## [441] #780 — Deck: Gwarp, with a port of warpMesh.js (29 November 2026)

**What**: Gwarp, the last light pool card, built as Zyme Draw's `gwarp.jsx`: a 2 × 2 to 5 × 5 lattice over the piece, a node or a cell's four corners dragged, the sheet bent by a port of `warpMesh.js` held to `warpMesh.test.mjs`'s cases, its own undo, Grid, Reset, G and Esc, with Zyme Draw's face. The commit bakes the warp at the master's size.

**Where**: `feature/441-deck-gwarp`, on `burn/2026-11-28-deck-mirror` via PR #800 (built in PR #787).

**Choices**
- The mesh warp is Deck's own (`mesh`), and `zyme-canvas` is unchanged. Its blit fills each oversize triangle's pixel centres, reading back through the inverted affine, bilinear and in Zyme Draw's order. The padded texture is read as the picture clamped at its edge, which gives the same pixels. Row bands run on up to 8 threads and the result is the same whatever the thread count.
- The lattice is Deck's to show: a new `Card::lattice` hook (`card::Guides`), which `main.rs` lays into the canvas view's own warp lattice (`nodes`, `guides`). It's drawn as Z's warp lattice is, square nodes and black-under-white lines, where Zyme Draw draws round handles and highlights the one held.
- The proxy is Zyme Draw's `VIEW_DRAG`: a third of the master (800 × 1000), laid into the layer as 3 × 3 blocks while a drag is under way. At rest the warp is drawn at the master's own size, not Zyme Draw's 2× artboard, so the layer at rest is what the flatten bakes. The commit draws again only if the last drawing was the proxy.
- Esc backing a drag out needed a card's own key to reach it during its stroke. `Studio::control` now lets `Input::Hotkey` through while a card lays a stroke, so Lift's Esc also clears a marquee mid-drag, as its docs already said.
- Reset is a Button row of its own above Undo and Redo, where Zyme Draw puts it beside them, so `ui/app.slint` is untouched. Grid's "3×3" comes from a unit for each value (`×2` to `×5`).

**Files**: `crates/zyme-deck/src/mesh.rs` (new), `src/card/gwarp.rs` (new), `src/card.rs`, `src/lib.rs`, `src/registry.rs`, `src/faces.rs`, `faces/gwarp.png` (Zyme Draw's, byte for byte), `src/studio.rs`, `src/main.rs`, `src/tests/pool.rs`, `docs/deck/{session,editor}.md`; `apps/deck.md`; `components.md`.

## [367] #633 — Deck: Foundry's entry, Commission, Plate and Panel (29 November 2026)

**What**: Foundry, Zyme Draw's card maker, opens inside Deck from a door beside Begin session. It runs THE COMMISSION (chosen or dealt, carrying name, type line and rarity), THE PLATE (Zyme Draw's eight, the run, the tint) and THE PANEL (twelve dealt, one under the plate with the standing mask brush, put back). Its rules (`foundry::Cast`) are tested with no window.

**Where**: `feature/367-deck-foundry-entry`, on `burn/2026-11-28-deck-mirror` via PR #788.

**Choices**
- Layout for [368] and [369]: `src/foundry.rs` holds the rules (`Cast`, a port of `foundryReducer`) and what the studio keeps of a cast. `foundry/{commission,plates,panel}.rs` are the steps so far, and `studio/casting.rs` is the table (canvas, worker, panel). The panel picture is a card in hand (`foundry::panel::Art`), so picking, Move, the mask brush, the arranging keys and undo are the placement's own, unchanged.
- The plates ship as package files (`/usr/share/zyme/deck/plates`, 19 MB, through `package.metadata.deb`), found beside the binary as the Upscaler's models are, else the crate's `plates/`. They are not built in, so the binary's size is unchanged. A chosen plates folder and a panel-art folder are kept in `deck.json`'s `foundry`.
- The plate is the face's topmost layer. Its tint is the layer's CSS filter, written straight to that layer in no history, as Zyme Draw's sits outside the mask brush's undo. Undo reaches the picture's moves as well as its strokes, as a placement's does in Deck.
- Not drawn yet: "Continue to the type" (with the type, [368]). Also not ported: the face's fixed, unzoomable view and its rounded CSS corners. The face sits under Deck's camera, and the plate's transparent corners show the white ground.
- New in Deck's own code: `Control::Stepper` (Run), `guide::Area::Foundry` (`deck/foundry`, opened by itself the first time), `Work::Plates` / `Work::Plate`, Work::Pictures' `contain`, N re-dealing the panel grid, and `--screenshot … --foundry`. `decisions-log.md` gains the ruling of 21 November ("Foundry inside Deck"), which no entry recorded.

**Files**: `crates/zyme-deck/src/foundry.rs`, `src/foundry/{commission,plates,panel,tests}.rs`, `src/studio/casting.rs` (new); `src/studio.rs`, `src/card.rs`, `src/guide.rs`, `src/lib.rs`, `src/main.rs`, `src/tests.rs`, `ui/app.slint`, `plates/01–08.png` (Zyme Draw's, byte for byte), `Cargo.toml` (deb assets), `docs/deck/{foundry,index,opening}.md`; `apps/deck.md`, `components.md`, `decisions-log.md`.

## [332] #576 — Deck: Smieer, Fracture, Lift and Subliminal Etch (29 November 2026)

**What**: four of the five light pool cards ported from Zyme Draw and dealt from a deck spec (Smieer, Fracture, Lift, Subliminal Etch), each with its face, panel, keys, tests and docs, plus the card-undo hook Zyme Draw's own-history cards need. Gwarp is not built: it waits on a mesh warp at the master and a lattice Deck can show (`apps/deck.md` §5).

**Where**: `feature/332-deck-light-pool`, via PR #779.

**Choices**
- Order: Smieer, Fracture, Lift, Etch, with Gwarp left out. Gwarp needs a renderer (`warpMesh.js`'s surface, skirt and blit) and a lattice overlay the canvas only draws for its own warp. Lift and Etch fit the trait once three small hooks were added. The issue's "Gwarp and Smieer are the canvas's warp and smudge" is set aside: both canvas tools differ from Zyme Draw's maths, so Deck lays its own (Smieer) or waits (Gwarp), and `zyme-canvas` is unchanged.
- The card-undo hook is `Card::history` (None means the canvas's history, `Some((can undo, can redo))` means the card's) with `Card::step`. Ctrl+Z and Ctrl+Shift+Z now go through `Studio::undo`. Lift holds both while a copy is in hand; Etch keeps its glyph's own 50 snapshots. Lift also brought `Card::follows`, which hands the pointer's moves with no press to the card, and `Card::marquee`, a rectangle drawn as the canvas's ants (Lift's marquee, Etch's frame).
- Smieer and Lift work in a layer laid over the piece, and each stroke or stamp is one canvas undo step, where Zyme Draw replays strokes from the master. Fracture's new seed or scale is laid into its layer with no undo step, as Zyme Draw's redraw in place is none, and it is made where the slider is let go, not on a 120 ms debounce.
- Etch's keys share the rows their keys already have on the Keys sheet (`[ ]` and `Enter  N`), with Zyme Draw's words joined, so the sheet still fits. Esc's row takes "discard a copy in hand". A button row gets a hover name (Zoom in, "Enter").
- Tests that used Fracture as their unbuilt card now use Splatt, which is left out for good.

**Files**: `crates/zyme-deck/src/card/{smieer,fracture,lift,etch}.rs`, `card.rs`, `card/reveal.rs`, `registry.rs`, `faces.rs`, `studio.rs`, `main.rs`, `ui/app.slint`, `tests/pool.rs`, `tests/registry.rs`, `tests.rs`, `editor/tests.rs`, `faces/{smieer,fracture,lift,etch}.png`, `docs/deck/{session,editor}.md`, `Cargo.toml`; `apps/deck.md`; `components.md`; `Cargo.lock`.

## [331] #575 — Deck: Closer and Reverberate (29 November 2026)

**What.** Closer (a 4 : 5 frame laid over the piece, committed to Zyme Draw's crop, the round held open on it for Continue) and Reverberate (the cut-out subject laid as `brushCore.js`'s impressions along each stroke) are built as Zyme Draw has them, with their faces. The house deck is now Zyme Draw's whole 20 cards.

**Where.** `feature/331-deck-closer-reverberate`, via PR #778.

**Choices.**
- Closer's frame is the canvas's Shape placement laid by the card through a new route Deck opts into (`Canvas::lay_frame` / `lift_frame`, zyme-canvas 0.56.0). It behaves like Fabric's frame rect: corners keep the aspect, there are no edge handles, it stops full size where it last fitted, and a press off it drags nothing out. With nothing laid, Z's and Promise's Shape is unchanged. It is drawn as the canvas draws a placement (frame line, marching ants, square handles, a knob 28 px up), not with Fabric's white 6/4 dashes and a control 40 px up.
- Closer's crop is Zyme Draw's `commit` arithmetic, run on the worker (`commit_work`, so the dock says "Committing…" for a moment where Zyme Draw's is instant). Up to `CRISP_ZOOM` it reads by Catmull-Rom, the canvas's own enlargement and its nearest to the browser's high-quality smoothing; past it, nearest pixel. Closer offers no Undo (`Card::undoes`), as Zyme Draw's offers none.
- Reverberate's strokes are laid by Deck into a layer the size of the piece (`Card::strokes` / `Card::stroke`, a `Touch` routed by the studio), because the canvas has no colour stamp tip. The Brush is held only for its ring, `[` `]` and Shift + drag. Each stroke is one `set_layer_pixels` step, so undo and redo use the canvas's history.
- `mulberry32` and `impressionsFor` are ported bit for bit, and the tests check them against values Node printed from the JS. Each stroke's seed comes from the card's own dice, which the studio's dice seed at the deal (`randomize`). Impressions are drawn bilinear (the browser's default smoothing), source over, at the stroke's opacity.
- Departures from the issue's text: the crop fills the piece's own size (2400 × 3000) rather than going through `resize_canvas`, and the stamp is Deck's, not a canvas tip (#127's). Tests that used "closer" or "reverberate" as an unbuilt or faceless card now use "fracture" and "splatt". The editor's tests are rebased onto a 20-card house deck, and the whole-session test now works all nine image cards.

**Files.** `crates/zyme-canvas/src/{canvas.rs,canvas/stencils.rs,canvas/tests.rs,shapes.rs}`, `crates/zyme-canvas/Cargo.toml`; `crates/zyme-deck/src/card/{closer.rs,reverberate.rs}` (new), `src/card.rs`, `src/registry.rs`, `src/faces.rs`, `faces/{closer,reverberate}.png` (Zyme Draw's, byte for byte), `src/studio.rs`, `src/tests.rs`, `src/tests/frames.rs` (new), `src/editor/tests.rs`, `docs/deck/session.md`, `Cargo.toml`; `apps/deck.md`, `core/canvas.md`, `components.md`, `Cargo.lock`.

## [330] #574 — Deck: Rails and Char, a port of shatter.js (29 November 2026)

**What:** Rails and Char, Zyme Draw's Stencil family, built in Deck: one picture dealt at random with no grid, read on the worker for its most shattered mask (`shatter`, a port of `shatter.js`), and the mask cut from it as a stencil placed on the graft chassis, Rails in one colour, Char the photo scorched. Each joins the house deck at one copy (18 cards), with its face.

**Where:** `feature/330-deck-rails-char`, via PR #778.

**Choices:**
- `shatter.js` breaks nothing into pieces. It reads the picture as one alpha mask (ten threshold, band and edge candidates scored by their 4-connected fragments on a 256-wide proxy). So "the fragments" are that mask's islands, and the test holds the scores, the winner and each fragment's bounds and order. The issue's wording suggested geometric shards; there are none.
- Two hooks on the card trait, `sample` (Zyme Draw's `sampleImages(n)`: pictures dealt with no grid, read on the worker) and `shatters` (the reading done there at the picture's own size, then fitted with it). This needs `Picture::reading` and nothing in `zyme-canvas`.
- Rails' new colour goes into the stencil's pixels as they stand, with their alpha kept. A stencil already turned or scaled keeps its place, as Fabric's object keeps its transform.
- Char's scorch is the layer's CSS filter (`saturate()` then `brightness()`), not Zyme Draw's own pixel maths. Deck's Move bakes a turn into the pixels, so scorching again from the photo as dealt would undo the arrangement. The price: CSS greys toward Rec. 709's luma where `scorch` uses Rec. 601's. That's a quarter of the difference at the defaults (8 levels on pure green, about 1 on skin tones) and all of it at Saturation 0. Side by side is the check.
- Rails and Char go in `registry::BUILT` after Stamp, in Zyme Draw's order. That changed the house deck's count in the editor and deck-line tests (16 → 18), the floor and cap arithmetic in two editor tests, and the "no built card takes N" test, which now expects N wherever a card has a colour.

**Files:** `crates/zyme-deck/src/shatter.rs` (new), `src/card/stencil.rs` (new), `src/card.rs`, `src/card/graft.rs`, `src/studio.rs`, `src/registry.rs`, `src/faces.rs`, `src/lib.rs`, `faces/rails.png`, `faces/char.png`, `src/tests.rs`, `src/tests/registry.rs`, `src/editor/tests.rs`, `docs/deck/session.md`, `Cargo.toml` (0.24.0), `Cargo.lock`, `apps/deck.md`, `components.md`.

## [329] #573 — Deck: Steep's colour wash and Cure (29 November 2026)

**What:** Steep and Cure, Zyme Draw's two washes, built in Deck with its controls, defaults and blends, and in the house deck at one copy each (16 cards). Steep's Dye is the first colour row in the panel: `zyme-app`'s swatch and colour picker, the hex beside it, N on the Keys sheet.

**Where:** `feature/329-deck-steep-cure`, via PR #776.

**Choices:**
- The blends live in `zyme-deck` (`card::wash`), not `zyme-format` or `zyme-canvas`. Overlay, color and soft light aren't among `Blend`'s five, and Z and Promise match that enum exhaustively. Each wash works out the W3C blend over the flattened piece as Cs′ = (1 − αb)·Cs + αb·B(Cb, Cs). It goes into a layer the piece's normal blend lays down at the influence's opacity, which gives exactly the spec's result, and the commit's flatten bakes it in, as Hue's layer does. The format and canvas are unchanged. A test holds Deck's multiply and screen to the format's own `Blend::Multiply` and `Blend::Screen`, within a byte.
- Departs from the issue's text. Steep's blends are Zyme Draw's four (`multiply`, `screen`, `overlay`, `color`), not "the existing five". Cure is a layer like Steep's, not a canvas effect.
- The colour row reuses `zyme-app`'s `ZColourSwatch` (opens) and `ZColourPicker`, as they are, where Zyme Draw has a native colour input. It reads label, swatch, hex, named "N — new hue" on hover. The picker's choice goes through `Input::Colour`, as N's does. Changing the dye or the blend is one undo step (`set_layer_pixels`), as Hue's slider releases are.
- N shares the grid's Enter row on the Keys sheet ("Enter  N": "Confirm a grid pick; a new hue on any color control."). A row of its own put the sheet 5 px past the window's minimum height.
- Tests that counted the house deck were moved from 14 to 16: the editor's counts, the custom and lean decks, and the pool's order. The unbuilt card the editor tests carry is now Closer, not Cure. The stash test's commit no longer assumes the next card adds no layer.

**Files:** `crates/zyme-deck/src/card/{wash,steep,cure}.rs` (new), `crates/zyme-deck/src/card.rs`, `registry.rs`, `faces.rs`, `studio.rs`, `main.rs`, `tests.rs`, `editor/tests.rs`, `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/faces/{steep,cure}.png` (Zyme Draw's, byte for byte), `crates/zyme-deck/docs/deck/session.md`, `crates/zyme-deck/Cargo.toml` (0.23.0), `Cargo.lock`, `apps/deck.md`, `components.md`.

## [328] #572 — Deck: Bruise, an HSV brush painted in (29 November 2026)

**What:** Bruise is built: Zyme Draw's `bruise.jsx`, the third reveal brush, painting `hsvFilterString`'s hue, saturation and brightness in from the piece as dealt, each stroke keeping the shift it was pressed with. The canvas's Noise can now reveal an app's recolouring (a `zyme_format::Filter`) in place of its grain, and Bruise joins the house deck at one copy (14 cards) with its face.

**Where:** `feature/328-deck-bruise`, via PR #775.

**Choices:**
- The HSV brush is carried by Noise, not a thirteenth `Kind`: `Canvas::recolour: Option<Filter>` (beside `grain`), read at the press into `reveal::Effect::Shift(Filter)`, made a tile at a time from the kept source (else the press's pixels) and mixed in as the grain is. A new `Kind` would have forced edits to every exhaustive match in Z and Impress. Unset (the default, Z's and Promise's), Noise is grain exactly as before, and no existing canvas test changed.
- Z is unchanged. Exposing the brush in Z would take a thirteenth kind with its name, key, settings id, toolbar icon and order, three new sliders on the options bar wired both ways, and Impress's three tool tables. That is more than a small addition, so it's left for its own issue (`core/canvas.md` says what it would take). Departs from the issue's "Z gets it too" and "Z offers the brush".
- The painted effect is `Filter`'s W3C maths (Hue's since [433]), not `Effect::Hsv`, which departs from the issue's text. Bruise shares `card::hue::hsv_sliders` with Hue, as Zyme Draw's `HsvSliders` is shared.
- `randomize` reproduces `Math.round(Math.random() * 40) - 20` exactly (whole degrees, ±20 drawn half as often), not a uniform `i32` range. Each deal (`Brush::opened`) and each commit or cleanup (`reveal::let_go`) clears the recolouring, so a Dust after a Bruise lays grain.
- A run of one colour is filtered once (`reveal::shifted`), because `Filter::filter` works its matrices out on every call and `zyme-format` stays untouched.

**Files:** `crates/zyme-canvas/src/{canvas.rs, canvas/tests.rs, reveal.rs}`, `crates/zyme-canvas/Cargo.toml` (0.55.0); `crates/zyme-deck/src/card/bruise.rs` (new), `src/{card.rs, card/hue.rs, card/reveal.rs, registry.rs, faces.rs, tests.rs, tests/registry.rs, editor/tests.rs}`, `faces/bruise.png` (Zyme Draw's, byte for byte, 446 KB), `docs/deck/session.md`, `Cargo.toml` (0.22.0); `Cargo.lock`; `apps/deck.md`, `core/canvas.md`, `components.md`.

## [431] #752 — Deck: arranging keys (29 November 2026)

**What:** Zyme Draw's arranging keys in Deck (G-40): with a picture on Arrange, the arrows nudge it 1 px (10 with Shift), `,` `.` turn it 1° (15°), `-` `=` scale it 2% (10%), each press one undo step, and an Arranging row on the Keys sheet. `zyme-canvas` gains `nudge`, `rotate_by` and `scale_by` on the current layer; Z and Promise bind nothing new.

**Where:** `feature/431-deck-arranging-keys`, via PR #775.

**Choices:**
- **Units and pivot follow `sessionBindings.js`.** Fabric's `left`/`top` are on Zyme Draw's 800 × 1000 working proxy, so a nudge is 3 master pixels (30 with Shift). Turns and scales go about the picture's centre (`originX: 'center'`). Scale multiplies as `scaleX *= f` does (× 0.98 / × 1.02, × 0.9 / × 1.1), so down then up doesn't land exactly where it started, as in Zyme Draw. The turn and the scale go through a turn's own commit, from the kept pose, so neither compounds blur.
- **When they apply, where the JS and the issue differ, the JS wins.** The keys apply where Zyme Draw's `arranging` does: a placement or a graft card on Arrange, its pictures landed, never with Erase or Restore in hand. With no picture picked (Esc, or a click off every picture), `transformArrangeTarget` falls back to the topmost interactive object, so Deck's keys reach the topmost placed picture and leave its handles away. The brief read "arrangeable" as a picture picked, so this differs from it.
- **Undo: each press is one step.** Zyme Draw's undo reaches strokes only, so there a key press is in no history at all. Deck's history takes a dragged move or turn as one step, so a key press is one step too, and Ctrl+Z takes back the last key and then the drag before it, as Photoshop's nudges do. A held key's repeats are a step each and are not merged into one.
- **The sheet fits by sharing rows, as W E R already do.** Zyme Draw's four Arranging rows came to 71 px past the window's minimum height (the sheet doesn't scroll, at 22 px a row). Arranging's three key rows are now one ("Nudge 1px (10 with Shift); rotate 1° (15°); scale 2% (10%)."), X shares H's row and 0 shares Ctrl + scroll's, their words Zyme Draw's joined.
- **The key table lives in Deck (`main.rs`'s `arranging`), not `keys.rs`.** The amounts are Zyme Draw's opinion. Adding `CanvasKey` variants would break the exhaustive matches in Z and Promise. Shift's characters (`<` `>`, `_` `+`) are matched too, because Zyme Draw matches the physical key.

**Files:** `crates/zyme-canvas/src/canvas/poses.rs`, `crates/zyme-canvas/src/canvas/tests.rs`, `crates/zyme-canvas/Cargo.toml`, `crates/zyme-deck/src/main.rs`, `crates/zyme-deck/src/studio.rs`, `crates/zyme-deck/src/tests.rs`, `crates/zyme-deck/docs/deck/session.md`, `crates/zyme-deck/Cargo.toml`, `apps/deck.md`, `core/canvas.md`, `components.md`, `Cargo.lock`

## [438] #759 — Deck: the card trait gains the rest of Zyme Draw's registry (28 November 2026)

**What.** Deck's `Card` trait and the studio now carry the rest of Zyme Draw's registry: a round held open on the commit's result with Continue on the canvas (and a slow commit's work on the worker, with its wait line), `randomize`, the colour seed with N, the card's own keys ahead of the shared ones, a mask brush with no Arrange and the brush block alone, and camera commands (`Camera::focus`, `set_zoom_bounds` in `zyme-canvas`). Each is proved by a test card in `src/tests/registry.rs`. No card is built on them, and the house deck and every built card behave as before.

**Where.** `feature/438-deck-card-trait`, via PR #775.

**Choices.**
- Test cards reach the studio through the kit: `Kit::cards` is the registry (`registry::card` by default), and a test swaps in its own card for the image cards' ids. That way the real deal, commit and restart paths run, and no test-only method goes onto `Studio`.
- I took the review's wait line literally: an async commit is `Card::commit_work` (a boxed job for the worker, `Work::Card`) plus `landed`. While it runs the deck says "Committing…", and its answer is dropped by ticket on a restart, as Deck's other worker answers are. No built card uses it, so their commits stay synchronous.
- The colour control is the trait methods `colour` and `seed_colour`, with `Input::Colour` for N. There is no colour row or picker: Steep, Rails and Etch bring the picker when they're built. The seed and `randomize` are drawn from a studio RNG seeded with the session, so tests replay them.
- Card keys are declarative (`Card::hotkeys` returns what the card takes right now). This keeps `dispatch` pure, and a key the card would pass along is simply not listed. The Keys-sheet test still plays the house deck and holds every key to the sheet, but a `Hotkey` with `sheet: false` is exempt (one Zyme Draw's own sheet leaves out: Gwarp's G, Lift's Esc). Etch's `[ ]` and Enter, and N, join the sheet with the first built card that binds them.
- The camera's default band comes back in `card::reopen` (every commit's flatten, the restart's ground) and at each deal, matching Zyme Draw's re-fit at each change of phase. `Camera::focus` isn't held to the band but keeps the soft clamp.

**Files.** `crates/zyme-canvas/src/camera.rs`, `crates/zyme-canvas/Cargo.toml` (0.53.0); `crates/zyme-deck/src/card.rs`, `src/card/graft.rs`, `src/card/reveal.rs`, `src/registry.rs`, `src/studio.rs`, `src/main.rs`, `src/tests.rs`, `src/tests/registry.rs` (new), `ui/app.slint`, `Cargo.toml` (0.20.0); `apps/deck.md`, `core/canvas.md`, `components.md`, `Cargo.lock`.

## [428] #749 — Deck: placement's layers list, single-click pick, and the brush on the picture under it (28 November 2026)

**What:** Zyme Draw's placement layers list (a row per placed picture, topmost first, thumbnail and file name, dragged to restack), one click picking a placed picture and dragging it in the same press, the mask brush on the topmost picture its circle touches (a stroke begun off them going to the first it reaches), and two pictures landing centred as a pair, 108 master px apart. Deck 0.19.0.

**Where:** `feature/428-deck-placement`, via PR #772.

**Choices:**
- All of it from Deck's side, nothing added to `zyme-canvas`: `Studio::press` / `moved` / `release` pick the picture (`graft::under`, Zyme Draw's `resolveTarget`) before the press reaches the canvas, and the window's move goes through the studio so a deferred mask stroke can attach mid-drag. The double-click handler is gone. [430]'s Esc workaround (the studio puts Move down) stays: the canvas still has no public way to hide Move's handles, and a click off every picture now uses the same route.
- Move's press order: the current picture's handles, then the topmost picture whose bounds hold the press, then the turn just outside a corner, then deselect. Fabric's controls come first, and the turn zone gives way to a picture under it. A turned picture is its turned pixels' bounds, where Fabric uses its own rotated rectangle.
- The JS beats the issue on the thumbnail: in `editor.css`, `.layer-row img` (28 px, `cover`, surface-2) outranks `.layer-thumb` (32 px, checker), so Deck draws 28 px cropped on the well with no checker. The 44 px is only `layerThumbUrl`'s box, and the list sits after the stash's tone, as `DeckPanel.jsx` has it.
- The drag is a `TouchArea` over the rows (the dragged row dimmed, the drop target lit), and the panel's `Flickable` scrolls by the wheel only (`mouse-drag-pan-enabled: false`, as Zyme Draw's `panel-scroll` is CSS overflow), so a vertical drag on the list or a slider never scrolls the panel.
- `--screenshot … --both` places both of the opening's pictures, to see the list. The restack uses `Canvas::arrange`, one undo step per place moved, and the picture being arranged stays current.

**Files:** `crates/zyme-deck/src/{card.rs, card/graft.rs, studio.rs, main.rs, tests.rs}`, `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/docs/deck/index.md`, `crates/zyme-deck/Cargo.toml`, `Cargo.lock`, `apps/deck.md`, `components.md`

## [435] #756 — Deck: the guide inside a session, opening itself the first time (28 November 2026)

**What:** The header's `guide` now opens a new Docs page, `deck/session`, which carries Zyme Draw's session guide in Deck's name. A first session opens it by itself and so does a first visit to the deck editor (`deck/editor`), once per machine. "Seen" is kept in `deck.json`'s `guide_seen` (0.18.0).

**Where:** `burn/2026-11-28-deck-mirror` via PR #772, branch `fix/435-deck-session-guide`.

**Choices:**
- The behaviour follows `GuideSheet.jsx`:
  - The opening page never opens its page by itself.
  - A page counts as seen once Docs is started on it, whether by itself or from its link.
  - The keys are Zyme Draw's page ids (`session`, `deckEditor`).
  - With no settings file, or one that can't be read, every page counts as seen, as Zyme Draw errs quiet without storage. A file not yet written has seen nothing.
- How the pages split:
  - `deck/session` holds `uiText.json`'s six session sections, with what Deck has built folded in: the opening grid, the stash's page, the export and the Plinth under the arc, plus a "Cards that work the piece" section Zyme Draw's sheet doesn't have. Splatt, the Transfers and unbuilt cards are left out.
  - `deck/index` shrinks to the way in to the three pages and `--deal`, so nothing is said twice.
- Docs is started through one seam, `start_docs` in `main.rs`. The tests swap it under `cfg(test)` for a recorder, so no test ever starts a program, the existing guide links included. `--screenshot` sets `Studio::greet` off: it opens nothing by itself and writes no seen flags.
- G-48 needed no change to the words. Zyme Draw's subtitle "Choose your folders" is uppercased by its `.setup .muted` CSS, so Deck's "CHOOSE YOUR FOLDERS" already matches. "How Deck works: the guide" is Zyme Draw's "How Zyme works: the guide" with the app's own name. `ui/app.slint` is untouched.
- The editor's greeting also fires when Begin turns a deck back to the editor, because Zyme Draw's `DeckEditor` mounts the same way. If Docs can't be started, the room says so where it says what went wrong: the editor's error line, or the notice.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `src/guide.rs` (new, with its test), `src/{lib,studio,main,tests}.rs`, `docs/deck/{session (new),index,opening,editor}.md`), `Cargo.lock` (the one version line), `apps/deck.md`, `components.md`

## [429] #750 — Deck: the deck overlay and card zoom (28 November 2026)

**What:** Zyme Draw's deck overlay (`HistoryOverlay`: spent in sequence with the card in hand dimmed, what remains in no order with ×count chips and no Codas, its three end states), opened by the header's `deck` and the nothing-in-hand panel's View the deck, and its card zoom (`CardZoom`) from the six places Zyme Draw allows, with the text face for a card with no art (0.17.0, over [430]'s 0.16.0 and [426]'s 0.14.0, merged in).

**Where:** `burn/2026-11-28-deck-mirror` via PR #772, branch `feature/429-deck-overlay-zoom`.

**Choices:**
- The zoom's face is decoded on demand at the face's own 745 px and the one open image kept while it's up (3.1 MB), not kept beside the 300 px faces (46 MB for all fifteen). The overlay is a solid `Theme.ground` sheet on `Theme.scrim`, Desktop language v0 chrome around Zyme Draw's tiles, words and sizes.
- The JS wins over the issue in three places: the overlay's tiles and the pool's faces wear each design's first face and open at it (Zyme Draw passes no variant there); Skim's turned card and Delay's token don't open larger; the pool's faces go to Zyme Draw's 38 px icon (G-52), from 48 × 67.
- The overlay and a zoom are modal as the Keys sheet is: the dispatcher swallows every key behind them, Shift+R included (Zyme Draw's capture-phase listeners stop it reaching the keymap), and Esc closes the topmost only (zoom, then overlay or sheet). The stash's notice keeps [426]'s page and its one card in the panel, which opens larger.
- What a faceless card is (and its tint) comes from its id everywhere (`faces::text_face`); Zyme Draw passes it per call, so its overlay calls a remaining Stash Return "modification". The pool's 38 px icons keep the name and tint and drop the kind line. "Only the Coda remains." is read off `codas_shuffled` (once in, a Coda always stays in the deck), so `deck` gains no accessor.
- No `zoom-in` cursor in Slint: a face that opens shows the pointer hand, lights its edge and is named "View larger" on hover in [430]'s form (over the face's top; above the pool's small icons). `--screenshot` gains `--open deck|zoom|deck-zoom`.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `ui/app.slint`, `src/{studio,main,faces,tests}.rs` with `the_deck_overlay_lists_what_is_spent_and_what_remains`, `a_face_opens_larger_from_each_place_and_closes`, `a_card_with_no_face_says_what_it_is`, `docs/deck/{index,editor}.md`), `Cargo.lock` (the one version line), `apps/deck.md`, `components.md`

## [430] #751 — Deck: the missing keys, hover names, and the Keys sheet (28 November 2026)

**What.** Deck takes Zyme Draw's missing keys (Shift+R restarts with the same deck from anywhere in a session, X swaps Erase and Restore, Esc deselects), opens the Keys sheet from the header's `keys`, held against the dispatcher by a test, and names its controls on hover with their keys, so the standing "— Enter" line under the deck is gone.

**Where.** `feature/430-deck-keys-sheet`, via PR #772.

**Choices.**
- Shift+R during an export or a cutout restarts at once, as Zyme Draw's `handleRestart` does, and cuts nothing short: the worker runs on and the export is written whole, while its answer, asked under the old ticket, is dropped. Zyme Draw's late export answer lands in its new session; Deck's doesn't.
- Esc's "deselect" puts Move down (Move's handles away, no press taken) through the studio, as nothing in hand does, because `zyme-canvas` has no public way to hide the handles and this issue doesn't touch it. A double-click picks a picture again, and so do the card's next key or mode (the canvas's own [129] rule for taking Move up).
- `ZKeysSheet` is one list that doesn't scroll, so each of `uiText.json`'s section titles is a row of its own, with its keys column empty. To fit the window at its minimum size (761 × 523), Always's keys come first under KEYS with no title of their own, and W, E and R share one row. The words are Zyme Draw's, trimmed clause by clause to what Deck binds (S, a copy in hand's Esc, Etch's keys and N are out; Arranging comes with [431]). "Cmd/Ctrl" is written `zyme_canvas::keys::MOD` (Ctrl here, Cmd on a Mac). The issue says "five sections", but Deck binds no arranging key yet, so the sheet shows four.
- Hover names reuse the mode row's label ([432]), now a `HoverName` component in Deck's `app.slint`. Nothing is added to `zyme-app`. A slider's tip comes from `Control::tip` (Size and Softness, keyed on the brush block's keys), so the `Control` enum is unchanged for the parallel [426]. The deck's tip shows even while the deck can't be drawn, so its touch area stays enabled and a press does nothing then. Searcher's "Take it" is drawn over the face's top, so the first row's tip isn't clipped by the page's scroll.
- The dispatcher now passes a card only the letters Zyme Draw's brush grammar binds (W, E, R, X, H), so every key it takes can be checked against the sheet.

**Files.** `crates/zyme-deck/src/main.rs`, `src/studio.rs`, `src/card.rs`, `src/card/graft.rs`, `src/card/reveal.rs`, `src/tests.rs`, `ui/app.slint`, `docs/deck/index.md`, `Cargo.toml` (0.16.0), `Cargo.lock`, `apps/deck.md`, `components.md`.

## [426] #747 — Deck: the stash's return, its preview page and tone sliders (28 November 2026)

**What:** Drawing the Stash Return now covers the canvas with Zyme Draw's `StashReturnPreview`. The page shows the stashed picture whole, with "Bring it in" on the page and click-only, and the panel lays the card face up with no dock. The stash's placement gains Zyme Draw's Hue (−180…180°) and Saturation (0…200%) as the picture's CSS filter, kept at the commit (Deck 0.14.0).

**Where:** `feature/426-deck-stash-return` via PR #768.

**Choices:**
- The studio builds the page for `Phase::StashReturnNotice` itself (`stash_page`, `card::Body::Picture`) instead of giving the notice a hand. This matches Zyme Draw, where the preview is a phase view and not a card's overlay. The stash is read on the worker as its card is drawn, so the page can show it, and Bring it in begins the placement with the picture already read.
- Click-only, as the JS says ("Enter has no binding in this phase"). Enter and Esc do nothing on the page. The panel loses its "Bring it in" row: the page owns the action and the panel only reports. Where the issue and the JS differ, I followed the JS.
- The picture is contained in the page and never shown larger than itself, with a 2 px edge, following `.stash-preview`'s `object-fit: contain` and max sizes.
- The tone is `Filter { hue_rotate, saturate }` through `Piece::filter_layer`, which is `Editor.jsx`'s `hue-rotate() saturate()`. I used it instead of the issue's `Adjust`, so Saturation is `saturate()`'s own percent and needs no mapping. It sits under the brush, as `stash-tone` does, and resets to 0° / 100% at each return.
- A release is one undo step, the same as Ghost's sliders.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `ui/app.slint`, `src/{card,studio,main,tests}.rs`, `src/card/graft.rs`, `docs/deck/index.md`), `Cargo.lock` (the one version line), `apps/deck.md`, `components.md`

## [436] #757 — Deck: small parity (square grid tiles, three-row grids, the input caret, the export's name) (28 November 2026)

**What:** Deck's grids are Zyme Draw's `.grid-thumbs` (square tiles 8 px apart, cropped to fill, the grid centred) with `gridShape`'s three rows from 9 pictures. The opening page puts the caret in the input folder whenever it shows. The Coda writes `composition_YYYYMMDD_HHMMSS.png` in local time (0.13.0).

**Where:** `burn/2026-11-28-deck-mirror` via PR #768, branch `fix/436-deck-small-parity`.

**Choices:**
- Local time comes from `chrono::Local`. `chrono` is already a workspace dependency (with `clock`) and is already in Deck's tree through Slint, and Settings, Files and the shell read local time the same way. So the only change to `Cargo.lock` is one dependency line on `zyme-deck`, and no crate is added.
- Deck writes the export itself (`studio::Export`) instead of using `zyme_canvas::export::Job`, whose `<name>-<stamp>.png` can't produce Zyme Draw's underscore. It reuses that module's `encode`, plus `zyme_io::unclaimed` and `write_whole`. `zyme-io` and `zyme-canvas` are unchanged.
- This is the one place where the JS isn't followed. A name already taken in the same second becomes `…-2.png`, where Zyme Draw's `fs.writeFile` would overwrite a finished piece.
- The caret goes at the end of the path with nothing selected, as Chromium leaves a React-filled input on `autoFocus`. It is put there by the page's `init`, so it lands both at launch and on "← setup".
- The tile's picture fills to just inside its border (Zyme Draw's `overflow: hidden`), with the place/stash border colours unchanged. The opening keeps its fixed 6 × 4. Only card grids take `gridShape`, as the JS does.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `src/studio.rs`, `ui/app.slint`, `src/tests.rs`: `a_grid_of_twelve_lays_out_in_three_rows`, `the_input_folder_has_the_caret_when_the_page_shows`, `a_finished_piece_is_written_under_zyme_draws_name`, `docs/deck/{index,opening}.md`), `Cargo.lock`, `apps/deck.md`, `components.md`

## [433] #754 — Deck: colour controls as Zyme Draw's (28 November 2026)

**What:** Ghost and Stain's Brightness and Contrast (25…200%, from 100) and Hue's Hue, Saturation (0…200%), Brightness (25…200%) and Influence are Zyme Draw's, multiplying as CSS's `brightness()`, `contrast()`, `saturate()` and `hue-rotate()` do. `zyme-format` carries them as a new optional per-layer `filter`, so the `.zyme` version stays 1 and existing files mean what they meant.

**Where:** `feature/433-deck-colour-controls`, via PR #768.

**Choices:**
- The multiplying forms are a new optional `filter` entry on a layer of pixels (`LayerProps::filter`: `hue_rotate`, `saturate`, `brightness`, `contrast`, each left out at "no change"), applied after the layer's Adjust, not new fields in `Adjust` or `Effect::Hsv`: both are built field by field in Z, Promise, Impress and the existing tests, so adding a field there would change them. No format-version change: an old reader skips the entry and shows the layer unfiltered.
- Hue is no longer an HSV adjustment layer. As Zyme Draw's `hue.jsx`, the piece is flattened into a layer over itself carrying the filter, its opacity the influence; that also means no new `Effect` type, which Z's, Promise's and Impress's effect panels would have had to learn. Where this and the issue disagree, the JS wins: the issue's "Saturation 0…200%" is CSS's `saturate()` matrix, not HSL saturation, and Hue's hue is CSS's `hue-rotate()` matrix too, so both changed maths, not just range.
- The order is Zyme Draw's: `hue-rotate`, `saturate`, `brightness`, `contrast` (`hsvFilterString`, `drawFiltered`), each function held to 0…1 before the next, in sRGB values on the colour without its alpha, rounded once at the end, as the W3C spec and a canvas `filter` give.
- Percentages are held to 0…1000 in the format (CSS sets no top; the sliders stop at 200); a value that isn't a number reads as "no change".
- `zyme-format` 0.13.0 and `zyme-canvas` 0.52.0 (`Filter`, `LayerProps::{is_plain, looks, adjust_pixel}`, `Piece::filter_layer`; the canvas's kept and Move-preview pixels go through the filter too); Deck 0.12.0.

**Files:** `crates/zyme-format/src/{filter.rs,lib.rs,composite.rs}`, `crates/zyme-canvas/src/{piece.rs,canvas.rs,overlay.rs}`, `crates/zyme-deck/src/card/{graft.rs,hue.rs}`, `crates/zyme-deck/docs/deck/index.md`, `apps/deck.md`, `core/file-format.md`, `core/canvas.md`, `components.md`, the three `Cargo.toml`s, `Cargo.lock`.

## [427] #748 — Deck: Searcher's page over the canvas (28 November 2026)

**What:** Searcher now lays Zyme Draw's `SearcherOverlay` over the canvas. Its words are Zyme Draw's, the piece as it stands ("Image Status") sits beside the cards left, and each tile carries a ×count chip and its name. A click chooses a card, a second click puts it back, Esc puts it back too, and the card is taken only on "Continue with chosen card" or Enter. An empty deck says "The deck is empty." This takes Deck to 0.11.0, over [432]'s 0.10.0.

**Where:** `burn/2026-11-28-deck-mirror` via PR #763, branch `feature/427-deck-searcher-page`.

**Choices:**
- **How a card declares a page:** `Card::page(&Session) -> Option<card::Page>`. A page has a title, a hint, a `Body` (`Empty` or `Cards`), two foot lines (nothing chosen, a tile chosen) and a confirm. The studio keeps which tile is chosen, as it keeps a grid's takes, and hands the card the take as `Input::Choose { key: card::PAGE, .. }`. The stash's return ([426]) can add its own body variant to the same page. The choice is stamped with the deal it was made in, so no reset is needed in `take_up` or `deal` (the brush block's ground), and `registry.rs` is untouched.
- **The picture of the piece:** Zyme Draw's `workUrl`, the last state kept, which is `State`'s 960 px plate.
- **Where the JS wins over the issue:**
  - Zyme Draw shows a ×count chip on every tile, ×1 included.
  - With nothing chosen, Enter is the deck's key. It only draws when there is nothing to take, which is Zyme Draw's empty round.
- **Deck's own colour:** the chosen tile uses Deck's existing place green (`#5fb56d`, the grid's), not Zyme Draw's `#7da869`.
- **The old panel picker is gone:** `Control::Cards` and its three-across faces in the panel are removed, and nothing else used them. The panel says only `SearcherTools`' line. The tile's hover name ("Take it") isn't ported, since Deck has no hover names yet.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `src/{card,studio,main,tests}.rs`, `src/card/deckwise.rs`, `ui/app.slint`, `docs/deck/index.md`), `Cargo.lock` (the one version line), `apps/deck.md`, `components.md`

## [432] #753 — Deck: the brush block as Zyme Draw's (28 November 2026)

**What:** Deck's brush block is now Zyme Draw's, one shared block (`reveal::Brush`) for the mask brush and for Blur and Dust. The mode row is `zyme-app` icons named on hover. Blur's Radius comes first, in working pixels. Strength is called Influence on the effects. There is a Soft / Hard switch that H swaps, and every deal or placement opens the brush at Zyme Draw's defaults.

**Where:** `burn/2026-11-28-deck-mirror` via PR #764, branch `feature/432-deck-brush-block`.

**Choices:**
- **Scale rule:** brush Size is screen pixels in both apps, since `brushCore.js` divides the zoom out at the stroke as the canvas does, so Size passes through unscaled. Only Blur's Radius is scaled. The slider shows Zyme Draw's 2–40 (opening at 10), and the canvas gets ×3 (`MASTER_SCALE`), the sigma in master pixels that `blur.jsx`'s `blur(radius × 3)` draws. `GRAIN` is now `MASTER_SCALE`.
- **Opening values:** Deck sets them from its own side. `Brush::open` writes Zyme Draw's defaults into the canvas's settings in each card's `begin`, so placements, Ghost/Stain/Stamp, Blur and Dust all reset on every deal. The values are 40 px Soft 50% at 100% for the mask, 180 px at 70% with radius 10 for Blur, and 180 px at 15% for Dust. `zyme-canvas`'s defaults for Z and Promise are untouched.
- **Soft and Hard:** Hard is the canvas's softness 0. Soft at 0% goes to the canvas as 0.001. In Zyme Draw that setting is still its plain soft dab, but the canvas would read 0 as hard. Softness keeps its value while Hard. H works in any mode, Arrange included, as Zyme Draw's `hasHardness` does on a placement.
- **Where the JS wins over the issue:** the mask brush keeps the name **Strength** with a range of 5–100%, as in `maskControls.jsx`; only the effects say Influence (0–100%). The standing line of keys under the modes is gone, and "Double-click a picture to arrange it" now lives in the docs only, since Zyme Draw has no such line. The icons are Move, Erase and Brush. Soften stays out and goes fourth once the canvas can feather a mask. The hover names are Zyme Draw's ("Arrange — W", "H toggles soft / hard"), drawn just above the button.
- **Not ported:** X (Erase ↔ Restore), which is listed under "Not yet" in `apps/deck.md`. The panel's own Undo/Redo row stays where it is, pinned under the tools.

**Files:** `crates/zyme-deck/src/card/reveal.rs`, `src/card/graft.rs`, `src/card.rs` (`Choice`), `src/main.rs` (`control_row`), `ui/app.slint` (the modes row), `src/tests.rs`, `docs/deck/index.md`, `Cargo.toml` (0.10.0), `apps/deck.md`, `components.md`, `Cargo.lock`.

## [425] #746 — Deck: the panel and the dock read as Zyme Draw's (28 November 2026)

**What:** Deck's header, panel and dock now follow Zyme Draw's `Editor.jsx`, `DeckPanel.jsx` and `DeckDock.jsx`. That covers the header ("← setup", the ZYME mark, `guide`), THIS ROUND with the card's name, no arc meter, one-shot dock lines (Act II, the Coda, Delay spent) and Delay's token drawn as a card. It also covers Skim turning its card in place, the Coda shown in the panel with no dock, the opening's error states, and Zyme Draw's words throughout (0.8.0, over [434]'s 0.7.0).

**Where:** `burn/2026-11-28-deck-mirror` via PR #761, branch `feature/425-deck-panel-dock`.

**Choices:**
- The header runs across the window, as Zyme Draw's does. The ZYME mark is the cards' back mark at 22 px and sits beside "← setup", which is where Zyme Draw's CSS puts it. The JS wins over the issue's "centre". `guide` opens Docs' `deck/index`. `deck` and `keys` slot in before it with [429] and [430].
- The JS wins over the issue in three more places:
  - **Dock:** it is drawn only where Zyme Draw's panel has one: a placement and a round. It is not drawn at the opening, the stash's notice, the Coda's choice or the finished piece.
  - **Skim:** its turned card goes face down again on Keep, as `skimDockCard` does.
  - **Wording:** "Input folder is not configured." and "Cannot read input folder: …" are the server's words.
- The panel is 340 px with 24 px padding, and it fits at the minimum size. Its title, card, name, lines and tools scroll above the pinned dock. The two dock columns are 140 px each. Accepting the Coda and Start a new composition move to one primary button at the panel's foot (`Studio::primary`, the `primary-pressed` callback).
- The animations are parity-counter turns in the plane, like the existing deal flip:
  - the Coda flips into the panel (480 ms, Zyme Draw's curve);
  - the one-shot line slides in (320 ms);
  - Skim's card turns in place (560 ms, no travel).
  
  The one-shot lines are read off what each draw changed (`Studio::arc`) and cleared by the next draw.
- Two of Zyme Draw's lines have no moment in Deck. "Committing…" never shows because a commit runs at once on the press. "Loading input folder…" never shows because the folder is listed at once. An opening with no pictures opens no grid.

**Files:** `crates/zyme-deck/` (`Cargo.toml`, `ui/app.slint`, `src/{studio,main,registry,tests}.rs`, `src/card/{deckwise,graft}.rs`, `docs/deck/{index,opening}.md`), `Cargo.lock` (the one version line), `apps/deck.md`, `components.md`

## [434] #755 — Deck: Blur and Dust work from the piece as dealt, and Dust's grain at working scale (28 November 2026)

**What:** Both gaps were real (a second Blur blurred the first's blur, up to 30 levels a channel off; a second Dust laid fresh grain over the first's; the grain was one master pixel). `zyme-canvas` 0.51.0 gains an opt-in kept source for Blur and Noise and a grain size; Deck 0.7.0 keeps the piece as dealt at each Blur and Dust card, with Dust's grain a 3 × 3 block of the master, as `brushCore.js` and `dust.jsx`.

**Where:** `burn/2026-11-28-deck-mirror` via PR #760, branch `feature/434-deck-reveal-from-dealt`.

**Choices:**
- The JS wins over the issue's done-when on partial strength: Zyme Draw's strokes go source-over into one accumulation layer, so two strokes at 70% are one at 91%, not one at 70%. Deck does the same (each stroke mixes the piece as it stands towards the blur or grain of the piece as dealt); at full strength a second stroke changes nothing, which is the issue's test.
- The route is `Canvas::keep_source` / `drop_source` (an `Arc` copy of the current layer, 28.8 MB at 2400 × 3000, let go by `clear` and `open` too) and `Canvas::grain` (1 by default). A stroke uses the copy only on the layer it was kept from, at the same place and size and off its mask; everywhere else, and in Z and Promise, the press's pixels as before.
- Dust draws one seed at the keep, so the round has one grain, as Zyme Draw's effect cache does (its Dust params never change); the seed for a stroke without a kept source is drawn only for Noise, so the random draws are as they were.
- Deck's card keeps the copy in `begin` (called after the commit's reopen) and lets it go, with the grain back to 1, in `commit` and `cleanup`; `studio.rs` is untouched.
- Bruise ([328]) should use the same route; noted in `core/canvas.md`. The Blur radius's scale against Zyme Draw's (its 10 display px is 30 master px; Deck opens at 20) is left to [432].

**Files:** `crates/zyme-canvas/` (`Cargo.toml`, `src/reveal.rs`, `src/canvas.rs`, `src/canvas/tests.rs`: `a_kept_source_covers_and_doesnt_compound`, `a_kept_source_goes_with_its_piece`, `grain_is_as_many_pixels_across_as_the_app_asks`), `crates/zyme-deck/` (`Cargo.toml`, `src/card/reveal.rs` with `blur_and_dust_work_from_the_piece_as_dealt`, `dust_s_grain_is_three_master_pixels_across`, `docs/deck/index.md`), `Cargo.lock` (two version lines), `apps/deck.md`, `core/canvas.md`, `components.md`

## [417] #734 — Files: the grid's SIZE slider in the pickers (28 November 2026)

**What:** The open, folder and save dialogs (`zyme-files --pick`, `--pick --folder`, `--save`) show the SIZE slider in their bottom bar in the grid view, same range as browsing (0.37.0). A picker opens at the size browsing left in `files.json` and writes nothing, so a size set in one lasts for that picker only.

**Where:** `burn/zyme-lite` via PR #738, branch `fix/417-picker-size-slider`.

**Choices:**
- The slider sits where it does while browsing, last in the bar after the pickers' buttons; only the `!root.picking` guard came off.
- Run's settings choice moved into `Panes::settle(path, choosing)`: browsing keeps the path and recalls everything; a picker gets no path (so `remember` stays a no-op) and `Panes::glance` reads just the places and the size. The path is passed in, so the test uses its own scratch `files.json` under `scratch_config()` and doesn't race the split test.
- The views, folds and split stay browsing's; only the size is borrowed, as the spec asks.
- No new minimum figure: every picker in the grid view, the save dialog's "Replace it?" too, still stops at 627 × 252 (the toolbar is wider than the bar); the shapes are now in `nothing_is_cut_off_at_the_minimum_size`.
- Version 0.37.0: a visible control added to every app's dialogs. `Cargo.lock`'s zyme-files line follows, so `--locked` passes.

**Files:** `crates/zyme-files/` (`Cargo.toml`, `ui/app.slint`, `src/{panes,run}.rs`, `src/tests.rs` (`a_picker_scales_its_grid_from_files_size_and_writes_nothing`), `docs/files/{index,file-manager}.md`), `Cargo.lock` (the one version line), `apps/files.md`, `components.md`

## [418] #735 — Upscaler: Show in output folder on a finished picture (28 November 2026)

**What:** A finished tile in the Upscaler's window has a right-click menu with **Show in output folder**, which starts Files on the result (`zyme-files <result>`), opening its folder with it selected; the status line says so when Files can't be started (0.4.0). The Docs page says it, and also says what #733's Open folder… shows.

**Where:** `burn/zyme-lite` via PR #737, branch `fix/418-upscaler-show-in-folder`.

**Choices:**
- The menu is `ZMenu` with Show in output folder, then Show documentation under a line (`ZDocs`, [264]'s rule for every right-click menu). Only a finished tile opens it (`tile.done`; `Queue::result` checks again in Rust). A waiting tile keeps its click to take it out.
- The spawn stays in the Upscaler (`start_files` in `src/window.rs`, as Files starts Orb: the sibling binary, else `PATH`, waited on by a thread). Nothing was added to `zyme-app`, since there is one caller. `Queue::show_in_folder` takes the start as a closure, so the tests never start a program.
- A result moved or deleted since it was written can't be selected, so Files is given its folder instead, and the status line says `<file> isn't in <folder> any more.` A failed start reads `Couldn't start Files to show <file>: <why>`, following Matte's `Couldn't upscale` wording.
- WRITES TO stays shown only, not clickable. The folder is one menu away from any finished tile, and `core/app-feel.md`'s tiers keep out a second visible way in. KEYS gains `right-click  show in folder`.
- Version 0.4.0: a new action worth naming. `Cargo.lock`'s zyme-upscaler line follows.

**Files:** `crates/zyme-upscaler/` (`Cargo.toml`, `ui/app.slint`, `src/{queue,window}.rs`, `src/queue/tests.rs`, `docs/upscaler/index.md`), `Cargo.lock` (the one version line), `apps/upscaler.md`, `components.md`

## [416] #733 — Files: the folder picker shows the files in a folder too (28 November 2026)

**What:** `zyme-files --pick --folder` (behind `zyme_app::pick_folder`) now lists a folder's files as well as its folders, thumbnails in the grid as elsewhere, so a folder of pictures no longer looks empty. Only a folder is chosen: a file activated does nothing, and **choose** with a file selected answers with the open folder (0.36.1).

**Where:** `burn/zyme-lite` via PR #736, branch `fix/416-folder-picker-shows-files`.

**Choices:**
- One change in the listing filter, now `Browser::listed`: everything while browsing or in the folder picker, folders and what can be chosen in the file picker and the save dialog. `pickable` stays `entry.dir` for the folder picker, so `activate` and `pick` (already falling back to the open folder for a non-folder selection) needed no change.
- Thumbnails needed nothing: `request_thumbnails` asks for every listed picture in the grid regardless of picking.
- Version 0.36.0 → 0.36.1: a behaviour fix in the pickers, no API change. `Cargo.lock`'s zyme-files line follows, so `--locked` passes.
- The Upscaler's Docs page (`crates/zyme-upscaler/docs/upscaler/index.md`) was left to the agent already editing it, which adds the Open folder sentence.

**Files:** `crates/zyme-files/src/browser.rs`, `crates/zyme-files/src/tests.rs` (`the_folder_picker_shows_files_but_chooses_only_folders`), `crates/zyme-files/docs/files/file-manager.md`, `crates/zyme-files/Cargo.toml`, `crates/zyme-app/src/lib.rs` (doc comment), `Cargo.lock`, `apps/files.md`, `components.md`

## [408] #713 — Upscaler: the window, a batch queue with Scale, Denoise and Tile size (27 November 2026)

**What:** `zyme-upscaler` with no arguments opens a window on Matte's pattern (0.3.0). Pictures are opened, dropped or imported and wait as tiles; a click takes one out. Upscale runs them one by one on a worker and writes each result into `~/Upscaler` with lineage. The controls are Scale, Denoise and Tile size, a result over 8192 px gets a warning first, and the status line names the engine. In `zyme-desktop`, with Super+U and a Docs page. Not yet seen in a booted session.

**Where:** `burn/zyme-lite` via PR #732.

**Choices:**
- Matte's layout with fewer parts: Import, Open image…, Open folder…, Upscale, Clear and the status line on top, Matte's grid, and a right column with UPSCALE, ENGINE, WRITES TO (the folder shown only, as Zyme Lite's) and KEYS. No Settings panel. Clear works only when no run is going, so it never stops a run half-way.
- The tile's before/after: a finished tile shows up to 240 px square from the middle of the result at 1:1. The left half is the source's own pixels enlarged without smoothing, the right half the upscale, split by a line, with `640 × 480 → 1280 × 960`. Shrunk to a tile, a whole picture and its upscale look the same. A waiting tile shows the size it will become; the one in hand is outlined and says `UPSCALING…`.
- Status wording is Matte's (`Upscaling 3 of 10…`, `9 upscaled, 1 couldn't be.`) followed by the engine: `on ONNX Runtime`, `on tract (slower)`, `loading the model…`. The fallback's reason goes in full under ENGINE. The worker loads the model when the window opens, so the engine is named before any run, and loads it again only when the denoise changes.
- The rough time is input megapixels × 20 s on ONNX Runtime or × 40 s on tract, rounded up from §6's measurement. It is the same at 2× and 4×. Up to three large pictures are named in a panel with Upscale anyway and Not now (Esc).
- Launch key Super+U, glyph `Up`, no drawn icon (as Zyme Lite's). `X-Zyme-Wants-RAM=4`, `X-Zyme-Needs-RAM=2` as Matte's, from the 0.3–0.6 GB peaks. `run::made` is split out of `run::one` so the window writes exactly as `--run` does. Versions: zyme-upscaler 0.3.0, zyme-settings 0.39.0, zyme-session 0.24.0, zyme-desktop 0.19.0.

**Files:** `crates/zyme-upscaler/` (`Cargo.toml`, `build.rs`, `ui/app.slint`, `src/{queue,window}.rs`, `src/queue/tests.rs`, `src/{main,run,tile}.rs`, `zyme-upscaler.desktop`, `docs/upscaler/index.md`), `crates/zyme-settings/{Cargo.toml,src/keys.rs,src/tests.rs}`, `crates/zyme-session/{Cargo.toml,wayfire.ini}`, `build/meta/zyme-desktop/DEBIAN/control`, `Cargo.lock`, `apps/upscaler.md`, `components.md`, `core/distro.md`

**Owed:** the window has not been seen in a booted session (nothing opened, no VM run). No `zbuild` package or ISO was built.

## [415] #730 — Upscaler: ONNX Runtime as the default engine, tract as the fallback (27 November 2026)

**What:** `zyme-upscaler` runs on ONNX Runtime by default, in the library (`Upscaler::open`) and in `--run`, and falls back to `tract` when the runtime library can't be loaded. It says so once on stderr, and `Upscaler::engine()` and `fell_back()` report it for [408]'s window. `--engine ort|tract` chooses outright, so a missing library with `--engine ort` is an error. Packaged with the `ort` feature on `zyme-onnxruntime`. Records the author's ruling of 27 November.

**Where:** `burn/zyme-lite` via PR #731.

**Choices:**
- The engine stays an enum (`Engine::Ort` the default, `Engine::Tract`), and `Options::engine` is an `Option<Engine>`: `None` is ONNX Runtime with the fallback, `Some` is outright. The choice is one function, `choose`, given the two builders, so the fallback and the refusal are tested without the runtime library. Only `Error::Engine` (library missing, too old, or a build without the feature) falls back; a model ONNX Runtime refuses is reported as it is.
- The thread rule is copied from Zyme Lite into `src/threads.rs` (half the physical cores, 1 to 8, `RAYON_NUM_THREADS` overriding), not imported. `zyme-lite` would bring candle, Slint and a downloader. `num_cpus` was already in the tree. The rule applies to both engines, and intra-op spinning is off, as in Zyme Lite.
- Measured, ONNX Runtime has no square power-of-two trap, so the halving in `tile::upscale` stays tract's only (`Network::avoids_square_powers`, unchanged).
- The library is looked for as Zyme Lite looks for it: soname `libonnxruntime.so.1` first, then `libonnxruntime.so`, and the error names `zyme-onnxruntime`. A build without the feature falls back too, with that reason.
- No edit in `build/`: cargo-deb reads `features = ["ort"]` from `[package.metadata.deb]`, as for `zyme-lite`.

**Files:** `crates/zyme-upscaler/` (`Cargo.toml` 0.2.0, `src/lib.rs`, `src/ort.rs`, `src/threads.rs`, `src/main.rs`, `src/run.rs`, `src/tests.rs`, `examples/bench.rs`), `Cargo.lock`, `apps/upscaler.md`, `components.md`, `decisions-log.md`

## [404] #699 — Zyme Lite: the app (download prompt at first open, Start and Stop, two random pictures blended into ~/Lite) (26 November 2026)

**What:** `zyme-lite` with no arguments opens a window (0.5.0): the engine's files are checked at open, asked for and downloaded (stoppable, resumed) if missing, a GitHub refusal offers candle in words; Start blends two pictures from `~/Zyme` into `~/Lite` until Stop, with one control, Threads. The headless commands are unchanged. Not yet seen in a booted session.

**Where:** `burn/zyme-lite` via PR #728.

**Choices:**
- Launch key Super+Shift+L (Look holds Super+L, and I, T and E are taken), glyph `Li`, no drawn icon; `X-Zyme-Wants-RAM=8`, `X-Zyme-Needs-RAM=6` from the ONNX peak (5.0–5.2 GB) with the desktop beside it.
- Matte's layout in fewer parts: Start/Stop and the status line on top, the last picture on the pasteboard (the prompt and the download there until the files are in), a right column with the count, Threads, engine, folders (shown only, set in Nodes or Files), memory and Remove. Progress within a picture is status words, as `blend` has no stage callback; the download shows the file, its MB and a bar.
- The library tells failures apart (`Error::Refused`, `Unreachable`, `Stopped`), so the window says "no network" or offers the fallback; a fetch cut off mid-file now counts as unreachable. The fallback taken, and Threads, are kept in `settings.json`'s new `lite` area (`zyme_settings::lite`).
- `threads::hold_candle_to` is public and writes at most once a process: the window calls it first thing on its main thread, before Qt, the worker or an engine, so the environment is never written while other threads may read it; on candle a changed Threads takes effect at the next open (said under the slider), on ONNX Runtime at the next Start.
- The three licences are compiled in from `blendbench/tools/onnx_release/` and readable before downloading. Pictures are read by content (`ImageReader::with_guessed_format`); `Picker` passes over a file that is no picture. Lineage stays `--run`'s (from the first, the second named in `how`): `zyme_io::Derived` holds one source.

**Files:** `crates/zyme-lite/src/{app,window}.rs` (new), `crates/zyme-lite/ui/app.slint`, `build.rs`, `zyme-lite.desktop`, `docs/lite/index.md` (new), `crates/zyme-lite/src/{models,release,picture,threads,lib,main}.rs`, `crates/zyme-lite/Cargo.toml`, `crates/zyme-settings/src/{lite,lib,keys,tests}.rs`, `crates/zyme-settings/Cargo.toml`, `crates/zyme-session/{wayfire.ini,Cargo.toml}`, `build/meta/zyme-desktop/DEBIAN/control` (description only, no bump), `Cargo.lock`, `apps/lite.md`, `CONTEXT.md`, `components.md`

**Owed:** the window unseen in a booted session; the download not run against the real release (unpublished).

## [414] #726 — Zyme Lite: a thread count you can choose, with a default from the machine's cores (26 November 2026)

**What:** `zyme-lite --threads <n>` on `--run`, `--fetch` and `--bench`, for both engines, before `RAYON_NUM_THREADS`; with neither, half the physical cores, 1 to 8. The count is `Engine::load_with`'s last argument, so the app can offer it as a setting. ONNX Runtime's intra-op threads no longer spin.

**Where:** `burn/zyme-lite` via PR #727.

**Choices:**
- The rule lives in a new `zyme_lite::threads` module (`resolve`, `default_for`, `physical_cores`, `MOST_BY_DEFAULT`), one function with its tests, so a bench figure moves it in one place.
- Physical cores counted by `num_cpus::get_physical`, the crate candle counts them with, now a direct dependency (already in the tree under candle-core, so no new crate in `Cargo.lock`): candle's own `get_num_threads` reads `RAYON_NUM_THREADS` first and can't be asked for the cores alone.
- candle is held to the count by setting `RAYON_NUM_THREADS` at load when it differs (candle has no other knob; it reads it per matrix product and once per pool): one `unsafe { set_var }`, with its safety note. In one process candle keeps its first load's count; ONNX Runtime takes every load's.
- `--threads 0` is refused ("--threads takes 1 or more"); `--bench`'s timings and the `--run` line now name the thread count. Version 0.3.0 to 0.4.0 (a new flag and a new default).
- Spinning off: on the desktop it costs 2–3% a picture (inside the 3% allowed) and saves 5–11% of the CPU; measured with other sessions running (load 3–4.7), figures in `apps/lite.md` §6.

**Files:** `crates/zyme-lite/src/threads.rs` (new), `crates/zyme-lite/src/{engine.rs,onnx.rs,main.rs,lib.rs}`, `crates/zyme-lite/Cargo.toml`, `Cargo.lock`, `apps/lite.md`, `components.md`.

## [411] #719 — Zyme Lite: --fetch brings the ONNX engine's files from the GitHub release at pinned hashes (25 November 2026)
What: `zyme-lite` 0.3.0 fetches the `ort` engine's seven files from one pinned release tag at pinned sizes and SHA-256s, `unet.onnx.data`'s two parts joined into one file as they arrive, resumable across them. `ONNX_FILES` is pinned, so "used as found" is gone and `--onnx` folders are held to the same pins; a token in `ZYME_LITE_GITHUB_TOKEN` reads the release while the repo is private.
Where: burn/zyme-lite via PR #723
Choices:
- The token's own variable, `ZYME_LITE_GITHUB_TOKEN`, not `GH_TOKEN`/`GITHUB_TOKEN`, so a token set for something else is never sent unasked. With it: the release by tag through the REST API, the asset by id with `Accept: application/octet-stream`. Without it: the public `releases/download` address, and a 404 is refused plainly, naming the variable.
- The token's request follows no redirect (`max_redirects(0)`). Its redirect is followed by a fresh request without the token, so the storage host never sees it, whatever ureq's own rules are. Tested with two servers on 127.0.0.1.
- One download core for both engines: pieces in order into one `.part` file. Each part is checked against its own pin as it ends; a bad part is cut off and the parts before it kept. The whole file is checked against the export's pin before it is renamed in. Candle's Hugging Face fetch now goes through the same core.
- `ReleaseFile`/`Part` beside `ModelFile`, which is untouched so `bundle_onnx.py`'s reader still parses `FILES`. `ORT_MODELS` takes `FILES`' own pins. `release::Source` is the seam for a mirror (a second variant, tried in order); none is added. `Progress` now carries `name` and `bytes` instead of `file`.
- `--onnx` with `--fetch`/`--run` fetches into that folder, or only checks it there. The size line counts what is still missing. The tag is one constant (`zyme-os-20261125-zyme-lite-fetch`). The version is bumped to 0.3.0.
Files: crates/zyme-lite/src/{models,release,test_server,main,onnx,lib}.rs, crates/zyme-lite/Cargo.toml, Cargo.lock, apps/lite.md, components.md

## [410] #718 — Zyme Lite: the ONNX engine's files bundled for a GitHub release, the UNet split in two, with notes and licences (25 November 2026)
What: `blendbench/tools/bundle_onnx.py` checks every file against its pin and lays out the `ort` engine's release assets, with `unet.onnx.data` cut into two parts under 2 GiB, a manifest, `NOTES.md` and the three licence texts. Run on the real export: 13 assets, 4.07 GB, the parts join back to the measured hash. Nothing uploaded.
Where: burn/zyme-lite via PR #720
Choices:
- Parts named `unet.onnx.data.001`/`.002` (as `split -d` names them, so `cat unet.onnx.data.0*` joins them), cut at as few parts as fit, all but the last the same length rounded up to a MiB: 1,719,664,640 + 1,718,419,840 bytes.
- Default folder `~/.local/share/zyme/lite/onnx-release`, beside the models; built as `<out>.partial` and renamed in only once checked again from disk; a path in the repo refused except under `target/`. Python's standard library only, like the other tools, no venv.
- SD 1.5's pins read from `models.rs` itself (one home for them); the four ONNX hashes written in the script from `apps/lite.md` §3; the export's own `manifest.json` sources checked against `models.rs` too.
- Licence texts committed in `blendbench/tools/onnx_release/` (three small text files, pinned by commit and SHA-256), since no source repo holds one at its pinned revision: SD 1.5's from the Space its model card links to, the LCM LoRA's `openrail++` as published with SDXL base 1.0, TAESD's MIT from its GitHub repo. `NOTES.md` is a template there, filled with the run's hashes.
- Tests on small files by hand (`python3 tools/test_bundle_onnx.py`), no CI job; `export_onnx.py`'s "not to be hosted anywhere" line rewritten to match the ruling.
Files: blendbench/tools/{bundle_onnx.py,test_bundle_onnx.py,export_onnx.py}, blendbench/tools/onnx_release/{NOTES.md,licence-sd15.txt,licence-lcm-lora.md,licence-taesd.txt}, apps/lite.md, decisions-log.md

## [409] #715 — A shared ONNX Runtime package, and the headless zyme-lite packaged on it (24 November 2026)

**What.** `zyme-onnxruntime` ships ONNX Runtime 1.31.1's CPU library once, for every app that needs it, and `zyme-lite` is packaged on it with both engines (`--engine`), headless; `zyme-desktop` 0.18.0 depends on both, so a booted ISO has `zyme-lite` on the path with no `ORT_DYLIB_PATH`.

**Where.** `feature/409-onnxruntime-package`

**Choices.**
- **Source: Microsoft's PyPI wheel, not the GitHub tgz.** `github.com/microsoft/onnxruntime` answers 404 for the repository, its releases and every asset (24 November 2026), so no linux-x64 tgz could be fetched at any version. The wheel is Microsoft's release of the same 1.31.1, its SHA-256 matches PyPI's record, and its `libonnxruntime.so.1.31.1` is byte for byte the library [405] measured. Only the library, `LICENSE` and `ThirdPartyNotices.txt` are read out of it; nothing in it is run.
- **Installed in the multiarch path**, `/usr/lib/x86_64-linux-gnu/libonnxruntime.so.1.31.1` plus its soname link `libonnxruntime.so.1`, with an `ldconfig` trigger: where Debian's libraries go, so no `ld.so.conf.d` entry; no clash with Debian's own `libonnxruntime1.21` (`.so.1.21`).
- **`zbuild` stages it:** the control file lives in `build/meta/zyme-onnxruntime/`; `zbuild` fetches the pinned URL into `target/downloads/` (kept, checked against the pin before use), copies the tree to `target/meta/` and adds the files; the meta loop builds a staged tree when there is one and skips a package whose `Architecture` isn't `all` or the build's (arm64 has no pin, so it leaves the package out); `zbuild iso` copies a meta package by its own architecture; `sweep` keeps `downloads` and `meta`.
- **Soname first:** `onnx.rs` now looks for `libonnxruntime.so.1` before `libonnxruntime.so` on Linux, so a `-dev` symlink from another package (Debian's, to 1.21) can't win over the runtime Zyme ships. `ORT_DYLIB_PATH` still overrides; the error names `zyme-onnxruntime`.
- **Version** is ONNX Runtime's, 1.31.1; `zyme-lite` stays 0.2.0 (its behaviour is unchanged apart from the lookup order).

**Files.** `build/zbuild`, `build/meta/zyme-onnxruntime/DEBIAN/{control,triggers}` (new), `build/meta/zyme-desktop/DEBIAN/control`, `crates/zyme-lite/Cargo.toml`, `crates/zyme-lite/src/onnx.rs`, `apps/lite.md`, `core/distro.md`, `components.md`

## [407] #712 — Upscaler: the library and headless --run (compact Real-ESRGAN, 2× and 4×, denoise, tiling), tract and ort measured (24 November 2026)

**What:** New crate `zyme-upscaler` 0.1.0, a library and a headless `--run` built on Matte's pattern. It runs `realesr-general-x4v3` on tract at 4×, or at 2× (the 4× halved with Lanczos3). The denoise strength mixes the two weight sets at run time, and the picture is tiled so the result equals the untiled one. tract and ONNX Runtime were measured: ort is 2.1–3.2× quicker. **The default stays on tract, and the author rules.**
**Where:** burn/2026-11-24-upscaler via PR #716 (feature/407-upscaler-library)
**Choices:**
- **The model ships in the `.deb`.** Both ONNX files (4.9 MB each), committed under `crates/zyme-upscaler/models/`, go to `/usr/share/zyme/upscaler/`, with the BSD-3 licence in `/usr/share/doc/zyme-upscaler/`. Each is checked against a pinned SHA-256. This differs from Matte, which downloads its model on first use: there is no upstream ONNX of this model to fetch, so the spec's "in the `.deb`" wins. The ONNX holds the conv/PReLU body only. The pixel shuffle and the nearest-neighbour residual are done in Rust. The whole pipeline matches PyTorch to within 1 in 255.
- **Denoise is mixed at run time, at any strength from 0 to 1.** The two weight sets are combined as `s·x4v3 + (1−s)·wdn` in the ONNX protobuf, which is Real-ESRGAN's `dni`. A mix takes about 10 ms, so storing a few fixed steps would buy nothing. The default is 0.5.
- **The tiling is exact.** Each window reaches 36 px of context past its tile: 34 for the model's receptive field and 2 for the 2× Lanczos. Each 2× tile is halved separately. Windows slide inward at the picture's edges, so every window in a picture is the same size. The default tile is set by memory: 512 from 8 GB, 256 from 4 GB, 128 below that. On tract, a picture that would make a square power-of-two window is split into halves, because tract is about 4× slower on 512² and 1024² (measured).
- **Output follows Matte's conventions.** Files are named `<source>-<stamp>-x2.png` or `-x4.png` and go into `io.json` `upscaler` (`~/Upscaler`). The `derived` record's `how` is `zyme-upscaler realesr-general-x4v3 x2 denoise 0.5`. Alpha is resampled with Lanczos3, and `.zyme` files are flattened. A result over 8192 px warns and continues. Two flags were added beyond the spec: `--threads` and `--engine`.
- **ort is an optional `ort` feature** (`ort` 2.0.0-rc.15 with `load-dynamic`, as in Zyme Lite). It adds ort, ort-sys and libloading 0.9 to `Cargo.lock`, and `cargo deny` passes. The package is built by zbuild but is not yet in `zyme-desktop` and has no `.desktop` file: with no window there is nothing to launch. Both come with [408].

**Files:** `crates/zyme-upscaler/` (new: `src/{lib,model,net,tile,ort,run,main,tests}.rs`, `examples/bench.rs`, `tools/convert.py`, `models/`, `tests/*.png`), `apps/upscaler.md` (new), `components.md`, `Cargo.lock`

## [405] #709 — Zyme Lite: an ONNX Runtime engine beside candle, built; the measurement waits for bare metal (24 November 2026)

**What:** `zyme-lite` 0.2.0 runs its three models on candle or, with `--features ort` and `--engine ort`, on ONNX Runtime from files exported once by `blendbench/tools/export_onnx.py`; both stay, chosen by the switch (author's ruling). blendbench gains chain L, and `tools/lite_engines.sh` runs both engines on one blend with time, peak RAM and the pictures' difference. #709 stays open for the author's quiet run of B, K and L.
**Where:** burn/zyme-lite (feature/405-lite-ort-export, feature/405-lite-ort-engine)
**Choices:**
- `ort` 2.0.0-rc.15 with `load-dynamic`, no API feature (any ONNX Runtime from 1.17): the library is found at run time through `ORT_DYLIB_PATH`, nothing downloaded at build time; 1.31.1 pinned for the export and tests.
- One pipeline, a `Models` seam for the three calls; the prompt is still encoded on candle at load for both engines, and ort reads only the text encoder and the tokenizer's files.
- Export with torch's dynamo exporter at opset 20, from chain B's own `build_pipeline` (diffusers' `fuse_lora`); stack traces stripped, so two runs give the same SHA-256s. The ONNX pins in `models::ONNX_FILES` stay empty until the author's first real export.
- ONNX Runtime's CPU memory arena off (memory pattern on): 4.9 GB at peak instead of 6.5 GB on the full-size UNet, no slower after the first step.
- `--bench` takes two pictures as well as one mixed, and writes `engine` and `peak_rss_bytes`; `--diff` gives MAD and PSNR as `compare.py` does.

**Files:** crates/zyme-lite/{Cargo.toml,src/{engine,onnx,models,main,lib}.rs}, Cargo.lock, blendbench/tools/{export_onnx.py,lite_engines.sh}, blendbench/requirements-export-onnx.txt, blendbench/chains/{K,L}.py, apps/lite.md, components.md
## [413] #724 — Desktop: Select all and the arrow keys (25 November 2026)

**What:** The desktop takes the keys Files already does: Ctrl+A selects every icon, and the arrows move the selection to the nearest icon that way, Shift growing it. A UX gap scout batch ([UX Scout], `core/ux-scout-charter.md`), approved by the author in chat.
**Where:** fix/413-desktop-keys
**Choices:**
- Ctrl+A takes the launcher and the Trash too, as Windows' and KDE's desktops take their pinned icons; Rename, Copy, Cut and Move to trash still spare them.
- An arrow goes to the nearest icon that way by cell, one in line counting nearer than one off it (a row off weighs as two along), so free placement still steps predictably (`Arrangement::toward`). With nothing that way the selection stays; with nothing selected the first icon, top left, is.
- Shift and an arrow selects the cells from the anchor to where the arrow went, a rectangle as the band makes, not a run in name order as Shift-click does: the desktop is laid out by cell, not by name.
- Ctrl, Alt or Super with an arrow is left to the window, so Wayfire's and the apps' binds keep them.
- The Keys sheet is unchanged: it lists the session's binds only (the author's ruling in [393]), and none of the desktop's other keys are on it. The keys go in `core/shell.md`'s Menus and keys line; no docs entry, standard behaviour per the charter.

**Files:** crates/zyme-shell/src/{desktop,arrange,main,ui_tests}.rs, crates/zyme-shell/ui/{desktop-icons,state}.slint, crates/zyme-shell/Cargo.toml, core/shell.md, components.md

## [400] #691 — Canvas: the largest brush size settles at 500 (24 November 2026)

**What:** The largest brush size goes from 300 to 500 for every brush, Smudge included, by the author's ruling. 1000 was measured and rejected as too heavy. At 500 on a fitted 4096² canvas only Erase holds 60 fps; the author chose 500 knowing that. The Size slider's travel is now squared, the size keys' step grows with the size, and the bench has rows at the top size.
**Where:** fix/400-brush-size-cap (after fix/400-brush-size-1000, #707)
**Choices:**
- One top for every brush (`MAX_SIZE` = 500). The 1000 build's separate Smudge top (`SMUDGE_MAX_SIZE`, `Kind::largest`, `CanvasState.largest`) is removed.
- The slider's travel is squared (`ZSlider`'s new `curve`, default 1, so other sliders are unchanged). 6–100 takes 44% of the track and 6–300 77%; linear, 6–100 would get a fifth.
- The size keys' ±5 (Shift ±10) is multiplied by the size in hundreds, rounded, from 150 px (`brush::stepped`). That gives ±15 at 300 and ±25 at 500, and about 25 Shift presses cross the range instead of 49.
- The measurements went into `core/performance.md`: 4096² fitted, 200–750 px, three runs each, plus 1000. Rules 1 and 6 are marked as knowingly exceeded at the top on the largest canvas, and 300 is noted as the size where every brush still held 60 fps. The bench's "… top" rows follow `MAX_SIZE`, and `ZYME_BENCH_SIZE` reruns them at any size up to 1000.
- A mask tip scaled past its own pixels stays bilinear (smooth, not blocky), and a test now pins that. The Brush designer's test sheet copes with a tip larger than the sheet.

**Files:** crates/zyme-canvas/src/{brush,canvas,glue,keys,lib,sheet,tool}.rs, crates/zyme-canvas/src/canvas/tests.rs, crates/zyme-canvas/Cargo.toml, crates/zyme-app/ui/{controls,canvas}.slint, crates/zyme-app/Cargo.toml, crates/zyme-z/src/perf.rs, crates/zyme-z/ui/app.slint, crates/zyme-z/docs/z/{blur,brush,erase,noise,smudge}.md, crates/zyme-z/Cargo.toml, crates/zyme-promise/ui/app.slint, crates/zyme-promise/docs/promise/{blur,erase,noise,smudge}.md, crates/zyme-promise/Cargo.toml, crates/zyme-brush-designer/ui/app.slint, crates/zyme-brush-designer/Cargo.toml, core/canvas.md, core/performance.md, core/app-feel.md, core/brush-format.md, apps/promise.md, components.md, Cargo.lock

## [397] #688 — Files: make, rename, delete and drop onto tags from the TAGS list (24 November 2026)

**What:** TAGS now makes a tag before any picture has it (New tag…, listed at 0 until deleted), renames and deletes one across every folder under `~/Zyme` (a name in use merging, merge and delete asked first in the bottom bar), and gives a tag to pictures dropped on it; the key follows. `zyme-filing` 0.10.0 rewrites the folders, a folder that can't be read or written reported while the rest are done.
**Where:** feature/397-tags-list
**Choices:**
- Menus follow PLACES': a tag's menu is Rename, Set key…, Clear key, a line, Delete, a line, New tag…, ending with the heading's own item as a place's menu does; the TAGS heading's right-click has New tag… alone, and a muted New tag… row stands at the list's foot. TAGS now shows while browsing even with no tags. Names are typed in the existing prompt strip (NEW TAG, RENAME TAG).
- An empty tag is remembered beside the keys, in `settings.json`'s `"tags"` area as `"made": [...]` (`zyme_filing::tags::Made`), read and written in the same `Store::change` as the keys, so two windows agree. Files sets the field through `Settings::get`/`set`, so `zyme-settings` is untouched. Not `~/Zyme`'s root `.zyme-library.json`, which `save` removes once nothing in it is tagged, and a named tag is the person's, as its key is. A made tag stays listed until deleted.
- A rename while that tag's view is open moves the view (and the back/forward history) to the new name; a merge's view gathers both; a delete takes the pane back to the folder the view was opened from (else `~/Zyme`) and drops it from the history.
- Merging into a tag that already has a key keeps that key; otherwise the renamed tag's key goes with it. A rename that only changes the spelling (`paper` to `Paper`) is not a merge and is done at once.
- A drop on a tag is answered as a copy (`Drops.drop-tag`, like the PLACES heading), so no source deletes anything; dragged things that aren't pictures in your own folders are refused in the bottom bar, the rest still given the tag.

**Files:** `crates/zyme-filing/{Cargo.toml,src/tags.rs}` (0.10.0), `crates/zyme-files/{Cargo.toml,src/browser.rs,src/inspector.rs,src/keyed.rs,src/main.rs,src/panes.rs,src/tests.rs,src/wire.rs,ui/app.slint}` (0.36.0), `apps/files.md`, `components.md`, `Cargo.lock`

## [403] #698 — Zyme Lite: a headless Rust port of the benchmark's blend on candle, measured against it (23 November 2026)

**What:** `zyme-lite` 0.1.0, stack B ported to Rust on candle (library + headless `--run`, blendbench's chain K), with blendbench brought in as the referee. It makes stack B's pictures (65–69 dB PSNR, same seed) at 4.9 GB against 5.1 GB, but takes 27–28 s against 9–10 s: **verdict, try `ort`; don't build [404] on candle.**
**Where:** feature/403-zyme-lite-port
**Choices:**
- PyTorch's random numbers ported (MT19937 and ATen's 16-wide Box–Muller), drawn in diffusers' order, so a seed means what it means to stack B and the pictures can be compared number for number; the LCM scheduler and TAESD ported from diffusers 0.39, the CLIP BPE tokenizer written over SD 1.5's own `vocab.json`/`merges.txt`.
- LoRA fused at load (all 278 layers, about a second), weights read tensor by tensor rather than mapped, the VAE decoder never loaded, and the text encoder dropped after encoding the one prompt: hence the lower peak.
- One prompt, "mixed media collage artwork" (blendbench's own suggestion; its photo prompt pulled art towards photo-realism); `--bench --prompt` gives blendbench's for the comparison.
- Weights in `<data>/zyme/lite/models` (not the cache: 4.4 GB a cleaner may empty), resumable over HTTP ranges, hashed once and then vouched for by size and time in `verified.json`.
- Own 3 × 3 convolution (nine shifted matrix products) for the VAE encoder's and TAESD's full-size layers, 5–7× candle's there; candle's UNet kept stock (a scratch fork on it reached 5.7 s a step, not enough to change the verdict). blendbench's harness gained `--machine`, `--prompt`, `--repeat`, self-timed chains and `tools/compare.py`; the author's artwork file names are replaced by pair numbers in `RESULTS.md` and `results.csv`.

**Files:** `crates/zyme-lite/` (new: `Cargo.toml`, `src/{lib,main,engine,models,weights,conv,vae,taesd,scheduler,rng,tokenizer,picture}.rs`), `blendbench/` (new: the author's harness, chains and write-up, plus `chains/K.py`, `tools/compare.py`, `.gitignore`, this machine's rows in `results.csv`), `apps/lite.md` (new), `components.md`, `Cargo.lock`

## [399] #690 — Brush designer: a Dynamics tab with a test sheet, saved into the brush (23 November 2026)

**What:** A Dynamics tab beside the mask's: Z's spacing, flow and dynamics sliders beside a black test sheet a stroke lays the brush on in white through `zyme_canvas::sheet` (cleared at the release), with an unsaved test size. The preset is saved into the `.zb` with the mask and read back on open, closing [398]'s gap where a designer save dropped `dynamics.json`.
**Where:** feature/399-dynamics-tab
**Choices:**
- The tab control is a `ZSegmented` (Mask, Dynamics) at the head of the right column. Mask is the mask and STACK as before. Dynamics swaps the mask for the sheet and STACK for a DYNAMICS panel with the same 380 px, the same scrolling and the same window minimum, so the window stays the same size when the tab changes. `ZBrushSettings` can't be used as it is (it's a popup over the window with Back to preset and no Spacing), so the panel is the designer's own, with its labels, ranges and slider widths. `zyme-app` is untouched.
- The sheet is `zyme_canvas::sheet::Sheet` (0.48.0), a plain coverage buffer with no document. It uses the canvas's own `Trail`, a `Scaled` mask tip, `tips::feel`'s clamping and a revealing brush's source-over coverage. Only the rows a move's dabs reach are worked, split into bands on threads, and the picture is repainted only there. The sheet uses the window's own pixels, so it's drawn 1:1. The tip is the open mask, made at the first press after it renders.
- No pen pressure on the sheet: nothing in the stack reads a tablet, and a preset carries no pressure. The test size is a 6–300 px slider (60 to start), the sheet's only.
- Moving a slider sets only its own value, and "changed" compares presets as the sliders read them (whole percents, whole degrees). A loaded off-grid value (spacing 0.333) is saved as written and isn't UNSAVED just because it's shown rounded. `--render` keeps an existing bundle's preset.
- "Closing unsaved asks as it does for the stack": the designer didn't ask for the stack either, so the window's close now opens `@zyme`'s `ZCloseSheet` (UNSAVED BRUSH) whenever UNSAVED shows (stack, preset or name). A failed save leaves the window open.

**Files:** `crates/zyme-canvas/{Cargo.toml (0.48.0), src/lib.rs, src/sheet.rs (new), src/tips.rs}`, `crates/zyme-brush-designer/{Cargo.toml (0.10.0), src/main.rs, src/dynamics.rs (new), ui/app.slint, docs/brush-designer/index.md}`, `core/brush-format.md`, `core/canvas.md`, `components.md`, `Cargo.lock`


## [396] #687 — Files: number keys tag pictures, each tag's key set in the TAGS list (23 November 2026)

**What:** A tag's right-click menu in TAGS gives it a number key (Set key…, then 1–9 or 0; Clear key), shown beside its name, and that number pressed alone toggles the tag on the large view's picture, the selection or the picture under the pointer. Keys live in `settings.json`; `?` opens a Keys sheet. Tested headless only; not seen on screen.
**Where:** feature/396-tag-keys
**Choices:**
- The keys are kept in `settings.json`'s `"tags"` area (`{"keys": {"3": "portrait"}}`, new `zyme_settings::tags`, 0.37.0), not `files.json`: each change is read afresh and written back (`Store::change`), so two Files windows keep each other's keys, and the tick follows the file by its stamp. What the keys mean is `zyme_filing::tag_keys` (0.9.0): `Keys::give` (moves a key and returns the tag that lost it), `forget`, `rename`, `key_of`, and `toggle`. `forget` and `rename` are there for [397] and nothing calls them yet.
- In TAGS the key sits after the name and before the count. Under Original it's the number in mono in a hairline box; under Tight bevel it's on a raised `ZKey` (labelled `key 3` for tests). The tag menu is one `tag-items` list chosen by id, so [397]'s New tag…, Rename and Delete can join it.
- Status lines: "portrait added to 3 pictures", "portrait taken off a.png" (the name when one picture), "No tag on 4", "3 now tags landscape, not portrait", "3 no longer tags portrait". While Set key… waits, the status line says "press 1–9 or 0 for portrait's key · Esc cancels", in both looks. Esc or any other action calls it off.
- A press is ignored in a picker, the trash and any folder outside your own (there it says nothing, not even "No tag on"), and while a field has the keys (the window's FocusScope only acts when it holds focus itself). The pointer's item comes from each pane (`hovered`, set by the rows' and cells' hover). The selection wins over the pointer, and the large view wins over both.
- Files had no Keys sheet, so `?` now opens `@zyme`'s `ZKeysSheet`: Files' keys, then a row for each number a tag holds. It reserves room at the window's minimum while it's up, as Write's does. No `zyme-app` change.

**Files:** `crates/zyme-files/{Cargo.toml, src/keyed.rs (new), src/main.rs, src/panes.rs, src/inspector.rs, src/wire.rs, src/run.rs, src/tests.rs, ui/app.slint, docs/files/index.md, docs/files/file-manager.md}` (0.35.0), `crates/zyme-filing/{Cargo.toml, src/lib.rs, src/tag_keys.rs (new)}` (0.9.0), `crates/zyme-settings/{Cargo.toml, src/lib.rs, src/tags.rs (new)}` (0.37.0), `apps/files.md`, `components.md`, `Cargo.lock`

## [402] #697 — Docs: one suite of tools, the core and extras split retired (23 November 2026)

**What:** The project documents now describe one suite, `zyme-desktop`, built to suit most machines, with Hello's check saying what runs where; the lightweight core and optional extras are gone, by the author's ruling.
**Where:** fix/402-one-suite
**Choices:**
- The two-tiers item lives in `CONTEXT.md` §4.2 (the issue says §4.5); rewritten there in place as the new [decided] line, and principle 10 ("The core runs on cheap hardware") rewritten with it, since it stated the same split.
- §8's open question on which tier Deck belongs to went with the tiers; the resource budget stays, for the suite, still measured on a Pi. §4.7's "the OS stays CUDA-free and light" line left as is: nothing requires CUDA, which it still states.
- Gallery's "what would send it to extras" became its hardware test: it stays in `zyme-desktop` whatever the result, and a machine that fails it is one Hello warns about. Its Docs page says the same in plain words.
- Hello's mentions of the Extras shelf removed (the shelf's row is gone; #314 is the author's to close).
- "Core" in the tier sense reworded in `apps/write.md`, `apps/print.md`, `apps/files.md` and the Metapackage row; "core" in other senses (Core libraries, `gallery-core`, the core loop) left.

**Files:** CONTEXT.md, components.md, decisions-log.md, core/distro.md, apps/hello.md, apps/gallery.md, apps/write.md, apps/print.md, apps/files.md, crates/zyme-gallery/docs/gallery/index.md

## [398] #689 — Brushes: dynamics belong to the brush, a preset in the .zb that Z and Promise take on and tweak for the session (23 November 2026)

**What:** A `.zb` may carry a dynamics preset (`dynamics.json`: spacing, flow and each dynamic, no size), read and written by `zyme-brush` 0.3.0 with no GPU. Choosing a tip in Z or Promise sets Spacing and the Dynamics panel to it; a change lasts the session for that brush, Back to preset undoes it, and nothing writes to a bundle. Replaces two [decided] lines of `core/brush-format.md` §2 by the author's ruling (`decisions-log.md`).
**Where:** feature/398-brush-dynamics-preset
**Choices:**
- The preset is its own file, `dynamics.json` beside the recipe, with its own version (`"dynamics": 1`), not a manifest field: the manifest stays what every app needs to load a mask, and the preset can come and go without rewriting it. Keys use `Settings`' and `z.json`'s old names. A missing key reads as its default. A newer version is refused (`Error::DynamicsVersion`) but the brush still loads, read as having no preset. API: `Preset` (its `Default` is today's defaults), `load_preset`, `save_preset`, `remove_preset`, `DYNAMICS_VERSION`. `save` still writes only the manifest and mask, so the preset survives it.
- Session tweaks live in `zyme_canvas::tips::Brushes`, in memory, keyed by the bundle's file name (Round has its own key). So a tweak belongs to the brush, not the tool: every tool in the app with that brush takes it. It survives a re-read of the list. Setting the values back by hand to the preset's (to the sliders' whole percents) counts as no tweak. `keep` no longer does IO, and `reset` and `tweaked` are new.
- The settings file now keeps only each tool's tip (`"erase": { "tip": "torn-edge.zb" }`). A file from before keeps its tips, and its old spacing and dynamics are passed over, because they now come from the tip.
- Back to preset replaces the panel's Reset, at the same spot, greyed while the brush has no tweak. It works through the `ZBrush` global (`tweaked`, `to-preset`), so no app's `.slint` changed. Z's and Promise's tool docs say so.
- The eight shipped brushes get a `dynamics.json` equal to `Preset::default()`, with an assertion in the designer's `shipped_brushes_load`. The designer's own version isn't bumped: tests and data only.

**Files:** `crates/zyme-brush/{Cargo.toml,src/lib.rs}` (0.3.0), `crates/zyme-canvas/{Cargo.toml,src/tips.rs,src/brush.rs}` (0.47.0), `crates/zyme-app/{Cargo.toml,ui/controls.slint}` (0.43.0), `crates/zyme-z/{Cargo.toml,src/main.rs,src/tests.rs}` (0.57.0), `crates/zyme-z/docs/z/{blur,brush,erase,noise}.md`, `crates/zyme-promise/{Cargo.toml,src/main.rs}` (0.35.0), `crates/zyme-promise/docs/promise/{blur,erase,noise}.md`, `crates/zyme-brush-designer/brushes/*.zb/dynamics.json` (new, eight), `crates/zyme-brush-designer/src/main.rs`, `core/brush-format.md`, `core/canvas.md`, `apps/z.md`, `apps/promise.md`, `decisions-log.md`, `components.md`, `Cargo.lock`


## [393] #683 — Session: Super+/ opens a Keys sheet of the session's hotkeys, read-only, with a way into Settings (23 November 2026)

**What:** Super+/ (a new bind, `binding_keys`, listed and changeable in Settings ▸ Windows & keys) toggles a shell-drawn Keys sheet: every session bind, grouped, with its combination as `settings.json` holds it, and one item, Change keys…, opening `zyme-settings --page keys`. Tested headless only; not seen in a booted session.
**Where:** feature/393-keys-sheet
**Choices:**
- The bind reaches the shell the way the start menu's does: `command_keys = pkill -USR2 -x zyme-shell`, and SIGUSR2 toggles the sheet in both shapes. No default had Super+/, and the existing clash check covers it. [375] (#655, a stored bind against a new default) isn't merged, so a `settings.json` that already binds Super+/ elsewhere would double it until [375] lands.
- Grouping is `zyme_settings::keys::Group`, worked out from where Wayfire reads each bind so a new bind needs no list. Order: SESSION (Start menu, Keys sheet) and LAUNCH (18) in the left column; WORKSPACES (10), WINDOWS (5) and LAPTOP (5) in the right. The columns are 22 and 23 lines tall, so the sheet fits between the bars of a 768px screen and scrolls when it doesn't. There is no "modes" group because the session has no mode bind.
- The sheet is the shell's own `ui/keys-sheet.slint`, drawn in `ZKeysSheet`'s language and on `Theme`'s tokens, so it follows both looks. `ZKeysSheet` itself has no groups and no item, and `zyme-app` stays untouched. In the session it stands alone, centred, on the start menu's overlay surface, which holds the keyboard. The menu and the sheet each close the other. Esc closes it, Enter is Change keys…, other keys wait, and a click off the sheet closes it.
- The rows are made as the sheet opens, from the wallpaper's follower polled at that moment, and again on its 500 ms tick while it's open. A bind changed in Settings therefore shows changed with no restart.
- The window shape uses Ctrl+/ (or Super+/ where the host lets it through) as its stand-in, as Ctrl+Space is for the menu. Versions: `zyme-shell` 0.32.0 (all four of its `components.md` rows), `zyme-settings` 0.36.0, `zyme-session` 0.22.0. I also made a small edit outside the footprint: `core/distro.md`'s list of the session's binds names Super+/.

**Files:** `crates/zyme-shell/{Cargo.toml, src/keys_sheet.rs (new), src/main.rs, src/wallpaper.rs, src/ui_tests.rs, ui/keys-sheet.slint (new), ui/panels.slint, ui/desktop.slint, ui/state.slint, ui/theme.slint, docs/shell/{index,start-menu,top-bar}.md}`, `crates/zyme-settings/{Cargo.toml, src/keys.rs, src/tests.rs, docs/settings/index.md}`, `crates/zyme-session/{Cargo.toml, wayfire.ini}`, `core/shell.md`, `apps/settings.md`, `components.md`, `core/distro.md`, `Cargo.lock`

## [268] #468 — cargo-deny advisories: url bumped, chrono's notice recorded (23 November 2026)

**What:** The daily advisories run passes again. `url` goes 2.5.8 → 2.5.9 for RUSTSEC-2026-0592 (stack overflow in `Url::origin()`), and `deny.toml` ignores RUSTSEC-2026-0543 (chrono unmaintained) with its reason.
**Where:** fix/268-advisories
**Choices:**
- chrono is ignored, not replaced: the notice has no fixed release, Slint depends on chrono anyway, and Zyme's four uses only read local time. Moving them to jiff is a follow-up that lifts the ignore.
- The ignore names the one advisory ID, so a chrono vulnerability would still fail the run.
- `async-executor` 1.14.0 → 1.14.1 too: 1.14.0 is yanked, which cargo-deny only warns about.
- Lockfile-only bumps (`cargo update -p`); no `Cargo.toml` or crate version moves.
**Files:** `deny.toml`, `Cargo.lock`
## [392] #679 — Print: a print centre app (choose a printer, a sheet, place and size a picture, print) (23 November 2026)

**What:** A new core app, `zyme-print` (0.1.0, glyph Pr, in `zyme-desktop` 0.17.0): the printers CUPS lists, a sheet drawn to proportion, one picture dragged, scaled and set by Fit, Fill, Actual size or Centre, then rendered as the sheet shown into a one-page PDF for `lp`, the job followed with Cancel. CUPS only through `lpstat`, `lpoptions`, `lp` and `cancel`. **No printer was available: nothing has been printed by Print yet** (`apps/print.md` §5 lists what's owed).
**Where:** feature/392-print
**Choices:**
- The window follows Matte and Shotgun: Open image… and the status line on top, the sheet on the void in the middle, a 300 px column on the right (PRINTER, PAPER, PICTURE, PRINT, KEYS). Paper sizes come from a `ZMenu` under the paper's button. Copies is − and +, not a slider. Keys: Mod + O and Mod + P. No shared control was missing.
- `lp` gets a hand-written one-page PDF the paper's size with `-o print-scaling=none`, not a picture file, which CUPS would fit to the printable area. Landscape is turned onto the upright page in the PDF, so no `orientation-requested` is passed and nothing turns it twice. The picture is resampled down to the printer's `Resolution` (else 300, at most 600), never up. One new direct dependency, `flate2`, already in the tree.
- Sizes are read from `lpoptions -l`'s `PageSize`, matched by name or `<w>x<h>`. The margin is an assumed quarter inch all round, because the four tools don't report the unprintable area. Colour is offered when `ColorModel`/`print-color-mode` has both a colour and a grey choice, and quality comes from `cupsPrintQuality`/`print-quality`.
- The last printer used is kept in `print.json` beside `io.json`. A changed paper or orientation fits the picture again. The status line reads "Done" once the job leaves `lpstat -o`, which can't tell printed from aborted. The CUPS fixtures were written by hand from the man pages, not captured from a real printer.
- Print's launch key is **Super+R**: every app in the start menu but Hello needs one ([361]), P is Promise's and R was free. It's a new bind row before Promise in `zyme-settings` (0.35.0) and a `binding_print`/`command_print` pair in `zyme-session`'s `wayfire.ini` (0.21.0), with Settings' docs and piece file and `core/distro.md` updated. `core/distro.md` also gains the Canon Color imageCLASS row in its hardware table, model "to fill in".
**Files:** `crates/zyme-print/` (new: `Cargo.toml`, `build.rs`, `zyme-print.desktop`, `docs/print/index.md`, `ui/app.slint`, `src/{main,cups,layout,pdf,studio,tests}.rs`), `build/meta/zyme-desktop/DEBIAN/control` (0.17.0), `apps/print.md` (new), `crates/zyme-settings/src/{keys,tests}.rs`, `crates/zyme-settings/docs/settings/index.md`, `crates/zyme-settings/Cargo.toml` (0.35.0), `crates/zyme-session/wayfire.ini`, `crates/zyme-session/Cargo.toml` (0.21.0), `apps/settings.md`, `components.md`, `core/distro.md`, `Cargo.lock`

## [390] #677 — Build: one tiny-skia, not two, or the reason written down (23 November 2026)

**What:** Nothing removed: the reason both `tiny-skia`s (0.11.4 and 0.12.0) are linked is recorded in `core/app-feel.md` §2. Slint 1.18.1's `wayland` feature for its winit backend turns on winit's Adwaita frame outright, so 0.11.4 goes only if the fallback loses Wayland.
**Where:** fix/390-one-tiny-skia
**Choices:**
- Recorded in `core/app-feel.md` §2 (beside the portability rule), as the issue names, rather than `core/drag-and-drop.md`, which holds `zyme_app::init`'s backend choice but is outside this issue's files.
- Ruled out `slint/backend-winit-x11` alone (the only feature that drops the frame): the winit fallback would lose native Wayland, against `CONTEXT.md` §4.5.
- Left Gallery's own `winit = "0.30"` (default features) as it is: trimming it would not change `Cargo.lock`, and the issue says to change no dependencies if the duplicate stays.
- `deny.toml` untouched: `multiple-versions = "allow"` already, so it names no duplicate.
- No binary sizes measured, since nothing changed.

**Files:** core/app-feel.md

## [386] #673 — Settings: what was found on the title bar dropping at the first opacity or blur change (23 November 2026)

**What:** Only recorded, not fixed: the cause wasn't reproduced headless. What was ruled out, what is left (Wayfire loading `blur`; Slint's Qt backend re-applying window properties when the ground first turns see-through) and how to try it in a booted session are in `core/title-bar.md` §4; two tests guard what was ruled out. The issue stays open.
**Where:** fix/386-title-bar-on-first-transparency-change
**Choices:**
- Reproduced by reasoning and headless tests rather than a session: the first opacity write, then the first blur, on settings with no `"transparency"` area, in both looks, leaves `[decoration]`, `[workarounds]` and the title-bar switch as they were; the opacity alone changes nothing Wayfire reads.
- Changed no shared code: neither suspect left (Wayfire's plugin load, Slint's `update_window_properties` on a shown window) can be confirmed without a booted session, so any change would be speculative.
- Recorded the findings as an [open] item in `core/title-bar.md` §4 (rewritten in place), with the steps to try (`WAYLAND_DEBUG=1` on Files, opacity and blur each in a fresh session).
- No version bump: tests and docs only.
**Files:** `core/title-bar.md`, `crates/zyme-settings/src/wayfire.rs`, `crates/zyme-app/src/title_bar.rs`

## [391] #678 — Taskbar: one cell for each window, not one for each app (23 November 2026)

**What:** Every window gets its own taskbar cell, an app's together in the order they opened, a pinned app's further windows directly after its pin; a click raises that cell's own window, and the hover tag shows the window's title (or the app's name). This replaces the [decided] "one cell per app" (`decisions-log.md`, 2026-10-13) and [307]'s single shared cell, by the author's ruling of 23 November 2026 in #678.
**Where:** feature/391-taskbar-cell-per-window
**Choices:**
- A cell keeps its window by an `id` on `toplevels::Window`, carried as `TaskItem.window` and handed back by `ShellState.activate`: Wayfire's view id in the session, the order the handle was announced in under `wlr-foreign-toplevel-management` (it has no number of its own), the process id in the fallback. `pins::Pick` is gone; a bare pin still asks Rust, which starts the app or raises its oldest window (`Press::Raise(id)`) if one opened since the cell was drawn.
- A title longer than 48 characters keeps its first 16 and last 31 around an ellipsis (`pins::tag`), in Rust so it's tested; the end is longer because a terminal's folder is there.
- A click on the focused window's own cell asks for that window again, which changes nothing, as before (no minimise).
- The session's watch asks Wayfire for `view-title-changed` so a title stays fresh in the tag, and asks again without it if Wayfire refuses it, so the taskbar never loses its workspaces over it. Whether trixie's Wayfire takes it, whether the compositor raises the right window and how titles read in the tag are owed to a booted session.
- `zyme-shell` goes to 0.31.0. All four `components.md` rows that live in `crates/zyme-shell/` (Start menu, Top bar, Taskbar, Desktop) move with it, because CI's guard checks every row. `decisions-log.md`'s 2026-10-13 [decided] entry is left for the author to supersede, since it's outside this issue's footprint.
**Files:** `crates/zyme-shell/src/{pins,toplevels,workspaces,main,ui_tests}.rs`, `crates/zyme-shell/ui/{theme,state,taskbar}.slint`, `crates/zyme-shell/docs/shell/taskbar.md`, `crates/zyme-shell/Cargo.toml` (0.31.0), `Cargo.lock`, `core/shell.md`, `components.md`


## [385] #672 — Canvas: Move does nothing on a drag while no layer's handles are showing (Z, Promise) (23 November 2026)

**What:** With Move's handles put away, a Move press is `Pressed::Missed` before any undo step, so a click or a drag moves, resizes, turns and distorts nothing and adds nothing to undo; a single click no longer brings the handles back, only a double-click on a layer (or taking Move up again). Picking is now `zyme-canvas`'s own (the `picks` switch is gone), so Z, Promise, Deck and Impress all follow it; Promise gains Move's double-click, on the picture in hand only.
**Where:** fix/385-move-needs-handles
**Choices:**
- The check sits in `Canvas::press_with`, beside the adjustment-layer miss, before `begin_step`. Pans and zooms are decided earlier in `pointer_down`, so they're untouched. The pointer over the canvas stays the default arrow (no grips means no resize cursor), with no `zyme-app` change.
- I removed `picks` rather than keeping it as a switch. Promise had it off, so it never had a no-handles state, and the issue's "not a per-app switch, Z and Promise both" needs one. This contradicts `core/canvas.md` §2 "No opinions of its own" (a [decided] line, which listed `picks` among the switches). I rewrote that line, citing the author's ruling of 23 November 2026.
- Promise's double-click goes through `Studio::double_click` and picks only when the picture in hand is under the pointer (`Piece::layer_at`, now `pub`), so the ground never becomes current. A click on committed ground doesn't hide the handles, because a layer shows there (Z's [129] rule).
- There is no arrow-key layer nudge in the crate or either app, so there was nothing to stop. Taking Move up again (V) still shows the handles, as [129] has it.
- Versions: `zyme-canvas` 0.46.0 (the API changed: `picks` gone, `layer_at` and `handles_hidden` public), `zyme-promise` 0.34.0, `zyme-z` 0.56.1. Deck and Impress get one-line removals of `picks` with no bump, and `apps/impress.md` drops its mention of `picks`.
**Files:** crates/zyme-canvas/src/canvas.rs, crates/zyme-canvas/src/canvas/tests.rs, crates/zyme-canvas/src/piece.rs, crates/zyme-canvas/Cargo.toml, crates/zyme-z/src/main.rs, crates/zyme-z/src/tests.rs, crates/zyme-z/Cargo.toml, crates/zyme-promise/src/main.rs, crates/zyme-promise/Cargo.toml, crates/zyme-deck/src/studio.rs, crates/zyme-impress/src/bench.rs, Cargo.lock, components.md, core/canvas.md, apps/z.md, apps/promise.md, apps/impress.md


## [384] #671 — Brush designer: the STACK panel fits its width, with no sideways scroll (23 November 2026)

**What:** The STACK panel's cards now fit their 380px. The image step's file name has a line of its own, with "choose image…" and "random picture" under it sharing the width. A row of choices too wide for the space beside its label wraps under it. The stack's `Flickable` is pinned to its own width, so it never scrolls sideways.
**Where:** fix/384-brush-designer-stack
**Choices:**
- The cause was confirmed in Slint's compiler and by a failing test. A `Flickable`'s `content-width` defaults to `max(width, content's min-width)`, so the one-line image row (373px in a 340px column) widened the viewport. The fix uses Impress's pattern: `content-width: self.width`, with the `Flickable`'s `min-width` taken from the stack's (with a 340px floor). A row that ever needs more widens the column instead of being cut off.
- The panel stays 380px, as a preferred width with no stretch rather than a fixed `width`. That lets the floor above work, and the window's minimum is unchanged (782px wide).
- A choice row keeps its label in the sliders' 76px column while its options fit beside it. Otherwise the options drop to a full-width line under the label. Today that applies only to combine's mode row (multiply, screen, min, max), in both looks. The label's length is taken from the options' own `min-width`, so nothing is measured in Rust.
- The test (`the_stack_panel_fits_its_width`) builds every kind of source and step, plus a combine of each source kind. It runs in both looks, at a window tall enough to show the whole stack and at the window's minimum. It requires the panel to be 380px and every element in it to lie inside the panel. Element ids come from the debug info the crate's tests already use. A short `Flickable` only lists the cards in view, so the full walk is done at the tall size.
- No version bump. This is a layout fix with no behaviour worth naming, so `components.md` is unchanged.
**Files:** `crates/zyme-brush-designer/ui/app.slint`, `crates/zyme-brush-designer/src/main.rs`

## [378] #658 — zvm: live boots the ISO built last, not the last by name (22 November 2026)

**What:** `zvm live` and `zvm bare` with no ISO named now boot the non-arm64 `dist/zyme-os-*.iso` modified last, not the last by name, and print which (`zvm: booting dist/…`, on stderr). An ISO named on the command line is booted as before.
**Where:** fix/378-zvm-live-newest-iso
**Choices:**
- The newest is found with a glob and bash's `-nt` in a small `newest_iso` function, not `ls -t` or `find -printf`: no file name is parsed, so spaces are safe, and no sort or locale is involved.
- The arm64 filter is the same pattern as before (`-arm64-` or `-arm64.`), as a glob match.
- The chosen name is printed only when zvm chose it, so an explicit path behaves exactly as now; it goes to stderr, as `die` does.
- The netinst ISO's `sort -V` is left: Debian's version numbers are its build order. `build/zbuild prune` already orders ISOs by time (`ls -1t`), so nothing under `build/` needed reporting.
**Files:** `vm/zvm`, `vm/README.md`, `core/distro.md`


## [327] #571 — Deck: record what [320] settled (22 November 2026)

**What:** [320]'s rulings written into the records: `CONTEXT.md` §4.5's two desktop Zyme lines now say Deck is the Rust rebuild and the Tauri migration is dropped; `apps/deck.md` §2 gains the card set, Deeper as a `tract` experiment and the JS app's retirement.
**Where:** fix/327-deck-records
**Choices:**
- The canvas size was already in `apps/deck.md` §2, so it isn't written there again. It appears only in the decisions-log entry, beside the other rulings.
- The route ruling ("Deck stays on `experiment/320-deck`, one PR to `master`") is left out: Deck has since landed on `master` ([321]–[322], #578).
- The new decisions-log entry is dated 19 November, the date of the rulings, and sits just above the entry that opened [320]. That entry's [open] line now points to it, and nothing else in it changed.
- §4.5's "Electron, later Tauri" mentions are rewritten. Deck's tier stays [open]. The contained-world question now names Deck as how desktop Zyme lives in the shell.
- `apps/deck.md` §5 is emptied of [320]'s points, and it records that #107's last point is settled.
**Files:** `CONTEXT.md`, `apps/deck.md`, `decisions-log.md`, `components.md`

## [383] #663 — Gallery: its own window, with the Tight bevel frame and the design system's type drawn by itself (22 November 2026)

**What:** Gallery keeps its winit window, wgpu renderer and device choice, and draws `AppWindow`'s frame and title bar in both looks, a right-click menu with the Quality levels, the start card and the HUD in Inter and JetBrains Mono itself, in its overlay pass, following the look, the theme and OWN TITLE BARS live. Wayfire draws no bar on it (`KEEP_WAYFIRES` is empty), and a test holds its frame to `AppWindow`'s as rendered on Qt.
**Where:** feature/383-gallery-own-frame
**Choices:**
- The rasteriser is `ab_glyph`. It is pure Rust, Apache-2.0 and already in the tree under winit, so `cargo deny` sees nothing new. It rasterises glyphs once per size into one 2048² R8 coverage atlas, with no hinting and quarter-pixel placement. The corner mark (filled even-odd from `logo.svg`'s path), the rounded corners, the button strokes and the grip are sampled 8 × 8 into the same atlas. Everything is drawn as quads in the HUD's existing pass, laid out again only when what is shown changes.
- The look reaches Gallery through `zyme-settings`' library, which reads the same `theme` and `title_bars` areas every app reads, polled every 500 ms. `Theme`'s tokens are derived in Rust with theme.slint's Oklch offsets, and a test checks Grey and Research blue against the documented values. No Slint is linked into the binary. The frame is read once as the window opens, as every app's bar is.
- The room is still drawn over the whole window, so the renderer is untouched, and the bar and rail cover its edge rows. The surface stays opaque, so Tight bevel's 3px outer corners are painted the outline's colour. The bench now draws the overlay and the frame every frame, so their cost shows in its numbers.
- The comparison test uses committed references: `AppWindow` itself at 480 × 320 in both looks, rendered on Qt offscreen by an ignored test, which follows the repository's pattern for Qt renders. A CPU rasteriser draws the same quads the GPU draws, so the test runs in CI with no GPU or display. It fails beyond a mean of 2/255 or 1.5% of far pixels, and a second test shows that the wrong look, theme, focus or title is caught. This needed Slint and `zyme-app` as dev-dependencies, and `unsafe_code` eased from forbid to deny so Slint's generated test code compiles.
- The menu holds Look around, Frame times, Quality ▸ (Auto, High, Medium, Low) and Close. Choosing a level writes `settings.json` as Settings ▸ Gallery does. The menu takes the pointer only, with no arrow keys yet.

**Files:** `crates/zyme-gallery/src/{atlas,paint,palette,frame,menu,likeness}.rs` (new), `src/font.rs` (removed), `src/{overlay,window,bench,shot,args,quality,perf,main}.rs`, `testdata/app-window-{original,tight-bevel}.png`, `docs/gallery/index.md`, `crates/zyme-gallery/Cargo.toml` (0.3.0), `crates/zyme-settings/src/title_bars.rs`, `crates/zyme-settings/Cargo.toml` (0.34.0), `crates/zyme-session/wayfire.ini` (a comment), `Cargo.toml`, `Cargo.lock`, `apps/gallery.md`, `apps/settings.md` (one line), `core/tight-bevel.md`, `core/title-bar.md`, `core/distro.md`, `components.md`, `decisions-log.md`


## [376] #656 — Orb: a shown picture saved over in place is reloaded (22 November 2026)

**What:** Orb's folder watcher keeps each shown picture's stamp, and a picture saved over in place is held back until still, then announced as changed; the window uploads its new thumbnail over the layer it already had, the other cells untouched.
**Where:** fix/376-orb-reload-saved-over
**Choices:**
- The change is told by the stamp the poll already takes (modified time and size, a `.zyme` piece's manifest's): no read is added to a look. The usual case, a shown picture as it was, costs one map lookup more than before.
- A half-written file is told as a new one is: a moved stamp must hold still 500 ms before it's announced, so a Save that truncates and then writes is waited out; a stamp that goes back to the shown one is no change.
- The cell keeps showing the old layer until the new thumbnail arrives (a `stale` set in the window, asked for again though held); a thumbnail that fails all the same leaves the old layer shown and is tried again on the file's next change (`failed` is cleared for it).
- `Update` gains `changed` (paths), gathered across coalesced updates in the window; the loader restarts as for any update. The polling itself is left as it is ([381]).
- No version bump: a fix, not a behaviour worth naming.
**Files:** `crates/zyme-orb/src/folder.rs`, `crates/zyme-orb/src/window.rs`, `apps/orb.md`, `components.md`

## [377] #657 — Deck: saving a deck past the limit of 50 never drops it silently (22 November 2026)

**What:** With 50 decks saved, Save deck under a new name is refused and the editor's error line says the list is full and one must be deleted first; the deck stays in the room, and no saved deck is dropped.
**Where:** fix/377-deck-save-at-limit
**Choices:**
- Zyme Draw does nothing at its limit: `backend/server.js`'s `POST /api/decks` keeps `decks.slice(0, 50)`, and `DeckEditor.jsx` puts the new deck last, so it is dropped with nothing said. Not followed there, per the issue's spec: the save is refused instead.
- The refusal is checked in `Editor::save` before anything is written, so the file is untouched; `clean` still cuts a hand-edited list to 50 when it's read.
- A name already saved still replaces its deck at the limit, since the list doesn't grow.
- The words go in the existing `save_error` line (the one "Could not save:" uses), so no new UI: "The list is full: 50 decks are saved. Delete one, then save this deck."
- No version bump: a bug fix, not a behaviour worth naming.
**Files:** `crates/zyme-deck/src/editor.rs`, `crates/zyme-deck/src/editor/tests.rs`, `apps/deck.md`


## [373] #653 — Files: a drag between folders on the live ISO moves, not copies (22 November 2026)

**What:** `ops::drop_how_by` now sets folders against folders: a dragged file or link is told by the device id of the folder it's in, a dragged folder by its own, so on the live ISO's overlayfs (a file 28, its folder 27) a drag within Home moves, while a drop onto a flash drive still copies.
**Where:** fix/373-files-drag-on-overlay
**Choices:**
- Parent folder over mount identity: on overlayfs every folder reports the overlay's `st_dev`, and a real second filesystem still differs; parsing `/proc/self/mountinfo` would be Linux-only and a second source of truth.
- A dragged folder is told by itself, not its parent, so a drive's top folder dragged into Home copies (its parent, `/media/user`, is on Home's disk).
- Whether a source is a folder is read from the disk (`symlink_metadata`, so a link to a folder counts as a link); the source's parent is canonicalized, as the destination already was.
- No version bump: a fix of [371]'s rule, not a new behaviour, and a bump would touch `Cargo.lock`.
**Files:** `crates/zyme-filing/src/ops.rs`, `apps/files.md`, `components.md`

## [372] #649 — Shell: the bars go on the display chosen as primary (21 November 2026)

**What:** In `--panels` the top bar, the taskbar, the start menu and the wallpaper go on the output named by `settings.json`'s `displays.primary` while it's present, else the first output present, and move back when it returns; a change in Settings ▸ Displays applies on the shell's 500 ms tick, with no restart.

**Where:** `feature/372-bars-on-primary-display`

**Choices:**
- The outputs are learned from the `wl_output`s smithay-client-toolkit already tracks on the panels' own connection (names from `wl_output` v4 / `xdg-output`), not Wayfire's IPC: a layer surface takes a `wl_output` object, and the connection already hears outputs come and go. One round trip at start names them before the first panel maps.
- A layer surface can't change output, so a shown panel on the wrong output (or closed with its output) has its surface made again on the home; its Slint window is untouched and the configure gives the new size and scale. A hidden start menu maps there when next opened.
- The wallpaper and the desktop icons follow the primary with the bars (one set on one output): the bars' frost is cut from the wallpaper at its size and the icons' cells are saved for one screen. What the other display shows stays #399's.
- `displays.primary` is read through `zyme_settings::displays::Displays` on the wallpaper's existing follower; `panels::home` is the pure choice (the primary while present, else the first in the compositor's order) and is what the tests drive.
- The 15-second Keep countdown gets no special case: choosing the primary isn't risky, a new mode on the home only resizes the bars, and an output turned off and reverted moves them away and back as the outputs present say.

**Files:** `crates/zyme-shell/src/panels.rs`, `crates/zyme-shell/src/wallpaper.rs`, `crates/zyme-shell/src/main.rs`, `crates/zyme-shell/Cargo.toml` (0.30.0), `Cargo.lock`, `core/shell.md`, `apps/settings.md`, `components.md`


## [371] #648 — Files: drop files onto a drive in DRIVES, and a drop across drives copies (21 November 2026)

**What.** A mounted drive's row in DRIVES takes a drop into its top folder, and every drop in Files now moves on one drive (Ctrl copies) but copies across drives, Ctrl or not. A read-only or unmounted drive refuses the drop, and the bottom bar says why.

**Where.** `fix/371-files-drop-on-drive`

**Choices.**
- "Different drive" means a different device id (`st_dev`). Each dragged thing is checked as itself, not through a link (so a link counts on its own filesystem, and a drive's top folder counts as the drive). That id is compared with the landing folder's, after links are resolved. The rule is `zyme_filing::ops::drop_how`, which the desktop can use too. One thing from another drive makes the whole drop a copy. Where a device can't be read (off Unix), a drop moves as before.
- The desktop's own drops still move as before (zyme-shell is untouched). This narrows a [decided] item in `core/drag-and-drop.md` §2 (#41, drops from outside move), as the issue asks. The item is amended in place.
- `Drops.dropped` now returns whether the drop copied, and the window answers the source with a copy. That way no Qt source takes the drop as leave to delete the originals.
- A drop onto a drive that isn't mounted is refused ("… isn't mounted: click it in DRIVES to mount it") rather than mounting it. A read-only drive refuses a drop on its row and on any folder on it, with its usual words.
- In tests, Browser holds the device lookup as a `fn` field (`ops::device`, or a stand-in), so the cross-drive case runs on temporary folders.

**Files.** `crates/zyme-filing/src/ops.rs`, `crates/zyme-files/src/{browser,panes,wire,tests}.rs`, `crates/zyme-files/ui/app.slint`, both `Cargo.toml`s (zyme-files 0.34.0, zyme-filing 0.8.0), `Cargo.lock`, `apps/files.md`, `core/drag-and-drop.md`, `components.md`

## [365] #630 — Orb: Tight bevel, the panel as bevel controls and a status rail (21 November 2026)

**What:** Under Tight bevel, Orb's status rail now carries the picture count, the look in use (a preset's name, DEFAULT LOOK or OWN LOOK) and the folder's name, with any status shown in its place, as Z's and Files' rails do. The keys hint sits in a hint channel. [363] had already done the frame, the bevel widgets and the outlined chosen row; Original renders pixel-identical to [363].

**Where:** `feature/365-orb-tight-bevel`

**Choices:**
- The rail's left side shows the status while there is one, and otherwise `N PICTURES · <look>`. The look is the first preset (by name) that the current look matches exactly, else DEFAULT LOOK (the source's, which R restores), else OWN LOOK. The right side shows the folder's last step (`~` for home); the panel's Folder row still shows the whole path. There is no save dot, because Orb has no document.
- Under Tight bevel the status lives only in the rail, so the floating status sheet over the wall is drawn under Original only, as with Z's and Brush designer's status lines.
- Under Tight bevel the keys hint sits in a `ZChannel`, following the spec's "Channel (… hints …)". Under Original it keeps the muted lines.
- The rail text is computed in `Orb::rail_state` / `rail_place` (plus `panel::folder_name`) and tested without a window, so the window and `--screenshot` share it.
- `core/tight-bevel.md` §2's [decided] line said "Gallery and Orb are outside it". With the author's approval of [363] and [365] I rewrote it in place: only Gallery is outside (its move is parked, [364]), and Orb is inside since [363] and [365].

**Files:** `crates/zyme-orb/ui/app.slint`, `crates/zyme-orb/src/{orb,panel,window,shot}.rs`, `crates/zyme-orb/Cargo.toml` (0.9.0), `Cargo.lock`, `apps/orb.md`, `components.md`, `core/tight-bevel.md` (one line)

Headless renders of each look (Qt offscreen, the ignored `the_window_rendered_in_each_look`) were made on the build host but could not be attached from the CLI.

## [363] #628 — Orb: into Slint, its menus in the design system's type and widgets (21 November 2026)
What: Orb is a Zyme window (Slint on Qt through `zyme_app::init`); its wall is drawn by wgpu off-screen and handed to Slint as a picture each frame, its Tab panel is `ZSlider`s, a `ZField` and preset rows, its right-click menu `ZMenu`; the bitmap face is gone.
The off-screen route is clearly slower on the build host (Orb's frame 2.4 ms where it was 0.6–1.8, plus Qt's paint of the picture, about 4–5 ms each time it paints, `apps/orb.md` §6); the author accepted the cost on 21 November 2026, and the reference machine's measurement is still owed.
Where: feature/363-orb-into-slint
Choices:
- The frame is read back on the CPU into two `SharedPixelBuffer`s used in turn and handed over as premultiplied RGBA (opaque), not shared as a wgpu texture: Qt has no wgpu surface, and Slint's texture import exists only on the femtovg-wgpu winit fallback.
- The panel lies over the wall's top-left corner (Tab doesn't resize the wall), as a layout so the window's minimum follows it; every control is a `ZSlider` (a value in a range, which a jog strip doesn't hold), the chosen row a wash under Original and an ink outline under Tight bevel.
- Frames are paced by Slint timers now there's no swapchain: events coalesced into a frame at most every 8 ms, drift a frame every 16 ms; `--bench` reports the frame and frame to frame (which holds Qt's paints), and `--screenshot` is the window taken from Slint (`QT_QPA_PLATFORM=offscreen` with no display).
- Wayfire no longer keeps its own bar on Orb (`zyme_settings::title_bars::KEEP_WAYFIRES`, Settings 0.33.0, `core/title-bar.md`): an `AppWindow` app draws its own, and Orb would otherwise have two.
- `unsafe_code` is denied rather than forbidden, and Slint's generated module is let unwrap, since the generated code allows both for itself.
Files: crates/zyme-orb/ (ui/app.slint, build.rs, src/window.rs, src/gpu.rs, src/panel.rs, src/orb.rs, src/shot.rs, src/bench.rs, src/render.rs, src/mesh.rs, src/look.rs, src/main.rs, src/font.rs removed, docs/orb/index.md, Cargo.toml), Cargo.lock, crates/zyme-settings/src/title_bars.rs, apps/orb.md, components.md, core/title-bar.md


## [358] #611 — Deck: the Plinth at the Coda, as a flat presentation (21 November 2026)

**What:** When the Coda lands, Deck's canvas area gives way to Zyme Draw's Plinth, flat: the finished piece large on a plain ground, C leafing back through the states each commit kept, with Zyme Draw's FINISHED panel beside it (Saved to:, the path, Open output folder, Start a new composition / Enter). Leaving returns to the opening grid of a new composition, as Zyme Draw's restart does.

**Where:** `feature/358-deck-plinth`

**Choices:**
- States are kept as raw 960 px copies (the finished piece's plate 1500 px), not Zyme Draw's full-size JPEGs: `image` has no JPEG encoder enabled here, and that keeps a 20-commit session near 60 MB with no new feature or dependency.
- The ground is the pasteboard, as Deck's grids over the canvas use; the piece is fitted at 1/1.2 of the area, the size Zyme Draw's camera opens on (1.2 × the fit distance). Face on, a box's depth edges are never seen, so there is no border.
- Open output folder runs `zyme-files` on the folder written into (Nodes' way, copied into `main.rs`); a failure is said in the notice rather than swallowed as Zyme Draw's fetch does, as Deck reports Docs failing.
- The Plinth owns the keys while it shows: Enter starts a new composition (Zyme Draw's COMPLETE binding), C (no Ctrl/Alt) leafs, the canvas under it takes no key, pointer or wheel. Not while the export is still being written, as before.
- The thumbnail sits in the panel's scrolling area at a fixed 200 px tall (Zyme Draw's is up to 40vh; a window-relative height made a Slint layout binding loop).

What the 3D carried that the flat view cannot: orbiting the piece as an object (grab to turn), its stretcher-bar edge in the UI grey seen at an angle, scroll to zoom into detail and right-drag to pan, the damped camera's drift, and the lossless master on the face.

**Files:** `crates/zyme-deck/src/studio.rs`, `crates/zyme-deck/src/main.rs`, `crates/zyme-deck/src/tests.rs`, `crates/zyme-deck/ui/app.slint`, `crates/zyme-deck/docs/deck/index.md`, `crates/zyme-deck/Cargo.toml` (0.6.0), `Cargo.lock`, `apps/deck.md`, `components.md`

Offscreen render (`the_plinth_rendered_in_each_look`): the piece on the Plinth with "C: step through earlier states" at the foot and the panel naming `deck-<stamp>.png`'s path, and leafed to "state 1 of 7 · the opening", in Original, Original with the bar, and Tight bevel.

## [357] #610 — Deck: the deck editor, as Zyme Draw's (21 November 2026)

**What.** Zyme Draw's deck editor, ported from `DeckEditor.jsx`. The opening page's Deck editor button opens it. Inside, you build a deck of 12 to 20 cards from the pool, save it to `deck.json`, and use it; Begin session then deals it. The house deck deals exactly as before when nothing is edited.

**Where.** `feature/357-deck-editor`, onto `burn/2026-11-19-tight-bevel`.

**Choices.**
- **Unbuilt cards follow `cardAvailability.js`.** The pool lists all 23 designs. A card Deck hasn't built is treated the way Zyme Draw treats a card its machine can't run: dimmed, tagged "not on this machine", with + disabled. A deck that holds one (only possible by carrying in a saved deck) is turned back to the editor at Begin, with Zyme Draw's notice. Its explanatory note is my own wording: "Not built in Deck yet, so it can't be dealt here." Zyme Draw's default note talks about a missing service, which isn't true here.
- **Storage and choice are Zyme Draw's.**
  - Saved decks go under `decks` in `deck.json`. The whole list is rewritten on every save or delete, and cleaned the way `POST /api/decks` cleans it: at most 50 decks, names cut to 60 characters, at most 9 copies per line.
  - The chosen deck is held only for the run, as in `App.jsx`, so Deck always opens on the house deck.
  - "House deck" is Deck's own 13 built cards, and Use this deck recognises the house deck by its counts, as `sameSpec` does.
- **How a custom deck is dealt.** Begin calls `Session::redeal` with the session's next seed, and only when the chosen spec differs from the session's current one. So:
  - a seed still replays a session with a custom deck;
  - the house path takes exactly the same random draws it took before (a window test checks this);
  - the cap and the floor stay out of `deck`, as in `deck.js`.
- **The room sits over the opening page.** Typed folder text survives a visit to the editor; in Zyme Draw, Setup remounts and loses it. Other details:
  - The count line stays at the top while the pool scrolls, as Zyme Draw's sticky count does.
  - The guide link opens a new Docs page, `deck/editor`.
  - The editor has no keys, so Enter there never triggers Begin.
- **Not ported:**
  - the card zoom when a face is clicked (Deck has no zoom yet);
  - the dashed border of an unavailable card (Slint can't draw dashes, so the card is only dimmed);
  - Zyme Draw's shorter muted "(n)" after a saved deck's name (Deck shows "name (n)" as one line).
  - Version 0.5.0.

**Renders.** These are offscreen Qt renders from `the_editor_rendered_in_each_look`, in Original, Original with the bar, and Tight bevel. I looked at them but couldn't attach them from the CLI. They show:
- **The editor as it opens:** ← back, guide, "Deck editor", the subtitle, "14 of 20 cards · minimum 12", House deck, and the pool. Each card has its face (or its name for unbuilt cards), the description and its stepper; unbuilt cards are dimmed and tagged.
- **Scrolled:** the count line stays at the top over the pool.
- **The whole page:** Searcher, Skim and Delay tagged "deck card", the saved list showing "bright (14)" with Load and Delete, the name field with Save deck, and Use this deck.
- **The opening page after Use:** "bright · 14 cards" with the Deck editor button in the 2 : 1 row.
- **Turned back (Tight bevel):** the Cure notice, "11 of 20 cards · minimum 12 Too few…" with a strong rule, and the emptied cards dimmed.

**Files.** `crates/zyme-deck/`:
- new: `src/editor.rs`, `src/editor/tests.rs`, `docs/deck/editor.md`
- changed: `src/deck.rs` (`spec`, `redeal`), `src/deck/tests.rs`, `src/studio.rs`, `src/main.rs`, `src/opening.rs`, `src/opening/tests.rs`, `src/lib.rs`, `src/tests.rs`, `ui/app.slint`, `docs/deck/index.md`, `docs/deck/opening.md`, `Cargo.toml` (0.5.0)

Outside the crate: `apps/deck.md` §3 and §4, `components.md` (Deck's row), `Cargo.lock` (Deck's version).


## [355] #608 — Modes: Floating and Tiled, tiling on or off, live (21 November 2026)

**What:** Tiled loads Wayfire's `simple-tile` through the generated config, and on a change of mode the follower tiles or floats the open windows over the IPC socket. Settings ▸ Windows & keys gets the Floating / Tiled choice, and Hello's step no longer says the choice is only remembered. Not yet seen in a running session.

**Where:** `feature/355-modes`

**Choices:**
- The open windows are moved through `simple-tile/set-layout` (new `zyme_settings::tiling`), because the plugin can't do it alone. Its `init` tiles nothing already open, and its `fini` leaves tiled windows unable to move. So the follower floats the windows before writing the file that unloads the plugin. It tiles them after writing the file that loads it, waiting up to 5 s for the plugin to answer. The session starting moves nothing.
- The IPC client lives in `zyme-settings` (behind `cfg(unix)`, with a stub elsewhere) next to `Regenerate`, so no new dependency is needed. Its framing repeats the shell's `workspaces.rs`.
- `simple-tile`'s own keys (Super+T, H, L, J, K) are set to `none`, not left empty: wf-config 0.9.0 reads an empty value as invalid and keeps the default. There are no gaps and no animation, and the preview colours are `[move]`'s.
- Super+drag is `[move] activate = <super> BTN_LEFT`, the plugin's default written out, plus `simple-tile`'s `button_move` for a tiled window. That one pair is allowed in the test that no activator is bound twice, which now checks both modes, because each plugin refuses the other's windows. Super+right-drag (`button_resize`) matches `resize`'s default.
- The mode row sits in the WINDOWS section of Windows & keys, above NEW WINDOWS. Restore defaults leaves it alone, as it leaves placement. Versions: `zyme-settings` 0.32.0 and `zyme-session` 0.20.0. Hello's version is unchanged, since only its text changed.

**Files:** `crates/zyme-settings/src/{tiling.rs (new), mode.rs, wayfire.rs, keys.rs, keys_page.rs, lib.rs, tests.rs}`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/docs/settings/index.md`, `crates/zyme-settings/Cargo.toml`, `crates/zyme-session/{wayfire.ini, src/main.rs, Cargo.toml}`, `crates/zyme-hello/src/welcome.rs`, `crates/zyme-hello/docs/hello/index.md`, `apps/settings.md`, `apps/hello.md`, `core/distro.md`, `decisions-log.md`, `components.md`, `Cargo.lock`

## [366] #631 — Desktop: the folder and the Trash in Tight bevel (21 November 2026)

**What:** Under Tight bevel the desktop draws the approved flat 48px folder, Files' launcher and Trash (empty and full), their seams cut through to the wallpaper; Original is unchanged.

**Where:** `fix/366-desktop-icons-tight-bevel`

**Choices:**
- Seams as real holes: `build/gen-icons` writes each source SVG (`ui/icons/desktop/*.svg`, seams `#1A1A1A` as Paper gives them) out again as a mask (`ui/icons/desktop/cut/`: ink white, seams black, in the source's order) and `ZDesktopIcon` draws it as an `Image` coloured the ink. The Pebble `IconLayer` route paints cut-outs in a colour, and the full Trash's seams cut through shapes beneath them, so no polygon booleans were needed (stdlib Python, no new dependencies).
- Asset names `folder`, `folder-files`, `trash`, `trash-full`; the shell picks `folder-<icon>` for a launcher when `ZDesktopIcons.known` has one, else the bare folder.
- Files' launcher composed as a fourth source SVG: the folder plus `apps/files.svg`'s three paths in a `<g>` at the given transform, the first and last paths (the back ring and the front pebble) as seams, the middle (the ground halo) as ink.
- Under Tight bevel the launcher's 20px Pebble icon in a hairline folder ([354]) is replaced by `folder-files`; Original keeps its `Fi` glyph and hairline drawings.
- `ui_tests::the_shell_rendered` gains a `desktop` shot (launcher, Trash empty and full, a folder, a selected folder, on a blue wallpaper) in both looks. Versions: zyme-shell 0.29.0, zyme-app 0.42.0 (new `ZDesktopIcon`).

**Files:** `build/gen-icons`, `crates/zyme-app/ui/icons/desktop/{folder,folder-files,trash,trash-full}.svg`, `crates/zyme-app/ui/icons/desktop/cut/*.svg` (generated), `crates/zyme-app/ui/icons.slint` (generated), `crates/zyme-app/Cargo.toml`, `crates/zyme-shell/ui/desktop-icons.slint`, `crates/zyme-shell/src/ui_tests.rs`, `crates/zyme-shell/src/desktop.rs` (a comment), `crates/zyme-shell/Cargo.toml`, `Cargo.lock`, `core/shell.md`, `components.md`


## [361] #626 — Session: a launch key for every app but Hello (21 November 2026)

**What:** every app in the start menu but Hello now has a Super+letter launch key in the session's base `[command]` (`zyme-session` 0.19.0), each a row in Settings ▸ Windows & keys that changes like Files', Terminal's and Z's (`zyme-settings` 0.31.0). A test over the generated config holds every activator to one bind.

**Where:** `fix/361-launch-keys`

**Choices:**
- The issue's table as written: no letter clashed with a session bind or with a default of any Wayfire plugin the base loads (`wm-actions`, `move`, `resize` and the rest bind no Super+letter; `grid`'s and `vswitch`'s defaults are already blanked), so no letter changed. Super+B Brush Designer, D Deck, G Gallery, H Docs, I Impress, L Look, M Matte, N Nodes, O Orb, P Promise, S Settings, V Viz, W Write, X Shotgun; E, T, Z unchanged.
- The fourteen new rows sit right after Open Z, in alphabetical order by app name, so the three existing rows keep their places.
- Row names follow the start menu's (`Open Brush Designer`, as its `.desktop` Name), ids and Wayfire keys the crate's slug (`brush_designer`, `binding_brush_designer`); each command is the binary its `.desktop` Exec names, no arguments.
- A second test walks every `crates/*/zyme-*.desktop` with `X-Zyme-Glyph` (what the start menu offers) and fails if one but Hello lacks a launch bind, so a new app can't ship without a key.
- Tests that moved binds onto letters now taken (Super+S for the start menu, Super+W for Close window's second key) use free ones (Super+A, Super+C); [360]'s "start_second is written nowhere" check counts Super+S once, as Settings'.

**Files:** `crates/zyme-session/wayfire.ini`, `crates/zyme-session/Cargo.toml`, `crates/zyme-settings/src/keys.rs`, `crates/zyme-settings/src/keys_page.rs`, `crates/zyme-settings/src/tests.rs`, `crates/zyme-settings/ui/app.slint`, `crates/zyme-settings/Cargo.toml`, `crates/zyme-settings/docs/settings/index.md`, `core/distro.md`, `apps/settings.md`, `components.md`, `Cargo.lock`


## [323] #564 — Orb: auto-orbit, the wall drifting on its own at a speed set in the panel (21 November 2026)

**What:** An eighth control, `orbit` (0–200 px/s, 0 off and the default), sets the wall drifting under the lens the way it was last dragged or scrolled; O toggles it, keeping the speed. The pointer holds it; at 0 the loop sleeps as before.

**Where:** `feature/323-orb-auto-orbit`

**Choices:**
- Speed is in logical pixels a second (× the window's scale factor), so a HiDPI window drifts as fast to the eye; the panel shows the bare number (no room for a unit by the bar).
- O works with the panel open or closed (a letter while a name or path is typed); off remembers the speed O turned off, on with none starts at 20.
- The direction is the whole drag's, from where the press began to where it was let go, not its last few pixels, which wobble as a hand stops; a scroll's own direction otherwise.
- The step is held to 50 ms and is 0 on the first frame after a pause; no next frame is asked for while the surface gives no texture (a hidden window), so it never spins or jumps.
- Held only by a press on the wall, a bar being dragged or the menu open (a press elsewhere in the panel doesn't hold it), as the spec lists.

**Files:** `crates/zyme-orb/src/look.rs`, `src/orb.rs`, `src/window.rs`, `src/panel.rs`, `src/main.rs`, `crates/zyme-orb/docs/orb/index.md`, `crates/zyme-orb/Cargo.toml` (0.7.0), `Cargo.lock`, `apps/orb.md`, `components.md`

## [362] #627 — Orb: the space between cells is black; the Ground controls go (21 November 2026)

**What:** Reverts [345]: the ground between and beyond Orb's cells is black in every theme and both looks; the panel's hue, sat and light rows, `--set ground-*` and the theme following go. An `orb.json` carrying `ground-*` values loads, and the next save drops them.

**Where:** `fix/362-orb-black-ground`

**Choices:**
- Done as a `git revert` of [345] (ed0fae6) and its [354] test follow-up (2a951b1), so the render, shader and window code are byte for byte what they were before [345], and a default `--screenshot` frame with them.
- `src/theme.rs` is gone (nothing else in Orb read the theme), and with it Orb's `zyme-settings` dependency; `Cargo.lock` loses that line. Nothing in `crates/zyme-settings` was added for [345], so nothing there changes.
- Old `ground-*` keys need no migration: `Look::from_json` reads only the seven controls, and `keep_look` and the presets' store write whole objects, so the keys go on the next save. A test holds this.
- Version 0.6.0 (not back to 0.4.0), so apt sees it as newer than [345]'s 0.5.0.
- The "why" (black reads as depth and scale) is a new bullet in `apps/orb.md` and two sentences in `docs/orb/index.md` under Moving; the controls table simply lost its Hue/Sat/Light row and "The ground" section.

**Files:** `crates/zyme-orb/{Cargo.toml, docs/orb/index.md, src/cells.wgsl, src/look.rs, src/main.rs, src/mesh.rs, src/orb.rs, src/panel.rs, src/render.rs, src/window.rs}`, `crates/zyme-orb/src/theme.rs` (removed), `Cargo.lock`, `apps/orb.md`, `components.md`


## [360] #625 — Session: Super+Space is the start menu's only key, in every mode (21 November 2026)

What: the base binds the start menu to `<super> KEY_SPACE` alone; Ctrl+Space and the lone Super tap are gone, and Super does nothing on its own in Floating or Tiled. Reverses [decided] [216] (#363) and the Ctrl+Space default; `decisions-log.md` records the ruling and amends [355] (#608): a mode doesn't set the start menu's key.

Where: `fix/360-super-space-start-menu`

Choices:
- Settings' second start-menu row (`start_second`) goes entirely, and so does `Combo`'s modifier-alone form (an empty key, `<super>`): it existed only for the lone tap, and nothing else could make one. `Combo::parse("<super>")` is now `None`; the capture still waits on a modifier for its key.
- An older `settings.json`: a saved `start` (Ctrl+Space or any other) stays the person's choice; a saved `start_second` is no bind now and is written nowhere. One with nothing saved gets Super+Space. A test holds both.
- Ctrl+Space is no longer the session's own, so the page now warns of it like any bare Ctrl key; Ctrl+Q stays the one exception.
- Hello's mode step says "In either, Super+Space opens the start menu." in its body, and the two choices drop their key hints, so neither mode names a key.
- Versions: `zyme-settings` 0.30.0 and `zyme-session` 0.18.0 (behaviour changed); `zyme-hello` and `zyme-shell` keep theirs (a line of text and comments only). Dated history (`decisions-log.md`'s older entries, `core/distro.md`'s 13 October test note) keeps the keys it tested then.

Files:
- `crates/zyme-session/wayfire.ini`, `crates/zyme-session/Cargo.toml`
- `crates/zyme-settings/src/keys.rs`, `src/keys_page.rs`, `src/mode.rs`, `src/tests.rs`, `ui/app.slint`, `docs/settings/index.md`, `Cargo.toml`
- `crates/zyme-hello/src/welcome.rs`, `docs/hello/index.md`
- `crates/zyme-shell/src/main.rs`, `ui/start-menu.slint`, `docs/shell/start-menu.md`
- `core/shell.md`, `core/distro.md`, `apps/settings.md`, `apps/hello.md`, `components.md`, `decisions-log.md`, `Cargo.lock` (the two version lines), `vm/README.md` (the live session's start key)


## [356] #609 — Deck: the opening page and Setup, as Zyme Draw's (21 November 2026)

**What.** Deck now opens on Zyme Draw's Setup page: input and output folders (checked with `validateFolder`'s rules and words, written to Deck's `io.json` entry only when both pass), card face sets, the deck line and Begin session (Enter too). "← setup" in the panel goes back to it from anywhere in a session, and from a finished piece.

**Where.** `feature/356-deck-opening-page`, onto `burn/2026-11-19-tight-bevel`.

**Choices.**
- **One page, not a start page with Setup behind it.** In Zyme Draw, `App.jsx` opens straight on `Setup.jsx` (after the ML step), so that page is the opening page. "← setup" abandons with no confirm, as Zyme Draw's does. Start a new composition stays at the end, also as Zyme Draw has it.
- **Where Deck departs, and why.**
  - Zyme Draw lets the input folder be an http(s) URL (`image-source.js`). Deck can't do that yet: `zyme_io::Draw` reads only local folders, and a remote one needs a draw in `zyme-io` and a `ureq` dependency, both outside this issue. Deck refuses a URL with Zyme Draw's own words for a local-only folder.
  - The guide sheet opens Docs at the new `deck/opening` page, and its link says "How Deck works", since the app is named Deck.
  - The page's ZYME mark is the card back's.
  - There's no "Checking…" step: the check runs on the spot.
  - The ML row and `MlSetup.jsx` are left out, because Deck downloads nothing first.
  - The Foundry door and the deck editor's button are left out until [357] and [359].
  - The pull server isn't on the page: Zyme Draw's Setup has none, and Deck draws only from a folder.
- **Card faces are stored in Deck's settings file.** The folder and the active set go under `faces` in `deck.json` (Zyme Draw kept the set in `localStorage`). A set's faces are worn in the order `cardArtSources` walks them: the set's copy face, its first face, then the built-in faces. The Active set select is a button that opens a `ZMenu`.
- **How paths are read.** A relative path is taken from Home (Zyme Draw resolved it from its server's working directory). "Writable" is checked by writing a probe file and deleting it, since Rust has no `access(W_OK)`.
- **The version is now 0.4.0**, because Deck's behaviour on start changed.

**Renders.** These are offscreen Qt renders from `the_opening_rendered_in_each_look`, in Original, Original with the bar, and Tight bevel. I looked at them but couldn't attach them from the CLI. They show:
- **The opening page:** the ZYME mark, CHOOSE YOUR FOLDERS, the guide link, the three folder fields with Browse…, the deck line "House deck · 13 cards", Begin session and the footnote.
- **Setup:** a card faces folder taken, "charcoal (1)" chosen as the active set, and "Folder does not exist." under an output folder that Begin refused.

**Files.** `crates/zyme-deck/` (`src/opening.rs` and `src/opening/tests.rs` new; `studio.rs`, `main.rs`, `faces.rs`, `lib.rs`, `tests.rs`, `ui/app.slint`, `docs/deck/opening.md` new, `docs/deck/index.md`, `Cargo.toml` 0.4.0), `apps/deck.md` §3 and §4, `components.md` (Deck's row), `Cargo.lock` (Deck's version).

## [354] #607 — Look: a switch between Original and Tight bevel, so the branch can merge to master (20 November 2026)

**What.** One setting, `theme.look` (`"original"` or `"tight-bevel"`, absent Original), chosen in Settings ▸ Background & Themes (APPEARANCE, above the theme); with nothing stored every app and the shell draw exactly as `master` does, and Tight bevel is everything [335]–[353] built, icons included. Open apps and the shell follow a change at once; only whether a window is frameless waits for it to reopen.

**Where.** `feature/354-look-switch`, onto `burn/2026-11-19-tight-bevel`.

**Why this structure.** The look is a property of `zyme-app`'s `Theme` global (`Theme.look`, `Theme.bevel`), and every measure and shade the two looks disagree on is read from it inside `zyme-app` (`Theme.corner`, `Theme.edge`, the sheets' shadow, `TitleBar.height`/`button`, the canvas well) or the shell's `Metrics`, so apps keep using `AppWindow` and the shared controls and never name a look. Where a component's structure differs (the frame, the tool key's tile, a slider's track, the shell's bars, taskbar and start menu) it branches on `Theme.bevel` inside, its Original side being master's markup. Slint gives each window its own copy of a global that only the app's generated code can name, so `zyme-app` tells `AppWindow` through a second hidden touch area (as the title bar's switch already does) and `AppWindow` hands it to its `Theme`; `theme::follow`, which every app already calls, reads and follows the setting, so no app gained a line. Only appearance is gated: behaviour fixes from this run hold in both looks ([346]'s inspector width, [347], and [351]'s reveal, which the start menu now shares through one `ListScroll`). App crates branch only where they fill the status rail (Z's and Brush designer's status line, Files' bottom bar) or size their tool column (Z, Promise). Proved by offscreen renders of Z (and its keys sheet), Files, Settings, Terminal, Brush designer, Promise, Hello and the shell, against renders from `master`: pixel-identical at rest but for Settings' new row (after arrow keys the Original start menu now keeps the picked row in view, where master scrolled it away).

**Choices.**
- The setting sits in the `theme` area as `look` (`zyme_settings::theme::Look`, mirrored by `zyme_app::look::Look`), written only once chosen; the Slint enum is `ThemeLook`, as Look and Viz already name a `Look`.
- OWN TITLE BARS keeps one switch whose default is the look's: off under Original (master's), on under Tight bevel (whose frame is the bar); the session's base `wayfire.ini` is master's again (`ignore_views = none`) and the generated config writes the line whenever the switch is on.
- Settings' row is named APPEARANCE (the logo's own LOOK row is further down), a pair of buttons with one line under it: "Open windows change at once. Their title bars change when they're opened again." It pushes the logo's LOOK row and the recent pictures past the page's foot at 760 × 460; the reach test now checks those after a scroll.
- `ZToolKey` draws master's 56px tool tile under Original (the key large, the name under it), so Z and Promise only switch their column's width; Files keeps master's `status` for its bottom bar and gets a separate `rail-status` (with the free space) for the rail.
- `assert_fits_at_minimum` now checks every window in both looks, bar off and on; each app has an ignored `the_window_rendered_in_each_look` render (`zyme_app::testing::render_each_look`, `ZYME_LOOK_SHOT`), and tests the branch rewrote for Tight bevel's sizes run in both looks.

**Files.** `crates/zyme-app` (`src/look.rs`, `theme.rs`, `title_bar.rs`, `testing.rs`, `ui/theme.slint`, `ui/controls.slint`, `ui/canvas.slint`), `crates/zyme-settings` (`theme.rs`, `title_bars.rs`, `wayfire.rs`, `background_page.rs`, `ui/app.slint`, tests, docs page), `crates/zyme-shell` (`ui/*.slint`, `src/main.rs`, `panels.rs`, `wallpaper.rs`, `ui_tests.rs`, docs pages), `crates/zyme-session/wayfire.ini`, Z, Promise, Files and Brush designer (`ui/app.slint`, tests), Terminal's and Hello's tests (the render), `core/tight-bevel.md`, `core/title-bar.md`, `core/shell.md`, `apps/settings.md`, `decisions-log.md`, `components.md`, `Cargo.lock`.

## [345] #598 — Orb: the space between cells takes the theme's colour, with a picker (20 November 2026)

**What:** The space between and around Orb's cells is the theme's ground (read through `zyme-settings`' library, followed while open) unless the look chooses a colour: the Tab panel gains hue, sat and light bars with a swatch, kept in `look` and in presets; an old look loads as the theme's.

**Where:** `fix/345-orb-ground-colour`

**Choices:**
- The cells' alpha now holds their share of each pixel (added, like the colour) and a ground pass adds the ground by one minus that, so two edges in a pixel still sum with no seam and a black ground leaves the default frame byte for byte as it was (checked on three frames).
- The three bars are three `Control`s named `ground-hue`, `ground-sat`, `ground-light` (so `--set` takes them), shown as hue 0-360, sat and light 0-100, whole numbers; while following the theme they show its colour dimmed and the hue row reads THEME, and the first move starts from the theme's colour.
- Back to the theme: R, and Delete with a ground bar chosen; all three keys are saved only for a ground of its own, and a missing or garbled one loads as the theme.
- `src/theme.rs` follows `settings.json` with `zyme_settings::Follow` on a thread (one `stat` every 500 ms), as Folder is followed; `--bench` and `--screenshot` don't read it (black).
- `--set ground-light=40` alone starts the ground from a dark grey with the others at 0; the panel's own bars start from the theme.

**Files:** `crates/zyme-orb/` (`src/theme.rs` new; `look.rs`, `orb.rs`, `panel.rs`, `render.rs`, `mesh.rs`, `cells.wgsl`, `window.rs`, `main.rs`, `Cargo.toml` 0.5.0, `docs/orb/index.md`), `apps/orb.md`, `components.md` (Orb's row), `Cargo.lock` (Orb's version and its `zyme-settings` dependency).

## [352] #605 — Shell: the start menu, top bar and taskbar in Tight bevel (20 November 2026)

**What:** The shell takes the approved "04 Shell" board: a 28px metal top bar with channel-held workspaces and clock, a 40px taskbar whose start key (the logo's new vector) and cells are raised keys, and a 380px start menu in a window's frame with a search channel, outlined picks and Sleep, Restart and Power off as keys in its foot. Every window's corner mark is now the same logo path at 1.75×.

**Where:** `feature/352-shell-tight-bevel`, into `burn/2026-11-19-tight-bevel`

**Choices:**
- Every measure lives in the shell's `Metrics` (`ui/theme.slint`) and every shade is `Theme`'s, so [354]'s switch of look changes one global. `zyme-app`'s private raised key is exported as `ZKey` (with a `radius` for the workspace cells' 2px), so the shell builds keys from the shared part rather than its own copy. No new Theme shade was needed.
- The logo is a third group in `build/gen-icons` (`ui/icons/logo.svg`, the icon `logo`), so `ZIcon` draws it in any ink. `corner-mark.slint` keeps its own copy of the path, since it can't import the icons (they import `Theme`, which imports it). A test in `zyme_app::icons` checks the copy matches `logo.svg`.
- Sleep is kept as a third foot key (Sleep, Restart, Power off), although the board shows only Restart and Power off, so [200]'s Sleep still works. Down past the last app moves the pick onto the keys, with the row's ink outline, so Restart and Power off are the last two stops. Enter presses the picked key. The keyboard's pick in the foot is its own index, so typing a query that matches nothing and pressing Enter never reaches Sleep.
- The bars' transparency now applies to the metal: each gradient stop is drawn at the bars' opacity, over the frost strip when there is one. Channels, keys, edges, rules and text stay solid, and faded marks are mixed into the solid shade under them.
- Readings of the board: "flat metal" taken as the frame's full gradient. Rows sit 8px in from the body with 8px of padding inside. Hovering a bare pin also brings its icon up to ink. The menu has the menus' drop shadow, stops 4px short of the top bar, and now keeps presses on its frame and padding (before, they fell through and closed it). Versions: zyme-app 0.40.0, zyme-shell 0.27.0.

**Files:** `crates/zyme-shell/ui/{theme,bar,bar-ground,taskbar,start-menu,desktop,panels}.slint`, `crates/zyme-shell/src/ui_tests.rs`, `crates/zyme-shell/docs/shell/{taskbar,start-menu,workspaces}.md`, `crates/zyme-app/ui/{controls,corner-mark,icons}.slint`, `crates/zyme-app/ui/icons/logo.svg`, `crates/zyme-app/src/{icons,testing}.rs`, `build/gen-icons`, `core/tight-bevel.md`, `core/shell.md`, `core/title-bar.md`, `components.md`, the two `Cargo.toml`s and `Cargo.lock`.

## [347] #600 — Gallery: its input folder is set in Settings ▸ Gallery (20 November 2026)

**What:** Settings ▸ Gallery gains a Pictures folder field above Quality: a typed path (`~` understood) applied on Enter and on losing focus, as the Pull server's is. It writes Gallery's `io.json` input through `zyme-io`; a path that isn't a readable folder is refused with a status line and nothing is written. Nothing changes in `zyme-gallery`, which follows `io.json`.

**Where:** `fix/347-gallery-folder-in-settings`

**Choices:**
- Written with `Config::change` rather than `Watch::set`, which refuses an app with no entry: if Gallery has never run, the entry is made with an input and no output, as Gallery's own first run makes it.
- Empty text unlinks the input (the entry stays, the room is empty), matching "an unlinked input shows as empty"; the placeholder names `~/Zyme`.
- A relative path is refused ("Type the whole path, starting with / or ~"); a good path is stored absolute, trailing slash dropped, and the field then shows it expanded.
- The field is read when Settings opens, not while open, as the Pull server's is. No Reset or Test buttons.
- Settings 0.27.0 to 0.28.0, with `Cargo.lock` and `components.md` to match.

**Files:** `crates/zyme-settings/src/gallery_page.rs`, `ui/app.slint`, `src/tests.rs`, `Cargo.toml`, `docs/settings/index.md`; `crates/zyme-gallery/docs/gallery/index.md`; `apps/settings.md`, `apps/gallery.md`; `components.md`; `Cargo.lock`.


## [344] #597 — Orb: choose the folder from the Tab panel (20 November 2026)

**What:** The Tab panel has a Folder row (after the controls, before the presets) showing the folder in use; Enter or a click types a path as a preset is named, Enter takes it, Esc leaves it. A taken folder replaces the wall at once and is written as Orb's input in `io.json`; Orb follows `io.json` from then on, even if it began on a command-line folder. A bad path is refused on the row and the folder stays.

**Where:** `fix/344-orb-folder-row`

**Choices:**
- Typing starts empty (as a preset's name does), keeps both cases, and accepts what the face can draw; a path must be absolute or begin `~`, so a relative one is never kept in io.json. A refused path stays in the row to be mended, the row reading NOT A READABLE FOLDER until the next key.
- The row shows the folder with `~`, cut from the left with `...`, drawn a font pixel smaller than the labels (about 39 characters fit).
- The choice goes to the folder thread over a channel (`Source::choose`), which writes io.json and switches at once; if io.json can't be written the folder shows for that run and the status line says so.
- The face gained `~ _ + = @ # '`, so preset names may use them too; the old test that `_` was untypeable now uses `{`.
- Orb 0.3.0 to 0.4.0; the Folder row sits after the controls, so [345]'s Ground colour control joins `Control::ALL` and the row indices follow from `FOLDER_ROW` and `PRESETS_AT`.

**Files:** `crates/zyme-orb/src/{folder,font,main,orb,panel,shot,window}.rs`, `crates/zyme-orb/docs/orb/index.md`, `crates/zyme-orb/Cargo.toml`, `Cargo.lock` (Orb's line), `apps/orb.md`, `components.md` (Orb's row)

## [353] #606 — Icons: a Pebble icon for Deck, and the icon generator (20 November 2026)

**What:** Deck gets its approved Pebble icon (three fanned cards, a pip on the front one) in `icons::APPS`, `icons.slint` and its `.desktop` file. `icons.slint` now comes from `build/gen-icons`, which reproduces the old file byte for byte for the 26 existing icons.

**Where:** `fix/353-deck-icon`

**Choices:**
- The generator is `build/gen-icons` (Python 3 stdlib; `--check` says if `icons.slint` is stale). A transform on a `<g>` is baked into the path points, and a path both filled and stroked becomes two layers (fill, then stroke), as Slint's `Path` takes neither.
- `deck.svg` is the approved drawing with its colours put in the set's convention (`#E9E9E3` to `currentColor`, ground paths tagged `class="ground"`); geometry and transforms are as approved. The icons test skips the `d` check for a transformed SVG.
- Deck sits after Terminal in `APPS`; versions: zyme-app 0.39.1, zyme-deck 0.3.1 (its `.desktop` changed).
- Outside the footprint: two tests that asserted Deck has no icon (`zyme-io` `installed.rs`, `zyme-shell` `apps.rs`) now expect `deck`; `core/shell.md` says 18 apps.

**Files:** `build/gen-icons`, `crates/zyme-app/ui/icons/apps/deck.svg`, `crates/zyme-app/ui/icons.slint`, `crates/zyme-app/src/icons.rs`, `crates/zyme-deck/zyme-deck.desktop`, `crates/zyme-io/src/installed.rs`, `crates/zyme-shell/src/apps.rs`, `core/tight-bevel.md`, `core/shell.md`, `components.md`, the two `Cargo.toml`s and `Cargo.lock`.


## [346] #599 — Files: the info panel's contents stay inside the panel (20 November 2026)

**What.** The inspector's scrolling part took its width from its widest content, so one long unbroken word (XMP's base64 thumbnail) widened the whole column past the panel: the picture, name, tag field, lineage and metadata were all cut at the right with no margin. The viewport is now the panel's width, and the metadata wraps by character.

**Where.** `fix/346-files-info-panel`

**Choices.**
- Fixed in `Inspector` itself (`content-width: scroller.width`, the layout `width: scroller.width`), not in `zyme-app`'s controls, which are not the cause.
- Raw metadata values wrap by character (`char-wrap`), not elide: they are read and copied, and nothing is lost.
- Names and URLs keep their existing elide; with the width held they now end in an ellipsis. No new hover tips (the panel has none).
- The test measures elements on the testing backend; the render (`the_inspector_rendered`, `#[ignore]`, Qt offscreen, `ZYME_FILES_SHOT=<prefix>`) is a by-hand check, as Files has no `--screenshot`.
- Files 0.32.0 to 0.32.1.

**Files.** `crates/zyme-files/ui/app.slint`, `crates/zyme-files/src/tests.rs`, `crates/zyme-files/Cargo.toml`, `Cargo.lock`, `apps/files.md`, `components.md`


## [343] #596 — Orb: follows its folder while open, new pictures arrive by themselves (20 November 2026)

**What:** Orb now watches its folder by Gallery's method (polled on a thread, a new picture joins once it has held still, a removed one leaves at once) and follows an `io.json` rewire unless started on a named folder. The window swaps the list in place: the view stays, made layers follow their pictures, the loader restarts on the new list.

**Where:** `feature/343-orb-follows-folder`, into `burn/2026-11-19-tight-bevel`.

**Choices:**
- New `src/folder.rs` (`Source`, `watch`, `remap`); the folder listing and `join` moved there from `pictures.rs`. `Source::look(now)` takes the time, so the tests step a clock instead of sleeping; `Source::switch(folder)` is the hook for [344]'s "show this folder now".
- Looks every 250 ms and waits for 500 ms still (Gallery: 100 / 400), as Orb is for folders of thousands where each look stats every file; io.json every 500 ms, as Gallery. A `.zyme` piece's stamp is its manifest's.
- The watcher sends the whole new list; on a change the window remaps layers, failed pictures and the orb's menu/press by path (`folder::remap`), drops arrived-but-unsent layers and starts a fresh loader, rather than teaching the loader to swap lists.
- A rewire says "showing NAME"; a folder going empty says "no pictures in NAME". A picture rewritten under the same name keeps its old layer (not asked for; noted in `apps/orb.md`). `--bench` and `--screenshot` don't follow.
- Version 0.2.0 → 0.3.0 (behaviour change), with Orb's `components.md` row, `Cargo.lock`'s line and `docs/orb/index.md`.

**Files:** `crates/zyme-orb/src/folder.rs`, `src/window.rs`, `src/orb.rs`, `src/mesh.rs`, `src/pictures.rs`, `src/main.rs`, `crates/zyme-orb/Cargo.toml`, `crates/zyme-orb/docs/orb/index.md`, `Cargo.lock`, `apps/orb.md`, `components.md`

## [351] #604 — Start menu: the Down arrow keeps the selected row in view (20 November 2026)

**What:** The start menu's reveal-on-select read a copied `list-height` that stayed 0 on the session's menu surface, so the first Down scrolled the row up under the search field. The list now reveals from its own height; a test walks 30 rows down and back up at several heights and asserts the picked row is whole in view at every step.

**Where:** `fix/351-start-menu-selection-in-view`, into `burn/2026-11-19-tight-bevel`.

**Choices:**
- Master has the fault too, by reading the code (the scroll logic there is identical; the branch only adds icons). Fixed on the integration branch as instructed, not on master.
- Moved the arithmetic into `ListScroll.reveal(first, y, h)`, which reads the list's own `height` and `content-y`, and dropped the `shown-height`/`list-height` copy. Row height still comes from `Theme.control`, and the reveal uses the row's own drawn y/h.
- The test is a Slint UI test (`ui_tests.rs`) on `MenuPanel`, with and without icons, at 300/333/417px; the old `Desktop` test now asserts every step too. The Desktop shape passed before the fix, so only the surface test reproduced it.
- Bumped `zyme-shell` to 0.26.1 with its four `components.md` rows and Cargo.lock; `core/shell.md` rewritten in place.
- Not changed: wrapping (the menu doesn't wrap), Home/End (not bound in the menu).

**Files:** `crates/zyme-shell/ui/start-menu.slint`, `crates/zyme-shell/src/ui_tests.rs`, `crates/zyme-shell/Cargo.toml`, `Cargo.lock`, `components.md`, `core/shell.md`


## [350] #603 — App: the whole corner around the resize grip drags to resize (20 November 2026)

**What:** The bottom-right resize area is now an 18 × 18px square from the window's outer corner (the grip, the rail's height and the frame), with the diagonal cursor, above the rail's content. Before, only the 4px margin's L (12px along each edge) took the press, so the dots themselves did nothing.

**Where:** `fix/350-resize-corner`

**Choices:**
- The square is in `title_bar::edges` (Rust, tested) and as one more touch area for the cursor, named `GRIP_AREA` / `TitleBar.grip-area`; it checks first, so it wins over the margin Ls and returns right + bottom.
- `grip-gap` went from 6px to 7px so the channel, and with it the rail text, ends exactly at the square's edge (18px); the dots did not move, the channel is 1px shorter.
- No version bump: a small fix, no API change.
- A test reads `theme.slint` to hold that the square is at least the rail's height and that frame + grip + gap reaches it. An old margin test point that now falls in the square moved to the top left.
- Not tested with a real drag (no compositor here); headless tests and clippy only.

**Files:** `crates/zyme-app/src/title_bar.rs`, `crates/zyme-app/ui/theme.slint`, `core/title-bar.md`, `core/tight-bevel.md`


## [342] #595 — Orb: resizing the window keeps every cell's picture whole (20 November 2026)

**What:** Each frame now takes the view's size from the surface texture it draws into. The cells are placed in that texture's pixels, so a texture still at the old size under a view at the new one drew each picture from the wrong place in it: slivers on black. This is my reading of the symptom, since the window could not be dragged here; it is not reproduced.
**Where:** `fix/342-orb-resize`
**Choices:**
- The fault is in `window.rs`/`gpu.rs`, which need a device, so there is no unit test. `apps/orb.md`'s untested list says so. The CPU side was checked by rendering after a resize from 1280x720 to several sizes and aspects, which matches a fresh frame.
- Added `--screenshot ... --size WxH` (default 1920x1080, so default output is byte-identical) to make that check possible.
- No version bump: it would touch `Cargo.lock`, outside this issue's footprint.
**Files:** `crates/zyme-orb/src/{window,gpu,shot,main}.rs`, `apps/orb.md`

## [349] #602 — Branch: bring master's fixes into the Tight bevel branch (20 November 2026)

**What:** A real merge of `master` (Hello's welcome, [341], #591) into `burn/2026-11-19-tight-bevel`, conflicts resolved keeping both sides. Hello builds and passes its tests against the branch's `zyme-app` with no change.

**Where:** burn/2026-11-19-tight-bevel via PR #613

**Choices:**
- **WORKLOG.md:** master's [341] entry on top, then the branch's [339]–[334], by [NN] descending; no new entry.
- **components.md:** the four shell rows keep the branch's 0.26.0; File browser takes master's `--show-pull` sentence; Settings keeps the branch's title-bar wording (on by default since [335]) and gains master's `mode` area and `--page ID`. Files 0.32.0 and Settings 0.27.0 match `Cargo.toml` (both sides had made the same bump on their own); no version bumped here.
- **decisions-log.md:** both 19 November entries kept, the Tight bevel one first, as the branch had it.
- **The guard failure on #594 is its PR body, not a file:** `guard.py` takes the body's first `Closes #N` (#579) and requires the top WORKLOG.md entry to mention it; the top entry was [339] #584 (and after this merge is [341] #589). Left for the author or orchestrator: #594's body must name first an issue the top WORKLOG entry mentions.

**Files:** WORKLOG.md, components.md, decisions-log.md (conflict resolution only; everything else came in from master by the merge)

## [341] #589 — Hello: the first-boot welcome, with theme, mode, network and a tutorial slot (20 November 2026)

**What:** Hello opens once per home as a welcome: the theme, Floating or Tiled mode, a button to Settings ▸ Network, then Files with Pull marked for the first pull, and a slot for a tour; then the "this machine" page as before. The session starts `zyme-hello --welcome` at every login. Hello 0.7.0 → 0.8.0, Settings 0.26.0 → 0.27.0 (`--page`, the `mode` area), Files 0.31.0 → 0.32.0 (`--show-pull`). **Not seen in a booted session.**

**Where:** feature/341-hello-welcome

**Choices:**
- **First boot is once per home folder,** kept as `settings.json`'s `"hello": {"welcomed": true}`, written when the welcome ends (finish, skip, or the window closed on it). The live ISO starts each boot with a fresh home, so it is welcomed every boot, which suits a machine a new person just sat down at. `--welcome` in a home already welcomed exits before reading the hardware; plain `zyme-hello` still prints the GPUs, so the smoke test is untouched.
- **Pull is shown by Files marking its own button,** `zyme-files --show-pull` (on `~/Zyme`, the inspector shown, PULL's heading, a "Start here" line and a ring around the button in the alarm hue until a pull starts), not a picture on Hello's page: the person lands on the real button, and nothing goes stale when Files' inspector changes.
- **The mode is stored and read by nothing:** `zyme_settings::mode`, `{"preset": "tiled"}`, absent Floating. [340] settles what a mode sets; the step says the choice is only remembered for now, and `zyme_settings::wayfire` is where it will be read.
- **The theme step offers Grey and Research blue only,** written as Settings writes them; Custom and pictures are left to Settings, which the step names. The tour step is words alone, with nothing built behind it.
- **The steps live in `welcome::Welcome`, with no Slint in it:** a plain list of steps, each a `View` the window draws the same way (title, lines, choices, one button that starts another app), so the order, the writes and the launches are tested without a window. Hello links `zyme-settings`'s library, as `zyme-session` and Files do.

**Files:**
- `crates/zyme-hello/src/{welcome.rs, main.rs, tests.rs}`, `ui/hello.slint`, `docs/hello/index.md`, `Cargo.toml` (0.8.0; zyme-settings, serde, serde_json)
- `crates/zyme-settings/src/{mode.rs, lib.rs, main.rs, tests.rs}`, `Cargo.toml` (0.27.0)
- `crates/zyme-files/src/{main.rs, run.rs, inspector.rs}`, `ui/app.slint`, `Cargo.toml` (0.32.0)
- `crates/zyme-session/wayfire.ini` (`[autostart] welcome`)
- `apps/hello.md`, `apps/settings.md`, `apps/files.md`, `components.md`, `Cargo.lock`

## [339] #584 — Build: an ISO built off master carries its branch in its name (20 November 2026)

**What** `zbuild iso` names an ISO built off `master` `dist/zyme-os-DATE-ARCH-<slug>.iso`, the slug from the branch's last path segment; `master` keeps the plain name. `zbuild iso-name` prints the path without building.

**Where** `fix/339-iso-branch-name`

**Choices**
- Slug rule: last path segment, leading `YYYY-MM-DD-` dropped, lower-cased, non `[a-z0-9-]` to `-`, repeats collapsed, ends trimmed; `burn/2026-11-19-tight-bevel` gives `tight-bevel`. Detached HEAD or an empty slug gives the plain name.
- `ZISO_SLUG=name` overrides the branch (sanitised the same way); an empty value forces the plain name.
- `vm/zvm`'s newest-ISO filter excluded arm64 with `-arm64\.iso$`, which a slugged arm64 name would escape; it is now `-arm64[-.]`. `prune`'s `dist/*.iso` glob already matches slugged names.
- `zvm`'s newest pick sorts by name, so on one date the plain ISO sorts after a slugged one and wins; pass the path to boot the slugged one.

**Files** `build/zbuild`, `core/distro.md`, `vm/zvm` (outside the stated footprint)




## [338] #583 — Icons: the Pebble set as assets, in the shell and in Z's and Promise's tool bars (20 November 2026)

**What:** The 26 Pebble SVGs are in `zyme-app` (`ui/icons/`) and drawn in two theme colours by the new `ZIcon` (`@zyme/icons.slint`). The 17 apps name theirs with `X-Zyme-Icon`, and the shell draws it at 20px in the start menu, the taskbar and the Files launcher, with the glyph as the fallback. Z's and Promise's tools are 24 × 22 tool keys (`ZToolKey`) with 16px icons, the active one inverted. Versions: zyme-app 0.39.0, zyme-shell 0.26.0, zyme-z 0.55.0, zyme-promise 0.32.0, zyme-io 0.15.0.

**Where:** burn/2026-11-19-tight-bevel via PR #592

**Choices:**
- **Icons are Slint `Path`s, not images.** `icons.slint` holds each SVG's own `d` strings, in the SVG's order, each filled or stroked in `ink` or `ground`. So the cut-outs take whatever colour the icon sits on (`Image` + `colorize` has only one colour). The SVGs mark their ink `currentColor` and their cut-outs `class="ground"`. A test in `zyme_app::icons` checks that every SVG is listed and drawn with its own paths. Slint can't dash a stroke, so the two dotted rings (Matte, Select) are written out as dots. A stroked `Path` is made one stroke larger, because Slint fits the viewbox inside the stroke.
- **Where the key is read:** `zyme_io::installed::ICON_KEY`, parsed in the shell's `apps.rs` beside the glyph. A name `zyme_app::icons::is_app` doesn't know counts as no icon, so the glyph stays.
- **The desktop launcher keeps its folder** and holds Files' icon at 20px where `Fi` was. Nothing is drawn at the spec's 64px yet. `build/template/app.desktop` gets no hint, because it carries no comments.
- **One shared `ZToolKey`** in `controls.slint`, which Z's and Promise's `ToolTile` now inherit. It finds the icon by the tool's key and falls back to the letter. At rest the icon is ink mixed 70% into the channel (opaque, so overlapping paths don't double up). The tool column is 40px with 3px gaps and shows icons only, as in the reference window. Names stay in the hover tip. Both windows' minimum heights drop (Z 426 × 506 and Promise 417 × 413 without the bar and rail).
- **Taskbar and start-menu cut-outs use `Theme.ground`,** even where the bars are see-through.

**Files:**
- `crates/zyme-app/ui/icons/` (26 SVGs), `ui/icons.slint`, `ui/controls.slint` (`ZToolKey`), `src/icons.rs`, `src/lib.rs`, `Cargo.toml`
- `crates/zyme-io/src/installed.rs`, `Cargo.toml`
- `crates/zyme-shell/src/apps.rs`, `main.rs`, `desktop.rs`, `ui_tests.rs`, `ui/theme.slint`, `ui/start-menu.slint`, `ui/taskbar.slint`, `ui/desktop-icons.slint`, `Cargo.toml`
- `crates/zyme-z/ui/app.slint`, `src/tests.rs`, `Cargo.toml`; `crates/zyme-promise/ui/app.slint`, `src/main.rs` (its tests), `Cargo.toml`
- the 17 apps' `.desktop` files
- `core/tight-bevel.md`, `core/shell.md`, `apps/z.md`, `apps/promise.md`, `components.md`, `Cargo.lock` (the five versions)




## [337] #582 — App: the status rail and resize grip in AppWindow; Z, Files and Brush designer fill it (20 November 2026)

**What:** `AppWindow`'s frame now ends in an 18px status rail instead of 3px of metal. The rail is a sunken channel holding state text, place text and a save dot, with a three-dot resize grip that is only a picture. Apps fill it through `rail-state`, `rail-place` and `rail-save` (`SaveState`: none, unsaved, saved). Z, Files and Brush designer fill it, and their own status strips are gone. Versions: zyme-app 0.38.0, zyme-z 0.54.0, zyme-files 0.32.0, zyme-brush-designer 0.8.0.

**Where:** burn/2026-11-19-tight-bevel via PR #590

**Choices:**
- **The rail does the caps.** It upper-cases both texts (as the title bar does), so apps pass their words as written. The place text elides at half the channel, so a deep folder can't push the state out. The grip sits a frame's width (3px) from the right edge even while maximised. The rail draws `ZChannel`'s look itself, because `controls.slint` imports `theme.slint`.
- **The state text is either a message or a summary.** While the app's last message is set (Z's `status`, the designer's `status`, Files' note), it fills the state text. Once the message clears, the summary returns: tool · size · zoom · layers in Z, name · steps · size in the designer, count · selection · free in Files. Z and the designer build that summary in their `.slint`, so Z's zoom updates live without a Rust sync.
- **When the dot shows.** There is no dot when nothing can be lost: Z with no picture or a never-saved, unchanged piece, or a new, untouched brush. In the designer, "unsaved" means the recipe differs from the one last opened, saved or started (a new `Designer::clean` and `changed()`), or the name differs from the saved one, or the bundle was deleted while open.
- **Files' free space comes from `df -Pk`, as Hello's does.** It is read again whenever the folder is read, and is absent in the trash, in tag views, and wherever `df` is missing. The place text is the folder written the way people say it (`~/Pictures`), or Trash, or the tag. The bottom bar keeps failures (in the alarm hue), questions, the pickers' buttons and the SIZE slider. Only the summary moved.
- **The designer's `build.rs` now compiles with debug info in debug builds,** as Z's and Files' do, so its test can find the rail texts with `ElementHandle`.

**Files:**
- `crates/zyme-app/ui/theme.slint` (`StatusRail`, `SaveState`, the three properties), `src/testing.rs` (bar-on minimum +40px, overlay and maximised numbers, a rail test), `Cargo.toml`
- `crates/zyme-z/ui/app.slint`, `src/tests.rs`, `Cargo.toml`
- `crates/zyme-files/ui/app.slint`, `src/browser.rs`, `src/main.rs`, `src/tests.rs`, `Cargo.toml`
- `crates/zyme-brush-designer/ui/app.slint`, `src/main.rs`, `build.rs`, `Cargo.toml`
- `core/tight-bevel.md`, `core/title-bar.md`, `apps/z.md`, `apps/files.md`, `core/brush-format.md` (the designer's piece file), `components.md`, `Cargo.lock` (the four versions)




## [336] #581 — App: Tight bevel across the shared controls (channels, keys, fields, selection) (19 November 2026)

**What:** `zyme-app`'s shared controls are in the Tight bevel language, so every app gets it with no change of its own. Buttons are raised keys (the new `primary` is solid ink). Fields, section headers and slider/jog tracks are sunken channels, and selection is a 1px ink outline. Menus, flyouts and sheets have the 3px corner and the outline. New shared `ZChannel`, `ZSectionHeader` and `ZSegmented`. zyme-app 0.36.0 → 0.37.0.

**Where:** burn/2026-11-19-tight-bevel via PR #587

**Choices:**
- **Outer sizes are unchanged.** `ZButton`'s key and `ZField`'s channel are 22px tall, centred in the 30px they always took, and `ZCombineButton`'s 24 × 22 tool key sits in its 30 × 30. No app's layout or minimum size moves. Button text is 10px mono caps. `ZButton` now carries `accessible-role: button` and its own label (the text as given, not the caps), so tests still find "Save".
- **New Theme shades follow [335]'s rule** (the ground with an Oklch lightness offset): `channel` −0.031, `well` −0.040 (the work area, which `CanvasView` now paints in place of the pasteboard), `key-top` +0.131, `key-high` +0.191 and `key-bottom` +0.067. `lit` is ink at 20% and `inset` (the channel's top shadow) is `etch` at 80%. `Theme.corner` is 3px. `pasteboard` itself is unchanged, because Viz's default board and its tests pin #0e0e0e.
- **`active` vs `primary`:** `active` (the current choice) is the brighter key ringed in ink. The sheets' leading actions (Close's Save, Feather, Size's Make/Resize) moved from `active` to `primary`. Panel and sheet rules and menu separators are `outline`, and the sheets' headings are `ZSectionHeader`s. Sheets gained the menus' drop shadow so they stand off a ground-coloured window.
- **Slider and jog strip:** the slider keeps a faint ink (`line`) over the stretch from `origin`, so centred values still read. The jog strip gets the 4px channel track with its ticks across it, and no knob ([236]: no handle).
- **Outside the footprint:** `crates/zyme-settings/src/tests.rs`, where the Pull server tests measure the text against the field's edges. They now allow for the field's 6px text inset (`FIELD_PAD`).

Left alone (apps' own one-off widgets, out of scope):
- Z's and Promise's `ToolTile` (tool keys), `AdjustSlider`, `BarSlider` and `FolderSetting`.
- Impress's `ToolsetChooser`. The `Hint` and `FolderSetting` of Matte, Impress and Shotgun.
- Settings' `ChoiceLine` and `ThemeTile`. Files' `TagLine` and `StepRow`.
- The shell's `StartMenu`, `PinMenu`, `TaskCell` and `WorkspaceCell`.
- Every app's own `Label` (its section-header text).

All of these can adopt `ZChannel`, `ZSectionHeader` and `ZSegmented` later.

**Files:**
- `crates/zyme-app/ui/controls.slint`, `ui/theme.slint`, `ui/canvas.slint`, `Cargo.toml`
- `crates/zyme-settings/src/tests.rs` (the field's text inset)
- `core/tight-bevel.md` (shade rule, §7), `components.md` (App template row: 0.37.0), `Cargo.lock` (the version)




## [335] #580 — App: the Tight bevel frame in AppWindow (22px bar, etched corner mark, 3px frame), on by default (19 November 2026)

**What:** `AppWindow`'s Slint title bar is now the Tight bevel frame: a 22px flat metal bar with the etched corner mark and mono-caps title from 25px in, muted glyph buttons, 3px of metal left, right and below, a 3px outer corner, every shade derived from the theme's ground. The bar is on by default (only `"apps_draw": false` turns it off) and the base `wayfire.ini` ignores Zyme's apps. zyme-app 0.35.0 → 0.36.0, zyme-settings 0.26.0 → 0.27.0.

**Where:** burn/2026-11-19-tight-bevel via PR #586

**Choices:**
- **The metal is the ground with an Oklch lightness offset** (`Theme.metal-top/-middle/-bottom` +0.099/+0.043/+0.030; `outline` −0.073, `etch` −0.096), as `pasteboard` is, so a hued ground gives hued metal. The spec's black-60% bottom edge is `outline` at 85%. Framed, the window's own background is transparent for the outer corners and the ground is painted under the app.
- **The corner mark is a Slint `Path`** in a new `ui/corner-mark.slint`, with the SVG's commands copied in and drawn twice (the lip with its viewbox 1px higher). That way it takes theme colours, which an SVG image would not. It has no press handler yet; a drag on it still moves the window.
- **Unfocused:** title muted, metal flat (its top stop set to its middle), no lit top edge, lip at 5% instead of 10%. Buttons are 18 × 22 areas with 10px glyphs, ink under the pointer.
- **Wayfire's default lives in the base:** `wayfire.ini` itself carries the `ignore_views` matcher. Switching off makes the generated config write `none`, and a test keeps the base's line equal to `title_bars::ignore_views()`. A missing settings file or a non-bool field counts as on, in both `zyme_app::title_bar::stored` and `TitleBars::own`.
- **`AppWindow` gains `out property frame-width`** beside `bar-height`, so window-coordinate placements can take the frame off. No app uses it yet.

**Files:**
- `crates/zyme-app/ui/theme.slint`, `ui/corner-mark.slint` (new), `src/title_bar.rs`, `src/testing.rs`, `Cargo.toml`
- `crates/zyme-settings/src/title_bars.rs`, `src/wayfire.rs`, `src/tests.rs`, `ui/app.slint` (comments), `Cargo.toml`
- `crates/zyme-session/wayfire.ini`, `Cargo.lock` (the two version bumps)
- `core/title-bar.md` (rewritten), `core/distro.md`, `components.md` (App template and Settings rows)




## [334] #579 — Records: Tight bevel and the Pebble icons, as an experiment ruling (19 November 2026)

**What:** `core/tight-bevel.md` holds the locked theme spec (anatomy, controls, colour, type, icons) as [leaning], status experiment. `decisions-log.md` records the experiment and the icon ruling.

**Where:** burn/2026-11-19-tight-bevel via PR #585

**Choices:**
- The decisions-log entry tags the adoption [leaning] (an experiment) and "master keeps the flat look" [decided].
- Piece file sections follow the `core/` shape; §2 Decided holds only the experiment's existence, the rest of the spec sits in §3 Leaning.
- Two open questions added: the author's ruling after the ISO, and how the 22px bar sits with `core/title-bar.md`'s 20px bar.

**Files:** core/tight-bevel.md, decisions-log.md, core/title-bar.md

## [322] #563 — Deck: the window, the opening pick, placement and the first six cards (19 November 2026)

**What:** Deck's window on `zyme-canvas` plays a whole session: the 6 × 4 opening pick, placement with the standing mask brush, the deck as the button (commit, flatten to one 2400 × 3000 layer, deal; undo inside a card only), Ghost, Stain, Stamp, Blur, Dust and Hue with Searcher, Skim and Delay as trait objects in a registry, Zyme Draw's faces and flip, and the Coda's stamped PNG export. 0.2.0 → 0.3.0.

**Where:** feature/322-deck-window

**Choices:**
- **The table is a library type, `studio::Studio`, with no Slint in it.** The window only forwards input, runs the work it asks for on a thread (`Work::run`: tiles, pictures and Stamp's cutout, the export) and shows `panel`/`dock`/`grid_view`. In tests that work runs inline, so whole sessions run through the real window's callbacks on the testing backend with no event loop.
- **History is cleared by reopening the piece**, not by a new canvas call: each commit flattens and `Canvas::open`s a one-layer document, and each card's own setup (its pictures, Hue's adjustment layer) is built into the document it opens, so undo can't reach past a commit or take the card's picture away. The camera refits at each, as Zyme Draw re-fits per phase. No change to `zyme-canvas` or `zyme-app`.
- **A card with no hand tool shuts a `Budget` gate** (`card::Gate`) and holds Noise behind it, so presses do nothing and Move's handles never hang over a piece nothing can move; pans still work. A double-click picks between placed pictures but never the piece under them.
- **Brightness and contrast are the layer's own (−100 to 100), not Zyme Draw's 25–200%.** Soften, the ground picker (paper white), the deck overlay, card zoom, sounds, hover names and a reduced-motion flip are left out; the modes' keys are written under them. Grids take 8 (Ghost, Stain) and 6 (Stamp) as Zyme Draw's do.
- **Stamp degrades as Zyme Draw's does:** if `zyme_matte::subject` can't load (no network the first time), the whole picture is placed and the panel says the erase brush is the scissors. Faces are shipped at full size (7.0 MB, under the ~8 MB line) and scaled once to 200 px when decoded; the card back is Zyme Draw's ZYME mark on paper.

**Files:**
- `crates/zyme-deck/src/{card.rs, card/{graft,reveal,hue,deckwise}.rs, registry.rs, studio.rs, faces.rs, lib.rs, main.rs, tests.rs}`, `ui/app.slint`, `faces/` (15 faces and the back's mark), `Cargo.toml` (0.3.0; zyme-canvas, zyme-format, zyme-io, zyme-matte, image, futures-channel), `docs/deck/index.md`
- `apps/deck.md` (the fixed 2400 × 3000 canvas decided in §2 and out of §5; §3, §4 rewritten), `components.md` (Deck row: building, 0.3.0), `Cargo.lock`

## [321] #562 — Deck: the deck engine, Zyme Draw's rules playable with no window (2026-11-19)

**What:** Zyme Draw's `deck.js` ported to `zyme_deck::deck`: the opening pick, placement, the stashed picture shuffled in and its Stash Return, the four-and-two rounds, Searcher, Skim, Delay and the Codas, as a `Session` driven by `Action`s. `cards` holds the 23 designs with Zyme Draw's own names and words; `zyme-deck --deal [SEED]` plays a whole house-deck session in a terminal.

**Where:** experiment/320-deck

**Choices:**
- **Illegal actions are refused, not errors:** `apply` returns `false` and leaves the session as it was, as the reducer returns the same state. The window can send what a press asks for without checking first.
- **The deck's order is private.** No accessor returns it; `spent`, `remaining` (Codas hidden) and `findable` are Zyme Draw's selectors. Rust's privacy keeps the rule that the next card is never shown.
- **Seeded with `fastrand`** (already in the workspace), so a seed replays a session exactly and the tests play 500 whole sessions. Restart reseeds from the session's own generator.
- **Reverberate is in the house deck** (one copy, as `deck.js` has it), so the house deck is 20 cards. The plan in [320] had it as pool-only; `apps/deck.md` is corrected.
- **Cards are ids, not trait objects, for now.** What a card does to pixels is [322]; the engine only needs each card's id, family and copies. 0.1.0 → 0.2.0.

**Files:**
- `crates/zyme-deck/src/{lib,cards,deck,text}.rs`, `src/deck/tests.rs` (19 tests), `src/main.rs` (`--deal`), `Cargo.toml` (`fastrand`, 0.2.0)
- `crates/zyme-deck/docs/deck/index.md`: Deck's help page, which Docs' test asks of every app in the start menu ([320] left it out)
- `apps/deck.md`, `components.md`

## [316] #556 — Terminal: Zyme's own terminal in Slint on alacritty_terminal, replacing foot (19 November 2026)

**What:** `zyme-terminal` is now a Slint `AppWindow` app (0.2.0): `alacritty_terminal` 0.26 does the emulation, PTY and history, and the crate draws the grid as runs of text in the theme's ground and ink and foot's 16 greys. It handles 256 colours and truecolor, the alternate screen, mouse reporting, resizing, wheel scrollback, mouse selection and Ctrl+Shift+C/V. foot's package (`build/meta/zyme-terminal/`) is gone, Super+T runs `zyme-terminal`, and Wayfire's bar is no longer kept on it. **Not seen in a booted session:** the `zvm` done criteria are owed (`apps/terminal.md` §6).

**Where:** burn/2026-11-19-slint-chrome via PR #568

**Choices:**
- **The grid is Slint elements, one row of runs per line.** Neighbouring cells with the same look share one `Text`, blank stretches cost nothing, and only changed rows are set. A glyph JetBrains Mono lacks (braille, CJK) gets its own run, so a fallback font can't shift the columns. Measured with the new `--bench`: a full-screen paint takes 15 ms for a log, 20 ms for btop and 133 ms for the worst case (a colour per cell). A flood runs at about 50 MB/s. Painting into an image is the recorded next step if the VM lags.
- **`TERM=xterm-256color`, with xterm's key encoding.** Backspace sends DEL. Alt sends a leading Escape. Super's combos send nothing. Kitty keyboard protocol is off. The terminal keeps foot's own keys (Shift+PgUp/PgDn, Ctrl+Shift+N, Ctrl+= / - / 0). The wheel moves three lines a notch and sends arrows on the alternate screen.
- **The clipboard goes through a hidden `TextInput`** (`copy()`/`paste()`), because that is Slint's only public route to it. The cursor is a block, not blinking. It becomes a box only when the grid itself loses the keyboard, because Slint exposes no window-activation state.
- **`--bench`, `--screenshot FILE [--after S]` and `-e COMMAND` were added** (`src/bench.rs`), following Z's `--bench` and Gallery's `--screenshot`. They work offscreen, so the VM and the Surface can produce their own numbers.
- **Outside the footprint:** `crates/zyme-session/wayfire.ini`'s `command_terminal` changes from bare `foot` to `zyme-terminal` (zyme-session 0.16.0). `apps/settings.md` gets two stale lines fixed. `zyme-tools`' two comments and the `zbuild` comment no longer name foot. Versions: zyme-settings goes to 0.26.0. `zyme-desktop` stays at 0.16.0 because its package list is unchanged. zyme-terminal is 0.2.0, above foot's package 0.1.3.

**Files:**
- `crates/zyme-terminal/` (new): `src/{main,screen,palette,keys,mouse,session,bench,tests}.rs`, `ui/app.slint`, `zyme-terminal.desktop`, `docs/terminal/index.md` (moved from the foot package, rewritten), `Cargo.toml`, `build.rs`
- `build/meta/zyme-terminal/` (removed), `build/meta/zyme-desktop/DEBIAN/control` (description), `build/meta/zyme-tools/etc/…` (comments), `build/zbuild` (comment)
- `crates/zyme-settings/src/title_bars.rs`, `src/tests.rs`, `Cargo.toml` (0.26.0); `crates/zyme-session/wayfire.ini`
- `apps/terminal.md` (new), `core/distro.md`, `core/title-bar.md`, `apps/settings.md`, `components.md`, `decisions-log.md`, `Cargo.lock`

## [317] #557 — App: Zyme apps draw their own title bar in Slint, behind a switch; Wayfire's bar off for them (19 November 2026)

**What:** `@zyme`'s `AppWindow` draws the title bar itself when Settings ▸ Background & Themes' new OWN TITLE BARS switch is on (`"title_bars": {"apps_draw": true}`, off by default): title and minimise/maximise/close in the desktop language, washed while unfocused, a 1px border, moved through Slint's `WindowMoveArea`, resized from a 4px margin through a few lines of C++ calling `QWindow::startSystemResize`; the generated `wayfire.ini` then sets `[decoration] ignore_views` for Zyme's apps. **Not seen in a booted session:** tested headless, and Files opened once on a Hyprland host with the switch on (the bar drew: mono uppercase title, three flat glyphs); moving, resizing and the `zvm` checks are owed (`core/title-bar.md` §4, §7).

**Where:** burn/2026-11-19-slint-chrome via PR #560

**Choices:**
- **No per-app code: `theme::follow` turns the bar on** as each window opens, and Rust reaches the window through a hidden `TouchArea`, `AppWindow`'s first (`pressed` = the bar is on, `has-hover` = the window has the focus, bound to Slint's own record via `i-slint-core`). A property nothing in the markup sets is folded into a constant (setting `no-frame` from Rust panicked "Constant property being changed"); a touch area's outputs never are. `i-slint-core` is now a normal dependency of `zyme-app`, not only `testing`'s.
- **Resizing finds its window through Qt, not Slint:** one event filter on the application takes a left (or pen) press inside the margin of a frameless, non-maximised top-level window and calls `startSystemResize` on the window the press came to. Which edges a point is on is Rust (`title_bar::edges`, tested). On winit Slint's own `resize-border-width` does it.
- **The bar is 20px** (what Wayfire's 4px border plus 16px title took), the title JetBrains Mono `text-xs` uppercase, buttons 28 × 20 with 10px glyphs; margin 4px, corners 12px; the sizes live in a `TitleBar` global in `theme.slint`. The app's elements sit under it via `@children` in a layout, so the bar counts in the minimum, and `assert_fits_at_minimum` now checks every window with the bar and without.
- **`ignore_views` excludes the strays with Zyme ids:** `app_id contains "zyme-" & !(app_id is "zyme-gallery" | app_id is "zyme-orb" | app_id is "zyme-terminal")`, since the spec's plain `contains "zyme-"` would have left Gallery, Orb and the terminal with no bar at all. The base `wayfire.ini` gains `ignore_views = none` (so `zyme-session` 0.15.0).
- **Edits outside `zyme-app`:** an app's coordinates now start under the bar, so the four hover tips placed at a window coordinate subtract `root.bar-height` (Files, Settings, Z, Promise), and Z's and Promise's brush-list limits too. Slint resolves `parent` where it's written, so an app's top-level element sized `parent.width/height` gets the whole window: Files' main `keys` FocusScope now takes its size by default (its minimum test caught it, 3px cut off with the bar on); the menus and pickers sized so stay, centred on the app's room, noted as open in the piece file.

**Files:**
- `crates/zyme-app/`: `ui/theme.slint` (`AppWindow`, `TitleBarRow`, `TitleButton`, `TitleBar`), `src/title_bar.rs` (new), `src/theme.rs`, `src/testing.rs`, `src/lib.rs`, `build.rs`, `Cargo.toml` (0.35.0)
- `crates/zyme-settings/`: `src/title_bars.rs` (new), `src/wayfire.rs`, `src/background_page.rs`, `src/tests.rs`, `src/lib.rs`, `ui/app.slint`, `Cargo.toml` (0.25.0)
- `crates/zyme-session/wayfire.ini`, `Cargo.toml` (0.15.0)
- `crates/zyme-{files,z,promise}/ui/app.slint` (the hover tips; Files' `keys` size)
- `core/title-bar.md` (new), `core/distro.md`, `decisions-log.md`, `components.md`, `Cargo.lock`

## [303] #520 — The other apps: each window stops at its minimum size, nothing cut off (2026-11-18)

**What:** Look, Shotgun, Matte, Docs, Write, Nodes, Viz, Brush Designer, Hello, Impress and Settings each report a minimum from their layouts, and each crate's tests ask `zyme_app::testing::assert_fits_at_minimum` in every state that shows more (Impress on every screen and in each of the three toolsets, Settings on every page). The two hand-set minimums are gone (Settings' 520 × 320, Docs' 480 × 320), and what could outgrow a window now scrolls: Shotgun's and Matte's right columns, Write's tab bar, Brush Designer's BRUSHES, Impress's opening, lobby and tally.

**Where:** burn/2026-11-18-dump via PR #551

**Choices:**
- **A panel placed by hand moved into layouts of its own over the window** (the Settings panels of Shotgun, Matte and Impress, Viz's Board settings), so the minimum takes it in while it is open. Docs' two panes went into one row; its page stays placed by hand inside a frame the row sizes, because its blocks' height comes from its width and a layout asked for that is a binding loop.
- **`@zyme`'s `ZKeysSheet` places itself by hand, so Write and Viz keep room for it themselves:** a layout that paints nothing, as wide as the sheet and as tall as its row count times a line of its text. `crates/zyme-app` is not edited. The sheet should report its own size; Z's and Promise's tests don't open theirs.
- **Impress's screens that come and go sit in one layout that is always there** (a conditional screen under a plain rectangle counted for nothing). That layout holds an empty rectangle too: left empty while the building is up, it capped the window's height at its minimum. Impress's test asserts the window has no maximum; the other ten were checked once for the same and are sound.
- **Floors where a view had none:** Write's text 96 px, Nodes' graph and Viz's board 120 px, Impress's canvas 160 px, Brush Designer's mask 160 × 160, Docs' page 240 × 240, Shotgun's and Matte's void 240 px wide. A page that scrolls down is as wide at least as its widest row (Hello, Impress's opening and lobby, Settings' four scrolling pages), so nothing is clipped sideways where the check can't see it.
- **Settings' minimum is the open page's, and Network's is 790 px wide,** 30 more than the 760 the window opens at (the PULL SERVER row). Narrowing it is a redesign of that page and is left for an issue of its own. Look keeps 0.2.0 (the test only); the rest go up one minor, Settings to 0.23.0.

**Files:**
- `crates/zyme-{look,shotgun,matte,docs,write,nodes,viz,brush-designer,hello,impress,settings}/`: `Cargo.toml` (dev-dependencies, versions), the tests (`src/tests.rs`; Matte's `src/window.rs`, Nodes' new `src/window_tests.rs`, Impress's `src/window_tests.rs`, Brush Designer's `src/main.rs`) and, all but Look, `ui/app.slint` (`ui/hello.slint`)
- `apps/{look,shotgun,matte,docs,write,nodes,viz,hello,impress,settings}.md`, `core/brush-format.md` (Brush Designer's piece file), `core/app-feel.md` (two lines of §3.15 that said Settings' minimum was 520 × 320)
- `components.md`, `Cargo.lock`

## [307] #527 — Taskbar: pin apps to it from the start menu (2026-11-18)

What: Right-click an app in the start menu ▸ **Pin to taskbar** (a pinned one reads **Unpin from taskbar**); pins sit after the logo, before the open windows' cells, in the order pinned, kept in `settings.json`'s new `taskbar` area and followed live. A click starts the app or, when it has a window here, raises it; a pin's right-click unpins it, beside Show documentation. **Not seen in a booted session:** built and tested headless only, in both shapes; raising a window relies on the compositor's toplevel protocol (Wayfire's IPC in the session) and is tested only through the shell's own stand-in, a list of windows.

Where: burn/2026-11-18-dump via PR #548

Choices:
- **The open mark is the cell's 3px rule, short:** 12px, muted, centred at the foot of any cell whose app has a window; the whole width in ink for the focused one, as before; none on a pin with no window. Every cell with a window carries it, not only pins, so no mark always means "not running".
- **A crowded bar shrinks, then scrolls:** the cells share the room after the logo, 44px down to 28px (two letters still whole); past that they scroll between two arrows at the cells' ends (a click steps a screenful of whole cells; the wheel over the bar too). The hovered cell's name is now drawn by the bar and held inside its width. Reordering pins by drag is left out.
- **A pinned app's oldest window is its pin's; its further windows share one ordinary cell,** as any app's do. The pin raises the oldest and the ordinary cell the newest (`pins::Pick`, through `toplevels.rs`, `workspaces.rs` and the no-compositor fallback), so the two cells do different things. The cells are now made on the UI thread from the windows and the pins (`pins::Bar`), where the listeners used to send finished cells.
- **In the session a pin's menu (two items and a line, 69px) stands in the taskbar's whole 80px surface,** and the shell lets the headroom take input only while it is open (`Panels::take_input` sets the layer surface's input region and puts it back). The alternative, a menu cut off by the 44px bar, isn't allowed. This is the part most in need of a look in a booted session.
- **Pinning leaves the start menu open** (several can be pinned in one visit), and a pin is kept by its `.desktop` file's name (`AppInfo.desktop`), not the `StartupWMClass` its windows may carry. An app without a documentation page now has a right-click menu too: the pin's item alone.

Files:
- `crates/zyme-shell/src/pins.rs` (new), `src/main.rs`, `src/apps.rs`, `src/toplevels.rs`, `src/workspaces.rs`, `src/wallpaper.rs`, `src/panels.rs`, `src/ui_tests.rs`, `ui/pin-menu.slint` (new), `ui/{taskbar,start-menu,panels,desktop,state,theme}.slint`, `docs/shell/taskbar.md`, `docs/shell/start-menu.md`, `Cargo.toml` (0.25.0)
- `crates/zyme-settings/src/taskbar.rs` (new), `src/lib.rs`, `Cargo.toml` (0.22.0)
- `core/shell.md`, `apps/settings.md`, `components.md`, `Cargo.lock`

## [300] #517 — Files: the window stops at its minimum size, nothing cut off (2026-11-18)

**What** Files' window no longer sets a minimum of its own: the layouts' count is the minimum (627 × 252 for one pane and each picker, 1054 wide for two panes, 1335 with the inspector), and nothing is cut off there. The inspector's top half scrolls too.

**Where** burn/2026-11-18-dump via PR #547

**Choices**
- Each pane carries its own narrowest and shortest (`Pane.narrowest`, `Pane.shortest`): the list's lanes plus 96 px for the name, 160 px for the grid. The panes sit in a `HorizontalLayout` instead of hand-placed rectangles; the second is always there but collapsed to nothing when not split.
- The inspector keeps Pull at its foot; everything above it (heading, details, picture, tags, apps, lineage, metadata) scrolls together.
- Split view and the inspector make the window wide (1335 px; 1350 px in the trash split). Kept as the honest sum rather than squeezing the lanes.
- 0.30.0 to 0.31.0, with the `components.md` row; `apps/files.md` records the sizes and the Wayfire limit (#539).

**Files** `crates/zyme-files/ui/app.slint`, `crates/zyme-files/src/tests.rs`, `crates/zyme-files/Cargo.toml`, `Cargo.lock`, `apps/files.md`, `components.md`

## [309] #529 — Gallery: a Quality level (Auto, High, Medium, Low) in Settings, each benched (2026-11-18)

**What:** Gallery's detail is one choice, Auto (the default), High, Medium or Low, each a bundle of anti-aliasing, the full-size picture copy, texture filtering and a render scale; it is set on a Gallery page in Settings (`settings.json`'s `gallery` area), an open Gallery follows it within half a second, and `--quality <level>` names one for a run or a `--bench`. High is the room as it was, pixel for pixel. **Medium and Low, and Auto's rule, are untuned:** the only numbers taken are the build host's (RTX 3090 Ti, under load), where the levels barely separate; the VM and Surface Laptop 3 rows are owed, with the commands, in `apps/gallery.md` §6.

**Where:** burn/2026-11-18-dump via PR #545

**Choices:**
- **The levels' values**, careful guesses until a weak machine is measured: High 4× MSAA, 1024 px, anisotropy 4, 100%; Medium 4× MSAA, 1024 px, anisotropy 2, 75%; Low no MSAA, 512 px, anisotropy 1, 50%.
- **Auto keys on the adapter's kind, whether it is OpenGL, and its name:** software Low, a VM's GPU (or `virgl` in the name, which carries the host's card) Medium, a card of its own High, integrated Medium, unknown Low through OpenGL and Medium otherwise. The rule lives in `zyme-settings`' library with no GPU type in it, so Gallery and the Settings page share it and it is tested with stand-in adapters.
- **The render scale is the host's, not the renderer's:** the room is drawn into a smaller texture and one pass stretches it over the window (`upscale.rs`), the HUD drawn sharp on top. The full-size copy's edge is the picture source's. So the copied renderer has one edit (`RenderOptions::anisotropy`) and `gallery-core` none.
- **A new level while open rebuilds the room in place** (layout written, read again with a renderer and source for the level, the player where they stood, a carried canvas put down), rather than new code in the copied renderer to swap samplers and pipelines live.
- **Settings says what Auto picks by asking wgpu itself**, as Gallery does, rather than Gallery writing its pick into `settings.json`; Gallery's F3 text says what it actually picked. `--bench` and `--screenshot` never read the file: High unless `--quality` is given.

**Files:**
- `crates/zyme-settings/src/gallery.rs` (new), `src/gallery_page.rs` (new), `src/lib.rs`, `src/main.rs`, `src/tests.rs`, `ui/app.slint`, `docs/settings/index.md`, `Cargo.toml` (0.21.0)
- `crates/zyme-gallery/src/quality.rs` (new), `src/upscale.rs` (new), `src/args.rs`, `src/main.rs`, `src/window.rs`, `src/bench.rs`, `src/shot.rs`, `src/folder.rs`, `src/zyme.rs`, `docs/gallery/index.md`, `Cargo.toml` (0.2.0)
- `crates/zyme-gallery-render/src/lib.rs`, `Cargo.toml` (0.2.0)
- `apps/gallery.md`, `apps/settings.md`, `components.md`, `Cargo.lock`

## [302] #519 — Promise: the window stops at its minimum size, nothing cut off (2026-11-18)

**What:** Promise's window reports its minimum from its layout (418 × 603) and can't be dragged below it; a new test runs `zyme_app::testing::assert_fits_at_minimum` for every tool's options bar, with a selection, with a picture in hand and with a status line.

**Where:** burn/2026-11-18-dump via PR #546

**Choices:**
- No `.slint` change: unlike Z, Promise already fits at the minimum its layout gives (no layer list, a fixed-width right side, a four-button selection row), so nothing had to move or scroll; the width comes from the top bar and the height from the tool column and right side.
- The test sets the selection under every tool, not only Move, since the selection row sits after each tool's own options.
- Recorded the known limit in `apps/promise.md`: trixie's Wayfire 0.9 doesn't hold a window at its minimum (#539), so on Linux this is the toolkit's half.
- `zyme-promise` 0.30.0 → 0.31.0, with the `components.md` row and `Cargo.lock`.

**Files:** `crates/zyme-promise/src/main.rs`, `crates/zyme-promise/Cargo.toml`, `apps/promise.md`, `components.md`, `Cargo.lock`

## [301] #518 — Z: the window stops at its minimum size, nothing cut off (2026-11-18)

**What:** Z's window now reports a minimum from its layouts (427 × 663) and `zyme_app::testing::assert_fits_at_minimum` passes for every tool's options bar and the right panel in each state. LAYERS scrolls instead of growing the window with the stack (13 layers asked for 1073 px before).

**Where:** burn/2026-11-18-dump via PR #544

**Choices:**
- The layer rows went into a `Flickable` with a one-row floor; the rest of the panel stays in the layout.
- The options bar already scrolled its tool row; the selection's actions at its end got a `Flickable` of their own, so the bar never sets a minimum width (it was 514 px wide with a selection).
- The canvas floor is whatever the toolbar, panel and rules leave it; no separate floor was set.
- Dragging a layer row does not auto-scroll the list.
- Version 0.53.0 (Cargo.toml, components.md row, Cargo.lock); the minimum and the Wayfire 0.9 limit (#539) are in `apps/z.md`.

**Files:** `crates/zyme-z/ui/app.slint`, `crates/zyme-z/src/tests.rs`, `crates/zyme-z/Cargo.toml`, `Cargo.lock`, `apps/z.md`, `components.md`

## [304] #521 — Bars: frosted glass from the wallpaper blurred once, with a Blur switch in Settings (2026-11-18)

What: Settings ▸ Background & Themes ▸ TRANSPARENCY gains BARS BLUR under the Bars slider (`transparency.bars_blur`, off by default, every platform). On, with the bars less than solid, the shell blurs the wallpaper's strip under each bar once on the wallpaper's thread and each bar draws it, opaque, under its ground; off or solid, the bars are as [243] has them. **Not seen in a booted session:** built and tested headless only, in both shapes; how it looks, and the time the strips take, are owed.

Where: burn/2026-11-18-dump via PR #543

Choices:
- **`glass.rs`'s box blur, not `zyme-canvas`'s:** the shell doesn't link `zyme-canvas`, and Glass's blur is already there for the same once-per-background work. Three passes each way at a fixed 12 logical pixels (near a Gaussian of that deviation), scaled by the surface's scale factor; no slider.
- **The strips ride the wallpaper's request** (`Request.frost`, `Shown.frost`), so one thread, one generation and one "newest wins" rule cover them. They are asked for only with the switch on and the bars below solid, made over a colour too (the bar must be opaque either way), and made again when the background, Glass, the screen's size or the bars' heights change. The opacity moving between see-through values, or the theme over a picture, makes nothing again: the ground over the strips is the UI's.
- **A strip is blurred with what's beside it:** the wallpaper past the bar's inner edge bleeds in, and the screen's edges are held, so the bar's ends don't darken (the box blur reads nothing past its field, so the field is the strip plus three radii of held pixels).
- **A Light or Dark logo isn't in the strips** (the UI draws those, and Rust would have to copy the theme's ink rule to paint them): it sits mid-screen and reaches a bar only in a window a few logos tall. Glass is in them.
- **The two switches are named for what they frost:** the new row is BARS BLUR and [305]'s BLUR row becomes WINDOWS BLUR (its label and the one test line that finds it), since two rows both reading BLUR couldn't be told apart. `Metrics` is exported to Rust so the bars' heights stay the theme's.

Files:
- `crates/zyme-shell/src/frost.rs` (new), `src/wallpaper.rs`, `src/glass.rs`, `src/main.rs`, `src/ui_tests.rs`, `ui/bar-ground.slint` (new), `ui/{bar,taskbar,panels,desktop,state}.slint`, `docs/shell/top-bar.md`, `Cargo.toml` (0.24.0)
- `crates/zyme-settings/src/transparency.rs`, `src/background_page.rs`, `src/tests.rs`, `ui/app.slint`, `docs/settings/index.md`, `Cargo.toml` (0.20.0)
- `core/shell.md`, `apps/settings.md`, `components.md`, `Cargo.lock`

## [308] #528 — Hello: this machine's hardware, and which installed apps may run badly on it (2026-11-18)

**What:** Hello (`zyme-hello` 0.6.0, "Zyme Hello" until now) is the "this machine" app: its window shows the CPU and cores, RAM, free space on the home disk and each GPU wgpu sees (real or software rendering), then every installed app as runs well, may be slow or won't run, with one line saying why, warnings first in the alarm hue. Needs are declared in `.desktop` files and read by `zyme_io::installed` (`zyme-io` 0.14.0); plain `zyme-hello` still prints the GPUs and exits.

**Where:** burn/2026-11-18-dump via PR #541

**Choices:**
- **Four keys, two words:** *Wants* is what an app runs slowly without, *Needs* what it won't run without. `X-Zyme-Wants-GPU=true`, `X-Zyme-Needs-GPU=true` (booleans, as `X-Zyme-Input` is), `X-Zyme-Wants-RAM=8`, `X-Zyme-Needs-RAM=2` (GB, a number). `zyme_io::installed::apps()` returns every app the start menu lists with its `Needs`; the shell's and Nodes' readers are untouched.
- **The first thresholds, guesses for the author to correct** (also in `apps/hello.md` §3): Gallery `Wants-GPU=true`; Matte `Wants-RAM=4`, `Needs-RAM=2`; Z `Wants-RAM=8`, `Needs-RAM=2`; Promise `Wants-RAM=4`, `Needs-RAM=2`. None is measured. The four crates keep their versions: a `.desktop` line changes nothing they do.
- **A RAM floor is a machine's nominal size, and seven eighths of it is enough,** since an "8 GB" machine reports about 7.6 GB; the reason names what the machine reports ("3.7 GB of memory: it wants 8 GB"). With no adapter at all, an app that wants or needs a GPU won't run; in software it may be slow (wants) or won't run (needs). RAM that can't be read warns about nothing. The rules are `src/verdict.rs`, no I/O, tested with stand-in machines.
- **No new dependency:** the CPU and RAM from `/proc`, cores from the distinct `physical id` and `core id` pairs (threads only where `/proc/cpuinfo` doesn't name them), free space from `df -Pk` on the home folder (std has no call for it; POSIX, so macOS gets it), GPUs from wgpu. No `cfg`: what a platform doesn't give is left out. Read once before the window shows, as the GPU list was.
- **The name is Hello,** glyph `He`, the command, package and Docs entry unchanged. The `ZMenuBar` demo went as the spec says, and its pointer and key tests with it (they exercised the demo's own menus); the theme tests stay. One edit outside the footprint: `apps/docs.md`'s list of pages says "Hello" for "Zyme Hello". `crates/zyme-app/src/lib.rs` still says "`zyme-hello` shows one" of `ZMenuBar` (not edited: that crate is in another PR), and the window was driven headless only, not looked at on a screen.

**Files:** `crates/zyme-hello/` (`Cargo.toml`, `zyme-hello.desktop`, `docs/hello/index.md`, `src/{main,tests}.rs`, `src/{machine,verdict}.rs` new, `ui/hello.slint`), `crates/zyme-io/{Cargo.toml,src/installed.rs}`, the `.desktop` files of `zyme-gallery`, `zyme-matte`, `zyme-z` and `zyme-promise`, `apps/hello.md` (new), `apps/docs.md`, `components.md`, `Cargo.lock`.

## [310] #537 — Orb: a smooth per-pixel bevel with no facets, and a wider lens (2026-11-18)

**What:** Orb 0.2.0 draws no mesh. Each cell is one rectangle, and every pixel runs the lens backwards and measures its own distance to its cell's straight edges and corner arcs, so the rim is lit from the outline's own shape (no facets), the edge is antialiased from the same distance (no MSAA), and nothing smears or folds at any lens. The Lens control goes from −2 to 1 (it was −0.95 to 0.4).

**Where:** burn/2026-11-18-dump via PR #542

**Choices:**
- **How the edges reach the shader:** a 64 × 128 `Rgba32Float` texture, a row a cell (two texels a corner: the edge's normal and limit with the arc's radius, then the arc's centre and the next one's), read with `textureLoad`. A texture because the device is held to wgpu's downlevel limits, where a uniform is 16 KB. The fan mesh is gone: one instanced draw of a rectangle a cell, sized on the CPU by putting the outline's points through the lens. A change of roundness or gap rewrites those rows and nothing else on the GPU; the tile is still worked out again on the CPU.
- **The lens is run backwards per pixel, not forwards per vertex** (`k = 2 / (1 + √(1 − 4·beta·s²))`), which is what makes both ends clean: a cell past the eye is never asked for, and a shrinking lens shows the plane once and not its fold. Bounds **−2 to 1**: at 1 the whole plane is a ball 0.7 of the window's diagonal across, black beyond, its last pixels fading where the plane turns edge-on. The picker asks the same question of the pointer, so it is the drawing's twin by construction. A cell's straight edges are now drawn as the gentle curves the lens makes of them.
- **Corners are circles' arcs** leaving the edges where the source's quadratic curve did (the distance to an arc is a subtraction); the shapes differ by a few percent of a corner.
- **Two changes to the emboss beyond the facets going:** the rim is as wide all the way round a cell (`width` is a share of twice the cell's area over its perimeter, where the fan made it a share of the way to the middle); and the lit slope and the rim's inner edge are eased, by a quarter of the rim's depth, across the lines where the nearest edge changes. A true distance has a ridge there, which a wide rim on a tight corner showed as a hard line in the first screenshots.
- **Added beyond the spec:** `--set NAME=VALUE` (with `--screenshot`, `--bench` or the window), which is how the looks other than the default were photographed. Bench on the build host only, in `apps/orb.md` §6: 0.1.0 and 0.2.0 run turn about are within a tenth of a millisecond (p50 about 0.6 and 0.7 ms); the Surface Laptop 3 and VM rows stay owed, and the per-pixel work is what an integrated GPU would feel. The real window's panel was not driven by hand.

**Files:** `crates/zyme-orb/src/{outline (new),cells.wgsl,tile,lens,mesh,render,look,main,shot,window,orb}`, `crates/zyme-orb/{Cargo.toml,docs/orb/index.md}`, `apps/orb.md`, `components.md`, `Cargo.lock`.

## [290] #507 — Impress: the host picks the toolset: Full (Z), Promise or Minimal (2026-11-18)

**What:** A round of Impress is built with one of three toolsets, the host's choice and the same for every player: Full (the default, Z's canvas), Promise (Promise's rules) or Minimal ([279]'s set plus Select, Adjust, Blur and Smudge). The choice is kept as `toolset` in `impress.json`, travels with the deal (wire version 3) and is named on every player's building screen. zyme-impress 0.6.0.

**Where:** burn/2026-11-18-dump via PR #540

**Choices:**
- **A toolset is a canvas built for it, and every command is an id** (`src/bench.rs`, no Slint). At each deal the canvas is made afresh with that mode's tools and switches (Full: `Kind::ALL`, undo, `transforms`, `picks`, `adjustments`; Promise: no undo, `keeping_poses(false)`, `confined`, a ground layer; Minimal: six kinds and undo), so the canvas itself refuses a tool the mode hasn't. A tool, button, menu item and key all end in one id, refused in one place (`bench::has`) outside the round's toolset. The window draws lists Rust gives it (tool bar, options bar, dials, layer buttons, `ZMenuBar`'s menus), so `app.slint` has one building screen and no per-mode panels. `zyme-app`, `zyme-canvas`, `zyme-z` and `zyme-promise` are untouched; no new crate is linked.
- **The chooser is in the host's lobby and again in Settings** (three buttons under TOOLS, with a line saying what the one chosen means): the host never sees the lobby between rounds, so Settings is where it's changed mid-game, from the next deal. A joiner learns the toolset with the deal, not before: only the `Deal` frame carries it, as it carries the theme. A machine on wire version 2 is refused at hello, as any other version already is.
- **Minimal's Select is three kinds** (rectangle, ellipse, freehand lasso) with Cut (to a layer of its own), Delete and Deselect; it has no menu bar, everything is a button. Mod + X cuts in Promise and Minimal; in Full it's Z's clipboard key, which no round has.
- **Left out of Full and Promise, each named in `apps/impress.md` §3.** By the spec: every file command, the drag out, drops, and the clipboard's Cut, Copy and Paste (the selection's Cut and Copy to a new layer stay). As meaningless on a fixed square in a timed round: Canvas size, Rename layer, the tool bar arranged in Settings, Promise's commitment line. As a player's own files, which the round's "same material for everyone" rules out (an open question for the author): brush tips (and with them a tip's angle dynamics) and the `.zb` shape library; Shape has the seven primitives. As living in the two binaries: Cut out subject (`zyme-matte`'s worker plus window glue in each app), row thumbnails (`zyme-z`'s `thumb.rs`), dragging a row to reorder it, right-click menus, the Keys sheet, the docs menu, hover hints. The feather radius is a dial beside the Feather command, not `ZFeatherSheet`.
- **Two things are written again because they exist only inside Z's and Promise's binaries**, and want one home in `zyme-canvas`: an effect's settings as values (their `effects.rs`, now a third copy) and Promise's picture-in-hand rules (commit, throw away, Cut, the ADJUST push and its bake inside a selection, the Image sheet), about 150 lines following `zyme-promise`'s `main.rs` on the same public canvas calls. The window's preferred size grows to 1040 × 720 for the building's three columns. Not looked at on a display: the tests drive the window headless and the tools without a pointer.

**Files:** `crates/zyme-impress/src/{bench,building,game,window,wire,deal,rules,join,lib,main,tests,window_tests}.rs`, `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/docs/impress/index.md`, `crates/zyme-impress/Cargo.toml`, `Cargo.lock`, `apps/impress.md`, `components.md`

## [299] #516 — Windows: a window stops at its minimum size; the rule, AppWindow's floor and a test helper (2026-11-18)

**What:** The rule is `core/app-feel.md` §3.15: a window's minimum size is its layouts' own, it stops there, and nothing is cut off at it. `AppWindow` holds a floor of 240 × 160 under any window, and `zyme_app::testing::assert_fits_at_minimum(&app)` (the new `testing` feature) sizes a window to the minimum it reports and fails on anything painted outside it; the template's test uses it. zyme-app 0.33.0.

**Where:** burn/2026-11-18-dump via PR #538

**Choices:**
- **What was found about the Linux session, by reading, not seen:** Slint hands the layouts' minimum to Qt (`setMinimumSize`) and Qt sends `xdg_toplevel.set_min_size`, but trixie's Wayfire 0.9.0-5 doesn't clamp a drag to it (its `resize` plugin stops at 1 × 1; the clamp is upstream #2434, in 0.10.0) and QtWayland 6.8.2 takes whatever size it is sent. So in today's session a window can still be dragged past its minimum; on macOS, Windows and a Wayfire from 0.10 it stops. §3.15 says so, lists what to look at in a booted session, and §4 holds the open question (move Wayfire, patch it, or wait). Nothing in the session was changed here.
- The helper finds what is cut off by walking Slint's item tree (`i-slint-core`, pinned `=1.18.1` beside the testing backend, optional behind `testing`; a new line in the workspace `Cargo.toml`): only what paints (text, pictures, paths, a rectangle with a fill or a border), each cut to its clipping parents, so a row scrolled out of a `Flickable` passes and a label past the edge fails. Touch areas, invisible and transparent things aren't looked at. It also fails a window that reports no minimum. `minimum_size` and `outside_at_minimum` are public beside the assert.
- `AppWindow`'s floor is an empty `Rectangle` with a minimum, not `min-width` on the window: Slint takes the largest minimum among the window's children, so the floor and the layouts add up, while a window's own `min-width` replaces the layouts' (tested: a window set to 200 × 100 over a 300-wide row fails). 240 × 160 is a backstop, not a size any app is meant to be.
- The section is §3.15, before "Stays with Zyme Draw" and "Struck", which become §3.16 and §3.17 (three references, all inside the file); §3.8's old line is gone.
- The template's `build.rs` now compiles with debug info in debug builds, as Hello's and Files' do, so a failure names the element (`Text "Save" (App::stray)`). Settings keeps its 520 × 320 for [303].

**Files:** `crates/zyme-app/{src/testing.rs,src/lib.rs,ui/theme.slint,Cargo.toml}`, `build/template/{Cargo.toml,build.rs,src/tests.rs,ui/app.slint}`, `core/app-feel.md`, `decisions-log.md`, `components.md`, `Cargo.toml`, `Cargo.lock`

## [305] #522 — Windows: frosted glass through Wayfire's blur, behind a switch, measured on the reference machine (2026-11-18)

What: Settings ▸ Background & Themes ▸ TRANSPARENCY gains a Blur switch under the Windows slider (Linux session only, off by default, `transparency.windows_blur`); on, the generated `wayfire.ini` adds Wayfire's `blur` plugin to `[core] plugins`, off, it isn't loaded. **The blur has not been seen or measured in a session:** built and tested headless only. No frame times exist yet; all of them are owed (Surface Laptop 3: one, two and a dragged 50% window over a moving one, blur off and on; a `zvm` row that doesn't decide the bar), with the steps to take them in `core/performance.md` §6. Keep or drop is undecided until then.

Where: burn/2026-11-18-dump via PR #534

Choices:
- The gate: trixie's `wayfire` 0.9.0-5 does ship the plugin, checked by downloading the .deb in a `debian:trixie` container and listing it (`usr/lib/x86_64-linux-gnu/wayfire/libblur.so`, `libwayfire-blur-base.so`, `usr/share/wayfire/metadata/blur.xml`). That it loads and unloads live when the plugins line changes, and blurs windows already open, is read in Wayfire 0.9.0's source (`plugin-loader.cpp`, `blur.cpp`), not watched.
- Method: Kawase at the plugin's defaults (offset 1.7, degrade 3, iterations 2), written out in the base's `[blur]` section: the cheapest of the four that reads as frosted, since it works on a copy shrunk to a 64th of the pixels.
- Which windows: `blur_by_default = app_id contains "zyme-"`, Zyme's apps by their package-name app ids, not foot or other programs. The plugin skips what a window declares opaque, so solid windows cost nothing.
- The options live in the base (`[blur]`, inert while the plugin isn't loaded) and the generator only appends the plugin's name, to the base's list or one set by hand in the `"wayfire"` passthrough, so off is still the base line for line.
- `windows_blur` is stored as `false` when switched off rather than left out: the store keeps fields an area doesn't write, so leaving it out would keep the `true`. Absent still reads as off.

Files:
- `crates/zyme-session/wayfire.ini`, `crates/zyme-session/Cargo.toml` (0.14.0)
- `crates/zyme-settings/src/transparency.rs`, `src/wayfire.rs`, `src/background_page.rs`, `src/tests.rs`, `ui/app.slint`, `Cargo.toml` (0.19.0)
- `core/performance.md`, `core/distro.md`, `apps/settings.md`, `components.md`, `Cargo.lock`

## [291] #508 — Gallery: the Rust port is the Gallery; remove Gallery (web) and WebKitGTK (2026-11-18)

What: the author's ruling on the Gallery experiment. `crates/zyme-gallery-web` is deleted whole, with its Node build step and WebKitGTK; `zyme-gallery`, the Rust port, is the one Gallery, its code untouched. `zyme-desktop` 0.16.0.

Where: burn/2026-11-18-dump via PR #533

Choices:
- **Gallery stays an experiment in the docs' wording.** The ruling settled which version, not whether a 3D room earns its place or holds on middling hardware, and the port's portability exception is granted to an experiment only. The package description, the Docs page and `components.md` keep the word.
- **Node and npm leave the build container** (`nodejs npm` in `build/Containerfile`, the `web/package.json` step and the `zyme-npm-cache` volume in `zbuild`): `zyme-gallery-web` was the only crate with a `web/package.json`, and nothing else in the tree calls either.
- **The web wrap's findings are kept as one short history section** in `apps/gallery.md` §6: what it was, that it worked unrewritten, what the engine cost (293 MB, 93 packages), the other engines' sizes, the DMA-BUF fault. Its routes, window details and how-to-measure steps are dropped (they describe code that is gone; git has them). The measurements table is the port's alone.
- **`apps/gallery.md` §2 is one flat list** now that there is one Gallery, so the references to "§2.2" in the port crates' `Cargo.toml` and `rustfmt.toml` comments become "§2". Comments only; no port code changes.
- **Nothing cleans up a machine's `gallery-web` entry or `gallery-web.json`**: no code wrote them but the deleted crate, so they simply stop being written; no migration is added.

Files:
- `crates/zyme-gallery-web/` (deleted)
- `build/zbuild`, `build/Containerfile`, `build/meta/zyme-desktop/DEBIAN/control`
- `Cargo.lock`, `.gitignore`
- `apps/gallery.md`, `components.md`, `decisions-log.md`, `core/distro.md`
- `crates/zyme-gallery/` (`Cargo.toml` comment, `docs/gallery/index.md`, a doc comment in `src/zyme.rs`, `rustfmt.toml` comment)
- `crates/zyme-gallery-core/`, `crates/zyme-gallery-render/` (`Cargo.toml` and `rustfmt.toml` comments)

## [306] #525 — Orb: a voronoi orb viewer for big picture folders, in its own wgpu window, opened from Files too (2026-11-18)

**What:** A new app, `zyme-orb` 0.1.0: a Rust and WGSL port of the three.js viewer in `stewratt/cynthia_voronoi_site`. A folder's pictures fill embossed, round-cornered voronoi cells on an endless plane under a lens; drag to move, click for Look, right-click Copy or Ctrl+C for the shared file clipboard, Tab for live controls and named presets. Files 0.30.0 offers **Open in Orb** in the folder menu where Orb is installed.

**Where:** burn/2026-11-18-dump via PR #536

**Choices:**
- **The exception, as ruled:** its own winit + wgpu window, not Slint through `zyme_app::init`; said plainly in `apps/orb.md`, the rule in `CONTEXT.md` §4.5 untouched, no precedent. Not added to `zyme-desktop`. No new crate in `Cargo.lock`: `winit`, `wgpu`, `bytemuck`, `pollster`, `image` at Gallery's versions.
- **Its own voronoi, no crate:** each cell is a box round its seed clipped by the bisector with every other seed on a 3 × 3 wrap, the gap cut in the same pass (so a thin cell can't turn inside out). The seeded generator, the seeds' grid and the picture hash are the source's to the bit.
- **Two departures from the source as it runs, both on purpose:** the emboss is lit from the top left as the issue says (the source's vector is written for y down but WebGL's derivative runs y up, so it lights top and right); and pictures are shown as they are (the source writes linear colour to an sRGB canvas, darkening them).
- **Decided where the issue left it open:** name Orb, glyph `Or`; cell-count floor 6; Tab for the panel, arrows or a drag on a bar, R to reset; presets named by typing (S, a name, Enter), kept with the last look in `<config>/zyme/orb.json`; thumbnails `zyme-thumbs`' 256 px (the shared cache) in one 256-layer texture array, least-recently-seen out, never one in view; the folder read once on start.
- **Added beyond the spec:** `--screenshot OUT.png [FOLDER]` (one frame drawn with no window; how the look was checked here without a person at the pointer) and `--panel`. Files finds Orb by its `.desktop` file through `zyme_io::installed`, once as its window opens. The bench's numbers are in `apps/orb.md` §6 (the build host only; the Surface Laptop 3's row is owed); the real window's drag, click, Copy and panel were not driven by hand.

**Files:** `crates/zyme-orb/` (new: `Cargo.toml`, `zyme-orb.desktop`, `docs/orb/index.md`, `src/{main,tile,lens,mesh,look,orb,panel,pictures,render,cells.wgsl,gpu,window,bench,shot,font}`), `crates/zyme-files/{Cargo.toml,src/orb.rs,src/main.rs,src/panes.rs,src/run.rs,src/wire.rs,src/tests.rs,ui/app.slint}`, `apps/orb.md` (new), `apps/files.md`, `components.md`, `Cargo.lock`.

## [286] #500 — Brushes: smooth strokes with tight spacing, flow, and Photoshop-style jitter, in the shared engine (2026-11-18)
What: Every revealing brush (Blur, Noise, Erase, Z's mask Brush) lays its dabs along a curve through the pointer's samples, spaced 1–200% of the size (10% to start, Round included), each adding its Flow, with per-dab dynamics (Size jitter, Scatter, Flow jitter, and for a mask tip Angle, Angle jitter, Follow stroke) set from one shared panel and kept per tool. zyme-canvas 0.45.0, zyme-app 0.32.0, zyme-z 0.52.0, zyme-promise 0.30.0.
Where: burn/2026-11-18-dump via PR #535
Choices:
- The item the spec left open: a settings file that already holds a spacing keeps it, the old 25% included, as the person's own choice; no one-time reset. Only a missing key reads as the new 10% (`a_settings_file_from_before_loads_with_its_tips_and_spacing`).
- The curve is a centripetal Catmull-Rom (uniform overshoots when samples are unevenly apart), given as steps of at most 2 px that the existing `Spacing` walks. It runs one sample behind, so `Canvas::release` lays the last stretch (`Reveal::finish`) and the redraw every app already makes after a release shows it. Angle is anticlockwise, as Photoshop's; a stroke's first dab heads rightwards; Scatter has no "both axes" switch; Smudge and Quick are untouched.
- The panel is `@zyme`'s `ZBrushSettings`, opened by a **Dynamics ▾** button beside the Brushes menu's, with a Reset; Angle's three grey with Round. Its numbers and the options bar's Spacing live in one Slint global, `ZBrush`, filled and read by `zyme_canvas::brush_glue!`, so Z and Promise can't read a slider differently. `Brushes::spacing`/`keep_spacing` became `apply`/`keep` (spacing, flow and dynamics together).
- Speed: a move's dabs are laid together (each adds to the tiles' masks, then every pixel under them is mixed once; the bands sized by all the dabs; full pixels passed over; no divide per pixel). The picture is the same to a step a channel, and it is what lets the 1% end hold 60 fps on the dev box, so the minimum stays 1%; the largest soft brush has under 1 ms of room there, and the Surface is owed (`core/performance.md`).
- `zyme-z --bench` gains an "Erase big" row (300 px on screen, full softness) and `ZYME_BENCH_SPACING` to run every revealing brush at another spacing. Numbers are the dev box's, offscreen, medians of three interleaved runs. Two existing tests changed with the behaviour: one canvas test redraws after its release, and Z's masks test reads the mask where a denser soft stroke now reaches.
Files: crates/zyme-canvas/src/{brush,reveal,canvas,tips,glue,tool,smudge,lib}.rs, crates/zyme-canvas/src/canvas/tests.rs, crates/zyme-app/ui/controls.slint, crates/zyme-z/{src/{main,perf,tests}.rs,ui/app.slint,docs/z/{blur,noise,erase,brush}.md}, crates/zyme-promise/{src/main.rs,ui/app.slint,docs/promise/{blur,noise,erase}.md}, the four crates' Cargo.toml, Cargo.lock, core/{canvas,performance,brush-format}.md, apps/{z,promise}.md, components.md

## [289] #506 — Impress: the host can switch the theme prompt off, and the prompts live in a file people can edit (2026-11-18)

**What:** Impress's Settings has a THEME PROMPT switch (the host's, on by default, `prompts` in `impress.json`): off, a round is dealt with no theme and its place is empty on every machine. The themes a host draws from are `impress-prompts.txt` beside `impress.json`, opened from Settings in the default text editor and made with the 40 built-ins the first time. zyme-impress 0.5.0.

**Where:** burn/2026-11-18-dump via PR #532

**Choices:**
- The wire stays at version 2: a round with no theme is an empty `theme` in the deal's head, which the frame could always carry, and the building and showing already left the place empty for one. `View::theme` reads it as `None`, so the lobby line drops it too.
- The file is `impress-prompts.txt`: `.txt` so the session's default for text (Write) opens it, through `zyme_filing::opener::open` as Files does (`zyme-filing` linked, an existing workspace crate). It's read at every deal, so a prompt written mid-game is in the next round's draw.
- A prompt is trimmed and cut at 80 characters (`themes::MAX_PROMPT`); a list of one repeats, since there's no other to give. An existing file is never made over, an emptied one included.
- The host's window picks the theme (`Game::next_theme`) and hands it to `deal::deal`, which no longer takes the rng and the last theme; rules and wire only carry the string.
- Settings' wording: "THEME PROMPT", On / Off with a Turn off / Turn on button (no switch control in `@zyme`, and adding one would touch `zyme-app`), then `impress-prompts.txt` with Open…. The host's results promise "a new theme" only with the prompt on.

**Files:** `crates/zyme-impress/src/{themes,lib,deal,join,wire,game,window,tests,window_tests}.rs`, `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/docs/impress/index.md`, `crates/zyme-impress/Cargo.toml`, `Cargo.lock`, `apps/impress.md`, `components.md`

## [297] #514 — Docs: a file manager section, and Show documentation on every folder's right-click (2026-11-18)

**What:** Right-clicking any folder (in Files, on the empty background of an open folder, and on a desktop icon) now ends with Show documentation, opening a new `files/file-manager` Docs page. Folders of Zyme's own kinds keep their kind's entry from [266].

**Where:** burn/2026-11-18-dump via PR #531

**Choices:**
- A new page, `files/file-manager`, rather than stretching `files/index`: the index stays the app's overview and links to it.
- The fallback lives in `zyme_filing::kinds::docs` (`FOLDER`), so Files and the desktop agree; `kinds::of` is unchanged and a plain folder is still no kind.
- Several selected things still offer nothing, as in [266]; ordinary files are unchanged.
- Versions bumped: `zyme-files` 0.29.0, `zyme-filing` 0.7.0, `zyme-shell` 0.23.0, with their `components.md` rows.

**Files:** `crates/zyme-filing/src/kinds.rs`, `crates/zyme-files/{src/panes.rs,src/tests.rs,ui/app.slint,docs/files/file-manager.md,docs/files/index.md}`, `crates/zyme-shell/src/desktop.rs`, `apps/files.md`, `apps/docs.md`, `core/shell.md`, `components.md`, three `Cargo.toml` and `Cargo.lock`.

## [285] #499 — Brush designer: import a picture at random with I, through the same stack (2026-11-18)
What: `I` (anywhere in the window but the name field) and a **random picture** button beside choose image… draw a picture at random from the designer's input folder with `zyme_io::Draw`, skipping every app's output, and land it through `cards::set_file` as a chosen or dropped one does, so the rest of the stack is kept. The designer joins `io.json` with an input and shows an input port in Nodes; `zyme-brush-designer` 0.6.0.
Where: burn/2026-11-18-dump via PR #523
Choices:
- Output: the entry is written with `~/Zyme` in and no output (as Gallery web's), then `Config::join` keeps it; `join` alone would make a `~/Brush Designer` output the designer never writes to. The `.desktop` declares `X-Zyme-Input` only.
- A drawn picture is exactly a chosen one: scale and offset reset to unframed, a `threshold` added only on an empty stack. Status wording is Shotgun's (empty, missing, unset, no home).
- Keys: one `FocusScope` around the whole window (focused on init) takes `I`/`i` without Ctrl, Meta or Alt; the name field takes every letter itself and the library list rejects all but Delete, so those keep working. The import code is its own `import.rs`, tested without a GPU.
- The button sits in the file row of the image card, next to choose image…, labelled "random picture"; `Recipe`, `Source` and `Op` derive `PartialEq` for the tests.
- Not done, as the issue says: no invert toggle on the threshold card, no rename.
Files: crates/zyme-brush-designer/{src/{import,main,recipe}.rs,ui/app.slint,docs/brush-designer/index.md,zyme-brush-designer.desktop,Cargo.toml}, Cargo.lock, core/brush-format.md, components.md

## [288] #505 — Impress: the results screen marks the winner with the lime alert border (2026-11-18)

**What:** Each winner's picture on the results screen is drawn larger and with a border in the theme's alarm hue, around the picture itself; a tie marks every winner.

**Where:** burn/2026-11-18-dump via PR #530

**Choices:**
- The hue is `Theme.alarm`, the one the clock's last 30 s and the picture count under 5 use.
- Border 4 px, winner's picture 136 px against 88 px; every row is 160 px tall so a winner fits without a variable-height list.
- The size and border come from two public pure functions on `App` (`result-picture-size`, `result-border`), so the test can check the alarm hue and a tie without a display.
- Names, means, the WINNER/YOURS label and the row's ink outline are unchanged. No version bump.

**Files:** `crates/zyme-impress/ui/app.slint`, `crates/zyme-impress/src/window_tests.rs`, `apps/impress.md`

## [287] #504 — Start menu: scrolls when its list is taller than the screen (2026-11-18)
What: The start menu is never taller than the space between the top bar and the taskbar; past that the app list scrolls (wheel, touchpad, a bar, Up/Down keeping the picked row in view) while the search field stays on top and POWER stays pinned at the bottom. Both shapes, and with the filtered list. zyme-shell 0.22.0.
Where: burn/2026-11-18-dump via PR #524
Choices:
- The limit is a `room` property on `StartMenu` (not `max-height`, which Rectangle already has), set by each shape: the layer-shell surface's height in `--panels`, the taskbar's top less the bar in the window shape.
- The bar is Settings' ([221]) hairline track and draggable thumb, copied into `start-menu.slint` as `ListScroll`: the two crates share no scroll control, and moving it to `@zyme` would touch `zyme-app`, outside this issue's footprint.
- Up/Down reveal through the row's own position (`picked`), scrolling just far enough; the first row goes back to the top so the APPS label shows; typing and reset scroll to the top.
- The confirm sheet is left as it was: short, in the list's place, and not scrolled.
- Tests: a 400px-high window with 30 apps (wheel and Up/Down reach the first and last app, POWER in view and not moved), and the session's menu surface at 300px.
Files: crates/zyme-shell/{ui/{start-menu,desktop,panels}.slint,src/ui_tests.rs,docs/shell/start-menu.md,Cargo.toml}, Cargo.lock, core/shell.md, components.md
## [239] #414 — Settings: the Pull server field in Network shows the whole URL (2026-11-18)
What: Settings ▸ Network's Pull server field takes the column's whole width under its heading, with Reset and Test under it, so the default address shows whole at the default size; a longer one scrolls with the caret, and hovering shows it whole in a tip. zyme-app 0.32.0 (`ZField` scrolls), zyme-settings 0.18.1. Closes #414.
Where: fix/239-pull-server-width
Choices:
- The cause: the field was a fixed 280px after a 120px URL label, and `ZField`'s `TextInput` never scrolled, so the rest of an address was cut and out of reach. The default needs more than the field could get beside the label and both buttons in the 511px column at 760 wide, so the label went (the PULL SERVER heading names it) and the buttons went under the field.
- Scrolling lives in `ZField`, not the Pull server's field, so every Zyme field gets it: the text's x follows the caret as Slint's own LineEdit does, held between the start showing and the end flush right, and the field clips at its edges. `ZField` also says `has-hover` (a `TouchArea` holding the text, which only watches) and `overflows`.
- The hover's form: no field showed overflow before; the nearest is Files' badge tip, a solid box under what's hovered, drawn over the window outside every layout, so the Pull server's tip is the same (mono, wrapped by character where the window is narrower than the address). A line in the page's layout was tried first and loops: its height would hang on the field's width, which hangs on the layout. Slint 1.18's `Tooltip` was passed over: no app uses one and it brings the std style's look.
- The tip clears when another area opens, as the field it belongs to goes.
Files: crates/zyme-app/{ui/controls.slint,Cargo.toml}, crates/zyme-settings/{ui/app.slint,src/tests.rs,Cargo.toml}, Cargo.lock, apps/settings.md, core/app-feel.md, components.md

## [283] #491 — Gallery: the Rust port of the walkable gallery, beside the web version (2026-11-18)
What: stewratt/zymeGallery's three Rust crates (at e1e2ae70b7) copied unchanged as `zyme-gallery-core`, `zyme-gallery-render` and `zyme-gallery` ("Gallery"), its own winit/wgpu window showing the io.json input `gallery`, followed live; in `zyme-desktop` 0.15.0 beside Gallery (web). An experiment, and the portability rule's accepted exception as [282] is. Closes #491.
Where: experiment/283-gallery-rust
Choices:
- Lints: the port's two (`unsafe_code` forbid, `clippy::unwrap_used` deny) as each crate's own `[lints]`, since the workspace has none; a `rustfmt.toml` with rustfmt's defaults in each crate keeps the port's formatting byte for byte; the crates reach each other as renamed path dependencies (`gallery-core = { package = "zyme-gallery-core" }`), so no `use` line changed. `pollster` is the workspace's 1 (the port had 0.4).
- The folder: `src/zyme.rs`'s `ZymeSource` reads io.json (entry written with `~/Zyme` in and no output, as [282]'s) and hands the folder to the port's own `FolderSource`; io.json is looked at every 500 ms and a rewire reports the old pictures removed and the new ones added. A FOLDER on the command line (`--bench ~/Zyme` included) is the port as it was.
- The room is not shared with Gallery (web): it's `<config>/zyme/gallery-room.json` through the port's `FileStateStore` (the same version-1 document, but the web wrap nests it in `gallery-web.json` and two apps open at once would overwrite each other). Copies in `<cache>/zyme/gallery`.
- Glyph `Ga`, app_id `zyme-gallery` (winit's Wayland `with_name`), title "Gallery"; the textures copied into the crate (`textures/`, not shared with the web crate, so either can be reverted alone); `floorplan.webp` isn't copied, since the port doesn't load it.
- Measured on the build host only (RTX 3090 Ti, Vulkan): GL found no adapter there; the VM, the Surface Laptop 3 and every web-side frame time stay owed (`apps/gallery.md` §6).
Files: crates/zyme-gallery{,-core,-render}/ (src/, Cargo.toml, rustfmt.toml), crates/zyme-gallery/{src/{zyme,main,window,args,assets}.rs,textures/,docs/gallery/index.md,zyme-gallery.desktop}, crates/zyme-gallery-web/docs/gallery-web/index.md, Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, apps/gallery.md, components.md

## [282] #482 — Gallery: the walkable 3D gallery wrapped as an app, its web code unchanged (2026-11-17)
What: A new crate `zyme-gallery-web`, "Gallery (web)": zymeGallery's web code copied unchanged into `web/` (at e1e2ae70b7), built by `vite build` in zbuild's container, served by a small Rust server (the Vite plugin's four routes) in one bare WebKitGTK window; in `zyme-desktop` 0.14.0. An experiment, and the portability rule's accepted exception. Closes #482.
Where: experiment/282-gallery-web
Choices:
- The engine is WebKitGTK 4.1 (GTK 3), opened at run time with `libloading` (about twenty C calls) rather than linked, so cargo, CI and `zbuild check` need neither it nor Node; weighed against WebKitGTK 6.0, Qt WebEngine, Cog and a kiosk browser by size and by having a say over the window (`apps/gallery.md` §2.1, §6).
- HTTP by hand on std's `TcpListener` (a thread per connection, `Connection: close`) and the folder looked at every 400 ms rather than inotify: no HTTP or watcher crate. The tiers are lossless WebP (all the `image` crate writes), cached by an MD5 of path, time, size and tier, at most four made at once.
- The room is kept as `room` in `<config>/zyme/gallery-web.json` (`zyme_io::settings`). The app writes its own `io.json` entry (input `~/Zyme`, no output) instead of `Config::join`, which would make it an output folder.
- Closing the window sends the page to `about:blank` first (so `pagehide` beacons the last save), then quits 1.5 s later; the right-click menu and any navigation off the server are refused; pointer lock is allowed, other permissions refused. `--serve` runs the server alone for a browser. Glyph `Gw`.
- `web/vite.config.js` is Zyme's own (only `build.target: 'esnext'`, for Rapier's top-level await), since zymeGallery's loaded the plugin. Measured here: the package (6.1 MB) and engine (293 MB with recommends) from the trixie container; frame times are owed (`apps/gallery.md` §6).
Files: crates/zyme-gallery-web/{src/{lib,main,server,http,folder,tiers,watch,state,window,tests}.rs,web/ (and web/SOURCE),docs/gallery-web/index.md,zyme-gallery-web.desktop,Cargo.toml}, Cargo.lock, build/{zbuild,Containerfile}, build/meta/zyme-desktop/DEBIAN/control, apps/gallery.md, core/distro.md, components.md, .gitignore

## [284] #497 — Impress: a test that assumes the order players were seated in fails at random (2026-11-18)
What: `three_machines_play_two_rounds_end_to_end` now seats bo before cy joins, so its seat-ordered wins tally can't flip. The host's own player is now seat 0 by construction (the lobby's "Waiting for <host>" and host mark read seat 0), where before it was only by timing. zyme-impress 0.4.1. Closes #497.
Where: fix/284-impress-seat-order-test
Choices:
- The test fix joins one at a time (wait for 2 seated, then cy joins), as the lobby test already does, rather than comparing an unordered tally: the seat order is then known, so the other assertions keep it too. No other test joins concurrently: `tests.rs`'s `Player::join` returns only once seated.
- Host name: seat 0 was not guaranteed. `Host::open` listens and starts the beacon before the host's own player's loopback join, so a fast machine could sit first. The wire marks no seat as host (the window's `host` flag is `at == 0`), so rather than change the wire the host's table holds a hello from off this machine while the table is empty, until a loopback player is seated, then answers held hellos in order. One person per machine makes the only loopback player of a real round the host's own.
- Covered by a unit test in `host.rs` driving `Seats` directly (a remote hello first, one gone while held, then the host's own), since a non-loopback peer can't be made in a test.
- Version bumped to 0.4.1: what a joiner can see (the host's name) can differ from before in that race.
Files: crates/zyme-impress/{src/{host,game,window,window_tests}.rs,Cargo.toml}, Cargo.lock, apps/impress.md, components.md

## [281] #481 — Nodes: show when one folder sits inside another, and whether it is read or skipped (2026-11-17)
What: A folder node inside another folder node is joined to its nearest parent on the graph by a dotted containment line (not a wire, under the wires, layout untouched), barred and broken at the parent's end when the parent's readers skip it; hovering the line or either folder says "Inside ~/Zyme, and read with it" or "…but skipped: it is Promise's output". zyme-nodes 0.11.0. Closes #481.
Where: fix/281-nodes-containment
Choices:
- The skipped mark: the line stops 8px short of the parent's box at an 8px bar across it; a read child's dots run right up to the edge. Dots are 2px every 6px in the graph's pixels, drawn as `M … L …` strokes in one boxed, `fill`-fitted `Path` as a wire is ([272]); the line runs straight between the boxes' middles, only between their edges, and isn't drawn while the boxes overlap.
- The hover is the status line, as [269]'s ports use: the child (and the line, within a wire's 6 screen pixels, measured in Rust from the canvas's hover position) says the spec's line; the parent says each folder inside it named ("~/Zyme/Promise is inside ~/Zyme, but skipped: …"), joined by semicolons. A port's words, then a folder's, then a line's, win over the last status.
- Skipped follows the walk exactly: the first folder on the way down (child included) that is a real app's output in `io.json`, `~/Zyme/shapes`, or a dot folder; a folder between the two is named ("~/Zyme/.cache is hidden"), a shared output names both apps. A possible app's default output isn't skipped, as `Config::skipped` doesn't skip it.
- Nesting is `Path::starts_with` on the paths as written, so it's by component (`~/Zyme2` isn't inside `~/Zyme`); the messages are built in `graph.rs` from the nodes' `~` paths, so the model carries them and tests need no window.
Files: crates/zyme-nodes/{src/{graph,layout,main}.rs,ui/app.slint,docs/nodes/index.md,Cargo.toml}, Cargo.lock, apps/nodes.md, components.md

## [280] #480 — Impress: the showing, stars, results and the next round (2026-11-17)
What: Impress's end of a round: each picture full-window on every machine in the host's order, nameless, 1–5 stars by click or keys (none for your own), the results ranked with the winner and yours marked, the winner kept in every player's output folder, the host's Next round and End, and a wins tally in the results and the lobby. zyme-impress 0.4.0. Closes #480.
Where: feature/280-impress-showing
Choices:
- The showing keeps the library's 15 s a picture, timed only (no host stepping): it already moves on once everyone has rated. Its time left is counted on each machine from when the picture came; the picture is read and put up once.
- The library grows what the spec needed: a seat's `wins` tallied at each results (a tie a win each, gone with a player who leaves), every picture's PNG with the results (so a late joiner sees them all), `Host::end_game` back to the lobby with the tally kept, a theme never the last; wire version 2.
- The winner is kept as `impress-win-<stamp>.png` beside your own (`join::keep_winners`), each in a tie, never your own twice; a player waiting at the table keeps it too.
- Results layout: one row per picture (thumbnail, name, WINNER / YOURS, mean to one place or "no stars", votes), highest first, unrated last, equals in showing order; WINS SO FAR, Next round and End at the right. Stars are drawn `Path`s, not a glyph.
- End returns everyone to the lobby with the wins shown; Start begins again from there, and Leave still closes the round.
Files: crates/zyme-impress/{src/{rules,wire,host,join,deal,themes,tests,game,showing,building,window,window_tests,main}.rs,ui/app.slint,docs/impress/index.md,Cargo.toml}, Cargo.lock, apps/impress.md, components.md

## [279] #479 — Impress: the building phase on Z's canvas, 5 pictures and the host's clock (2026-11-17)
What: Impress's building screen: Z's canvas (`zyme-canvas`, `canvas_glue!`) cut down to Move, Erase, layer order, delete, undo and redo, only the 5 dealt pictures placed from a strip, the theme and the host's clock. Done, or the host's time's up, hands in the flattened PNG through `Player::done`, then "Waiting for the others". zyme-impress 0.3.0. Closes #479.
Where: feature/279-impress-building
Choices:
- The canvas is 2000 × 2000, Z's default canvas's long side; a picture lands centred, fitted as Z lands one (65% at most), each click a new layer above the current one.
- Two tools, Move (Z's with turn, distort and the double-click pick) and Erase; Z's keys that carry over are V, E, Mod+Z / Mod+Shift+Z, Mod+] / Mod+[ (Shift to top and bottom), Delete or Backspace for the layer, `[ ]`, Space/Ctrl pan, `0` fit, Esc. No drops, paste, import, open or save.
- Layout in Z's places: round, theme, clock and Done along the top; tools at the left; LAYERS at the right (pick, Up, Down, Delete); the strip of thumbnails under the canvas. The clock is the host's last word, rounded up, alarm hue from 0:30; the building block is always there and only shown, so the view keeps its size between rounds.
- `Game` holds the canvas (`canvas`, which `canvas_glue!` reaches), so the canvas and the round share one `RefCell`; a deal clears it, time's up hands in after letting a drag under way land, and the canvas shuts once handed in.
- A player waiting for the next round, and everyone after time's up, still see the lobby's round line until [280] gives the showing a screen.
Files: crates/zyme-impress/{src/{building,game,window,window_tests,main}.rs,ui/app.slint,docs/impress/index.md,Cargo.toml}, Cargo.lock, apps/impress.md, components.md

## [278] #478 — Impress: the app, hosting, finding and joining a round, and the lobby (2026-11-17)
What: Impress's window through `zyme_app::init`: a name on first run, the opening screen (Host a round, the rounds heard on the network joined with a click, Join by address) and the lobby (who is in; the host's address, picture count and Start from 2). Settings has the name and the `io.json` folders. zyme-impress 0.2.0, in `zyme-desktop` 0.13.0. Closes #478.
Where: feature/278-impress-lobby
Choices:
- The screens are a Slint `Screen` enum drawn from `src/game.rs` (`Game`, no Slint, tested with a host and a joiner over loopback); [279] and [280] add a value and a block each. The glyph stays `Im`, already in the `.desktop` file from [277].
- Layout after Matte: the IMPRESS mark, the status line and Settings along the top, the settings panel at the right (name, then the folders); each screen a single column, the rounds and seats as rows, the host first in the lobby (its own player is always seated first) and marked.
- The finder listens on its own thread and hands over the list twice a second; joining runs on a thread too, and a 100 ms tick picks up the join and the table's events, so the window never waits on the network. The host's picture count is redone on entering, on an `io.json` change and every 2 s in its lobby.
- Join by address takes `ip:port`, a bare address (port 47277) or a host name; a refusal, a lost connection or an unreachable host goes back to the opening screen with the library's own words in the alarm hue. A Leave button, which for the host closes the round for all.
- Until [279], a started round shows in the lobby as one line (round, theme, time left or phase); Start reads the deal's own refusal into the status line when the folder has under 5 pictures.
Files: crates/zyme-impress/{src/{main,game,window,window_tests}.rs,ui/app.slint,docs/impress/index.md,Cargo.toml}, Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, apps/impress.md, components.md

## [277] #477 — Impress: a round's rules and how machines talk, playable with no window (2026-11-17)
What: A new app crate `zyme-impress` whose round is a Slint-free library: the table's rules (`rules`), length-prefixed frames over plain TCP (`wire`), a host that plays (`host`), players (`join`, with a `View` for the window), UDP beacons (`find`) and the deal (`deal`, `zyme_io::Draw`). Tests play whole rounds over loopback. Closes #477.
Where: feature/277-impress-round
Choices:
- Frames are `u32 head length | JSON head | u32 count | (u32 length | bytes)…`, pictures as raw bytes beside the JSON; TCP port 47277 (any free one if taken), beacons a JSON datagram broadcast once a second on UDP 47278 (std only, no mDNS crate). Ping every 2 s, gone after 10 s quiet.
- Stars are given while each picture shows (15 s, or until all who can rate it have); after time's up the host waits up to 10 s for every canvas; at most 12 players; 40 themes. A `.zyme` dealt is flattened to a PNG; a folder with under 5 pictures can't deal.
- The host's own player joins over loopback like any other (`Host::local`), so one code path serves every player; dropping the `Host` closes every connection and each player hears "The host has gone, so the round is over."
- A late joiner sees the showing but is dealt nothing and can't hand in or rate; a name already seated gets a number (`ann 2`); the name lives under `name` in `impress.json`; the own picture is kept as `impress-<stamp>.png` before it's sent.
- The window stays the template's; the crate is packaged like every app but not in `zyme-desktop`, so the start menu doesn't list it until [278]. Its components row replaces "Social time-attack".
Files: crates/zyme-impress/ (new, with its Docs page), Cargo.lock, apps/impress.md, components.md, CONTEXT.md, decisions-log.md

## [275] #475 — Docs: a Command line page, and each tool's flags on its own page (2026-11-17)
What: A Docs page "Command line" (`shell/command-line`): the three ways to chain tools (Files and settings, Nodes, the terminal), `zyme-io`'s commands, each tool's `--run` line, and two worked examples, both run as written. Look's `--fullscreen` moved under the same "From the command line" heading Matte and Shotgun use. No behaviour changes. Closes #475.
Where: fix/275-docs-command-line
Choices:
- In the `shell` group (the system's own pages, "The desktop"), id `shell/command-line`, shipped by `zyme-shell`'s existing `docs/shell/*` asset line; linked from `shell/index`'s pieces and from Matte's and Shotgun's command-line sections.
- The heading stays "From the command line", as Matte and Shotgun already had it; Look gains it with its usage line (`zyme-look [--fullscreen] [<picture>]`), `--order` left out as plumbing.
- The page lists Shotgun's `--run` line shortened (`...`) and points to the tool's page for every flag, so the flags live in one place.
- The loop example uses Shotgun (no model needed) with `--count` left at its default; the `zyme-io set` version ends with `zyme-io reset shotgun` so the folders end at their defaults.
- Examples run on the host's debug build against a scratch HOME and XDG_CONFIG_HOME (Matte's model from the real cache), not in the VM.
Files: crates/zyme-shell/docs/shell/{command-line,index}.md, crates/zyme-{look,matte,shotgun}/docs/*/index.md, apps/docs.md, core/shell.md

## [274] #474 — Shotgun: run without the window, its parameters as flags (2026-11-17)
What: `zyme-shotgun --run <file|folder|->` blasts every picture and exports its crops with no window and no Slint, in Matte's shape (`src/run.rs`); every window setting is a flag with its default and limits, `--seed` repeats a blast, each crop's path goes to stdout, `io.json` is only read. zyme-shotgun 0.6.0. Closes #474.
Where: feature/274-shotgun-run
Choices:
- Flags named after the window's labels: `--min`/`--max` in percent of the short side (2–100, a trailing `%` allowed), `--choke` 0–1, and `--aim <x>,<y>` in percent of the picture's width and height (a pixel point wouldn't carry across a folder of different sizes). `--choke` without `--aim` does nothing, as in the window. A value out of range is a usage error (exit 2), not clamped.
- `--seed n` lays every picture's blast from that one seed; without it each picture's fresh seed is printed on stderr (`zyme-shotgun: a.png: --seed N`) so a good blast can be repeated. Crops keep the window's names (`<source>-<stamp>-NN.png`), so a repeated run writes the same pixels under a new stamp, never overwriting.
- No `--out`: Shotgun's output read from `io.json` without joining (no entry yet is `~/Shotgun`, made on write; unlinked is Home, as `export_folder`), so a run never writes `io.json`. Matte's run joins; it was left as is.
- `inputs` and `listed` are copied from Matte's run rather than moved into `zyme-io`, to keep the issue to one crate. Matte's `--run` already prints its written paths one a line, so the two pipe with no change to Matte.
- The window's `main` became `window()`; `main` returns an `ExitCode` and dispatches on any argument, as Matte's.
Files: crates/zyme-shotgun/{src/{run,main,tests}.rs,docs/shotgun/index.md,Cargo.toml}, Cargo.lock, apps/shotgun.md, components.md

## [273] #473 — zyme-io: read and swap an app's folders from the terminal (2026-11-17)
What: A `zyme-io` command (the zyme-io crate's binary, no window, no new dependencies) lists, gets, sets, unsets and resets each app's folders in `io.json` through `Watch`, as Files and Nodes write them, so open windows follow within a second. Packaged as `zyme-io` and in `zyme-desktop`'s depends. Closes #473.
Where: fix/273-zyme-io-command
Choices:
- The binary is `src/main.rs` beside the library, packaged by giving the crate `[package.metadata.deb]` (only `usr/bin/zyme-io`); apps that link the library never build it. zyme-io 0.13.0, zyme-desktop 0.12.0.
- `in`/`out` also accept `input`/`output`. `list` pads the app and input columns (`z    in ~/Zyme  out ~/Z`), says Home as `~`, and shows only the apps in `io.json`; `-` is an unlinked folder or an input the app doesn't take. `--json` prints the entries exactly as `io.json` has them.
- `get` of an unlinked folder prints nothing on stdout and exits 1 with a line on stderr; `get`/`unset` of an installed app that never ran, and `get`/`unset` of an input an app doesn't take, are refusals too (exit 1). Only `set` and `reset` commit a never-run app, at its declared defaults.
- `reset` writes both defaults in one change (not two `Watch::set`s), so a window never sees half of it, and makes the default folders as joining does.
- A relative folder is joined to the current directory as given (no `..` folding, no `~` expansion of a quoted path: the shell does that).
Files: crates/zyme-io/{src/main.rs,src/lib.rs,Cargo.toml}, Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, components.md, core/distro.md

## [272] #472 — Nodes: wires stop short of their ports until a node is clicked (2026-11-17)
What: Reproduced on master: a level wire (app and output in one row, a 2px-tall box) was drawn half length, centred, because Slint fits a Path's viewbox into its box less the stroke with `contain`. Each wire's box is now a hairline bigger, half each side, fitted with `fill`: scaled by exactly the zoom, ends on the ports' middles from the first frame. Closes #472.
Where: fix/272-nodes-wire-gap
Choices:
- Fixed in `ui/app.slint` (the box and `fit`), not the model: the 1px margin `layout::curve_between` adds stays, and no Rust model changes, so pan and zoom still touch no model. The wire in flight gets the same box.
- The test models Slint 1.18's Path fit (`fitted_path_events` and lyon's `fit_box`) over `curve`'s own commands, level, off level and steep at 25% to 300%, and shows the old box leaving the gap; Slint's testing backend can't read a drawn path's points.
- Checked by eye on this machine with a copy of `io.json` in a scratch config: the gap before, the level wire touching both ports after.
- No version bump: a drawing fix, nothing to name.
Files: crates/zyme-nodes/{ui/app.slint,src/layout.rs}, apps/nodes.md

## [271] #471 — Nodes: add a folder from empty space, chosen in the file browser (2026-11-17)
What: In Nodes a double-click on empty space, its right-click ▸ Add folder… or the toolbar's Add folder… opens Files' folder picker in Home; the folder chosen is a node there with no wires, listed in `nodes.json` so it stays between runs until its right-click ▸ Remove from Nodes. The new-folder strip gains Choose a folder…, which wires a folder chosen anywhere. Closes #471.
Where: fix/271-nodes-add-folder
Choices:
- `nodes.json` lists added folders under `"added": [path, …]` (a set, written only when non-empty, so older files read the same); Re-arrange keeps it. A folder added that has gone from disk is drawn missing, in the alarm hue, as a real app's missing folder is.
- Starting the picker in Home needed a new `zyme_app::pick_folder_in(title, start)` (passes Files' `[PATH]`; `pick_folder` starts in Files' own default). zyme-app 0.31.0, zyme-nodes 0.10.0.
- Toolbar button "Add folder…", left of Re-arrange. Adding a folder already on the graph (added, or used by an app) adds nothing: the view centres on it and the status line says so.
- Remove from Nodes is offered only for an added folder no wire uses; right-clicking a wired added folder says why on the status line. A folder chosen from the wire strip is wired but not added to the list (it's there because an app uses it).
- The strip's picker is titled "A folder for Promise's output" and starts in Home; a folder chosen after the question changed or was cancelled wires nothing.
Files: crates/zyme-nodes/{src/{main,graph,positions,camera}.rs,ui/app.slint,docs/nodes/index.md,Cargo.toml}, crates/zyme-app/{src/lib.rs,Cargo.toml}, apps/nodes.md, components.md

## [270] #470 — Nodes and I/O config: a wire can be removed, leaving the app unlinked (2026-11-17)
What: In Nodes a click picks a wire (in ink); Delete, Backspace or right-click ▸ Remove wire takes that folder out of the app's `io.json` entry (`Watch::unset`), leaving it unlinked with its port free. `join` no longer refills a missing input; an unlinked input draws nothing, an unlinked output saves from Home. Closes #470.
Where: feature/270-unlink-wire
Choices:
- `Folders::output` is `Option<PathBuf>` like the input (absent key = unlinked). `AppIo::output()` still returns a `PathBuf`, Home when unlinked; a new `AppIo::export_folder()` (the output as set, else Home) serves Z's, Promise's, Shotgun's and Matte's exports. Viz, with no settings panel, just saves from Home.
- What an app takes: `AppIo` keeps `join`'s `takes_input`; `Watch` carries the `.desktop` declarations (`Watch::new` reads them, `Watch::declaring` takes them) and `Watch::takes` says input = entry has one or declared, output = any app with an entry (every join gives one). Nodes and Files' menus use it, so an unlinked role keeps its port and its "Use as … for ▸" item.
- An entry written before this with no input for an input-taking app reads as unlinked: the file can't tell the two apart, and the declaration-not-fields rule says so.
- Hit distance 6 screen pixels at any zoom (`layout::WIRE_REACH`), the cubic measured as 32 straight steps, nearest wire wins; a press moving under 4px is a click, else a pan. The pick is kept by (app, role) across rebuilds. A possible wire can't be picked; the status line says why.
- Settings panels show "not set" with an alarm note; app → app wiring from an unlinked output is refused ("that app saves into no folder"). Bumped zyme-io 0.12.0, zyme-nodes 0.9.0, zyme-files 0.28.0, zyme-canvas 0.44.0, zyme-z 0.51.0, zyme-promise 0.29.0, zyme-shotgun 0.5.0, zyme-matte 0.8.0.
Files: crates/zyme-io/src/config.rs, crates/zyme-nodes/{src/{main,graph,wiring,layout}.rs,ui/app.slint,docs/nodes/index.md}, crates/zyme-files/src/{roles,tests}.rs, crates/zyme-canvas/src/glue.rs, crates/zyme-{z,promise,shotgun,matte}/src/, crates/zyme-filing/src/kinds.rs, crates/*/Cargo.toml, apps/nodes.md, components.md, decisions-log.md

## [269] #469 — Nodes: every folder has both ports, and Nodes is a map (2026-11-17)
What: Every folder node has both ports (a free one ringed in `Theme.muted`), so an output folder's right port feeds the next app; ports say what they do on a new status line, a replaced wire is drawn quieter in flight and named after ("Shotgun now reads from ~/Promise, not ~/Zyme"), and the `OwnInput` refusal is gone. Records the ruling that Nodes is a map that runs nothing. zyme-nodes 0.8.0. Closes #469.
Where: fix/269-nodes-both-ports
Choices:
- An unused port is ringed in `Theme.muted`, as a possible node's ports are; whether a port is used comes from the wires (`Graph::wired`), not new fields on `Node`. An app's ports are unchanged (only the roles it has).
- The port hover words and the in-flight/after words share one status line along the bottom, Viz's (24px, `text-xs`, `Theme.muted`); a hovered port's words show unless a wire is in flight, which shows Rust's. No tooltip control was added.
- The status line also says a refusal's reason ("Refused: …"), a new-folder drop ("A new folder for Z's output"), and "already reads from" when the wire changes nothing; naming a new folder reports what it replaced too.
- A replaced wire reuses the possible wires' `Theme.line` via a new `WireView.replaced`. `wiring::check` drops its folder argument now that no folder is refused.
- No layout change: an app saving into its own input is the same two-node cycle as reading its own output, which the layout already breaks.
Files: crates/zyme-nodes/src/{graph,wiring,main}.rs, crates/zyme-nodes/ui/app.slint, crates/zyme-nodes/docs/nodes/index.md, crates/zyme-nodes/Cargo.toml, apps/nodes.md, decisions-log.md, components.md

## [267] #466 — Docs: Promise's constraint is forward motion, not fewer features (2026-11-17)
What: Records the author's ruling: Promise's constraint is forward motion (commitment, no going backwards), not the removal of features. Copy and Paste aren't against it; only undoing a paste would be. No code changes. Closes #466.
Where: fix/267-promise-forward-motion
Choices:
- The principle is [decided]; Copy and Paste of Promise's own pixels is a leaning in §3, since nothing is built.
- "No Copy; Paste only from Files" stays in §2 marked "as built, not as intended", so the piece file still describes the app.
- The old reason for No Copy (a copy before a risky gesture is a way back) is kept as the thing to weigh, not dropped.
Files: apps/promise.md, decisions-log.md

## [266] #447 — Files and desktop: Show documentation for Zyme's kinds of file (2026-11-17)
What: Right-click a `.zyme` piece, a Viz board, a `.zb` brush, an input or output folder or a cutout library, in Files or on the desktop: **Show documentation**, last under a line, opens Docs at `files/<kind>`. Five new `files/` pages, linked from `files/index`. Closes #447.
Where: fix/266-files-show-documentation
Choices:
- Kinds are told in `zyme_filing::kinds` (zyme-filing 0.6.0), shared by Files and the desktop, from what Files already knows: `.zb` bundles are brushes, a `.zyme` is a board or a piece by `opener::mime_type`, a folder named in `io.json` has a role, and a folder directly in `~/Zyme/cutouts` is a cutout library. A folder that is both is "input-output" (the badge Files shows); a link to one counts as the folder.
- Files offers it for the one thing selected, or with nothing selected for the open folder (as "Use as … for ▸" does), never in the trash or the pickers; the desktop for one icon selected alone. Both offer it only where `zyme_app::docs::exists` finds the page; a failure to start Docs goes on Files' status line.
- Menus reuse `@zyme`'s `ZDocs.line, ZDocs.item`. Slint can't append to an array, so Files' folder and own-folder menus and the desktop's icon menu each have a second copy ending with it, chosen while Rust names an entry (`docs-entry`, `ShellState.desktop-docs`).
- The desktop works the entry out on each selection change and reads `io.json` only when the icon is a folder (not a bundle).
- Pages say what each thing is, what opens it and where it comes from, from the piece files; a brush says nothing opens it with a double-click, which is so today. zyme-files 0.27.0, zyme-shell 0.21.0.
Files: crates/zyme-filing/src/{kinds,lib}.rs, crates/zyme-files/{src/{panes,wire,main,tests}.rs,ui/app.slint,docs/files/}, crates/zyme-shell/{src/{desktop,main,ui_tests}.rs,ui/{desktop-icons,state}.slint}, crates/*/Cargo.toml, apps/{files,docs}.md, core/shell.md, components.md

## [265] #446 — Z and Promise: Show documentation on a tool's right-click (2026-11-17)
What: Right-click any tile on Z's or Promise's tool bar: **Show documentation** opens Docs at that tool's entry (`z/<tool>`, `promise/<tool>`). A page per tool (what it does, its options, its keys; Promise's say what is permanent), linked from each app's index. Closes #446.
Where: feature/265-tools-show-documentation
Choices:
- The tiles had no right-click before, so each app gets `@zyme`'s existing `ZDocsMenu` (no new control); `ToolButton` gains `docs`, and a right-click picks no tool. Left click, Q and the options bar's kind dropdown are unchanged.
- Select's slot has one page (`z/select`, `promise/select`) covering every kind, not a page per kind: the kinds live in the options bar's dropdown, not on the tile. The mask Brush, on the bar only while a mask is targeted, gets `z/brush`.
- Entry names are the slots' stored names (`Slot::docs`, `Tool::docs`: `<slug>/<id>`), so a page can't drift from the tool it names; a test per app checks every slot has its page on disk, and a headless-window test drives the right-click.
- A failure to start Docs says so on the status line. The Keys sheets' Right-click row mentions it (Promise gains the row).
- zyme-z 0.49.0 → 0.50.0, zyme-promise 0.27.0 → 0.28.0 (a new right-click).
Files: crates/zyme-{z,promise}/ui/app.slint, crates/zyme-z/src/{main,toolbar,keys,tests}.rs, crates/zyme-promise/src/{main,tools,keys}.rs, crates/zyme-z/docs/z/, crates/zyme-promise/docs/promise/, apps/{z,promise,docs}.md, components.md

## [264] #445 — Start menu and desktop: Show documentation on right-click (2026-11-17)
What: Right-click an app in the start menu (one with a page), the top bar, a workspace cell, the taskbar or the start-menu logo: **Show documentation** opens Docs at its entry. The shell ships `shell/` entries (index, top-bar, workspaces, taskbar, start-menu). Closes #445.
Where: feature/264-shell-show-documentation
Choices:
- Shared in `@zyme` (zyme-app 0.30.0) for [265]/[266]: `ZDocs` (`ZDocs.item`, `ZDocs.line`, `ZDocs.id`, `ZDocs.label`) to end an existing menu's items, and `ZDocsMenu` (a ZMenu holding that one item; `open(entry, x, y)`, `show(entry)`, `close-on-leave`) where no menu exists.
- How the shell knows an app has a page: its `.desktop` file's name without `zyme-` is the entry (`zyme-z` → `z`), as Docs' own start-menu test names it, checked once with `zyme_app::docs::exists` at discovery; `AppEntry.docs` is "" without one, and a right-click then opens nothing.
- In the session the bars' menu lives inside the bar's own surface (one item fits in 44px; the taskbar's in its input region, not the headroom) and closes when the pointer leaves it, since those surfaces get no keyboard and hear no press elsewhere. Right-clicks on taskbar cells ask for `shell/taskbar`; choosing from the start menu closes it.
- A `shell/index` page ("The desktop") as the group's own, linking the four and covering the wallpaper's icons.
- `zyme-shell` 0.20.0 gains a cargo-deb `assets` list (the binary plus `docs/shell/*`).
Files: crates/zyme-app/ui/controls.slint, crates/zyme-shell/ui/{bar,taskbar,start-menu,desktop,panels,state,theme}.slint, crates/zyme-shell/src/{apps,main,ui_tests}.rs, crates/zyme-shell/docs/shell/, crates/zyme-shell/Cargo.toml, core/shell.md, apps/docs.md, components.md

## [263] #444 — Docs: a reader app, and the Markdown entries each app ships (2026-11-17)
What: A new app, Docs (`zyme-docs`, glyph `Do`, in `zyme-desktop` 0.11.0): entries grouped by app beside the page, a FIND filter, `zyme-docs <group>[/<entry>]` opening at an entry (an unknown one at the list, saying so); `zyme_app::docs` (`show`, `exists`, `find`) for [264]–[266]; an `index.md` for every start-menu app. Closes #444.
Where: feature/263-docs-reader
Choices:
- Rendering: pulldown-cmark (already in the lock through Slint's `StyledText`; `default-features = false`) cuts a page into blocks; headings, code blocks and lone pictures are drawn as blocks, every paragraph and list goes to Slint's `StyledText` (bold, italic, inline code, lists, links). What it can't take shows as plain text; a test fails if a shipped page would.
- Ids: `<group>/<entry>`, `<group>` alone = `<group>/index`, parts `[a-z0-9_-]`, `.md` dropped; links in pages are ids (`[Files](files)`), web links go nowhere. Found in `$XDG_DATA_HOME` then `$XDG_DATA_DIRS` `zyme/docs`, and in debug builds first in `crates/*/docs` and `build/meta/*/usr/share/zyme/docs`.
- Source layout: a crate's pages in `docs/<group>/`, installed by one cargo-deb asset line per group (`["docs/z/*", "usr/share/zyme/docs/z/", "644"]`); `build/meta` packages at their installed path (terminal 0.1.3, installer 0.1.1 bumped for the new file).
- One window per call: under Wayland a Docs window already open can't bring itself forward, so handing it the entry could look like nothing happened; no IPC. Search is a title/id filter on the list, `Ctrl + F`.
- Pages for Hello (in the start menu), Terminal and Install ZymeOS too. `zyme-app` 0.28.0 → 0.29.0.
Files: crates/zyme-docs/, crates/zyme-app/src/{docs,lib}.rs, crates/*/docs/, crates/*/Cargo.toml (assets), build/meta/{zyme-desktop,zyme-terminal,zyme-installer}/, apps/docs.md, components.md, CONTEXT.md

## [262] #443 — Write replaces mousepad in the image (2026-11-17)
What: `zyme-desktop` 0.10.0 depends on `zyme-write`, not `mousepad`; the session's `zyme-mimeapps.list` sends text to Write, and mousepad's start-menu entry, the `Zyme` GTK theme, GTK settings and gsettings defaults leave. Closes #443.
Where: fix/262-write-replaces-mousepad
Choices:
- Write takes mousepad's four types: `text/plain`, `text/markdown`, `application/json`, `application/toml`, as the session's defaults and in `zyme-write.desktop`'s `MimeType` (Look's and Viz's entries name exactly the types the list gives them). Files' opener still falls back to `text/plain` for other textual types.
- GTK theming removed outright: nothing else in the image is GTK (foot is the terminal, Calamares is Qt, `zyme-tools` is command-line). `zyme-desktop` now ships no files; its `conffiles` went with `settings.ini` (an upgraded system keeps that file as an obsolete conffile, harmless).
- The live build's `no-aspell` pin stays, its comment rewritten: it cost nothing, and without an ISO build it can't be shown that nothing else pulls enchant's aspell back in.
- `zyme-session` 0.13.0 → 0.13.1 (its shipped default for text changed); `zyme-write` stays 0.2.0. The Text editor row moved to components.md's Retired list.
- Tests and docs that used mousepad as an example now use Write or a neutral `org.example.Viewer`. The fresh-image check (no mousepad, a `.txt` opening in Write) was not run on a booted image.
Files: build/meta/zyme-desktop/, crates/zyme-session/{Cargo.toml,zyme-mimeapps.list,wayfire.ini}, crates/zyme-write/zyme-write.desktop, crates/zyme-{shell,filing}/src/, build/live/config/archives/no-aspell.pref.chroot, components.md, core/distro.md, apps/write.md

## [261] #442 — Write: find and replace, line numbers, word wrap (2026-11-17)
What: Write gets a find bar (Ctrl + F find next/previous, Ctrl + H replace and replace all, case switch), a line-number gutter and word wrap, both switched from a new View menu, on by default and remembered in `write.json`; with wrap on a wrapped line has one number. Closes #442.
Where: feature/261-write-find-gutter-wrap
Choices:
- Undo moved from the `TextInput` to Write (`src/history.rs`): the widget records single inserts/removals and wipes its history when text is set from outside, so it can't group Replace all. The page reports each edit's whole text, Rust diffs it into one step (typing runs together as the widget's did), and undo, redo, replace and replace all go through `act`, which hands the page its new text. Typing over a selection is now one step, not two.
- Wrapped gutter: a row per line, sized by a hidden `Text` of that line in the text's font, width and wrap (the same backend lays it out as the `TextInput`); lines kept per tab in Rust, only touched rows changed. With numbers off no rows are made. Not yet seen on Qt by hand, nor timed on a 1 MiB file.
- The bar sits under the text, above the status strip: FIND, field, `3 of 12`, `Aa`, ‹ ›, ×; REPLACE row with Replace and Replace all. Finds as typed; Enter next, Shift + Enter previous, Enter in REPLACE replaces, Esc closes, F3 / Shift + F3 anywhere. Replace all hands the keys back to the text so Ctrl + Z takes it back at once.
- Highlighting: the match found is selected (inverted, as any selection); other matches aren't marked, which `TextInput` can't do. Matches don't overlap; case-blind compares each character's lower case.
- `zyme-io` added for `zyme_io::settings` (`view: { numbers, wrap }`), as Z and Promise keep theirs. `zyme-write` 0.1.0 → 0.2.0.
Files: crates/zyme-write/{Cargo.toml,src/{main,doc,find,history,lines,view,tests}.rs,ui/app.slint}, Cargo.lock, apps/write.md, components.md

## [260] #441 — Write: a plain-text editor of our own, several files as tabs (2026-11-17)
What: A new app, Write (`zyme-write`, glyph `Wr`): plain UTF-8 text in tabs (Ctrl + T / W / Tab, one tab per file, a changed tab marked), New, Open…, Save, Save as… and `zyme-write FILE…`, refusing non-UTF-8, binary or over-1 MiB files; unsaved changes go through `@zyme`'s close sheet, tab by tab on window close. Not in `zyme-desktop` yet ([262]). Closes #441.
Where: feature/260-write-editor
Choices:
- Widget: Slint's own multi-line `TextInput` in a `Flickable`, drawn in `@zyme`'s tokens, not std-widgets' `TextEdit` (which takes Qt's style on Qt). A page per tab, kept while it's open, so each keeps its undo, caret and scroll; rows follow the tabs by id. It carries [261]: `set-selection-offsets` for find, a gutter in the same `Flickable`; a gutter beside *wrapped* text can't know where lines wrap.
- Size limit 1 MiB (the whole text is laid out again per edit; cheap hardware). A NUL counts as not text. Line endings: an all-CRLF file is edited as LF and written back CRLF, anything else as it is; a BOM is kept; so an untouched file saves byte for byte.
- `ZCloseSheet` takes its own `heading` and `line` (defaults unchanged for Z and Promise): Write says UNSAVED TEXT and names the file. `zyme-app` 0.27.0 → 0.28.0. Window close asks each changed tab in turn; Cancel stops; the last tab closed leaves an untitled one (Ctrl + W never closes the window).
- Menus: File (New Ctrl + T, Open…, Save, Save as…, Close tab), Edit (Undo, Redo, Cut, Copy, Paste, Select all, Keys…), Tabs (Next, Previous); a middle-click closes a tab. No wrap until [261]. A blank untitled tab is taken over by the next file opened; a command-line path not there yet opens empty and Save makes it.
- Save as offers `untitled.txt` (or the file itself) through Files' save picker, which keeps that extension. The `.desktop` is `Exec=zyme-write %F`, `Utility;TextEditor;`, `MimeType=text/plain;` (a candidate only; `zyme-mimeapps.list` is untouched).
Files: crates/zyme-write/{Cargo.toml,build.rs,zyme-write.desktop,src/{main,doc,tabs,tests}.rs,ui/app.slint}, crates/zyme-app/ui/controls.slint, crates/zyme-app/Cargo.toml, Cargo.lock, apps/write.md, components.md

## [259] #440 — Nodes: a folder node opens in Files and shows its picture count (2026-11-17)
What: A double-click on a folder node opens it in Files (a missing one does nothing), and each real folder shows its picture count at the end of its path line, counted off the UI thread and followed on the one-second tick. Closes #440.
Where: fix/259-nodes-folder-open-count
Choices:
- Counted as Files' FOLDER heading counts: entries directly in the folder, no dot files or folders, what `zyme_thumbs::can_thumbnail` takes (`zyme-thumbs` a new dependency, already in the tree through `zyme-filing`). Read through `listing::read`; a folder is recounted only when its `listing::Stamp` changes.
- Refresh: each one-second tick takes the last finished count and starts the next on its own thread if none is under way (`src/counts.rs`), so an added picture shows within about two seconds. No watcher, as Files and the desktop poll.
- Written as a bare number in full ("1204"), right-aligned on the path line in its mono `text-xs` `Theme.muted`: "12 pictures" doesn't fit beside a path in 152px. It hides with the path below 70%, being the same type.
- Files is started as `zyme-files <folder>`, found beside Nodes' executable or on `PATH` (as `zyme_app`'s picker finds it), kept local rather than adding API to `zyme-app`; the child is waited on by a thread so it never lingers as a zombie.
- Double-click is the node's own TouchArea `double-clicked`, so drags, port wires, middle and Space pans are untouched. `zyme-nodes` 0.6.0 → 0.7.0.
Files: crates/zyme-nodes/src/{counts,main}.rs, crates/zyme-nodes/ui/app.slint, crates/zyme-nodes/Cargo.toml, Cargo.lock, apps/nodes.md, components.md

## [258] #439 — Nodes: zoom and pan (2026-11-17)
What: Nodes gets a camera: Ctrl + wheel or a pinch zooms to the cursor, a plain wheel, empty-space drag, middle drag or Space + drag pans, `0` / View ▸ Fit the graph frames it; nodes drag and wires drop at any zoom, folder paths hide below 70%, and the view is kept in `nodes.json`. Closes #439.
Where: feature/258-nodes-zoom-pan
Choices:
- Camera local (`src/camera.rs`, Viz's shape: no clamp, fit never past 100%) on `zyme_canvas::camera`'s shared core (`wheel_zoom`, `zoomed_origin`, `panned`), as Look and Viz do; `zyme-canvas` is a new dependency. Rust keeps the camera; Slint draws graph coordinates through `zoom`, `pan-x`, `pan-y`, so a pan or zoom touches no model.
- Range 20%–200%, wheel steps at the canvases' rate; keys `0` (fit) and `1` (100% about the window's middle); a menu bar with one View menu (Fit the graph, Actual size, Re-arrange). Shift turns a mouse wheel sideways. Re-arrange now fits instead of resetting the pan.
- Paths hide below 70% (mono 11px under 8px); type, padding and ports scale with the zoom (ports no smaller than 5px, a port reaching at least 4 screen px for a dropped wire), hairlines and wires don't.
- The view is saved as `"view": {"zoom", "pan"}` in `nodes.json` when the window closes and with any position written; the first run opens at 100% as before. Positions stay in 100% graph coordinates.
- Middle-button pan over a node or port is forwarded from their TouchAreas (Slint gives the press to the topmost one); Space shows a pan overlay over everything until let go. Pinch through Slint's `ScaleRotateGestureHandler` (touch, and macOS trackpads). `zyme-nodes` 0.5.0 → 0.6.0.
Files: crates/zyme-nodes/src/{camera,main,layout,positions}.rs, crates/zyme-nodes/ui/app.slint, crates/zyme-nodes/Cargo.toml, Cargo.lock, apps/nodes.md, components.md

## [257] #438 — Nodes: wiring by hand, written as the wire is dropped (2026-11-17)
What: Nodes is editable: a wire dragged out of a port onto a folder, another app or empty space (a new folder, named in a strip, made in Home) writes `io.json` as it is let go, through `Watch::set`; wiring a possible app commits it, and refused wires snap back. Closes #438.
Where: feature/257-nodes-wiring
Choices:
- Look: the wire in flight is a hairline cubic in `Theme.ink` from port to pointer, over the nodes; a node under it that would take the wire gets an ink border, one that would refuse it an alarm border; ports show a crosshair. No Ctrl+Z: no other view onto `io.json` undoes, and a wire is redrawn as easily.
- Name prompt: Files' own strip under the toolbar ("NEW FOLDER for Promise's output, in Home", `ZField` prefilled "New folder", create / cancel), names checked by `zyme_filing::ops::check_name` (new dependency); a bad name or refused folder keeps the question with the reason in the alarm hue. A name already in Home is wired to as it is, and the new folder is placed where the wire was let go of.
- Beyond the Spec's kinds: an app's input dropped on another app reads that app's output (the Done-when gesture), and a folder's port dropped on an app is the reverse of app → folder. Dropping on an app's box counts as its matching port. Folder → folder is refused; let go over its own node is nothing.
- The folder wired to is made if missing for every wire, not only when committing a possible app, so a hand-drawn wire never draws a fresh alarm. A possible app is committed with two writes: its default entry (`Config::change`), then `Watch::set`.
- Pointer shape for [258]: ports report the offset from where they were pressed; Rust converts to graph coordinates and hit-tests (`layout::hit`). A graph change on the tick mid-wire drops the wire. `zyme-nodes` 0.4.0 → 0.5.0.
Files: crates/zyme-nodes/src/{wiring,main,layout,graph}.rs, crates/zyme-nodes/ui/app.slint, crates/zyme-nodes/Cargo.toml, Cargo.lock, apps/nodes.md, components.md

## [256] #437 — Nodes: every installed app shown with its possible inputs and outputs (2026-11-17)
What: Apps declare their folders in their `.desktop` files, and Nodes shows every installed app that declares one; an app not in `io.json` is a possible node, drawn fainter and wired to its default folders, and nothing is written until it joins. Closes #437.
Where: feature/256-nodes-possible-apps
Choices:
- Keys `X-Zyme-Input=true` and `X-Zyme-Output=true` (desktop-entry booleans) beside `X-Zyme-Glyph`: Z, Promise, Matte and Shotgun declare both, Viz an output only, matching each app's `Config::join(SLUG, takes_input)`. The slug is the file name without `zyme-`.
- The reading code lives in a new `zyme_io::installed` module (the XDG walk, `[Desktop Entry]` parsing, `declared()`); the shell's `apps.rs` now uses its walk and parser, so both read the same files. One small shift: an earlier directory's `.desktop` file now shadows a later one of the same name even if it isn't a Zyme app, which is the freedesktop rule.
- Possible is drawn in the theme's quieter tokens, not with opacity: no wash, `Theme.line` border, `Theme.muted` text and port rings, wires in `Theme.line`. A folder only possible apps use is possible when absent and real when it exists; any folder a real app uses that's absent stays in the alarm hue.
- Declarations are read once when Nodes opens; `io.json` is still followed every second. An app installed while Nodes is open shows next time.
- Versions: `zyme-io` 0.10.0 → 0.11.0 (new `installed` API), `zyme-nodes` 0.3.0 → 0.4.0. `zyme-shell` isn't bumped: same behaviour.
Files: crates/zyme-io/src/installed.rs, crates/zyme-io/src/lib.rs, crates/zyme-nodes/src/{graph,main,layout}.rs, crates/zyme-nodes/ui/app.slint, crates/zyme-shell/src/apps.rs, crates/zyme-{z,promise,matte,shotgun,viz}/*.desktop, apps/nodes.md, core/shell.md, components.md, Cargo.toml versions, Cargo.lock

## [255] #436 — Connections is renamed Nodes (2026-11-17)
What: Connections becomes Nodes throughout: crate, binary and package `zyme-nodes`, start-menu entry and window title Nodes, piece file `apps/nodes.md`; `zyme-desktop` depends on it, and the package Replaces and Conflicts `zyme-connections`. No behaviour changes, no alias. Closes #436.
Where: fix/255-rename-nodes
Choices:
- Glyph `No`: the first two letters, as every app's glyph is (`Co` was), and no other app uses it.
- Saved node positions start fresh: the settings file is `<config>/zyme/nodes.json` (named after the app, as `connections.json` was), and the old file isn't read, since only the author's machine has one and Re-arrange already gives the layout's places.
- Versions: `zyme-nodes` 0.2.0 → 0.3.0 (its name, command and settings file changed); `zyme-desktop` 0.8.0 → 0.9.0, the minor bump its package-list changes have taken.
- The `Connections` struct in `main.rs` is `Nodes`, and its local `connections` is `view`, so the code reads the same as the app's name.
- History is left as written: WORKLOG entries, `WORKLOG-2026-10.md` and `decisions-log.md` keep "Connections"; `apps/nodes.md` names the old name once, with the swap.
Files: crates/zyme-nodes/ (moved from crates/zyme-connections/: Cargo.toml, zyme-nodes.desktop, src/main.rs, src/positions.rs, ui/app.slint), Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, apps/nodes.md (moved from apps/connections.md), apps/files.md, components.md, CONTEXT.md, crates/zyme-{io,files,settings,shotgun,matte}/ (comments), WORKLOG.md

## [250] #431 — Copy a picture in Files or on the desktop, paste it into a canvas (Z, Promise, Viz) (2026-11-17)
What: Z, Promise and Viz paste pictures copied or cut in Files or on the desktop (the shared `zyme_filing::clipboard`, only read) by Mod + V, Edit ▸ Paste and the canvas's right-click Paste, landing as a drop does; Paste greys with nothing pastable. Closes #431.
Where: feature/250-paste-copied-picture
Choices:
- Where it lands: the drop rule at a point. The right-click's Paste uses the point right-clicked; Mod + V and Edit ▸ Paste use the view's centre in Z and Promise, and Viz keeps its cursor-or-middle rule. A `.zyme` lands flattened, as a dropped one does.
- "Copied last" in Z compares Z's copy time with the clipboard file's modification time (`Clipboard::written`); only a clipboard holding pictures counts, so a text file copied after Z's layers leaves the layers to paste.
- Pictures are told by extension (`clipboard::PICTURES`), cheap enough to grey Paste as a menu opens and on Z's and Promise's one-second tick; Viz also asks the system clipboard on a thread when Files' holds none.
- Promise gains Paste (no Copy) and a canvas right-click menu holding Paste alone; `apps/promise.md` §2's "No Copy, no Paste" is revised in `decisions-log.md`.
- Versions: `zyme-filing` 0.5.0 (`Clip::pictures`, `Clipboard::written`, `Clipboard::nowhere`), Z 0.49.0, Promise 0.27.0, Viz 0.7.0.
Files: crates/zyme-filing/src/clipboard.rs, crates/zyme-z/src/{main,menus,keys,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-promise/src/{main,menus,keys}.rs, crates/zyme-promise/ui/app.slint, crates/zyme-viz/src/{main,incoming,tests}.rs, crates/zyme-viz/ui/app.slint, the four Cargo.toml, apps/z.md, apps/promise.md, apps/viz.md, components.md, decisions-log.md, WORKLOG.md

## [249] #430 — Matte: pictures wait in a queue until Cut is clicked (2026-11-17)
What: In Matte's window every way in adds waiting tiles, shown uncut, which a click takes out of the queue; Cut sends every waiting one to the worker, and what comes in during a run waits for the next Cut. `--run` is unchanged. Closes #430.
Where: feature/249-matte-cut-gate
Choices:
- Cut sits in the top bar between Open folder… and Export, its label counting what waits ("Cut 4"), with Mod + Return as its key; disabled when nothing waits, but clickable during a run to send what came in since.
- A waiting tile shows its picture uncut, at 0.6 opacity, without the checkerboard, with "WAITING" (then "CUTTING…") above its name; on hover "TAKE OUT", and a click removes it. The small uncut copy is read on a second thread (`review::look`) so a big folder doesn't hold the window up.
- Items now carry an id the threads' word names, rather than an index, since taking a tile out moves the indices.
- Status: "3 waiting. Click one to take it out, or Cut them.", "Cutting 2 of 5…" counted over the run under way, "1 waits for Cut." appended when more came in. Export with nothing cut says "Nothing cut yet: Cut first."
- Clear empties the queue too (it already threw away everything in the grid). `zyme-matte` 0.6.0 → 0.7.0.
Files: crates/zyme-matte/src/review.rs, crates/zyme-matte/src/review/tests.rs, crates/zyme-matte/src/window.rs, crates/zyme-matte/ui/app.slint, crates/zyme-matte/Cargo.toml, apps/matte.md, components.md, WORKLOG.md

## [248] #429 — Z and Promise: New opens on the last canvas size and offers the recent ones (2026-11-17)
What: New's sheet opens on the last size made from New in Z or Promise and lists the five most recent distinct sizes beside the fields (RECENT, newest first, a click fills them), one list kept in `<config>/zyme/canvas.json`. Closes #429.
Where: fix/248-recent-canvas-sizes
Choices:
- The list is `zyme_canvas::size::Remembered`'s, in a new shared `canvas.json` beside `io.json` under `recent`, rather than in either app's own file: the size sheet and sizes are already `zyme-canvas`'s and `@zyme`'s. The old per-app `new` key is no longer read, so the first New after updating opens on 1600 × 2000 once.
- The file is read again each time the sheet opens, and before each size is added, so a size made in Z shows in an already running Promise without a restart, and neither app's write drops the other's.
- The list is a column of buttons to the right of the fields, as the presets are buttons, the one matching the fields marked; with nothing remembered there's no column.
- Canvas size… (Z's resize) neither offers nor records the sizes: the spec's list is of canvases made from New, and a resize is usually relative to the piece in hand.
- `zyme-canvas` 0.42.0 → 0.43.0: `Remembered::beside` became `Remembered::shared`, with `recent()` and `pushed` added. Z and Promise not bumped.
Files: crates/zyme-canvas/src/size.rs, crates/zyme-app/ui/controls.slint, crates/zyme-z/src/main.rs, crates/zyme-z/src/tests.rs, crates/zyme-z/ui/app.slint, crates/zyme-promise/src/main.rs, crates/zyme-promise/ui/app.slint, core/canvas.md, apps/z.md, apps/promise.md, components.md, WORKLOG.md

## [247] #428 — Files: Pull has no upper limit on the count (2026-11-17)
What: Files' Pull takes any whole number from 1 up; the 500 cap (`pull::MAX_COUNT`) is gone. A test pulls 1200 from the fake server and gets all of them. Closes #428.
Where: fix/247-pull-no-cap
Choices:
- A number too long to parse counts as the most a count can be (`u32::MAX`), since a pull only ever takes what the server has new. Below 1 is still brought up to 1. Text that isn't a number says "pull takes a whole number from 1 up".
- The count field is 64px wide instead of 48px, so six digits show in the mono face. Longer numbers scroll inside the field, as any `ZField` does.
- No batching or memory change. The pull fetches one picture at a time, and each landing re-reads the folder and its record. Over a real network the download is what takes the time; 1200 from the local fake server take about 9 s in a debug test.
- The shared `run_pull` test guard went from 20 s to 60 s, so the 1200 test has room on a slower CI machine.
- No version bump: a small fix to the existing feature, as in [246].
Files: crates/zyme-files/src/pull.rs, crates/zyme-files/src/pulling.rs, crates/zyme-files/src/tests.rs, crates/zyme-files/ui/app.slint, apps/files.md, WORKLOG.md

## [246] #427 — Z and Promise: brushes work when the stroke starts outside the picture's bounds (2026-11-17)
What: A brush stroke only spends a use and leaves the piece unsaved once a dab reaches the layer's bounds as the press found them (`Canvas::touched`). Tests show every brush pressed off the picture works from where it crosses in, in `zyme-canvas` and in Promise. Closes #427.
Where: fix/246-stroke-from-outside
Choices:
- Could not reproduce the reported fault. A stroke pressed off the layer and dragged on already erased in `zyme-canvas`, in Z's studio through `pointer_down`, and in Z's window driven headless. Promise shares the same code and shows the same. What was wrong was that a stroke that never reached the picture still spent a use and marked the piece unsaved. The fix is that, plus regression tests for the crossing-in case.
- The fix is in `zyme-canvas`, so Z and Promise get it together. "Reaching" is checked against the layer's bounds before Smudge and Blur grow it to the canvas. A blur's spread past the bounds counts (`Reveal::spread`), since a blur near the edge does change the margin.
- A stroke that leaves the picture and comes back on is still one stroke: dabs keep falling along the whole path, one use and one undo step, as before.
- What a press does at the start is unchanged even if the stroke then misses: an adjustment is still baked in and a kept warp still ends.
- No version bump: this is a fix within the existing contract (`Canvas::release` already promised "a stroke that marked pixels").
Files: crates/zyme-canvas/src/canvas.rs, crates/zyme-canvas/src/reveal.rs, crates/zyme-canvas/src/canvas/tests.rs, crates/zyme-promise/src/main.rs, core/canvas.md, WORKLOG.md

## [245] #421 — Build: zbuild check keeps target/ under a size cap, without incremental caches (2026-11-12)
What: `zbuild check` builds with `CARGO_INCREMENTAL=0` and, on exit, pass or fail, trims `target/` to `ZBUILD_TARGET_MAX` (default 50GB) with `cargo sweep --maxsize`. `target/debug` had reached 825 GB, mostly abandoned incremental caches. Closes #421.
Where: fix/245-target-size-cap
Choices:
- Incremental off for the check only, not in `[profile.dev]`: the author's own `cargo run` loop keeps fast rebuilds. Switching between the two rebuilds the workspace crates (not the dependencies) once each way.
- The trim is an `EXIT` trap, so a failing check still trims; the check's own exit status is kept. Without cargo-sweep installed it says so and goes on.
- 50GB default: a cold `zbuild check` now leaves `target/` at 8.6 GB with no incremental caches (agent worktrees held 13–21 GB each with them), so the cap keeps several builds' worth before the oldest go.
- Left alone: the version-bump habit (223 `version =` bumps from 1 to 12 November, each rehashing every crate downstream) is a rule for the author, and worktree cleanup.
Files: build/zbuild, core/distro.md, WORKLOG.md

## [254] #435 — Short commands for every app (matte, z), matching the name people see (2026-11-16)
What: Rumination, closed with a rule and no work: an app's command is `zyme-<name>`, always, and its name and command change together. No short aliases or symlinks.
Where: closed-no-action
Choices:
- Short names collide with Debian's (`look` exists; `files`, `nodes` are generic), and shell aliases don't reach scripts or pipes.
- A rename is therefore always a full rename (crate, binary, package, slug); names are settled before the public 1.0, after which saved names need migrations.
Files: decisions-log.md

## [253] #434 — Documentation: right-click anything ▸ Show documentation, opening a docs app at that entry (2026-11-16)
What: Rumination. Documentation is opened from the thing itself: a reader app, Docs (`zyme-docs`), and Markdown entries each package ships under `/usr/share/zyme/docs/<app>/`, with "Show documentation" on right-click.
Where: spawned #444 ([263]), #445 ([264]), #446 ([265]), #447 ([266])
Choices:
- Its own offline app, not a website; entries are written for people and are not the piece files.
- First places: start-menu apps, the desktop's pieces, Z's and Promise's tools, Zyme's kinds of file.
Files: decisions-log.md

## [252] #433 — A text editor of our own, in the Zyme design, replacing mousepad (2026-11-16)
What: Rumination. Zyme builds its own plain-text editor, Write (`zyme-write`), and mousepad leaves the image once it is in. Revises [113] (#174), which chose the package.
Where: spawned #441 ([260]), #442 ([261]), #443 ([262])
Choices:
- First version: tabs, find and replace, line numbers, a word-wrap toggle.
- Named Write, a verb like Look.
Files: decisions-log.md

## [251] #432 — Nodes: every app's possible inputs and outputs, wired by hand (2026-11-16)
What: Rumination. Nodes (Connections renamed, [255]) shows every installed app with its possible ports before anything exists on disk, and becomes editable: a wire dragged and dropped writes `io.json` at once.
Where: spawned #437 ([256]), #438 ([257]), #439 ([258]), #440 ([259])
Choices:
- Possible, made on commit: no folder or `io.json` entry until an app is used or wired. Not a folder per app up front.
- App to app wires mean "read that app's output folder"; the folder node stays, since the graph mirrors the file system.
- Also in: a new folder from the graph, zoom and pan, double-click opens in Files, picture counts. Relay ([50], #84) stays separate.
Files: decisions-log.md

## [244] #419 — Settings: app windows partly transparent, every picture kept solid (2026-11-12)
What: TRANSPARENCY gains a Windows slider (100 solid down to 50, `transparency.windows_opacity`, absent solid); every Zyme app follows it live through `zyme_app::transparency::follow`, `AppWindow` painted with `Theme.window-ground` on Qt's translucent window, while pictures (`@zyme`'s new `ZPicture`), canvases, menus and sheets stay solid. Closes #419.
Where: feature/244-window-transparency
Choices:
- Pictures are marked by drawing them as `ZPicture`: the image on a `Theme.ground` rectangle exactly under what it draws (its own shape when contained), so transparent pixels never show the desktop (Files' grid, large view, inspector; Look; Z's layer thumbs; the brush designer's mask; Settings' recent tiles). Canvases already sit on solid ground (`CanvasView`'s pasteboard, Viz's board, Matte's and Shotgun's void) and are unchanged. Overlays laid over content (menus, sheets, tips, settings panels, Files' large view) keep `Theme.ground`, solid.
- Wayfire's title bar stays solid: see-through decoration would be a Wayfire setting, which the issue rules out. `Theme.line` becomes the opaque `ink.mix(ground, 0.22)` only while see-through (as [243]'s bars), so solid draws exactly as before.
- A second follow line per app, beside the theme's, sharing its watch and 500 ms tick (`theme::follow_value`, generic now) rather than changing `theme::follow`'s signature; `zyme_app` reads `windows_opacity` itself, mirroring `zyme_settings::transparency`, as it reads the ground. The template has the line too.
- On Windows `zyme_app::transparency::SEE_THROUGH` is false and windows stay solid: Qt makes only frameless windows translucent there. macOS takes the same Qt path, untested. Tests use the Slint testing backend: tokens' alpha (50% is 127, Slint rounds down) and the ZPicture/CanvasView elements; not yet seen on a live Wayfire desktop.
- Versions: zyme-app 0.27.0, zyme-settings 0.18.0, and every app whose `main` gained the line: files 0.26.0, z 0.48.0, promise 0.26.0, viz 0.6.0, matte 0.6.0, shotgun 0.4.0, look 0.2.0, connections 0.2.0, brush-designer 0.5.0, hello 0.5.0.
Files: crates/zyme-app/{Cargo.toml,src/lib.rs,src/theme.rs,src/transparency.rs,ui/theme.slint}, crates/zyme-settings/{Cargo.toml,src/transparency.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, crates/zyme-{files,z,look,brush-designer}/ui/app.slint, every app's main (and Files' run.rs, Matte's window.rs), crates/zyme-{files,z}/src/tests.rs, build/template/src/main.rs, Cargo.lock, core/app-feel.md, apps/settings.md, components.md, WORKLOG.md

## [243] #418 — Settings: transparency for the desktop's top and bottom bars (2026-11-12)
What: Background & Themes gains TRANSPARENCY with a Bars slider, solid (100) down to 50, stored as `transparency.bars_opacity` (absent reads as solid, nothing below 50 stored). The shell follows it on its 500 ms tick: the bars' ground drawn at that opacity over the wallpaper, text and lines opaque. Closes #418.
Where: fix/243-bars-transparency
Choices:
- An area of its own, `"transparency": {"bars_opacity": 80}` (`zyme_settings::transparency`), not a `background` field, so [244]'s Windows slider lands beside it as `windows_opacity`. Whole percent; a hand edit below 50 reads as 50.
- The slider is `@zyme`'s `ZSlider` as on the Input page: 120 px label BARS, integer steps of 1, its own value beside the track as a bare number, written on release (as Input's, so a drag writes the store once). The section sits last, under RECENT, as a heading + hairline + a VerticalLayout of slider rows for [244] to add to; the reach test now scrolls to it.
- Hairlines and an empty workspace's 40% number were translucent over the ground; they're now the opaque colour they read as on the solid ground (`Theme.ink.mix(Theme.ground, 0.22)`, `Theme.muted.mix(Theme.ground, 0.4)`), so only the ground lets the wallpaper through. Hover tag, start menu and wash highlights unchanged.
- `--panels`: `BarPanel`'s window background is now transparent (the TopBar paints the ground); layer surfaces already composite with alpha. The window shape needed nothing more.
- Versions: zyme-settings 0.16.0 -> 0.17.0, zyme-shell 0.18.0 -> 0.19.0. Tested headless only; not seen on a live desktop.
Files: crates/zyme-settings/{Cargo.toml,src/transparency.rs,src/lib.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, crates/zyme-shell/{Cargo.toml,src/main.rs,src/wallpaper.rs,src/panels.rs,ui/bar.slint,ui/taskbar.slint,ui/panels.slint,ui/desktop.slint,ui/state.slint}, Cargo.lock, apps/settings.md, core/shell.md, components.md, WORKLOG.md

## [241] #416 — Outputs: apps' default output folders move to ~/<App> in Home (2026-11-12)
What: `zyme_io::Config::default_output` is now `~/<App>` (Home, beside `~/Zyme`) instead of `~/Zyme/<App>`; `~/Zyme` stays the default input. Entries already in `io.json` are kept as set and nothing is moved. Closes #416.
Where: fix/241-outputs-in-home
Choices:
- Home is taken as `~/Zyme`'s parent (`Config::home().parent()`), so `Config::at`'s signature and every test's scratch layout (`<dir>/Zyme`) stay as they were; a `~/Zyme` with no parent keeps the output inside it.
- Files' code is left as it is: ELSEWHERE already lists every `io.json` folder outside `~/Zyme`, so the default outputs now show there, each with its `out` badge, and on their rows in the Home listing (Home counts as your own folders). No new section or badge; its tests now expect them there.
- New test `an_output_already_under_zyme_is_kept_and_nothing_is_moved`; the walk test now sets its outputs inside `~/Zyme` by hand, the case the skip rule still covers. Dependent apps' tests (Z, Promise, Shotgun, Matte, Connections) expect the new default.
- zyme-io 0.9.0 -> 0.10.0; `decisions-log.md` 2026-11-12 records the ruling. Connections' graph and layout tests keep their explicit `~/Zyme/Promise` entries: they are given paths, not defaults.
Files: crates/zyme-io/{Cargo.toml,src/config.rs,src/lib.rs}, crates/zyme-{z,promise,shotgun,matte,connections,viz,files}/…, Cargo.lock, CONTEXT.md, components.md, decisions-log.md, apps/{files,promise,z,shotgun,matte,viz,connections}.md, crates/zyme-matte/README.md, WORKLOG.md

## [242] #417 — Settings: the Background page becomes Background & Themes (2026-11-12)
What: Settings' sidebar row and its page now read "Background & Themes", the page opening on BACKGROUND & THEMES over a hairline as every other page does; contents and order unchanged. Closes #417.
Where: fix/242-background-and-themes
Choices:
- Internal identifiers kept: the area id `background`, the `settings.json` areas `background` and `theme`, `background.rs`/`background_page.rs` and `background-scroll`. The page still holds the desktop's background, so none reads as misleading.
- The page had no name of its own (it opened on THEME), so its uppercase label is a new `Label` + hairline at its top, matching Bluetooth's and Input's. The reach test at 760 × 460 passes unchanged.
- The sidebar fits: "Background & Themes" at 12 px measures about 122 px in a 160 px row (200 px less padding), against 88 px for "Windows & keys". No test added for it: the testing backend doesn't measure real fonts.
- No version bump (zyme-settings stays 0.16.0): a shown name, no behaviour or API change. `components.md`'s Settings row names the page anew; the Desktop row's "Settings ▸ Background" is left as it was, out of this issue's way (#415 works that row).
Files: crates/zyme-settings/{src/main.rs,src/tests.rs,ui/app.slint}, apps/settings.md, components.md, WORKLOG.md

## [240] #415 — Desktop: Files' launcher as the folder icon, Fi inside its body (2026-11-12)
What: The desktop's first icon, Files' launcher, is now drawn with the desktop's own folder (`FolderGlyph`) with `Fi` inside its body; label, place, Open and layout key unchanged. `zyme-shell` 0.18.0. Closes #415.
Where: fix/240-files-launcher-folder
Choices:
- Drawn in Slint: `FolderGlyph` takes a `label`, set only for the launcher, rather than a separate shared icon component; one drawing, so the size always matches the folders beside it.
- `Fi` in the glyphs' type (mono, 14px `text-md`, weight 500), centred in the body, in `Theme.ink` rather than the glyphs' muted grey so it reads as the folder's own ink in both themes.
- A new `launcher` flag on `DesktopItem` picks the drawing; the launcher stays not `folder`, so the Slint drop-target highlight still never lights it (Rust's `drop_target` already refuses it).
- The test checks the launcher's row: `launcher` set, not `folder`/trash/thumb, glyph `Fi`, still at (0,0), and a real folder carries no glyph.
Files: crates/zyme-shell/ui/desktop-icons.slint, crates/zyme-shell/ui/theme.slint, crates/zyme-shell/src/desktop.rs, core/shell.md, components.md

## [226] #384 — Docs: the Composter's piece file, from what bokashi found (2026-11-11)
What: `apps/composter.md` gives the Composter a piece file: its direction from an investigation of bokashi (`stewratt/bokashi`, January 2026) and of glitch and blending techniques, with the author's rulings of 10 November. Docs only. Closes #384.
Where: fix/226-composter-docs
Choices:
- `CONTEXT.md` §5's Composter note is replaced by a pointer, its two [decided] items carried into the piece file's §2; its MVP (manifest blending on a timer) and its [idea]s are superseded by the rulings and the leanings, not carried. §8's open questions point at the piece file's §4.
- The rulings (destructive rot, about two days' grace, no fanfare, names rot too) are logged in `decisions-log.md` as a revision of the draft's [leaning] that originals stay untouched.
- `components.md`'s Composter row points at the piece file; its status stays `idea`.
Files: apps/composter.md, CONTEXT.md, decisions-log.md, components.md, WORKLOG.md

## [238] #406 — Desktop logo: Light, Dark or Glass, the glass worked out once per background (2026-11-11)
What: Settings ▸ Background's LOGO controls gain LOOK: Light (as before), Dark (the dark ink) or Glass, stored as `background.logo_look` (absent reads as Light). The shell follows it live; Glass is worked out once on the CPU from the logo's alpha and baked into the wallpaper.
Where: feature/238-desktop-logo-looks
Choices:
- Field `logo_look` (`"light" | "dark" | "glass"`), beside `logo_size`, with a `LogoLook` enum like `LogoSize`. LOOK is a row of its own under LOGO (Light, Dark, Glass): beside the sizes it ran past the column, so at 760 × 460 the recent tiles now need a 20 px scroll (the [221] reach test says so instead of "no bar").
- Glass recipe (`zyme-shell`'s `src/glass.rs`): relief = the alpha box-blurred twice by a bevel of width/120 (min 1 px); the background read up to 1.5 × bevel + 2 px along the slope, bilinear; light from the top left, 10% sheen, up to 45% highlight, up to 30% shade; laid on by the alpha, so outside the shape nothing changes.
- The whole screen is flattened (colour, then picture) and the glass baked into it on the wallpaper's worker thread; the UI draws that 1:1 and hides its own logo. Glass over a colour therefore waits for a screen size like a picture. Not cached on disk: about 10 ms in release.
- Dark is the dark ink `#1a1a1a` on any ground; Light keeps today's behaviour (the theme's ink on a light theme). `zyme-shell` now names image's `png` feature itself, to decode its embedded logo.
- Versions: zyme-settings 0.15.0 -> 0.16.0, zyme-shell 0.16.0 -> 0.17.0. Driven headless and judged from rendered crops: not seen on a live desktop.
Files: crates/zyme-settings/{Cargo.toml,src/background.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, crates/zyme-shell/{Cargo.toml,src/glass.rs,src/wallpaper.rs,src/main.rs,src/ui_tests.rs,ui/state.slint,ui/wallpaper.slint}, Cargo.lock, apps/settings.md, core/shell.md, components.md, WORKLOG.md

## [237] #405 — Promise: the status strip names every commitment as it happens (2026-11-11)
What: Promise's status strip names the last commitment at its right end, in its muted small type, until the next replaces it: an ADJUST bake, a commit (Enter, and those Import, drops, Save, Export, Cut and the Image commands make), a throw, a clear, a cut, an Image effect, a flip, a cut-out, a save. A new piece shows none; Esc sets nothing.
Where: fix/237-promise-commitment-line
Choices:
- Wording in `src/commitment.rs`, verb first so a lowercase picture name never opens a line: "Baked Hue +12 into sunset." (or "into the ground.", "into what was selected of sunset."), "Committed sunset to the ground.", "Threw away sunset.", "Cleared what was selected of sunset.", "Cut what was selected of sunset into hand, and committed the rest to the ground.", "Applied Blur to the ground.", "Flipped sunset horizontal.", "Saved untitled.zyme.". The picture goes by the name IN HAND shows.
- Further lines: Cut out subject ("Cut out the subject of sunset, and erased the rest.") and a push baked early by a commit (named, then replaced by the commit's line). No line for strokes, Move's and Warp's releases, a shape committed to the selection, or the exports (no pixels change).
- Placement: the status line keeps the left, the commitment the right end, each half the strip, both eliding. The status line still says what it said, so the two often repeat each other at the moment of a commit (noted in Gaps).
- Save's line needed the moment the file is written, inside `zyme-canvas`'s `studio_glue!`: the macro takes an optional `saved: Studio::saved` hook, called on a written save. Z passes none and is unchanged; zyme-canvas isn't bumped (no behaviour change).
- Version: zyme-promise 0.24.0 -> 0.25.0. Driven through the studio and a headless window: not looked at in a live window.
Files: crates/zyme-promise/{Cargo.toml,src/commitment.rs,src/main.rs,ui/app.slint}, crates/zyme-canvas/src/glue.rs, Cargo.lock, apps/promise.md, components.md, WORKLOG.md

## [236] #404 — Promise: Adjust as jog strips, no centre and nothing to snap back to (2026-11-11)
What: Promise's five ADJUST rows are jog strips (`@zyme`'s new `ZJogStrip`): an endless strip of ticks with no handle or centre, pushed left or right, live while held, baked at the release, the push shown beside it only while held. Z's sliders and the Image sheets' are unchanged.
Where: feature/236-promise-adjust-jog-strips
Choices:
- Named `ZJogStrip`. Ticks are hairlines 6 px apart, every fourth taller (12 px against 6) so the motion reads, in `Theme.line` at rest and `Theme.ink` while held; they follow the clamped push, so they stop at the row's end.
- One unit a pixel of drag, whole units, clamped at Z's range (Hue ±180, the rest ±100). While held the number reads `+12`, `-4`, and `0` before it moves; at rest it's empty.
- No wheel and no arrow keys: a push is a drag, kept the simplest. The strip keeps no focus.
- Esc (or anything that bakes the push early) puts the strip at rest at once: `ZJogStrip.stop()`, reached through the window's `stop-adjust()`, called from `show` while the studio's `backed_out` holds; the rest of the drag does nothing until it's let go. The five `adjust-*` window properties stay as the push's transport to Rust, so the bake, back-out and settle code is untouched.
- Versions: zyme-app 0.25.0 -> 0.26.0 (a new control), zyme-promise 0.23.0 -> 0.24.0. Driven headless only (pointer events in the testing backend): not looked at in a live window.
Files: crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-promise/{Cargo.toml,ui/app.slint,src/main.rs,src/keys.rs}, Cargo.lock, apps/promise.md, core/app-feel.md, components.md, WORKLOG.md

## [230] #397 — Theme: open apps follow a theme change without being reopened (2026-11-11)
What: Every Zyme app now follows a theme change while open: `zyme_app::theme::follow` paints the window's `Theme` now and again whenever `settings.json`'s ground changes, replacing each app's one `set_ground` line (and the template's). Viz re-presents so its default board follows.
Where: feature/230-live-theme
Choices:
- The watch matches the shell's: every 500 ms (`WALLPAPER_EVERY`), the file's stamp (modified time, length, inode, as `zyme_settings::Follow`) compared, the file read only when it moved, a window painted only when its ground did. One Slint timer per process in a thread-local list; a window gone is dropped on the next tick. `Stamp` is a small copy in `zyme-app`, which can't link `zyme-settings`.
- The app names its own `Theme` (only it can), so `follow` takes a closure `|app, ground|`; that closure is where an app repaints colours it works out outside `Theme`: Viz's `themed` sets the ground and calls `present`. The canvas pasteboard is a `Theme` binding and needed nothing.
- `follow_file` watches a given file, for tests; the existing `ground()`/`load_from` stay as they were. Settings follows too (hand edits included), set up in `run`, not in `window()`, so its tests never read the real store.
- Version: zyme-app 0.24.0 -> 0.25.0 only (the API and behaviour live there); the apps' one-line changes aren't bumped.
- Driven headless only (the testing backend's mocked clock): not looked at in a live window.
Files: crates/zyme-app/{Cargo.toml,src/theme.rs,src/lib.rs}, crates/zyme-{hello,brush-designer,connections,promise,shotgun,z,look,settings}/src/main.rs, crates/zyme-files/src/run.rs, crates/zyme-matte/src/window.rs, crates/zyme-viz/src/{main.rs,tests.rs}, crates/zyme-hello/src/tests.rs, build/template/src/main.rs, Cargo.lock, core/app-feel.md, apps/settings.md, components.md

## [229] #396 — Settings: Custom as a third theme, and an XY colour picker wherever a colour is chosen (2026-11-11)
What: THEME is Grey, Research blue and Custom (a colour of one's own, remembered in `theme.custom`); `@zyme` gains `ZColourSwatch` and `ZColourPicker` (saturation and lightness square, hue strip, hex), used for Custom, Settings' background colour and Viz's board colour. The bare hex fields are gone.
Where: feature/229-custom-theme-colour-picker
Choices:
- A drag is taken when it's let go, hex on Enter: one store write (and one Wayfire config) per drag in Settings, one undo step per colour in Viz. The picker previews the drag in its own swatch and hex meanwhile.
- The store keeps `ground` as everyone reads it and adds `custom`, written once a colour is picked; Custom is lit whenever the ground is none of the shipped ones, so a [221] hand-typed ground reads as Custom at that colour. Custom's first colour is `#2e5e3a` (the dark green [221]'s tests used).
- The picker is an overlay like `ZMenu` (no `PopupWindow`), one per window, told which swatch opened it; the colour maths (HSL to RGB, back, and hex) is a Slint global, so no app wires Rust for it, and hex typed goes to the app, which already parses it. Panel 232 px: a 208 × 144 square, a 14 px strip, a swatch and the hex field, focused and selected after each choice.
- Curated swatches stay, then a seventh `ZColourSwatch` marked in its corner, lit when the colour is none of them (in Viz only once the board has a colour of its own). Viz's build now emits Slint debug info in debug builds, as Settings' does, so its test can find the picker.
- Versions: zyme-app 0.23.0 -> 0.24.0, zyme-settings 0.14.0 -> 0.15.0, zyme-viz 0.4.0 -> 0.5.0. Driven headless only: not looked at in a live window.
Files: crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-settings/{Cargo.toml,src/theme.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, crates/zyme-viz/{Cargo.toml,build.rs,src/main.rs,src/tests.rs,ui/app.slint}, Cargo.lock, apps/settings.md, apps/viz.md, core/app-feel.md, components.md

## [228] #395 — Viz and Look: a .zyme piece shows as its canvas, flattened and cropped, like a PNG (2026-11-11)
What: Viz marks the boards it saves (`"board": {}` at the default look) and opens any other `.zyme` as one picture, flattened and cropped to its canvas, on a new untitled board; drops already read flat. Look and Files' thumbnails were already cropped, now with tests.
Where: fix/228-viz-flat-zyme
Choices:
- The mark is the manifest's existing `board` object, always written by Viz (`{}` with no look set), which Files' opener already types as a board. `zyme-format` now writes `Document::board` as held, empty or not (it used to drop an empty one): zyme-format 0.11.0 -> 0.12.0, zyme-viz 0.3.0 -> 0.4.0. This replaces [141]'s "saved unchanged writes no new fields", as the spec asks.
- An unmarked board is told by Viz's shape (`board::is_board`): every layer a plain placed picture (pixels, shown, full opacity, `normal`, no mask or adjust) and their bounds together exactly the canvas; no layers is an empty board. A piece filling its canvas exactly with plain layers would open as a board, which shows the same.
- The flatten happens on the opening thread in `incoming::read_board` (`zyme_format::flatten`, what `zyme_thumbs::picture` gives a drop); `Board::open_piece` places it at its own size (not scaled to the view as an arrival), fitted, with no undo step and not unsaved.
- Look got `zyme-format` as a dev-dependency for its test; no code change in Look, `zyme-thumbs` or `zyme-filing` (the opener's comment only).
- Not tried in a live window: driven headless.
Files: crates/zyme-format/{Cargo.toml,src/lib.rs}, crates/zyme-viz/{Cargo.toml,src/main.rs,src/board.rs,src/incoming.rs,src/tests.rs}, crates/zyme-thumbs/src/lib.rs, crates/zyme-look/{Cargo.toml,src/tests.rs}, crates/zyme-filing/src/opener.rs, Cargo.lock, apps/viz.md, apps/look.md, core/file-format.md, components.md

## [220] [231] [234] [235] #367 #398 #401 #402 — Ruminations: Displays scaling, Adjust's permanence, the desktop logo (2026-11-11)
What: Four ruminations talked through with the author. [220] set aside (scaling redraws sharp after a moment), [231] and [234] ruled on and spawned work, [235] parked. [232] (#399) waits for a second-monitor test; [233] (#400) wasn't taken up.
Where: fix/231-rumination-records; spawned #404 ([236]), #405 ([237]), #406 ([238]); #367 and #402 closed-no-action.
Choices:
- The glass logo is specified as computed once per background on the CPU, since the wallpaper is still; no shader or 3D in the shell.
- The commitment line ([237]) is a separate issue from the jog strips ([236]) and depends on it.
- The Image sheets and Z keep their sliders: both hold a value.
Files: `WORKLOG.md`, `decisions-log.md`.

## [227] #389 — Matte: a window to review and export cutouts, the same binary as --run (2026-11-10)
What: `zyme-matte` alone opens a window (open, folder, drop or Import at random; cut on a worker into a grid; click to leave out; Trim, mask, edge redrawn live; Export into its output or a cutout library); `--run` is unchanged and `--run -` reads paths from stdin. Closes #389.
Where: feature/227-matte-window
Choices:
- One binary: `--run` never initialises Slint and only links Qt's libraries, which the `.deb` now depends on like every app's, so a second binary bought nothing. zyme-matte 0.4.0 -> 0.5.0 (Slint, zyme-app, a `.desktop`, glyph Ma); `zyme-desktop` not bumped, Matte was already in its list.
- The edge is a plain threshold (0–254, default 0) through a new `zyme_matte::cut_at`: under it the alpha is dropped, and the trim is to the edge or `FLOOR`, whichever is higher. `cut` is `cut_at` at 0, so at the default a window export is `--run`'s pixel for pixel (the author's call). The mask written beside a window cut-out is the edged one.
- Shared, not copied: `run::one` now writes through `run::deliver` (write + `derived` record), which Export calls too. The grid keeps a 360 px copy of each picture and its mask, and the full-size mask; Export reads the picture again from its file (one changed since is reported and skipped).
- Layout and keys follow Shotgun's: top bar Import, Open image…, Open folder…, Export, Clear (click only), status, Settings; I, Mod+O, Mod+Shift+O, Mod+E, Esc. 196 px tiles, no double-click to open larger. A picture already in the grid isn't taken twice; a bad `--run -` line is a failure (exit 1), not a usage error.
- Not driven by hand: the window ran on Qt's offscreen platform, its review, export and tiles were driven in tests (a stand-in mask, and the real model in an ignored test); no drop was made into it under Wayfire.
Files: crates/zyme-matte/{Cargo.toml,README.md,build.rs,zyme-matte.desktop,ui/app.slint,src/main.rs,src/run.rs,src/cut.rs,src/lib.rs,src/tests.rs,src/review.rs,src/review/tests.rs,src/window.rs}, Cargo.lock, apps/matte.md, components.md, core/drag-and-drop.md

## [225] #379 — Promise: Shape as a cutter (2026-11-10)
What: Promise gains Z's Shape (U, last on the bar): Z's seven primitives and the `.zb` library placed, moved, scaled and turned with Z's handles, Enter committing them to the selection for [208]'s Delete and Cut, and new shapes from the picture in hand's alpha or brightness or from the selection. Closes #379.
Where: feature/225-promise-shape-cutter
Choices:
- Shared rather than copied, Z unchanged in behaviour: Z's `shapes.rs` (the picker's `Library`) moved to `zyme_canvas::library` (thumbnails through `tips`' identical `thumb`, Z's `thumb::shape` gone; its stderr line named after the running program), and Z's picker to `@zyme` as `ZShapesMenu`; Z aliases `use zyme_canvas::library as shapes`. No line of Z's tests changed. Bumped zyme-canvas 0.41.0 -> 0.42.0, zyme-app 0.22.0 -> 0.23.0, zyme-promise 0.22.0 -> 0.23.0; Z not bumped, as in [208]-[224].
- Enter's two meanings kept apart by scope, as Z's: a placed shape is the tool's (`keys::place` in Promise's tool scope, `Context::placed`), so that press never reaches the window's Enter, which commits the picture in hand; with nothing placed Enter commits. Edit ▸ Commit to the ground still commits the picture with a shape placed, which stays placed. Esc drops a placed shape (the canvas's `abandonable`).
- New shapes come in this issue (Z's code copied into `Studio::shape_from`, Promise's wording): from the picture in hand, or the ground with nothing in hand (named Ground), into Z's own `~/Zyme/shapes`, so the two apps share one library. Threshold and softness last the session.
- No menu items: Z's Shape has none, and Promise has no tool menu; its Keys sheet rows are Z's (`keys::shape_sheet`). The bar slot is `shape` in `promise.json`, appended to older files after Select (one line of Promise's toolbar test and its bar count changed).
- Not looked at in a live window: placing, Enter, Cut, Delete and the new shapes were driven in tests, the picker through a headless window.
Files: crates/zyme-canvas/{Cargo.toml,src/lib.rs,src/tips.rs,src/library.rs (moved from zyme-z)}, crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-promise/{Cargo.toml,src/main.rs,src/keys.rs,src/tools.rs,src/toolbar.rs,ui/app.slint}, crates/zyme-z/{src/main.rs,src/thumb.rs,ui/app.slint}, Cargo.lock, apps/promise.md, apps/z.md, core/canvas.md, components.md

## [224] #378 — Promise: export and drag out the picture in hand; open on a picture (2026-11-10)
What: Promise gains File ▸ Export picture as PNG (Mod + Alt + Shift + W) and, with Move, a Mod + drag out of the picture in hand, both Z's (the picture, or what's selected of it, trimmed with alpha) and neither committing it; `zyme-promise PICTURE` lands it in hand as a drop would. Closes #378.
Where: feature/224-promise-export-drag-open
Choices:
- The export is Z's Export layer as PNG under its name for Promise, "Export picture as PNG", in File after Export as PNG, on Z's key Mod + Alt + Shift + W (taken before the shared dispatcher, which declines Alt, as Z's is), greyed with nothing in hand. Promise's `export` and the new `export_picture` share an `export_to`, as Z's do; an ADJUST drag under way is baked first so the file is what shows.
- Shared rather than copied, Z unchanged in behaviour: Z's `drag.rs` moved to `zyme_canvas::drag` with its `drag_mark` and `carrying` (now `drag::mark`, `drag::carrying`); `Outbox::new` takes the app's slug (Z's folder still `zyme-z-drags-…`) and `Outbox::dir` is public for the apps' tests. No line of Z's tests changed. Bumped zyme-canvas 0.40.0 -> 0.41.0, zyme-promise 0.21.0 -> 0.22.0; Z not bumped, as in [208] and [223].
- Mod + drag kept apart from [206]'s distort as Z keeps it from its own: `Canvas::distorts_at` is asked first, so a Mod press on a corner still distorts. The lift takes Mod + drag on the picture's bounds (or, with a selection, inside it, half selected, as Z's); off the picture, Space held, or with nothing in hand Mod still pans. Over the picture Mod no longer pans with Move.
- The drag image is the picture downscaled to 96 px a side (`image::imageops::thumbnail`), not Z's `thumb` on the paper, which stays in Z.
- The open reads through `piece::read_dropped` and lands through `Studio::dropped` at the canvas's centre (so fitted within 65% and centred, as a drop), then fits the view; Import waits while it reads. The `.desktop` gains `%f` and no `MimeType`. Not driven in a live window or under Wayfire: tested headless.
Files: crates/zyme-canvas/{Cargo.toml,src/lib.rs,src/drag.rs (moved from zyme-z)}, crates/zyme-promise/{Cargo.toml,src/main.rs,src/keys.rs,src/menus.rs,ui/app.slint,zyme-promise.desktop}, crates/zyme-z/src/main.rs, Cargo.lock, apps/promise.md, apps/z.md, core/drag-and-drop.md, components.md

## [223] #377 — Promise: New asks for a canvas size, chosen once (2026-11-10)
What: Promise's File ▸ New… opens Z's size sheet (Z's presets or a typed size, 64–8192 a side), makes a clear ground that size, and keeps the choice in `promise.json`, where a launch's first piece opens at it (1600 × 2000 on a first run); no Canvas size. Closes #377.
Where: fix/223-promise-new-size
Choices:
- Shared rather than copied, Z unchanged in behaviour: Z's size sheet moved word for word into `@zyme` as `ZSizeSheet` (with `SizePreset`; Z's `Label`/`HRule` as private `SheetLabel`/`SheetRule`; its callbacks `make` and `cancel`), and Z's `size.rs` into `zyme_canvas::size`. `Remembered::beside` now takes the app's slug, the one line of Z's tests that changed (`beside(config.file(), SLUG)`); its own unit tests moved with it, built without `serde_json`.
- New sits in File ▸ New… (the label gained Z's ellipsis); still click only, asking twice on an unsaved piece: the first press warns, the second opens the sheet, which clears nothing until Make. Esc closes the sheet (a new `size_sheet` level in Promise's dispatcher, before the feather sheet); every other key is swallowed, as Z's.
- The size is kept under `new` in `promise.json`, as Z keeps it in `z.json`; `Studio::new` takes the `Remembered`, so the first piece is made at it. Import and drops fit pictures to the piece's size as it is, read when the job starts.
- Bumped zyme-canvas 0.39.0 -> 0.40.0, zyme-app 0.21.0 -> 0.22.0, zyme-promise 0.20.0 -> 0.21.0; Z not bumped (no behaviour change), as in [208].
Files: crates/zyme-promise/src/{main,keys}.rs, crates/zyme-promise/ui/app.slint, crates/zyme-canvas/src/size.rs (from zyme-z), crates/zyme-app/ui/controls.slint, crates/zyme-z/{src/main.rs,src/tests.rs,ui/app.slint}, apps/promise.md, apps/z.md, core/canvas.md, components.md

## [208] #342 — Promise: Select as a cutting tool; Cut out subject deletes the background (2026-11-10)
What: Promise gains Z's Select (Q, all seven kinds, modes and options, the Select menu and feather sheet); Delete clears what's selected, Cut (Mod + X) lifts it into hand committing the rest, brushes, ADJUST and the Image sheets reach only inside it, and Cut out subject erases all but the subject. Closes #342.
Where: feature/208-promise-select-cuts
Choices:
- Shared rather than copied, Z untouched in behaviour: Z's `select.rs` moved to `zyme_canvas::select`, `subject.rs` to `zyme_matte::subject` (its stderr line named after the running program, so Z's still reads `zyme-z:`), its mode buttons and feather sheet to `@zyme` as `ZCombineButton` and `ZFeatherSheet`. The options bar's Select row is copied into Promise's Slint (Z's is entangled with its own properties). Bumped zyme-canvas 0.38.0 -> 0.39.0, zyme-matte 0.3.0 -> 0.4.0, zyme-app 0.20.0 -> 0.21.0, zyme-promise 0.19.0 -> 0.20.0; Z not bumped.
- Brushes inside the selection are a new canvas switch, `Canvas::confined` (off by default, so Z's brushes stay as they were; on in Promise), built on `selection::confine`, which ADJUST inside a selection reuses: the drag holds the pixels and bakes each change inside the selection's bounds by `Layer::apply_adjust`. The Image sheets were already limited by `bake_effect`'s mask; their title says "· THE SELECTION" then.
- All seven kinds at once; Select is `Tool::Select(Member)`, one bar slot stored as `select` (appended to an older `promise.json`), every kind its own canvas tool; the kind last used lasts the session only. Cut goes through the canvas's own Copy, Clear and Paste, keeps the picture's name ("Cut from the ground" from the ground) and drops the selection after, so Move takes the cut.
- Cut out subject doesn't ask first (a commit is routine here); it works the picture in hand only, and a result for a picture committed, replaced, flipped, moved or warped since (a hand counter) erases nothing. Delete follows Z's rule: with a selection it clears, with none it throws the picture away; Edit gains Cut and Clear, Mod + J, Mod + C and Mod + V do nothing.
- Not looked at in a live window: the lasso, Delete, Cut, confined brushes, ADJUST and Cut out subject (a stand-in model) were driven in tests, the options bar and menus through a headless window; the real model wasn't run from Promise.
Files: crates/zyme-canvas/{Cargo.toml,src/lib.rs,src/select.rs (moved from Z),src/selection.rs,src/canvas.rs,src/reveal.rs,src/canvas/tests.rs}, crates/zyme-matte/{Cargo.toml,src/lib.rs,src/subject.rs (moved from Z)}, crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-promise/{Cargo.toml,src/main.rs,src/tools.rs,src/keys.rs,src/menus.rs,src/toolbar.rs,ui/app.slint}, crates/zyme-z/{src/main.rs,src/keys.rs,src/toolbar.rs,ui/app.slint}, Cargo.lock, apps/promise.md, apps/z.md, core/canvas.md, components.md

## [207] #341 — Promise: Adjust that bakes on release, and whole-canvas effects applied once (2026-11-10)
What: Promise gains ADJUST (Z's five sliders, live while dragged, baked by Z's Rasterise at the release and back to 0, Esc backing out) and Image ▸ Blur…, Noise… and Hue/Saturation…, which commit the picture in hand and bake into the ground through a previewing sheet. Closes #341.
Where: feature/207-promise-adjust-bakes
Choices:
- The bake is `zyme-canvas`'s, additive: `Canvas::bake_effect` / `Piece::bake_effect` lay an adjustment layer of the effect over the layer's own pixels with `zyme_format::composite_area` (`piece::effected`, the one place its mask is made, from the selection if any, so [208] can limit it), plus `Piece::set_layer_pixels` for the preview's put-back. Tested byte for byte against `zyme_format::flatten` of the ground under the adjustment layer; `adjustments` stays off. Bumped zyme-canvas 0.37.0 -> 0.38.0, zyme-promise 0.18.0 -> 0.19.0; Z untouched.
- A sheet, not ADJUST-style sliders: at the right under the bars, modal over the menu bar, so the canvas shows the preview; the preview is the bake itself (held ground put back, effect baked again each change), so Apply only closes it. Cancel restores the ground byte for byte and the piece's unsaved state; the committed picture stays committed.
- A new Image menu after Edit (Z's order), ids `image.blur` / `image.noise` / `image.hsv`, no keys (as Z's new adjustment layers), greyed while a picture is read; the Keys sheet lists them under "Image ▸" with Enter applying. Apply is not click-only: Enter applies, as Enter commits (§2: a commit is routine), Esc cancels, both through the one dispatcher.
- Settings and ranges are Z's, in Promise's own small `src/effects.rs` rather than moving Z's `effects.rs` (Z's carries its painting hints): Radius 0–200 (12), Amount 0–100 % (15), Size 1–32 (1, seeded from the clock), H/S/L 0. ADJUST has no keys or double-click reset; any commit mid-drag (Enter, Delete, Save, Export, an import, a drop, an Image command) bakes the drag first, so no value reaches the `.zyme`.
- Not looked at in a live window: ADJUST was driven through the window's callbacks headless, the sheets through the studio; the preview's speed at large radii isn't timed (a gap in `apps/promise.md`).
Files: crates/zyme-canvas/{Cargo.toml,src/canvas.rs,src/piece.rs,src/canvas/tests.rs}, crates/zyme-promise/{Cargo.toml,src/main.rs,src/effects.rs,src/keys.rs,src/menus.rs,ui/app.slint}, Cargo.lock, apps/promise.md, core/canvas.md, components.md

## [206] #340 — Promise: turn, distort and flip that resample for good; Warp as one release (2026-11-10)
What: Promise's Move turns, distorts, skews and flips the picture in hand with Z's handles and keys (H, Shift + H, Edit ▸ Flip), and keeps no pose or lattice: each release resamples the pixels as they are, and a second warp starts straight. Closes #340.
Where: feature/206-promise-transforms-resample
Choices:
- One switch for poses and the lattice, `Canvas::keeping_poses(bool)` (a builder beside `with_undo`), held as `Piece::keeps` and checked in `Piece::keep`, the one place both are stored; on by default so Z is untouched, carried over `Canvas::clear`. Bumped zyme-canvas 0.36.0 -> 0.37.0, zyme-promise 0.17.0 -> 0.18.0.
- The filter: a turn's or distort's release maps as Z's does (`transform::render`, bilinear from the nearest halving), since resize's separable resample can't turn; a resize resamples as before. Measured on noise, a 10° turn and back takes the mean neighbour difference from 85 to 34; with poses kept it's byte for byte the source.
- Promise turns `transforms` on only while a picture is in hand (`Studio::hand_changed`, wherever one lands or leaves), so a Mod press on the ground's corner pans and no turn cursor shows there; H with nothing in hand says "Nothing in hand to flip.".
- The flips sit in Edit (Promise has no Layer menu) as `edit.flip-h` / `edit.flip-v`, greyed with nothing in hand, and in the Keys sheet.
- Not driven by hand in a live window: turns, distorts, flips and the warp were driven in tests.
Files: crates/zyme-canvas/{Cargo.toml,src/canvas.rs,src/piece.rs,src/canvas/tests.rs}, crates/zyme-promise/{Cargo.toml,src/main.rs,src/keys.rs,src/menus.rs,ui/app.slint}, Cargo.lock, apps/promise.md, core/canvas.md, components.md

## [205] #339 — Promise: brush tips from the Brushes menu (2026-11-10)
What: Blur, Noise and Erase in Promise take a tip from a Brushes menu beside Size, as Z's: Round, then every bundle `zyme_brush::list()` finds (re-read off the UI thread each time it opens), Open Brush Designer last; a mask tip greys Softness and shows Spacing; tips and spacing kept under `brushes` in `promise.json`. Smudge stays round. Closes #339.
Where: fix/205-promise-brush-tips
Choices:
- Shared rather than copied: Z's `brushes.rs` moved into `zyme_canvas::tips` (Z imports it `as brushes`, so its call sites read the same) and the menu's panel into `@zyme/controls.slint` as `ZBrushesMenu`, with `ShapeTile` moving there too (Z's Shape picker uses it unchanged). Z's tests pass untouched; its own unit test moved with the module. Bumped zyme-canvas 0.35.0 -> 0.36.0, zyme-app 0.19.0 -> 0.20.0, zyme-promise 0.16.0 -> 0.17.0; Z isn't bumped (no behaviour change).
- `Brushes::open` now takes the app's tools and keeps only those that take a tip, so `promise.json` holds `blur`, `noise` and `erase` (Z's names) and no `brush`; Z passes all four as before.
- The module draws its own grey thumbnail (the same fit and point-sampling as Z's `thumb::shape`) rather than reaching into Z's `thumb`, with `SIDE` 56 as Z's.
- Promise's build now emits Slint debug info in debug builds, as Z's does, so its test can click the menu through `ElementHandle`; Promise links `zyme-brush` for `zyme_brush::list()`.
- Not driven by hand in a live window: the menu, a stroke with a tip on each of the three tools, and the restart (a second `Brushes::open` on the same `promise.json`) are driven in a headless test.
Files: crates/zyme-canvas/{Cargo.toml,src/lib.rs,src/tips.rs}, crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-promise/{Cargo.toml,build.rs,src/main.rs,ui/app.slint}, crates/zyme-z/{src/brushes.rs (moved),src/main.rs,ui/app.slint}, Cargo.lock, apps/promise.md, apps/z.md, core/brush-format.md, components.md

## [204] #338 — Promise: Z's window, with a menu bar, an options bar and the close sheet (2026-11-10)
What: Promise takes Z's window: top bar (mark, File and Edit menus, file name, Save), an options bar for the tool's settings, the right side down to the picture in hand, a status strip, the close sheet, Export as PNG, Settings' TOOLBAR list in `promise.json`; no Save As. Closes #338.
Where: feature/204-promise-z-window
Choices:
- Shared rather than copied: Z's close sheet and TOOLBAR list moved verbatim into `@zyme/controls.slint` as `ZCloseSheet` and `ZToolbarList` (with `ToolbarRow`), and Z's `export.rs` into `zyme_canvas::export`; Z uses them unchanged and its tests pass untouched. Bumped zyme-app 0.18.0 -> 0.19.0, zyme-canvas 0.34.0 -> 0.35.0. The options bar's `BarSlider` (a 10-line wrapper) and Z's `Toolbar` (bound to Select's slot) are written again small in Promise.
- Two menus, File (New, Import at random, Save, Export as PNG, Settings…) and Edit (Commit to the ground, Throw away, Keys…), by id through `Studio::menu` (`src/menus.rs`) as Z's; no Image, Layer or Select, nor right-click menus. F10 opens them.
- Export is Mod + Shift + W, Z's key, and it commits the picture in hand first, as Save does (the §2 test: a chance to commit); the PNG would be the same either way, since the flatten crops at the canvas.
- Mod + Shift + S now does nothing. The close sheet's Save commits, then saves and closes. Tools on the bar carry their `Tool::ALL` index so a rearranged bar still names them; `promise.json` stores Z's tool names.
- Bumped zyme-promise 0.15.0 -> 0.16.0. Not looked at in a live window: menus, keys, export, toolbar and the close sheet were driven in tests (the close sheet through Slint's testing backend).
Files: crates/zyme-promise/{Cargo.toml,src/main.rs,src/keys.rs,src/menus.rs,src/toolbar.rs,src/tools.rs,ui/app.slint}, crates/zyme-app/{Cargo.toml,ui/controls.slint}, crates/zyme-canvas/{Cargo.toml,src/lib.rs,src/export.rs}, crates/zyme-z/{src/main.rs,src/drag.rs,src/shapes.rs,ui/app.slint}, Cargo.lock, apps/promise.md, core/app-feel.md, components.md

## [203] #337 — Promise: pictures dropped onto the canvas (2026-11-10)
What: image files dropped on Promise's canvas from Files, the desktop or another program land as Z's do (read on a thread, fitted within 65%, centred on the drop point, the path as `derived_from`, always a copy), each an import that commits the picture in hand first. Closes #337.
Where: fix/203-promise-drops
Choices:
- Nothing moved out of `zyme-z`: the drop code was already shared in `zyme-canvas` (`CanvasState.takes-drops`/`files-dropped`, `piece::read_dropped`, `Canvas::drop_point`, `Canvas::drop_layers`), so Promise only wires it, and Z is untouched.
- Several files commit in the order dropped: each lands through its own `drop_layers` after committing the one before, all centred on the drop point (no cascade), so the last is in hand.
- A drop arriving mid-press lands nothing and says "Nothing added: let go of the canvas first." (as Z's), rather than letting the press go as an Import's arrival does; skips read "Skipped N files Promise can't open." / "Nothing added: Promise can't open the N files dropped.".
- A drop doesn't fit the view as a blank piece's first Import does (the user chose where it lands), and it clears `blank`, so a later Import doesn't refit either. A `.zyme` gets no extra "Flattened" note, as Promise's Import has none.
- Bumped zyme-promise 0.14.0 -> 0.15.0. Not dropped from Files under Wayfire by hand: driven in tests with real PNGs through `read_dropped`.
Files: crates/zyme-promise/{Cargo.toml,src/main.rs}, Cargo.lock, apps/promise.md, core/drag-and-drop.md, components.md

## [202] #336 — Promise: a picture in hand and a ground, in place of the layer stack (2026-11-10)
What: Promise's piece is a ground (a clear canvas-sized layer) and at most one picture in hand over it; Import, Enter, a Commit button and Save merge the picture into the ground through Flatten image (blend and opacity baked, the overhang cropped), Delete throws it away, and Save writes one flat layer. The LAYERS list and Clip to canvas are gone. Closes #336.
Where: feature/202-promise-hand-and-ground
Choices:
- The ground is a plain `zyme-canvas` layer, laid straight into a new piece's document, and the commit is `Canvas::merge(Merge::Flatten)` with its layer renamed Ground: nothing new in the canvas. `studio_glue!`'s clip helpers only gained `#[allow(dead_code)]`, so Z is untouched.
- The commit's click is a Commit button beside Import in the top bar (dimmed with nothing in hand) until [204]; the status line says "Committed to the ground.", "Thrown away.", "Nothing in hand to commit." / "to throw away." / "to move." / "to warp.".
- The right side's IN HAND shows the picture's name, its five blends and a 0–100 Opacity slider (Z's wiring: live, settled on release). Backspace throws away as Delete does, as in Z.
- Save and Save As commit before the dialog and wait for any press to be let go (before, only a warp or resize preview held them); Save As keeps naming the bundle it came from as the piece's `derived_from`, the layer has none. A picture arriving mid-press lets that press go first so the commit can be made.
- Bumped zyme-promise 0.13.0 → 0.14.0 (and its package description). Imports now land centred: the one they'd cascade from is committed by then. Not clicked through in a live window: the session was driven in tests.
Files: crates/zyme-promise/{Cargo.toml,src/main.rs,src/keys.rs,ui/app.slint}, crates/zyme-canvas/src/{glue.rs,clip.rs}, Cargo.lock, apps/promise.md, core/canvas.md, components.md

## [201] #335 — Promise: no stroke budgets, no fading buttons (2026-11-10)
What: Promise's stroke and import budgets are gone: every tool and Import work without limit, the tool bar shows each tool's key and name as Z's does, never fading or disabled, and New clears only the piece. Closes #335.
Where: fix/201-promise-no-budgets
Choices:
- `tools.rs` survives, down to the tools' names, keys and canvas kinds; the canvas runs on `zyme-canvas`'s own `Unlimited` budget, so `zyme-canvas`'s `Budget` trait and `Pressed::Spent` stay untouched (out of scope).
- The tool tile is Z's: key large, name small, the same hover and active borders, plus Z's accessible role and label; `ToolButton` keeps only name, key and active.
- Import reads "Import" and is held back only while a picture is being read; a finished stroke still clears the status line, as the old "spent" path did.
- The two budget tests go; `every_tool_works_without_limit` drives 40 strokes with each brush and a 41st press, and `no_key_spends_a_use` becomes `no_key_marks` (pixels unchanged). New's reset stays covered by `every_piece_is_1600_by_2000`.
- Bumped zyme-promise 0.12.3 → 0.13.0 and dropped "where every tool runs out" from its package description.
Files: crates/zyme-promise/{Cargo.toml,src/main.rs,src/tools.rs,ui/app.slint}, Cargo.lock, apps/promise.md, components.md

## [222] #376 — Docs: Promise's eight rulings on what Z has that the rebuild hadn't covered (2026-11-10)
What: the author's eight rulings on the parts of Z the rebuild's issues didn't reach are written into `apps/promise.md` §2: Enter commits, Delete throws the picture in hand away, Save commits and flattens, no Copy or Paste, any canvas size chosen once, no Mirror for now, Shape and Z's small carry-overs come across. Docs only. Closes #376.
Where: docs/promise-rulings
Choices:
- The commit, the throw-away and the save move from §3 and §4 to §2; Mirror's Promise form moves from §4 to §5 as an idea; §7 still describes the app as shipped.
- [202] (#336), [204] (#338), [208] (#342) and [209] (#343) are amended with a dated note rather than rewritten, so what the author's ruling changed is visible in each.
- New work proposed, not approved: [223] New asks for a canvas size, [224] the carry-overs, [225] Shape as a cutter.
Files: apps/promise.md, apps/z.md, decisions-log.md

## [221] #374 — Settings: any colour as the theme, the Background controls back in reach, a smaller logo (2026-11-10)
What: the Background page fills Settings' column again ([219] left it out of the list of pages that stretch, so it kept its preferred 120px, the THEME row and no more) and every long page gets a scroll bar; the theme can be any colour from a hex field, `Theme.ink`/`muted` follow the ground's lightness (muted ≥ 4.5:1); the logo is Small, Medium (default) or Large, drawn from pre-scaled copies. Closes #374.
Where: feature/221-theme-any-colour
Choices:
- Reproduced first in a headless test at 760 × 460: the page was 24..144 and SHOW sat on its bottom edge. Fix: "background" added to the column's stretch list, and a `PageScroll` (Flickable plus a hairline track and a muted thumb beside it, draggable, shown only while the page overflows) used by Bluetooth, Background, Input and Windows & keys. At the default size everything now fits without the bar.
- Ink flips where pure white and black meet the ground at one contrast (WCAG luminance 0.179); dark ink is `#1a1a1a`. Muted keeps [218]'s 0.284 Oklch offset towards the ground unless that's under 4.5:1, then takes the lightness 4.5:1 needs (cube root of the luminance, small margins). All Slint bindings on `ground`, so no app code changes; `zyme_settings::theme::ink` mirrors the rule for the title bars' wash. Grey's ink and muted are unchanged; Research blue's muted is now `#c1c1bb` (4.7:1).
- THEME and BACKGROUND each get a short muted line beside the heading ("The apps, the shell and the title bars" / "What the desktop shows"); the theme hex field sits after the two tiles and lights a shipped tile when its colour is one.
- Logo shares: Small 1/12, Medium 1/8, Large 1/4, stored as `background.logo_size` ("small" | "medium" | "large", absent is Medium). Copies at 1000, 500 and 250 px (alpha resized with Lanczos from the transparent 2000 px asset); the smallest copy at least as wide is drawn. On a light theme ground the logo is `colorize`d with the dark ink; on a dark one it keeps its own `#e0e0e0`.
- Bumped zyme-app 0.18.0, zyme-settings 0.14.0, zyme-shell 0.16.0. Not seen in a live session or the VM; Wayfire's title text stays white on a light theme (its plugin has no option).
Files: crates/zyme-app/{Cargo.toml,src/theme.rs,ui/theme.slint}, crates/zyme-settings/{Cargo.toml,src/theme.rs,src/background.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, crates/zyme-shell/{Cargo.toml,src/main.rs,src/wallpaper.rs,src/ui_tests.rs,ui/state.slint,ui/wallpaper.slint,ui/assets/desktop-logo-{1000,500,250}.png}, crates/zyme-hello/src/tests.rs, Cargo.lock, apps/settings.md, core/app-feel.md, core/shell.md, components.md

## [219] #366 — Settings: two themes, Grey and Research blue, every shade shifted from the master colour (2026-11-10)
What: a theme is the ground's master colour, Grey `#1a1a1a` or Research blue `#0047ab`, chosen at the top of Settings ▸ Background and kept as `settings.json`'s `theme` area; `zyme_app::init` reads it and every Zyme app sets it on its window before showing, the shell and Settings follow at once, the title bars through the Wayfire config, the plain background and Viz's default board follow the theme. Closes #366.
Where: feature/219-two-themes
Choices:
- The area stores the master itself, `{"ground": "#0047ab"}`, not a name: readers (`zyme_app`, the shell, the session) just parse a colour and only Settings holds the list (`zyme_settings::theme::THEMES`); zyme-app has its own small reader (serde_json, dirs), since zyme-settings links zyme-app. Offsets stay [218]'s Oklch bindings in `Theme`, which keep Grey's values exactly.
- Not "no code of its own": Slint gives each window its own copy of a global and exposes to Rust only globals the main `.slint` exports (an `AppWindow` property isn't generated for the app), so every app's main file gained `export { Theme }` and `main` one line, `app.global::<Theme>().set_ground(zyme_app::ground())`; the template has both. Apps follow on next open.
- Settings: a THEME section (swatch and name for each, current lit) at the top of the Background page, which now scrolls like Input's; picking the theme's own ground as the background colour leaves the colour unchosen so it keeps following the theme. The session's generator sets `[decoration] active_color`/`inactive_color` (the ground, and ink at 8% over it) and `[core] background_color` only when a theme is stored; Grey's equal the base's line for line.
- Viz's unset board is the window's `Theme.pasteboard`, so under Grey it is `#0e0e0e`, one step from the old `#0e0e0f` (as Z's moved in [218]).
- Bumped zyme-app 0.17.0, zyme-settings 0.13.0, zyme-shell 0.15.0, zyme-viz 0.3.0; zyme-session's own code is unchanged (its generator is zyme-settings'), and the other apps' one line isn't bumped. Not seen in a live session or the VM; muted on Research blue is 2.6:1.
Files: crates/zyme-app/{Cargo.toml,src/lib.rs,src/theme.rs,ui/theme.slint}, crates/zyme-settings/{src/theme.rs,src/background.rs,src/background_page.rs,src/wayfire.rs,src/tests.rs,ui/app.slint}, crates/zyme-shell/{src/main.rs,src/wallpaper.rs,ui/desktop.slint}, crates/zyme-viz/{src/look.rs,src/main.rs,ui/app.slint}, every app's main and app.slint, build/template/, crates/zyme-session/wayfire.ini, core/app-feel.md, apps/settings.md, core/shell.md, components.md, decisions-log.md

## [216] #363 — Session: Super opens the start menu (2026-11-10)
What: tapping Super alone opens and closes the start menu (`binding_start = <ctrl> KEY_SPACE | <super>`); Ctrl+Space still does, and every Super+key combo is unchanged. Settings ▸ Windows & keys lists it as "Start menu (second key)", "Super", under the same clash check. Closes #363.
Where: fix/216-super-start-menu
Choices:
- Super alone, not the Super+Space fallback: trixie's wayfire 0.9.0-5 binds a lone modifier. wf-config parses `<super>` as a key bind with code 0 (its own test says so); `keyboard.cpp` arms it when Super goes down with only modifiers held, drops it the moment any other key, pointer button, scroll or touch comes, and fires it on Super's release, within `[input] modifier_binding_timeout` (Wayfire's 400 ms; left as is, so a long hold opens nothing). `command.cpp` runs it like any activator. Upstream's own `wayfire.ini` binds `toggle_menu = <super>`.
- One activator, two alternatives, as [215] did: a second row `start_second` right after "Start menu", default `<super>`, written with Ctrl+Space through `Keys::activator`.
- A modifier-only combo is a `Combo` with an empty key (parsed from `<super>`, labelled "Super"); the row can be changed like any other, but the page can only capture a combo with a key, so Super alone comes back only through Restore defaults.
- Bumped zyme-session and zyme-settings to 0.13.0.
- Not tried in a live session or the VM.
Files: crates/zyme-session/wayfire.ini, crates/zyme-settings/src/{keys.rs,keys_page.rs,tests.rs}, crates/zyme-{session,settings}/Cargo.toml, Cargo.lock, core/shell.md, core/distro.md, apps/settings.md, components.md

## [217] #364 — Desktop: a plain colour with the centred logo as the default background, the logo on or off (2026-11-10)
What: the shell's default background is the theme's ground with ZymeOS's logo centred; `wallpaper.png` and the page's Zyme button are gone. Settings ▸ Background gains a LOGO On/Off switch (`"logo"` in the `background` area, absent reads as on) that shows or hides the logo over a colour or a picture. Closes #364.
Where: fix/217-desktop-logo-background
Choices:
- Asset `crates/zyme-shell/ui/assets/desktop-logo.png`, 2000 × 550 RGBA at full size: every pixel the logo's grey `#e0e0e0`, alpha its lightness scaled so that grey is opaque (`min(255, L·255/224)`), made with Pillow from the untracked original, which is untouched.
- Size: a quarter of the screen's width, proportions kept, capped at its own 2000 physical pixels (`1phx`), centred on the whole screen, icons above it; drawn by one shared `ui/wallpaper.slint` used by both shapes.
- With Zyme's own picture gone, the default `kind` is `"colour"`, and a stored `"picture"` kind with no path (Zyme's own, as it was saved) reads as the colour; the `Drawn` the shell follows is now a struct (`ground` plus `logo`), so switching the logo over a picture re-decodes it, kept simple.
- The switch is a LOGO row with the page's existing On/Off pair, after COLOUR; FIT and the picture's path show only while a picture does.
- Bumped zyme-shell 0.14.0 and zyme-settings 0.12.0 (and components.md). Not seen in a live session or the VM; the logo all but vanishes on the lightest swatch, as the Spec's grey asks.
Files: crates/zyme-shell/{Cargo.toml,src/wallpaper.rs,src/main.rs,src/ui_tests.rs,ui/wallpaper.slint,ui/panels.slint,ui/desktop.slint,ui/state.slint,ui/assets/}, crates/zyme-settings/{Cargo.toml,src/background.rs,src/background_page.rs,src/tests.rs,ui/app.slint}, Cargo.lock, core/shell.md, apps/settings.md, components.md

## [215] #362 — Session: Ctrl+Q closes the focused window (2026-11-10)
What: the Wayfire base closes the focused window on Ctrl+Q as well as Alt+F4 (`close_top_view = <alt> KEY_F4 | <ctrl> KEY_Q`), and Settings ▸ Windows & keys lists it as its own row under the same clash check, changeable. Linux session only. Closes #362.
Where: fix/215-ctrl-q-closes
Choices:
- Two keys as one activator's alternatives (Wayfire 0.9's `close_top_view` is an activator; its own default is `<super> KEY_Q | <alt> KEY_F4`, read from trixie's `core.xml`), not a second bind: core has no other close action.
- In Settings, binds that share a section and key are that key's alternatives in `BINDS` order (`Keys::activator`); changing either writes both, so moving one keeps the other. No new field on `Bind`.
- The row: id `close_second`, "Close window (second key)", right after "Close window".
- Bare-Ctrl warning skips any combo the base itself binds (Ctrl+Space, Ctrl+Q), replacing the Ctrl+Space special case in `apps_use_it`.
- Bumped zyme-session and zyme-settings to 0.12.0. Not tried in a live session or the VM.
Files: crates/zyme-session/wayfire.ini, crates/zyme-settings/src/{keys.rs,tests.rs,wayfire.rs}, crates/zyme-{session,settings}/Cargo.toml, Cargo.lock, apps/settings.md, core/distro.md, components.md

## [218] #365 — Theme: sweep the stray colours into Theme, shades derived from its roots (2026-11-10)
What: `Theme`'s only literals are `ground`, `ink` and `alarm`; `muted`, `line`, `wash`, `scrim` and a new `pasteboard` are bindings on them, and the stray ground shades in the canvas, Shotgun, Viz, Settings and the shell's wallpaper default now use the tokens. Black and white over pictures stay literals, each commented. Closes #365.
Where: fix/218-theme-sweep
Choices:
- Shades are Oklch lightness offsets that keep the root's hue and chroma (`Colors.oklch(root.to-oklch().lightness − d, …)`): `muted` = ink −0.284 (`#8f8f88` → `#8f8f8a`), `pasteboard` = ground −0.054 (`#0e0e0f` → `#0e0e0e`); `muted` is derived too, since only the two roots and the alarm may stay literals.
- One new token, `pasteboard`, for Z's canvas void, Shotgun's void and Viz's default board; the crop's dimming (`rgba(18, 18, 20, 0.62)`) becomes `Theme.pasteboard.with-alpha(0.62)`, moving by a shade.
- Exceptions (listed in `core/app-feel.md` §2): black and white drawn over pictures (ants, outline, guides, Mirror's axis, grips and `Grip`, brush ring, drop frames, `TurnCursor`, Viz's edges, Shotgun's holes), each line marked `// black and white, not Theme: shows on any picture`; hex strings in Settings' and Viz's hex fields, marked `// text, not a colour`. Z's `black`/`white` mask greys are named colours set by Rust and are left alone.
- Settings' `background-colour` and the shell's `wallpaper-colour` defaults bind to `Theme.ground`, Viz's `board-colour` to `Theme.pasteboard`; Rust's own defaults (`zyme_settings::background`, Viz's board) are untouched.
- No version bumps: nothing looks different.
Files: crates/zyme-app/ui/{theme,canvas}.slint, crates/zyme-shotgun/ui/app.slint, crates/zyme-viz/ui/app.slint, crates/zyme-settings/ui/app.slint, crates/zyme-shell/ui/state.slint, core/app-feel.md

## [214] #361 — Brush Designer: delete a brush of your own from the library (2026-11-10)
What: a brush of your own goes to the trash from the designer's BRUSHES list (right-click ▸ Move to trash, or Delete on the open row), with no question; the list re-reads, the status line names it, and an open brush stays as unsaved work. Shipped brushes can't be. Closes #361.
Where: fix/214-designer-delete-brush
Choices:
- Trash through `zyme_filing::ops::trash` (Files' and the desktop's own, the `trash` crate's freedesktop trash); `zyme-filing` has no UI toolkit and Z already links it, so Files isn't pulled in.
- The entry is a `ZMenu` on the row, "Move to trash" with "Delete" as its hint, as on the desktop; greyed on a shipped row. Delete works on the selected row, which in the designer is the open one; the list takes the keys once a row is clicked.
- A shipped row carries a muted mono "shipped" tag at its right; yours is any bundle directly in `zyme_brush::user_dir()`, everything else is shipped. Deleting a shipped one is refused in Rust too, with a status line.
- An open brush deleted keeps its bundle path, so its pictures still resolve from the renderer's cache; saving copies a picture whose file has gone from that cache as a PNG, so saving it again (same name) puts it back.
- Bumped zyme-brush-designer 0.4.0. Not run by hand in a window; the delete is tested headless against a scratch `XDG_DATA_HOME` trash.
Files: crates/zyme-brush-designer/{Cargo.toml,src/main.rs,src/render.rs,ui/app.slint}, Cargo.lock, core/brush-format.md, components.md

## [211] #352 — Drives: plugging a drive in must not change who owns its top folder (10 November 2026)
What: mounting a drive (the session's auto-mount and Files' click) now only asks udisks; no `sudo`, no `chown`. A Unix filesystem whose top folder the person can't write is marked **read-only** in DRIVES and said in the bottom bar when opened; **Make writable** in the drive's right-click menu chowns the top folder only when it looks freshly made, else says it belongs to another system. Closes #352.
Where: fix/211-drives-no-chown
Choices:
- "Freshly made": nothing at the top but `lost+found` (an empty top counts, for btrfs, xfs and f2fs); a top folder that can't be read isn't. Owner isn't checked: any top the person can't write qualifies when it's fresh.
- "Can't write": the top folder's owner, group and mode bits against the home folder's uid and gid (owner `w`, group `w`, or other `w`), set on `Drive::read_only` by `list()`, not `parse()`; other groups and ACLs aren't read. Only ext2/3/4, btrfs, xfs and f2fs are ever read-only this way.
- The action: a right-click menu on a drive row, "Make writable" (enabled only for a read-only drive) and "Eject"; in the pickers too. The row shows "read-only" in the mono, muted count slot, moved before "eject". Bottom-bar wording: "DISK is read-only: right-click it in DRIVES to make it writable", "DISK is writable", and "DISK belongs to another system: it has files of its own, so it's left as it is".
- Tests stand in for the machine through a private `Host` trait (udisks, the listing, the person, `sudo -n chown`) over temporary top folders owned by the test with a different "person", in place of root-owned ones; the real `sudo` is never run.
- Bumped zyme-filing 0.4.0 and zyme-files 0.25.0; zyme-session only gains a comment, so it isn't bumped. Not checked with a real ext4 drive or in the VM.
Files: crates/zyme-filing/{Cargo.toml,src/drives.rs}, crates/zyme-files/{Cargo.toml,src/panes.rs,src/wire.rs,src/tests.rs,ui/app.slint}, crates/zyme-session/src/main.rs, Cargo.lock, apps/files.md, core/distro.md, components.md

## [213] #359 — Docs: Promise unparked as Z's destructive companion (2026-11-10)
What: Promise is unparked and redefined as Z with every non-destructive option taken out (the author, 9 November). Docs only; the rebuild is proposed as [201]–[209] (#335–#343).
Where: docs/promise-unparked
Choices:
- `apps/promise.md` is rewritten in place; its §7 still describes the app as shipped (0.12.3), stroke budgets and layer stack included, until the rebuild lands.
- `decisions-log.md` names the four [decided] items the ruling revises; how each of Z's features reads once committed stays a leaning (`apps/promise.md` §3).
Files: apps/promise.md, apps/z.md, components.md, decisions-log.md

## [212] #358 — components.md: an Extras shelf idea row (2026-11-10)
What: a registry row for the idea in #314, a shelf of the heavier apps with what each needs from the machine. Docs only: status `idea`, unranked, no folder or files.
Where: fix/184-extras-row
Choices:
- The tier keeps its row in Distro as **Extras**; the app is **Extras shelf**, a working name.
- #314 stays open as the rumination; this entry's issue exists for the row alone.
Files: components.md

## [200] #333 — Laptop basics: battery in the top bar, brightness and volume keys, Sleep and lid suspend (2026-11-10)
What: in the session the top bar shows the battery beside the clock (an arrow while charging, the alarm hue at 10% and below, nothing without one); the brightness, volume and mute keys work from the Wayfire base and are listed in Settings ▸ Windows & keys; the start menu gains Sleep, asked nothing, and the lid suspends by logind's defaults, with no lock screen. Closes #333.
Where: feature/200-laptop-basics
Choices:
- Battery from sysfs (`/sys/class/power_supply`), not UPower, in a Linux-only `zyme-shell/src/battery.rs`, read on its own thread at once and every 5 s; system batteries only (`scope` `Device` and `present` 0 left out), two batteries by their energy together. The cell is mono text in the clock's colour, `↑` before it while charging, alarm hue at ≤10% whether charging or not. Tested against sample sysfs trees (the dev machine's mouse-only tree recorded; the laptop ones written from the kernel's ABI).
- Backlight through logind's `SetBrightness` (via `busctl`), not `brightnessctl`: no package, group or udev rule (Debian's `brightnessctl` would need `brightness-udev`'s `video`/`input` rule). It is `zyme-shell --brightness up|down` (`src/backlight.rs`), so the backlight's reading stays in the shell's platform layer: firmware before platform before raw, 5% steps, never below 1% going down. No brightness slider in Settings ▸ Displays.
- Keys in `[command]`: `repeatable_binding_` for brightness and volume (repeat while held), `binding_mute`; volume through `wpctl` with `-l 1` (never past 100%, as Sound's slider); `zyme-session` depends on `wireplumber` (trixie 0.5.8-2, confirmed; already in the image). Settings lists them as five more rows (23); a media key may be bound alone, but Slint gives no text for one, so it can't be captured on the page.
- Lid: nothing shipped. trixie's logind defaults already suspend on the lid (on battery and on the charger; docked ignored), nothing in the session inhibits it, and `systemctl suspend` is `allow_active` yes. Sleep skips the windows' close and Power off's wait; the supervisor sees no exit. `zvm` keeps S3 on explicitly and gains `zvm wake`.
- Bumped zyme-shell 0.13.0, zyme-session 0.11.0, zyme-settings 0.11.0; `zyme-desktop`'s list is unchanged. Checked by tests only; Sleep in the VM and everything on a laptop (listed in `core/distro.md`) are the author's.
Files: crates/zyme-shell/{Cargo.toml,src/battery.rs,src/backlight.rs,src/power.rs,src/main.rs,src/ui_tests.rs,ui/bar.slint,ui/state.slint,ui/panels.slint,ui/desktop.slint,ui/start-menu.slint,fixtures/}, crates/zyme-session/{Cargo.toml,wayfire.ini}, crates/zyme-settings/{Cargo.toml,src/keys.rs,src/tests.rs}, Cargo.lock, vm/{zvm,README.md}, core/{shell,distro}.md, apps/settings.md, components.md

## [199] #332 — Image: SANE and CUPS in zyme-desktop, untested (2026-11-10)
What: `zyme-desktop` 0.8.0 depends on `cups`, `ipp-usb`, `sane-utils` and `sane-airscan` (driverless printing and scanning), and `user` is in `lpadmin` and `scanner` on the live ISO and after an install; no Zyme interface. `core/distro.md`'s leaning is now [decided], with how to check by hand and a size estimate. Closes #332.
Where: fix/199-sane-cups
Choices:
- Package set: the four the Spec names, all confirmed in a `debian:trixie` container (cups 2.4.10, ipp-usb 0.9.23, sane-utils 1.3.1, sane-airscan 0.99.35); no `printer-driver-*`. `libsane1`'s full backend set comes as a hard dependency. About 90 MiB installed (62 packages, simulated against an approximation of the image), an estimate, not a measured ISO.
- Live groups: `build/live/config/includes.chroot_after_packages/etc/live/config.conf.d/zyme.conf` appends `lpadmin` to live-config's `LIVE_USER_DEFAULT_GROUPS` (sourced after its defaults in 11.0.5's `init-config.sh`), rather than a `user-default-groups=` boot option that would restate the whole list. `scanner` is already in live-config's list.
- Installed groups: `setup-target` adds `lpadmin` to its list (`scanner` was there, but the group didn't exist until now) and deletes that live-config file from the target. No `zyme-installer` version bump: one group and a cleanup.
- CUPS's web interface stays as Debian ships it, on `localhost:631` only; its admin pages ask for a password `user` hasn't got, while a terminal's `/usr/sbin/lpadmin` doesn't.
- Checked on paper only: maintainer scripts and live-config read from trixie's packages, `setup-target` syntax-checked. No ISO built; the VM's Done-when (`lpstat -t`, `scanimage -L` as `user`) and real hardware are the author's.
Files: build/meta/zyme-desktop/DEBIAN/control, build/meta/zyme-installer/usr/lib/zyme-installer/setup-target, build/live/config/includes.chroot_after_packages/etc/live/config.conf.d/zyme.conf, core/distro.md, CONTEXT.md, components.md, WORKLOG.md

## [198] #331 — Docs: a hardware-tried table, the server's levels as a leaning, scan and print moved to Later (2026-11-10)
What: the author's 9 November rulings written in: a "Hardware tried" table in `core/distro.md`, the server's levels as a [leaning] (§4.7) and RunPod as an [idea] (§4.10), scan and print moved to Later in §8. Ruminations closed: #326 ([194]; spawned #330, #331, #333), #327 ([195]; #331), #328 ([196]; #331, #332). Closes #331.
Where: fix/198-docs-hardware-server
Choices:
- The table sits in `core/distro.md` §6 Research, under its own heading, with a Notes column beside machine, date, worked and didn't.
- Dates are "by 9 November 2026" (the ruminations' date); the laptop's, Razer's and Logitech's models and the laptop's failures are "to fill in".
- §4.7's leaning keeps #327's open questions (level 2 on a CUDA-free machine, easy pairing) as one [open] line; §8's moved item gains "which scanner and printer" as [open].
- `core/distro.md` §3's SANE and CUPS leaning notes the ruling, with [199] as the issue that will add the packages.
Files: core/distro.md, CONTEXT.md, decisions-log.md, WORKLOG.md

## [197] #330 — Shell: zyme-shell restarts if it crashes (2026-11-10)
What: Wayfire's autostart now runs `zyme-session --shell`, which runs `zyme-shell --panels` and starts it again 1 s after a crash, while the compositor is there; the fifth crash within a minute stops it, said in `session.log`. A clean exit (Power off, Restart, the session ending) isn't restarted. Closes #330.
Where: fix/197-shell-restarts
Choices:
- A supervising loop in `zyme-session` (`src/supervise.rs`), not a systemd user unit: the session isn't a systemd one (tty1 login, then Wayfire), and a child of Wayfire's autostart inherits `WAYLAND_DISPLAY`, `WAYFIRE_SOCKET` and the log with nothing imported, as `--follow` does. `pkill -USR1 -x zyme-shell` still reaches the shell, which keeps its process name.
- A crash is read as systemd's `Restart=on-failure` reads it: anything but code 0 or `SIGHUP`, `SIGINT`, `SIGTERM`, `SIGPIPE` (so a panic's 101 and `SIGKILL` count; Power off ends the session with `SIGTERM`). A shell that can't be started counts as a crash. Restarts stop when the compositor's socket is gone, checked after the exit and again after the delay.
- 1 s between a crash and the restart; 5 crashes within 60 s (a sliding window) ends the loop until the next login. Delay, limit and window are parameters, so the tests run with no delay.
- Bumped zyme-session 0.10.0; the shell is unchanged.
- Checked by tests and by running the built `--shell` against a stand-in `zyme-shell` that kills itself with `SIGSEGV` (four restarts, then the give-up line, in 4.4 s) and with `SIGTERM` (no restart). Not run in the VM: `pkill -SEGV -x zyme-shell` bringing the bars and taskbar back, and Power off still ending the session, are the author's.
Files: crates/zyme-session/{Cargo.toml,wayfire.ini,src/main.rs,src/supervise.rs}, Cargo.lock, core/{distro,shell}.md, components.md

## [193] #325 — Bluetooth: bluez in the image and a Settings page to pair devices (2026-11-10)
What: `bluez` and `libspa-0.2-bluetooth` join the image and Settings' depends, and Settings gains a Linux-only Bluetooth page driven through `bluetoothctl` off the UI thread: an on/off switch, the paired devices with Connect/Disconnect/Forget, the devices in range with Pair, a PIN or number asked inline, no adapter said so. Closes #325.
Where: feature/193-bluetooth
Choices:
- One worker thread, as Network's: reads are one-shot `show`, `devices`, `devices Paired`, `devices Connected`, each killed at a deadline (bluetoothctl waits for ever without bluetoothd); no `hci<N>` in `/sys/class/bluetooth` says "no adapter" before BlueZ is asked. Pairing keeps an interactive `bluetoothctl` on a pipe so its agent's prompts come back and the answers go in; after pairing it runs `trust` and `connect`, so the device reconnects after a restart.
- Scan: while the page is open a `bluetoothctl --timeout 60 scan on` is kept running (restarted after its minute, killed on leaving the page or for an action), and the page reads every 5 s. Unnamed devices are left out of the in-range list.
- Layout: the page scrolls, as Input's does; the prompt is a box under the busy line ("Pairing with …", with Cancel), not under the device's row. Area placed after Network.
- Packages confirmed in a `debian:trixie` container: `bluez` 5.82-1.1, `libspa-0.2-bluetooth` 1.4.2-1 (already a dependency of `pipewire-audio`). `bluez` is also in the live list; `zyme-desktop`'s list is unchanged, so no bump. No polkit rule: bluez's D-Bus policy lets any user talk to `org.bluez`. Bumped zyme-settings 0.10.0.
- Checked by tests only: the `show`/`devices` samples and the pairing transcripts are written from bluez 5.82's source (no adapter on the dev machine; a trixie container gave the no-daemon behaviour), not recorded off hardware. Pairing, connecting and forgetting on a real adapter is the author's, on bare metal (QEMU has no adapter).
Files: crates/zyme-settings/{Cargo.toml,src/bluetooth.rs,src/bluetooth_page.rs,src/main.rs,src/tests.rs,ui/app.slint,fixtures/bluetoothctl-*.txt}, build/live/config/package-lists/zyme.list.chroot, Cargo.lock, apps/settings.md, core/distro.md, components.md

## [192] #324 — USB drives: flash drives and hard drives mount when plugged in and show in Files (2026-11-10)
What: a removable drive is mounted by udisks when it arrives (or is there at login) and shows in Files' new DRIVES section, in the pickers too, under its label with Eject (unmount, then power off); internal disks other than the system's are listed and mount on a click. Closes #324.
Where: feature/192-usb-drives
Choices:
- `udisksctl` as a subprocess (as Settings runs `nmcli` and `wpctl`), with `lsblk --json` to list, all in `zyme_filing::drives`; the mount options are udisks' own (uid on FAT/exFAT/NTFS, ntfs3 then ntfs-3g). `udisksctl`'s "Error mounting %s: %s" lines were read from trixie's binary; the parsing is tested against recorded `lsblk` output from this machine, and the D-Bus error names are udisks' documented ones, not seen live.
- Auto-mount lives in `zyme-session --follow`, already polling every 500 ms: it reads `/proc/partitions` and the mount table and runs `lsblk` only when they change (and for 5 s after). A drive unmounted by hand stays so until re-plugged. No icon, no pop-up.
- A disk is the system's when anything on it is mounted outside `/media`, `/run/media`; ESP, MSR, Windows recovery and BIOS boot partitions are hidden. A fresh ext4 drive's root-owned top folder is given to the person with `sudo -n chown`, so ext4 can be written.
- `zyme-session` depends on `udisks2`, `ntfs-3g`, `polkitd`, `sudo` (the first three confirmed in a trixie container: 2.10.1, 2022.10.3, 126; `sudo` is in the live list already) and ships `50-zyme-drives.rules` (internal disks mount without a password for an active local `sudo` session); `zyme-files` depends on `udisks2`. `zyme-desktop`'s list is unchanged, so no bump there. `ZVM_USB=img` plugs a raw image in as a USB stick in `zvm`.
- Bumped zyme-filing 0.3.0, zyme-files 0.24.0, zyme-session 0.9.0. Checked by tests only; the VM's Done-when (copy a picture onto a `usb-storage` drive, Eject) is the author's, and nothing was mounted on the dev machine.
Files: crates/zyme-filing/src/{drives.rs,lib.rs}, crates/zyme-session/{Cargo.toml,src/main.rs,50-zyme-drives.rules}, crates/zyme-files/{Cargo.toml,src/panes.rs,src/wire.rs,src/run.rs,src/settings.rs,src/main.rs,src/tests.rs,ui/app.slint}, crates/zyme-filing/Cargo.toml, Cargo.lock, vm/{zvm,README.md}, apps/files.md, core/distro.md, components.md

## [191] #323 — Session: five workspaces, switched from the top bar and Super+1–5, windows sent with Shift+Super+1–5 (2026-11-10)
What: Wayfire runs five workspaces in a row (`vswitch`, no slide): Super+1–5 goes there, Shift+Super+1–5 takes the focused window along; the top bar's five cells show the current one and those with windows and switch on a click, and the taskbar shows the current workspace's windows. The ten binds are in the base and in Settings ▸ Windows & keys, with the clash check. Closes #323.
Where: feature/191-workspaces
Choices:
- The shell learns the workspaces from Wayfire's IPC (`ipc` + `ipc-rules`, `$WAYFIRE_SOCKET`), in a new Linux-only `zyme-shell/src/workspaces.rs`: one connection subscribed to the events that move windows, switch or move focus, each re-reading `get-focused-output` and `list-views` whole on a second connection; a window is on the workspace its middle is on. Clicks go out as `vswitch/set-workspace` and `window-rules/focus-view`. Without the socket (Hyprland, the window shape) everything is as before. Names checked against trixie's wayfire 0.9.0-5 sources, not in a running session.
- In the session the taskbar's window list comes from the IPC, not foreign-toplevel (whose handles can't be matched to workspaces); foreign-toplevel stays for Power off's closing. A taskbar click focuses the app's newest window on the current workspace.
- Alt+Tab keeps to the current workspace: trixie's `fast-switcher` already does (`WSET_CURRENT_WORKSPACE`), so nothing was changed. vswitch's own Super+Alt+arrow binds are unbound; `duration = 0`.
- Cells: the existing look (current boxed in ink, occupied muted, empty at 40%), now five, with a hover box in the line; in the window shape they stay 1 and none and a click does nothing. Settings names the rows "Workspace n" and "Window to n" (ids `workspace_n`, `send_n`); the page now scrolls, as Input's does.
- Bumped zyme-shell 0.12.0, zyme-settings 0.9.0, zyme-session 0.8.0; `zyme-desktop`'s package list is unchanged. A decisions-log entry records five workspaces superseding 13 October's "one workspace". Checked by tests only; the VM's Done-when is the author's.
Files: crates/zyme-shell/{Cargo.toml,src/workspaces.rs,src/main.rs,src/toplevels.rs,src/ui_tests.rs,ui/bar.slint,ui/state.slint,ui/panels.slint,ui/desktop.slint}, crates/zyme-session/{Cargo.toml,wayfire.ini}, crates/zyme-settings/{Cargo.toml,src/keys.rs,src/keys_page.rs,src/tests.rs,ui/app.slint}, Cargo.lock, core/{shell,distro}.md, apps/settings.md, components.md, decisions-log.md

## [190] #322 — Z: Flatten image and Merge visible trim the result to the canvas (2026-11-10)
What: Merge visible now trims the merged layer to the canvas, so what hung off it is gone, as Flatten image's canvas-sized result already was; Merge down and Merge selected keep their overhang. The trim happens inside the merge, so it is one undo step. Closes #322.
Where: fix/190-flatten-trims
Choices:
- Flatten image needed no code change: it already produced one canvas-sized layer (`zyme_format::flatten`). The work is in Merge visible: `merge_layers` gains a `to_canvas` flag, which intersects the merged rectangle (and the area kept for a blur's spread) with the canvas before compositing. I didn't reuse Clip to canvas's code because it only hides the overhang at draw time and has nothing that crops.
- If nothing visible lies on the canvas, Merge visible's result is one clear pixel at the canvas corner (or at the edge a blur's spread reaches), never a 0 × 0 layer.
- No version bump: the parallel session reworking `zyme-canvas` makes a `Cargo.toml` bump likely to conflict, and the previous issue made the same call; `components.md` is unchanged.
- Checked by tests only (`flatten_and_merge_visible_trim_to_the_canvas`), not run by hand.
Files: crates/zyme-canvas/src/piece.rs, crates/zyme-canvas/src/canvas/tests.rs, apps/z.md

## [189] #321 — Z: Ctrl+C copies the selected layers or selection, Ctrl+V pastes them as new layers (2026-11-10)
What: Mod + C copies the selected layers whole (or, with a selection, only its pixels of the current layer), Mod + X copies then deletes or clears, and Mod + V pastes them as new layers above the current one, in place, selected, one undo step; Edit ▸ Cut, Copy and Paste carry the keys (Paste greyed with nothing copied) and the keys sheet lists them. Closes #321.
Where: feature/189-z-copy-paste
Choices:
- The clipboard lives in Z (`Studio::clipboard`, a `Vec<zyme_format::Layer>`), one window only; `zyme-canvas` gains two additive calls, `Canvas::copy` and `Canvas::paste` (over `Piece::copied` and `Piece::paste`), and nothing existing in it changed. No pasting across windows or from other programs: Slint's clipboard is text only, so it's recorded as a gap in `apps/z.md`.
- Cut (Mod + X) is in: Copy, then Delete layers with nothing selected or Clear with a selection, so one undo step (Copy records none).
- A copy is what Mod + J makes: whole layers cloned (mask, adjust, blend, opacity, `derived_from`), a selection lifted as Copy to new layer lifts it (props kept, no mask), each named `<layer> copy`; pastes are unlinked from twins, the top one current and the rest selected, as dropped pictures are. Copying nothing (no layer, or nothing of the layer selected) says so and keeps the clipboard.
- New menu ids `edit.clipboard-cut`, `edit.clipboard-copy`, `edit.paste` in the Edit menu above the existing "to new layer" items, whose ids (`edit.cut`, `edit.copy`) stay; the canvas's right-click menus are unchanged.
- Bumped zyme-z 0.47.0; zyme-canvas not bumped (an additive API, and a parallel session is reworking it). Checked by tests only, not run by hand.
Files: crates/zyme-canvas/src/{canvas.rs,piece.rs}, crates/zyme-z/{Cargo.toml,src/keys.rs,src/main.rs,src/menus.rs,src/tests.rs,ui/app.slint}, Cargo.lock, apps/z.md, components.md

## [210] #346 — Z tests: the Noise mask-tip check fails by chance (2026-11-10)
What: `the_brushes_menu_gives_the_revealing_brushes_a_mask_tip` checks the white half of each tool's dab as an area (some pixel changed) instead of one pixel, so Noise's random seed can't fail it; the black half's single-pixel check stays. Noise itself is unchanged. Closes #346.
Where: fix/210-noise-tip-test
Choices:
- The area is x 4–16 px left of the dab's centre by y ±16 px (13 × 33 pixels), inside the 40 px Half tip's white half and clear of its edges.
- No other test from [185]–[187] asserts on a single Noise pixel (the canvas's `a_mask_tip_shapes_the_dab` doesn't stroke Noise), so only this one changed.
- The loop ran the built test binary filtered to `the_brushes_menu` 200 times: before the fix it failed 7 of 200, always at the white-half check; after it, 0 of 200.
Files: crates/zyme-z/src/tests.rs

## [188] #320 — .zyme files open in Z on double-click, from the desktop and Files (2026-11-10)
What: a `.zyme` double-clicked or Entered on the desktop or in Files opens in Z with its layers whole (a Viz board in Viz), each in its own window: `zyme_filing::opener` types a bundle from its manifest, the session's `zyme-mimeapps.list` names Z and Viz for those types, and `zyme-z PICTURE` loads what it's given. Closes #320.
Where: fix/188-zyme-opens-in-z
Choices:
- The association is a MIME type of Zyme's own in the session's list, not a hand-off in `zyme-filing`: `application/x-zyme` → `zyme-z.desktop` (now `Exec=zyme-z %f`, `MimeType=`), `application/x-zyme-board` → `zyme-viz.desktop`, the board falling back to a piece where nothing opens boards. The opener gives the type from the bundle itself (a directory, which no glob types); no shared-mime-info XML is shipped, since the ISO has no xdg-utils and Zyme's opener is its registry.
- The board test: the manifest carries `board` (a look) or some pixel layer is transformed, which only Viz writes (Z bakes transforms). A board with Viz's default look and nothing transformed reads as a piece, and Z opens it whole without loss.
- Files: a `.zyme` goes through the opener before the picture branch, so it no longer opens in Look; where the opener can't start anything it still opens flattened in Look. Look's arrows and Space still show pieces flattened. The desktop needed no change: a bundle is already an icon, opened through the opener.
- Z takes the first non-flag argument as a picture, made absolute, and loads it as Open image… would onto the empty canvas (so a `.zyme` opens as the piece); each open is its own process, so a second piece gets its own window.
- Bumped zyme-filing 0.2.0, zyme-z 0.46.0, zyme-files 0.23.0, zyme-session 0.7.0. Checked by unit tests (typing by manifest, the fallback, Z's argument); not run in the VM or the live session, which remains the author's check.
Files: crates/zyme-filing/{Cargo.toml,src/opener.rs}, crates/zyme-session/{Cargo.toml,zyme-mimeapps.list}, crates/zyme-z/{Cargo.toml,zyme-z.desktop,src/main.rs,src/tests.rs}, crates/zyme-viz/zyme-viz.desktop, crates/zyme-files/{Cargo.toml,src/browser.rs,src/main.rs}, Cargo.lock, apps/{files,look,z}.md, core/shell.md, components.md

## [187] #318 — Brush designer: any picture as a thresholded source, dropped in and framed (2026-11-09)
What: an image source takes any picture Z opens, from Files' picker or dropped on the window (Qt backend, as Z's drops), arrives as a cutout (a threshold added on an empty stack), is framed by scale and offset with its aspect kept, and is copied into the bundle's `inputs/` on save, `derived_from` its file name when nothing else is. Closes #318.
Where: feature/187-designer-pictures
Choices:
- Placement is three optional fields on the `image` source, `scale` (default 1, 0.25–4), `offset_x`, `offset_y` (default 0, ±0.5 of the placed picture's own size); the recipe stays version 1, since a recipe without them renders exactly as before (scale 1 is the old fill-and-crop, tested pixel for pixel). A new picture comes in at the defaults.
- Sampling: the decoded picture is cached, then resized to cover the mask `scale` times over with the `image` crate's triangle filter (which widens as it reduces, so a scaled-down picture is averaged), cached per picture at its last size, and placed on the CPU before the GPU passes; black where it doesn't reach.
- The added threshold is level 0.5, softness 0.05 (`Op::cutout`); a picked or dropped picture replaces a noise or shape source, keeping an image source's vignette. A drop goes to the recipe's own source (card 0), takes the first dropped file with a picture's extension, and boxes the mask's frame in ink while hovering; a drop of no picture says so in the status line. Cancelling the picker now says nothing.
- "Every format Z opens" is Z's `OPENS`: PNG, JPEG, WebP (the `webp` feature added) and `.zyme`, which is read flattened through `zyme-format` and saved into `inputs/` as a PNG, not as a nested bundle.
- Bumped zyme-brush-designer 0.3.0. A real drag onto the window wasn't exercised (the author's desktop is live); the drop is wired like Z's, and the rest is tested headless on the GPU path.
Files: crates/zyme-brush-designer/{Cargo.toml,src/main.rs,src/recipe.rs,src/render.rs,src/cards.rs,ui/app.slint}, Cargo.lock, core/brush-format.md, components.md

## [186] #317 — Brushes: a starter set shipped in /usr/share/zyme/brushes (2026-11-09)
What: eight starter `.zb` bundles (manifest, 16-bit mask, recipe) rendered by the designer's own renderer through a new headless `zyme-brush-designer --render <recipe.json> <out.zb>`, installed by the designer's package to `/usr/share/zyme/brushes/`, so Z's Brushes menu and the designer's library aren't empty on a fresh ISO. Closes #317.
Where: fix/186-starter-brushes
Choices:
- The bundles live in `crates/zyme-brush-designer/brushes/<name>.zb/`, each bundle's own `recipe.json` being the source: `--render brushes/x.zb/recipe.json brushes/x.zb` re-renders it in place. Installed by a cargo-deb glob asset (`brushes/**/*` → `usr/share/zyme/brushes/`, which keeps each bundle's directory).
- The set: Soft round, Hard round, Flat ellipse, Fine grain, Coarse speckle, Soft cloud, Torn edge (a hard round warped coarse then fine), Streak (a 7.5:1 ellipse warped and multiplied by Perlin noise); all 512 × 512, fixed seeds, `shape`/`noise` sources and levels, threshold, warp and combine only.
- The headless render names the brush after the bundle's file (`torn-edge.zb` → "Torn edge") unless the bundle there already has a manifest, whose name and `derived_from` it keeps; it needs no window or `zyme_app::init`, only a wgpu adapter, and fails on any render warning. `Designer::save` now goes through `save_to(name, target)`, which the CLI shares.
- Tests: `shipped_brushes_load` (each bundle through `zyme_brush::load`, manifest against mask, recipe at the same size, exactly eight); `shipped_masks_are_what_their_recipes_give` re-renders every recipe headlessly and allows a mean difference under 0.2% for another GPU's rounding (skipped with no adapter, as the designer's other GPU tests); `a_shipped_brush_saves_as_your_own` opens Torn edge, adds a blur and saves it under a new name into a scratch "your folder".
- Bumped zyme-brush-designer 0.2.0 (a new `--render` and shipped files).
Files: crates/zyme-brush-designer/{Cargo.toml,src/main.rs,brushes/*.zb/}, Cargo.lock, core/brush-format.md, components.md

## [185] #316 — Z: brush tips from the designer's masks, picked from a Brushes menu (2026-11-09)
What: Blur, Noise, Erase and the mask Brush take a tip: Round or any `.zb` from `zyme_brush::list()`, picked from a Brushes menu beside Size (thumbnails, re-read off the UI thread each time it opens, Open Brush Designer last), scaled once per stroke and read per pixel where the falloff was; a mask tip greys Softness and shows Spacing. Each tool's tip and spacing are kept in `z.json`; `--bench` gains Blur tip and Erase tip rows (4096² p95 4–8 ms, as round).
Where: feature/185-brush-tips
Choices:
- The tip is a `zyme_canvas::Stencil`, the Shape picker's type: its halvings are made once when the menu's list is read, and a press samples the nearest halving at or above the stroke's size bilinearly (`brush::Scaled`, on threads), as a shape's thumbnail is. The last scaled tip is kept in the `Canvas` and reused by the next stroke of the same tip at the same size.
- The mask's 16 bits are kept: the scaled table is `f32` 0–1, read between its four nearest values (a clear border, so no bounds test beyond one compare); the dab's area is the tip's longer side square.
- Spacing is `Settings::spacing`, a share of the size, 5–200%, 25% to start (Photoshop's tips open at 25%), shown as % in the options bar and written to `z.json` when the slider is let go, not per tick. The round tip keeps 35% of the radius.
- The menu is a popup like the Shape picker's: rows of a 37 px thumbnail (`thumb::SIDE`, 56 px) and the name, in a `Flickable` capped at the window's height less the bars and 160 px; Round's thumbnail is a soft disc drawn in Z. Open Brush Designer starts `zyme-brush-designer` beside Z's executable or on `PATH`, reaped on a thread.
- A kept tip whose bundle isn't in the list when it lands is Round again in memory and stays in `z.json` until another choice is written; before the launch's first read lands every tool is Round. Bumped zyme-canvas 0.34.0 (tips, `Settings::spacing`), zyme-z 0.45.0.
Files: crates/zyme-canvas/{Cargo.toml,src/brush.rs,src/reveal.rs,src/shapes.rs,src/canvas.rs,src/tool.rs,src/lib.rs,src/smudge.rs,src/canvas/tests.rs}, crates/zyme-z/{Cargo.toml,src/brushes.rs,src/main.rs,src/perf.rs,src/tests.rs,ui/app.slint}, Cargo.lock, apps/z.md, core/canvas.md, core/brush-format.md, core/performance.md, components.md

## [181] #306 — Build: release profile (LTO, codegen units, target CPU), measured (2026-11-09)
What: measured `lto = "fat"` + `codegen-units = 1`, and x86-64-v2 and -v3 on top, with `zyme-z --bench` (offscreen, three interleaved runs each). Every option is rejected on the numbers: no gesture gains beyond the run-to-run spread, and fat LTO makes a release rebuild of Z about 10× slower. The release profile stays Cargo's default; numbers and build times go in `core/performance.md` and `core/distro.md`.
Where: fix/181-release-profile
Choices:
- "A gain" read as a gain outside the run-to-run spread on the medians of three runs: LTO's best was Smudge's Z p50, about 5% (15.0 → 14.3 ms at 2048²), which LTO + v2 on the same code didn't repeat (15.7); summed over all 28 rows, Z's work moved 1.5% and the releases 1%. Against 3.1 → 10.5 min cold and 46 s → 7.3 min after touching zyme-canvas, no profile is added.
- Target CPU measured on top of LTO (like for like, the profile it would ship with): v2 gains nothing ≥10% on any brush or drag (best: Blur 2048² plain's release, 5.9 → 3.7 ms, a 2–8 ms column that moves that much between runs), v3 at most 7% (4096² HSL resize release 144 → 135 ms). Neither adopted; v3's numbers recorded for later.
- Not changing `zbuild`: its `podman run` passes only named variables, so a `RUSTFLAGS` set on the host would never reach `cargo deb`; recorded in `core/distro.md` that a target CPU would go in a checked-in `.cargo/config.toml` (every crate, native builds alike), not `-e RUSTFLAGS`.
- Built zyme-z alone (`cargo build --release -p zyme-z`, a fresh target dir per configuration) rather than the whole package set: Z is the gesture the bench measures and its build is most of the dependency tree.
Files: core/performance.md, core/distro.md

## [180] #305 — Z brushes: dabs across cores, cheaper falloff, no stall at the press (2026-11-09)
What: Blur, Noise, Erase and the mask Brush keep the layer as it was, their mask and their effect a 64 px tile at a time as the brush first reaches it, Smudge its pixels likewise; dabs run in bands on threads with a falloff table and slices. The press copies nothing (undo's pixels come from the tiles at the release), bakes HSL without a copy or redraw, and `below` flattens by tile as frames need it.
At 4096² (offscreen) every brush's p95 is 4–11 ms (Smudge was 27) and its press 4–13 ms (was 21–166), but Blur's as the first 4096² gesture: 12–17.
Where: feature/180-brush-speed
Choices:
- Tiles 64 × 64 (`zyme_canvas::tiles`); a dab's rows of tiles (Smudge: rows of its square) go to threads spawned per dab with `std::thread::scope`, at most 8 and at least 64 K pixels a band, as `paint_area`'s; no rayon. A blur's new tiles are blurred together from a window reaching as far as the blur (`blur_part`), two lines at a time; the falloff table has 4096 entries across the radius, read between two (a hard edge stays worked out); a byte is rounded by an add and a convert, as `round` is a call on baseline x86-64. Smudge's spacing stays 8%.
- Noise's grain is worked out per pixel (fastrand's WyRand at the pixel's step, ranged as `i32` does) so a tile needs nothing before it: the grain a run made, except that a run skipped a value about once in 10⁸ draws (`the_grain_is_the_one_a_run_made`).
- Beyond the Spec, for its 16 ms press: a brush's undo snapshot isn't copied at the press (`Piece::begin_stroke_step`; 12 ms at 4096²) but made at the release from the stroke's tiles (`Snapshot::within`), or taken from the buffer a bake or grow replaces; `Layer::bake_adjust` (zyme-format) takes the kept adjusted pixels as the layer's, and the bake no longer redraws (`a_bake_shows_the_same`).
- `hold_below` with four 4096² layers under took 40 ms, so `below` is held lazily by tile (`hold_area`, cleared only where something was ever written); a drag's overlay and a blur adjustment's averaged-down effect still make it whole. `grow_to_canvas` measured 4.6 ms and stays. A plain stroke's release now copies what it reached (8–18 ms at 4096², was 9–12).
- Bumped zyme-canvas 0.33.0, zyme-format 0.11.0 (`bake_adjust`), zyme-z 0.44.0, zyme-promise 0.12.3 (its brushes); `core/performance.md`'s [178] table goes to history, the [179] one is now "Before [180]".
Files: crates/zyme-canvas/{Cargo.toml,src/tiles.rs,src/brush.rs,src/reveal.rs,src/smudge.rs,src/piece.rs,src/history.rs,src/canvas.rs,src/rect.rs,src/lib.rs,src/canvas/tests.rs}, crates/zyme-format/{Cargo.toml,src/lib.rs}, crates/zyme-z/Cargo.toml, crates/zyme-promise/Cargo.toml, Cargo.lock, core/performance.md, core/canvas.md, apps/z.md, components.md

## [179] #304 — Z drags: move, resize, turn and distort as a view-sized overlay, full quality on release (2026-11-09)
What: a Move, resize, turn, distort or warp now draws each frame at the view's pixels (`zyme_canvas::overlay`): the moving layers, or their preview, between pictures of what's below and above them sampled once at the press, with adjustment layers above applied; no full-resolution flatten and no `warp::enlarge` until the release, which flattens once, exactly as before. At 4096² (offscreen) Move's p95 is 4–5 ms (was 28–31), Resize's 7–8 (was 33–34).
Where: feature/179-drag-overlays
Choices:
- The overlay is composited in Rust into the view's image (`View::show_overlay`), not a separate Slint `Image`: layers above, adjustment layers among them, must apply to the moving one, which only a composite does. Plain layers above in a row become one picture at the press; another blend mode or an adjustment layer stays its own layer at view size.
- A blur adjustment above is previewed as a blur of radius × zoom at the view's pixels; a Noise adjustment's cells scale the same way, its amount weakened by the cell's size on screen when under a pixel (as averaging would). Pictures are averaged down by `warp::shrink`'s whole factor, then sampled bilinearly, premultiplied (nearest at 100%+ for canvas-sized pictures, as the view).
- During the drag the layer keeps its press pixels; the preview's rectangle stands in for it in `rect_of` (handles) and `overhang`. The press flattens anything pending first, so the release's flatten is the drag's alone.
- No overlay (today's per-frame flatten, enlarge kept) while the mask is viewed alone, while Mirror's twins follow a Move, or with a layer transformed the old way ([123]) at or over the moving ones; `Piece::overlays` switches it off for the [162] tests. A wheel zoom mid-drag makes the overlay again.
- Bumped zyme-canvas 0.32.0 (new `overlay`, drags), zyme-z 0.43.0, zyme-promise 0.12.2 (its warp and resize drags); `core/performance.md`'s [177] table moved to history, the [178] one is now "Before [179]".
Files: crates/zyme-canvas/{Cargo.toml,src/overlay.rs,src/piece.rs,src/view.rs,src/canvas.rs,src/canvas/previews.rs,src/canvas/tests.rs,src/lib.rs}, crates/zyme-z/Cargo.toml, crates/zyme-promise/Cargo.toml, Cargo.lock, core/performance.md, core/canvas.md, apps/z.md, apps/promise.md, components.md

## [178] #303 — Z canvas: hand the screen only the visible area at its own size, paced to frames (2026-11-09)
What: the canvas on screen is now only the part in view, sampled at the view's physical pixels from the flatten (nearest from 100% up) or its box-averaged halvings (zoomed out) and drawn 1:1; a dirty rect refreshes the halvings and that bit of view only, a pan or zoom re-samples without flattening. Frames are paced: at most one per 16.7 ms, never before Qt's update has had room to paint.
Where: feature/178-view-sized-canvas
Choices:
- **Not premultiplied RGBA, against the Spec:** measured with Qt 6.12's raster `QPixmap::fromImage` (offscreen), every format Slint hands it (RGB888, RGBA8888, RGBA8888_Premultiplied) is converted to RGB32 for an opaque image, so none avoids the conversion; RGB888 is the cheapest (0.20 ms at 1440 × 900 against 0.43 ms premultiplied). The view stays `Rgb8Pixel`, the canvas on white.
- Levels: `zyme_canvas::view`, level k the 2 × 2 average of k − 1 (level 1 from the flatten laid on white), kept per level with its own stale rect and refreshed lazily up to the level a zoom needs; sampled from the smallest at or above the size on screen (Viz's rule), bilinear within it. Two view buffers, as the two canvases were.
- Pacing (`zyme_canvas::pace`, no rendering notifier on Qt): a frame waits 16.7 ms from the last one's start and 6 ms from the last handoff (Qt's `requestUpdate` falls due after 5 ms on X11 and offscreen, its timers fire in order), one on its way at a time. Pans and wheel zooms go through it; `show_camera` re-samples at once (keys, menus) and takes `&mut Canvas`. The camera reaches `CanvasState` with the image, so the overlays move with it.
- Noise's grain at fit now keeps 0.17 (20%) to 0.33 (38–45%) of its amplitude, not ⅔: Qt's bilinear aliased it through, the halvings average it. `grain_survives_the_screen_at_fit` runs through the view with the new floors. Past 100% pixels are squares (Qt drew them smooth; Promise's old gap).
- Bumped zyme-canvas 0.31.0 (`view`, `pace`, `Piece::redraw` returns `Shown`, `Canvas::redraw`/`sight`/`set_scale`), zyme-app 0.16.0 (`view-x`/`view-y`, the picture 1:1), zyme-z 0.42.0, zyme-promise 0.12.1.
Files: crates/zyme-canvas/{Cargo.toml,src/view.rs,src/pace.rs,src/piece.rs,src/canvas.rs,src/camera.rs,src/glue.rs,src/reveal.rs,src/perf.rs,src/lib.rs,src/canvas/tests.rs}, crates/zyme-app/{Cargo.toml,ui/canvas.slint}, crates/zyme-z/{Cargo.toml,src/main.rs,src/perf.rs}, crates/zyme-promise/{Cargo.toml,src/main.rs}, Cargo.lock, core/performance.md, core/canvas.md, apps/z.md, apps/promise.md, components.md

## [177] #302 — Performance: a timing log and benchmark for Z, and the smoothness rules (2026-11-09)
What: `ZYME_PERF=1` makes Z log a row per frame (stamp, preview, flatten, paint, handoff, interval) to `~/.cache/zyme/perf/z-<stamp>.tsv`; `zyme-z --bench` plays 7 gestures on 4 generated documents in Z's window (Qt offscreen with no display) and prints and saves p50/p95/max. New `core/performance.md` holds the seven rules, the Findings and the dev-box numbers.
Where: feature/177-perf-log-bench
Choices:
- The timings live in a new `zyme_canvas::perf` (a relaxed atomic switch, a thread-local tally, a line-buffered log; off, each point is one branch), timed in `Piece::redraw` and `Canvas::frame` and closed as rows by the shared glue (a frame, a pan move) and Z's press and release handlers; `Canvas::doing` names the action. The handoff column is `set_canvas` alone: Qt converts the image when it paints, so that cost shows in the interval.
- `--bench` runs in Z's own fully wired window with no io config (folders and `z.json` untouched), each gesture through `CanvasState`'s callbacks on a fresh document (`Canvas::clear`, not New); one move per 1 ms tick as `frame_times_at_4096`, so a move's gap is its whole cost, and Z's own work comes from the timing rows. Gestures: Blur, Noise, Erase, Smudge strokes (the mask-only Brush left out), Move, Resize (bottom right handle), Pan (Space); 2048² and 4096² noise, plain or with the layer's HSL (which a brush press bakes, [172]); 120 moves each, window 1600 × 1000.
- With no Wayland or X11 display (or `QT_QPA_PLATFORM=offscreen`) the bench sets Qt offscreen and drops `QT_QPA_PLATFORMTHEME` and `QT_IM_MODULE`: a gtk3 theme aborted with no display, and fcitx's plugin crashed in Qt's teardown at exit.
- The table goes beside the log as `z-bench-<stamp>.txt` (plain text, the printed table); `ZYME_PERF` is on for any value but empty or `0`; the binary is `zyme-z`, so it's `zyme-z --bench`.
- Bumped zyme-canvas 0.30.0 (new `perf` module, `Canvas::doing`) and zyme-z 0.41.0; Z gains `dirs` and `fastrand` (workspace). The rules also go in `decisions-log.md` and a line in `CONTEXT.md` §4.5.
Files: crates/zyme-canvas/{Cargo.toml,src/perf.rs,src/lib.rs,src/canvas.rs,src/piece.rs,src/glue.rs}, crates/zyme-z/{Cargo.toml,src/perf.rs,src/main.rs}, Cargo.lock, core/performance.md, core/canvas.md, apps/z.md, CONTEXT.md, components.md, decisions-log.md

## [174] #297 — Settings: a Date & Time page (automatic time, time zone) (2026-11-09)
What: Settings gets Date & Time after Network (Linux only): the date and time ticking, the zone and its offset, an Automatic time switch (`timedatectl set-ntp`) with the sync state in plain words, and a searchable zone list (`list-timezones`, `set-timezone`), all through one `timedatectl` worker thread.
Where: feature/174-date-time-page
Choices:
- Debian's polkit gives timedated's `set-timezone` and `set-ntp` only `auth_admin_keep` (a password through an agent, which the session hasn't), not a sudo rule as the Spec assumed, so zyme-settings ships `/usr/share/polkit-1/rules.d/50-zyme-datetime.rules`: an active local session in `sudo` may set those two without asking (`user` already has passwordless sudo). `polkitd` joins Settings' depends; `timedatectl` runs with `--no-ask-password`.
- The shell needed no change: chrono's `Local` re-reads `/etc/localtime` when its symlink's mtime moves, checked at most once a second, and timedated replaces the symlink, so the taskbar clock follows within its 1 s tick; `clock_text` now says so.
- The zone list keeps timedatectl's order (by ID, so grouped by region), each row the city in words with the ID beside it, the current one marked; the search matches anywhere in the ID, ignoring case, `_` read as a space. Only a zone in the list is ever set.
- While open the page ticks once a second (chrono's local time) and reads `timedatectl show` again every 5 s, so the sync state turns over by itself; the zones are read once, the first time the page opens.
- Bumped zyme-settings 0.8.0 (a new area); chrono joins its app feature (already in the tree through zyme-io's `pull`).
Files: crates/zyme-settings/{Cargo.toml,src/datetime.rs,src/datetime_page.rs,src/main.rs,src/tests.rs,ui/app.slint,fixtures/timedatectl-*.txt,50-zyme-datetime.rules}, crates/zyme-shell/src/main.rs, Cargo.lock, apps/settings.md, core/shell.md, components.md

## [173] #296 — Time: systemd-timesyncd and hwclock in the image; a wrong clock named in Pull's errors (2026-11-09)
What: `systemd-timesyncd` joins `zyme-desktop`'s depends and the live list, `util-linux-extra` (hwclock) the live list; a certificate rustls rejects as not yet valid or expired now reads "This computer's clock looks wrong (it says <date>). Check Settings ▸ Date & Time." in Files' Pull and Settings' Test.
Where: fix/173-time-sync
Choices:
- The error table moved from Settings' `pull_page.rs` into `zyme_io::pull::plain(&ureq::Error)`, and `list` now returns its plain sentence, so Files' Pull says the same words (its bottom bar reads "pull: Couldn't read the server: …" instead of "pull: can't read the server: <ureq's line>"); the old fallback loses the URL prefix.
- The wrong clock is recognised from the typed `rustls::CertificateError` (`Expired`, `NotValidYet` and their `…Context` forms), from ureq's `Error::Rustls` or an `Error::Io` wrapping a `rustls::Error` (the handshake's path through `complete_io`); rustls is a new workspace dependency with no features of its own, already in the tree through ureq. The other rows keep today's string matching.
- The date is chrono's local date, `%-d %B %Y` ("8 May 2026"); chrono and rustls are optional, behind zyme-io's `pull` feature.
- Bumped zyme-io 0.9.0 (new public `plain`, `list`'s error words) and zyme-desktop 0.7.0 (its depends change); Files and Settings not bumped (same pages, better words).
- The message names Settings ▸ Date & Time, which doesn't exist yet: it's #297 ([174]).
Files: crates/zyme-io/{Cargo.toml,src/pull.rs}, crates/zyme-settings/src/pull_page.rs, crates/zyme-files/src/pull.rs, Cargo.toml, Cargo.lock, build/meta/zyme-desktop/DEBIAN/control, build/live/config/package-lists/zyme.list.chroot, core/distro.md, apps/settings.md, components.md

## [172] #293 — Z: painting on an adjusted layer commits its adjustment first (fast strokes) (2026-11-08)
What: a brush stroke on a layer's pixels (Erase, Blur, Smudge, Noise) first bakes the layer's own HSL, brightness and contrast into them (Rasterise's bake without the mask), inside the stroke's undo step, so no stroke runs on an adjusted layer; mask strokes leave the adjustment live.
Where: fix/172-bake-adjust-on-stroke
Choices:
- The bake hooks in `Canvas::press_with`, right after `begin_step` and before the layer grows to the canvas, as a new `Piece::bake_adjust` (`Layer::apply_adjust`, then touch, `repixeled`, `drop_below`); being inside the gesture's snapshot makes bake + stroke one step with no history change.
- "Pixel-changing gesture" is every `Kind::is_brush` press off a mask. Warp and Move/resize/turn are left as [162] made them (their previews already adjust once at the press); Z has no fill tool.
- Status line "Adjustment applied." on a press that baked; Studio compares the layer's adjust before and after the press.
- `apps/z.md`'s Adjust bullet and `core/canvas.md`'s Adjust line describe the commit.
- Bumped zyme-canvas 0.29.0 and zyme-z 0.40.0 (strokes change the layer's adjustment).
Files: crates/zyme-canvas/src/{canvas.rs,piece.rs,canvas/tests.rs}, crates/zyme-z/src/{main.rs,tests.rs}, crates/zyme-{canvas,z}/Cargo.toml, apps/z.md, core/canvas.md, components.md

## [171] #292 — Install to disk: Calamares on the live ISO, fixed user with autologin, optional LUKS, Secure Boot (2026-11-08)
What: the live ISO gets "Install ZymeOS" in the start menu: Calamares (new `zyme-installer` config package, live only) copies the live squashfs to a disk with Erase disk or Manual, an optional LUKS root and shim + signed GRUB, then creates `user` with tty1 autologin and removes itself and the live packages.
Where: feature/171-calamares-installer
Choices:
- Root via `sudo env QT_QPA_PLATFORM=wayland WAYLAND_DISPLAY=<full socket path> calamares -c /usr/share/zyme-installer`: no polkit agent in the session for pkexec, and the live user's sudo is passwordless. `-c` keeps Zyme's settings, module configs and branding one set apart from Debian's `/etc/calamares`; `calamares-settings-debian` is still installed for its `dpkg-unsafe-io` jobs.
- The user, hostname, autologin drop-in, SSH host keys and UEFI removable path are one script (`usr/lib/zyme-installer/setup-target`, a `shellprocess` job) rather than the users module, which needs its page. `user` has no password and passwordless sudo (`/etc/sudoers.d/zyme`).
- No swap; LUKS1 with the key file in the initramfs, as Debian's settings, so GRUB asks once. GRUB's id and menu name stay Debian's (`EFI/debian`, "Debian GNU/Linux"), so the signed GRUB finds its config and the GRUB packages keep it updated; shim also goes on `EFI/BOOT` (`force_efi_extra_removable`).
- Calamares 3.3.14 has no setting to hide Alongside and Replace: on an empty disk only Erase and Manual show, but on a disk with partitions it still offers them.
- `zvm bare [ISO]` boots the ISO beside a fresh blank disk (SSH 2225, so it runs beside `zvm live`) and `zvm bare-run` boots that disk alone (2224); `ZVM_HEADLESS=1` keeps QEMU's window off the host.
Files: build/meta/zyme-installer/, build/live/config/package-lists/zyme.list.chroot, vm/zvm, vm/README.md, core/distro.md, components.md

## [170] #290 — Build: amd64 only; no arm64 builds or ISOs until the 1.0 public release (2026-11-07)
What: the author's ruling recorded: builds, ISOs and releases are amd64 only until 1.0; `zbuild`'s arm64 recipe stays, unused.
Where: fix/170-amd64-only
Choices:
- None; the ruling is the author's.
Files: CLAUDE.md, core/distro.md, decisions-log.md, WORKLOG.md

## [169] #288 — Settings: a Pull server URL on the Network page, the default preloaded, with Reset and Test (2026-11-07)
What: Settings ▸ Network ends in a Pull server field (the default preloaded) saved to `settings.json`'s `pull.server` on Enter or leaving it, with Reset and an off-thread Test that counts the server's pictures or says why not; Files reads it as each pull starts.
Where: fix/169-pull-server-setting
Choices:
- Key `pull.server`; the area, its default and the http/https-with-a-host check are a new `zyme_settings::pull` module (library half), and Files reads it through zyme-settings' store with default features off (no UI, no new HTTP client). The default saves as nothing; empty, missing or invalid stored values read as the default. `pull::SERVER` stays, now `= zyme_settings::pull::DEFAULT` (Settings can't depend on Files).
- Test reuses Pull's own listing code: the listing fetch and parse (`list`, `parse_index`, `parse_listing`, the percent codec, `Entry`) moved from Files' `pull.rs` into `zyme_io::pull`, behind a new optional `pull` feature (ureq), which only Files and Settings' `app` feature turn on; zyme-session and Files get no HTTP client from zyme-settings' library. Settings is now a second program linking ureq.
- Test's timeout is 10 s; ureq's errors become a short plain-words table (refused, timeout, no such name, 404, other status, certificate), else ureq's line. Testing an empty field tests the default.
- Saving on focus loss needed `ZField` to expose `out property <bool> has-focus` (zyme-app, no bump); the field is a `ServerField` in Settings' `app.slint`, 280 px to fit the 760 px window.
- Bumped zyme-settings 0.7.0, zyme-files 0.22.0, zyme-io 0.8.0 (new public module and feature).
Files: crates/zyme-io/{Cargo.toml,src/lib.rs,src/pull.rs}, crates/zyme-settings/{Cargo.toml,src/lib.rs,src/pull.rs,src/pull_page.rs,src/main.rs,src/tests.rs,ui/app.slint}, crates/zyme-files/{Cargo.toml,src/pull.rs,src/pulling.rs,src/tests.rs}, crates/zyme-app/ui/controls.slint, apps/settings.md, apps/files.md, components.md

## [167] #274 — Z: M adds a mask, Shift+M a hiding one (2026-11-06)
What: M runs Layer ▸ Add mask and Shift + M Add mask hiding, through the menu ids' new shared `Action::AddMask`, so the Layer menu, the layer row's and the canvas's Mask ▸ show the keys; [165]'s targeted mask and Brush follow either.
Where: fix/167-mask-keys
Choices:
- On a layer that already has a mask (an adjustment layer always does), M and Shift + M do nothing but say "This layer has a mask already." on the status line, as the menu path does; the key is still taken rather than falling through, so the item and its key behave alike.
- `Item::AddMask` goes: the two ids are `Item::Key(Action::AddMask { hides })`, the pattern every keyed item uses; the shortcut strings are added in all three menus in `ui/app.slint`.
- The Keys sheet's "Layer ▸ Add mask, hiding" row becomes M and Shift + M rows.
- Z bumped to 0.39.0 (new keys).
Files: crates/zyme-z/src/{keys.rs,menus.rs,main.rs,tests.rs}, crates/zyme-z/ui/app.slint, crates/zyme-z/Cargo.toml, apps/z.md, components.md

## [166] #273 — Z: one Select tool on Q, its kind in the options bar, quick selection by default (2026-11-06)
What: the selection tools are the kinds of one Select tool on Q: the options bar opens with a kind dropdown (quick selection by default, the last kind kept in `z.json`), then New/Add/Subtract/Intersect; Q again cycles the kinds, Shift + Q back. M, L and A are free.
Where: feature/166-one-select-tool
Choices:
- The dropdown is [130]'s `ZFlyout`, dropped from an options-bar button ("Quick selection ▾", as Shape's picker button); the slot's hold and right-click flyout, its corner mark and the Marquee/Lasso mode buttons go (the dropdown names every shape and way). The tile reads "Q / Select" whatever the kind.
- The combine buttons are the existing `CombineButton`s, moved to sit right after the dropdown; Quick still shows only Add and Subtract (its engine only adds or takes away). Hints now say Mod subtracts (Alt still does too).
- Migration: an old order's selection names (the four tools', or any of the seven kinds' ids) read as one Select at the first one's place, the rest of the order kept; the kind stays under `select` in `z.json`, so an old file keeps the kind last used and only a fresh one starts on Quick.
- Q is a new `Action::Select { back }`; `tools::key` gives the four selection `Kind`s Select's Q, and the letter search skips them. The menus test's label lookup skips the tool bar's column, since the tile's text now says "Select".
- Z bumped to 0.38.0 (keys and the bar change).
Files: crates/zyme-z/src/{select.rs,toolbar.rs,tools.rs,keys.rs,main.rs,tests.rs}, crates/zyme-z/ui/app.slint, crates/zyme-z/Cargo.toml, apps/z.md, core/app-feel.md, decisions-log.md, components.md

## [165] #272 — Z: Add mask targets the mask and puts the Brush in hand with the opposite colour (2026-11-06)
What: Add mask and Add mask hiding (Layer menu, the canvas right-click's Mask ▸, the options bar's Mask) now target the new mask and put the Brush in hand: black on a revealing mask, white on a hiding one.
Where: fix/165-mask-ready-brush
Choices:
- The rule lives in `Studio::mask_op`, beside [155]'s Invert path, so every route to `MaskOp::Add`/`AddHidden` (menu ids, the options bar's Alt + Mask) gets it; it reuses `hold_brush` (`Canvas::take_brush`) and `Piece::target_mask`.
- The colour follows the op, not the selection: Add always gives black and Add hiding white, as the spec says, whether or not a selection shaped the mask.
- Replace with selection (the options bar's Mask on a layer that has one) is left alone: it makes no new mask.
- No status line of its own: the Brush's mask hint already says what it paints and that X swaps it.
- Z bumped to 0.37.0 (Add mask behaves differently).
Files: crates/zyme-z/src/{main.rs,tests.rs}, crates/zyme-z/Cargo.toml, apps/z.md, components.md, WORKLOG.md

## [164] #271 — Z: the canvas right-click carries the layer's commands (mask, duplicate, delete, flip, rasterise, merge) (2026-11-06)
What: with a current layer, the canvas right-click adds Mask ▸ (Add mask, Add mask hiding, Layer ▸ Mask's items), Duplicate, Delete, Flip H/V, Rasterise and Merge down, by the Layer menu's ids. New Layer ▸ Rasterise bakes the layer's HSL, B/C and mask into its pixels, one undo step.
Where: fix/164-canvas-layer-menu
Choices:
- The layer items sit below the canvas's own Select and Edit items, after one separator, so the context-sensitive selection items stay where the hand expects them; no separators between the layer items (the spec's order reads as one block).
- A right-click acts on the current layer and doesn't pick the layer under the pointer: the Move tool's auto-pick is a separate rule, and the menu stays predictable.
- Slint can't join arrays, so `app.slint` spells out four canvas menus (with/without selection × with/without layer) behind one `canvas-items` (an `out` property, for the test).
- Rasterise is `Piece::rasterise` in zyme-canvas (adjust baked first, then the mask, as `Layer::shown` draws them; a disabled mask just goes); greyed (`can-rasterise`) on an adjustment layer and with no mask or adjustment. In the Layer menu it sits under Hue/Saturation.
- zyme-canvas 0.28.0 (new API), Z 0.36.0 (new command).
Files: crates/zyme-z/{ui/app.slint,src/menus.rs,src/main.rs,src/tests.rs}, crates/zyme-canvas/src/{piece.rs,canvas.rs,canvas/tests.rs}, apps/z.md, components.md

## [163] #270 — Z: Delete removes the selected layers when nothing is selected (2026-11-06)
What: with no pixel selection, Delete or Backspace runs Layer ▸ Delete (every selected layer, one undo step); with one it still clears the pixels. Layer ▸ Delete shows "Delete" when nothing is selected.
Where: fix/163-delete-layers
Choices:
- The rule lives in the keymap: `Context.selected` and a new `Action::DeleteLayers`, which Layer ▸ Delete now maps to (`Item::Delete` gone), so key and item share one action. Edit ▸ Clear stays `SelectKey::Delete` and still says "Nothing is selected."
- The last layer: deleted, leaving an empty piece, as Layer ▸ Delete already did; undo brings it back.
- Polygonal lasso: Backspace had no unanchor, so mid-trace with nothing selected it would have deleted layers. `Canvas::anchoring` now covers polygons too and Backspace takes the last corner off (`Outline::unpoint`, zyme-canvas 0.27.0); Z's polygon hint says so.
- Mod or Shift + Delete stays unbound, as `keys::selection` already declined them.
- Z bumped to 0.35.0 (a new key); the Keys sheet gets a row.
Files: crates/zyme-z/src/{keys.rs,menus.rs,main.rs,tests.rs}, crates/zyme-z/ui/app.slint, crates/zyme-canvas/src/{outline.rs,canvas/outlines.rs,keys.rs,canvas/tests.rs}, apps/z.md, components.md

## [162] #269 — Z: fast Move and resize on layers with HSL or brightness/contrast (2026-11-06)
What: a resize, turn or distort previews from the layer's pixels adjusted once at the press, never re-adjusted a frame; a Move holds the layers under it (a group's too) and the plain ones over it flat.
At 4096², a 2048² resize frame went 20/49/31 ms (none/HSL/B/C) to 13 ms for all three; a group's Move 31 to 15 ms (`move_timing`, numbers in `core/canvas.md`).
Where: feature/162-fast-move
Choices:
- The cost was the adjustment, not the image upload: a resize's enlarged preview was HSL-shifted per pixel in the flatten and its overhang again on one thread. The fix marks a preview as already adjusted (`zyme_format::Layer::set_adjusted_pixels`, `zyme-format` 0.10.0), not zeroing the props (the sliders would jump).
- The layers over a Move are cached as one picture only when all shown are normal blend with no adjustment layer among them; over-compositing is associative only to within rounding, so what was drawn from it joins `coarse` and is drawn exactly at the release (about 27 ms once).
- A group's Move holds `below` under its lowest layer; layers between members composite live. Twins moving into the cached layers let the cache go.
- Preview resolution unchanged (the display scale); the preview is the adjusted pixels resampled, the release the real pixels resampled, so undo, the kept pose and the release's pixels are as before. Warp's preview is left as it was (not Move).
- Fix in zyme-canvas (0.26.1) and zyme-format, nothing in Z; `apps/z.md` drops "a group's Move flattens the whole stack".
Files: crates/zyme-format/src/lib.rs, crates/zyme-canvas/src/{piece.rs,canvas.rs,canvas/poses.rs,canvas/previews.rs,canvas/tests.rs}, core/canvas.md, apps/z.md, components.md

## [161] #268 — Files: no hidden-files button; Ctrl+H toggles them (2026-11-06)
What: removed the `hidden` button from Files' toolbar (and the `show-hidden` property only it read); Ctrl+H, already bound, still shows and hides dotfiles, off by default.
Where: fix/161-hidden-button
Choices:
- Kept today's behaviour: the toggle is per pane, not remembered across launches; a split's new pane copies the active one's.
- The pickers and save dialog honour Ctrl+H, as they already did (the key isn't gated on `picking`).
- Added a test that Ctrl+H shows and hides dotfiles and no `hidden` button exists; no version bump, as with [160].
Files: crates/zyme-files/ui/app.slint, crates/zyme-files/src/browser.rs, crates/zyme-files/src/tests.rs, apps/files.md

## [160] #267 — Z: the Clip button leaves the options bar (C and Image ▸ Clip to canvas stay) (2026-11-06)
What: removed the Clip button from the right end of Z's options bar; C and Image ▸ Clip to canvas (checked) still flip `Canvas::clip`, kept under `clip` in `z.json`. Partly reverses [150] (#252).
Where: fix/160-clip-button
Choices:
- The whole trailing block goes (its rule and gap too), so the selection's actions are the bar's right end again, as before [150].
- `CanvasState.clipped` stays: the menu item's check mark still reads it.
- The test `clip_to_canvas_is_one_toggle_and_is_kept` is unchanged but for its doc comment, which no longer names the button; no version bump (a UI removal, no API or behaviour change worth naming).
Files: crates/zyme-z/ui/app.slint, crates/zyme-z/src/tests.rs, apps/z.md, WORKLOG.md

## [159] #266 — VM pass: Power off / Restart and window snapping in zvm (2026-11-06)
What: ran [151]'s Power off / Restart and [152]'s snapping in `zvm live` (20261106 ISO); all checks pass, nothing needed fixing here.
One failure past the checks: after Cancel in Z's sheet, closing Z by hand within the shell's 60 s wait still restarts, filed as [168] (#278).
Where: fix/159-vm-pass
Choices:
- Live ISO rather than the installed baseline, run headless with GL (`egl-headless`) so Z's window opens; `grim` in the guest for screenshots, since screendump has no surface under virgl.
- Driven by HMP `sendkey` for keys, QMP `input-send-event` (absolute, `usb-tablet`) for the pointer, SSH via a throwaway key copied in from tty2 over 9p. No change to `zvm`.
- The armed-wait bug is filed, not fixed: calling the wait off needs a design call (a visible "waiting… Cancel" sheet, focus as a signal, or a shorter wait), so `proposed`, `small`, `p3`.
Files: core/{distro,shell}.md, WORKLOG.md

## [158] #265 — Z tests: stroke_across passes screen points where press wants canvas points (2026-11-06)
What: `Canvas::press`/`drag` take canvas pixels (`pointer_down`/`pointer_moved` turn screen points with `to_canvas` first); their doc comments now say so, and `stroke_across` passes canvas points.
It was wrong: it passed only because `painted > 0` held wherever the stroke fell. A new test strokes at zoom 0.25 and 2 and checks the middle is erased; it fails with the old helper.
Where: fix/158-stroke-across
Choices:
- Parameters stay `x, y`, the space named in each doc comment, as the rest of `Canvas` does; `release` takes no point and says so.
- The new test erases a white full-canvas layer and checks alpha at the centre and a quarter down, rather than strengthening `adjustment_layers_through_z`'s asserts.
- Other helpers checked: `drag` and the inline presses already pass canvas points; every `to_screen` call feeds `pointer_down`/`pointer_moved`, which take screen points. No other fix needed.
- No version bump: doc comments and tests only.
Files: crates/zyme-canvas/src/canvas.rs, crates/zyme-z/src/{main.rs,tests.rs}, WORKLOG.md

## [156] #263 — zyme-canvas: a fast blur for large radii (box or IIR Gaussian) (2026-11-06)
What: `zyme-format` 0.9.1 draws a blur of radius 8 or more as three extended box blurs with the Gaussian's variance, cost independent of the radius: a 4096² flatten at radius 400 went from 77.5 s to 0.45 s.
The exact kernel still draws radii under 8; `.zyme` is unchanged, and a test holds the boxes within 4 bytes a channel of it. Settles [133]'s [open] blur cost.
Where: feature/156-fast-blur
Choices:
- Algorithm: extended box filtering (Gwosdek et al.), three equal boxes whose fractional end weights (in 1/1024ths) match the variance exactly, so a radius drag moves smoothly rather than in integer steps. Done in integers, premultiplied (channel × alpha), so an area is the same sum as the whole, as `flatten_area` requires.
- Cut-over at radius 8 (`BOX_FROM`): from there the boxes are as close as at 100; below, a box is a few pixels wide and the exact kernel is cheap anyway.
- Tolerance 4 bytes a channel, premultiplied and alpha (straight colour under near-zero alpha isn't compared; the mix weighs it by alpha). Measured worst on edges, a clear edge and a busy picture at radius 8–97: 4.
- Threads: `std::thread::scope` as the rest of `zyme-format` does (rows in bands across, strips of 32 columns down, `MAX_THREADS`); no rayon, which isn't a `zyme-format` dependency.
- `Effect::margin` is now the larger of the radius and the boxes' reach (up to a pixel or two more), so areas still match. `adjustment_timing` measures radius 10 instead of 8; `EXACT_REACH` left at 24.
Files: crates/zyme-format/{Cargo.toml,src/effect.rs}, crates/zyme-canvas/src/canvas/tests.rs, Cargo.lock, components.md, core/{canvas,file-format}.md, decisions-log.md, WORKLOG.md

## [157] #264 — Session: our own window snapping, past Wayfire's fixed top-edge maximise (2026-11-06)
What: rumination settled: the top-edge maximise and bottom-half snap stay, and Zyme writes no Wayfire plugin of its own; nothing is built.
Where: fix/157-snapping-ruling (closed-no-action; the ruling is in `decisions-log.md`)
Choices:
- None; both calls were the author's.
Files: decisions-log.md, core/distro.md, WORKLOG.md

## [155] #257 — Z: adjustment layers cover the whole canvas, Hide all (Alt-click, Mod+I) to paint them in (2026-11-06)
What: a new adjustment layer (Z 0.34.0, `zyme-canvas` 0.26.0's `add_adjustment(effect, hides)`) covers the whole canvas, or the selection (then dropped), tool unchanged; Alt-click on the entry adds it black, Mod+I on one inverts it, either way with the Brush in hand on white.
`zyme-format` 0.9.0 saves a uniform adjustment mask as a 1 × 1 chunk. Closes rumination #256 [154]; its ruling is in `decisions-log.md`.
Where: feature/155-whole-canvas-adjustments
Choices:
- Storage: an explicit mask, never an absent one. `Mask::compact` turns a changed adjustment mask whose pixels are all its `default` into one pixel of it on save, so a whole-canvas layer writes a 1 × 1 white chunk with `default` 255, which [132]-era readers already read as white everywhere; no new field. Pixel layers' masks and untouched chunks are left alone, so old pieces write back byte for byte.
- Alt-click is read from `canvas.alt.held()` (winit's modifiers, followed through the menu, as Load as selection already does), so there is one entry per kind and no "…, hidden" fallback item. Alt with a selection hides it (the selection's inverse), as Add mask, hiding does.
- Mod+I acts on the targeted mask, which an adjustment layer always is when current; after inverting an adjustment layer's mask, from the key or Layer ▸ Mask ▸ Invert, the Brush is put in hand with white, whatever the mask now holds.
- The dropped selection goes where Deselect puts it, so Reselect brings it back; the add stays one undo step and the selection isn't part of it.
- The status line names what happened (whole canvas, inside the selection, or hidden); existing engine tests that relied on a black start pass `hides: true`.
Files: crates/zyme-format/{Cargo.toml,src/lib.rs}, crates/zyme-canvas/{Cargo.toml,src/{canvas,piece}.rs,src/canvas/tests.rs}, crates/zyme-z/{Cargo.toml,src/{main,menus,keys,tests}.rs,ui/app.slint}, Cargo.lock, components.md, apps/z.md, core/{file-format,canvas}.md, decisions-log.md

## [153] #255 — Z: a greyscale mask brush, black hides, white reveals, X swaps, D resets (2026-11-06)
What: `zyme-canvas` 0.25.0's `Kind::Brush` paints the targeted mask with its foreground grey (`Canvas::greys`, black over white); Erase on a mask hides, Noise grains it, Restore is gone.
Z 0.33.0 shows the Brush (P) only while a mask is targeted, X swaps and D resets its greys, the options bar has the two swatches, Size, Hardness and Opacity.
Where: feature/153-mask-brush
Choices:
- Key P (for paint; B is Blur, Photoshop's P is a pen Z doesn't have), off a mask P does nothing. No glyph: Z's tool bar shows each tool's key and name, not icons. It sits after Erase in `Kind::ALL`; a stored toolbar order gets it at the end.
- Black and white only in the interface for now, no grey picker; `Greys` holds any grey (0–255) so a picker can be added later. Clicking the swatches swaps them, as X does. Hardness is 1 − the engine's softness and Opacity is its strength, so the brush engine is unchanged.
- For [155]: `Canvas::take_brush(fore)` puts the Brush in hand with `fore` painting and the opposite grey behind it (`Greys::with_fore`). A new adjustment layer uses it with white, since the layer is still black-masked (the old "Noise in hand" painted white too) until [155] changes that.
- When the mask stops being targeted (pixels' thumbnail, another layer, mask deleted, undo), the tool the Brush was taken up from comes back. Z's `show` now takes `&mut Studio` and calls `settle_brush` first, so every route is covered; `studio_glue!`'s one `show` call passes `&mut s`, which Promise's `&Studio` show still takes.
- Noise on an adjustment layer's mask now lays grain like on any mask instead of painting it in flat white; the options bar's hint names what each brush does to the mask (`mask_hint`, `effects::painting`).
Files: crates/zyme-canvas/{Cargo.toml,src/{tool,canvas,mask,reveal,glue,lib}.rs,src/canvas/tests.rs}, crates/zyme-z/{Cargo.toml,src/{tools,keys,main,effects,toolbar,tests}.rs,ui/app.slint}, Cargo.lock, components.md, apps/z.md, core/canvas.md

## [152] #254 — Session: snap two windows side by side (edge drag, Super+arrows) (2026-11-05)
What: `zyme-session` 0.6.0's base loads Wayfire's `grid` and sets `move`'s snap: a title bar dragged to the left or right edge previews and fills that half inside the bars, Super+Left/Right do the same, dragging away restores the size.
Settings 0.6.0's Windows & keys table gains Snap left and Snap right (`[grid] slot_l`/`slot_r`), clashes refused as for the rest. Not run in the VM; config and binds covered by tests.
Where: fix/152-snap-halves
Choices:
- Gap, not fixed: Wayfire 0.9's `move` maximises on a drag to the top edge and takes the bottom half on the bottom edge, with no option against either (`calc_slot` in `move.cpp`, read in trixie's 0.9.0-5 source); halving those away needs a plugin of Zyme's own, out of a `small`'s scope. The keyboard is halves only: the grid's other slots, keypad quarters and Super+Up/Down restore are bound to nothing (an empty activator, which wf-config 0.9 reads as unbound).
- Threshold: Wayfire's default 10 px for `snap_threshold` and `snap_off_threshold`; `quarter_snap_threshold = 0` so quarters need the very corner. Option names checked against trixie's `grid.xml`/`move.xml`.
- Preview is Wayfire's own, styled in the desktop language: ink at 8% (wash) fill, ink at 22% (line) 2px border; the grid's animation is `none`, as the base keeps effects off.
- Restore size is Wayfire's last windowed geometry (snap-off sends a tile request of 0), so Zyme stores nothing.
- The binds' ids are `snap_left`/`snap_right`, named "Snap left"/"Snap right", placed after Switch windows and before the launch keys.
Files: crates/zyme-session/{wayfire.ini,Cargo.toml}, crates/zyme-settings/{Cargo.toml,src/{keys,wayfire,tests}.rs}, Cargo.lock, components.md, core/{distro,shell}.md, apps/settings.md

## [151] #253 — Shell: Power off and Restart in the start menu (2026-11-05)
What: `zyme-shell` 0.11.0's start menu gets a POWER section (Power off, Restart; no Log out) in the Linux session, each asked first in a sheet; confirmed, every window is asked to close, then `systemctl poweroff`/`reboot`.
Z 0.32.0 answers a close on an unsaved piece with a close sheet (Save, Don't save, Cancel), so the save prompt comes before the action runs.
Where: fix/151-power-menu
Choices:
- Waiting: the shell counts the compositor's windows every 250 ms and acts once none is left; if any are still open after 60 s (a prompt cancelled, an app ignoring the request) it gives up, said on stderr, rather than force unsaved work closed. Close goes through `wlr-foreign-toplevel-management`'s `close`, as the window's own close button.
- The section shows only in `--panels` (`ShellState.power-shown`), never in the window shape, where it would end the dev host. It sits at the menu's bottom under a hairline with a POWER label, rows at the result rows' height and hover; the confirm sheet takes the list's place in the same panel (the overlay surface already holds the keyboard): the question, Cancel and the action as an active `ZButton`. Enter confirms, Esc and Cancel back out to the menu.
- Z had no close prompt, so one was added, modelled on the feather sheet ("UNSAVED PIECE"). Its Save goes through a new `save_then` in `studio_glue!` (`zyme-canvas` 0.24.1; `finish_save` now says whether it wrote), so a cancelled Save-where or a failed write leaves Z open. Promise isn't given one.
- The shell's debug builds now carry Slint debug info (as Settings' and Files') so the test finds the menu's items by label.
- `systemctl` runs on a thread of its own; logind's polkit default allows the active local user without a password, so nothing new ships in the image.
Files: crates/zyme-shell/{Cargo.toml,build.rs,src/{power,main,toplevels,ui_tests}.rs,ui/{start-menu,state,panels,desktop}.slint}, crates/zyme-z/{Cargo.toml,src/{main,tests}.rs,ui/app.slint}, crates/zyme-canvas/{Cargo.toml,src/glue.rs}, Cargo.lock, components.md, core/shell.md, apps/z.md

## [150] #252 — Z: Clip to canvas, a toggle on C, a button and Image ▸ Clip to canvas (2026-11-05)
What: Clip to canvas is one state, `zyme-canvas`'s (`Canvas::clip`, on by default), the same for every tool; Move no longer shows what hangs off. C, a Clip button at the right end of the options bar and (in Z) a checkable Image ▸ Clip to canvas flip it in Z 0.31.0 and Promise 0.12.0.
It's remembered under `clip` in each app's own settings file, never in `.zyme`; display only.
Where: fix/150-clip-to-canvas
Choices:
- The button is a text `ZButton` "Clip", lit (`active`) while it clips, as Anti-alias is; its hover names the state and C. Promise has no options bar, so its button sits at the right end of the tool's settings row (the name's row) in its side panel, visible with every tool. The dimming is the matte's existing `rgba(18,18,20,0.62)`, unchanged.
- Storage follows Z's `z.json`: Z's `settings.rs` moved to `zyme_io::settings` (`<slug>.json` beside `io.json`), so Promise gets `promise.json`. `zyme_canvas::clip` owns the key (`clip`, a bool) and `studio_glue!` (now taking the slug) owns `recall_clip` and `toggle_clip`, so both apps flip and write it the same way; a missing file or key clips.
- C is each app's own `Action::Clip` (`zyme_canvas::keys::clip`, plain C only: Shift + C and Mod + C stay free, Mod + Shift + C is Canvas size), not a `CanvasKey`, since it writes the app's settings; `keys::clip_sheet` is the Keys sheet's row in both. Z's menu item and button go by the id `image.clip` through `Studio::menu`.
- A checkable menu item is new to `zyme-app` 0.15.0: `ZMenuItem` gains `checkable` and `checked`, drawing ✓ before the key and exposed as accessible-checked. `CanvasState.overhang-shown` became `clipped` (default true).
- `core/app-feel.md` §3.1's "only with Move" note was rewritten in place too, as the issue's Flags replace it. Bumped zyme-canvas 0.24.0, zyme-io 0.7.0, zyme-app 0.15.0.
Files: crates/zyme-canvas/src/{clip,canvas,glue,keys,lib}.rs, crates/zyme-io/src/{settings,lib}.rs, crates/zyme-z/src/{keys,menus,main,size,toolbar,tests}.rs (settings.rs removed), crates/zyme-z/ui/app.slint, crates/zyme-promise/{src/keys.rs,src/main.rs,ui/app.slint}, crates/zyme-app/ui/{canvas,controls}.slint, crates/zyme-settings/src/display_page.rs, Cargo.toml versions, Cargo.lock, components.md, apps/{z,promise}.md, core/{canvas,app-feel}.md

## [149] #237 — Code: split the four biggest files, share the copied scaffolding, close the canvas API, Files as a library (2026-11-05)
What: Behaviour-preserving cleanup in four commits: the format's compositor, Files' main and the canvas's gesture impl split into modules; one `ZKeysSheet`, one `studio_glue!`, one `zyme_io::uri`, one camera wheel-and-drag core;
`zyme-canvas` closed to what other crates use; Files' shared half is the leaf crate `zyme-filing` (0.1.0), linked by the desktop, Look, Viz and Z.
Where: feature/149-code-cleanup
Choices:
- Names: `zyme-filing`; `composite.rs`; Files' `browser`, `panes`, `settings`, `run`, `wire`; the canvas's `canvas/{outlines,stencils,regions,poses,previews}.rs` with its tests in `canvas/tests.rs` (beside the type's files, not `src/tests.rs`). Moved Files items took `pub(crate)` wholesale.
- The canvas's nine modules other crates name (`camera`, `canvas`, `keys`, `piece`, `rect`, `scale`, `selection`, `shapes`, `transform`) stay `pub`: closing them would rename every consumer's imports to clashing root names. The other twelve are `pub(crate)`; 201 fns and 36 types lost `pub`, found by rustc over all targets, not grep. Four methods nothing called were removed, eight only tests use are `cfg(test)`.
- Only two uri-list parsers existed (shell, Viz's paste); Z's drag writes paths and thumbs only encodes. `zyme_io::uri` is the shell's reader and the encoder both used. Viz's paste now also takes `LOCALHOST` and keeps non-UTF-8 bytes on Unix; a malformed `%+X` stays literal for the shell. Existing tests cover the rest.
- `ZKeysSheet` takes `rows`, `note`, `sheet-width`, `keys-width` and `closed`, but no mod name, since the rows carry it; `set_mod_name` stays for the menus. `studio_glue!` shares folders, `pretty`, save and choose-folder; `Then` and import differ between Z and Promise, so they stay in each app.
- Bumped: zyme-app 0.14.0, zyme-io 0.6.0, zyme-canvas 0.23.0, zyme-files 0.21.0. Pull moved into the Files binary, so the `pull` feature and `default-features = false` are gone; `png` and `zyme-format` are Files' dev-deps now.
Files: crates/zyme-format/src/{lib,composite}.rs, crates/zyme-files/{Cargo.toml,src/*}, crates/zyme-filing/*, crates/zyme-canvas/src/{lib,camera,canvas,glue,*}.rs, crates/zyme-canvas/src/canvas/*, crates/zyme-app/ui/controls.slint, crates/zyme-io/src/uri.rs, crates/{zyme-z,zyme-promise,zyme-viz}/ui/app.slint, crates/{zyme-look,zyme-viz}/src/camera.rs, crates/zyme-shell/src/panels.rs, crates/zyme-thumbs/src/lib.rs, Cargo.toml, Cargo.lock, components.md, apps/{files,look,viz,settings}.md, core/{shell,drag-and-drop,file-format}.md

## [148] #223 — Settings: Input, and Windows & keys (2026-11-05)
What: Settings 0.5.0 gets Input (an XKB layout from a searchable `evdev.lst` list and its variant, key repeat, pointer speed and natural scrolling, a touchpad's tap and scrolling where one exists; Wayfire `[input]` keys) and Windows & keys (the six session binds captured by click-and-press, clashes refused and named, bare Ctrl warned, Restore defaults; centre or cascade).
`zyme-session` 0.5.0's base adds the launch binds and names Alt+Tab, which Wayfire 0.9's fast-switcher defaulted to Alt+Esc.
Where: feature/148-settings-input-keys
Choices:
- Launch binds ship as Super+E Files, Super+T foot, Super+Z Z in the base's `[command]`; the base gains `[fast-switcher] activate = <alt> KEY_TAB` (and Shift back), so the page's "Alt+Tab" is real. The start-menu bind stays where it lives, `[command] binding_start`: the page changes the key, never `command_start`.
- Capture: the combo's button gives the keyboard to a `FocusScope`; Slint's text and Ctrl/Alt/Shift/Meta map to `KEY_*` from a table; a modifier alone waits, bare Esc cancels. No Super/Ctrl/Alt (bar F-keys) is refused; Ctrl or Ctrl+Shift alone warns, Ctrl+Space excepted. Restore defaults resets the binds only, not placement.
- The `"keys"` area stores only binds moved off the base (choosing the base's again removes it), so Restore defaults gives the base's file back line for line; the defaults are constants a test holds to the base.
- Input fields are optional: one not set writes no key. One pointer speed goes to `mouse_cursor_speed` and `touchpad_cursor_speed`; the touchpad's scroll is Wayfire's `natural_scroll` (not `touchpad_natural_scroll`, checked in trixie's `input.xml`); delay 150–1000 ms, rate 5–60; sliders write on release.
- Touchpad found by name ("touchpad"/"trackpad") in `/proc/bus/input/devices`, read once with `evdev.lst` off the UI thread; `xkb-data` already comes with `libxkbcommon0` (2.42, amd64 and arm64). Settings' debug builds now carry Slint debug info (as Files') for the window tests.
Files: crates/zyme-settings/{Cargo.toml,build.rs,fixtures/{evdev-lst,proc-input-desktop,proc-input-laptop}.txt,src/{input,input_page,keys,keys_page,wayfire,lib,main,tests}.rs,ui/app.slint}, crates/zyme-session/{Cargo.toml,wayfire.ini}, Cargo.lock, apps/settings.md, core/distro.md, core/shell.md, components.md

## [147] #222 — Settings: Background and Sound (2026-11-04)
What: Settings 0.4.0 gets Background (everywhere: Zyme's own, a picture from `~/Zyme` fitted Fill/Fit/Centre/Tile, or a colour from a hex field and swatches; recent pictures as thumbnails) and Sound (Linux: outputs and inputs, default marked, volume and mute through `wpctl`).
`zyme-shell` 0.10.0's wallpaper follows `settings.json`'s `background` live, decoding and fitting pictures off the UI thread at screen size; the image ships `pipewire-audio`.
Where: feature/147-settings-background-sound
Choices:
- Recent pictures: 6, newest first, no repeats. Swatches: six neutrals from the ground to the ink (`#1a1a1a`, `#0e0e0f`, `#2a2a28`, `#3d3f3b`, `#6b6b66`, `#e9e9e3`). Sound refreshes every 2 s while open.
- The area lives in the library (`zyme_settings::background`), which the shell links without the app feature; nothing saved is Zyme's own picture (a `null` path), and the colour doubles as the ground round a Fit/Centre/Tile picture. The shell polls every 500 ms, as `zyme-session --follow`, and draws a picture composed clear at screen size over the colour.
- The volume and mute act on the default device (the first listed when none is marked), clamped to 100%; a dragged slider's volumes are coalesced by the worker, and the slider keeps the asked value until it's done so reads don't make it jump.
- `area-opened` is now shared through a small `Opened` hook list in `main.rs` (Network's attach takes it), since Slint has one handler per callback.
- `wireplumber` (wpctl) added to Settings' deb depends as `network-manager` was; the picker also offers `.zyme`, which the thumbnailer's decoder flattens. `zyme-desktop` unchanged.
Files: crates/zyme-settings/{Cargo.toml,fixtures/*,src/{background,background_page,sound,sound_page,main,network_page,lib,tests}.rs,ui/app.slint}, crates/zyme-shell/{Cargo.toml,src/{wallpaper,main}.rs,ui/{state,panels,desktop}.slint}, Cargo.lock, build/live/config/package-lists/zyme.list.chroot, apps/settings.md, core/shell.md, core/distro.md, components.md

## [146] #221 — Settings: Network over NetworkManager (nmcli) (2026-11-04)
What: Settings 0.3.0 gets a Network page (Linux only): wired and Wi-Fi status with the address, a Wi-Fi switch, the networks in range (bars, lock, joined first; rescanned every 10 s while open and on demand), joining with an inline masked password, Forget, and nmcli's errors in plain words.
The live image ships `network-manager` (also in Settings' depends); live-boot then leaves `/etc/network/interfaces` to `lo`, so ifupdown and NetworkManager don't fight.
Where: feature/146-settings-network
Choices:
- The password goes to `nmcli --ask device wifi connect` on stdin, never in argv or a file; a saved network rejoins with `connection up uuid`; joins wait 45 s. Saved networks are matched by `802-11-wireless.ssid`, not connection name.
- One worker thread runs every nmcli call in order and reads everything again after each action; one read at a time (a rescan asked for during a read is dropped). `nmcli` runs under `LC_ALL=C.UTF-8` so its errors match the plain-words table.
- No NetworkManager `conf.d`, hook or disabled service: live-boot's `9990-netbase.sh` already writes only `lo` when `/usr/sbin/NetworkManager` exists, and Debian's `[ifupdown] managed=false` skips only `lo`. Recorded in `core/distro.md`.
- The list: one row per SSID at its best signal, hidden ones left out; bars at 75/50/25/1; 802.1X networks not joined (the page says why); WPA passwords checked for 8–64 characters under the field; a wrong one shows there and the field stays open.
- The password field is a local masked `TextInput` with Show/Hide, not `ZField` (which has no password mode), so `zyme-app` is untouched; the Wi-Fi switch is On/Off buttons, as Displays' on/off.
Files: crates/zyme-settings/{Cargo.toml,src/{network,network_page,main,tests}.rs,ui/app.slint}, Cargo.lock, build/live/config/package-lists/zyme.list.chroot, apps/settings.md, core/distro.md, components.md

## [145] #220 — Settings: Displays (resolution, refresh, scale, arrangement, 15 s revert) (2026-11-04)
What: Settings 0.2.0 gets a Displays page (Linux only): each output's resolution, refresh, scale (Auto, 100–200%) and on/off, a drag-to-arrange layout snapping edge to edge, and the primary output.
Outputs are read with `wlr-randr --json`, changes written to `settings.json` and made into Wayfire `[output:NAME]` sections by the generator (`zyme-session` 0.4.0), with a "Keep these display settings?" bar reverting after 15 s.
Where: feature/145-settings-displays
Choices:
- Read through `wlr-randr --json`, run off the UI thread, added to Settings' own package depends (trixie 0.4.1, amd64 and arm64) rather than `zyme-desktop`'s. Apply only through `settings.json` and Wayfire's reload, so what's shown is what persists. The first change pins every connected output as `wlr-randr` reports it, so a revert restores exactly.
- Area shape: `displays.outputs.<connector>` = `{enabled, mode {width, height, refresh mHz}, scale, scale_auto, position {x, y}}`, plus `displays.primary` (the shell doesn't read it yet; noted in `core/shell.md`). Output sections go before the passthrough, so hand-set keys (`transform`) still join them.
- Auto scale = density over 120 dpi, to the nearest 25%, clamped to 100–200% (100% where the physical size is unknown). Modes grouped by size (largest first, preferred marked), rates fastest first; a new size keeps the rate within 0.5 Hz, else its fastest.
- On/off also counts as risky; a second risky change restarts the 15 s but keeps the first "before"; closing Settings while a change waits reverts it. The last output on has no Off.
- Arrangement: hairline rectangles at logical size, primary with a rule on top; snap on release to the nearest free edge, lining up within 8 screen px, then normalised to 0,0; a row of output names chooses whose controls show (off outputs aren't in the layout).
Files: crates/zyme-settings/{Cargo.toml,src/{displays,display_page,wayfire,lib,main,tests}.rs,ui/app.slint}, crates/zyme-session/Cargo.toml, Cargo.lock, apps/settings.md, core/shell.md, components.md

## [144] #219 — Settings: zyme-settings app frame, settings.json store, generated wayfire.ini (2026-11-04)
What: A new `zyme-settings` 0.1.0, library and app: the `settings.json` store (whole-file writes, unknown fields kept), a Wayfire ini generator, and the app's sidebar frame with About (`Se` in the start menu).
`zyme-session` 0.3.0 starts Wayfire on `~/.config/zyme/wayfire.ini`, made from the packaged base plus the settings, and `zyme-session --follow` (autostarted) remakes it on change; `zyme-desktop` 0.6.0 depends on Settings.
Where: feature/144-settings-app
Choices:
- The watcher is in `zyme-session` (`--follow`, from the base's `[autostart]`), polling `settings.json` and the base every 500 ms by mtime/size/inode, writing only when the ini's text changes, ending when the Wayland socket goes. The session links the library with `default-features = false`, so no Slint or Qt.
- A small hand ini parser: only changed lines are rewritten; an area contributes single keys (in place, else after the section's last key) or whole sections (replacing the base's, new ones appended). A raw `"wayfire": {section: {key: value}}` passthrough is the first contributor and the test path.
- Wayfire 0.9 reloads by itself: its config backend watches the folder (`IN_CREATE | IN_MOVED_TO`) and the file (`IN_CLOSE_WRITE`) and reloads on events naming it, so a rename-in applies live; recorded in `core/distro.md`.
- About's GPU is wgpu's first non-CPU adapter (Slint already links wgpu; `zyme_app` doesn't expose the backend), CPU and memory from `/proc` (sysctl on macOS), versions from `dpkg-query`; read off the UI thread.
- The sidebar is Files' places in miniature (200 px, an ink hairline round the open area). The decision was already in `CONTEXT.md` §4.2 and `decisions-log.md` (4 November); both now route to the new `apps/settings.md` rather than gaining a duplicate entry.
Files: crates/zyme-settings/{Cargo.toml,build.rs,zyme-settings.desktop,src/{lib,store,wayfire,about,main,tests}.rs,ui/app.slint}, crates/zyme-session/{src/main.rs,wayfire.ini,Cargo.toml}, Cargo.toml, build/meta/zyme-desktop/DEBIAN/control, apps/settings.md, core/distro.md, components.md, CONTEXT.md, decisions-log.md

## [143] #218 — zyme-tools: image, terminal and fetching CLI tools in the image (2026-11-04)
What: A new no-code metapackage `zyme-tools` 0.1.0 (image tools, a nicer terminal, fetching), named in the live ISO's package list but not a `zyme-desktop` dependency.
It ships `/etc/profile.d/zyme-tools.sh` (zoxide's `z`, fzf's bindings and completion, `fd`/`bat` aliases), also sourced from `/etc/bash_completion.d/` for foot's non-login shell.
Where: fix/143-zyme-tools
Choices:
- `oxipng` left out: it isn't in Debian on any suite (madison has no entry). Every other package exists in trixie for amd64 and arm64 (or as `all`).
- foot starts a non-login bash (no `login-shell` in its foot.ini), which skips profile.d, so `/etc/bash_completion.d/zyme-tools` sources the profile.d file: skel's `~/.bashrc` loads bash-completion, which reads that directory. `bash-completion` added to Depends so the path holds; a guard variable stops a login shell loading it twice. `/etc/bash.bashrc` untouched.
- fzf's bindings and completion come from `eval "$(fzf --bash)"` (fzf 0.60), not the example scripts under `/usr/share/doc/fzf`, which a trimmed image may drop.
- Both `/etc` files are listed in `DEBIAN/conffiles`, as `zyme-desktop` does for its `/etc` file. Section `metapackages`, like `zyme-desktop`.
- `zyme-desktop` not bumped: its package list is unchanged. ISO size before recorded (1,088 MiB, amd64); after is left to the next ISO build.
Files: build/meta/zyme-tools/{DEBIAN/control,DEBIAN/conffiles,etc/profile.d/zyme-tools.sh,etc/bash_completion.d/zyme-tools}, build/live/config/package-lists/zyme.list.chroot, core/distro.md, components.md

## [142] #216 — One dark Zyme title bar for every window; foot and mousepad match (2026-11-04)
What: Every window now asks for Wayfire's bar (`preferred_decoration_mode = server`, forced), restyled in `wayfire.ini` to the ground and Inter; Qt draws no frame (`QT_WAYLAND_DISABLE_WINDOWDECORATION`), foot asks for server-side.
mousepad goes dark through a small `Zyme` GTK 3 theme on Adwaita-dark, `/etc/xdg/gtk-3.0/settings.ini` and a gsettings override (Inter, JetBrains Mono in the editor).
Where: feature/142-dark-title-bar
Choices:
- Restyled Wayfire 0.9's stock `decoration` plugin rather than swap it: pixdecor isn't in trixie and firedecor is only MNT Reform's build. Its gaps (title always white, never uppercase or muted; size fixed at 0.8 of the bar; buttons its own grey, coloured on hover) are recorded in `core/distro.md`.
- `title_height = 16` (Inter at about 13px, `text-base`), `border_size = 4` (kept for grabbing), focused bar `#1a1a1a`, others `#2b2b2a` (ink at 8%); buttons kept as minimize, maximize, close.
- A small GTK theme at `/usr/share/themes/Zyme` importing Adwaita's built-in dark CSS, because GTK 3 reads no system-wide `gtk.css`; installed system-wide (`/etc/xdg`, a schema override), not per-user skel, so a person's own settings still win.
- On Wayland GTK takes theme and fonts from `org.gnome.desktop.interface`, so the override sets them there as well as in `settings.ini`; `gtk-dialogs-use-header=false` keeps dialogs under the compositor's bar too.
- Versions: zyme-session 0.2.0 (now depends on `fonts-inter`, since Wayfire needs the font installed), zyme-desktop 0.5.0 (ships the GTK files), zyme-terminal 0.1.2. foot's font (JetBrains Mono 10.5) and padding (12) left as they were: they match the intent.
Files: crates/zyme-session/{wayfire.ini,src/main.rs,Cargo.toml}, build/meta/zyme-terminal/usr/share/zyme-terminal/foot.ini, build/meta/zyme-desktop/{etc/xdg/gtk-3.0/settings.ini,usr/share/themes/Zyme/gtk-3.0/gtk.css,usr/share/glib-2.0/schemas/50_zyme.gschema.override}, core/distro.md, components.md

## [141] #215 — Viz: Board settings in the File menu (background colour, grid) (2026-11-04)
What: Viz 0.2.0's File ▸ Board settings… opens a small panel: a hex field and six swatches for the background, None/Dots/Lines for a grid that follows the camera under the pictures.
Changes are live undo steps, saved per board as the manifest's `board` (zyme-format 0.8.0 `BoardLook`), left out while unset, so old boards open and save as before.
Where: fix/141-viz-board-settings
Choices:
- Fields: `"board": {"background": "#rrggbb", "grid": "none"|"dots"|"lines"}`, each only once set, kept as strings so an unknown value never refuses a file (Viz shows its default). Recorded in `core/file-format.md` "A board's look".
- Swatches are neutral greys so the ground never tints the pictures: `#0e0e0f` (today's), `#1f1f21`, `#3a3a3d`, `#808080`, `#d6d6d0`, `#f4f4ef`. The field takes `#rrggbb` or `#rgb` live (the `#` optional, any case).
- Grid: every 32 board px at 100%, doubled as the view zooms out so lines stay 28–56 screen px apart, halved down to 4 board px zoomed in; 1 px lines at 11%, 2 px dots at 22%, white on dark grounds and black on light. One Slint `Path`, rebuilt only when the camera or the grid changes.
- The panel sits at the board's top right and isn't modal: the board's keys keep working (Mod + Z undoes a change), Esc closes it after a drag's own Esc. An undo step now holds the whole board (pictures and look).
- No key for Board settings (a menu item first, §3.4).
Files: crates/zyme-viz/src/{look,board,keys,main,tests}.rs, crates/zyme-viz/ui/app.slint, crates/zyme-format/src/lib.rs, core/file-format.md, apps/viz.md, components.md

## [140] #119 — Z: Blur, Noise and HSV adjustment layers in the interface (2026-11-04)
What: Z 0.30.0 adds Blur, Noise and Hue/Saturation/Lightness layers from Layer ▸ New adjustment layer (and a row's right-click), empty, Noise in hand; ADJUST shows their settings live, the opacity reads Amount, the options bar says what the brush does.
Rows show the kind's glyph and the mask; any layer renames by double-click or Layer ▸ Rename layer… (zyme-canvas 0.22.0 `Piece::rename_layer`).
Where: feature/140-adjustment-layers-ui
Choices:
- No keys: new items start in menus (§3.4). Noise is the brush picked, since on an adjustment layer it paints the effect in ([133]); a new Blur is 12 px, Noise 15 % at 1 px with a clock seed (two stacked don't double one grain), HSV at 0. Sliders: Radius 0–200 (exact redraws past that are slow), Size 1–32.
- The settings take ADJUST's place and its keys (Up/Down, Left/Right, double-click to the neutral value, Reset all) through the same `adjust-changed`/`released` callbacks; Noise's Amount and the layer's opacity both read Amount, as the spec says.
- Glyphs are Paths: Blur a ring with a dot, Noise a scatter of grains, Hue/Saturation a half-filled disc. The row's drag image is the mask; a dragged-out adjustment row carries no file.
- Alt + click on an adjustment layer's mask views it alone, as on any layer. Flip and Mask ▸ Apply/Delete are greyed on one; Merge down onto an adjustment layer is greyed and says why.
- Renaming needed an engine call (Z had none): one undo step through `change_props`, trimmed, an empty name ignored; Enter or focus leaving commits, Esc cancels.
Files: crates/zyme-z/src/{effects,main,menus,tests}.rs, crates/zyme-z/ui/app.slint, crates/zyme-canvas/src/piece.rs, apps/z.md, core/canvas.md, components.md

## [138] #236 — CI and release: one run per merge, advisories off the PR path, apt cache, guard rails, stamped dev builds (2026-11-04)
What: `check` runs on PRs only (master protected: both checks, up to date), advisories daily with a filed issue, Qt headers from `cache-apt-pkgs-action`, a `guard` workflow for `Closes #N`/WORKLOG/components versions.
`zbuild` stamps dev `.deb`s `<version>~git<commits>.<sha>` (`ZBUILD_RELEASE=1` for plain); the ISO filter and `prune` read it; CLAUDE.md's bump rule follows.
Where: fix/138-ci-and-release
Choices:
- `check.yml` gains a daily `schedule` on master: with no push runs, nothing else would save the Rust and apt caches in master's scope, the only scope other PRs restore from. The guard is its own workflow (`guard.yml`, Python, `.github/guard.py`) on `edited` too, so fixing the body re-runs it alone; it's not a required check. Size warning is an annotation.
- Advisories run cargo-deny 0.20.2 from `taiki-e/install-action` (pinned), so the log can be quoted; the issue is found by the title text "cargo-deny advisories" and commented on while open; schedule 06:17 UTC (cache warm 05:23).
- Commit count and SHA are taken on the host (the container has no git) and passed in as `ZBUILD_STAMP`; a dirty tree adds `.dirty<epoch>` so two builds of it still differ; release builds keep cargo-deb's `VERSION-1`.
- `zbuild check`'s and CLAUDE.md's fourth line became `cargo deny check bans licenses sources`, to stay CI's line; `vm/README.md` gives the one-time move off the old `-1` `.deb`s, which sort above dev builds of the same version.
- Branch protection set through the API (`strict`, `enforce_admins` off, no reviews); a decisions-log entry records the CI and bump-rule rulings.
Files: .github/workflows/{check,guard,advisories}.yml, .github/guard.py, build/zbuild, CLAUDE.md, vm/README.md, core/distro.md, deny.toml, decisions-log.md

## [136] #235 — Build inner loop: debug info, one Slint, workspace deps, zbuild check/sweep/prune, template (2026-11-04)
What: Line-table debug info, one Slint build for every app and the workspace, shared deps hoisted, `zbuild check`/`sweep`/`prune`, a template with a passing window test; debug `zyme-z` 362 MB.
`sweep` took `target/` from 811 GB to 559 GB; `prune` took `dist/` from 12 GB to 2.4 GB (`dist/repo` 588 MB to 190 MB).
Where: fix/136-build-inner-loop
Choices:
- One Slint needed more than its own features: `zyme-app` 0.13.1 pins the union of the features members ask of eight crates Slint links (arboard, image, serde, smithay-client-toolkit…), and `[profile.dev.build-override]` gets the same debug level, so a crate both a build script and an app use is one build. No `[workspace.lints]`: bare `cargo clippy` can't equal CI's `-D warnings` without failing local builds on warnings.
- Hoisted by hand, plus `futures-core`; the workspace `image` and `zyme-files` entries carry `default-features = false`. Only `zyme-app` bumps (its dependency list changed); the hoist changes no code or resolved version, so other crates keep theirs.
- `sweep` keeps the directories a build makes (cargo's, `debian`, `debian-arm64`, `live`, `live-arm64`) and removes the rest. Before the run, the fingerprints' access times (which cargo-sweep reads) were set back to their modify times, because the audit had read through `target/`.
- `prune` keeps the highest version of each package and architecture (`sort -V`; retired packages keep their last) and remakes the index in the build container, since the host has no dpkg-dev. ISOs are ranked by modify time.
- `cargo-deb` pinned to 3.8.0, the version in the current image; the template's `Comment=` defaults to the app's name, like its Cargo `description`.
Files: Cargo.toml, crates/*/Cargo.toml, build/zbuild, build/template/, build/Containerfile, .github/workflows/check.yml, CLAUDE.md, core/distro.md, vm/README.md, components.md

## [135] #234 — Docs re-cut for the build phase: CONTEXT, components, WORKLOG, decisions-log, piece files (2026-11-04)
What: One rewrite of the docs: CONTEXT.md gets an index, loses §3/§5's table/§6/§9, an open-only §8, the real tree and no `[suggested]`; components.md is short rows with versions; WORKLOG [01]–[100] move to `WORKLOG-2026-10.md`.
Where: feature/135-docs-recut
Choices:
- The shell's history goes to a new `core/shell.md` (eight sections), since no file owned the shell; the Start menu, Top bar and Taskbar rows are `building` at 0.9.1, like every other row in a shipped package.
- `archive/` is flat (`archive/pool.md`, `archive/library.md`), both `status: retired`; CONTEXT's section numbers are kept (§3, §6, §9 absent) so references across the repo hold.
- components.md drops the Phase column (the roadmap is gone) and adds Version; Matte and I/O config keep a little more than the rest because they have no piece file.
- CONTEXT.md is 47 KB, not 40: what's left is the §4 register, and cutting further would drop decisions or their reasons. §9's open items (in-person event, iOS and the portability rule, designer timing) moved into §8; `[unrouted]` items now go to §8, not the decisions log.
- Code comments in `zyme-files` and `zyme-hello`'s Cargo.toml that named moved or removed sections were repointed without a version bump (no behaviour changes).
Files: CONTEXT.md, components.md, WORKLOG.md, WORKLOG-2026-10.md, decisions-log.md, apps/{files,z,promise}.md, core/{canvas,shell,drag-and-drop,file-format,brush-format,distro}.md, archive/

## [134] #233 — CLAUDE.md as the one-page contract: targeted read, the check commands, the bump rule, the entry shape (2026-11-04)
What: CLAUDE.md (58 lines) names the targeted read, the four CI check lines, the version-bump rule and the WORKLOG entry shape, with the decisions-log, piece-file and `[NN]`/`#NN` rules.
CONTEXT.md §10 says the same; forward references follow the 4 November renumbering; one decisions-log entry records the audit's verdict.
Where: fix/134-claude-md-contract
Choices:
- The four check commands sit in CLAUDE.md itself; `core/distro.md` §7 "CI" keeps its description of the workflow.
- CLAUDE.md order: read rule, rules, Check, Versions, Records, layout, code; the WHY-LEDGER instruction folded into Records, "where it exists".
- WORKLOG.md's header template matches the shape (`Where` the branch, at most 5 `Choices`, no Verified lists or measurement tables).
- The renumbering was one regex pass with a dictionary over the five named files (not the gitignored WHY-LEDGER.md); the `[132]–[134]` ranges became `[132], [133], [140]`.
- CONTEXT.md §10's additions are dated notes on the existing bullets; its layout tree is left for [135].
Files: CLAUDE.md, CONTEXT.md, WORKLOG.md, decisions-log.md, components.md, apps/z.md, core/app-feel.md

## [133] #118 — zyme-canvas: the adjustment-layer engine, painted on from an empty mask (2026-11-04)
What: `zyme-canvas` 0.21.0 holds [132]'s adjustment layers in the stack behind `Canvas::adjustments` (on in Z 0.29.0, off in Promise): add a Blur, Noise or HSV layer, paint its mask with every brush, tune it live, merges bake it in.
Redraws stay exact; `piece::open` and `Canvas::open` reopen a `.zyme` whole, and Z's Open image… does so onto an empty canvas. `zyme-format` 0.7.1 threads the noise/HSV pass and the mix.
Where: PR (feature/133-adjustment-engine)
Choices:
- API: the switch is `Canvas::adjustments` (as `transforms`, `picks`); `add_adjustment(Effect)`, `adjust_effect(Effect)`, `open(Document, PathBuf)`; settings settle through `settle_props`/`revert_props` (`Step::Effect`).
- Brushes on an adjustment layer always paint its mask: Noise paints the effect in (Z has no paint brush), Erase takes it out, Blur softens the edge, Smudge drags it.
- Preview: a blur reaching past `EXACT_REACH` (24 px) is averaged down while its mask is painted or its settings dragged, and drawn exactly at the release; HSV and Noise are always exact.
- Merge down bakes the effect into the layer below alone; Merge selected/visible bake into what's under; Move, Warp, flip, apply/delete mask and Mirror duplicate don't apply.
- Z's Open image… opens a `.zyme` as the piece only onto an empty, saved canvas; with the switch off `Canvas::open` flattens and leaves `saved_to` unset. Flagged [open]: the exact Gaussian is O(radius) a pixel, so a large-radius exact redraw is slow (a format decision).
Files: crates/zyme-canvas/, crates/zyme-format/, crates/zyme-z/, Cargo.lock, components.md, apps/z.md, core/app-feel.md, decisions-log.md

## [132] #117 — zyme-format: brushed adjustment layers (Blur, Noise, HSV) in .zyme (2026-11-04)
What: zyme-format 0.7.0 reads, writes and flattens adjustment layers: an entry `"kind": "adjust"` with an `effect` (`blur`, `noise`, `hsv`) and a canvas-sized mask, mixed into the composite below through mask × opacity and the blend.
Unknown kinds are skipped, old manifests write back byte for byte, every save writes `preview.png`; Files 0.20.2 reads pixel entries only for lineage, Viz 0.1.1 leaves adjustment layers off a board.
Where: PR (feature/132-adjustment-format)
Choices:
- JSON key `effect` (tagged by `type`), not `adjust`, so it can't collide with [131]'s per-layer `Adjust`.
- Blur is a true separable Gaussian (σ = radius/3, half-width ceil(radius), premultiplied), exact for fractional radii and simple to keep byte-identical across areas.
- Noise: `amount` (1 = the brush's ±90), `size`, `seed`; offsets hashed per cell with SplitMix64. HSV uses the layer HSL's exact maths.
- Mix: premultiplied lerp towards the blended effect by mask × opacity, so alpha doesn't thicken under an HSV or noise layer.
- In memory an adjustment layer is a `Layer` with `effect: Some(..)` and 0×0 pixels; a known type that fails to parse is an error, an unknown one is skipped.
Files: crates/zyme-format/, crates/zyme-viz/src/board.rs, crates/zyme-files/src/lineage.rs, core/file-format.md, apps/z.md, components.md, decisions-log.md

## [131] #214 — Z: right panel restacked: Adjust (HSL, brightness/contrast) always visible, blend/opacity, layers at the bottom (2026-11-04)
What: Z 0.28.0's right panel reads ADJUST (hue, saturation, lightness, brightness, contrast of the current layer as five centred sliders, live, one undo step on release), then blend and opacity, then LAYERS; [122]'s sheet is gone and Mod + U focuses the section.
zyme-format 0.6.0 renames `Hsl` to `Adjust` and adds `brightness` and `contrast` (GIMP's), applied after the HSL in the same pass; zyme-canvas 0.20.0, zyme-app 0.13.0 (`ZSlider` `origin`, `double-clicked`).
Where: PR (feature/131-right-panel-adjust)
Choices:
- Formula: GIMP's non-legacy Brightness-Contrast on sRGB bytes as stored; brightness mixes towards black or white, contrast scales about ½ by tan((v/100+1)·π/4).
- One struct for all five (`Adjust`), so the flatten, the kept image and the overhang cache stay one pass and one key.
- Keys while focused: Up/Down pick a slider, Left/Right nudge (one undo step each), Esc hands the keys back; others pass to the dispatcher.
- Double-click resets one value as a second step, so undo after a reset lands on the clicked value.
- Badge renamed `hsl` → `adj`; its double-click makes that layer current and focuses the section.
Files: crates/zyme-format/, crates/zyme-canvas/, crates/zyme-app/ui/controls.slint, crates/zyme-z/, crates/zyme-promise/, crates/zyme-thumbs/, Cargo.lock, core/file-format.md, core/app-feel.md, apps/z.md, components.md, decisions-log.md

## [130] #213 — Z: selection tools fold into one toolbar slot with a flyout (2026-11-04)
What: Z 0.27.0's bar has one Select slot showing the last selection tool used; a click picks it, a 300 ms hold or a right-click opens zyme-app 0.12.0's `ZFlyout` of all seven members.
M and L pressed again go to the next member on the key; the face is kept in `z.json` (`select`), and the settings' TOOLBAR list has the group as one row.
Where: PR (feature/130-selection-flyout)
Choices:
- Members are the hand's tools: Marquee's two shapes and Lasso's three ways count as their own (seven); picking one sets tool and mode.
- Members can't be hidden one by one: the group is one settings row, hidden and moved as one.
- Cut out subject stays an action (Select ▸, Mod + Shift + O), not in the flyout.
- The face is stored under its own `select` key, so Reset keeps it; an old `toolbar` reads with the group at the first selection tool's place.
- `ZFlyout` keys: Up/Down wrapping, Home/End, Enter/Space, Esc; clamped inside the window.
Files: crates/zyme-app/ui/controls.slint, crates/zyme-z/src/{select,toolbar,main,keys,settings,tests}.rs, crates/zyme-z/ui/app.slint, components.md, apps/z.md, core/app-feel.md, decisions-log.md

## [129] #212 — Z Move: double-click picks the layer under the cursor, a click off any layer hides the handles (2026-11-04)
What: With Move in Z 0.26.0, a double-click makes the topmost visible layer showing under the cursor current, alone; a click where no layer shows hides the handles, and a press on the layer or Move again brings them back.
`zyme-canvas` 0.19.0 (`Piece::shows_at`/`layer_at`, `Canvas::double_click`, the `picks` switch), `zyme-app` 0.11.0 (`CanvasState.double-clicked`).
Where: PR (fix/129-move-picking)
Choices:
- Threshold: alpha over 25 of 255 (`PICK_ALPHA`) after the mask and the layer's opacity.
- Picking reads the layers' pixels at the click through each transform, no cached hit map: cheap, and never stale.
- Pixels hanging off the canvas count as showing; the pasteboard is empty only where no layer is.
- Slint calls `double-clicked` before the second click's release, so `@zyme/canvas.slint` passes it on after `released` and the pick never happens mid-gesture.
- Behind a `picks` switch, on in Z, off in Promise, as `transforms` is.
Files: crates/zyme-canvas/src/{canvas,piece}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/src/{main,tests}.rs, components.md, apps/z.md, decisions-log.md

## [128] #211 — Noise: pixel-fine grain instead of 4×4 cells (2026-11-04)
What: `zyme-canvas` 0.18.2 noise lays one ±90 grey offset per canvas pixel (was per 4 × 4 cell, [59]), and Noise opens at 0.15 (was 0.11); Z 0.25.1 and Promise 0.11.2 both get it.
Where: PR (fix/128-fine-grain); comment on #111.
Choices:
- White noise: blue noise cancels more in the screen's bilinear mix.
- `GRAIN_CELL` removed; strength 0.15, Zyme Draw's own.
- No separate screen-scale preview: Slint's Qt renderer scales bilinearly, so pixel grain already shows a grain per screen pixel at fit, and preview and release are the same pixels.
Files: crates/zyme-canvas/src/{reveal,tool}.rs, apps/z.md, apps/promise.md, core/app-feel.md, components.md, decisions-log.md

## [139] #210 — Z: Export as PNG writes the whole canvas; layer export becomes its own item (2026-11-04)
What: Z 0.25.0: File ▸ Export as PNG (Mod + Shift + W) writes the whole canvas flattened, canvas-sized, untrimmed, as `<piece name, or untitled>-<UTC stamp>.png`.
[91]'s behaviour is File ▸ Export layer as PNG (Mod + Alt + Shift + W); both share the output folder, naming and worker.
Where: PR (fix/127-export-whole-canvas)
Choices:
- Layer export key Mod + Alt + Shift + W (Photoshop's Export As), Z's first Alt key, taken in Z's own dispatch before the shared one, which still declines Alt; noted in `core/app-feel.md` §3.4.
- An unsaved piece exports as `untitled-<stamp>.png`; a saved one uses its file stem.
- No layers: "Import or open a picture first." and nothing written. A selection doesn't narrow the canvas export.
- The piece is cloned on the UI thread and flattened on the worker, so a big piece doesn't stall the window.
- Drags out ([117]) still carry what Export layer as PNG writes.
Files: crates/zyme-z/src/{export,main,keys,menus,drag,tests}.rs, crates/zyme-z/ui/app.slint, components.md, apps/z.md, core/app-feel.md, decisions-log.md

## [126] #209 — Look: open in a window, F toggles fullscreen (2026-11-04)
What: Files 0.20.1 starts Look without `--fullscreen`, so a double-click opens it in a window and one Esc closes it; F toggles fullscreen both ways.
Look 0.1.2: docs, `.desktop` comment and package description no longer say fullscreen.
Where: PR (fix/126-look-windowed)
Choices:
- Opening size: Look's 1200×800, the picture fitted, for Files and the default-app path alike; not fitted to the picture, so stepping doesn't resize the window.
- Look's `--fullscreen` flag kept for the command line; nothing in Zyme passes it.
- A decisions-log entry records that [126] changes [111]'s "starts fullscreen from Files".
Files: crates/zyme-files/src/look.rs, crates/zyme-look/, components.md, apps/look.md, decisions-log.md

## [137] #217 — Which terminal tools ship in the image (2026-11-04)
What: Rumination settled: a `zyme-tools` metapackage with the image-making core, terminal comforts and fetching tools, with shell init for zoxide and fzf.
Where: spawned #218 ([143])
Choices: —
Files: decisions-log.md

## [124] #184 — Text editor: ship mousepad, opened from Files and the start menu (2026-11-03)
What: zyme-desktop 0.4.0 depends on `mousepad` and ships its start-menu entry (Text Editor, glyph Tx); zyme-session 0.1.13 makes it the default for text, Markdown, JSON and TOML.
zyme-files 0.20.0's new `zyme_files::opener`, used by Files and the desktop (zyme-shell 0.9.1), reads the MIME apps lists and `.desktop` files itself and runs the default's Exec.
Where: PR (fix/124-mousepad)
Choices:
- Files' own freedesktop lookup, not xdg-open: the ISO has no `xdg-utils`. Order per the MIME apps spec; type by extension, else text if the first 4 KiB are UTF-8; every textual type falls back to `text/plain`.
- No default found, or on macOS/Windows: `open`, as before.
- The start-menu entry lives in `zyme-desktop` beside the dependency; the shell reads `StartupWMClass` as the app's id, since mousepad can't take one.
- No mousepad settings shipped; Files has no Open with, so none added.
Files: crates/zyme-files/src/{opener,main}.rs, crates/zyme-shell/src/{apps,main}.rs, crates/zyme-session/zyme-mimeapps.list, build/meta/zyme-desktop/, components.md, decisions-log.md

## [123] #183 — Viz: a reference board app, pictures on an infinite canvas, saved as .zyme (2026-11-03)
What: zyme-viz 0.1.0, new (glyph Vi, in `zyme-desktop` 0.3.5): a reference board on Slint's Qt backend; pictures dropped, pasted or imported, moved, scaled, turned, flipped and reordered, each one undo step; saved as a `.zyme` that reopens exactly.
zyme-format 0.5.0 adds the optional per-layer `Transform`, applied by the flatten; zyme-app 0.10.0 exports `TurnCursor` and `Grip`; Z 0.24.1 opens a board flattened and says so.
Where: PR (feature/123-viz)
Choices:
- Renderer: each picture is its own Slint `Image`, turned and flipped by Slint, handed the nearest of its halved levels; nothing is composited.
- Format: the transform comes after HSL and mask, before opacity and blend; `scale_y` added (left out when equal) for the free-aspect scale; rotation clockwise in degrees, quarter turns exact.
- Model: a picture is its `zyme_format::Layer` kept whole, so a re-save keeps blend, opacity, HSL and mask; undo is whole-list snapshots with shared pixels.
- Paste order: the system clipboard image (arboard), the system file list, Files' clipboard, then text naming files.
- Viz joins `io.json` as `viz` (no input), so Save opens in `~/Zyme/Viz` and other apps' draws skip it.
Files: crates/zyme-viz/, crates/zyme-format/src/{lib,transform}.rs, crates/zyme-app/ui/canvas.slint, crates/zyme-z/, build/meta/zyme-desktop/DEBIAN/control, apps/viz.md, apps/z.md, core/file-format.md, components.md, decisions-log.md

## [122] #182 — Z: hue, saturation and lightness per layer, live, in .zyme (2026-11-03)
What: zyme-format 0.4.0: `LayerProps::hsl`, applied by the flatten before mask, opacity and blend, byte-identical with none; zyme-canvas 0.18.0 sets it live on the selected layers, one step on OK, and Merge down bakes it.
Z 0.24.0: Layer ▸ Hue/Saturation… (Mod + U) opens a sheet with live preview, and adjusted rows carry an `hsl` badge.
Where: PR (feature/122-layer-hsl)
Choices:
- Colour maths: Photoshop's Hue/Saturation as GIMP models it, with lightness mixing in RGB towards black or white so ±100 reach them. Master only: no Colorize, no ranges.
- One `#[serde(flatten)] hsl: Hsl` on `LayerProps`; the JSON keys are `hue`, `saturation`, `lightness`, each left out at 0.
- The adjusted-pixel cache lives inside `zyme_format::Layer`, keyed by its HSL, so the format's own flatten reads it and the canvas keeps no parallel books.
- Merge down bakes the lower layer's HSL; copies and Mirror duplicate keep it as a prop; Cut out subject reads the raw pixels.
- The sheet sits under the bars, 420 px wide, so the canvas stays visible for the preview.
Files: crates/zyme-format/, crates/zyme-canvas/, crates/zyme-z/, crates/zyme-app/ui/controls.slint, crates/zyme-promise/, crates/zyme-thumbs/, core/file-format.md, apps/z.md, components.md, decisions-log.md

## [121] #181 — Z: menu bar, options bar, layers-only right side (2026-11-03)
What: Z 0.23.0 wears Photoshop's layout under [119]'s tiers: a slim top bar, a `ZMenuBar` (File, Edit, Image, Layer, Select; F10) holding every command, a one-row options bar for the tool and the selection's actions, and LAYERS alone on the right.
Right-click menus on the canvas, the layer rows and the mask thumbnails; every item goes by id through `Studio::menu` (`src/menus.rs`). zyme-app 0.8.0: `ZSlider` widths, `CanvasView` `context-menu`.
Where: PR (feature/121-z-menus)
Choices:
- Edit's Cut/Copy are Z's to-a-new-layer commands (Z has no clipboard, so no Paste); the flips live under Layer, since Image has no canvas flip.
- Feather… became a small modal sheet (Select ▸ Feather…, Shift + F6), as Photoshop's dialog is.
- The status line moved to a 24 px strip along the bottom; Settings… opens the old panel under both bars.
- The options bar is one row in a sideways-scrolling `Flickable`; Shape's picker became a dropdown so the row stays one row.
- Ids are dotted strings (`layer.mask.invert`); a test checks every id in `ui/app.slint` is an item.
Files: crates/zyme-z/{ui/app.slint,src/main.rs,src/keys.rs,src/menus.rs,src/tests.rs}, crates/zyme-app/ui/{controls,canvas}.slint, apps/z.md, components.md

## [120] #180 — zyme-app: a @zyme menu bar control (2026-11-03)
What: zyme-app 0.7.0: `ZMenuBar` in `@zyme/controls.slint`, titles opening `ZMenuItem` menus drawn in the window, switched by hover and Left/Right, with one level of submenus that `ZMenu` now gets too.
`Theme.mod-name` names Mod in key hints; zyme-hello 0.4.0 shows it with two window tests.
Where: PR (feature/120-menu-bar)
Choices:
- An overlay like `ZMenu`, its titles placed in the app's bar through `bar-x`/`bar-y`; outside its titles and an open menu it takes no pointer events.
- Each title carries its menu as a child, so it sits under its title with no lookup of positions.
- Data: `menus: [ZMenuBarMenu { title, items }]` declared in `.slint`, `chosen(id)` reporting ids; one submenu level (Slint structs can't nest themselves).
- No Alt mnemonics (the dispatcher declines Alt); F10 opens it by convention, recorded in `core/app-feel.md` §3.7.
- Not done: press-drag-release choosing, a submenu hover delay, scrolling a menu taller than the window.
Files: crates/zyme-app/{src/lib.rs,ui/controls.slint,ui/theme.slint}, crates/zyme-hello/, crates/zyme-files/src/roles.rs, components.md, core/app-feel.md

## [119] #179 — app-feel: four visibility tiers, new features start in menus (2026-11-03)
What: `core/app-feel.md` gains §3.7 Visibility tiers: always, contextual, menus, keys only; a new feature starts in menus and is promoted only with a stated reason, never in two visible tiers at once.
Decisions-log entry, [decided], quoting the author. Docs only.
Where: PR (fix/119-visibility-tiers)
Choices:
- Placed as §3.7 after Panels and controls; the old §3.7–§3.15 renumbered with every in-file reference (none outside the file past §3.6).
- Promotion's "stated reason" is written where the feature is specced.
Files: core/app-feel.md, decisions-log.md

## [118] #178 — Home layout: user `user`, ~/Zyme as the default input, outputs named after the app (2026-11-03)
What: zyme-io 0.5.0: `~/Zyme` is every app's default input and `~/Zyme/<App>` its default output; an old `~/Zyme/Default` input reads as `~/Zyme`; an input walk skips every app's output and `~/Zyme/shapes`.
The live ISO's user is `user` (hostname `zyme`); `zyme-session` makes `~/Zyme` with no `Default`.
Where: PR (feature/118-home-layout)
Choices:
- Folder names are `zyme_io::app_name(slug)`, as Files and Connections already showed them (`Brush designer` with a space); the function moved into `zyme-io`.
- The skip list is passed into `images` rather than read inside it, so tests stay off the real config; apps read it afresh per draw.
- The old-default rewrite happens in `Config::read`, so any later write persists it.
- `vm/zvm ssh` keeps `zyme`: that's the hand-installed baseline VM, not the live ISO.
- Versions: zyme-io 0.5.0, Promise 0.11.0, Z 0.22.0, Shotgun 0.3.0, Matte 0.3.0, Files 0.19.2, Connections 0.1.2, Session 0.1.12.
Files: crates/zyme-io/, crates/zyme-{promise,z,shotgun,matte,files,connections,session}/, build/live/auto/config, CONTEXT.md, components.md, decisions-log.md, core/{distro,pool}.md, apps/{promise,shotgun,z,connections}.md, vm/README.md

## [117] #177 — Z: drag a layer or the selection out as a PNG (2026-11-03)
What: Z 0.21.0: a layer row dragged out of Z, or with Move a Mod + drag inside the selection, lands on Files or the desktop as the PNG Export as PNG writes, offered as `text/uri-list`; a row let go on the list still reorders.
zyme-app 0.6.0: a `DragArea` over `CanvasView` (`CanvasState.drag-data`), inert unless the app fills it.
Where: PR (feature/117-z-drag-out)
Choices:
- Files' mechanism (`core/drag-and-drop.md` §6.8): the press names the file and writes it on a thread, the drag's start joins the writer.
- Every row drag is now a `DragArea` drag, each row a `DropArea` for Z's own, since a `DragArea` can't take over a gesture under way.
- Mod + press with Move inside the selection lifts; a corner still distorts, and elsewhere Mod + drag still pans (`core/app-feel.md` §3.1).
- Temporary files under `<temp>/zyme-z-drags-<pid>-<n>/`, deleted at once if no drag took them out, else when Z closes.
- The drags allow move and copy, since Files and the desktop move drags from another program.
Files: crates/zyme-app/ui/canvas.slint, crates/zyme-z/{build.rs,src/drag.rs,src/export.rs,src/keys.rs,src/main.rs,src/tests.rs,ui/app.slint}, apps/z.md, components.md, core/drag-and-drop.md, core/app-feel.md

## [116] #161 — Z: drop pictures onto the canvas as new layers (2026-11-03)
What: Z 0.20.0 takes image files dropped on its canvas: each lands as a new layer above the current one, the first centred on the drop point and the rest cascading, selected, one undo step; files it can't open are counted on the status line.
zyme-app 0.5.0: a `DropArea` in `CanvasView` (`CanvasState.takes-drops`); zyme-canvas 0.17.0: `Piece::drop_layers`, `piece::read_dropped`.
Where: PR (feature/116-z-drop)
Choices:
- As [97] settled: a Slint `DropArea` on the Qt backend in the shared view, off unless the app sets `takes-drops`, so Promise can adopt it; only Z is wired.
- Always a copy.
- Hover feedback: the view framed with a dark and a light 2 px ring; no preview of where layers land.
- The drop point is clamped onto the canvas; the cascade goes 36 px down and right and wraps back to the point.
- A drop on an empty piece doesn't refit the camera: the person aimed it.
Files: crates/zyme-app/ui/canvas.slint, crates/zyme-canvas/src/{piece,canvas,glue}.rs, crates/zyme-z/src/{main,tests}.rs, apps/z.md, components.md, core/drag-and-drop.md

## [115] #176 — Every app on Slint's Qt backend: zyme_app::init picks Qt (2026-11-03)
What: zyme-app 0.4.0: `init` selects Slint's Qt backend (the `qt` feature, on by default), falling back to winit + `femtovg-wgpu`; `init_qt` is gone and every app and package starts on Qt with `qt6-wayland`.
zyme-canvas 0.16.0 keeps Shift and Alt from the window's key events, since winit's modifiers never fire on Qt; Z's frame times on Qt at 4096² were measured (a Move paints ~10 frames/s), so follow-up #197 ([125]).
Where: PR (feature/115-qt-everywhere); spawned #197
Choices:
- `init_qt` removed outright: Files was its only caller. The `qt` feature stays so a crate could opt out.
- The build-time Qt check is unchanged: a failure under `ZYME_REQUIRE_QT` (zbuild).
- The shell is untouched: it doesn't call `init`.
- Held keys: key events feed `HeldKey` beside winit's modifiers, through capture handlers; either Shift holds, Shift or Caps Lock up lets go.
- The frame times come from an ignored test, `frame_times_at_4096` (recorded in `core/drag-and-drop.md` §6.10).
Files: crates/zyme-app/, crates/zyme-canvas/src/{keys,glue,canvas}.rs, crates/zyme-z/, crates/zyme-promise/, crates/zyme-files/, every app's Cargo.toml, build/template/Cargo.toml, CONTEXT.md, core/drag-and-drop.md, decisions-log.md, components.md, apps/{z,promise,shotgun,look,connections}.md

## [114] #175 — Cutouts: zyme-matte builds a parts library, with lineage for flat PNGs (2026-11-03)
What: `.zyme-library.json` gains `derived` (file name → `{"from", "how"}`), the lineage of flat pictures: `zyme-io` 0.4.0 writes it, `zyme-files` 0.19.0 walks it like `derived_from`.
`zyme-matte` 0.2.0 records every part and mask and takes `--library <name>` (`~/Zyme/cutouts/<name>`); `zyme-shotgun` 0.2.0 records each crop.
Where: PR (feature/114-cutouts-library)
Choices:
- The `derived` type and writer live in `zyme-io`, not `zyme-files`, so a headless Matte doesn't carry Slint's Qt backend.
- The writer is a read-modify-rename of the whole file, every other field kept, through `zyme_io::write_whole`.
- `from` is relative inside the output folder, else the canonical absolute path; nothing follows a renamed file.
- A record that can't be written isn't a failure: the parts are on disk either way.
- Z's Export as PNG records nothing yet: its piece may be unsaved, and [103] made its flatten a severing.
Files: crates/zyme-io/src/{derived,lib}.rs, crates/zyme-files/src/{tags,lineage,main}.rs, crates/zyme-matte/src/{main,run}.rs, crates/zyme-shotgun/, core/file-format.md, apps/{library,shotgun}.md, components.md, decisions-log.md

## [111] #172 — Look (zyme-look): a fullscreen image viewer opened from Files (2026-11-03)
What: a new app, `zyme-look` 0.1.0: one picture, Left/Right stepping through an order, wheel zoom to the cursor, fit and 100%, drag pan; Files 0.18.0 opens a picture there on a double-click or Enter, handing it the listing's order.
`zyme-session` 0.1.11 makes Look the default for PNG, JPEG and WebP; `zyme-desktop` 0.3.4 installs it.
Where: PR (feature/111-look)
Choices:
- The order goes over Look's stdin, NUL-separated, encoded in `zyme_files::look`: not arguments (Windows' command line, big folders), not a sort key (Files' order is also its filter).
- Opened alone, Look lists the picture's folder by name; with no picture it asks in Files' picker.
- Default handler through `/etc/xdg/zyme-mimeapps.list`, read when `XDG_CURRENT_DESKTOP=Zyme`; `.zyme` has no MIME type.
- The name strip sits under the picture, not over it (captions outside the art, `core/app-feel.md` §3.6).
- Only the picture and one neighbour either side are kept.
Files: crates/zyme-look/, crates/zyme-files/src/{look,listing,lib,main}.rs, crates/zyme-session/, build/meta/zyme-desktop/DEBIAN/control, apps/look.md, components.md

## [110] #171 — Files: the size slider reaches one full-width column (2026-11-03)
What: Files 0.17.2: the SIZE slider goes on past 512 (64–640), its last stretch growing the pictures to one column as wide as the pane; on screen they're decoded at the size shown (`zyme_thumbs::Size::Fit`, never cached).
Rows exist only for what's on screen and a screen either side, and shrink back when the pictures grow.
Where: PR (fix/110-one-column)
Choices:
- Rows keep one fixed height (letterboxed): scrolling, box selection and paging all rest on one pitch per line. A row is never taller than the pane.
- The persisted `size` is the slider value, so old settings keep their meaning.
- `Fit` is asked only past 512, in 256-pixel steps, so a resize doesn't re-decode at every pixel.
- Fitted decodes aren't cached: the freedesktop spec stops at 512, and these follow the window.
Files: crates/zyme-files/{src/main.rs,ui/app.slint}, crates/zyme-thumbs/src/lib.rs, components.md

## [109] #170 — Files: remove the bottom-right action buttons (2026-11-03)
What: Files 0.17.1: the bottom bar's action buttons are gone; every one was already in the right-click menu with its key hint. The bottom right holds only the size slider.
Where: PR (fix/109-remove-bottom-buttons)
Choices:
- No new items or keys needed; Put back and Empty trash keep no key (menu-only under [119]'s tiers).
- Patch bump: a removal with no new behaviour.
Files: crates/zyme-files/ui/app.slint, components.md

## [108] #169 — Files: Places collapse, and folders can be added, removed and reordered (2026-11-03)
What: Files 0.17.0: the places are the person's: Add to Places (a folder's menu, the path's, or a drag onto the heading), Remove, Restore default places, and a drag along the list; every sidebar heading folds its section.
Kept in `files.json` (`places` and the three folded flags), whose unknown fields are now kept.
Where: PR (feature/108-editable-places)
Choices:
- Places is the one editable list; ELSEWHERE stays a read-only view of `io.json`.
- Stored only once changed, and Restore removes the key, so later changes to the defaults reach anyone who never edited.
- A kept place whose folder is gone still shows, muted, marked `gone`, so an unmounted disk doesn't lose its place.
- The heading drop answers `copy`, never `move`, so no source takes it as leave to delete.
- Places reorder with the pointer, not a `DragArea`, which would carry the path and move the folder.
Files: crates/zyme-files/src/{places,main}.rs, crates/zyme-files/ui/app.slint, components.md

## [107] #168 — Files: the inspector shows a picture's embedded metadata (2026-11-03)
What: Files 0.16.0: `zyme_files::metadata` reads a PNG's text chunks and `eXIf` and a JPEG's EXIF, XMP and comment, and parses ComfyUI's `prompt` graph and A1111's `parameters`.
The inspector's METADATA section shows them for one selected picture, each field with **copy**; the heading folds it.
Where: PR (feature/107-inspector-metadata)
Choices:
- Shown wherever one picture is selected, not only in your own folders: it's only read.
- No EXIF crate: a small TIFF reader covers the fields shown, so nothing new for cargo-deny.
- Raw lists everything found, so ComfyUI's JSON can be copied whole; only the file's head is read.
- Copy goes through Slint's `TextInput` (its only text clipboard route), so it's the system clipboard.
- Re-read on a disk change, rebuilt only when what it carries changed, so a folder being written into doesn't make it jump.
Files: crates/zyme-files/src/{metadata,inspector,main,lib}.rs, crates/zyme-files/ui/app.slint, components.md

## [106] #167 — Files: Pull into any writable folder, warning in hidden ones (2026-11-03)
What: Files 0.15.0: Pull is offered in any folder (never the trash, a tag view or the pickers); an unwritable folder says permission denied, and a hidden one asks first in the bottom bar.
Where: PR (fix/106-pull-anywhere)
Choices:
- The question is the bottom bar's, as for Delete forever and Replace; asked every time.
- Writability is tested with a hidden probe file, not mode bits: it asks the system itself, the same on every platform.
- "Hidden" counts any component of the absolute path.
Files: crates/zyme-files/src/{pulling,main}.rs, components.md, apps/library.md

## [105] #166 — Z: hide and reorder the toolbar's tools in settings (2026-11-03)
What: Z 0.18.0: the settings panel gains a TOOLBAR list (an eye to hide a tool, a drag to reorder, Reset); a hidden tool's key still works.
The arrangement is kept in `z.json` under `toolbar` by stable names; the settings file code moved into `settings`.
Where: PR (feature/105-toolbar-settings)
Choices:
- Stable lower-case `tools::id` names, separate from the name on screen; unknown names skipped, missing tools appended.
- Reset removes the `toolbar` key, so a later default order reaches anyone who reset.
- The bar's buttons carry their index in `tools::ALL`, so dispatch is independent of the arrangement.
- Hiding every tool is allowed: the keys still work.
Files: crates/zyme-z/src/{settings,toolbar,tools,size,main,keys,tests}.rs, crates/zyme-z/ui/app.slint, apps/z.md, components.md

## [103] #164 — Z: Merge down, Merge selected and Flatten image (2026-11-03)
What: `zyme-canvas` 0.15.0: `Piece::merge` (Down, Selected, Visible, Flatten) through `zyme_format`'s own compositing, one undo step each; Mod + E and Mod + Shift + E.
Z 0.17.0: a right-click menu on the layer rows holds them.
Where: PR (feature/103-merge-flatten)
Choices:
- Export as PNG moved from Mod + E to Mod + Shift + W so Mod + E is Merge down.
- Lineage: Merge down keeps the lower layer's `derived_from`; Merge selected, visible and Flatten leave none (Flatten answered for Z as a severing).
- Merge down keeps the lower layer's name, blend, opacity and visibility, as Photoshop's.
- Flatten crops to the canvas and keeps transparency (the paper isn't a layer), named `Flattened`.
- A merge ends the merged layers' twin links and kept poses.
Files: crates/zyme-canvas/src/{piece,canvas,keys,mirror,lib}.rs, crates/zyme-z/, apps/z.md, components.md, CONTEXT.md, decisions-log.md

## [102] #163 — Z: select several layers and act on them together (2026-11-03)
What: `zyme-canvas` 0.14.0: `Piece` keeps a selection of layers beside the current one; Move, its handles, turns, distorts and flips act on the group, and visibility, opacity, blend, duplicate, delete and arrange on all selected, one undo step each.
Z 0.16.0: Mod/Shift + click on the rows, an eye per row, Duplicate, Delete and an Opacity slider; zyme-app 0.3.7: `ZSlider` `released`.
Where: PR (feature/102-multi-layer)
Choices:
- Shift + click selects the range from the current layer and leaves it current, so it anchors the next range.
- The opacity slider shows the current layer's value and sets every selected layer to it.
- Select all layers (Mod + Alt + A) not bound: the dispatcher declines Alt; left for the menu bar.
- Group transforms keep each layer's pose; a group's handles resize through the transform's map.
- With Mirror on, a selected twin isn't a source: it follows by mirroring.
Files: crates/zyme-canvas/src/{piece,canvas,history,transform,keys}.rs, crates/zyme-app/ui/controls.slint, crates/zyme-z/, apps/z.md, components.md

## [101] #162 — Z: drag layers up and down the stack, with Mod+[ and Mod+] (2026-11-03)
What: `zyme-canvas` 0.13.0: `Piece::move_layer` and `Piece::arrange` (up, down, top, bottom), one undo step each, with everything kept by index following the layer.
Z 0.15.0: a row dragged up or down lands where an ink rule shows, Esc cancels; Mod + ] and Mod + [ (Shift: top, bottom).
Where: PR (feature/101-layer-reorder)
Choices:
- Drag threshold 8 px, as Files' rows; no auto-scroll, since the panel doesn't scroll.
- A dragged layer that wasn't current becomes current, as in Photoshop; the keys move only the current layer.
- Twins keep their link through a reorder, which isn't mirrored onto them.
Files: crates/zyme-canvas/src/{piece,history,mirror,canvas,keys,lib}.rs, crates/zyme-z/, apps/z.md, components.md

## [113] #174 — A text editor: a package now, or our own (2026-11-03)
What: rumination. Package now, mousepad (GTK3, already on the ISO); our own editor only if it earns a place.
Where: spawned #184 ([124]).
Choices: none.
Files: none.

## [112] #173 — A reference board app (2026-11-03)
What: rumination. Its own app, Viz (`zyme-viz`); boards are `.zyme` pieces with an optional layer transform so pictures keep full resolution. The viewer ([111], #172) is named Look.
Where: spawned #183 ([123]).
Choices: the optional layer transform in the manifest, and Z baking it on open, were decided in triage to make the issue buildable.
Files: none.

## [104] #165 — Z: HSV per layer (2026-11-03)
What: rumination. A live per-layer property in Photoshop's HSL model, Layer ▸ Hue/Saturation… (Mod+U), applied by `zyme-format`'s flatten for every reader. Adjustment layers ([73]–[75]) stay parked.
Where: spawned #182 ([122]).
Choices: none.
Files: none.
