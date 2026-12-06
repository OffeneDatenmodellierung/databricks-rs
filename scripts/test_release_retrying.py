"""Tests for release_retrying.py (run: python3 -m unittest discover scripts)."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import release_retrying as rr  # noqa: E402

LIMITED = (
    "error: failed to publish x v0.1.5 to registry at https://crates.io\n"
    "the remote server responded with an error (status 429 Too Many Requests): You have published "
    "too many updates to existing crates in a short period of time. Please try again after "
    "Sat, 05 Dec 2026 17:53:20 GMT and see https://crates.io/docs/rate-limits for more details\n"
)


class Retry(unittest.TestCase):
    def go(self, results, max_minutes="300"):
        calls, sleeps = [], []

        def run(cmd):
            calls.append(cmd)
            return results.pop(0)

        code = rr.main(["--max-minutes", max_minutes, "--", "release-plz", "release"],
                       run=run, sleep=sleeps.append, monotonic=lambda: 0.0)
        return code, calls, sleeps

    def test_a_rate_limit_waits_and_runs_again(self):
        code, calls, sleeps = self.go([(1, LIMITED), (0, "")])
        self.assertEqual(code, 0)
        self.assertEqual(calls, [["release-plz", "release"]] * 2)
        self.assertEqual(len(sleeps), 1)

    def test_other_failures_are_not_retried(self):
        code, calls, _ = self.go([(1, "error: something else")])
        self.assertEqual((code, len(calls)), (1, 1))

    def test_a_wait_past_the_budget_stops(self):
        # The retry time is in the past here, so the wait is the clock-skew margin (60 s).
        code, calls, sleeps = self.go([(1, LIMITED)], max_minutes="0.5")
        self.assertEqual((code, len(calls), sleeps), (1, 1, []))


if __name__ == "__main__":
    unittest.main()
