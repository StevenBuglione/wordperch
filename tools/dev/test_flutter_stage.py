"""Checks what an iPhone build keeps from the one before it, with stand-ins for Flutter, CocoaPods and Xcode.

Run with python3 tools/dev/test_flutter_stage.py. tools/dev/verify-ios-reuse proves the same with real builds on a Mac.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import hashlib
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
reuse = runpy.run_path(str(ROOT / "tools/dev/stage_reuse.py"))

FLUTTER = r'''#!/bin/bash
set -eu
echo "flutter $*" >>"$TRACE"
case "$1 $2" in
  "pub get")
    mkdir -p .dart_tool "$PUB/package"
    echo "{\"packages\": [{\"name\": \"package\", \"rootUri\": \"file://$PUB/package\"}]}" >.dart_tool/package_config.json ;;
  "build ios")
    mkdir -p ios/Pods/Pods.xcodeproj ios/.symlinks/plugins ios/Runner \
      ios/Flutter/ephemeral/Packages/{.packages,FlutterGeneratedPluginSwiftPackage}
    echo "$*" >ios/Flutter/Generated.xcconfig
    touch ios/Runner/GeneratedPluginRegistrant.m ios/Pods/Pods.xcodeproj/project.pbxproj \
      ios/Flutter/ephemeral/Packages/FlutterGeneratedPluginSwiftPackage/Package.swift
    echo pods >>ios/Runner.xcodeproj/project.pbxproj
    cp ios/Podfile.lock ios/Pods/Manifest.lock ;;
esac
'''
# Builds an "app" that holds every staged source, so a test can look for what should or shouldn't be in it.
XCODE = r'''#!/bin/bash
set -eu
echo "xcodebuild $*" >>"$TRACE"
[[ -z ${XCODE_WAITS:-} ]] || { touch "$XCODE_WAITS.started"; while [[ ! -e $XCODE_WAITS ]]; do sleep 0.05; done; }
[[ -z ${XCODE_FAILS:-} ]] || exit 65
while (( $# )); do
  case "$1" in
    -derivedDataPath) derived=$2 ;;
    -configuration) configuration=$2 ;;
    -sdk) sdk=$2 ;;
  esac
  shift
done
[[ -d lib ]] || cd ..
app="$derived/Build/Products/$configuration-${sdk:-iphoneos}/Runner.app"
[[ ! -e $app ]] || { echo "The last app was still there" >&2; exit 1; }
mkdir -p "$app"
echo binary >"$app/Runner"
cp -R lib assets shaders ios "$app/"
'''


class IphoneBuilds(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve() / "checkout"
        self.app = self.root / "apps/flutter"
        self.trace = self.root / "trace"
        tools = self.root / "sdk/bin"
        for name, script in (("flutter", FLUTTER), ("xcodebuild", XCODE), ("pod", '#!/bin/sh\necho "pod $*" >>"$TRACE"\n')):
            self.write(tools / name, script).chmod(0o755)
        self.write(tools / "cache/engine.stamp", "engine 1")
        for name in ("tools/dev/flutter-native", "tools/dev/flutter-stage.sh", "tools/dev/stage_reuse.py",
                     "tools/release/flutter-archive"):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, self.root / name)
        self.write(self.root / "VERSION", "0.1.0\n")
        for name in ("pubspec.yaml", "pubspec.lock", "lib/native_main.dart", "lib/reader/page.dart", "lib/main.dart",
                     "lib/studio.dart", "lib/studio/host.dart", "lib/experiments/old.dart", "assets/inter.ttf",
                     "assets/sample.jpg", "assets/welcome/one.png", "shaders/glass.frag", "ios/Podfile", "ios/Podfile.lock",
                     "ios/Runner/Info.plist", "ios/Runner/AppDelegate.swift", "ios/Runner/VoiceBridge.swift",
                     "ios/Runner.xcodeproj/project.pbxproj", "ios/Flutter/Debug.xcconfig", "ios/Flutter/Release.xcconfig",
                     "ios/release.jks", "ios/key.properties", "ios/Pods/checkout-pod", "ios/Flutter/Generated.xcconfig"):
            self.write(self.app / name, f"original {name}\n")
        self.home = self.root.parent / "home"
        self.builds = self.home / ".cache/wordperch/ios-builds.noindex"
        self.env = dict(os.environ, HOME=str(self.home), TRACE=str(self.trace), PUB=str(self.root / "pub"), WORDPERCH_OFFLINE_BUILD="1",
                        PATH=str(tools) + os.pathsep + os.environ["PATH"])

    @staticmethod
    def write(path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def native(self, target="iphone", ok=True, **env):
        """Builds, and returns the steps it took: packages, project, xcode."""
        self.trace.write_text("")
        result = subprocess.run(["bash", str(self.root / "tools/dev/flutter-native"), target], env=dict(self.env, **env),
                                capture_output=True, text=True)
        self.assertEqual(ok, result.returncode == 0, result.stderr)
        self.said = result.stdout
        names = {"flutter pub": "packages", "flutter build": "project", "xcodebuild": "xcode"}
        return [next(step for start, step in names.items() if line.startswith(start))
                for line in self.trace.read_text().splitlines()]

    def archive(self, signing="--unsigned", out=None, **env):
        """The stand-in makes no archive, so the script always stops at its own checks after Xcode."""
        self.trace.write_text("")
        out = out or Path(tempfile.mkdtemp(dir=self.root))
        return subprocess.run(["bash", str(self.root / "tools/release/flutter-archive"), "201", str(out), signing],
                              env=dict(self.env, **env), capture_output=True, text=True)

    def built(self, target="iphone"):
        return self.app / "build/native" / target / "Runner.app"

    def stage(self, folder="iphone"):
        return self.builds / folder / "current/app"

    def test_only_the_reader_is_staged(self):
        self.native()
        app = self.built()
        for name in ("lib/native_main.dart", "assets/inter.ttf", "assets/welcome/one.png", "ios/Runner/Info.plist"):
            self.assertTrue((app / name).is_file(), name)
        for name in ("lib/main.dart", "lib/studio.dart", "lib/studio", "lib/experiments", "assets/sample.jpg",
                     "ios/release.jks", "ios/key.properties", "ios/Pods/checkout-pod"):
            self.assertFalse((app / name).exists(), name)
        self.assertNotIn("original", (app / "ios/Flutter/Generated.xcconfig").read_text())

    def test_unchanged_files_keep_their_date_and_nothing_is_prepared_twice(self):
        self.assertEqual(["packages", "project", "xcode"], self.native())
        files = {p: p.stat().st_mtime_ns for p in self.stage().rglob("*") if p.is_file()}
        for path in self.app.rglob("*"):
            if "build" not in path.relative_to(self.app).parts:
                os.utime(path, (time.time() + 60, time.time() + 60))
        self.assertEqual(["xcode"], self.native())
        self.assertEqual(files, {p: p.stat().st_mtime_ns for p in self.stage().rglob("*") if p.is_file()})

    def test_a_build_says_how_long_each_step_took(self):
        for steps in (["waiting", "sources", "packages", "project", "Xcode", "app"], ["waiting", "sources", "Xcode", "app"]):
            self.native()
            line = next(line for line in self.said.splitlines() if line.startswith("Time: "))
            self.assertRegex(line, r"\ATime: " + ", ".join(rf"{name} \d+ s" for name in steps) + r"\. All of it: \d+ s\Z")

    def test_an_archive_says_how_long_each_step_took(self):
        self.write(self.root / "sdk/bin/xcodebuild", """#!/bin/bash
