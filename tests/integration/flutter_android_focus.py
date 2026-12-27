"""Check on a new Android emulator that the first key press reaches the app, and that a key press moves the focus without laying a lighter layer over the whole app."""
import argparse
from pathlib import Path
import re
import struct
from tempfile import TemporaryDirectory
import time

from android_emulator import ROOT, emulator_app

APK = ROOT / "apps/flutter/build/native/emulator/reader.apk"
APP = "com.wordperch.app.preview"


def picture(adb):
    raw = adb("exec-out", "screencap")
    width, height = struct.unpack("<II", raw[:8])
    return raw[len(raw) - width * height * 4:]


def changed(before, after):
    pixels = range(0, len(before), 4 * 97)
    return sum(any(abs(before[i + c] - after[i + c]) > 4 for c in range(3)) for i in pixels) / len(pixels)


def drawn(adb):
    last = None
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        now = picture(adb)
        if last and changed(last, now) < .3:
            return now
        last = now
        time.sleep(1)
    raise AssertionError("The welcome page never appeared")


def least_change(before, adb):
    shares = []
    for _ in range(5):
        time.sleep(1)
        shares.append(changed(before, picture(adb)))
    return min(shares)


def listening(adb, app=APP):
    """Whether the app's view has the keyboard. Without it, an Escape pressed before any other key is lost."""
    views = adb("shell", "dumpsys", "activity", app)
    views = views.decode() if isinstance(views, bytes) else views
    view = re.search(r"embedding\.android\.FlutterView\{\w+ \S+ (\S+)", views)
    assert view, "The app's view was not found"
    return view[1][1] == "F"


def check(adb):
    adb("shell", "am", "start", "-W", "-n", f"{APP}/com.wordperch.app.MainActivity")
    time.sleep(8)
    before = drawn(adb)
    if not listening(adb):
        raise SystemExit("The app opened without the keyboard, so the first key pressed is lost")
    adb("shell", "input", "keyevent", "TAB")
    share = least_change(before, adb)
    if share > .5:
        raise SystemExit(f"A key press changed {share:.0%} of the screen: Android draws its focus highlight over the app")
    if share == 0:
        raise SystemExit("The key press changed nothing, so this check saw no focus")
    print(f"A key press changed {share:.1%} of the screen")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apk", type=Path, default=APK, help="default: what tools/dev/flutter-native emulator built")
    apk = parser.parse_args().apk
    with TemporaryDirectory(prefix="wordperch-focus-") as folder, emulator_app(Path(folder), tv=False, apk=apk) as adb:
        check(adb)


if __name__ == "__main__":
    main()
