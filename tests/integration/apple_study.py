"""Run a native walkthrough (saved study, or turning sideways) with a second reader session on macOS."""
import argparse
from contextlib import contextmanager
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
    "testFocusLongWords": "Passed Focus keeping long words whole at 38% and splitting only one that can't fit",
    "testChatKeyboard": "Passed the chat putting the keyboard away on a drag, a tap outside the composer and Send",
}
# Each long word opens its own paragraph, so Focus's "Ahead a sentence" reaches the next one (#181).
LONG_WORDS = (
    "Notwithstanding the weather, they sailed at first light.",
    "Responsibilities weighed on him all through that night.",
    "Antidisestablishmentarianism was the word on the old sign.",
    "She followed the track through the rushes until she heard a bell.",
    "Beyond the stile a narrow bridge crossed the water.",
)


@contextmanager
def long_words():
    """A temporary server with one synthetic book whose chapter opens with long words."""
    with demo.fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = demo.sample_publication(LONG_WORDS)
        books.inferences = []

        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            demo.synthetic_reading(tmp / "db", in_context=True, text=LONG_WORDS[3], open_book=lambda b: wp.request(
                f"books/{b}/prepare", method="POST", session=reader)[0])
            yield None, env["WORDPERCH_PORT"], "", ""
        finally:
            demo.stop(process)


def exercise(device, build, results, test):
    # XCTest can time out acquiring an app assertion during a cold simulator boot.
    subprocess.run(["xcrun", "simctl", "bootstatus", device, "-b"], timeout=300, check=True)
    fixture = long_words() if test == "testFocusLongWords" else saved_study(keep_place=test == "testSavedStudy")
    with fixture as (_, port, question, prompt):
        run = dict(os.environ, TEST_RUNNER_WP_STUDY_PORT=port,
                   TEST_RUNNER_WP_STUDY_QUESTION=question, TEST_RUNNER_WP_STUDY_PROMPT=prompt)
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
