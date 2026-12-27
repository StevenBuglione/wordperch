"""Plays a book and music at once through the app's own players, on the web, Android or an iPhone simulator (#127).

    python3 tests/integration/flutter_two_sounds.py web [built]               # Chromium and WebKit; built: a page already made
    python3 tests/integration/flutter_two_sounds.py page built                # makes that page on a computer without browsers
    python3 tests/integration/flutter_two_sounds.py apk built.apk             # makes that app without an emulator
    tools/dev/lock emulator-phone -- python3 tests/integration/flutter_two_sounds.py android [phone|tablet|tv] [built.apk]
    python3 tests/integration/flutter_two_sounds.py apple                     # on the Mac, with a booted simulator
    python3 tests/integration/flutter_two_sounds.py formats web               # any of these with a book in each format instead

WebKit on Linux needs GStreamer's base and good plugins in GST_PLUGIN_SYSTEM_PATH_1_0. Without them it stops at any sound.
`formats` plays tests/fixtures/audiobooks/tale.* one after another and jumps to each chapter.
All sounds are generated tones. No server, account or book is used. Every build is a copy that is removed at the end.
"""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
TARGET = "two_sounds"
BUNDLE, CHECK = "com.wordperch.app", "com.wordperch.soundcheck"
STAGE = """set -euo pipefail
root=$1 stage=$2 platform=$3 target=$4 version=0.0.1 build=1
cd "$root/apps/flutter"
source "$root/tools/dev/flutter-stage.sh"
stage_reader "$stage"
if [[ $platform != web ]]; then stage_host "$stage"; else mkdir -p "$stage/web"; echo '<!DOCTYPE html><html><head><base href="/"></head><body><script src="flutter_bootstrap.js" async></script></body></html>' >"$stage/web/index.html"; fi
cp "tool/$target.dart" "$stage/lib/"
mkdir -p "$stage/assets/formats"
cp "$root"/tests/fixtures/audiobooks/tale.* "$stage/assets/formats/"
awk '{print} /^  assets:/{print "    - assets/formats/"}' pubspec.yaml >"$stage/pubspec.yaml"
cd "$stage"
locked_packages
case $platform in
  web) flutter build web --release --no-pub --no-web-resources-cdn --target=lib/$target.dart ;;
  android) flutter build apk --debug --no-pub --no-android-gradle-daemon --target-platform=android-x64 --target=lib/$target.dart ;;
  ios) flutter build ios --config-only --debug --simulator --no-pub --target=lib/$target.dart ;;
esac
"""


def staged(folder, platform, env=None):
    stage = Path(folder).resolve() / "app"
    subprocess.run(["bash", "-c", STAGE, "stage", ROOT, stage, platform, TARGET], check=True, timeout=1200, env=env)
    return stage


def judge(where, said):
    lines = [line[line.index("two-sounds:"):] for line in said.splitlines() if "two-sounds:" in line]
    print(f"== {where}", *dict.fromkeys(lines), sep="\n", flush=True)
    return "two-sounds: all passed" in lines


APK = "build/app/outputs/flutter-apk/app-debug.apk"


def only_build(folder, kind, target):
    if kind == "page":
        shutil.copytree(staged(folder, "web") / "build/web", target, dirs_exist_ok=True)
    else:
        shutil.copy(staged(folder, "android") / APK, target)
    return True


def web(folder, built):
    from browser import sync_playwright

    pages = built or staged(folder, "web") / "build/web"
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=pages))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    well = True
    with sync_playwright() as play:
        for engine in ("chromium", "webkit"):
            browser = getattr(play, engine).launch()
            page, said = browser.new_page(), []
            page.on("console", lambda message, said=said: said.append(message.text))
            page.on("pageerror", lambda error, said=said: said.append(f"two-sounds: {error}"))
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            page.wait_for_selector("flutter-view", state="attached", timeout=60_000)
            page.wait_for_timeout(1500)
            page.mouse.click(100, 100)
            limit = time.monotonic() + 150
            while time.monotonic() < limit and not any("all passed" in line or "failed" in line for line in said):
                page.wait_for_timeout(250)
                if TARGET == "sound_formats":
                    page.mouse.click(100, 100)  # A browser plays each new sound only after a touch.
            well &= judge(f"{engine} {browser.version}", "\n".join(said))
            browser.close()
    server.shutdown()
    return well