while [[ $1 != -archivePath ]]; do shift; done
app="$2/Products/Applications/WordPerch.app"
mkdir -p "$app/Frameworks/"{App,Flutter}.framework
for binary in WordPerch Frameworks/App.framework/App Frameworks/Flutter.framework/Flutter; do echo binary >"$app/$binary"; done
""")
        plist = self.write(self.root / "sdk/bin/plist", """#!/bin/bash
case "$2" in *Identifier) echo com.wordperch.app ;; *Executable) echo WordPerch ;; *ShortVersionString) echo 0.1.0 ;;
  *Version) echo 201 ;; *) echo iPhoneOS ;; esac
""")
        plist.chmod(0o755)
        script = self.root / "tools/release/flutter-archive"
        script.write_text(script.read_text().replace("/usr/libexec/PlistBuddy", str(plist)))
        done = self.archive()
        self.assertEqual(0, done.returncode, done.stderr)
        self.assertRegex(done.stdout, r"\ATime: waiting \d+ s, sources \d+ s, packages \d+ s, project \d+ s, pods \d+ s, "
                                      r"Xcode \d+ s, checks \d+ s\. All of it: \d+ s\nChecked WordPerch 0\.1\.0 \(201\) archive\n\Z")

    def test_changed_code_and_assets_reach_the_app_without_preparing_the_project_again(self):
        self.native()
        for name in ("lib/reader/page.dart", "assets/inter.ttf", "shaders/glass.frag", "ios/Runner/VoiceBridge.swift"):
            path = self.app / name
            before = path.stat()
            path.write_text(path.read_text().replace("original", "modified"))
            os.utime(path, ns=(before.st_atime_ns, before.st_mtime_ns))
            self.assertEqual(["xcode"], self.native(), name)
            self.assertEqual(f"modified {name}\n", (self.built() / name).read_text())

    def test_deleted_code_and_assets_leave_the_app(self):
        self.native()
        gone = ["lib/reader/page.dart", "assets/welcome/one.png", "ios/Runner/VoiceBridge.swift", "ios/Runner/Info.plist"]
        for name in gone:
            self.assertTrue((self.built() / name).exists(), name)
            (self.app / name).unlink()
        (self.app / "lib/reader").rmdir()
        self.native()
        for name in [*gone, "lib/reader"]:
            self.assertFalse((self.built() / name).exists(), name)
        self.assertTrue((self.stage() / "ios/Pods/Manifest.lock").is_file())

    def test_a_deleted_swift_file_leaves_the_app_when_the_project_is_kept(self):
        self.native()
        (self.app / "ios/Runner/VoiceBridge.swift").unlink()
        self.assertEqual(["xcode"], self.native())
        self.assertFalse((self.built() / "ios/Runner/VoiceBridge.swift").exists())
        self.assertTrue((self.stage() / "ios/Flutter/ephemeral/Packages/FlutterGeneratedPluginSwiftPackage/Package.swift")
                        .is_file())

    def test_versions_numbers_and_project_files_take_effect(self):
        self.native()
        everything = ["packages", "project", "xcode"]
        self.assertEqual(everything, self.native(WORDPERCH_BUILD_NUMBER="202"))
        generated = self.built() / "ios/Flutter/Generated.xcconfig"
        self.assertIn("--build-number=202", generated.read_text())
        self.assertIn("WORDPERCH_BUILD=202", generated.read_text())
        (self.root / "VERSION").write_text("0.2.0\n")
        self.assertEqual(everything, self.native(WORDPERCH_BUILD_NUMBER="202"))
        self.assertIn("--build-name=0.2.0", generated.read_text())
        for name in ("pubspec.lock", "ios/Podfile", "ios/Podfile.lock", "ios/Runner/Info.plist", "ios/Flutter/Release.xcconfig",
                     "ios/Runner.xcodeproj/project.pbxproj"):
            self.write(self.app / name, "changed\n")
            self.assertEqual(everything, self.native(WORDPERCH_BUILD_NUMBER="202"), name)
        self.assertEqual("changed\npods\n", (self.built() / "ios/Runner.xcodeproj/project.pbxproj").read_text())
        self.assertEqual(["xcode"], self.native(WORDPERCH_BUILD_NUMBER="202"))

    def test_incomplete_packages_or_pods_are_installed_again(self):
        self.native()
        self.assertTrue(reuse["ready"](self.stage()))
        shutil.rmtree(self.root / "pub/package")
        self.assertEqual(["packages", "project", "xcode"], self.native())
        (self.stage() / "ios/Pods/Manifest.lock").write_text("other pods\n")
        self.assertEqual(["packages", "project", "xcode"], self.native())
        (self.stage() / "ios/.symlinks/plugins/plugin").symlink_to(self.root / "pub/removed")
        self.assertFalse(reuse["ready"](self.stage()))
        (self.stage() / "ios/.symlinks/plugins/plugin").unlink()
        (self.stage() / ".dart_tool/package_config.json").write_text("{")
        self.assertFalse(reuse["ready"](self.stage()))

    def test_another_xcode_flutter_or_build_script_starts_from_nothing(self):
        self.native()
        for change in (self.root / "sdk/bin/cache/engine.stamp", self.root / "tools/dev/flutter-stage.sh"):
            marker = self.write(self.stage().parent / "DerivedData/old", "")
            self.assertEqual(["xcode"], self.native())
            self.assertTrue(marker.exists())
            change.write_text(change.read_text() + "\n# changed\n")
            self.assertEqual(["packages", "project", "xcode"], self.native())
            self.assertFalse(marker.exists())

    def test_the_account_preview_has_its_own_folder(self):
        self.native("simulator", WORDPERCH_ACCOUNT_PREVIEW="1")
        flag = "WORDPERCH_ACCOUNT_PREVIEW"
        config = self.built("simulator") / "ios/Flutter/Debug.xcconfig"
        self.assertEqual(1, config.read_text().count(flag))
        self.native("simulator", WORDPERCH_ACCOUNT_PREVIEW="1")
        self.assertEqual(1, config.read_text().count(flag))
        self.native("simulator")
        self.assertNotIn(flag, config.read_text())
        self.assertNotIn(flag, (self.built("simulator") / "ios/Flutter/Generated.xcconfig").read_text())
        self.native("iphone", WORDPERCH_ACCOUNT_PREVIEW="1")
        self.assertNotIn(flag, (self.built() / "ios/Flutter/Debug.xcconfig").read_text() + self.trace.read_text())
        self.assertEqual({"iphone", "simulator", "simulator-preview"},
                         {p.name for p in self.builds.iterdir()} - {"compilation"})

    def test_two_builds_never_share_a_folder_at_once(self):
        self.native()
        gate = self.root / "gate"
        command = ["bash", str(self.root / "tools/dev/flutter-native"), "iphone"]
        first = subprocess.Popen(command, env=dict(self.env, XCODE_WAITS=str(gate)), stdout=subprocess.DEVNULL,
                                 stderr=subprocess.PIPE, text=True)
        self.addCleanup(first.stderr.close)
        deadline = time.monotonic() + 20
        while not Path(f"{gate}.started").exists() and time.monotonic() < deadline:
            time.sleep(0.02)
        second = subprocess.Popen(command, env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        self.addCleanup(second.stderr.close)
        self.assertIn("Waiting for another iPhone build", second.stderr.readline())
        self.assertIsNone(second.poll())
        self.assertIsNone(first.poll())
        gate.touch()
        self.assertEqual((0, 0), (first.wait(30), second.wait(30)))

    def test_a_new_checkout_starts_from_the_last_build_and_each_keeps_its_own(self):
        self.native()
        other = self.root.parent / "other"
        shutil.copytree(self.root, other, ignore=shutil.ignore_patterns("build"))
        first = self.root, self.app
        self.root, self.app = other, other / "apps/flutter"
        (self.app / "lib/reader/page.dart").write_text("other page\n")
        (self.app / "assets/inter.ttf").unlink()
        self.write(self.builds / "iphone/current/DerivedData/result", "")
        self.assertEqual(["xcode"], self.native())
        self.assertEqual("other page\n", (self.built() / "lib/reader/page.dart").read_text())
        self.assertFalse((self.built() / "assets/inter.ttf").exists())
        own = self.write(self.builds / "iphone/current/DerivedData/other", "")
        self.root, self.app = first
        self.assertEqual(["xcode"], self.native())
        self.assertFalse(own.exists())
        self.assertTrue((self.builds / "iphone/current/DerivedData/result").exists())
        self.assertEqual("original lib/reader/page.dart\n", (self.built() / "lib/reader/page.dart").read_text())
        self.assertTrue((self.built() / "assets/inter.ttf").exists())

    def test_assets_flutter_put_together_before_never_reach_the_next_seal(self):
        self.native()
        framework = self.builds / "iphone/current/DerivedData/Build/Products/Release-iphoneos/App.framework"
        self.write(framework / "flutter_assets/assets/deleted.txt", "")
        self.write(framework / "App", "")
        self.native()
        self.assertFalse((framework / "flutter_assets").exists())
        self.assertTrue((framework / "App").exists())

    def test_builds_of_removed_checkouts_and_all_but_the_last_few_are_cleared(self):
        folder = self.root / "builds"
        checkouts = [self.root / f"checkout-{index}" for index in range(8)]
        for checkout in checkouts:
            checkout.mkdir()
            reuse["take"](str(folder), str(checkout))
            self.write(folder / "current/built", checkout.name)
        self.assertEqual("checkout-7", (folder / "current/built").read_text())
        kept = lambda: {(path / "built").read_text() for path in (folder / "parked").iterdir()}
        self.assertEqual({"checkout-3", "checkout-4", "checkout-5", "checkout-6"}, kept())
        checkouts[4].rmdir()
        reuse["take"](str(folder), str(checkouts[5]))
        self.assertEqual("checkout-5", (folder / "current/built").read_text())
        self.assertEqual({"checkout-3", "checkout-6", "checkout-7"}, kept())

    def test_a_release_keeps_only_packages_and_the_compilation_cache(self):
        self.archive()
        folder = self.app / "build/archive-unsigned.noindex"
        self.assertFalse((folder / "tools").exists(), "an archive that failed its checks is never built on")
        self.archive()
        kept = [self.write(folder / name, "") for name in
                ("app/build/ios/SourcePackages/checkout", "app/ios/Pods/pod", "compilation.noindex/result")]
        rebuilt = [self.write(folder / name, "") for name in
                   ("app/.dart_tool/flutter_build/old/app.dill", "DerivedData/Build/old", "app/lib/removed.dart",
                    "app/assets/removed.png", "app/ios/Runner/Removed.swift")]
        with patch.dict(os.environ, PATH=self.env["PATH"]):
            tools = reuse["tools"](str(self.root / "sdk/bin/flutter"), *(self.root / name for name in (
                "tools/dev/flutter-stage.sh", "tools/dev/stage_reuse.py", "tools/release/flutter-archive")))
        self.write(folder / "tools", tools + "\n")
        self.archive()
        self.assertEqual([True] * 3, [p.exists() for p in kept])
        self.assertEqual([False] * 5, [p.exists() for p in rebuilt])
        self.archive()
        self.assertEqual([False] * 3, [p.exists() for p in kept], "the archive before this one never passed")

    def test_signed_releases_never_share_a_folder_with_other_builds(self):
        home = self.home
        out = home / "WordPerchReleases" / f"{'a' * 40}-201"
        out.mkdir(parents=True)
        self.archive("FIXTURE123", out)
        shared = home / "WordPerchReleases/reuse.noindex"
        self.assertIn(f"COMPILATION_CACHE_CAS_PATH={shared}/", self.trace.read_text())
        self.assertIn(f"-derivedDataPath {shared}/DerivedData", self.trace.read_text())
        for signing, where, name in (("--unsigned", out, "archive-unsigned"), ("FIXTURE123", None, "archive-signed")):
            self.archive(signing, where)
            self.assertNotIn(str(shared), self.trace.read_text())
            self.assertIn(f"build/{name}.noindex/", self.trace.read_text())
        self.native()
        self.assertNotIn("WordPerchReleases", self.trace.read_text())

    def test_the_committed_pods_lock_belongs_to_the_committed_podfile(self):
        ios = ROOT / "apps/flutter/ios"
        checksum = re.search(r"^PODFILE CHECKSUM: (\w+)$", (ios / "Podfile.lock").read_text(), re.MULTILINE)[1]
        self.assertEqual(hashlib.sha1((ios / "Podfile").read_bytes()).hexdigest(), checksum)

    def test_the_archive_sends_every_script_it_needs(self):
        command = (ROOT / "tools/release/ios-archive").read_text()
        for name in ("flutter-stage.sh", "stage_reuse.py"):
            self.assertIn("tools/dev/" + name, command)


if __name__ == "__main__":
    unittest.main()
