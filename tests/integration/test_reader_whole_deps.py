"""A web reader build that was cut off must not hide later changes."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOL = ROOT / "apps/flutter/tool/whole_deps.py"


class WholeDepsTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.stage = pathlib.Path(folder.name)
        self.build = self.stage / ".dart_tool/flutter_build/e3d363a0"
        self.build.mkdir(parents=True)
        self.whole = self.build / "dart2js.d"
        self.whole.write_text("/stage/main.dart.js: /stage/lib/a.dart /stage/lib/b.dart")

    def run_tool(self, task):
        return subprocess.run([sys.executable, TOOL, task, self.stage], capture_output=True, text=True)

    def test_a_file_left_empty_is_thrown_away_and_whole_ones_stay(self):
        cut_off = self.build / "dart2wasm.d"
        cut_off.touch()
        self.assertEqual(self.run_tool("check").returncode, 1)
        done = self.run_tool("tidy")
        self.assertEqual(done.returncode, 0)
        self.assertIn("dart2wasm.d", done.stdout)
        self.assertFalse(cut_off.exists())
        self.assertTrue(self.whole.exists())
        self.assertEqual(self.run_tool("check").returncode, 0)

    def test_a_file_cut_off_in_the_middle_is_thrown_away(self):
        self.whole.write_text("/stage/main.dart.js")
        self.run_tool("tidy")
        self.assertFalse(self.whole.exists())

    def test_a_first_build_has_nothing_to_tidy(self):
        with TemporaryDirectory() as empty:
            for task in ("tidy", "check"):
                self.assertEqual(subprocess.run([sys.executable, TOOL, task, empty]).returncode, 0)

    def test_the_build_tidies_before_and_checks_after(self):
        script = (ROOT / "tools/dev/flutter-reader").read_text()
        steps = [script.index(step) for step in ("whole_deps.py\" tidy", "flutter build web --release", "whole_deps.py\" check")]
        self.assertEqual(steps, sorted(steps))


if __name__ == "__main__":
    unittest.main()