def android(folder, device, built):
    from android_emulator import emulator_app

    apk = Path(built).resolve() if built else staged(folder, "android") / APK
    tv = device == "tv"
    with emulator_app(Path(folder), tv=tv, tablet=device == "tablet", apk=apk) as adb:
        adb("logcat", "-c")
        packages = adb("shell", "pm", "list", "packages", "com.wordperch").decode().split()
        package = packages[0].removeprefix("package:")
        category = "LEANBACK_LAUNCHER" if tv else "LAUNCHER"
        adb("shell", "monkey", "-p", package, "-c", f"android.intent.category.{category}", "1")
        limit, said = time.monotonic() + 240, ""
        while time.monotonic() < limit and not ("two-sounds: all passed" in said or "two-sounds: failed" in said):
            time.sleep(2)
            said = adb("logcat", "-d", "-s", "flutter").decode(errors="replace")
        return judge(f"Android {'TV' if tv else device} emulator", said)


def apple(folder, simulator):
    paths = os.environ["PATH"].split(":")
    sdks = [str(Path.home() / ".cache/wordperch" / sdk / "bin") for sdk in ("sdk-3.50.3/flutter", "flutter-review/sdk")]
    env = {**os.environ, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "FLUTTER_SUPPRESS_ANALYTICS": "true",
           "COCOAPODS_DISABLE_STATS": "true", "PATH": ":".join([*sdks, *paths, "/opt/homebrew/bin"])}
    stage = staged(folder, "ios", env)
    project = stage / "ios/Runner.xcodeproj/project.pbxproj"
    project.write_text(project.read_text().replace(f"= {BUNDLE}", f"= {CHECK}"))
    products = stage.parent / "DerivedData"
    subprocess.run(["xcodebuild", "-quiet", "build", "-workspace", stage / "ios/Runner.xcworkspace", "-scheme", "Runner",
                    "-configuration", "Debug", "-sdk", "iphonesimulator", "-destination",
                    f"platform=iOS Simulator,name={simulator}", "-derivedDataPath", products,
                    "COMPILER_INDEX_STORE_ENABLE=NO"], check=True, timeout=1200, env=env)
    app = products / "Build/Products/Debug-iphonesimulator/Runner.app"
    said = []
    try:
        subprocess.run(["xcrun", "simctl", "install", simulator, app], check=True, timeout=120)
        ran = subprocess.Popen(["xcrun", "simctl", "launch", "--console", "--terminate-running-process", simulator, CHECK],
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env)
        stop = threading.Timer(240, ran.terminate)
        stop.start()
        for line in ran.stdout:
            said.append(line)
            if "two-sounds: all passed" in line or "two-sounds: failed" in line:
                break
        stop.cancel()
        ran.terminate()
    finally:
        subprocess.run(["xcrun", "simctl", "uninstall", simulator, CHECK], timeout=60)
    return judge("iPhone simulator", "".join(said))


if __name__ == "__main__":
    kind, *more = sys.argv[1:] or [""]
    if kind == "formats" and more:
        TARGET = "sound_formats"
        kind, *more = more
    if kind not in ("web", "page", "android", "apk", "apple") or (kind in ("page", "apk") and not more):
        raise SystemExit(__doc__)
    with tempfile.TemporaryDirectory(prefix="wordperch-sounds-") as temporary:
        given = more[0] if more else None
        if kind == "web":
            passed = web(temporary, given)
        elif kind == "android":
            passed = android(temporary, given or "phone", more[1] if more[1:] else None)
        elif kind == "apple":
            passed = apple(temporary, given or "WP iPhone")
        else:
            passed = only_build(temporary, kind, given)
    if not passed:
        raise SystemExit("flutter_two_sounds: failed")
    print("flutter_two_sounds: passed")
