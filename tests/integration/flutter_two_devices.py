"""One reader on an Android phone and in a browser at once: neither device loses what the other one did (#81).

    tools/dev/lock emulator-phone -- python3 tests/integration/flutter_two_devices.py APK

APK is what `tools/dev/flutter-native emulator-profile` makes. It also needs the web reader, a Rust server and Chromium.
The emulator, both readers and the book are made for the run.

The phone loses its connection while the browser reads on and changes the same note. Then the server restarts, and the
phone comes back. Later the reader goes back in the book on purpose. After each step the server's place, bookmarks and
notes are compared with what each device shows. A second reader must never see any of it.
"""
import argparse
from contextlib import contextmanager
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from android_emulator import emulator_app  # noqa: E402
from browser import expect, sync_playwright  # noqa: E402
from flutter_android_going_back import Phone, here, until  # noqa: E402
from flutter_contract import reading_server  # noqa: E402
from flutter_reader import NOTE, accessible, button, click, older_notes, open_reader  # noqa: E402
from intelligence_demo import stop, wait_for_server  # noqa: E402

FROM_PHONE, FROM_BROWSER = "Written on the phone", "Written in the browser"


class Server:
    """What the server holds for one reader."""

    def __init__(self, wp, book, cookie):
        self.wp, self.book, self.cookie = wp, book, cookie
        self.edition = wp.request(f"books/{book}/prepare", body={}, session=cookie)[0]["editionId"]

    def place(self):
        known = self.wp.request(f"editions/{self.edition}/progress", session=self.cookie, status=(200, 204))[0]
        return here(known) if known else ("", -1)

    def bookmarks(self):
        return self.wp.request(f"books/{self.book}/bookmarks", session=self.cookie)[0]["bookmarks"]

    def notes(self):
        found = self.wp.request(f"books/{self.book}/notes", session=self.cookie)[0]
        return [note["body"] for note in (found["notes"] if isinstance(found, dict) else found)]

    def restarts(self):
        stop(self.wp.process)
        self.wp.process = subprocess.Popen([self.wp.server], env=self.wp.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        wait_for_server(self.wp, self.wp.process)


class Reading(Phone):
    """The Android app with The Lantern."""

    def begins(self):
        self.seed()
        self.launch()
        self.tap("Server address", r"(?s).*(Server address|books\.example\.com).*")
        self.enter(self.wp.origin)
        self.sign_in()
        self.about("The Lantern")
        self.tap("Details")
        self.tap("Keep on this device", r"Keep on this device[\s\S]*")
        self.wait("Available offline", r"[\s\S]*Available offline[\s\S]*")
        self.keys("BACK")

    def about(self, title):
        self.tap("Library")
        self.wait("Sort and view")
        _, book = self.wait(title, rf"{title}[\s\S]*")
        left, top, _, bottom = map(int, re.findall(r"\d+", book.get("bounds")))
        # One book alone fills the row for a screen reader. Its cover is on the left.
        self.shell("input", "tap", left + 200, (top + bottom) // 2)
        self.wait("Book actions")

    def opens(self):
        self.about("The Lantern")
        self.tap("Start or Resume", "Start|Resume")
        time.sleep(4)

    def reads(self, pages=2):
        for _ in range(pages):
            self.turn()

    def bookmarks(self):
        width, height = map(int, self.shell("wm", "size").split()[-1].split(b"x"))
        self.shell("input", "tap", width // 2, height // 2)
        self.tap("Add bookmark")
        self.wait("Remove bookmark")

    def all_notes(self):
        self.tap("Notebook")
        self.wait("All highlights and notes", r"All highlights and notes[\s\S]*")
        # The bar with the last book can cover the row until the page is scrolled.
        width, height = map(int, self.shell("wm", "size").split()[-1].split(b"x"))
        self.shell("input", "swipe", width // 2, height * 7 // 10, width // 2, height * 3 // 10, 300)
        time.sleep(1.5)
        self.tap("All highlights and notes", r"All highlights and notes[\s\S]*")

    def opens_the_note(self):
        self.all_notes()
        self.tap(NOTE, re.escape(NOTE) + r"[\s\S]*")
        self.tap("Edit note")
        # The passage above the answer has almost the same words, and a tap there gives no field the cursor.
        self.tap("Answer", r"[\s\S]*(?<!Mara )Jory promised (?!Mara)[\s\S]*")
        time.sleep(1.5)

    def writes(self, words):
        self.keys("KEYCODE_MOVE_HOME")
        self.shell("input", "text", (words + ". ").replace(" ", "%s"))
        self.wait("The new words in the answer", rf"[\s\S]*{words}[\s\S]*morning[\s\S]*")
        self.tap("Save")


class Browser:
    """The web reader in a computer's window."""

    def __init__(self, page):
        self.page = page

    def closes(self):
        click(self.page, "Close book")

    def opens(self):
        self.page.goto(self.page.url.split("#")[0] + "#/library")
        self.page.reload()
        accessible(self.page)
        self.page.get_by_role("button", name=re.compile("^The Lantern")).first.click()
        self.page.get_by_role("button", name=re.compile("^(Start|Resume)$")).first.click()
        expect(button(self.page, "Close book")).to_be_visible()
        self.page.wait_for_timeout(2500)

    def turns(self, key, pages):
        for _ in range(pages):
            self.page.keyboard.press(key)
            self.page.wait_for_timeout(900)

    def writes(self, words):
        click(self.page, "Notebook")
        older_notes(self.page)
        click(self.page, NOTE)
        click(self.page, "Edit note")
        field = self.page.get_by_role("textbox", name="Answer")
        field.click()
        expect(field).to_have_value(re.compile("Jory promised"))
        self.page.keyboard.press("Control+Home")
        self.page.keyboard.type(words + ". ")
        click(self.page, "Save")


def settles(server, before):
    """The place once the server has a new one and it stays."""
    until(lambda: server.place() != before, "a new place reached the server")
    seen = None
    while seen != (seen := server.place()):
        time.sleep(3)
    return seen


def walk(phone, web, server, stranger):
    say = lambda words: print("two devices:", words, flush=True)
    web.closes()
    phone.begins()
    phone.opens()
    phone.reads()
    settles(server, ("", -1))
    phone.bookmarks()
    until(server.bookmarks, "the phone's bookmark reached the server")
    first, marks = server.place(), server.bookmarks()
    say(f"the phone read to {first[1]} and set a bookmark")

    phone.launch()
    phone.wait("Library")
    phone.opens_the_note()
    with phone.away():
        phone.writes(FROM_PHONE)
        until(lambda: phone.queued("notes.waiting"), "the note was kept on the phone")
        (written,), = phone.queued("notes.waiting").values()
        assert FROM_PHONE in written["body"], written
        phone.launch()
        phone.opens_saved("The Lantern")
        left = here(phone.reads_on(server.book, pages=1))
        assert left > first and server.place() == first, (left, first, server.place())
        say(f"without a connection it changed the note and read to {left[1]}. The server still has {first[1]}")

        web.opens()
        assert server.place() == first, "Opening the book changed the place"
        web.turns("ArrowRight", 1)
        further = settles(server, first)
        assert further > left, (further, left)
        web.closes()
        web.writes(FROM_BROWSER)
        until(lambda: any(FROM_BROWSER in note for note in server.notes()), "the browser's note reached the server")
        say(f"the browser went on from there to {further[1]} and changed the same note")
        server.restarts()
        assert (server.place(), server.bookmarks()) == (further, marks)
        phone.shell("am", "force-stop", phone.app)
    phone.launch()
    phone.wait("Library")
    until(lambda: not phone.kept(server.book).get("placeUnsent"), "the phone settled its place")
    until(lambda: any(note.get("conflict") for notes in phone.queued("notes.waiting").values() for note in notes),
          "the phone noticed the other change")
    assert server.place() == further, (server.place(), further)
    note, = server.notes()
    assert FROM_BROWSER in note and FROM_PHONE not in note, note
    say("after a restart of the server the phone came back. Its older place and note replaced nothing")

    phone.all_notes()
    phone.tap(NOTE, re.escape(NOTE) + r"[\s\S]*")
    phone.wait("Changed elsewhere", r"[\s\S]*Changed elsewhere\. Edit to compare[\s\S]*")
    phone.tap("Edit note")
    phone.wait(FROM_BROWSER, rf"[\s\S]*{FROM_BROWSER}[\s\S]*")
    phone.tap("Keep mine")
    until(lambda: FROM_PHONE in server.notes()[0], "the phone's version reached the server")
    assert len(server.notes()) == 1 and not phone.queued("notes.waiting")
    say("it showed both versions, and the one chosen there is the only note")

    phone.launch()
    phone.wait("Library")
    phone.opens()
    assert server.place() == further, "Opening the book changed the place"
    phone.reads(1)
    on = settles(server, further)
    assert further < on < (further[0], further[1] + 2500), (further, on)
    say(f"the phone opened the book where the browser had stopped, and read to {on[1]}")

    phone.shell("am", "force-stop", phone.app)
    web.opens()
    web.turns("ArrowLeft", 2)
    back = settles(server, on)
    assert back < further, (back, further)
    web.closes()
    phone.launch()
    phone.wait("Library")
    phone.opens()
    phone.reads(1)
    last = settles(server, back)
    assert back < last < (back[0], back[1] + 2500), (back, last)
    say(f"the browser went back to {back[1]} on purpose, and the phone followed")

    assert server.bookmarks() == marks and len(marks) == 1, server.bookmarks()
    assert (stranger.place(), stranger.bookmarks(), stranger.notes()) == (("", -1), [], [])
    say("one bookmark, one note, and the other reader sees nothing of it")


@contextmanager
def both(browser):
    """The server with its two readers, and the browser signed in as the first of them."""
    errors = []
    with reading_server() as (wp, book):
        _, cookie = wp.sign_in()
        _, other = wp.join("other")
        try:
            page = open_reader(browser, wp.origin, 1240, 882, errors, service_workers="block")
            yield wp, Browser(page), Server(wp, book, cookie), Server(wp, book, other)
            assert not errors, errors
        finally:
            stop(wp.process)


def check(adb, folder, browser):
    with both(browser) as (wp, web, server, stranger):
        adb("root")
        adb("wait-for-device")
        time.sleep(2)
        phone = Reading(adb, wp, folder, None)
        try:
            walk(phone, web, server, stranger)
        except Exception:
            phone.explain()
            print(web.page.locator("body").aria_snapshot()[:3000], flush=True)
            raise
    print("Two devices of one reader: nothing was lost or doubled.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("apk", type=Path)
    package = parser.parse_args().apk
    with TemporaryDirectory() as made, sync_playwright() as pw, emulator_app(Path(made), tv=False, apk=package) as phone_adb:
        check(phone_adb, Path(made), pw.chromium.launch())
