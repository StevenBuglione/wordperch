"""Plays the owner's music in a booted iPhone simulator, through the app's own code and a disposable server (#113).

    python3 tests/integration/flutter_music.py --serve music.json             # on a Linux builder, until Ctrl+C
    python3 tests/integration/flutter_music_apple.py --server music.json      # on the Mac, with the same loopback port

The check builds a copy of the app under its own bundle ID, so an installed WordPerch keeps its data. The app opens a book
and plays generated tones. MusicSimulator.swift, built into that copy, reads what the phone was told: the player, its
volume, the lock screen and the audio session. No microphone, account or music service is used. The copy is removed at the end.
"""
from pathlib import Path
from uuid import uuid4
import argparse
import json
import os
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
READER = ROOT / "apps/flutter"
BUNDLE, CHECK = "com.wordperch.app", "com.wordperch.musiccheck"
STAGE = """set -euo pipefail
root=$1 stage=$2 platform=ios version=0.0.1 build=1
cd "$root/apps/flutter"
source "$root/tools/dev/flutter-stage.sh"
stage_reader "$stage"
stage_host "$stage"
cp tool/music_simulator.dart "$stage/lib/"
cat tool/MusicSimulator.swift >>"$stage/ios/Runner/MusicBridge.swift"
cd "$stage"
locked_packages
flutter build ios --config-only --debug --simulator --no-pub --target=lib/music_simulator.dart
"""


def run(server, simulator):
    found = json.loads(server.read_text())
    paths = os.environ["PATH"].split(":")
    sdks = [str(Path.home() / ".cache/wordperch" / sdk / "bin") for sdk in ("sdk-3.50.3/flutter", "flutter-review/sdk")]
    environment = {**os.environ, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "FLUTTER_SUPPRESS_ANALYTICS": "true",
                   "COCOAPODS_DISABLE_STATS": "true", "PATH": ":".join([*sdks, *paths, "/opt/homebrew/bin"]),
                   "SIMCTL_CHILD_WORDPERCH_CHECK_RUN": uuid4().hex,
                   "SIMCTL_CHILD_WORDPERCH_CHECK_SERVER": found["origin"],
                   "SIMCTL_CHILD_WORDPERCH_CHECK_BOOK": found["book"],
                   "SIMCTL_CHILD_WORDPERCH_CHECK_COOKIES": found["cookies"]}
    with tempfile.TemporaryDirectory(prefix="wordperch-music-") as temporary:
        stage = Path(temporary).resolve() / "app"
        subprocess.run(["bash", "-c", STAGE, "stage", ROOT, stage], check=True, timeout=600, env=environment)
        project = stage / "ios/Runner.xcodeproj/project.pbxproj"
        project.write_text(project.read_text().replace(f"= {BUNDLE}", f"= {CHECK}"))
        products = stage.parent / "DerivedData"
        subprocess.run(["xcodebuild", "-quiet", "build", "-workspace", stage / "ios/Runner.xcworkspace", "-scheme", "Runner",
                        "-configuration", "Debug", "-sdk", "iphonesimulator", "-destination",
                        f"platform=iOS Simulator,name={simulator}", "-derivedDataPath", products,
                        "COMPILER_INDEX_STORE_ENABLE=NO"], check=True, timeout=900, env=environment)
        try:
            subprocess.run(["xcrun", "simctl", "install", simulator, products / "Build/Products/Debug-iphonesimulator/Runner.app"],
                           check=True, timeout=120)
            said = subprocess.run(["xcrun", "simctl", "launch", "--console", "--terminate-running-process", simulator, CHECK],
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=400, env=environment).stdout
            print(said, flush=True)
            if "music-check: all passed" not in said:
                raise SystemExit("flutter_music_apple: failed")
        finally:
            subprocess.run(["xcrun", "simctl", "uninstall", simulator, CHECK], timeout=60)
    print("flutter_music_apple: passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--server", required=True, type=Path, help="what flutter_music.py --serve wrote")
    parser.add_argument("--simulator", default="WP iPhone", help="the name of a booted simulator")
    arg = parser.parse_args()
    run(arg.server, arg.simulator)
