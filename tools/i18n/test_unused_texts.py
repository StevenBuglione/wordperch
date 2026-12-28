"""The Flutter check names every text no screen uses, and can take those out without touching the others."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import shutil
import subprocess
import tempfile
from unittest import main, TestCase

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOLS = ("tools/i18n/catalog", "tools/i18n/flutter_catalog.py", "tools/i18n/unused_texts.py")
HOSTS = "strings_hosts.xml"
OUTSIDE = ("apps/flutter/web_reader/index.html", "apps/flutter/web_reader/sw.js",
           "apps/flutter/ios/Runner/LibraryShelf.swift",
           *(f"apps/flutter/i18n/screens/{folder}/{HOSTS}" for folder in ("values", "values-es")))
ENGLISH = """<?xml version="1.0" encoding="utf-8"?>
<!-- Made up. -->
<resources>
    <!-- Reading -->
    <string name="close_book">Close</string>
    <!-- %1$s is a title. -->
    <string name="opened_book">Opened %1$s</string>
    <string name="paused_now">Paused</string>

    <!-- Only old texts -->
    <string name="old_page">Old page</string>
    <plurals name="old_pages">
        <item quantity="one">%1$d old page</item>
        <item quantity="other">%1$d old pages</item>
    </plurals>
</resources>
"""
KIT = '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <string name="kit_ok">OK</string>\n</resources>\n'
SCREEN = """String label(ReaderStrings words, bool open) => switch (open) {
  true => words.pausedNow,
  false => words.closeBook,
};
String kept(ReaderStrings words) => words.readerKept + words.kitOk;
"""


class UnusedTexts(TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = pathlib.Path(held.name)
        for name in OUTSIDE:
            self.place(name, (ROOT / name).read_text())
        for name in TOOLS:
            self.place(name, (ROOT / name).read_text())
            shutil.copymode(ROOT / name, self.root / name)
        self.place("apps/flutter/i18n/screens/values/strings_made.xml", ENGLISH)
        self.place("apps/flutter/i18n/screens/values-es/strings_made.xml", ENGLISH.replace("Paused", "En pausa"))
        for folder in ("values", "values-es"):
            self.place(f"apps/flutter/i18n/kit/{folder}/strings_kit.xml", KIT)
        self.place("apps/flutter/l10n/reader.json", json.dumps(
            {"readerKept": {"en": "Kept", "es": "Guardado"}, "readerOld": {"en": "Old", "es": "Viejo"}}))
        self.place("apps/flutter/lib/reader/i18n/messages.g.dart", "")
        self.place("apps/flutter/lib/reader/screen.dart", SCREEN)
        for command in (["tools/i18n/catalog", "pseudo"], ["tools/i18n/flutter_catalog.py"]):
            self.assertEqual(0, self.run_tool(*command).returncode)

    def place(self, name, contents):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)

    def run_tool(self, *command):
        return subprocess.run([sys.executable, *command], cwd=self.root, capture_output=True, text=True, timeout=30)

    def test_each_unused_text_is_named_and_one_chosen_at_run_time_is_not(self):
        found = self.run_tool("tools/i18n/unused_texts.py")
        self.assertEqual(1, found.returncode)
        self.assertEqual(["oldPage", "oldPages", "openedBook", "readerOld"], found.stdout.split())
        self.assertIn("4 texts are used nowhere", found.stderr)

    def test_the_generated_list_of_texts_is_not_a_use(self):
        self.assertIn("oldPage", (self.root / "apps/flutter/lib/reader/i18n/messages.g.dart").read_text())
        self.assertIn("oldPage", self.run_tool("tools/i18n/unused_texts.py").stdout)

    def test_removing_takes_the_unused_ones_and_their_notes_from_every_language(self):
        self.assertEqual(0, self.run_tool("tools/i18n/unused_texts.py", "--remove").returncode)
        left = """<?xml version="1.0" encoding="utf-8"?>
<!-- Made up. -->
<resources>
    <!-- Reading -->
    <string name="close_book">Close</string>
    <string name="paused_now">Paused</string>
</resources>
"""
        texts = self.root / "apps/flutter/i18n/screens"
        self.assertEqual(left, (texts / "values/strings_made.xml").read_text())
        self.assertEqual(left.replace("Paused", "En pausa"), (texts / "values-es/strings_made.xml").read_text())
        self.assertEqual({"readerKept"}, set(json.loads((self.root / "apps/flutter/l10n/reader.json").read_text())))
        self.assertEqual(0, self.run_tool("tools/i18n/catalog", "pseudo").returncode)
        for command in (["tools/i18n/flutter_catalog.py"], ["tools/i18n/catalog", "check"],
                        ["tools/i18n/unused_texts.py"]):
            result = self.run_tool(*command)
            self.assertEqual((0, ""), (result.returncode, result.stderr))

    def test_words_shown_without_the_app_reach_the_page_the_worker_and_the_iphone(self):
        spanish = self.root / f"apps/flutter/i18n/screens/values-es/{HOSTS}"
        spanish.write_text(spanish.read_text().replace(">Reintentar<", ">Otra vez<").replace(
            ">Seguir leyendo en %1$s<", ">Leer en %1$s<").replace(">Novedades de tu servidor<", ">Hay novedades<"))
        old = self.run_tool("tools/i18n/flutter_catalog.py", "--check")
        self.assertIn("Update Flutter interface strings", old.stderr)
        self.assertEqual(0, self.run_tool("tools/i18n/flutter_catalog.py").returncode)
        app = self.root / "apps/flutter"
        self.assertIn('"hostTryAgain": "Otra vez"', (app / "web_reader/index.html").read_text())
        self.assertIn('"hostNews": "Hay novedades"', (app / "web_reader/sw.js").read_text())
        self.assertIn('"Continue reading in ${applicationName}" = "Leer en ${applicationName}";\n',
                      (app / "ios/Runner/es.lproj/AppShortcuts.strings").read_text())

    def test_english_words_the_iphone_code_does_not_say_are_named(self):
        shelf = self.root / "apps/flutter/ios/Runner/LibraryShelf.swift"
        shelf.write_text(shelf.read_text().replace("Open my book in", "Open the book in"))
        stopped = self.run_tool("tools/i18n/flutter_catalog.py", "--check")
        self.assertEqual(1, stopped.returncode)
        self.assertIn("Open my book in", stopped.stderr)

    def test_an_unknown_word_changes_nothing(self):
        before = (self.root / "apps/flutter/l10n/reader.json").read_text()
        self.assertEqual(1, self.run_tool("tools/i18n/unused_texts.py", "--delete").returncode)
        self.assertEqual(before, (self.root / "apps/flutter/l10n/reader.json").read_text())


if __name__ == "__main__":
    main()
