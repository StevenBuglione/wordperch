"""TV focus and power checks against a fake shell. No device access."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  Run with an isolated test home.

from hashlib import sha256
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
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


class UpgradeGuardTests(unittest.TestCase):
    def setUp(self):
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        self.addCleanup(sys.path.pop, 0)
        from flutter_bravia_upgrade import PREVIEW, Preview, VERSIONS
        self.preview = PREVIEW
        self.version = None
        self.uid = 12345
        self.actions = []
        self.replaced = False
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.apks = {v: Path(temporary.name) / f"{v}.apk" for v in VERSIONS}
        for apk in self.apks.values():
            apk.write_text(apk.name)
        self.hashes = {v: sha256(p.read_bytes()).hexdigest() for v, p in self.apks.items()}
        self.device = Preview(self.adb, self.apks, self.hashes)

    def adb(self, *args, timeout=None):
        if args[0] == "install":
            self.actions.append(args[2])
            self.version = int(args[3].stem)
            return "Success"
        if args[0] == "uninstall":
            self.assertEqual(self.preview, args[1])
            self.actions.append("remove")
            self.version = None
            return "Success"
        if args[1:3] == ("pm", "list"):
            return f"package:{self.preview}" if self.version else ""
        if args[1:3] == ("pm", "path"):
            self.assertEqual(self.preview, args[-1])
            return "package:/data/app/mock/base.apk"
        if args[1] == "sha256sum":
            return "external" if self.replaced else self.hashes[self.version]
        if args[1] == "dumpsys":
            return f"versionCode={self.version}"
        if args[1] == "cmd":
            return f"package:{self.preview} uid:{self.uid}"
        self.fail("Unexpected tool call")

    def test_new_slot_once_then_increasing_builds_only(self):
        for version in self.apks:
            self.device.install(version)
        self.device.remove()
        self.assertEqual(self.actions, ["-R", "-r", "-r", "-r", "remove"])

    def test_occupied_slot_cannot_be_installed_or_cleaned_up(self):
        self.version = 200
        with self.assertRaisesRegex(SystemExit, "existing preview"):
            self.device.install(200)
        self.device.remove()
        self.assertEqual(self.actions, [])

    def test_external_package_is_preserved_during_update_and_cleanup(self):
        self.device.install(200)
        self.replaced = True
        with self.assertRaisesRegex(SystemExit, "Preview changed"):
            self.device.install(201)
        with self.assertRaisesRegex(SystemExit, "Preview changed"):
            self.device.remove()
        self.assertEqual(self.actions, ["-R"])

    def test_skip_wrong_uid_and_modified_input_are_refused(self):
        self.device.install(200)
        with self.assertRaisesRegex(SystemExit, "order"):
            self.device.install(202)
        self.uid += 1
        with self.assertRaisesRegex(SystemExit, "UID"):
            self.device.install(201)
        self.uid -= 1
        self.apks[201].write_text("unexpected")
        with self.assertRaisesRegex(SystemExit, "input changed"):
            self.device.install(201)
        self.assertEqual(self.actions, ["-R"])

    def test_other_identity_and_mixed_signers_fail_before_device_access(self):
        from flutter_bravia_upgrade import verify_inputs
        bad_id = False

        def inspect(tool, *args):
            version = int(args[-1].stem)
            if tool.name == "aapt":
                name = "com.wordperch.app" if bad_id else self.preview
                return (f"package: name='{name}' versionCode='{version}' versionName='0.1.0'\n"
                        "launchable-activity: name='com.wordperch.app.MainActivity'")
            return "certificate SHA-256 digest: " + ("a" if version == 200 else "b") * 64

        with patch.dict(verify_inputs.__globals__, run=inspect):
            with self.assertRaisesRegex(SystemExit, "signers"):
                verify_inputs(self.apks)
            bad_id = True
            with self.assertRaisesRegex(SystemExit, "package or build"):
                verify_inputs(self.apks)


class LaunchTests(unittest.TestCase):
    def setUp(self):
        self.measure = exercise.__globals__["paired_launches"]

    def test_requires_visible_control_on_each_cold_start(self):
        launches = iter([(151, 0), (200, 1), (145, 2)])
        seen = []
        with patch("time.monotonic", side_effect=[.25, 1.5, 2.15]), patch("builtins.print") as output:
            self.measure("test", lambda: next(launches), seen.append, lambda: "TOTAL PSS: 58368")
        self.assertEqual(seen, ["Start reading"] * 3)
        metrics = json.loads(output.call_args.args[1])
        self.assertEqual(metrics["draw_ms"], {"samples": [151, 200, 145], "median": 151, "maximum": 200})
        self.assertEqual(metrics["observed_ms"]["samples"], [250, 500, 150])
        self.assertEqual(metrics["home_pss_mib"]["median"], 57)

    def test_missing_cold_launch_or_memory_stops_the_trial(self):
        with self.assertRaisesRegex(SystemExit, "cold TV launch"):
            self.measure("test", lambda: (None, 0), self.fail, self.fail)
        with self.assertRaisesRegex(SystemExit, "memory"):
            self.measure("test", lambda: (100, 0), lambda _: None, lambda: "")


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
