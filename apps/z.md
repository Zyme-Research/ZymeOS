---
type: app
status: specced
priority: P1
constraint: depth
platforms: linux, mac, windows
connects: [app-feel, file-format, brush-format, promise, io, app-template]
updated: 2026-10-24
---

# Z

*Named 24 October 2026.*

## 1. Purpose

One canvas app with every canvas feature Zyme wants and no limits attached: the place where the feel of working in Zyme is settled before any opinion is layered on. Building Promise kept surfacing the same atoms (the camera, how a brush behaves, warp, resizing, keys) that had nothing to do with Promise's opinion and were decided while fixing it. Here they're decided once. Promise, a Rust rebuild of Zyme Draw and later apps become **derivations**: each its own app on the same canvas, adding its own constraints.

## 2. Decided

*24 October 2026 (`decisions-log.md`).*

- **A shared crate, separate apps.** The canvas is a library, `zyme-canvas`; Z and every derivation are separate binaries on top of it. *That keeps `CONTEXT.md` §4's [decided] "separate applications sharing a file layer, rather than one shared-canvas process with plugins": a derivation is its own app, not a mode.*
- **The base has no opinions.** No budgets, no blind import, no fixed tool set as a rule. Anything that limits or shapes the work belongs to a derivation. *Each app is its own opinion; the base is where none is imposed.*
- **Undo is a switch.** `zyme-canvas` implements undo, and each app built on it turns it on or off. Promise turns it off. *Revises `CONTEXT.md` §4.1's "recoverability is not a design goal" for canvas apps: it's available, never a default the format promises.*
- **The feel rules are `core/app-feel.md`**, and Z is where new ones are found and tested first.
- **Promise is parked** and keeps working as it is. `zyme-canvas` is extracted from it, and Promise is rebuilt on top later.

## 3. Leaning

- **The first Z is Promise without its opinion:** every Promise tool (move and resize, blur, noise, erase, smudge, warp, blend modes, import), no budgets, import by choice as well as at random, undo on.
- **Grows one feature at a time.** Each new feature's feel is settled here and written into `core/app-feel.md` before a derivation adopts it. *"Every feature" is a direction, not the first build (principle 6).*
- **Derivations, as they're known now:** Promise (budgets, no undo), a Rust Zyme Draw (cards and decks on the same canvas), later constraint packs.

## 4. Open questions

- **What's base and what's opinion**, case by case: is random import an opinion? The canvas size? The five blend modes? (The rumination issue holds this.)
- **Undo's shape:** per gesture, how deep, how much memory; and does turning it off in a derivation leave any trace in the piece (`CONTEXT.md` §8, item 5's manifest flag)?
- **How a derivation is built:** a feature flag set on `zyme-canvas`, a small app crate wiring tools and limits, or a declarative description of the opinion?
- **Where Z ships:** in the core, or as a tool for the author only while the feel is being found?

## 5. Ideas

- Derivations as "opinion files": a short description of limits and tool set that Z can run, so trying an opinion is cheap before it becomes its own app.
- Z as the reference that every derivation's feel is checked against: same gesture, same result.

## 6. Research

- Promise (`apps/promise.md`, `crates/zyme-promise/`): the source of the canvas.
- Zyme Draw: the source of most of the feel (`core/app-feel.md` §6).
- `CONTEXT.md` §2, principle 9: "a diversity of personalities around one purpose, plus a few robust tools that go deep in a narrow domain."

## 7. MVP

1. ~~**Extract `zyme-canvas` from Promise**, with Promise unchanged on top of it.~~ *Done (#108, [66]): `crates/zyme-canvas/` 0.1.0; Promise 0.9.1 runs on it. An app wires a `Canvas<T, B>` with its own tool set (`Tool`, each mapped to a `Kind`) and an optional `Budget` (`Unlimited` for none). The canvas's overlays still live in Promise's `ui/app.slint`: Z has to share them.*
2. **Z itself**: a new app on `zyme-canvas` with Promise's tools, no budgets.
3. **Undo as a switch** in `zyme-canvas`: on in Z, off in Promise.

## 8. Connects to

- **app-feel:** the rules it settles and tests.
- **file-format:** writes `.zyme` like Promise.
- **promise:** its first derivation, rebuilt on `zyme-canvas` once that's stable.
- **brush-format:** brushes, later.
- **io:** its input and output folders, as every app.
- **app-template:** a canvas derivation may get its own template (`zbuild new --canvas`).
