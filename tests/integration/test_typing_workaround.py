"""The web reader's typing workaround must be tested again on each Flutter upgrade."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[2]


class TypingWorkaroundTest(unittest.TestCase):
    def test_it_was_tried_with_the_flutter_that_ships(self):
        ships = re.search(r"--branch (\S+) https://github\.com/flutter/flutter\.git", (ROOT / "deploy/Dockerfile").read_text())[1]
        tried = re.search(r"Flutter (\d+\.\d+\.\d+)", (ROOT / "apps/flutter/web_reader/typing.js").read_text())[1]
        self.assertEqual(tried, ships, "Run flutter_typing.py in Chromium and WebKit with this Flutter, then update "
                         "the version in typing.js, or remove the workaround if flutter_typing.py says Flutter no longer needs it")


if __name__ == "__main__":
    unittest.main()
