"""The app lock on an Android phone with a fingerprint: what opens it, what stays behind it and what goes on (#321).

    tools/dev/lock emulator-phone -- python3 tests/integration/flutter_app_lock.py

It needs `tools/dev/flutter-native emulator-profile`, ffmpeg and a Rust server (tests/integration/servers.py). The phone is
a disposable emulator. Its sensor is touched through its own console, so this shows how the app answers Android, not how a
sensor recognises a person. An iPhone's Face ID isn't part of it.
"""
from contextlib import contextmanager
from pathlib import Path
import re
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from android_emulator import emulator_app  # noqa: E402
from flutter_folder_library import FIXTURE, reader  # noqa: E402
from flutter_independent_accounts import standalone  # noqa: E402

APK = ROOT / "apps/flutter/build/native/emulator-profile/reader.apk"
APP = "com.wordperch.app.preview"
ACTIVITY = APP + "/com.wordperch.app.MainActivity"
BOOK, OTHER = "The Tide Clock", "The Glass Harbor"
CODE = "246810"
PROMPT = "Open WordPerch"
MINE, STRANGER = 1, 2


def console(port, *words):
    """One command on the emulator's own console, with the key it names itself."""
    with socket.create_connection(("127.0.0.1", port), 5) as line:
        line.settimeout(20)
        talk = line.makefile("rwb")

        def answer():
            said = []
            while (told := talk.readline().decode().strip()) != "OK":
                assert told and not told.startswith("KO"), told or "the console closed"
                said.append(told)
            return said

        def ask(command):
            talk.write((command + "\n").encode())
            talk.flush()
            return answer()

        if key := next((told.strip("'") for told in answer() if told.startswith("'")), None):
            ask("auth " + Path(key).read_text().strip())
        return ask(" ".join(map(str, words)))


