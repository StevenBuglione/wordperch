"""Verify Flutter installs with disposable AVDs and local synthetic data only."""
import argparse
import base64
import json
from pathlib import Path
import re
import sqlite3
import subprocess
import tempfile
import time
from xml.etree import ElementTree

from android_emulator import ROOT, emulator_app
from flutter_android_startup import prepare
from flutter_contract import reading_server
from flutter_shipping import DEBUG, gradle, shipping

NATIVE = ROOT / "apps/flutter/build/native"
APP = "com.wordperch.app"


class Device:
    def __init__(self, adb, wp, preview, *, household=False):
        self.adb = adb
        self.wp = wp
        self.app = APP + (".preview" if preview and not household else "")
        self.captures = NATIVE / ("tv-household" if household else "emulator")
        port = "tcp:" + wp.origin.split(":")[-1]
        adb("reverse", "--no-rebind", port, port)

    def shell(self, *args):
        return self.adb("shell", *map(str, args))

    def launch(self, apk=None, rollback=False):
        self.shell("am", "force-stop", self.app)
        if apk:
            flags = ["-d"] if rollback else []
            result = self.adb("install", "--no-streaming", "-r", *flags, apk)
            if b"Success" not in result:
                raise AssertionError("In-place update failed")
        self.shell("am", "start", "-W", "-n", self.app + "/" + APP + ".MainActivity")

    def wait(self, label, pattern=None):
        # Flutter builds a semantics tree in response to the first request.
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            try:
                if b"dumped to:" not in self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml"):
                    continue
                tree = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml"))
            except (ElementTree.ParseError, subprocess.SubprocessError):
                time.sleep(.3)
                continue
            for node in tree.iter("node"):
                for value in (node.get("text"), node.get("content-desc"), node.get("hint")):
                    if value and (value == label if not pattern else re.fullmatch(pattern, value)):
                        return value, node
        raise AssertionError("Did not reach " + label)

    def tap(self, label, pattern=None):
        _, node = self.wait(label, pattern)
        x, y, right, bottom = map(int, re.findall(r"\d+", node.get("bounds")))
        center = ((x + right) // 2, (y + bottom) // 2)
        self.shell("input", "tap", *center)
        return center

    def keys(self, *buttons):
        for button in buttons:
            self.shell("input", "keyevent", button)
            time.sleep(.4)

    def enter(self, value):
        time.sleep(.6)
        self.shell("input", "text", value)
        self.keys("ENTER")

    def sign_in(self, returning=False):
        self.tap("Use an API key instead")
        self.tap("Paste your Kavita API key")
        self.enter("synthetic-reader")
        if returning:
            self.wait("The Lantern")
            self.wait("Start Focus")
        else:
            self.wait("Start reading")

    def upgrade(self, db, book, original, flutter):
        # Fresh disposable install only. The default Kotlin glass shader
        # crashes the host SwiftShader process on API 36 during rollback.
        # Exercise the existing Reduce transparency setting across both apps.
        preset = (b'<map><string name="a11y.solid">on</string>'
                  b'<string name="reader.focusVoice">on</string>'
                  b'<string name="reader.indent">medium</string>'
                  b'<string name="reader.hyphens">on</string>'
                  b'<string name="reader.paragraphs">0.7</string>'
                  b'<string name="alerts.device">on</string><string name="alerts.seen">1</string></map>')
        self.shell("run-as", self.app, "mkdir", "-p", "shared_prefs")
        self.shell("run-as", self.app, "sh", "-c",
                   "'test ! -e shared_prefs/wordperch.xml && echo " + base64.b64encode(preset).decode() +
                   " | base64 -d > shared_prefs/wordperch.xml'")
        self.launch()
        self.tap("books.example.com")
        self.enter(self.wp.origin)
        self.sign_in()
        self.shell("am", "force-stop", self.app)
        _, reader = self.wp.request("auth/kavita", body={"key": "synthetic-reader"})
        self.wp.request("me/preferences", session=reader, method="PUT", body={"values": {
            "notify.newBooks": "every", "notify.reminder": "21:00", "notify.quiet": "off"
        }})
        for step in ("upgrade", "repeat after rollback"):
            self.launch(flutter)
            if step == "upgrade":
                self.tap("Start reading")
            self.wait("The Lantern")
            self.wait("Library")
            if step == "upgrade":
                self.accounts()
                self.alerts(db, book, reader)
            prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            if ElementTree.fromstring(prefs).findtext("string[@name='session.cookies']") != "[]":
                raise AssertionError("Expected the old cookie jar to be empty")
            self.tap("The Lantern")
            self.tap("Details")
            if step == "upgrade":
                self.tap("Keep on this device", r"Keep on this device[\s\S]*")
            self.wait("Available offline", r"[\s\S]*Available offline[\s\S]*")
            prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            entry, = json.loads(ElementTree.fromstring(prefs).findtext("string[@name='saved.books']"))
            contents = self.shell("run-as", APP, "cat", "files/saved/book-" + entry["bookId"])
            saved = json.loads(contents)
            assert saved["texts"] and saved["editionId"] == entry["editionId"]
            self.tap("Chapters", r"Chapters(?:\s+1)?")
            self.tap("Start")
            if step == "upgrade":
                self.tap("Reading mode")
                self.tap("Ask")
                self.tap("Minimize")
                self.tap("Open")
                self.tap("Open full screen")
                self.keys("BACK")
                self.wait("Reading mode")
                print("Verified in-book Ask, minimize, expand and Back", flush=True)
                self.tap("Reading mode")
            else:
                # Kotlin reopened this book in Focus. The shared switch is
                # already on screen and the saved speed must still be there.
                self.wait("Play")
                self.wait("400 wpm", r"(?:Playback speed,?\s+)?400 wpm(?:,?\s+Playback speed)?")
            self.tap("Listen")
            self.wait("Next sentence")
            self.wait("Play")
            if step == "upgrade":
                self.tap("1.0×")
                self.tap("1.5×")
            self.wait("1.5×")
            self.tap("Voice")
            self.wait("Device default")
            self.keys("BACK")
            self.tap("Reading mode")
            self.tap("Focus")
            self.wait("Play")
            self.tap("More")
            self.wait("Read aloud, On")
            self.keys("BACK")
            self.wait("Play")
            if step == "upgrade":
                self.tap("350 wpm", r"(?:Playback speed,?\s+)?350 wpm(?:,?\s+Playback speed)?")
            self.wait("400 wpm", r"(?:Playback speed,?\s+)?400 wpm(?:,?\s+Playback speed)?")
            self.tap("Close book")
            prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            if ElementTree.fromstring(prefs).findtext("string[@name='a11y.solid']") != "on":
                raise AssertionError("Reduce transparency was lost during upgrade")
            if ElementTree.fromstring(prefs).findtext("string[@name='welcomed']") != "1":
                raise AssertionError("Onboarding completion was not stored for rollback")
            if not any(item.get("name", "").startswith("reader.mode.") and item.text == "focus"
                       for item in ElementTree.fromstring(prefs).iter("string")):
                raise AssertionError("The reading mode did not survive")
            if ElementTree.fromstring(prefs).findtext("string[@name='reader.focusWpm']") != "400":
                raise AssertionError("Focus speed was not stored for rollback")
            if ElementTree.fromstring(prefs).findtext("string[@name='reader.focusVoice']") != "on":
                raise AssertionError("Focus read-aloud preference was lost")
            for setting, expected in (("reader.indent", "medium"), ("reader.paragraphs", "0.7"),
                                      ("reader.hyphens", "on")):
                if ElementTree.fromstring(prefs).findtext(f"string[@name='{setting}']") != expected:
                    raise AssertionError(f"{setting} changed across {step}")
            if ElementTree.fromstring(prefs).findtext("string[@name='listen.rate']") != "1.5":
                raise AssertionError("Listen speed was not stored for rollback")
            self.launch()
            self.wait("The Lantern")
            print("Verified " + step, flush=True)
            if step == "upgrade":
                self.launch(original, rollback=True)
                self.sign_in(returning=True)

        self.review_offline()

    def accounts(self):
        # Only inspect empty preview slots. Never start a real sign-in.
        self.tap("Account")
        self.tap("Settings")
        self.tap("Personalize", r"Personalize[\s\S]*")
        self.tap("Language", r"Language\s+Device language")
        self.tap("Español")
        self.wait("Personalizar")
        self.tap("Idioma", r"Idioma\s+Español")
        self.tap("Idioma del dispositivo")
        self.wait("Personalize")
        self.keys("BACK")
        self.wait("Settings")
        print("Verified Android language preference and return to device default", flush=True)
        self.tap("Intelligence", r"Intelligence[\s\S]*Models and privacy")
        self.tap("ChatGPT", r"ChatGPT\s+On this device · Sign in")
        self.wait("Continue with ChatGPT")
        self.tap("Account 1 · Switch or add")
        self.tap("Account 2", r"Account 2\s+Sign in")
        self.wait("Account 2 · Switch or add")
        self.keys("BACK")
        self.wait("OpenRouter", r"OpenRouter\s+On this device · Sign in")
        self.keys("BACK", "BACK")
        self.wait("The Lantern")
        print("Verified Android debug-only account slots and return without sign-in", flush=True)

    def alerts(self, db, book, reader):
        # Check the old device opt-in without contacting a distributor.
        self.shell("pm", "grant", APP, "android.permission.POST_NOTIFICATIONS")
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            if ElementTree.fromstring(prefs).findtext("string[@name='push.state']") == "background":
                break
            time.sleep(.25)
        else:
            raise AssertionError("Expected background delivery without a distributor")
        assert b"com.wordperch.app.READING_REMINDER" in self.shell("dumpsys", "alarm")
        self.keys("HOME")
        time.sleep(2)
        # This fixture's original added date ages out of the 30-day Inbox.
        # Give only its synthetic book a fresh date after the fixture signs in.
        with sqlite3.connect(db) as connection:
            connection.execute("UPDATE catalog_book SET added_at=strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE book_id=?", (book,))
        items = self.wp.request("me/inbox", session=reader)[0]["items"]
        latest = max(n["at"] for n in items if n["unread"] and n["kind"] in ("book", "books"))
        assert int(ElementTree.fromstring(prefs).findtext("string[@name='alerts.seen']")) < latest
        assert b"Running job" in self.shell("cmd", "jobscheduler", "run", "-f", APP, "4701")
        deadline = time.monotonic() + 24
        while time.monotonic() < deadline:
            prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            if int(ElementTree.fromstring(prefs).findtext("string[@name='alerts.seen']")) >= latest:
                break
            time.sleep(.4)
        else:
            raise AssertionError("The scheduled check did not consume the synthetic Inbox item")
        assert b"channel=news" in self.shell("dumpsys", "notification")

        self.shell("am", "start", "-W", "-n", APP + "/.MainActivity", "--es", "wp.open", "inbox")
        self.wait("Inbox")
        self.keys("BACK")
        self.wait("The Lantern")
        print("Verified reminder, background Inbox delivery and notification intent", flush=True)

    def review_offline(self):
        def grade():
            data = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
            root = ElementTree.fromstring(data)
            who = root.findtext("string[@name='notes.lastReader']") or ""
            if not who.startswith(self.wp.origin + ".reader."):
                raise AssertionError("Wrong offline account")
            return root.findtext("string[@name='cards.waiting." + who + "']")

        self.tap("Notebook")
        self.tap("Notebook tools")
        self.tap("Review cards")
        self.tap("Show answer")
        label, _ = self.wait("Recall grade", r"Got it.*")
        with self.wp.interrupt():
            self.tap(label)
            self.wait("Pending grade", r"(?s).*Saved on this device.*Waiting to sync.*")
            saved, = json.loads(grade())
            if set(saved) != {"reviewId", "revision", "recalled", "operationId"}:
                raise AssertionError("Unexpected data in an offline grade")
            self.shell("am", "force-stop", APP)
        self.launch()
        self.wait("The Lantern")
        for _ in range(20):
            if grade() is None:
                print("Verified interrupted Android grade and replay", flush=True)
                return
            time.sleep(.5)
        raise AssertionError("Review stayed queued after restart")

    def capture(self, name):
        self.captures.mkdir(parents=True, exist_ok=True)
        path = self.captures / ("focus-" + name + ".png")
        path.write_bytes(self.adb("exec-out", "screencap", "-p"))

    def listen(self, reported):
        self.keys("DPAD_DOWN", "DPAD_LEFT", "DPAD_LEFT", "DPAD_CENTER")
        self.wait("Play")
        first = reported(lambda n: n.get("mode") == "listen" and not n.get("playing"))
        self.capture("listen")
        self.keys("DPAD_DOWN", "DPAD_RIGHT")
        self.wait("Reading position", r"(?s).*Reading position.*")
        self.capture("listen-seek")
        self.keys("BACK")
        self.wait("Play")
        # Move one sentence from the original word, with no dependency on
        # whether the system image comes with a text-to-speech voice.
        self.keys("DPAD_RIGHT", "DPAD_CENTER")
        reported(lambda n: n.get("mode") == "listen" and not n.get("playing")
                 and n.get("offset", 0) > first["offset"])
        self.keys("DPAD_RIGHT", "DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Sleep timer", r"(?s).*Sleep timer.*")
        self.capture("listen-more")
        self.keys("BACK", "DPAD_DOWN", "DPAD_DOWN", "DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        reported(lambda n: n.get("mode") == "pages")
        print("Verified TV Listen starts paused, seek Back, sentence, menu and Page", flush=True)

    def focus(self, reported):
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        self.capture("page")
        self.keys("DPAD_DOWN")
        self.wait("Contents")
        self.capture("controls")
        self.keys("BACK")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        self.keys("DPAD_CENTER")
        self.wait("Contents")
        self.keys("DPAD_LEFT", "DPAD_LEFT", "DPAD_LEFT", "DPAD_CENTER")
        self.wait("Play")
        self.wait("Reading position", r"(?s).*Reading position.*")
        reported(lambda n: n.get("mode") == "focus" and not n.get("playing"))

        self.capture("paused")
        self.keys("DPAD_CENTER")
        reported(lambda n: n.get("mode") == "focus" and n.get("playing"))
        self.capture("playing")
        self.keys("DPAD_DOWN")
        self.wait("Play")

        def position():
            value, item = self.wait("Reading position", r"(?s).*Reading position.*")
            match = re.search(r"(\d+)%", item.get("text") or value)
            if not match:
                raise AssertionError("Missing chapter percent on TV position")
            return int(match.group(1))

        paused = position()
        self.keys("DPAD_DOWN", "DPAD_RIGHT")
        self.capture("seek")
        pending = position()
        self.keys("BACK")
        self.capture("returned")
        self.wait("Play")
        restored = position()
        if pending - paused not in (2, 3) or restored != paused:
            raise AssertionError(("TV seek preview or cancellation", paused, pending, restored))
        self.keys("DPAD_RIGHT", "DPAD_RIGHT", "DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Speed, 350 wpm")
        self.capture("more")
        self.keys("BACK", "DPAD_DOWN", "DPAD_DOWN", "DPAD_RIGHT", "DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        reported(lambda n: n.get("mode") == "pages")
        print("Verified TV Focus playback, remote seek cancellation, menu and page return", flush=True)

    def pair(self, book):
        self.launch()
        self.wait("Connect to your server")
        # The remote can traverse a field without activating the IME.
        self.keys("DPAD_DOWN", "DPAD_CENTER")
        # The first cold boot can take a moment to attach the IME.
        for _ in range(20):
            if b"mInputShown=true" in self.shell("dumpsys", "input_method"):
                break
            time.sleep(.2)
        self.shell("input", "text", self.wp.origin)
        self.wait(self.wp.origin)
        self.keys("ENTER")
        code, _ = self.wait("pairing code", "[A-Z0-9]{8}")
        wp = self.wp
        _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        payload = {"code": code}
        candidate, _ = wp.request("pairings/review", body=payload, session=reader)
        wp.request("pairings/" + candidate["id"] + "/approve", body=payload, session=reader, status=204)
        self.wait("Start reading")
        self.keys("DPAD_DOWN", "DPAD_CENTER")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        self.keys("DPAD_RIGHT")
        time.sleep(.6)
        self.keys("BACK")
        self.wait("Continue reading")
        edition, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
        location, _ = wp.request(f"editions/{edition['editionId']}/progress", session=reader)
        if location["offset"] <= 0:
            raise AssertionError("The remote did not advance the saved checkpoint")
        self.launch()
        self.wait("Continue reading")
        devices, _ = wp.request("devices", session=reader)
        device, = devices
        remote = "devices/" + device["id"]

        def reported(predicate):
            deadline = time.monotonic() + 22
            while time.monotonic() < deadline:
                now, _ = wp.request(remote + "/now", session=reader)
                if now["live"] and predicate(now):
                    return now
                time.sleep(.35)
            raise AssertionError("TV did not report the expected state")

        def command(action):
            wp.request(remote + "/commands", body={"action": action}, session=reader, status=202)

        reported(lambda n: n.get("mode") == "home")
        command("open:" + book)
        first = reported(lambda n: n.get("mode") == "pages" and n["bookId"] == book)
        assert first["offset"] == location["offset"] and first.get("passage")
        command("next")
        later = reported(lambda n: n.get("mode") == "pages" and n["offset"] > first["offset"])
        command("previous")
        reported(lambda n: n.get("mode") == "pages" and n["offset"] < later["offset"])
        self.keys("BACK")
        reported(lambda n: n.get("mode") == "home")
        print("Verified phone open, TV passage, next and previous, and return home", flush=True)
        # The filter strip is between main navigation and the first cover.
        # Return to the grid from Details without losing the selected book.
        self.launch()
        self.wait("Continue reading")
        self.keys("DPAD_RIGHT", "DPAD_CENTER")
        self.wait("The Lantern")
        self.keys("DPAD_DOWN", "DPAD_DOWN", "DPAD_CENTER")
        self.wait("Book actions")
        self.wait("Listen")
        self.keys("BACK")
        self.wait("The Lantern")
        self.keys("DPAD_CENTER")
        self.wait("Book actions")
        self.keys("DPAD_CENTER")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        self.focus(reported)
        self.listen(reported)
        self.keys("BACK")
        self.wait("Book actions")
        print("Verified TV remote Library, details, cover return and reading", flush=True)
        self.launch()
        self.wait("Continue reading")
        self.keys("DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Search")
        self.keys("DPAD_DOWN", "DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Space")
        # From a, select l on the second row, then move right to the first result.
        self.keys(*(["DPAD_RIGHT"] * 5), "DPAD_DOWN", "DPAD_CENTER")
        self.wait("The Lantern")
        self.keys("DPAD_RIGHT", "DPAD_CENTER")
        self.wait("Book actions")
        self.keys("BACK")
        self.wait("Space")
        self.wait("The Lantern")
        print("Verified remote search, ranked book, details and return to results", flush=True)
        # A fresh launch starts on Home. Follow only the remote, never tap
        # a coordinate, to open the fixture highlight and return to Notes.
        self.launch()
        self.wait("Continue reading")
        # Library, Series, Authors, Chats, Notebook.
        self.keys(*(["DPAD_RIGHT"] * 5), "DPAD_CENTER")
        self.wait("Notebook tools")
        self.keys("DPAD_DOWN", "DPAD_CENTER")
        self.wait("Any time")
        self.wait("first highlight", r"(?s)The Lantern.*Jory.*")
        self.keys("DPAD_CENTER")
        self.wait("Select for controls", r"(?s).*Select for controls.*")
        self.keys("BACK")
        self.wait("Any time")
        self.keys("BACK")
        self.wait("Notebook tools")
        print("Verified TV remote opens a highlight and returns to Highlights and Notes", flush=True)
        wp.request(remote, method="DELETE", session=reader, status=204)
        self.launch()
        self.wait("Scan to sign in")
        print("Verified pairing, remote reading, restore and revocation", flush=True)


def signed_fixture(directory, target):
    if target == "tv":
        return NATIVE / "emulator/reader.apk"
    if target == "tv-household":
        prepare(directory, {"household": NATIVE / "tv-household/reader.apk"})
        return directory / "household.apk"
    # Both debug packages must have the same signer even if they were built
    # on different machines. Use a temporary identity for both installations.
    kotlin = shipping(directory)
    gradle(kotlin, ":apps:android:assembleDebug")
    prepare(directory, {"original": kotlin / DEBUG, "upgrade": NATIVE / "emulator-upgrade/reader.apk"})
    return directory / "original.apk"


def run():
    parser = argparse.ArgumentParser()
    parser.add_argument("target", choices=["tv", "tv-household", "upgrade"])
    target = parser.parse_args().target
    tv = target != "upgrade"
    household = target == "tv-household"
    if not tv:
        with tempfile.TemporaryDirectory() as out:
            source = ROOT / "apps/flutter/android/app/src/main/java/com/wordperch/app/PushKeys.java"
            vector = Path(__file__).with_name("FlutterPushKeys.java")
            subprocess.run(["javac", "-d", out, source, vector], check=True)
            subprocess.run(["java", "-cp", out, "com.wordperch.app.FlutterPushKeys"], check=True)
    fixture = []
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        apk = signed_fixture(directory, target)
        with reading_server(flutter=True, setup_data=lambda db, _: fixture.append(db)) as (wp, book), \
                emulator_app(directory, tv=tv, apk=apk) as adb:
            device = Device(adb, wp, tv, household=household)
            if household:
                package = device.shell("dumpsys", "package", APP)
                assert b"DEBUGGABLE" not in package and b"versionCode=" in package
                print("Verified TV release package with original ID", flush=True)
            if tv:
                device.pair(book)
            else:
                device.upgrade(fixture[0], book, apk, directory / "upgrade.apk")


if __name__ == "__main__":
    run()
