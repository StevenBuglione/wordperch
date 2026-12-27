"""A paired television and its server, each on two versions (#80).

tests/integration/server_manager.py --television OLD.apk NEW.apk runs this with an Android TV emulator beside its virtual
machine. The packages come from `tools/dev/flutter-native tv-household x86_64`, built with the numbers of the two bundles.
They are signed here with a key that is thrown away afterwards, never with the owner's. No real television takes part.
"""
from pathlib import Path
import re
import subprocess
import time
from xml.etree import ElementTree

from android_emulator import emulator_app
from flutter_android_startup import prepare
from server_mixed import ORIGIN, Reader, begins, reached
from server_nights import done

APP = "com.wordperch.app"
PORT = "tcp:" + ORIGIN.rsplit(":", 1)[1]


class Television:
    """`adb` runs one command on the device and gives its output as bytes, or fails."""

    def __init__(self, adb):
        self.adb = adb

    def shell(self, *words):
        return self.adb("shell", *words).decode(errors="replace")

    def keys(self, *names):
        for name in names:
            self.shell("input", "keyevent", name)
            time.sleep(.5)

    def labels(self):
        try:
            self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml")
            tree = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml"))
        except (ElementTree.ParseError, subprocess.SubprocessError):
            return []
        return [value for node in tree.iter("node") for value in (node.get("text"), node.get("content-desc")) if value]

    def shows(self, pattern, seconds=90):
        end, seen = time.monotonic() + seconds, []
        while time.monotonic() < end:
            seen = self.labels() or seen
            if found := next((label for label in seen if re.fullmatch(pattern, label, re.S)), None):
                return found
            time.sleep(.5)
        raise AssertionError((pattern, seen[:25]))

    def starts(self):
        self.shell("am", "force-stop", APP)
        self.shell("am", "start", "-W", "-n", APP + "/.MainActivity")

    def package(self):
        """The installed build, and the identity Android keeps the pairing under."""
        told = self.shell("dumpsys", "package", APP)
        return int(re.search(r"\bversionCode=(\d+)", told)[1]), int(re.search(r"\b(?:userId|appId|uid)=(\d+)", told)[1])

    def takes(self, package):
        self.adb("install", "-r", str(package))
        return self.package()

    def refuses(self, package):
        before = self.package()
        try:
            self.adb("install", "-r", str(package))
        except subprocess.CalledProcessError:
            assert self.package() == before
            return
        raise AssertionError(f"{package} was installed")


class Paired:
    def __init__(self, machine, tv, book):
        self.machine, self.tv, self.book = machine, tv, book
        tv.starts()
        tv.shows("Connect to your server.*")
        tv.keys("DPAD_DOWN", "DPAD_CENTER")
        time.sleep(3)
        tv.shell("input", "text", ORIGIN)
        time.sleep(1)
        tv.keys("ENTER")
        code = tv.shows("[A-Z0-9]{8}")
        found = self.ask("POST", "pairings/review", {"code": code})
        self.ask("POST", f"pairings/{found['id']}/approve", {"code": code})
        end = time.monotonic() + 60
        while not (known := self.devices()):
            assert time.monotonic() < end, "the television never paired"
            time.sleep(1)
        self.id, = known

    def ask(self, *what):
        return done(self.machine, "jar", *what)

    def devices(self):
        return [device["id"] for device in self.ask("GET", "devices")]

    def says(self, what, wanted, seconds=60):
        end, now = time.monotonic() + seconds, None
        while time.monotonic() < end:
            now = self.ask("GET", f"devices/{self.id}/now")
            if now["live"] and wanted(now):
                return now
            time.sleep(.5)
        raise AssertionError((what, now, self.tv.labels()[:20]))

    def works(self, cold):
        """Without a new code it opens the book, turns a page there and back, and goes home."""
        home = lambda now: now.get("mode") == "home"
        if cold:
            self.tv.starts()
        self.says("home", home)
        assert self.devices() == [self.id]
        # Each chapter of this book is one page, so a turn shows as another chapter.
        first = self.tells("open:" + self.book, lambda now: now.get("mode") == "pages" and now["bookId"] == self.book)
        self.tells("next", lambda now: now.get("mode") == "pages" and now["href"] != first["href"])
        self.tells("previous", lambda now: now.get("mode") == "pages" and now["href"] == first["href"])
        self.tv.keys("BACK")
        self.says("home again", home)

    def tells(self, action, wanted):
        self.ask("POST", f"devices/{self.id}/commands", {"action": action})
        return self.says(action, wanted)


def meets(machine, wp, files, book, tv, signed, stranger):
    """`signed` has a package for each of the two builds, and `stranger` is the newer one with another signature."""
    one, three = (files[name][1] for name in ("one", "three"))
    say = lambda words: print(f"{machine.system}: {words}", flush=True)
    begins(machine, wp, book)
    Reader(machine, wp).reads_to(40)
    with reached(machine):
        tv.adb("reverse", PORT, PORT)
        assert (before := tv.takes(signed[one]))[0] == one
        paired = Paired(machine, tv, done(machine, "jar", "GET", "books")["books"][0]["id"])
        paired.works(cold=True)
        say(f"a television on {one} was paired and opened a book")
        wp.ask("update --file three.tar --unsigned")
        for cold in (False, True):
            paired.works(cold)
        say(f"the television on {one} went on with the server on {three}, and after starting again")
        tv.refuses(stranger)
        assert tv.takes(signed[three]) == (three, before[1])
        paired.works(cold=True)
        tv.refuses(signed[one])
        say(f"the television moved to {three} and stayed paired. It refused another signature and an older build")
        wp.ask("rollback")
        assert wp.status()["release"]["build"] == one
        for cold in (False, True):
            paired.works(cold)
        say(f"the television on {three} went on with the server back on {one}")
        wp.ask("update --file three.tar --unsigned")
        paired.works(cold=True)
        say(f"both on {three}: still the same pairing")


def packages(work, files, old, new):
    """Both signed with one throwaway key, and the newer one with another."""
    builds = {str(files["one"][1]): Path(old), str(files["three"][1]): Path(new)}
    ours, theirs = work / "signed", work / "stranger"
    for folder, named in ((ours, builds), (theirs, {"other": Path(new)})):
        folder.mkdir()
        prepare(folder, named)
    return {int(number): ours / f"{number}.apk" for number in builds}, theirs / "other.apk"


def check(machine, wp, files, book, work, old, new):
    signed, stranger = packages(work, files, old, new)
    with emulator_app(work, tv=True, apk=signed[files["one"][1]]) as adb:
        meets(machine, wp, files, book, Television(adb), signed, stranger)
