"""Check the release metadata and local commit hook without GitHub credentials."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
import plistlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]


class ReleaseTests(unittest.TestCase):
    def test_release_files_agree(self):
        config = json.loads((ROOT / ".github/release-please-config.json").read_text())["packages"]["."]
        manifest = json.loads((ROOT / ".github/.release-please-manifest.json").read_text())
        version = (ROOT / config["version-file"]).read_text().strip()
        self.assertRegex(version, r"^\d+\.\d+\.\d+$")
        expected = config["initial-version"] if manifest["."] == "0.0.0" else manifest["."]
        self.assertEqual(expected, version)
        if version.startswith("0."):
            self.assertTrue(config["prerelease"])
            self.assertTrue(config["bump-minor-pre-major"])
        ios = ROOT / "apps/ios"
        if ios.is_dir():
            self.assertIn({"type": "generic", "path": "apps/ios/project.yml"}, config["extra-files"])
            project = (ios / "project.yml").read_text()
            self.assertIn(f'MARKETING_VERSION: "{version}" # x-release-please-version', project)
        for entry in config.get("extra-files", []):
            path = entry if isinstance(entry, str) else entry["path"]
            self.assertTrue((ROOT / path).is_file(), f"Release Please target missing: {path}")

    def test_flutter_packages_inherit_release_metadata(self):
        app = ROOT / "apps/flutter"
        info = plistlib.loads((app / "ios/Runner/Info.plist").read_bytes())
        self.assertEqual("$(FLUTTER_BUILD_NAME)", info["CFBundleShortVersionString"])
        self.assertEqual("$(FLUTTER_BUILD_NUMBER)", info["CFBundleVersion"])
        android = (app / "android/app/build.gradle.kts").read_text()
        for field in ("versionCode", "versionName"):
            self.assertRegex(android, rf"(?m)^\s*{field}\s*=\s*flutter\.{field}\s*$")
        for script in ("flutter-reader", "flutter-native"):
            command = (ROOT / "tools/dev" / script).read_text()
            self.assertIn("gradle/wordperch-version.txt", command)
            if script == "flutter-native":
                self.assertIn("args+=(--no-android-gradle-daemon)", command)
                self.assertIn('source "$root/tools/dev/flutter-stage.sh"', command)
                command = (ROOT / "tools/dev/flutter-stage.sh").read_text()
            self.assertIn('--dart-define="WORDPERCH_VERSION=$version"', command)
            self.assertIn('--dart-define="WORDPERCH_BUILD=$', command)

    @unittest.skipUnless(shutil.which("rsync"), "host staging requires rsync")
    def test_archive_stages_only_the_reader_with_locked_dependencies(self):
        # Stop at a fake Xcode executable. No SDK, account or device is used.
        with TemporaryDirectory() as folder:
            root = Path(folder)
            fake = root / "bin"
            fake.mkdir()
            for command in ("flutter", "pod", "xcodebuild"):
                file = fake / command
                file.write_text("""#!/bin/sh
set -eu
echo "$(basename "$0") $*" >> "$TRACE"
if [ "$(basename "$0")" = xcodebuild ]; then
    test -d Accounts
    test -e ../lib/native_main.dart
    test ! -e ../assets/river-gate.jpg
    test ! -e Pods/local-secret
    test ! -e release.jks
    exit 63
fi
""")
                file.chmod(0o755)
            for name in ("tools/release/flutter-archive", "tools/dev/flutter-stage.sh",
                         "gradle/wordperch-version.txt"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ROOT / name, root / name)
            (root / "shared/accounts/src/ios/swift").mkdir(parents=True)
            for name in ("lib/native_main.dart", "pubspec.yaml", "pubspec.lock", "assets/river-gate.jpg",
                         "ios/Flutter/Debug.xcconfig", "ios/Flutter/Release.xcconfig", "ios/release.jks",
                         "ios/Pods/local-secret"):
                file = root / "apps/flutter" / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.touch()
            trace = root / "trace"
            env = dict(os.environ, TRACE=str(trace), PATH=str(fake) + os.pathsep + os.environ["PATH"],
                       WORDPERCH_OFFLINE_BUILD="1", WORDPERCH_ACCOUNT_PREVIEW="1")
            for arg in ("--unsigned", "FIXTURE123"):
                trace.write_text("")
                result = subprocess.run(["bash", root / "tools/release/flutter-archive", "201", folder, arg],
                                        cwd=root, env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode, 63, result.stderr)
                get, build, pod, archive = trace.read_text().splitlines()
                self.assertEqual(get, "flutter pub get --enforce-lockfile --offline")
                self.assertIn("flutter build ios --release --config-only --no-codesign", build)
                self.assertIn("--target=lib/native_main.dart", build)
                self.assertIn("--dart-define=WORDPERCH_BUILD=201", build)
                self.assertEqual(pod, "pod install --deployment")
                self.assertIn("WORDPERCH_APP_NAME=WordPerch", archive)
                self.assertNotIn("allowProvisioning", archive)
                self.assertNotIn("WORDPERCH_ACCOUNT_PREVIEW", trace.read_text())
                self.assertEqual("CODE_SIGNING_ALLOWED=NO" in archive, arg == "--unsigned")
                self.assertEqual("DEVELOPMENT_TEAM=FIXTURE123" in archive, arg == "FIXTURE123")
                self.assertFalse(list((root / "apps/flutter/build").glob("host.*")))

    def test_only_release_please_runs(self):
        workflows = ROOT / ".github/workflows"
        files = list(workflows.glob("*.yml")) + list(workflows.glob("*.yaml"))
        self.assertEqual([workflows / "release-please.yml"], files)
        source = files[0].read_text()
        steps = re.findall(r"^\s*(?:-\s+)?(?:uses|run):\s*(.*)$", source, re.MULTILINE)
        self.assertEqual(1, len(steps))
        self.assertRegex(steps[0], r"^googleapis/release-please-action@[a-f0-9]{40}(?:\s+#.*)?$")
        self.assertIn("branches: [main]", source)

    def test_commit_subjects(self):
        hook = ROOT / "tools/git-hooks/commits.py"
        with TemporaryDirectory() as folder:
            # A release export has no .git. Keep the result independent of
            # any in-progress merge or hook environment in the caller's tree.
            env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
            subprocess.run(["git", "init", "--quiet"], cwd=folder, env=env, check=True)
            message = Path(folder) / "message"
            for subject, valid in (
                ("fix: retain progress", True),
                ("feat(reader)!: change format\n\nBREAKING CHANGE: new format", True),
                ("chore(main): release 0.1.0", True),
                ("docs: explain library pairing", True),
                ("perf(web/reader): reduce initial layout", True),
                ("Merge branch 'bypass'", False),
                ("FIX: uppercase type", False),
                ("other: typo", False),
                ("fix(bad scope): text", False),
                ("updated the reader", False),
                ("fix(reader):  ", False),
                ("feat(): empty scope", False),
                ("chore:no space", False),
            ):
                with self.subTest(subject=subject):
                    message.write_text(subject + "\n")
                    result = subprocess.run([sys.executable, hook, "message", message],
                                            cwd=folder, env=env, capture_output=True)
                    self.assertEqual(valid, result.returncode == 0, result.stderr)
