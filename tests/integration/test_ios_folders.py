"""Checks which old iPhone build folders may be removed, in a stand-in home."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
from datetime import datetime, timezone
import io
import os
from pathlib import Path
import plistlib
import runpy
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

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
        for place in (path / "info.plist", path):
            os.utime(place, (changed, changed))
        return path

    def copy(self, name, changed=OLD, mark=".wordperch-remote-files"):
        path = self.home / "wordperch-remote" / name
        (path / "apps/flutter/ios").mkdir(parents=True)
        if mark:
            (path / mark).write_text("")
        for place in (*path.iterdir(), path):
            os.utime(place, (changed, changed))
        return path

    def tree(self):
        return sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*"))

    def refused(self, *arguments):
        before = self.tree()
        with self.assertRaises(SystemExit) as stop:
            self.run_tool(*arguments)
        self.assertIn("Nothing was removed", str(stop.exception.code))
        self.assertEqual(before, self.tree())
        return str(stop.exception.code)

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

    def test_builds_of_a_copy_that_is_gone_are_removable_after_a_day(self):
        self.release("a" * 40 + "-231")
        copies = self.home / "wordperch-remote"
        ios = "apps/flutter/ios/Runner.xcworkspace"
        (self.copy("there") / ios).mkdir()
        gone = self.build("Runner-gone", copies / "maingit" / ios)
        opened = self.build("Runner-opened", copies / "maingit" / ios)
        (opened / "info.plist").write_bytes(plistlib.dumps({
            "WorkspacePath": str(copies / "maingit" / ios),
            "LastAccessedDate": datetime.now(timezone.utc).replace(tzinfo=None)}))
        os.utime(opened / "info.plist", (OLD, OLD))
        os.utime(opened, (OLD, OLD))
        broken = self.build("Runner-broken", "")
        (broken / "info.plist").write_text("not a list")
        kept = [opened, broken, self.build("Runner-there", copies / "there" / ios),
                self.build("Runner-new", copies / "maingit" / ios, changed=time.time()),
                self.build("Runner-owner", copies / "wordperch-v2" / ios),
                self.build("Runner-around", f"{copies}/../bpi/{ios}"),
                self.build("Runner-elsewhere", f"/Users/reader/project/{ios}")]
        listed = self.run_tool("--installed", "231")
        self.assertRegex(listed, r"Runner-gone  removable \(built from wordperch-remote/maingit\)")
        self.assertRegex(listed, r"Runner-opened  keep: changed in the last day")
        self.assertTrue(gone.exists())
        self.run_tool("--delete", "--installed", "231")
        self.assertFalse(gone.exists())
        self.assertEqual([], [path.name for path in kept if not path.exists()])

    def test_a_folder_that_does_not_say_what_it_is_goes_only_with_nothing_but_logs_and_an_index(self):
        self.release("a" * 40 + "-231")

        def folder(name, *files, changed=OLD, link=False):
            path = self.xcode / name
            for file in files:
                (path / file).parent.mkdir(parents=True, exist_ok=True)
                (path / file).write_text("")
            if link:
                (path / "Logs").symlink_to(self.home)
            for place in (*path.rglob("*"), path):
                os.utime(place, (changed, changed), follow_symlinks=False)
            return path

        logs = folder("Runner-logs", "Logs/Build/LogStoreManifest.plist", "Index.noindex/DataStore/v5/unit")
        kept = [folder("Runner-build", "Logs/one", "Build/Products/app"), folder("Runner-odd", "Logs/one", "notes.txt"),
                folder("Runner-link", "Index/one", link=True), folder("Other-logs", "Logs/one"),
                folder("ModuleCache.noindex", "Session.modulevalidation")]
        late = folder("Runner-late", "Logs/Build/one")
        os.utime(late / "Logs/Build/one")
        listed = self.run_tool("--installed", "231")
        self.assertRegex(listed, r"Runner-logs  removable \(only logs and an index\)")
        self.assertRegex(listed, r"Runner-late  keep: changed in the last day")
        self.assertIn("Kept without a closer look: 3 Xcode folders", listed)
        self.run_tool("--delete", "--installed", "231")
        self.assertFalse(logs.exists())
        self.assertEqual([], [path.name for path in [*kept, late] if not path.exists()])

    def test_a_finished_copy_goes_only_when_it_is_named(self):
        self.release("a" * 40 + "-231")
        one, two = self.copy("one"), self.copy("two", mark=".wordperch-remote-checkout")
        self.copy("recent", changed=time.time() - 2 * tool["DAY"])
        (self.copy("repository") / ".git").mkdir()
        os.utime(self.home / "wordperch-remote/repository", (OLD, OLD))
        self.copy("wordperch-v2")
        self.copy("someone-elses", mark=None)
        busy = self.copy("busy")
        (self.home / "wordperch-remote/link").symlink_to(one)
        for other in ("bpi/book", ".cache/wordperch/sdk", "Library/Developer/CoreSimulator/Devices/phone"):
            (self.home / other).mkdir(parents=True)
        job = subprocess.Popen(["sleep", "600"], cwd=busy / "apps")
        self.addCleanup(job.wait)
        self.addCleanup(job.terminate)

        listed = self.run_tool("--installed", "231")
        self.assertRegex(listed, r"  one  keep: finished\. Add --copy one to remove it")
        self.assertRegex(listed, r"  two  keep: finished\.")
        self.assertNotIn("someone-elses", listed)
        for name, why in (("recent", "used in the last three days"), ("repository", "holds a Git repository"),
                          ("wordperch-v2", "always stays"), ("busy", "a job is running there"),
                          ("someone-elses", "there is no such copy"), ("link", "there is no such copy"),
                          ("../bpi", "there is no such copy"), ("missing", "there is no such copy")):
            self.assertIn(why, self.refused("--delete", "--installed", "231", "--copy", "one", "--copy", name))
        with patch.dict(tool["main"].__globals__, working=lambda: []):
            self.assertIn("can't tell whether a job is running there", self.refused("--copy", "one"))

        before = self.tree()
        self.assertRegex(self.run_tool("--installed", "231", "--copy", "one"), r"  one  removable\n")
        self.run_tool("--delete", "--installed", "231")
        self.assertEqual(before, self.tree())
        self.run_tool("--delete", "--installed", "231", "--copy", "one")
        gone = "wordperch-remote/one"
        self.assertEqual([p for p in before if p != gone and not p.startswith(gone + "/")], self.tree())
        self.assertTrue(two.exists())

    def test_only_what_was_agreed_is_removed(self):
        self.release("b" * 40 + "-231")
        agreed, extra = self.release("a" * 40 + "-201"), self.release("a" * 40 + "-202")
        remove = ["--delete", "--installed", "231", "--expect", agreed.name]
        self.assertIn(f"Not expected: {extra.name}. Not removable: none", self.refused(*remove))
        os.utime(extra)
        self.assertIn("Not expected: none. Not removable: other", self.refused(*remove, "--expect", "other"))
        self.run_tool(*remove)
        self.assertEqual((agreed.exists(), extra.exists()), (False, True))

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
