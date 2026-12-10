#!/usr/bin/env python3
"""CI's guard rails (#236): the records a PR must keep, checked without a Rust toolchain.

Fails when
  - the PR body names no `Closes #N` (or another GitHub closing keyword),
  - the top WORKLOG.md entry doesn't mention that #N,
  - any version in components.md differs from its crate's Cargo.toml
    (or its build/meta package's DEBIAN/control).
On a PR from a fork (PR_FORK=true) the first two checks only warn: an outside
contributor shouldn't have to know the repository's records. The components.md
version check fails for everyone.
Warns, without failing, when the PR adds more than 1500 lines and its issue is
labelled `small`: an issue that size was probably mislabelled.

A PR into a `burn/…` integration branch (`/execute-parallel`, CLAUDE.md
"Parallel execution") is checked for versions only: it says `Part of #N`, and
its WORKLOG entry is written on that branch after its wave lands. The one PR
from the burn branch into master carries both records and is checked in full.

In CI (.github/workflows/guard.yml) the PR comes from the environment:
PR_BODY, PR_ADDITIONS, PR_BASE (the branch it merges into), PR_FORK ("true" when
its head repository is a fork), and GH_TOKEN for
reading the issue's labels with `gh`.
Locally: `python3 .github/guard.py --body-file BODY.md [--worklog FILE]`;
with neither a body file nor PR_BODY, only components.md is checked.
"""

import argparse
import os
import pathlib
import re
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SIZE_LIMIT = 1500
INTEGRATION = "burn/"
CLOSES = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#(\d+)\b", re.IGNORECASE)

errors: list[str] = []


def error(message: str) -> None:
    print(f"::error::{message}")
    errors.append(message)


def warning(message: str) -> None:
    print(f"::warning::{message}")


def record_problem(message: str, fork: bool) -> None:
    """A record the PR should keep: a failure from our own branches, a warning from a fork."""
    if fork:
        warning(f"{message} (Only a warning on a PR from a fork; a maintainer will sort the records.)")
    else:
        error(message)


def top_entry(worklog: str) -> str:
    """The first `## ` entry outside a code fence (the header's template is fenced), to the next."""
    lines: list[str] = []
    fenced = False
    for line in worklog.splitlines():
        if line.startswith("```"):
            fenced = not fenced
        if not fenced and line.startswith("## "):
            if lines:
                break
            lines.append(line)
        elif lines:
            lines.append(line)
    return "\n".join(lines)


def check_pr(body: str, worklog: str, additions: int | None, fork: bool = False) -> None:
    found = CLOSES.search(body)
    if not found:
        record_problem("The PR body names no issue: add `Closes #N`.", fork)
        return
    issue = found.group(1)
    entry = top_entry(worklog)
    if not entry:
        record_problem("WORKLOG.md has no entry.", fork)
    elif not re.search(rf"(?<![0-9])#{issue}(?![0-9])", entry):
        heading = entry.splitlines()[0]
        record_problem(f"The top WORKLOG.md entry doesn't mention #{issue}: {heading}", fork)
    else:
        print(f"PR closes #{issue}, and the top WORKLOG.md entry mentions it.")

    if additions is not None and additions > SIZE_LIMIT:
        labels = issue_labels(issue)
        if labels is None:
            warning(f"The PR adds {additions} lines; #{issue}'s labels couldn't be read to check its size.")
        elif "small" in labels:
            warning(f"The PR adds {additions} lines (over {SIZE_LIMIT}) and #{issue} is labelled `small`.")


def issue_labels(issue: str) -> list[str] | None:
    try:
        out = subprocess.run(
            ["gh", "issue", "view", issue, "--json", "labels", "--jq", ".labels[].name"],
            capture_output=True,
            text=True,
            check=True,
        )
    except (OSError, subprocess.CalledProcessError):
        return None
    return out.stdout.split()


def cells(line: str) -> list[str]:
    """A Markdown table row's cells, split on unescaped pipes."""
    return [cell.strip() for cell in re.split(r"(?<!\\)\|", line.strip())[1:-1]]


def actual_version(location: str) -> tuple[str, str] | None:
    """(where, version) for the first crate or build/meta package a "Lives in" cell names."""
    crate = re.search(r"crates/(zyme-[a-z0-9-]+)", location)
    if crate:
        manifest = ROOT / "crates" / crate.group(1) / "Cargo.toml"
        if not manifest.is_file():
            return (str(manifest.relative_to(ROOT)), "missing")
        with manifest.open("rb") as file:
            version = tomllib.load(file).get("package", {}).get("version", "none")
        return (str(manifest.relative_to(ROOT)), str(version))
    meta = re.search(r"build/meta/([a-z0-9-]+)", location)
    if meta:
        control = ROOT / "build" / "meta" / meta.group(1) / "DEBIAN" / "control"
        if not control.is_file():
            return (str(control.relative_to(ROOT)), "missing")
        found = re.search(r"^Version:\s*(\S+)", control.read_text(), re.MULTILINE)
        return (str(control.relative_to(ROOT)), found.group(1) if found else "none")
    return None


def check_components(text: str) -> None:
    lines = text.splitlines()
    columns: tuple[int, int] | None = None
    checked = 0
    for number, line in enumerate(lines, 1):
        if not line.startswith("|"):
            columns = None
            continue
        row = cells(line)
        following = lines[number] if number < len(lines) else ""
        if following.startswith("|") and set(following.replace("|", "").strip()) <= set("-: "):
            # A header row: find this table's Version and Lives in columns.
            columns = (row.index("Version"), row.index("Lives in")) if {"Version", "Lives in"} <= set(row) else None
            continue
        if columns is None or set(line.replace("|", "").strip()) <= set("-: "):
            continue
        version_at, location_at = columns
        if len(row) <= max(version_at, location_at):
            continue
        listed = row[version_at].strip("` ")
        if listed in ("", "—", "-"):
            continue
        actual = actual_version(row[location_at])
        if actual is None:
            error(f"components.md:{number}: {row[0]} lists {listed} but names no crate or build/meta package.")
        elif actual[1] != listed:
            error(f"components.md:{number}: {row[0]} lists {listed}, {actual[0]} says {actual[1]}.")
        checked += 1
    print(f"components.md: {checked} versions checked against Cargo.toml and DEBIAN/control.")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--body-file", type=pathlib.Path, help="the PR body (default: $PR_BODY)")
    parser.add_argument("--worklog", type=pathlib.Path, default=ROOT / "WORKLOG.md")
    parser.add_argument("--components", type=pathlib.Path, default=ROOT / "components.md")
    args = parser.parse_args()

    body = args.body_file.read_text() if args.body_file else os.environ.get("PR_BODY")
    if os.environ.get("PR_BASE", "").startswith(INTEGRATION):
        print("guard: a PR into an integration branch; its records are checked on the PR into master.")
    elif body is not None:
        additions = os.environ.get("PR_ADDITIONS", "")
        fork = os.environ.get("PR_FORK", "").lower() == "true"
        check_pr(body, args.worklog.read_text(), int(additions) if additions.isdigit() else None, fork)
    check_components(args.components.read_text())

    if errors:
        print(f"guard: {len(errors)} problem(s).", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
