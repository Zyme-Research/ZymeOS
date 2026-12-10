"""Tests for guard.py's fork behaviour: python3 -m unittest discover -s .github"""

import contextlib
import io
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import guard  # noqa: E402

WORKLOG = "# Log\n\n## [1] #5 — Something (date)\n\nWhat.\n"


def run(body: str, fork: bool) -> tuple[list[str], str]:
    guard.errors.clear()
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        guard.check_pr(body, WORKLOG, None, fork)
    return list(guard.errors), out.getvalue()


class ForkTests(unittest.TestCase):
    def test_own_branch_missing_closes_fails(self):
        errors, _ = run("no issue here", fork=False)
        self.assertEqual(len(errors), 1)

    def test_fork_missing_closes_warns(self):
        errors, out = run("no issue here", fork=True)
        self.assertEqual(errors, [])
        self.assertIn("::warning::", out)

    def test_own_branch_wrong_worklog_fails(self):
        errors, _ = run("Closes #9", fork=False)
        self.assertEqual(len(errors), 1)

    def test_fork_wrong_worklog_warns(self):
        errors, out = run("Closes #9", fork=True)
        self.assertEqual(errors, [])
        self.assertIn("::warning::", out)

    def test_matching_records_pass_either_way(self):
        for fork in (False, True):
            errors, _ = run("Closes #5", fork=fork)
            self.assertEqual(errors, [])

    def test_version_mismatch_fails_even_from_a_fork(self):
        guard.errors.clear()
        table = "| Name | Version | Lives in |\n|---|---|---|\n| x | 9.9.9 | `crates/zyme-app` |\n"
        with contextlib.redirect_stdout(io.StringIO()):
            guard.check_components(table)
        self.assertEqual(len(guard.errors), 1)


if __name__ == "__main__":
    unittest.main()
