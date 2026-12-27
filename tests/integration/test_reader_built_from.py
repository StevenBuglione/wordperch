"""A browser check must never pass on a web reader compiled from other source."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from tempfile import TemporaryDirectory
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "apps/flutter/tool"))
import built_from  # noqa: E402


class BuiltFromTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.app, self.web = pathlib.Path(folder.name) / "app", pathlib.Path(folder.name) / "web"
        for name in ("lib/data/built_from.dart", "lib/page.dart", "lib/studio/room.dart", "pubspec.lock"):
            (self.app / name).parent.mkdir(parents=True, exist_ok=True)
            (self.app / name).write_text("one")
        self.web.mkdir()
        self.compile("main.dart.js")
        self.compile("main.dart.wasm")

    def compile(self, name):
        (self.web / name).write_bytes(b"\0code " + built_from.mark(self.app).encode() + b" more\0")

    def old(self):
        return built_from.strangers(self.web, self.app)

    def test_a_page_from_this_source_passes(self):
        self.assertEqual(self.old(), [])

    def test_one_old_file_beside_a_new_one_is_refused(self):
        (self.app / "lib/page.dart").write_text("two")
        self.assertEqual(self.old(), ["main.dart.js", "main.dart.wasm"])
        self.compile("main.dart.js")
        self.assertEqual(self.old(), ["main.dart.wasm"])

    def test_a_missing_file_is_refused(self):
        (self.web / "main.dart.wasm").unlink()
        self.assertEqual(self.old(), ["main.dart.wasm"])

    def test_what_the_reader_leaves_out_changes_nothing(self):
        (self.app / "lib/studio/room.dart").write_text("two")
        self.assertEqual(self.old(), [])

    def test_the_mark_reaches_the_copy_that_is_compiled(self):
        stage = self.app.parent / "stage"
        (stage / "lib/data").mkdir(parents=True)
        built_from.write(stage, self.app)
        self.assertEqual((stage / built_from.MARK).read_text(),
                         f"const builtFrom = '{built_from.mark(self.app)}';\n")

    def test_the_build_marks_before_and_checks_after(self):
        script = (ROOT / "tools/dev/flutter-reader").read_text()
        steps = [script.index(step) for step in
                 ("built_from.py\" write", "flutter build web --release", "built_from.py\" check")]
        self.assertEqual(steps, sorted(steps))
        self.assertIn("built_from.py", (ROOT / "tools/dev/test-files").read_text())


if __name__ == "__main__":
    unittest.main()
