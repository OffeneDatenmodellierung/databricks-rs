import datetime
import unittest

import check_dep_age as m

NOW = datetime.datetime(2026, 12, 3, tzinfo=datetime.timezone.utc)
CUTOFF = NOW - m.WINDOW


def v(num, hours_ago, yanked=False):
    return {"num": num, "yanked": yanked, "created_at": (NOW - datetime.timedelta(hours=hours_ago)).isoformat()}


class Pick(unittest.TestCase):
    def test_prefers_newest_outside_window(self):
        stable = [v("1.3.0", 1), v("1.2.0", 100), v("1.1.0", 200)]
        self.assertEqual(m._pick(stable, CUTOFF, "x")["num"], "1.2.0")

    def test_no_old_version_and_not_excepted(self):
        self.assertIsNone(m._pick([v("1.3.0", 1)], CUTOFF, "x"))

    def test_yanked_falls_back_to_older_not_newer(self):
        rel = [v("1.3.0", 1), v("1.2.0", 100, yanked=True), v("1.1.0", 200)]
        self.assertEqual(m._pick(rel, CUTOFF, "x")["num"], "1.1.0")

    def test_exception_when_newest_old_release_is_yanked(self):
        rel = [v("0.2.19", 1), v("0.2.18", 100, yanked=True), v("0.2.6", 9000)]
        self.assertEqual(m._pick(rel, CUTOFF, "pin-project-lite")["num"], "0.2.19")

    def test_exception_not_used_when_old_release_is_fine(self):
        rel = [v("0.2.19", 1), v("0.2.18", 100)]
        self.assertEqual(m._pick(rel, CUTOFF, "pin-project-lite")["num"], "0.2.18")


if __name__ == "__main__":
    unittest.main()
