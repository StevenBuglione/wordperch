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

    def ends_well(self):
        self.assertEqual(self.run_tool("tidy").returncode, 0)
        self.whole.write_text("/stage/main.dart.js: /stage/lib/a.dart /stage/lib/b.dart")
        self.assertEqual(self.run_tool("check").returncode, 0)

    def test_after_a_whole_build_the_lists_are_kept(self):
        self.ends_well()
        self.assertEqual(self.run_tool("tidy").stdout, "")
        self.assertTrue(self.whole.exists())

    def test_after_a_cut_off_build_no_list_is_trusted_even_one_that_looks_whole(self):
        self.ends_well()
        self.run_tool("tidy")
        self.whole.write_text("/stage/main.dart.js: /stage/lib/a.dart")
        self.assertIn("1 lists thrown away", self.run_tool("tidy").stdout)
        self.assertFalse(self.whole.exists())

    def test_a_folder_from_before_this_tool_or_another_version_starts_clean(self):
        self.run_tool("tidy")
        self.assertFalse(self.whole.exists())
        self.ends_well()
        (self.stage / ".build-whole").write_text("0\n")
        self.run_tool("tidy")
        self.assertFalse(self.whole.exists())

    def test_a_build_that_leaves_an_empty_list_fails_and_leaves_no_note(self):
        self.ends_well()
        self.run_tool("tidy")
        cut_off = self.build / "dart2wasm.d"
        cut_off.touch()
        self.assertEqual(self.run_tool("check").returncode, 1)
        self.assertFalse((self.stage / ".build-whole").exists())
        self.run_tool("tidy")
        self.assertFalse(cut_off.exists())

    def test_an_empty_list_is_thrown_away_even_after_a_whole_build(self):
        self.ends_well()
        (self.build / "dart2wasm.d").touch()
        self.run_tool("tidy")
        self.assertFalse((self.build / "dart2wasm.d").exists())
        self.assertTrue(self.whole.exists())

    def test_a_first_build_has_nothing_to_tidy(self):
        with TemporaryDirectory() as empty:
            for task in ("tidy", "check"):
                self.assertEqual(subprocess.run([sys.executable, TOOL, task, empty]).returncode, 0)

    def test_the_build_tidies_before_and_checks_after(self):
        script = (ROOT / "tools/dev/flutter-reader").read_text()
        steps = [script.index(step) for step in ("whole_deps.py\" tidy", "flutter build web --release", "built_from.py\" check", "whole_deps.py\" check")]
        self.assertEqual(steps, sorted(steps))


if __name__ == "__main__":
    unittest.main()
