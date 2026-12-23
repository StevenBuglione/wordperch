"""Checks that a builder gets exactly the Android packages a build needs, and that a build never fetches them."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import re
import runpy
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SETUP = ROOT / "tools/dev/builder-setup"
setup = runpy.run_path(str(SETUP))


def pinned(name):
    text = (ROOT / "tools/android" / name).read_text()
    lists = {key: re.findall(r'"([^"]+)"', values) for key, values in re.findall(r"(\w+Versions) = \[([^]]*)\]", text)}
    platforms = [version if version != "37" else "37.0" for version in lists["platformVersions"]]
    return ({f"platforms;android-{version}" for version in platforms}
            | {f"build-tools;{version}" for version in lists["buildToolsVersions"]}
            | {f"ndk;{version}" for version in lists.get("ndkVersions", [])}
            | {f"cmake;{version}" for version in lists.get("cmakeVersions", [])}
            | {f"platforms;android-{version}" for version in re.findall(r'"android-platform-([0-9.]+)"', text)})


class AndroidPackages(unittest.TestCase):
    def sdk(self, packages):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for package in packages:
            path = Path(folder.name) / package.replace(";", "/")
            path.mkdir(parents=True)
            (path / "source.properties").write_text("")
        return Path(folder.name)

    def check(self, **env):
        kept = {key: value for key, value in os.environ.items() if key != "ANDROID_HOME"}
        return subprocess.run([sys.executable, str(SETUP), "--check-android"], env=kept | env,
                              capture_output=True, text=True)

    def test_builders_and_nix_have_the_same_packages(self):
        # Nix also has platform 31, which no build has asked for on a builder without it.
        self.assertEqual(pinned("flutter-sdk.nix") - {"platforms;android-31"}, set(setup["FLUTTER_PACKAGES"]))
        self.assertEqual(pinned("flutter-sdk.nix") - {"platforms;android-31"} | pinned("sdk.nix"), set(setup["PACKAGES"]))

    def test_a_complete_sdk_passes(self):
        self.assertEqual(0, self.check(ANDROID_HOME=str(self.sdk(setup["FLUTTER_PACKAGES"]))).returncode)

    def test_every_missing_or_half_installed_package_is_named(self):
        for package in setup["FLUTTER_PACKAGES"]:
            with self.subTest(package=package):
                sdk = self.sdk(setup["FLUTTER_PACKAGES"])
                (sdk / package.replace(";", "/") / "source.properties").unlink()
                result = self.check(ANDROID_HOME=str(sdk))
                self.assertNotEqual(0, result.returncode)
                self.assertIn(f"is missing {package}. Nothing was built or downloaded", result.stderr)
                self.assertIn("tools/dev/remote setup", result.stderr)

    def test_without_an_sdk_nothing_starts(self):
        self.assertIn("ANDROID_HOME is not set", self.check().stderr)

    def test_android_builds_check_first_and_gradle_never_downloads(self):
        script = (ROOT / "tools/dev/flutter-native").read_text()
        self.assertLess(script.index("--check-android"), script.index("flutter build apk"))
        self.assertIn("\nandroid.builder.sdkDownload=false\n",
                      (ROOT / "apps/flutter/android/gradle.properties").read_text())


if __name__ == "__main__":
    unittest.main()
