"""Go back to an older Android app the only way Android allows: its code again, under a higher build number.

Give four `tools/dev/flutter-native emulator-profile` packages, in the order they are installed over each other:

    older   the earlier code
    newer   the later code
    again   the earlier code, with a build number above both
    later   the later code, with a build number above all

The phone reads without a connection on the newer app, and is still without one when the earlier code comes back.
With --tv the packages go onto a TV, which is paired once and steered with its remote.
Nothing of a person's own: a new emulator, a synthetic library and a signing key that lives as long as the check."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import time
from xml.etree import ElementTree

from android_emulator import emulator_app
from flutter_android_startup import prepare
from flutter_contract import reading_server
from flutter_native import Device

ORDER = ("older", "newer", "again", "later")
SETTINGS = {"welcomed": "1", "a11y.solid": "on", "reader.indent": "medium", "reader.hyphens": "on",
            "reader.paragraphs": "0.7", "reader.focusWpm": "400"}
WORDS = "Count the ropes again"
OTHER = "Volume 02"


class Phone(Device):
    def __init__(self, adb, wp, folder, shots):
        super().__init__(adb, wp, preview=True)
        self.folder, self.shots, self.step = folder, shots, 0
        self.data = "/data/data/" + self.app
        self.port = "tcp:" + wp.origin.split(":")[-1]

    def shot(self, name):
        if self.shots:
            self.step += 1
            (self.shots / f"{self.step:02d}-{name}.png").write_bytes(self.adb("exec-out", "screencap", "-p"))

    def explain(self):
        for tell in (lambda: self.shot("failure"), lambda: print("On screen:", self.words()[:40], flush=True),
                     lambda: print("Kept:", {n: (v or "")[:300] for n, v in self.prefs().items()}, flush=True),
                     lambda: print(self.shell("logcat -b crash -d | tail -n 60; logcat -b events -d | grep -E 'am_crash|am_proc_died|am_kill' | grep wordperch").decode(errors="replace"))):
            try:
                tell()
            except (OSError, AssertionError, subprocess.SubprocessError, ElementTree.ParseError) as trouble:
                print("Can't tell:", trouble, flush=True)

    def words(self):
        self.shell("uiautomator", "dump", "/data/local/tmp/wp.xml")
        tree = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/wp.xml"))
        return [value for node in tree.iter("node") for value in (node.get("text"), node.get("content-desc")) if value]

    def put(self, name):
        """What Android's installer answers to this package, installed over the app that is there."""
        there = f"/data/local/tmp/{name}.apk"
        self.adb("push", self.folder / f"{name}.apk", there)
        return self.shell(f"pm install -r {there} 2>&1 || true").decode()

    def install(self, name):
        self.shell("am", "force-stop", self.app)
        said = self.put(name)
        assert "Success" in said, (name, said)

    def number(self):
        return int(re.search(rb"versionCode=(\d+)", self.shell("dumpsys", "package", self.app))[1])

    def seed(self):
        chosen = "".join(f'<string name="{name}">{value}</string>' for name, value in SETTINGS.items())
        prefs = self.data + "/shared_prefs"
        self.shell(f"mkdir -p {prefs}; echo '<map>{chosen}</map>' > {prefs}/wordperch.xml; "
                   f"chown -R $(stat -c %u:%g {self.data}) {prefs}; chmod 771 {prefs}; restorecon -R {prefs}")

    def prefs(self):
        def whole():
            try:
                return [ElementTree.fromstring(self.shell("cat", self.data + "/shared_prefs/wordperch.xml"))]
            except (ElementTree.ParseError, subprocess.CalledProcessError):
                return None  # Android was writing it just now.

        root, = until(whole, "the settings file was whole")
        return {item.get("name"): item.text for item in root.iter("string")}

    def queued(self, start):
        return {name: json.loads(value) for name, value in self.prefs().items() if name.startswith(start) and value != "[]"}

    def kept(self, book):
        def whole():
            try:
                return json.loads(self.shell("cat", f"{self.data}/files/saved/book-{book}"))
            except (ValueError, subprocess.CalledProcessError):
                return None

        return until(whole, "the kept book was whole")

    def settings_stay(self):
        now = self.prefs()
        assert {name: now.get(name) for name in SETTINGS} == SETTINGS, now

    @contextmanager
    def away(self):
        # Taking the forwarded port away would leave the connections that are already open.
        cut = "-p", "tcp", "--dport", self.port.split(":")[1], "-j", "REJECT", "--reject-with", "tcp-reset"
        self.shell("iptables", "-I", "OUTPUT", *cut)
        try:
            yield
        finally:
            self.shell("iptables", "-D", "OUTPUT", *cut)

    def turn(self):
        width, height = map(int, self.shell("wm", "size").split()[-1].split(b"x"))
        self.shell("input", "swipe", width * 8 // 10, height // 2, width // 10, height // 2, 160)
        time.sleep(2)

    def reads_on(self, book, pages=2):
        before = self.kept(book).get("place") or {"href": "", "offset": -1}
        for _ in range(pages):
            self.turn()
        until(lambda: here(self.kept(book).get("place") or before) > here(before), "the page turns were kept on the phone")
        return self.kept(book)["place"]

    def about(self, title):
        self.tap("Library")
        time.sleep(2)  # Home shows the same book until the page has changed.
        self.tap(title, rf"{title}[\s\S]*")
        self.wait("Book actions")

    def opens_saved(self, title):
        """An app that starts without its server shows only the books on this phone."""
        self.wait("Saved on this device")
        self.tap(title, rf"{title}[\s\S]*")
        self.wait("The page", r"[\s\S]*glowed steadily[\s\S]*")
        time.sleep(4)  # The page is there for a screen reader before it is drawn.

    def is_signed_in(self):
        assert "Username" not in self.words(), self.words()


def here(place):
    return place["href"], place["offset"]


def until(found, what, seconds=40):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if answer := found():
            return answer
        time.sleep(.5)
    raise AssertionError("Not in time: " + what)


def first_reading(phone, book):
    phone.seed()
    phone.launch()
    phone.tap("Server address", r"(?s).*(Server address|books\.example\.com).*")
    phone.enter(phone.wp.origin)
    phone.sign_in()
    phone.about("The Lantern")
    phone.tap("Details")
    phone.tap("Keep on this device", r"Keep on this device[\s\S]*")
    phone.wait("Available offline", r"[\s\S]*Available offline[\s\S]*")
    phone.shot("older-kept")


def leaves_unsent(phone, book):
    """On the newer app, once the connection is gone: a finished book, a page in the Notebook and a place."""
    phone.tap("Mark as finished")
    until(lambda: phone.queued("places.left.finished"), "the finished book was kept on the phone")
    phone.shot("newer-finished")
    phone.keys("BACK")
    phone.tap("Notebook")
    phone.tap("New page")
    time.sleep(1.5)
    phone.shell("input", "text", WORDS.replace(" ", "%s"))
    until(lambda: phone.queued("notebook.unsent"), "the page was kept on the phone")
    phone.shot("newer-page")
    phone.launch()
    phone.opens_saved("The Lantern")
    place = phone.reads_on(book)
    phone.shot("newer-place")
    phone.shell("am", "force-stop", phone.app)
    assert phone.kept(book)["placeUnsent"], phone.kept(book)["place"]
    return place


def pair(tv, reader):
    tv.launch()
    tv.wait("Connect to your server")
    tv.keys("DPAD_DOWN", "DPAD_CENTER")
    until(lambda: b"mInputShown=true" in tv.shell("dumpsys", "input_method"), "the keyboard came up")
    tv.shell("input", "text", tv.wp.origin)
    tv.wait(tv.wp.origin)
    tv.keys("ENTER")
    code, _ = tv.wait("pairing code", "[A-Z0-9]{8}")
    offer, _ = tv.wp.request("pairings/review", body={"code": code}, session=reader)
    tv.wp.request(f"pairings/{offer['id']}/approve", body={"code": code}, session=reader, status=204)


def tv_journey(tv, wp, reader, book):
    """The TV keeps no book. So it is asked what a person sees, and the server what it knows of the TV."""
    edition = wp.request(f"books/{book}/prepare", body={}, session=reader)[0]["editionId"]

    def shown():
        mine, = wp.request("devices/now", session=reader)[0]["devices"]
        return mine

    def place():
        known = wp.request(f"editions/{edition}/progress", session=reader, status=(200, 204))[0]
        return here(known) if known else ("", -1)

    def home(name):
        tv.wait("The Lantern")
        tv.wait("Listen")
        said = tv.words()
        assert not {"Connect to your server", "Scan to sign in"} & set(said), said
        numbers.append(tv.number())
        time.sleep(3)
        tv.shot(name + "-home")

    def listens(name):
        tv.keys("DPAD_CENTER")
        until(lambda: shown()["live"] and shown()["mode"] == "listen" and shown()["bookId"] == book, "the book opened")
        time.sleep(3)
        tv.shot(name + "-book")

    def moves_on():
        before = place()
        tv.keys("DPAD_CENTER", "DPAD_RIGHT", "DPAD_RIGHT", "DPAD_CENTER")
        until(lambda: place() > before, "the remote moved the place")
        return place()

    numbers = []
    pair(tv, reader)
    home("older")
    listens("older")
    paired = shown()["deviceId"]
    wp.request(f"devices/{paired}/commands", body={"action": "speed:150"}, session=reader, status=202)
    until(lambda: shown()["speed"] != 100, "the speed changed")
    speed = shown()["speed"]
    left = moves_on()

    def same(name):
        home(name)
        listens(name)
        now = shown()
        assert (now["deviceId"], now["speed"]) == (paired, speed), now
        assert here(now) == left, (here(now), left)

    tv.install("newer")
    tv.launch()
    same("newer")
    left = moves_on()
    print("The newer app is still paired, at the same place and speed", flush=True)
    with wp.interrupt():
        tv.shell("am", "force-stop", tv.app)
        refused = tv.put("older")
        assert "INSTALL_FAILED_VERSION_DOWNGRADE" in refused, refused
        print("Android refuses the older build number", flush=True)
        tv.install("again")
        tv.launch()
        # A server that doesn't answer gets half a minute.
        said = until(tv.words, "the TV said something without its server", 90)
        tv.shot("again-without-server")
        print("Without its server the TV says", said[:4], flush=True)
        assert not {"Connect to your server", "Scan to sign in"} & set(said), said
    tv.launch()
    same("again")
    left = moves_on()
    print("The older code is still paired, at the newer app's place and speed", flush=True)
    tv.install("later")
    tv.launch()
    same("later")
    assert numbers == sorted(set(numbers)) and len(numbers) == len(ORDER), numbers
    print("Updated again in place: still paired, at the same place and speed", *numbers, flush=True)


def run(packages, shots, tv=False):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as tmp, reading_server(series=2) as (wp, book):
        folder = Path(tmp)
        prepare(folder, packages)
        _, reader = wp.sign_in()
        with emulator_app(folder, tv=tv, apk=folder / "older.apk") as adb:
            if not tv:  # The TV image lets nobody look into the app's files.
                adb("root")
                adb("wait-for-device")
                time.sleep(2)
            phone = Phone(adb, wp, folder, shots)
            try:
                (tv_journey if tv else journey)(phone, wp, reader, book)
            except Exception:
                phone.explain()
                raise


def journey(phone, wp, reader, book):
    edition = wp.request(f"books/{book}/prepare", body={}, session=reader)[0]["editionId"]
    other = next(one["id"] for one in wp.request("books", session=reader)[0]["books"] if one["title"] == OTHER)

    def place():
        # The server answers 204 as long as it has no place for this reader.
        known = wp.request(f"editions/{edition}/progress", session=reader, status=(200, 204))[0]
        return here(known) if known else None

    def pages():
        return json.dumps(wp.request("me/notebook/pages", session=reader)[0])

    def finished():
        return wp.request(f"me/books/{other}/marks", session=reader)[0].get("finished")

    def opens():
        numbers.append(phone.number())
        phone.launch()
        phone.wait("Library")
        phone.is_signed_in()
        phone.settings_stay()

    numbers = [phone.number()]
    first_reading(phone, book)
    phone.install("newer")
    opens()
    # Without a connection only the kept book can be looked at, so the other one's menu opens before it goes.
    phone.about(OTHER)
    phone.tap("Book actions")
    phone.wait("Mark as finished")
    with phone.away():
        left = leaves_unsent(phone, book)
        refused = phone.put("older")
        assert "INSTALL_FAILED_VERSION_DOWNGRADE" in refused, refused
        print("Android refuses the older build number", flush=True)
        phone.install("again")
        phone.launch()
        phone.wait("The Lantern", r"The Lantern[\s\S]*")
        phone.is_signed_in()
        phone.settings_stay()
        assert here(phone.kept(book)["place"]) == here(left), phone.kept(book)["place"]
        phone.shot("again-without-connection")
        phone.opens_saved("The Lantern")
        phone.shot("again-place")
        on = here(phone.reads_on(book, pages=1))
        phone.shell("am", "force-stop", phone.app)
        assert WORDS not in pages() and (place() is None or place() < here(left)) and not finished(), "The server heard of it while away"
    print("The older code opens the kept book where the newer app stopped, still signed in", flush=True)

    opens()
    until(lambda: place() == on, "the place reached the server")
    phone.tap("Notebook")
    until(lambda: WORDS in pages(), "the page reached the server")
    phone.wait(WORDS, rf"[\s\S]*{WORDS}[\s\S]*")
    phone.shot("again-page")
    assert phone.queued("places.left.finished") and not finished(), "The older code can't know this queue"
    print("With a connection the place and the page arrive from the older code", flush=True)

    phone.install("later")
    opens()
    until(finished, "the finished book reached the server")
    assert place() == on, place()
    phone.shot("later")
    assert numbers == sorted(set(numbers)) and len(numbers) == len(ORDER), numbers
    print("Updated again in place: still signed in, and the finished book arrives", *numbers, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ORDER:
        parser.add_argument(name, type=Path)
    parser.add_argument("--tv", action="store_true", help="on a simulated TV with its remote")
    parser.add_argument("--screens", type=Path)
    options = parser.parse_args()
    run({name: getattr(options, name) for name in ORDER}, options.screens, options.tv)
