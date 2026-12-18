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


class ReleasePreviewTests(unittest.TestCase):
    def test_only_the_isolated_release_build_can_reach_adb(self):
        verify = runpy.run_path(str(Path(__file__).with_name("flutter_bravia.py")))["verify"]
        manifest = ("package: name='com.wordperch.app.preview' versionCode='201'\n"
                    "launchable-activity: name='com.wordperch.app.MainActivity'\n")
        for invalid, reason in (
            (manifest.replace(".preview", ""), "isolated"),
            (manifest.replace("201", "202"), "release preview"),
            (manifest + "application-debuggable", "release preview"),
            (manifest.replace("MainActivity", "OtherActivity"), "TV entry"),
        ):
            def badging(*command):
                self.assertEqual("aapt", command[0].name)
                return invalid

            with self.subTest(reason=reason), patch.dict(verify.__globals__, run=badging):
                with self.assertRaisesRegex(SystemExit, reason):
                    verify(release=True)

    def test_invalid_signature_stops_before_any_device_command(self):
        verify = runpy.run_path(str(Path(__file__).with_name("flutter_bravia.py")))["verify"]
        calls = []

        def unsigned(*args):
            calls.append(args[0].name)
            if args[0].name == "aapt":
                return ("package: name='com.wordperch.app.preview' versionCode='201'\n"
                        "launchable-activity: name='com.wordperch.app.MainActivity'\n")
            raise SystemExit("Signature invalid")

        with patch.dict(verify.__globals__, run=unsigned), self.assertRaisesRegex(SystemExit, "Signature"):
            verify(release=True)
        self.assertEqual(calls, ["aapt", "apksigner"])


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
