---
type: core
status: building
priority: unranked
platforms: linux, macos, windows
connects: [distro]
updated: 2026-12-10
---

# Going public

## 1. Purpose

The checklist for the day the repository's visibility changes, with its history kept. It began as #879 ([500]), part of the cleanup stage #802 ([450]); on 9 December 2026 the author ruled it becomes this file, ticked off in place, not an open issue (#923, [527]). Most of it is GitHub settings only the author can change. Status as of 10 December 2026.

## 2. Decided

- **[decided]** The checklist is a file the author ticks off, not an issue (9 December 2026).
- **[decided]** On the day, delete every pre-release except the newest (`zyme-os-20261208` at the time of writing, or whatever is newest on the day). *The older ISOs, 1.7 GB each, were built before the cleanup.*
- **[decided]** Accepted with history kept: the author's personal email in commit metadata, the old tailnet host in history and #288, and the network fixture's old addresses (#912).

## 3. Before

- [x] [449] (#801): dependencies left unused by the Qt, Candle and tract pivots removed. Landed in PR #941.
- [x] [493] (#872): a `LICENSE` file and a third-party notice for every bundled asset. Landed in PR #941.
- [x] [494] (#873): README, CONTRIBUTING and `SECURITY.md`. Landed in PR #941. ([496] was folded into it; [495] was closed as not planned.)
- [x] [497] (#876): gitleaks over the whole history, and every `unsafe` block says why it is sound. Landed in PR #941.
- [x] [517] (#912): made-up addresses in the network test fixture. Landed in PR #941.
- [x] [498] (#877): the security audit of the four places Zyme runs as root or talks to a network is done.
- [ ] [530] (#926): Impress, a peer can exhaust the host's memory and threads before saying hello. An audit finding; lands in burn/2026-12-10-public-prep.
- [ ] [531] (#927): Files, Pull follows redirects to any host or plain HTTP and keeps any bytes under an image name. An audit finding; lands in burn/2026-12-10-public-prep.
- [ ] [526] (#922): which working records ship publicly ([499], #878, settled here). Landed in burn/2026-12-10-public-prep; tick once that merges.
- [ ] [528] (#924): prune merged remote branches (181 on 9 December) and turn on "delete branch on merge".
- [ ] Pre-releases: delete every one except the newest (section 2).
- [ ] Asset sources: supply what `THIRD-PARTY.md` lists as still owed. Deck's `cardflip.mp3`, plates and faces; Gallery's two textures; the ISO's isolinux binaries. Confirm the brush stamps and test sheets are the author's own.
- [ ] Accepted with history kept (section 2): the personal email in 437 commits' metadata, the old tailnet host in history and #288, the network fixture's old addresses (#912). Nothing to do; confirm once more before the flip.
- [ ] Close or relabel issues the author doesn't want read as a roadmap.

## 4. Settings

- [ ] Secret scanning and push protection on.
- [ ] Dependabot alerts on.
- [ ] Private vulnerability reporting on.
- [ ] Actions: fork PR workflows need approval for all outside contributors.
- [ ] Actions: workflow token read-only by default.
- [ ] Branch protection on `master` applies to admins too, if wanted.
- [ ] Topics, description, the social preview image.

## 5. After

- [ ] GitHub Pages for the apt repository (`core/distro.md`, "The release repository"): the real signing key in `zyme-archive-keyring` replaces the placeholder.
- [ ] #145 ([95]) picks up CI for contributors.
