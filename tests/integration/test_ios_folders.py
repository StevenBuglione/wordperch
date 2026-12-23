"""Checks which old iPhone build folders may be removed, in a stand-in home."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import io
import os
from pathlib import Path
import plistlib
import runpy
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
tool = runpy.run_path(str(ROOT / "tools/release/ios-folders"))
OLD = time.time() - 5 * tool["DAY"]


class OldIphoneFolders(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        self.releases = self.home / "WordPerchReleases"
        self.xcode = self.home / "Library/Developer/Xcode/DerivedData"

    def release(self, name, exit_code="0", changed=OLD, **files):
        path = self.releases / name
        (path / "src").mkdir(parents=True)
        if exit_code is not None:
            (path / "build.exit").write_text(exit_code + "\n")
        for file in files:
            (path / f"{file}.plist").write_text("")
        os.utime(path, (changed, changed))
        return path

    def build(self, name, workspace, changed=OLD):
        path = self.xcode / name
        path.mkdir(parents=True)
        (path / "info.plist").write_bytes(plistlib.dumps({"WorkspacePath": str(workspace)}))
        os.utime(path, (changed, changed))
        return path

    def run_tool(self, *arguments):
        text = io.StringIO()
        with contextlib.redirect_stdout(text):
            tool["main"](list(arguments), self.home)
        return text.getvalue()

    def test_only_old_wordperch_folders_are_removable_and_only_when_asked(self):
        a, b, c = "a" * 40, "b" * 40, "c" * 40
        removable = [self.release(f"{a}-201"), self.release(f"{a}-229.failed-17", "1"), self.release(a), self.release(f"{c}-241.interrupted-5", None)]
        kept = [self.release(f"{b}-231"), self.release(f"{c}-232"), self.release(f"{c}-240", None, build="1"),
                self.release(f"{a}-205", changed=time.time()),
                self.release("reuse.noindex"), self.release("bin"), self.release("preview-f5daf7495-229"),
                self.release("notes")]
        gone = "/Users/reader/wordperch-remote/task/apps/flutter/build/host.A1b2C3/ios/Runner.xcworkspace"
        there = self.home / "task/apps/flutter/build/host.A1b2C3/ios/Runner.xcworkspace"
        there.mkdir(parents=True)
        removable.append(self.build("Runner-one", gone))
        kept += [self.build("Runner-two", there), self.build("Runner-three", "/Users/reader/other/ios/Runner.xcworkspace"),
                 self.build("Runner-four", gone, changed=time.time()), self.build("Other-one", gone)]
        outside = self.home / "outside"
        outside.mkdir()
        (self.releases / f"{b}-199").symlink_to(outside)

        listed = self.run_tool("--installed", "231")
        self.assertIn("Nothing was removed", listed)
        for path in removable:
            self.assertRegex(listed, rf"{path.name}  removable")
            self.assertTrue(path.exists())
        self.assertRegex(listed, r"-232  keep: newest release")
        self.assertRegex(listed, r"-231  keep: installed on the iPhone")
        self.assertRegex(listed, r"-240  keep: signing job has not finished")

        self.run_tool("--delete", "--installed", "231")
        self.assertEqual([], [path.name for path in removable if path.exists()])
        self.assertEqual([], [path.name for path in kept if not path.exists()])
        self.assertTrue(outside.exists())

    def test_nothing_is_removed_without_a_release_that_matches_the_installed_build(self):
        old = self.release("a" * 40 + "-201")
        self.release("b" * 40 + "-202")
        self.release("c" * 40 + "-203", "1")
        for arguments in (["--delete"], ["--delete", "--installed", "999"], ["--delete", "--installed", "203"]):
            with self.assertRaises(SystemExit) as stop:
                self.run_tool(*arguments)
            self.assertIn("Nothing was removed", str(stop.exception.code))
            self.assertTrue(old.exists())

    def test_an_empty_mac_has_nothing_to_list(self):
        self.assertIn("Removable: 0.0 GB", self.run_tool())


if __name__ == "__main__":
    unittest.main()
