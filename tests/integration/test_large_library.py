#!/usr/bin/env python3
"""The large-library gate names each path that is over its ceiling (#77)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import unittest  # noqa: E402

from large_library import CEILINGS, caused, over  # noqa: E402


class Ceilings(unittest.TestCase):
    def paths(self, **changed):
        at = {path: {"instructions": instructions, "kavita_calls": calls, "copies_compared": 0, "reached": 0,
                     "seconds": 4}
              for path, (instructions, calls) in CEILINGS.items()}
        for path, more in changed.items():
            at[path] = {**at[path], **more}
        return at

    def test_a_path_at_its_ceiling_passes(self):
        self.assertEqual(over(self.paths()), [])

    def test_a_path_above_it_is_named_with_what_it_took(self):
        most, calls = CEILINGS["home"]
        found = over(self.paths(home={"instructions": most + 1}, resume={"kavita_calls": 9}))
        self.assertEqual(len(found), 2)
        self.assertIn(f"home: {most + 1:,} instructions per request", found[0])
        self.assertIn("resume: 9 kavita calls per request", found[1])

    def test_copies_may_be_compared_as_often_as_the_clock_allows_and_no_more(self):
        self.assertEqual(over(self.paths(resume={"copies_compared": 10})), [])
        self.assertEqual(over(self.paths(resume={"copies_compared": 40, "seconds": 61.2})), [])
        found = over(self.paths(resume={"copies_compared": 11}, home={"copies_compared": 1}))
        self.assertEqual([one.split(":")[0] for one in found], ["home", "resume"])

    def test_a_look_whether_kavita_can_be_reached_is_no_request_of_a_reader(self):
        calls = {"Account": 100, "Library/libraries": 100, "Account without a key": 1, "Series/volumes": 3}
        self.assertEqual(caused(calls), {"Account": 100, "Library/libraries": 100})
        self.assertEqual(caused({"Account": 101}), {"Account": 101})

    def test_kavita_may_be_looked_for_as_often_as_the_clock_allows_and_no_more(self):
        self.assertEqual(over(self.paths(search={"reached": 1}, catalog={"reached": 2, "seconds": 250})), [])
        found = over(self.paths(search={"reached": 2}))
        self.assertEqual(len(found), 1)
        self.assertIn("search: the server asked 2 times", found[0])


if __name__ == "__main__":
    unittest.main()
