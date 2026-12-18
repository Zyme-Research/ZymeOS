# Contributing

Zyme OS is built by one author working with coding agents. That shapes how contributions are handled, so it's worth a minute.

## What's welcome before 1.0

- **Bug fixes and small changes:** open a PR directly.
- **Anything larger** (a new app, a new feature, a change of direction): open an issue first and say what you have in mind. The design is deliberately opinionated (`CONTEXT.md` §2 lists the principles every idea is tested against), and a large PR that cuts across it is hard to take, however good the code is.

You may wait a while for a reply. That's the size of the team, not a verdict.

## How work is tracked

The queue lives in GitHub issues (`CONTEXT.md` §10 "Issues"). Each carries a scope label (`small`, `large`, `rumination`), a priority and a status. Only the author moves an issue from `proposed` to `approved`. Every change to the repo lands through a PR that passes CI, squash-merged once its checks pass.

## What a PR needs

CI runs two workflows on every PR.

**`check`** runs the Rust checks. A PR that changes only records and pictures (Markdown at the root, `apps/`, `core/`, `archive/`, `screenshots/`, `vm/`) skips them and passes in seconds. Run the same lines before you push:

```sh
build/zbuild check          # cargo fmt, clippy, tests, cargo deny
build/zbuild check --fix    # runs cargo fmt and clippy --fix first
```

**`guard`** (`.github/guard.py`) checks the repository's records:

- The PR body names the issue it closes, with a `Closes #N` line.
- The top entry of `WORKLOG.md` mentions that issue.
- Every version in `components.md` matches its crate's `Cargo.toml`. If you change a crate's version, change the row to match.

On a PR from a fork, the first two only print warnings, and a maintainer will sort the records. The `components.md` version check fails for everyone.

Keep a change to the thing it's for: no drive-by reformatting, and no new empty files or folders. Apps never touch Wayland or X directly (`CONTEXT.md` §4.5).

## Building in public

The repository's history before it went public lives in a private archive, so an older issue or PR number in `WORKLOG.md`, the decisions log or a commit message (`ZymeOS-archive#NN`) points there and can't be opened. `WORKLOG.md` marks where the public numbers begin. The `[NN]` prefixes run on unbroken.

Everything in a PR is published for good, so keep hostnames, home paths, addresses and anything else personal out of commits, descriptions and screenshots. If you bundle an asset, add its row to `THIRD-PARTY.md` in the same PR.

## Licence

By contributing you agree your work is licensed under the project's licence, GPL-3.0-or-later.
