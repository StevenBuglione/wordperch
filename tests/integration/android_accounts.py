"""Run the account recovery checks in fresh Android processes on one disposable phone."""
from pathlib import Path
import re
import signal
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_emulator import ROOT, emulator_app

TEST = ROOT / "apps/android/build/outputs/apk/androidTest/debug/android-debug-androidTest.apk"


def main():
    if not TEST.is_file():
        raise RuntimeError("Build :apps:android:assembleDebugAndroidTest first")
    with TemporaryDirectory() as tmp, emulator_app(Path(tmp), tv=False) as adb:
        if b"Success" not in adb("install", "--no-streaming", TEST):
            raise RuntimeError("Instrumentation installation failed")
        seen = set()
        for phase in ("choose", "remove", "review", "verify"):
            report = adb("shell", "am", "instrument", "-w", "-e", "phase", phase,
                         "com.wordperch.app.test/wordperch.connector.AccountRecoveryCheck")
            process = re.search(rb"INSTRUMENTATION_RESULT: process=(\d+)", report)
            if (b"INSTRUMENTATION_RESULT: recovery=passed" not in report or not process
                    or process[1] in seen or b"INSTRUMENTATION_CODE: -1" not in report):
                raise AssertionError(f"Account recovery failed during {phase}")
            seen.add(process[1])
            print("Passed", phase, "in a fresh app process", flush=True)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda number, _: sys.exit(128 + number))
    main()
