"""TV focus and power checks against a fake shell. No device access."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  Run with an isolated test home.

from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

exercise = runpy.run_path(str(Path(__file__).with_name("flutter_bravia_navigation.py")))["exercise"]


class NavigationTests(unittest.TestCase):
    def setUp(self):
        self.keys = []
        self.awake = False
        self.playing = False
        self.app = "launcher"
        self.occupy = False

    def adb(self, kind, *args):
        self.assertEqual(kind, "shell")
        if args[:2] == ("dumpsys", "power"):
            return "mWakefulness=" + ("Awake" if self.awake else "Asleep")
        if args[:2] == ("dumpsys", "activity"):
            return "mFocusedApp=" + self.app + "/.Main"
        if args[:2] == ("dumpsys", "media_session"):
            return "state=PlaybackState {state=3" if self.playing else ""
        if args[:2] == ("input", "keyevent"):
            self.keys.append(args[2])
            self.awake = args[2] == "WAKEUP"
        elif args[:2] == ("am", "start"):
            self.app = "other" if self.occupy else "preview"
        elif args[:2] == ("am", "force-stop"):
            self.assertEqual(args[2], self.app)
            self.app = "launcher"
        elif args[0] == "-tt":
            raise SystemExit("UI unavailable")
        else:
            self.fail("Unexpected command")
        return ""

    def test_no_implicit_wake(self):
        with self.assertRaisesRegex(SystemExit, "not awake"):
            exercise(self.adb, "preview", None, None, False)
        self.assertEqual(self.keys, [])

    def test_no_wake_during_playback(self):
        self.playing = True
        with self.assertRaisesRegex(SystemExit, "in use"):
            exercise(self.adb, "preview", None, None, True)
        self.assertEqual(self.keys, [])

    @patch("time.sleep")
    def test_user_switching_apps_keeps_control(self, _):
        self.occupy = True
        with self.assertRaisesRegex(SystemExit, "lost focus"):
            exercise(self.adb, "preview", None, None, True)
        self.assertEqual(self.app, "other")
        self.assertEqual(self.keys, ["WAKEUP"])

    @patch("time.sleep")
    def test_restore_initial_power_on_ui_failure(self, _):
        for initial in [True, False]:
            self.awake = initial
            with self.assertRaisesRegex(SystemExit, "UI unavailable"):
                exercise(self.adb, "preview", None, None, True)
            self.assertEqual(self.app, "launcher")
            self.assertEqual(self.awake, initial)
        self.assertEqual(self.keys, ["WAKEUP", "SLEEP"])


if __name__ == "__main__":
    unittest.main()
