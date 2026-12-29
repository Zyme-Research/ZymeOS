---
type: core
status: building
priority: unranked
platforms: linux, macos, windows
connects: [distro]
updated: 2026-12-23
---

# Going public

## 1. Purpose

The checklist for making ZymeOS public as a **fresh repository**. The private repository is renamed `stewratt/ZymeOS-archive` and stays private; a new public `stewratt/ZymeOS` takes its name and receives the code with the author's personal email rewritten out of the commit metadata. Ticked off in place. It began as #879 ([500]) and became this file on 9 December 2026 (#923, [527]); the fresh-repository route is the author's ruling of 15 December 2026. **Where it lives now:** the public repository is `Zyme-Research/ZymeOS`, transferred to the Zyme Research organization by the author ([571], #59); the archive did not move. `stewratt/ZymeOS` below is its name as it was then. Every issue and PR number here is the archive's, but for the new repository's #1 to #42 in section 6, and #59.

## 2. Decided

- **[decided]** The checklist is a file the author ticks off, not an issue (9 December 2026).
- **[decided]** *15 December 2026:* **A fresh public repository, the private one kept as the archive.** *The personal email sits in the metadata of 70 commits on `master` and 420 pull-request heads. GitHub keeps pull-request refs forever and nobody but GitHub can delete them, so rewriting in place would leave the address public.* Revises "accepted with history kept" (10 December 2026).
- **[decided]** *15 December 2026:* The archive is `stewratt/ZymeOS-archive`, private. The public repository keeps the name `stewratt/ZymeOS`. *The apt source (`https://stewratt.github.io/ZymeOS/apt`) and every package's `Source:` line already name it, so nothing shipped changes.* Since then the apt source has an address of its own ([572]) and the repository is `Zyme-Research/ZymeOS` ([571]), which the `Source:` lines now name.
- What the fresh repository also settles: #288, which names the old tailnet host, and every other issue, PR and Actions log stay in the archive, unread by the public.

## 3. Decided on 15 December 2026, the six calls

- **[decided]** **The whole of `master` goes over, rewritten:** same commits, same trees, the author's address replaced by the GitHub `noreply` one. *The history is the record of building it, and the tree at the tip can be proved identical to the archive's.* Not one squashed first commit.
- **[decided]** **`#NN` in commit messages becomes `ZymeOS-archive#NN`.** *A subject ending `(#946)` would otherwise link, on the public repository, to whatever becomes its own #946.* Files are left alone: GitHub doesn't link numbers in a rendered file.
- **[decided]** **No issue is transferred; the open ones are filed again**, as they read, cleaned of anything sensitive and of what is stale or redundant, keeping their `[NN]` prefix. *The author doesn't mind the work being read (15 December 2026); filing afresh is what lets each be checked and the dead ones dropped, where a transfer takes everything as it is.*
- **[decided]** **The first public release is a dated pre-release, not 1.0.** 1.0 is its own milestone, gated by what the records already tie to it: arm64 (`CLAUDE.md`), app names settled (`decisions-log.md` 2026-11-16) and the signed apt repository, whose key exists since [566] but which has published nothing yet.
- **[decided]** **PR #951 merges in the archive first**, so the fresh repository starts from one branch. `burn/zyme-lite` goes over as a branch, rewritten the same way. The other branches (25 on GitHub) stay in the archive.
- **[decided]** **Author names stay as they are**, `stewratt` and `Stewart Bird`; only the address changes.

## 4. Before the rewrite, in the archive

- [x] [449] (#801): unused dependencies removed. PR #941.
- [x] [493] (#872): `LICENSE` and a third-party notice for every bundled asset. PR #941.
- [x] [494] (#873): README, CONTRIBUTING and `SECURITY.md`. PR #941.
- [x] [497] (#876): gitleaks over the whole history; every `unsafe` block says why it is sound. PR #941.
- [x] [517] (#912): made-up addresses in the network test fixture. PR #941.
- [x] [498] (#877): the security audit of the four places Zyme runs as root or talks to a network.
- [x] [530] (#926), [531] (#927): the audit's two findings, Impress and Pull. PR #946.
- [x] [526] (#922): which working records ship publicly. PR #946.
- [x] [528] (#924): merged branches pruned, "delete branch on merge" on. PR #946.
- [x] The working tree is clean: the README's Install section and `core/distro.md`'s fourth loop are committed, `zymeOS_logo_only.png` is tracked, and the start-up animation's rendered frames are ignored, as `core/distro.md` has them ([562], the author's word of 16 December 2026).
- [x] PR #951 is merged (15 December 2026).
- [x] The README's two screenshots are in ([562]): the desktop under Tight bevel and Brushes open on it, from the 12 December ISO in the VM.
- [x] Asset sources, on the author's word of 15 December 2026: Deck's `cardflip.mp3`, plates and faces, the brush stamps and the test sheets are the author's own; Gallery's two textures are ambientCG's (CC0), the download unrecorded; the isolinux entries are symbolic links, so the repository holds no bootloader binary. `THIRD-PARTY.md` says so.
- [x] The licence of SD 1.5's weights is read (16 December 2026, [561]): it allows the release as built, and the app now says the use restrictions before a download. `apps/lite.md` §3 has the reading, §4 the three terms that stay unclear.
- [x] The author's GitHub account: "Keep my email addresses private" and "Block command line pushes that expose my email" are on (the author, 16 December 2026).
- [ ] This machine's `git config user.email` for the repository is `74335366+stewratt@users.noreply.github.com`. Same on the Mac and on an installed ZymeOS that commits.

## 5. The rewrite

Done in a fresh clone, never in the working checkout.

- [x] A clone of the archive holding only `master` and `burn/zyme-lite`, and no tags.
- [x] `git filter-branch` with an env filter (the personal address to the `noreply` one), a tree filter (the replacements below) and a message filter (the rule of section 3). `git filter-repo` wasn't installed.
- [x] Proof, all four: no commit on any ref carries the personal address as author or committer; the address is in no blob and no message; the tree of the new `master` equals the archive's `master` tree, hash for hash; gitleaks over the new history is clean.
- [x] The same pass takes out two things accepted on 10 December (**[decided]** 15 December 2026): the old tailnet host, replaced by `tailnet-host.example` in the six files that ever held it, and the text of `CONTEXT.md` §4.10 from before it went private, replaced in every commit by the line the tip carries. *The history was being rewritten anyway.* So older commits' trees no longer equal the archive's; the tips still do, once the archive's `WORKLOG-2026-10.md` carries the same replacement. The network fixture's old addresses are ordinary private ranges and stay.
- [x] The same pass drops the text chunks from two pictures Blender had stamped with the path of its source file, a home path: `crates/zyme-deck/faces/zymeOS_logo_only.png` and an early `crates/zyme-shell/ui/assets/wallpaper.png`. Pixels unchanged. The tip's copy is stripped the same way ([562]), so the tips stay equal.
- [x] Verify in the output as it is, and push from it untouched. *Fetching the archive into it to compare brings the old tags, and the old history with them; compare through `GIT_ALTERNATE_OBJECT_DIRECTORIES` instead.*

**The run that was pushed, 16 December 2026:** 382 commits on the two branches, 35 seconds, after PR #990 merged so that no pull request was left open in the archive. Every proof held: no commit and no stored object carries the personal address, the tailnet host, the old §4.10 text or a home path; no bare `#NN` is left in a commit message; `master`'s tree equals the archive's, hash for hash; gitleaks finds no leaks. GitHub leaves `ZymeOS-archive#NN` as plain text, checked through its Markdown API.

**Dry run, 15 December 2026** (`git filter-branch` with an env, tree and message filter; `master` and `burn/zyme-lite`, 376 commits, 32 seconds). Two refs, no tags, no unreachable objects. No commit carries the personal address; neither it, the tailnet host nor the old §4.10 text is in any object in the store; no bare `#NN` is left in a commit message; `master`'s tip differs from the archive's by the one worklog line, which the archive's working tree now matches. gitleaks was not installed for the run.

**Second run, 16 December 2026**, on `master` after #951, #987 and #989 (379 commits, 33 seconds). The same results, and now all four proofs: `master`'s tree equals the archive's, hash for hash, and gitleaks over every ref finds no leaks. `burn/zyme-lite` branched before the tailnet host and §4.10 left `master`, so its rewritten tip differs from the archive's in four files, by those replacements alone. The run is repeated on the day, on whatever `master` is then.

## 6. The switch

- [x] Rename `stewratt/ZymeOS` to `stewratt/ZymeOS-archive`. It stays private. Turn its Actions off.
- [x] Create `stewratt/ZymeOS`, empty and **private**, with the description. *GitHub's redirect from the old name ends the moment the new repository takes it.*
- [x] Push the rewritten `master` and `burn/zyme-lite`.
- [x] Recreate on it what a repository doesn't carry: the labels (scope, priority, status, `ux-scout`, `accessibility`), squash merge and "delete branch on merge", branch protection on `master` requiring `fmt, clippy, test` and `cargo deny`.
- [x] Settings that a private repository takes: Dependabot alerts on; Actions token read-only by default; the wiki and Projects off. Branch protection doesn't apply to admins, as in the archive.
- [x] Settings GitHub refuses until the repository is public, to turn on the moment it is: secret scanning and push protection; private vulnerability reporting (`SECURITY.md` sends people there); fork PR workflows need approval for all outside contributors. On since 17 December 2026, the day it went public.
- [x] Topics: `linux-distribution`, `debian`, `rust`, `slint`, `image-editing`, `creative-tools`, `wayland`.
- [ ] The social preview image, set by the author in the repository's settings.
- [x] CI passes in the new repository: [563]'s pull request, the first here, ran the required checks.
- [x] The open issues are filed again, 42 of them, as #1 to #42 in the archive's order (the author's list of 15 December 2026): every open issue but six (#64 parked; #684 and #685 `wontfix`; #314, moot since the core/extras split was retired; #399, overtaken by #979 and #980; #802, done), and #985, closed by PR #990 before the switch. Each keeps its text, labels and `[NN]`, with its comments folded in as notes, home paths shortened and every `#NN` written `ZymeOS-archive#NN`. The archive's #552 is `[560]` here, since it shared `[312]` with #549.
- [x] Point the working checkouts at it: `origin` is the new repository, `archive` the old one. Done on the build desktop; a fresh clone is the safer way on any other machine, since an old checkout still holds the old history.
- [x] One release: `zyme-os-20261217`, a pre-release ([565], [569]). It holds the ISO, its `SHA256SUMS`, and Zyme Lite's 13 model files with their licence texts, which [564] pointed the app at. **The ISO on it is the third build:** the first had the placeholder key and so no way to take Zyme's updates, and was taken off before the repository was public; the second had the key but development version stamps, so a fresh install was offered every app again; the third is built from release-versioned packages (`ZBUILD_RELEASE=1 build/zbuild iso`) after the apt repository was live. Booted in the VM: no failed service, `zyme-update check` reads the release repository and says everything is up to date. The installer was not run. Each file on the release has the SHA-256 of the local copy, by GitHub's own digests, and `zyme-lite --fetch` downloaded the models from it and passed them against their pins. The 24 old releases stay in the archive.
- [x] The author read the new repository through and made it public, 17 December 2026.

## 7. After

- [x] The records say so: `CONTEXT.md` §4.11 and §10 ("Working in public"), `CLAUDE.md` and `CONTRIBUTING.md` carry the public rules; `WORKLOG.md` says where the archive's numbers end.
- [x] The real signing key in `zyme-archive-keyring` replaces the placeholder ([566], 17 December 2026), before the repository is public, so the first public ISO can take Zyme's updates.
- [x] GitHub Pages for the apt repository (`core/distro.md`, "The release repository"): the `pages` branch holds the first signed release, 32 packages, published 17 December 2026 within the hour of going public. `stewratt.github.io` redirects to the author's own domain, over HTTPS, and apt follows it. *No longer so: since the transfer ([571]) that address ends in a 404, and the repository is at `https://apt.zymeresearch.com/apt`.*
- [x] The repository is in the Zyme Research organization, `Zyme-Research/ZymeOS`, and what it ships and says names that ([571], #59).
- [x] A second pre-release, `zyme-os-20261228` ([575], #73): an ISO that carries the new apt address, installed in the VM and reading the signed release published there the same day. The release of 17 December has a notice at its top pointing to it, and stays for Zyme Lite's models.
- [ ] A machine installed from the ISO of 17 December 2026 is seen updating again, by the change in `core/distro.md`, "The release repository" (#59).
- [x] `apps/lite.md`'s section on fetching while the repository was private is rewritten ([569]).
- [ ] The contributor CI issue (#145, [95], in the archive) is re-filed and picked up.
- [ ] 1.0, its own milestone (section 3).
