# Work log

A compact history of completed GitHub issues, newest first. Each entry:

```
## [NN] #<issue> — <title> (<date>)
What: 1–2 lines on what was done.
Where: master / PR #N (merged) / spawned #N, #N / closed-no-action.
Choices: decisions the executor made on its own.
Files: the main files touched.
```

## [09] #9 — Drag files between windows and the desktop (2026-10-15)
What: Rumination. Slint 1.18/winit only do drag and drop inside one window; real dragging between windows needs a platform layer in zyme-app.
Where: spawned #10 (shared cut/copy/paste clipboard, desktop and zyme-files), #11 (drag-and-drop layer, deferred).
Choices: the author chose clipboard now, drag later; the library and Promise are left out for now.
Files: none.
