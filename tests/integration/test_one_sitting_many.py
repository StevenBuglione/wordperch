"""The big made-up library of tools/dev/one-sitting, and how it adds up what a phone measured (#376)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import unittest

from one_sitting import many


class ManyBooks(unittest.TestCase):
    def test_there_are_as_many_as_the_issue_asks_for_and_no_two_alike(self):
        shelf = many.shelf()
        self.assertEqual(len({title for title, *_ in shelf}), 6_001)
        self.assertEqual(len({author for _, author, *_ in shelf}), 2_301)
        self.assertEqual(shelf, many.shelf())

    def test_a_series_has_five_books_by_one_author(self):
        told = {}
        for _, author, series, number in many.shelf():
            if series:
                told.setdefault(series, []).append((author, number))
        self.assertEqual(len(told), 300)
        for books in told.values():
            self.assertEqual([number for _, number in books], [1, 2, 3, 4, 5])
            self.assertEqual(len({author for author, _ in books}), 1)

    def test_reports_of_one_page_are_added_up(self):
        def report(page, slow, longest):
            return json.dumps({"device.model.identifier": "iPhone18,1", "os.version": "27.2", "app.version": "0.1.0", "app.screen.name": page,
                               "wordperch.frames": 600, "wordperch.frames.slow": slow, "wordperch.frames.frozen": 0,
                               "wordperch.frames.longest.ms": longest})
        self.assertEqual(many.summed([report("library", 3, 21), report("author", 0, 9), report("library", 9, 30)]), [
            "iPhone18,1, system 27.2, app 0.1.0, author: 0 of 600 frames late (0.0 %), 0 frozen, longest 9 ms",
            "iPhone18,1, system 27.2, app 0.1.0, library: 12 of 1200 frames late (1.0 %), 0 frozen, longest 30 ms",
        ])


if __name__ == "__main__":
    unittest.main()
