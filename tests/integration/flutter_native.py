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
from kavita_contract import PASSPHRASE

NATIVE = ROOT / "apps/flutter/build/native"
APP = "com.wordperch.app"


class Device:
    def __init__(self, adb, wp, preview, *, household=False):
        self.adb = adb
        self.wp = wp
        self.app = APP + (".preview" if preview and not household else "")
        self.seen = []
        self.captures = NATIVE / ("tv-household" if household else "emulator")
        port = "tcp:" + wp.origin.split(":")[-1]
        adb("reverse", "--no-rebind", port, port)

    def shell(self, *args):
        return self.adb("shell", *map(str, args))

    def launch(self):
        self.shell("am", "force-stop", self.app)
        self.shell("am", "start", "-W", "-n", self.app + "/" + APP + ".MainActivity")

    def wait(self, label, pattern=None):
        # Flutter builds a semantics tree in response to the first request.
        deadline, shown = time.monotonic() + 30, []
        while time.monotonic() < deadline:
            try:
                if b"dumped to:" not in self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml"):
                    continue
                tree = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml"))
            except (ElementTree.ParseError, subprocess.SubprocessError):
                time.sleep(.3)
                continue
            shown = [words for node in tree.iter("node") if (words := node.get("text") or node.get("content-desc"))]
            for node in tree.iter("node"):
                for value in (node.get("text"), node.get("content-desc"), node.get("hint")):
                    # Android reads a control's hint after its name.
                    if value and (f"{value}, ".startswith(f"{label}, ") if not pattern else re.fullmatch(pattern, value)):
                        return value, node
        raise AssertionError(f"Did not reach {label}, but {shown[:30]}")

    def tap(self, label, pattern=None):
        # A menu that is still sliding in would take the tap somewhere else.
        node, before = self.wait(label, pattern)[1], None
        while node.get("bounds") != before:
            before = node.get("bounds")
            node = self.wait(label, pattern)[1]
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

    def sign_in(self):
        self.tap("Username")
        time.sleep(.6)
        self.shell("input", "text", "reader")
        self.tap("Password")
        self.enter(PASSPHRASE.replace(" ", "%s"))
        self.wait("Start reading")

    def phone(self, db, book):
        # Fresh disposable install only. Seed Reduce transparency and reading
        # settings before the first launch and check that they persist.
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
        self.tap("Server address", r"(?s).*(Server address|books\.example\.com).*")
        self.enter(self.wp.origin)
        self.sign_in()
        self.shell("am", "force-stop", self.app)
        _, reader = self.wp.sign_in()
        self.wp.request("me/preferences", session=reader, method="PUT", body={"values": {
            "notify.newBooks": "every", "notify.reminder": "21:00", "notify.quiet": "off"
        }})
        self.launch()
        self.tap("Start reading")
        self.wait("The Lantern")
        self.wait("Library")
        self.language()
        self.alerts(db, book, reader)
        self.tap("The Lantern", r"The Lantern\s[\s\S]*")
        self.tap("Details")
        self.tap("Keep on this device", r"Keep on this device[\s\S]*")
        self.wait("Available offline", r"[\s\S]*Available offline[\s\S]*")
        prefs = self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml")
        entry, = json.loads(ElementTree.fromstring(prefs).findtext("string[@name='saved.books']"))
        contents = self.shell("run-as", APP, "cat", "files/saved/book-" + entry["bookId"])
        saved = json.loads(contents)
        assert saved["texts"] and saved["editionId"] == entry["editionId"]
        self.keys("BACK")
        self.tap("Start")
        self.tap("More")
        self.tap("Ask")
        self.wait("Connect an AI account")
        self.keys("BACK")
        self.wait("Page, Reading mode")
        print("Verified the chat opens over the book and Back returns to it", flush=True)
        self.way("Listen")
        self.wait("Next sentence")
        self.wait("Play")
        self.tap("Playback speed, 1×")
        self.tap("1.5×")
        self.wait("Playback speed, 1.5×")
        self.way("Focus")
        self.wait("Play", r"350 wpm, Play")
        self.tap("Playback speed, 350 wpm")
        self.tap("Faster")
        label, _ = self.wait("a faster pace", r"(?!350)\d+ wpm, Playback speed.*")
        pace = label.split()[0]
        self.keys("BACK")
        self.wait(f"Playback speed, {pace} wpm")
        self.tap("Close book")
        prefs = ElementTree.fromstring(self.shell("run-as", APP, "cat", "shared_prefs/wordperch.xml"))
        if prefs.findtext("string[@name='a11y.solid']") != "on":
            raise AssertionError("Reduce transparency was lost")
        if prefs.findtext("string[@name='welcomed']") != "1":
            raise AssertionError("Onboarding completion was not stored")
        if not any(item.get("name", "").startswith("reader.mode.") and item.text == "focus"
                   for item in prefs.iter("string")):
            raise AssertionError("The reading mode was not stored")
        if prefs.findtext("string[@name='reader.focusWpm']") != pace:
            raise AssertionError("Focus speed was not stored")
        if prefs.findtext("string[@name='reader.focusVoice']") != "on":
            raise AssertionError("Focus read-aloud preference was lost")
        for setting, expected in (("reader.indent", "medium"), ("reader.paragraphs", "0.7"),
                                  ("reader.hyphens", "on")):
            if prefs.findtext(f"string[@name='{setting}']") != expected:
                raise AssertionError(f"{setting} changed")
        if prefs.findtext("string[@name='listen.rate']") != "1.5":
            raise AssertionError("Listen speed was not stored")
        self.launch()
        self.wait("The Lantern")
        print("Verified phone settings, saved book and reading modes", flush=True)
        self.review_offline()

    def way(self, name):
        """Read the open book another way, from the button in its lower corner."""
        self.tap("Reading mode", r"(?:Page|Listen|Focus), Reading mode")
        self.tap(name)
        self.wait(name + ", Reading mode")

    def language(self):
        self.tap("Account", r"(?:\d+ new, )?Account")
        self.tap("Settings")
        self.tap("Theme & text")
        self.tap("Language", r"Language\s+Device language")
        self.tap("Español")
        self.wait("Tema y texto")
        self.tap("Idioma", r"Idioma\s+Español")
        self.tap("Idioma del dispositivo")
        self.wait("Theme & text")
        self.keys("BACK")
        self.wait("Settings")
        print("Verified Android language preference and return to device default", flush=True)
        self.keys("BACK")
        self.wait("The Lantern")

    def alerts(self, db, book, reader):
        # Check the device opt-in without contacting a distributor.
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
        self.tap("All highlights and notes", r"(?s)All highlights and notes.*")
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

    def lit(self):
        """What the remote stands on, or nothing while the page is changing."""
        try:
            # Without this answer the file still holds an earlier page.
            if b"dumped to:" not in self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml"):
                return ""
            tree = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml"))
        except (ElementTree.ParseError, subprocess.SubprocessError):
            return ""
        nodes = [(node, node.get("text") or node.get("content-desc") or "") for node in tree.iter("node")]
        self.seen = [text for _, text in nodes if text]
        return next((text for node, text in nodes if text and node.get("focused") == "true"), "")

    def on(self, label):
        """Wait until the remote stands on label. A busy computer starts the app slowly."""
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if re.match(re.escape(label) + r"\b", self.lit()):
                return
            time.sleep(.3)
        self.capture("failure")
        raise AssertionError(f"The remote isn't on {label} but on {self.lit()!r}. On screen: {self.seen[:20]}")

    def go(self, label, key, most=8):
        """Press one key until the remote stands on label."""
        seen = []
        for _ in range(most):
            seen.append(self.lit())
            if re.match(re.escape(label) + r"\b", seen[-1]):
                return
            self.keys(key)
        raise AssertionError(f"{key} never reached {label}: {seen}")

    def choose(self, label, key, most=8):
        self.go(label, key, most)
        self.keys("DPAD_CENTER")

    def menu(self, page):
        """Back opens the menu on Home and stands on the page that is open."""
        self.keys("BACK")
        self.on("Home")
        self.choose(page, "DPAD_UP" if page == "Search" else "DPAD_DOWN")

    def home(self):
        self.launch()
        self.on("Listen")

    def paper(self):
        """The printed page, which names the book, the chapter and what is left."""
        self.wait("the printed page", r"The Lantern\n“The lantern by the quay[^\n]*\n\d+ pages? left")

    def as_page(self, reported):
        """From a paused Focus or Listen to the printed page."""
        self.keys("DPAD_DOWN")
        self.go("More", "DPAD_RIGHT")
        self.choose("Read as a page", "DPAD_DOWN")
        reported(lambda n: n["mode"] == "pages")
        self.paper()

    def sentence(self, paused, resting, reported):
        """Look one sentence ahead: Back forgets it, Select reads on from there."""
        way = paused["mode"]
        self.keys("DPAD_RIGHT")
        self.wait("Read from here")
        self.capture(way + "-ahead")
        self.keys("BACK")
        self.wait(resting)
        now = reported(lambda n: n["mode"] == way and n["playing"] is False)
        assert now["offset"] == paused["offset"], (paused, now)
        self.keys("DPAD_RIGHT", "DPAD_CENTER")
        # The image may come without a text-to-speech voice. Then Listen stops again at the new sentence.
        reported(lambda n: n["mode"] == way and n["offset"] > paused["offset"])
        if way == "focus" or reported(lambda n: n["mode"] == way)["playing"]:
            self.keys("DPAD_CENTER")
        reported(lambda n: n["mode"] == way and n["playing"] is False)
        self.wait(resting)

    def focus(self, reported):
        self.choose("Focus", "DPAD_RIGHT")
        opened = reported(lambda n: n["mode"] == "focus")
        assert opened["playing"] is False, opened
        self.wait("Listen from here")
        self.wait("Speed, 350 words a minute")
        self.capture("paused")
        self.keys("DPAD_CENTER")
        reported(lambda n: n["mode"] == "focus" and n["playing"] and n["offset"] > opened["offset"])
        self.capture("playing")
        self.keys("DPAD_CENTER")
        paused = reported(lambda n: n["mode"] == "focus" and n["playing"] is False)
        self.sentence(paused, "Listen from here", reported)
        self.as_page(reported)
        self.capture("page")
        self.go("Page", "DPAD_DOWN")  # The row hides again after some seconds, so this may have to ask twice.
        assert {"Focus", "Listen", "Contents", "Ask"} <= set(self.seen), self.seen
        self.capture("controls")
        self.keys("BACK")
        self.paper()
        print("Verified TV Focus: opens paused, play, pause, a sentence ahead and Back, and the printed page", flush=True)

    def listen(self, reported):
        # The row opens on Page, with Listen left of it.
        self.keys("DPAD_DOWN", "DPAD_LEFT", "DPAD_CENTER")
        first = reported(lambda n: n["mode"] == "listen")
        assert not first["playing"], first
        self.capture("listen")
        self.sentence(first, "Focus from here", reported)
        self.as_page(reported)
        print("Verified TV Listen: opens paused from a page, a sentence ahead and Back, and the printed page", flush=True)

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
        _, reader = wp.sign_in()
        payload = {"code": code}
        candidate, _ = wp.request("pairings/review", body=payload, session=reader)
        wp.request("pairings/" + candidate["id"] + "/approve", body=payload, session=reader, status=204)
        self.on("Listen")
        devices, _ = wp.request("devices", session=reader)
        device, = devices
        remote = "devices/" + device["id"]

        def reported(predicate):
            deadline = time.monotonic() + 22
            now = None
            while time.monotonic() < deadline:
                now, _ = wp.request(remote + "/now", session=reader)
                if now["live"] and predicate({"playing": None, "offset": 0, "mode": None, **now}):
                    return now
                time.sleep(.35)
            raise AssertionError(f"TV did not report the expected state, but {now}")

        def command(action):
            wp.request(remote + "/commands", body={"action": action}, session=reader, status=202)

        reported(lambda n: n["mode"] == "home")
        self.choose("Focus", "DPAD_RIGHT")
        reported(lambda n: n["mode"] == "focus" and n["playing"] is False)
        self.as_page(reported)
        self.keys("DPAD_RIGHT")
        turned = reported(lambda n: n["mode"] == "pages" and n["offset"] > 0)
        self.keys("BACK")
        reported(lambda n: n["mode"] == "home")
        edition, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
        location, _ = wp.request(f"editions/{edition['editionId']}/progress", session=reader)
        assert location["offset"] == turned["offset"], (location, turned)
        self.home()
        print("Verified pairing, a page turned with the remote and its saved place", flush=True)

        command("open:" + book)
        first = reported(lambda n: n["mode"] == "pages" and n["bookId"] == book)
        assert first["offset"] == location["offset"] and first.get("passage"), first
        command("next")
        later = reported(lambda n: n["mode"] == "pages" and n["offset"] > first["offset"])
        command("previous")
        reported(lambda n: n["mode"] == "pages" and n["offset"] < later["offset"])
        self.keys("BACK")
        reported(lambda n: n["mode"] == "home")
        print("Verified phone open, TV passage, next and previous, and return home", flush=True)

        self.home()
        self.menu("Library")
        self.on("Recently Added")
        self.choose("The Lantern", "DPAD_RIGHT")
        self.on("Listen")
        self.wait("Chapters")
        self.keys("BACK")
        self.on("The Lantern")
        self.keys("DPAD_CENTER")
        self.on("Listen")
        self.focus(reported)
        self.listen(reported)
        self.keys("BACK")
        self.on("Focus")
        print("Verified TV remote Library, details, cover return and reading", flush=True)

        self.home()
        self.menu("Search")
        self.on("a")
        self.go("g", "DPAD_DOWN")
        self.choose("l", "DPAD_RIGHT")
        self.wait("The Lantern")
        self.choose("The Lantern", "DPAD_RIGHT")
        self.on("Listen")
        self.keys("BACK")
        self.on("The Lantern")
        self.wait("Space")
        print("Verified remote search, ranked book, details and return to results", flush=True)

        self.home()
        self.menu("Notebook")
        self.on("The Lantern")
        self.keys("DPAD_RIGHT")
        self.on("Mara left the old iron key")
        self.keys("DPAD_CENTER")
        self.on("Open in book")
        self.keys("DPAD_CENTER")
        reported(lambda n: n["mode"] == "pages" and n["offset"] != location["offset"])
        self.keys("BACK")
        self.on("Open in book")
        self.keys("BACK")
        self.on("Mara left the old iron key")
        print("Verified TV remote opens a highlight in the book and returns to it", flush=True)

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
    # The phone check runs the debug build under the released application ID.
    return NATIVE / "emulator-release-id/reader.apk"


def run():
    parser = argparse.ArgumentParser()
    parser.add_argument("target", choices=["tv", "tv-household", "phone"])
    target = parser.parse_args().target
    tv = target != "phone"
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
        with reading_server(setup_data=lambda db, _: fixture.append(db)) as (wp, book), \
                emulator_app(directory, tv=tv, apk=apk) as adb:
            device = Device(adb, wp, tv, household=household)
            if household:
                package = device.shell("dumpsys", "package", APP)
                assert b"DEBUGGABLE" not in package and b"versionCode=" in package
                print("Verified TV release package with original ID", flush=True)
            if tv:
                device.pair(book)
            else:
                device.phone(fixture[0], book)


if __name__ == "__main__":
    run()
