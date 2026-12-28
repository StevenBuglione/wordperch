"""Copies of checkouts nobody uses leave a builder by themselves, and nothing else there does."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import time
import unittest
from unittest import mock

TIDY = pathlib.Path(__file__).resolve().parent / "remote-tidy"
DAY = 24 * 3600
FILES, CHECKOUT = ".wordperch-remote-files", ".wordperch-remote-checkout"


class Tidy(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.base = Path(held.name, "big disk")
        self.base.mkdir()

    def copy(self, name, days, marks=(FILES, CHECKOUT)):
        folder = self.base / name
        (folder / "build/deep").mkdir(parents=True)
        (folder / "build/deep/result").write_text("built")
        for mark in marks:
            (folder / mark).write_text("here:/work/" + name)
            os.utime(folder / mark, (time.time() - days * DAY,) * 2)
        return folder

    def tidy(self, *options):
        return subprocess.run([sys.executable, "-", str(self.base), *options], input=TIDY.read_text(), check=True,
                              capture_output=True, text=True).stdout

    def left(self):
        return {path.name for path in self.base.iterdir() if not path.name.startswith(".")}

    def test_a_copy_nobody_used_for_three_days_goes_with_everything_in_it(self):
        self.copy("yesterday", 1)
        self.copy("almost", 2.9)
        self.copy("old", 3.1)
        self.copy("first-kind", 9, marks=[FILES])
        self.assertEqual("remote-tidy: removed first-kind\nremote-tidy: removed old\n", self.tidy("--now"))
        self.assertEqual({"yesterday", "almost"}, self.left())
        until = time.monotonic() + 20
        while list(self.base.glob(".wordperch-remote-trash-*")) and time.monotonic() < until:
            time.sleep(.05)
        self.assertEqual([], list(self.base.glob(".wordperch-remote-trash-*")))

    def test_a_job_of_either_kind_counts_as_use(self):
        for name, mark in (("sent", FILES), ("claimed", CHECKOUT)):
            os.utime(self.copy(name, 9) / mark)
        self.assertEqual("", self.tidy("--now"))

    def test_what_the_tool_did_not_make_stays_whatever_its_age(self):
        kept = self.copy("results", 400, marks=[])
        os.utime(kept, (0, 0))
        (self.base / "notes.txt").write_text("mine")
        elsewhere = self.base.parent / "elsewhere"
        self.copy("elsewhere", 9).rename(elsewhere)
        (self.base / "link").symlink_to(elsewhere)
        self.assertEqual("", self.tidy("--now"))
        self.assertEqual({"results", "notes.txt", "link"}, self.left())
        self.assertTrue((elsewhere / "build/deep/result").exists())

    def test_the_main_gates_copy_and_the_one_about_to_be_used_stay(self):
        for name in ("main-gate", "mine", "other"):
            self.copy(name, 9)
        self.assertEqual("remote-tidy: removed other\n", self.tidy("--now", "--keep", "mine"))
        self.assertEqual({"main-gate", "mine"}, self.left())

    def test_a_copy_with_a_running_job_stays(self):
        self.copy("busy-2", 9)
        job = subprocess.Popen(["sleep", "60"], cwd=self.copy("busy", 9) / "build/deep")
        try:
            self.assertEqual("remote-tidy: removed busy-2\n", self.tidy("--now"))
        finally:
            job.kill()
            job.wait()
        self.assertEqual("remote-tidy: removed busy\n", self.tidy("--now"))

    def test_a_machine_that_cannot_say_what_runs_loses_nothing(self):
        self.copy("old", 9)
        tool = runpy.run_path(str(TIDY))
        with mock.patch("os.readlink", side_effect=PermissionError):
            self.assertEqual([], tool["unused"](self.base, 0, set()))

    def test_a_copy_a_job_comes_to_meanwhile_goes_back(self):
        folder = self.copy("old", 9)
        tool, rename = runpy.run_path(str(TIDY)), Path.rename

        def come(path, to):
            if path == folder:
                os.utime(path / CHECKOUT)
            return rename(path, to)

        with mock.patch.object(Path, "rename", come), mock.patch.object(sys, "argv", ["remote-tidy", str(self.base), "--now"]):
            tool["main"]()
        self.assertEqual({"old"}, self.left())
        self.assertTrue((folder / "build/deep/result").exists())

    def test_it_looks_at_most_once_an_hour_and_a_dry_run_removes_nothing(self):
        self.copy("first", 9)
        self.assertEqual("remote-tidy: would remove first\n", self.tidy("--dry-run"))
        self.assertEqual("remote-tidy: removed first\n", self.tidy())
        self.copy("second", 9)
        self.assertEqual("", self.tidy())
        os.utime(self.base / ".wordperch-remote-tidied", (0, 0))
        self.assertEqual("remote-tidy: removed second\n", self.tidy())


if __name__ == "__main__":
    unittest.main()
