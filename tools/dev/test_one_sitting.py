#!/usr/bin/env python3
"""What the prepared books and the filling step have to keep to, without a server."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
from pathlib import Path
import re
import stat
import tempfile
import unittest

from one_sitting import almanac, place, shelf, site, words


class Used:
    """A server that somebody already uses."""

    def ask(self, path, who=None, body=None, **more):
        assert (path, body) == ("admin/libraries", None), path
        return {"libraries": [{"id": "1"}]}


class TheMainBook(unittest.TestCase):
    chapters, _ = almanac.STANDS
    before = " ".join(text for _, texts in almanac.STORY[:chapters + 1] for text in texts)

    def test_the_passage_for_explain_is_before_the_place_and_its_reason_after_it(self):
        self.assertIn(almanac.OPEN, " ".join(almanac.STORY[2][1]))
        self.assertIn("I was eleven minutes late", " ".join(almanac.STORY[7][1]))
        for given_away in ("too late yet", "I was eleven minutes", "did not drown", "sent the boat back"):
            self.assertNotIn(given_away, self.before)

    def test_nothing_in_the_old_conversation_is_from_after_the_place(self):
        said = " ".join(answer for _, answer in almanac.TALK)
        for later in ("Marrow Point", "Pet", "drown", "alive"):
            self.assertIsNone(re.search(rf"\b{later}\b", said), later)


class TheBookWithCards(unittest.TestCase):
    def test_the_saved_explanation_is_about_the_first_chapter_and_tells_only_what_was_read(self):
        chapters = [" ".join(texts) for _, texts in words.chapters_of_night(2)]
        quote, told = shelf.EXPLAINED
        self.assertIn(quote, chapters[0])
        remembered = "counted them as a child, holding someone’s sleeve, and there had been thirty"
        self.assertIn(remembered, " ".join(chapters))
        self.assertIn(remembered, told)

    def test_every_card_is_about_words_that_were_read(self):
        read = " ".join(text for _, texts in words.chapters_of_night(4) for text in texts)
        self.assertEqual(len({quote for quote, _, _ in shelf.CARDS}), 8)
        for quote, _, _ in shelf.CARDS:
            self.assertIn(quote, read)


class Filling(unittest.TestCase):
    def test_a_server_with_a_library_is_left_alone(self):
        with self.assertRaises(place.Refused):
            shelf.fill(Used(), {}, Path("/nonexistent"), print)

    def test_an_account_is_added_to_the_private_file_and_nobody_else_can_read_it(self):
        with tempfile.TemporaryDirectory() as folder:
            kept = Path(folder, "private/sign-in.json")
            site.private(kept, json.dumps(dict(address="http://127.0.0.1:1", phone=None, accounts=dict(owner=dict(username="Alex", password="x")))))
            site.Site(kept).keep_account("Blair", "Blair", "y")
            self.assertEqual(set(json.loads(kept.read_text())["accounts"]), {"owner", "Blair"})
            self.assertEqual(stat.S_IMODE(kept.stat().st_mode), 0o600)


if __name__ == "__main__":
    unittest.main()
