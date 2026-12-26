"""Plays a recorded book in an iPhone simulator, locks it, and presses the buttons on its lock screen (#127).

    python3 tests/integration/flutter_recording_apple.py "WP iPhone" PICTURES     # on the Mac

It has not passed yet. macOS 27.3 doesn't let Xcode 26.6 start its test service (DTServiceHub, see "log show" for AMFI),
so the test runner hangs before it connects, on iOS 26.5 and 27.2 alike. It needs an Xcode made for that macOS. A second
sound plays under the book, as music does. Both are generated tones, and the server is inside the app. No account
or real book is used. The copy of the app has its own bundle ID and is removed at the end. PICTURES gets what was seen.
"""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
BUNDLE, CHECK = "com.wordperch.app", "com.wordperch.recordingcheck"
STAGE = """set -euo pipefail
root=$1 stage=$2 desk=$3 platform=ios version=0.0.1 build=1
cd "$root/apps/flutter"
source "$root/tools/dev/flutter-stage.sh"
stage_reader "$stage"
stage_host "$stage"
cp tool/recording_simulator.dart "$stage/lib/"
sed "s|WORDPERCH_DESK|$desk|" tool/RecordingLockScreen.swift >"$stage/ios/RunnerTests/RunnerTests.swift"
cd "$stage"
locked_packages
flutter build ios --config-only --debug --simulator --no-pub --target=lib/recording_simulator.dart --dart-define="DESK=$desk"
"""


def driven(project):
    """The project with its test target changed from one that runs inside the app to one that uses the phone."""
    lines = [line for line in project.replace(f"= {BUNDLE}", f"= {CHECK}").splitlines() if "BUNDLE_LOADER" not in line]
    return "\n".join('				TEST_TARGET_NAME = Runner;' if "TEST_HOST =" in line
                     else line.replace("bundle.unit-test", "bundle.ui-testing") for line in lines) + "\n"


def undebugged(scheme):
    """The scheme with its tests started without a debugger: over SSH none attaches, and the runner waits for it forever."""
    before, action, after = scheme.partition("<TestAction")
    after = re.sub(r'selectedDebuggerIdentifier = "[^"]*"', 'selectedDebuggerIdentifier = ""', after, count=1)
    after = re.sub(r'selectedLauncherIdentifier = "[^"]*"',
                   'selectedLauncherIdentifier = "Xcode.IDEFoundation.Launcher.PosixSpawn"', after, count=1)
    return before + action + after


def run(simulator, desk):
    paths = os.environ["PATH"].split(":")
    sdks = [str(Path.home() / ".cache/wordperch" / sdk / "bin") for sdk in ("sdk-3.50.3/flutter", "flutter-review/sdk")]
    env = {**os.environ, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "FLUTTER_SUPPRESS_ANALYTICS": "true",
           "COCOAPODS_DISABLE_STATS": "true", "PATH": ":".join([*sdks, *paths, "/opt/homebrew/bin"])}
    desk.mkdir(parents=True, exist_ok=True)
    for name in ("state.json", "failed"):
        (desk / name).unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(prefix="wordperch-recording-") as temporary:
        stage = Path(temporary).resolve() / "app"
        subprocess.run(["bash", "-c", STAGE, "stage", ROOT, stage, desk], check=True, timeout=1200, env=env)
        project = stage / "ios/Runner.xcodeproj/project.pbxproj"
        project.write_text(driven(project.read_text()))
        scheme = stage / "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme"
        scheme.write_text(undebugged(scheme.read_text()))
        listed = subprocess.run(["xcrun", "simctl", "list", "devices", "available"], capture_output=True, text=True, timeout=60)
        found = re.search(rf"^ *{re.escape(simulator)} \(([0-9A-F-]{{36}})\) \((\w+)\)", listed.stdout, re.MULTILINE)
        if not found:
            raise SystemExit(f"flutter_recording_apple: no simulator is called {simulator}")
        simulator, asleep = found[1], found[2] != "Booted"
        subprocess.run(["xcrun", "simctl", "bootstatus", simulator, "-b"], check=True, timeout=600)
        try:
            done = subprocess.run(
                ["xcodebuild", "-quiet", "test", "-workspace", stage / "ios/Runner.xcworkspace", "-scheme", "Runner",
                 "-configuration", "Debug", "-destination", f"platform=iOS Simulator,id={simulator}",
                 "-derivedDataPath", stage.parent / "DerivedData", "-parallel-testing-enabled", "NO",
                 "COMPILER_INDEX_STORE_ENABLE=NO"],
                timeout=1500, env=env)
        finally:
            for bundle in (CHECK, f"{CHECK}.RunnerTests.xctrunner"):
                subprocess.run(["xcrun", "simctl", "uninstall", simulator, bundle], timeout=60)
            if asleep:
                subprocess.run(["xcrun", "simctl", "shutdown", simulator], timeout=120)
    if done.returncode:
        raise SystemExit("flutter_recording_apple: failed")
    print("flutter_recording_apple: passed", flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    run(sys.argv[1], Path(sys.argv[2]).resolve())
