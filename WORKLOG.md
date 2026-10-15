# Work log

A compact history of completed GitHub issues, newest first. Each entry:

```
## [NN] #<issue> — <title> (<date>)
What: 1–2 lines on what was done.
Where: master / PR #N (merged) / spawned #N, #N / closed-no-action.
Choices: decisions the executor made on its own.
Files: the main files touched.
```

## [03] #3 — Shared right-click menu control in zyme-app (2026-10-15)
What: Added `ZMenu`/`ZMenuItem` to `@zyme/controls.slint`. It is an in-window overlay menu with labels, shortcut hints, disabled items and separators. It opens at the pointer, flips at the window edges and closes on a choice, Escape or a press outside, with Up/Down/Home/End/Enter. zyme-files opens it on right-click for new folder, rename, copy/cut/paste and trash.
Where: PR #13
Choices:
- An overlay rather than PopupWindow, so it works in the shell's custom layer-shell platform. The consumer places it last in the window, filling it.
- Items are reported by string `id`. `closed` fires before `chosen`, so focus can be handed back before the action runs.
- Slint functions can't loop or recurse, so keyboard seeking is unrolled to 8 steps.
- Visuals: ground panel, hairline line border, scrim shadow, 26px rows, wash highlight, mono muted shortcut hints, min width 176px.
- Right-click selects an unselected item, keeps an existing selection, and clears the selection on empty space. No menu in pick mode. The outside press that closes the menu is swallowed.
- I checked that the shell can import `@zyme/controls.slint`.
Files: crates/zyme-app/ui/controls.slint, crates/zyme-app/src/lib.rs, crates/zyme-files/ui/app.slint, components.md

## [02] #2 — Desktop shows the contents of ~/Desktop (2026-10-15)
What: The shell's desktop lists the Pool then the platform Desktop folder (created if missing, dot-files hidden) in a column-first name-sorted grid with zyme-thumbs thumbnails, polls it for changes, selects like zyme-files, and opens folders in zyme-files and files with the platform default; both shapes.
Where: PR #12
Choices: polling on the shell's 1 s tick (no notify crate); zyme-files gained a lib target (`zyme_files::listing`) for reuse; pure natural name sort (folders not first); 104px pitch / 96px tiles / 24px margin; one-line elided sans text-xs labels like zyme-files' grid; 128px thumbnails; wallpaper layer surface takes keyboard OnDemand so Ctrl/Shift reach it; selection rule re-implemented from zyme-files' press.
Files: crates/zyme-shell/src/desktop.rs, crates/zyme-shell/src/main.rs, crates/zyme-shell/src/panels.rs, crates/zyme-shell/ui/desktop-icons.slint, crates/zyme-files/src/lib.rs, components.md

## [01] #1 — Write down the issue workflow in CONTEXT.md and CLAUDE.md (2026-10-15)
What: Added an "Issues" subsection to CONTEXT.md §10 (labels, priority, routing by scope, author-only promotion, order prefix and dependencies, WORKLOG, relation to components.md) and a matching rule in CLAUDE.md.
Where: master
Choices: placed "Issues" after "Session behaviour" and before "Git-specific conventions", tagged [decided] 15 October 2026 with italic *why* lines; the CLAUDE.md rule is one bullet under "Rules that matter most" pointing at §10; the existing [suggested] "Open questions versus GitHub issues" line is left as is, since it agrees.
Files: CONTEXT.md, CLAUDE.md, WORKLOG.md

## [09] #9 — Drag files between windows and the desktop (2026-10-15)
What: Rumination. Slint 1.18/winit only do drag and drop inside one window; real dragging between windows needs a platform layer in zyme-app.
Where: spawned #10 (shared cut/copy/paste clipboard, desktop and zyme-files), #11 (drag-and-drop layer, deferred).
Choices: the author chose clipboard now, drag later; the library and Promise are left out for now.
Files: none.
