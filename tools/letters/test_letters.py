#!/usr/bin/env python3
"""The web reader has letters for the world's scripts, in small files."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from table import TABLE, ranges, read, sets, written  # noqa: E402

FILES = [read(line) for line in TABLE.read_text().splitlines()]


def families(text):
    """The font families that have every letter of the text."""
    has = {}
    for address, points in FILES:
        has.setdefault(address.split("/")[0], set()).update(points)
    return {family for family, points in has.items() if set(map(ord, text)) <= points}


class Letters(unittest.TestCase):
    def test_every_script_a_reader_is_likely_to_meet_has_a_font(self):
        for text, family in {
            "日本語の本を読む、カタカナ": "notosansjp",
            "简体中文阅读": "notosanssc",
            "繁體中文閱讀": "notosanstc",
            "한국어 책 읽기": "notosanskr",
            "اقرأ الكتاب": "notosansarabic",
            "קרא את הספר": "notosanshebrew",
            "Прочитайте книгу": "notosans",
            "Διαβάστε το βιβλίο": "notosans",
            "किताब पढ़ें": "notosansdevanagari",
            "อ่านหนังสือ": "notosansthai",
            "বই পড়ুন": "notosansbengali",
            "புத்தகம்": "notosanstamil",
            "წიგნი": "notosansgeorgian",
            "գիրք": "notosansarmenian",
        }.items():
            self.assertIn(family, families(text.replace(" ", "")), text)

    def test_the_large_scripts_come_in_many_small_files(self):
        for family in ("notosansjp", "notosanskr", "notosanssc", "notosanstc"):
            sizes = [len(points) for address, points in FILES if address.startswith(family + "/")]
            self.assertGreater(len(sizes), 90, family)
            self.assertLess(max(sizes), 600, family)

    def test_a_line_of_the_table_reads_back_as_it_was(self):
        points = [32, 0x3042, 0x3043, 0x3044, 0x4E00, 0x20000]
        self.assertEqual(read("a/b.woff2 " + written(points)), ("a/b.woff2", points))

    def test_flutters_packed_table_is_read_as_it_is_written(self):
        self.assertEqual(list(sets("a,bc,1a")), [[0], [1, 4], [26]])
        with self.assertRaises(ValueError):
            list(ranges("aA"))


if __name__ == "__main__":
    unittest.main()