class Phone:
    """`adb` runs one command and gives its output as bytes. `console` runs one on the emulator."""

    def __init__(self, adb, console):
        self.adb, self.console = adb, console

    def shell(self, *words):
        return self.adb("shell", *words).decode(errors="replace")

    def nodes(self):
        try:
            # When Android can't read the screen it says so and leaves the previous page's file in place.
            if "dumped to:" not in self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml"):
                return []
            return list(ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml")).iter("node"))
        except (ElementTree.ParseError, subprocess.SubprocessError):
            return []

    @staticmethod
    def words(node):
        return [node.get(name) for name in ("text", "content-desc", "hint") if node.get(name)]

    def labels(self):
        return [word for node in self.nodes() for word in self.words(node)]

    def find(self, pattern, seconds=30, last=False):
        end, seen = time.monotonic() + seconds, []
        while time.monotonic() < end:
            nodes = self.nodes()
            seen = [word for node in nodes for word in self.words(node)] or seen
            for node in reversed(nodes) if last else nodes:
                if any(re.fullmatch(pattern, word, re.S) for word in self.words(node)):
                    return node
            time.sleep(.3)
        raise AssertionError((pattern, seen[:30]))

    def tap(self, pattern, seconds=30, last=False):
        left, top, right, bottom = map(int, re.findall(r"\d+", self.find(pattern, seconds, last).get("bounds")))
        self.shell("input", "tap", str((left + right) // 2), str((top + bottom) // 2))

    def types(self, words):
        self.shell("input", "text", words.replace(" ", "%s"))

    def keys(self, *names):
        for name in names:
            self.shell("input", "keyevent", name)
            time.sleep(.5)

    def finger(self, which):
        self.console("finger", "touch", which)
        time.sleep(.4)
        self.console("finger", "remove")

    def gets_a_fingerprint(self):
        self.shell("locksettings", "set-pin", "1234")
        self.shell("am", "start", "-a", "android.settings.FINGERPRINT_ENROLL")
        self.find("(?i).*re-enter your pin.*")
        self.types("1234")
        self.keys("ENTER")
        self.tap("MORE")
        self.tap("I AGREE")
        self.find("Touch the sensor")
        for _ in range(20):
            self.finger(MINE)
            time.sleep(.5)
            if "Fingerprint added" in self.labels():
                return self.keys("HOME")
        raise AssertionError(self.labels()[:20])


class Reader:
    """The app on that phone, with one signed-in reader."""

    LOCKED = {PROMPT, "WordPerch", "WordPerch is locked", "Unlock with fingerprint", "Use password", "Cancel", "App logo",
              "Fingerprint sensor", "Touch the fingerprint sensor", "Not recognized", "Authenticating…"}

    def __init__(self, phone):
        self.phone = phone

    def starts(self, *extra):
        self.phone.shell("am", "force-stop", APP)
        self.opens(*extra)

    def opens(self, *extra):
        self.phone.shell("am", "start", "-W", "-n", ACTIVITY, *extra)

    def leaves(self):
        self.phone.keys("HOME")
        time.sleep(1)

    def asked(self):
        """How often Android has shown a fingerprint question for anyone since the log was cleared."""
        said = self.phone.adb("logcat", "-d", "-s", "BiometricService:D").decode(errors="replace")
        return said.count("Creating authSession with authRequest")

    def asks_once(self, begun):
        self.phone.find("Touch the fingerprint sensor")
        time.sleep(6)
        assert self.asked() == begun + 1, self.asked() - begun

    def is_closed(self):
        """Nothing readable but the lock and Android's question."""
        said = {word for word in self.phone.labels()}
        assert said and said <= self.LOCKED, said - self.LOCKED

    def is_open(self):
        self.phone.find("Search")

    def signs_in(self, origin, name, password):
        port = "tcp:" + origin.rsplit(":", 1)[1]
        self.phone.adb("reverse", port, port)
        self.starts()
        for field, words in (("Server address", origin), ("Username", name), ("Password", password)):
            self.phone.tap(field)
            time.sleep(.8)
            self.phone.types(words)
            if field != "Username":
                self.phone.keys("ENTER")
        self.phone.tap("Start reading")
        self.is_open()

    def lock_page(self):
        self.phone.tap("Account")
        self.phone.tap("Account\nAlex")
        self.phone.tap("App lock\n.*")
        self.phone.find("Ask for a password when WordPerch opens.*")

    def switches(self, name):
        """A switch comes after a heading that may have the same name."""
        self.phone.find(name)
        self.phone.tap(name, last=True)

    def types_code(self):
        self.phone.tap("Use password")
        self.phone.find("Enter your password")
        self.phone.types(CODE)

    def sound(self, state, seconds=30):
        """Waits until Android's media controls say PLAYING or PAUSED. Gives the place they were told then."""
        end = time.monotonic() + seconds
        while not (found := re.search(rf"state={state}\(\d\), position=(\d+)", self.phone.shell("dumpsys", "media_session"))):
            assert time.monotonic() < end, (state, self.phone.labels()[:30])
            time.sleep(1)
        return int(found[1])


def rows(phone):
    """What Android draws, as rows of pixels of four bytes."""
    picture = phone.adb("exec-out", "screencap")
    width, height = (int.from_bytes(picture[at:at + 4], "little") for at in (0, 4))
    pixels = picture[len(picture) - width * height * 4:]
    return [pixels[y * width * 4:(y + 1) * width * 4] for y in range(height)]


def shows_nothing_in_the_switcher(phone):
    """The middle of the app's card is a single colour."""
    phone.keys("APP_SWITCH")
    time.sleep(2)
    drawn = rows(phone)
    tall, wide = len(drawn), len(drawn[0]) // 4
    middle = {row[x * 4:x * 4 + 3] for row in drawn[tall * 3 // 10:tall * 7 // 10:5] for x in range(wide * 3 // 10, wide * 7 // 10, 5)}
    assert len(middle) == 1, f"{len(middle)} colours"


def check(phone, origin, password):
    app = Reader(phone)
    say = lambda words: print("lock:", words, flush=True)
    app.signs_in(origin, "Alex", password)
    app.lock_page()
    app.switches("App lock")
    phone.find("Choose a password")
    phone.types(CODE)
    phone.find("Type it again")
    phone.types(CODE)
    phone.find("Always ask")
    assert "Unlock with fingerprint" not in phone.labels()
    say("a phone without a fingerprint isn't offered one")

    phone.gets_a_fingerprint()
    phone.adb("logcat", "-c")
    app.starts()
    phone.find("Enter your password")
    phone.types(CODE)
    app.is_open()
    assert app.asked() == 0
    app.lock_page()
    app.switches("Unlock with fingerprint")
    if "Touch the fingerprint sensor" not in phone.labels():
        phone.find("Enter your password|Touch the fingerprint sensor")
        if "Enter your password" in phone.labels():
            phone.types(CODE)
    phone.find("Touch the fingerprint sensor")
    phone.finger(MINE)
    phone.find("Always ask")
    app.switches("Always ask")
    phone.find("WordPerch locks every time you leave it.")
    say("with one set up it can be turned on, after the password and a touch")

    begun = app.asked()
    app.starts()
    app.asks_once(begun)
    phone.finger(STRANGER)
    time.sleep(1)
    app.is_closed()
    phone.finger(MINE)
    app.is_open()
    say("a new start asks once. Another finger is refused and the right one opens the app")

    app.leaves()
    begun = app.asked()
    app.opens()
    app.asks_once(begun)
    phone.tap("Cancel", last=True)
    phone.find("WordPerch is locked")
    time.sleep(6)
    app.is_closed()
    assert app.asked() == begun + 1
    app.types_code()
    app.is_open()
    say("after a refusal nothing asks again, and the password opens the app")

    for cold in (False, True):
        app.leaves()
        begun = app.asked()
        (app.starts if cold else app.opens)("-f", "0x30000000", "--es", "wp.open", "inbox")
        app.asks_once(begun)
        app.is_closed()
        phone.tap("Cancel", last=True)
        phone.find("WordPerch is locked")
        app.is_closed()
        phone.tap("Unlock with fingerprint")
        phone.find("Touch the fingerprint sensor")
        phone.finger(MINE)
        phone.find("Inbox")
        phone.keys("BACK")
    say("a notification waits behind the lock and opens the Inbox after it, warm and cold")

    app.is_open()
    shows_nothing_in_the_switcher(phone)
    phone.keys("HOME")
    say("the app switcher shows a plain cover")

    app.opens()
    phone.find("Touch the fingerprint sensor")
    phone.finger(MINE)
    phone.tap(f".*{BOOK}.*")
    phone.tap("(Listen|Resume).*")
    app.sound("PLAYING")
    app.leaves()
    begun = app.asked()
    app.opens()
    app.asks_once(begun)
    app.is_closed()
    before = app.sound("PLAYING")
    time.sleep(10)
    phone.keys("MEDIA_PAUSE")
    heard = app.sound("PAUSED") - before
    assert heard > 8000, heard
    phone.keys("MEDIA_PLAY")
    app.sound("PLAYING")
    app.is_closed()
    say(f"a recording went on for {heard // 1000} s while the app was locked, and a headset's buttons still work")

    for moment in ("while it asks", "after a refusal"):
        if moment == "after a refusal":
            phone.tap("Cancel", last=True)
            phone.find("WordPerch is locked")
        begun = app.asked()
        app.is_closed()
        phone.console("gsm", "call", "5550100")
        time.sleep(3)
        phone.keys("CALL")
        time.sleep(2)
        assert "state=ACTIVE" in phone.shell("dumpsys", "telecom"), "the call wasn't answered"
        phone.shell("am", "start", "-W", "-a", "android.intent.action.DIAL")
        time.sleep(2)
        front = phone.shell("dumpsys", "activity", "activities").split("topResumedActivity", 1)[1].splitlines()[0]
        assert "dialer" in front, front
        phone.console("gsm", "cancel", "5550100")
        time.sleep(4)
        app.opens()
        time.sleep(8)
        asked = app.asked() - begun
        app.is_closed()
        assert asked <= 1, asked
        say(f"a call {moment}: it asked {'once more' if asked else 'no more'}, and the app stayed closed")


@contextmanager
def library():
    """A server with one reader, a short book and a recording of half an hour."""
    password = "Reading from the northern shore."
    with standalone() as (wp, invitation, owner, state):
        reader(wp, "Alex", invitation)
        made, _ = wp.request("admin/libraries", session=owner, status=201,
                             body={"name": "Listening", "provider": "managed", "location": "Listening"})
        folder = state / "library-files/Listening"
        (folder / "harbor.epub").write_bytes(
            FIXTURE["epub"]("urn:example:harbor", OTHER, "Other Fixture Author", cover=FIXTURE["fixture_cover"]()))
        subprocess.run(["ffmpeg", "-v", "error", "-stream_loop", "150", "-i", ROOT / "tests/fixtures/audiobooks/tale.mp3",
                        "-map", "0:a", "-c", "copy", "-metadata", f"title={BOOK}", "-metadata", f"album={BOOK}",
                        folder / f"{BOOK}.mp3"], check=True)
        wp.request(f"admin/libraries/{made['libraries'][0]['id']}/scan", session=owner, body={})
        yield wp.origin, password


if __name__ == "__main__":
    with TemporaryDirectory() as folder, library() as (origin, password), emulator_app(Path(folder), tv=False, apk=APK) as adb:
        check(Phone(adb, lambda *words: console(adb.port, *words)), origin, password)
    print("The lock closed, asked and opened as it should.")
