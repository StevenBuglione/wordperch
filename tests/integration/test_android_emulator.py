"""The disposable Android emulator picks graphics that work here, and says so when it dies itself.

    python3 -m unittest discover -s tests/integration -p test_android_emulator.py

No emulator runs: small programs stand in for Android's.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from contextlib import redirect_stdout
import io
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import unittest
from unittest import mock

from android_emulator import EmulatorCrashed, emulator_app, emulator_froze, ended, graphics

BOOTED = """case "$*" in
  *"avd name"*) ls "$ANDROID_AVD_HOME";;
  *boot_completed*) echo 1;;
  *features*) echo android.hardware.touchscreen;;
  *install*) echo Success;;
  *"emu kill"*) kill "$(cat "$ANDROID_HOME/pid")";;
  *debuggerd*) cat "$ANDROID_HOME/threads" 2>/dev/null;;
  *) [ ! -e "$ANDROID_HOME/broken" ];;
esac
"""


class Emulator(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.kept = self.tmp / "threads.txt"
        self.enterContext(mock.patch("android_emulator.THREADS", self.kept))

    def sdk(self, emulator):
        """An SDK whose emulator is this shell script, in a folder of its own."""
        root = self.tmp / "sdk"
        for name, body in {"cmdline-tools/latest/bin/avdmanager": 'touch "$ANDROID_AVD_HOME/$4"\n',
                           "platform-tools/adb": BOOTED, "emulator/emulator": emulator}.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text("#!/bin/sh\n" + body)
            (root / name).chmod(0o755)
        (self.tmp / "app.apk").touch()
        self.enterContext(mock.patch.dict(os.environ, ANDROID_HOME=str(root)))
        return root

    def start(self):
        work = self.tmp / "work"
        work.mkdir()
        return emulator_app(work, tv=False, apk=self.tmp / "app.apk")

    def test_a_card_this_account_may_use_draws_and_software_does_otherwise(self):
        (self.tmp / "dri").mkdir()
        self.assertEqual("swiftshader", graphics(self.tmp)[0])
        card = self.tmp / "dri/renderD128"
        card.touch()
        self.assertEqual("host", graphics(self.tmp)[0])
        with mock.patch("android_emulator.os.access", return_value=False):
            self.assertEqual("swiftshader", graphics(self.tmp)[0])
        card.unlink()
        (self.tmp / "nvidia0").touch()
        self.assertEqual("host", graphics(self.tmp)[0])

    def test_a_dead_process_says_how_it_ended(self):
        process = subprocess.Popen(["sleep", "60"])
        self.assertIsNone(ended(process))
        process.send_signal(signal.SIGKILL)
        process.wait()
        self.assertEqual("SIGKILL", ended(process))

    def test_an_emulator_that_crashes_while_it_starts_is_named(self):
        self.sdk("kill -KILL $$\n")
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(EmulatorCrashed, "SIGKILL"), self.start():
            self.fail("Nothing started")

    def test_an_emulator_that_crashes_during_a_check_is_named_instead_of_the_app(self):
        root = self.sdk('echo $$ >"$ANDROID_HOME/pid"; exec sleep 600\n')
        said = io.StringIO()
        with redirect_stdout(said), self.assertRaisesRegex(EmulatorCrashed, "emulator itself stopped"), self.start() as adb:
            adb("shell", "true")
            (root / "broken").touch()
            with self.assertRaises(subprocess.CalledProcessError):
                adb("shell", "true")
            os.kill(int((root / "pid").read_text()), signal.SIGKILL)
            os.waitid(os.P_PID, int((root / "pid").read_text()), os.WEXITED | os.WNOWAIT)
            raise AssertionError("Did not reach Library")
        self.assertRegex(said.getvalue(), "^Android emulator graphics: (host|swiftshader)\n$")

    def test_a_failed_check_on_a_running_emulator_stays_the_checks_failure(self):
        self.sdk('echo $$ >"$ANDROID_HOME/pid"; exec sleep 600\n')
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(AssertionError, "Library"), self.start():
            raise AssertionError("Did not reach Library")

    def test_a_failed_check_keeps_the_threads_and_tells_the_emulators_freeze_from_the_apps(self):
        stuck = '"main" sysTid=1\n  #00 epoll_wait\n\n"RenderThread" sysTid=2\n  #00 {}\n  #01 vkQueueSubmit\n  #02 vkQueueWaitIdle\n'
        root = self.sdk('echo $$ >"$ANDROID_HOME/pid"; exec sleep 600\n')
        for waits_for, blamed in (("qemu_pipe_read", True), ("read", False)):
            (root / "threads").write_text(stuck.format(waits_for))
            self.assertEqual(blamed, emulator_froze(stuck.format(waits_for)))
            said = io.StringIO()
            with self.subTest(waits_for), redirect_stdout(said), self.assertRaises(AssertionError), self.start():
                raise AssertionError("Did not reach Library")
            self.assertEqual(blamed, "isn't the app's fault" in said.getvalue())
            self.assertIn(waits_for, self.kept.read_text())
            (self.tmp / "work").rename(self.tmp / f"work-{waits_for}")


if __name__ == "__main__":
    unittest.main()
