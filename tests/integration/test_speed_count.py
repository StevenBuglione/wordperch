#!/usr/bin/env python3
"""The count of the server's instructions says what kept it from counting, and doesn't count where it would be too low."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import contextlib  # noqa: E402
import io  # noqa: E402
import json  # noqa: E402
import tempfile  # noqa: E402
import unittest  # noqa: E402
from unittest import mock  # noqa: E402

import conformance  # noqa: E402

MS = 1_000_000


class SpeedCount(unittest.TestCase):
    def replay(self, waits, passes=8, processors=32, seconds=60):
        """Counts on a server whose threads run 100 ms in each count and wait as long as `waits` says, in ms."""
        now, ran, waited, waits = [0], [0], [0], iter(waits)

        def count(*_):
            ran[0] += 100 * MS
            waited[0] += next(waits) * MS
            now[0] += seconds
            return 10, 14_000

        printed, told = io.StringIO(), io.StringIO()
        with tempfile.NamedTemporaryFile("w", suffix=".json") as file, \
                mock.patch.multiple(conformance, warm=mock.Mock(), count=count, scheduled=lambda _: (ran[0], waited[0])), \
                mock.patch.multiple(conformance.os, cpu_count=lambda: 32, sched_getaffinity=lambda _: set(range(processors))), \
                mock.patch.multiple(conformance.time, monotonic=lambda: now[0], sleep=mock.Mock()), \
                contextlib.redirect_stdout(printed), contextlib.redirect_stderr(told):
            file.write(json.dumps({"servers": [{"pid": 1}]}))
            file.flush()
            self.assertEqual(0, conformance.replay([], pathlib.Path(file.name), passes))
        return json.loads(printed.getvalue()), told.getvalue().splitlines()

    def test_a_free_machine_counts_without_a_word(self):
        counted, told = self.replay([0, 2])
        self.assertEqual({"counts": [1400, 1400], "made_again": 0, "per_request": 1400}, counted)
        self.assertEqual([], told)

    def test_after_five_minutes_it_says_how_many_it_threw_away_and_why(self):
        counted, told = self.replay([0, 22, 70, 30, 30, 30, 30, 0])
        self.assertEqual((2, 6), (len(counted["counts"]), counted["made_again"]))
        self.assertEqual(1, len(told), told)
        self.assertIn("After 6 minutes 5 of 6 counts were thrown away", told[0])
        self.assertIn("waited for a processor 22% to 70% as long as they ran, and 2% is the most", told[0])
        self.assertIn("on 32 processors", told[0])

    def test_it_says_so_again_every_five_minutes_and_gives_up_after_thirty(self):
        with self.assertRaisesRegex(SystemExit, "stayed too busy to count on. After 31 minutes 31 of 31 counts"):
            self.replay([50] * 40)
        self.assertEqual(2, len(self.replay([50] * 12 + [0, 0])[1]))

    def test_it_refuses_to_count_on_a_few_processors_of_a_larger_machine(self):
        with self.assertRaisesRegex(SystemExit, "only 6 of 32 processors may be used here.*Nothing was counted"):
            self.replay([0, 0], processors=6)


if __name__ == "__main__":
    unittest.main()
