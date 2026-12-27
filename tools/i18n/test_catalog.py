"""The Flutter check stops at a missing text, a changed placeholder and an old pseudo-locale, and says which."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
import shutil
import subprocess
import tempfile
from unittest import main, TestCase

ROOT = pathlib.Path(__file__).resolve().parents[2]
TEXTS = "apps/flutter/i18n/screens"
ENGLISH = """<?xml version="1.0" encoding="utf-8"?>
<resources>
    <string name="keep">Keep reading</string>
    <string name="left">%1$d pages left</string>
</resources>
"""
SPANISH = ENGLISH.replace("Keep reading", "Seguir leyendo").replace("pages left", "páginas más")


class Catalog(TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = pathlib.Path(held.name)
        for name in ("tools/i18n/catalog", "tools/dev/flutter-review"):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.root / name)
        # The rest of the Flutter check is stood in for: it passes, so only the texts can stop it.
        for name in ("flutter_catalog.py", "unused_texts.py"):
            (self.root / "tools/i18n" / name).write_text("")
        for name in ("dart-lints", "flutter-tests"):
            (self.root / "tools/dev" / name).write_text("")
        programs = self.root / "programs"
        programs.mkdir()
        for name in ("flutter", "dart"):
            (programs / name).write_text("#!/bin/sh\nexit 0\n")
            (programs / name).chmod(0o755)
        self.env = dict(os.environ, PATH=f"{programs}:{os.environ['PATH']}")
        for folder in ("lib", "tool", "test"):
            (self.root / "apps/flutter" / folder).mkdir(parents=True)
        self.write("values", ENGLISH)
        self.write("values-es", SPANISH)
        kit = self.root / "apps/flutter/i18n/kit"
        for folder in ("values", "values-es"):
            (kit / folder).mkdir(parents=True)
            (kit / folder / "strings_kit.xml").write_text("<resources><string name=\"back\">x</string></resources>")
        self.run_tool("tools/i18n/catalog", "pseudo")

    def write(self, folder, text):
        path = self.root / TEXTS / folder / "strings_reader.xml"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def run_tool(self, *command):
        return subprocess.run([str(self.root / command[0]), *command[1:]], env=self.env, capture_output=True, text=True)

    def stopped(self, reason):
        done = self.run_tool("tools/dev/flutter-review", "check")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn(reason, done.stderr)

    def test_complete_texts_pass(self):
        done = self.run_tool("tools/dev/flutter-review", "check")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("Translations complete: 3 strings", done.stdout)

    def test_a_text_missing_in_spanish_stops_the_flutter_check(self):
        self.write("values-es", SPANISH.replace('    <string name="keep">Seguir leyendo</string>\n', ""))
        self.stopped("values-es/strings_reader.xml: keep is missing")

    def test_a_translation_that_loses_a_number_stops_it(self):
        self.write("values-es", SPANISH.replace("%1$d ", ""))
        self.stopped("values-es/strings_reader.xml: left has placeholders")

    def test_a_new_english_text_without_a_new_pseudo_locale_stops_it(self):
        self.write("values", ENGLISH.replace("Keep reading", "Go on reading"))
        self.stopped("values-en-rXA/strings_reader.xml is out of date")


if __name__ == "__main__":
    main()
