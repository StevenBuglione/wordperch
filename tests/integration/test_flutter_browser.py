"""The Flutter browser check fails with a plain sentence, never skips, and leaves the clone as it was."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

HERE = Path(__file__).resolve().parent
CHROME = """#!/bin/sh
case "$*" in
  *--version*) echo 'Chromium 156.0.1.2' ;;
  *) echo '<title>engine=chromium</title>' ;;
esac
"""
FLUTTER = """#!/bin/sh
case "$1" in
  --version) echo 'Flutter 3.50.3' ;;
  pub) touch written ;;
  test) echo "00:01 %s"; exit %s ;;
esac
"""


class FlutterBrowserTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.clone = self.root / "clone"
        (self.clone / "tests/integration").mkdir(parents=True)
        for name in ("flutter_browser.py", "browser.py", "model_requests.py", "reader_javascript.py"):
            shutil.copy2(HERE / name, self.clone / "tests/integration" / name)
        (self.clone / "tools/dev").mkdir(parents=True)
        for name in ("silent.py", "graphics_room.py"):
            shutil.copy2(HERE.parents[1] / "tools/dev" / name, self.clone / "tools/dev" / name)
        (self.clone / "apps/flutter/test/browser").mkdir(parents=True)
        (self.clone / "apps/flutter/pubspec.yaml").write_text("name: app\n")
        (self.root / "bin").mkdir()
        self.program("chromium", CHROME)
        self.program("flutter", FLUTTER % ("+11: All tests passed!", 0))

    def program(self, name, text):
        path = self.root / "bin" / name
        path.write_text(text)
        path.chmod(0o755)

    def files(self):
        return sorted(str(path.relative_to(self.clone)) for path in self.clone.rglob("*"))

    def call(self):
        for name in ("sh", "touch"):
            link = self.root / "bin" / name
            if not link.exists():
                link.symlink_to(shutil.which(name))
        env = {"PATH": str(self.root / "bin"), "HOME": str(self.root), "WORDPERCH_TEST": "1"}
        done = subprocess.run([sys.executable, self.clone / "tests/integration/flutter_browser.py"], env=env,
                              capture_output=True, text=True, timeout=60)
        return done.returncode, done.stdout + done.stderr

    def test_it_names_the_engine_and_both_versions_and_writes_nothing_in_the_clone(self):
        before = self.files()
        code, output = self.call()
        self.assertEqual(0, code, output)
        self.assertEqual("browser: chromium 156.0.1.2\nFlutter 3.50.3\nflutter_browser: 11 tests passed\n", output)
        self.assertEqual(before, self.files())

    def test_flutter_is_found_in_the_cache(self):
        cached = self.root / ".cache/wordperch/sdk-3.50.3/flutter/bin"
        cached.mkdir(parents=True)
        (self.root / "bin/flutter").rename(cached / "flutter")
        self.assertEqual(0, self.call()[0])

    def test_a_missing_program_fails_and_is_named(self):
        for name, said in (("flutter", "Flutter is missing"), ("chromium", "Chromium or Chrome is missing")):
            with self.subTest(name=name):
                (self.root / "bin" / name).rename(self.root / name)
                code, output = self.call()
                self.assertEqual(1, code)
                self.assertIn(said, output)
                (self.root / name).rename(self.root / "bin" / name)

    def test_another_engine_fails(self):
        self.program("chromium", CHROME.replace("engine=chromium", "engine=webkit"))
        code, output = self.call()
        self.assertEqual(1, code)
        self.assertIn("asked for Chromium, but webkit", output)

    def test_a_failed_a_skipped_and_no_test_all_fail(self):
        for line, status, said in (("+3 -1: Some tests failed.", 1, "a test failed"),
                                   ("+10 ~1: All tests passed!", 0, "a test was skipped, or none ran"),
                                   ("+0 ~1: All tests skipped.", 0, "a test was skipped, or none ran"),
                                   ("No tests ran.", 0, "a test was skipped, or none ran")):
            with self.subTest(line=line):
                self.program("flutter", FLUTTER % (line, status))
                code, output = self.call()
                self.assertEqual(1, code)
                self.assertIn(line, output)
                self.assertIn(said, output)


if __name__ == "__main__":
    unittest.main()
