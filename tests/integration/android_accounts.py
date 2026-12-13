"""Run the account recovery checks in fresh Android processes on one disposable phone."""
import argparse
from pathlib import Path
import re
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_emulator import ROOT, emulator_app

TEST = ROOT / "apps/android/build/outputs/apk/androidTest/debug/android-debug-androidTest.apk"


def check_departure(adb, screens):
    """Test sign-out with only synthetic reminders in the debug app's device vault."""
    import intelligence_demo as demo
    from tv_study import CHAPTER, seed

    def shell(*args):
        return adb("shell", *args)

    def find(label):
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if b"dumped to:" not in shell("uiautomator", "dump", "/data/local/tmp/departure.xml"):
                continue
            root = ElementTree.fromstring(adb("exec-out", "cat", "/data/local/tmp/departure.xml"))
            for node in root.iter("node"):
                if node.get("package") == "com.wordperch.app" and label in (
                        node.get("text"), node.get("content-desc"), node.get("class")):
                    return node
        raise AssertionError("Missing control: " + label)

    def tap(label):
        left, top, right, bottom = map(int, re.findall(r"\d+", find(label).get("bounds")))
        shell("input", "tap", str((left + right) // 2), str((top + bottom) // 2))
        time.sleep(.5)

    def enter(value):
        tap("android.widget.EditText")
        shell("input", "text", value)
        if b"mInputShown=true" in shell("dumpsys", "input_method"):
            shell("input", "keyevent", "KEYCODE_BACK")

    def capture(name, label):
        find(label)
        (screens / (name + ".png")).write_bytes(adb("exec-out", "screencap", "-p"))

    with demo.fixture_server(compare=True) as (folder, books, server, _, env, wp):
        books.epub = demo.sample_publication(CHAPTER)
        books.inferences = []
        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        code = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=code, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book, _ = seed(folder / "db", wp, reader)
            notes = wp.request("notebook", session=reader)[0]["notes"]
            profile = wp.request("me", session=reader)[0]["id"]
            port = env["WORDPERCH_PORT"]
            result = shell("am", "instrument", "-w", "-e", "phase", "departure", "-e", "port", port,
                           "-e", "reader", profile, "com.wordperch.app.test/wordperch.connector.AccountRecoveryCheck")
            assert b"INSTRUMENTATION_RESULT: recovery=passed" in result
            adb("reverse", "--no-rebind", "tcp:" + port, "tcp:" + port)
            shell("wm", "size", "900x1956")
            shell("wm", "density", "360")
            shell("am", "start", "-W", "-n", "com.wordperch.app/.MainActivity")
            enter(wp.origin)
            tap("Continue")
            tap("Use an API key instead")
            enter("synthetic-reader")
            for label in ("Sign in", "Page", "Start reading", "Saved explanation", "Explain", "Sources only"):
                tap(label)
            capture("explain-settings", "Back to explanation")
            # Account 2 has an unresolved local reminder. Account 3 is empty.
            # Opening either view must never start login or dismiss the reminder.
            tap("ChatGPT")
            capture("account-reminder", "How to disconnect")
            tap("Account 2 · Switch or add")
            tap("Account 3")
            capture("account-third", "Account 3 · Switch or add")
            # Simulate a device opening to tablet width and folding back without
            # restarting the activity, selecting a new account or leaving Explain.
            shell("wm", "size", "1944x2592")
            time.sleep(2)
            capture("account-tablet", "Account 3 · Switch or add")
            find("Your Kavita account")
            tap("Account 3 · Switch or add")
            capture("account-choices-tablet", "Review access")
            shell("wm", "size", "900x1956")
            time.sleep(2)
            capture("account-folded", "Review access")
            tap("Account 2")
            find("How to disconnect")
            shell("input", "keyevent", "KEYCODE_BACK")
            find("Back to explanation")
            private = "Keep this book private"
            available = "Turn on to block personal AI for this book across your devices."
            find(available)
            tap(private)
            capture("private", "Only sources and models on this server are available for this book on your profile.")
            tap(private)
            capture("private-confirm", "Use usual settings")
            tap("Cancel")
            policy = wp.request(f"me/intelligence?book={book}", session=reader)[0]
            assert policy["bookPrivate"] and policy["bookRevision"] == 1
            tap(private)
            tap("Use usual settings")
            find(available)
            policy = wp.request(f"me/intelligence?book={book}", session=reader)[0]
            assert not policy.get("bookPrivate") and policy["bookRevision"] == 2
            shell("input", "keyevent", "KEYCODE_BACK")
            capture("explain-return", "Sources only")
            tap("People")
            tap("Jory")
            capture("people", "Read passage")
            tap("Read passage")
            find("At dusk the wind swung around and the rain stopped.")
            shell("input", "keyevent", "KEYCODE_BACK")
            find("Jory")
            time.sleep(.8)
            capture("people-return", "Read passage")
            assert wp.request("notebook", session=reader)[0]["notes"] == notes and not books.inferences
            tap("Back to notes")
            tap("Home")
            for label in ("Settings", "Account, sign out, delete profile", "Sign out"):
                tap(label)
            capture("review", "Before you sign out")
            tap("ChatGPT · Account 2")
            capture("chat", "How to disconnect")
            shell("input", "keyevent", "KEYCODE_BACK")
            tap("OpenRouter")
            capture("key", "Manage keys")
            tap("Back to accounts")
            tap("Cancel")
            tap("Delete my profile")
            capture("delete-review", "Review deletion")
            tap("Review deletion")
            capture("delete-confirm", "Delete your profile?")
            tap("Cancel")
            tap("Sign out")
            find("Review keys")
            shell("settings", "put", "system", "accelerometer_rotation", "0")
            shell("settings", "put", "system", "user_rotation", "1")
            time.sleep(2)
            capture("review-wide", "Review access")
            tap("Sign out of WordPerch")
            find("Sign in to your library")
            assert wp.request("me/intelligence/usage", session=reader)[0] == []
            print("Passed account review, cancellation, rotation and sign-out")
        finally:
            demo.stop(process)


def main(screens=None):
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
        if screens:
            screens.mkdir(mode=0o700, parents=True, exist_ok=True)
            check_departure(adb, screens)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda number, _: sys.exit(128 + number))
    parser = argparse.ArgumentParser()
    parser.add_argument("--screens", type=Path, help="Also exercise account review in the app with a disposable server")
    main(parser.parse_args().screens)
