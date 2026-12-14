"""Run a native walkthrough (saved study, or turning sideways) with a second reader session on macOS."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo
from study_home import saved_study

IOS = demo.ROOT / "apps/ios"
DEVICES = {"phone": "iPhone-17", "pad": "iPad-Pro-11-inch-M4-8GB"}
PASSED = {
    "testSavedStudy": "Passed native study recovery with the original quiz, citations and usage",
    "testTurnsSideways": "Passed turning sideways on Home and in the reader, and holding the reader upright",
}


def exercise(device, build, results, test):
    # XCTest can time out acquiring an app assertion during a cold simulator boot.
    subprocess.run(["xcrun", "simctl", "bootstatus", device, "-b"], timeout=300, check=True)
    with saved_study(keep_place=test == "testSavedStudy") as (_, port, question):
        run = dict(os.environ, TEST_RUNNER_WP_STUDY_PORT=port,
                   TEST_RUNNER_WP_STUDY_QUESTION=question)
        subprocess.run(["xcodebuild", "test", "-project", "WordPerch.xcodeproj", "-scheme", "WordPerch",
                        "-destination", "platform=iOS Simulator,id=" + device, "-parallel-testing-enabled", "NO",
                        "-derivedDataPath", str(build), "-resultBundlePath", str(results), "-collect-test-diagnostics", "never",
                        "-only-testing:WordPerchUITests/ReaderFlowTests/" + test, "ARCHS=arm64",
                        "ONLY_ACTIVE_ARCH=YES", "CODE_SIGNING_ALLOWED=NO"], cwd=IOS, env=run, check=True, timeout=900)
        summary = json.loads(subprocess.check_output(
            ["xcrun", "xcresulttool", "get", "test-results", "summary", "--path", results]))
        assert summary["passedTests"] == summary["totalTestCount"] == 1, "Expected one completed UI test"
    print(PASSED[test], flush=True)


def main():
    if not __debug__:
        raise RuntimeError("Python assertions must be enabled")
    parser = argparse.ArgumentParser()
    parser.add_argument("--device", choices=DEVICES, required=True)
    parser.add_argument("--runtime", default="com.apple.CoreSimulator.SimRuntime.iOS-26-5")
    parser.add_argument("--results", type=Path, required=True)
    parser.add_argument("--test", choices=PASSED, default="testSavedStudy")
    args = parser.parse_args()
    subprocess.run(["xcodegen", "generate"], cwd=IOS, check=True)
    with TemporaryDirectory() as tmp:
        sim = ["xcrun", "simctl"]
        device = subprocess.check_output([*sim, "create", "WordPerch Study", "com.apple.CoreSimulator.SimDeviceType." +
                                          DEVICES[args.device], args.runtime], text=True).strip()
        try:
            exercise(device, Path(tmp), args.results.resolve(), args.test)
        finally:
            subprocess.run([*sim, "shutdown", device], check=False)
            subprocess.run([*sim, "delete", device], check=True)


if __name__ == "__main__":
    main()
