"""One of two libraries refuses its key while the app is open, in Chromium and in WebKit (#442).

The same reader has the app open in a phone's window, in a book, and in a wide one, on Home. Another reader of the same
libraries has it open too. The first reader turns a page and writes a note after the refusal, finds the line on Home,
follows Reconnect and enters a new key. The place and the note then arrive once, and no window loads again.

flutter_link_again.py [PICTURES]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import re
from io import BytesIO
from time import monotonic
from urllib.parse import quote
from zipfile import ZipFile

from browser import expect, sync_playwright
from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from flutter_reader import SIZES, accessible, button, click, focus_field
from intelligence_demo import sample_publication
from unified_library import account, add, books, link, upstream
from wording import PLACE, WORDS, catalog

LINE = PLACE.sub("North", catalog()["libraryUnlinkedOne"]["values"])
SENT = re.compile(r"/api/v2/(books/[^/]+/notes|editions/[^/]+/progress)$")
NOTE = "Who left the lamp burning?"
NEW = "synthetic-new-key"
SAVED = "JSON.parse(localStorage.getItem('wordperch.saved.books') ?? '[]')"


def long_book(title):
    """The sample book under another name, long enough to turn pages."""
    before, after = BytesIO(sample_publication(["The lantern by the quay glowed steadily. " * 60] * 20)), BytesIO()
    with ZipFile(before) as old, ZipFile(after, "w") as new:
        for name in old.namelist():
            text = old.read(name).decode()
            if name == "book.opf":
                text = text.replace(">lantern<", f">urn:book:{title}<").replace("The Lantern", title)
            new.writestr(name, text)
    return after.getvalue()


class Window:
    """One reader's app in one window. It loads once, and everything it sends is written down."""

    def __init__(self, browser, wp, session, size, pictures):
        self.name, self.wp, self.pictures = f"{browser.browser_type.name}-{size}", wp, pictures
        width, height = SIZES[size]
        self.context = browser.new_context(viewport=dict(width=width, height=height))
        name, value = session.split("=", 1)
        self.context.add_cookies([dict(name=name, value=value, url=wp.origin)])
        self.page = self.context.new_page()
        self.page.set_default_timeout(20000)
        self.loads, self.sent, self.places, self.wrong = 0, [], [], []
        self.page.on("domcontentloaded", lambda _: setattr(self, "loads", self.loads + 1))
        self.page.on("pageerror", self.failed)
        self.page.on("request", lambda r: "synthetic-" in r.url and self.wrong.append("a key in an address"))
        self.page.on("response", self.answered)
        self.page.goto(wp.origin + "/reader/#/")
        accessible(self.page)
        home = button(self.page, WORDS.settingsAccount)
        button(self.page, WORDS.libraryStart).or_(home).first.wait_for()
        if not home.count():
            click(self.page, WORDS.libraryStart)
        home.wait_for()

    def failed(self, error):
        # WebKit says this about a request that was under way when the page moved on.
        if "due to access control checks" not in str(error):
            self.wrong.append(str(error))

    def answered(self, response):
        asked = response.request
        if asked.method != "GET" and (kind := SENT.search(response.url)):
            self.sent.append((kind[1].rsplit("/", 1)[1], response.status))
            if response.status < 300 and self.sent[-1][0] == "progress":
                self.places.append((asked.headers["idempotency-key"], asked.post_data_json["offset"]))

    def shot(self, step):
        if self.pictures:
            self.page.wait_for_timeout(700)
            self.page.screenshot(path=self.pictures / f"{self.name}-{step}.png")

    def line(self):
        return self.page.get_by_role("button", name=f"{LINE} {WORDS.libraryUnlinkedReconnect}")

    def shows_the_line(self, step):
        """Home names the library, and the other one's book is there."""
        expect(self.line().first).to_be_visible(timeout=15000)
        expect(self.page.get_by_text("South", exact=True).first).to_be_visible()
        self.shot(step)

    def goes_around(self):
        """To the Library and back to Home, as somebody does who looks for the missing books."""
        for tab in (WORDS.libraryLibrary, WORDS.appTabHome):
            self.page.get_by_role("tab", name=tab).or_(button(self.page, tab)).first.click()
            self.page.wait_for_timeout(1200)

    def asks_for(self, book):
        self.page.evaluate("book => { location.hash = '#/reader/' + book }", quote(book, safe=""))

    def opens(self, book):
        self.asks_for(book)
        button(self.page, WORDS.clientCloseBook).wait_for()
        self.page.wait_for_timeout(1500)

    def turns(self, pages):
        for _ in range(pages):
            self.page.keyboard.press("ArrowRight")
            self.page.wait_for_timeout(900)

    def notes(self, words):
        size = self.page.viewport_size
        self.page.mouse.dblclick(size["width"] * .3, size["height"] * .5)
        self.page.wait_for_timeout(900)
        click(self.page, WORDS.clientAddNote)
        focus_field(self.page, self.page.get_by_role("textbox").last)
        self.page.keyboard.insert_text(words)
        click(self.page, WORDS.commonSave)
        self.page.wait_for_timeout(1200)

    def links_again(self, key, step):
        """From the line on Home to the page with the reader's libraries, and back."""
        page, loads = self.page, self.loads
        self.line().first.click()
        expect(page.get_by_text(WORDS.settingsYourLibraries, exact=True).first).to_be_visible()
        again = button(page, WORDS.connectRelinkLibrary)
        expect(again).to_be_visible()
        self.shot(f"{step}-libraries")
        again.click()
        page.wait_for_timeout(500)
        # A field clicked while its sheet still rises makes Playwright scroll the page.
        page.wait_for_timeout(700)
        focus_field(page, page.get_by_role("textbox").last)
        page.keyboard.insert_text(key)
        self.shot(f"{step}-key")
        began = monotonic()
        click(page, WORDS.settingsConnect)
        expect(self.line()).to_have_count(0)
        expect(page.get_by_text("North", exact=True).first).to_be_visible()
        assert self.loads == loads, f"{self.name} loaded again"
        print(f"{self.name}: the line was gone {monotonic() - began:.1f} s after Connect", flush=True)
        self.shot(f"{step}-linked")


class House:
    """A server with two libraries and two readers who have linked both with keys of their own."""

    def __init__(self, wp, invitation, owner, north, south):
        self.wp, self.north = wp, north
        north.epub, south.epub = long_book("North"), long_book("South")
        sources = [add(wp, owner, server) for server in (north, south)]
        self.alex = reader(wp, "Alex", invitation)
        invited, _ = wp.request("admin/account-invitations", session=owner, body={"username": "Blair"})
        self.blair = reader(wp, "Blair", invited["code"])
        for source in sources:
            link(wp, self.alex, source)
            link(wp, self.blair, source, "synthetic-other")
        self.book = books(wp, self.alex, ["North", "South"])["North"]
        books(wp, self.blair, ["North", "South"])

    def place(self):
        edition = self.wp.request(f"books/{self.book}/prepare", body={}, session=self.alex)[0]["editionId"]
        return self.wp.request(f"editions/{edition}/progress", session=self.alex)[0]

    def notes(self):
        return [note["body"] for note in self.wp.request(f"books/{self.book}/notes", session=self.alex)[0]["notes"]]


def kept(window):
    """The books this browser keeps, by the reader's choice or by itself."""
    return {entry["bookId"]: entry.get("placeUnsent", False) for entry in window.page.evaluate(SAVED)}


def check(browser, house, pictures):
    windows = [Window(browser, house.wp, who, size, pictures)
               for who, size in ((house.alex, "phone"), (house.alex, "web"), (house.blair, "web"))]
    phone, wide, other = windows
    other.name += "-other"
    phone.opens(house.book)
    phone.turns(2)
    phone.page.wait_for_timeout(2500)
    before = house.place()
    assert house.book in kept(phone), "the book isn't kept in this browser"

    house.north.keys.remove("synthetic-reader")
    phone.sent.clear()
    phone.turns(2)
    phone.notes(NOTE)
    phone.shot("noted")
    print(f"{phone.name}: with the key refused it was told {phone.sent}", flush=True)
    assert {status for _, status in phone.sent} == {503}, phone.sent
    click(phone.page, WORDS.clientCloseBook)
    phone.shows_the_line("line")

    phone.page.reload()
    accessible(phone.page)
    phone.shows_the_line("opened-again")
    assert house.book in kept(phone), "the refused key cost the reader the book kept in this browser"
    phone.opens(house.book)
    phone.shot("from-the-device")
    phone.turns(1)
    click(phone.page, WORDS.clientCloseBook)

    # Nobody touches the wide window. It hears by itself that the library was refused.
    wide.shows_the_line("line")
    phone.sent.clear()
    phone.places.clear()
    house.north.keys.add(NEW)
    phone.links_again(NEW, "phone")
    phone.page.wait_for_function(f"() => !JSON.stringify({SAVED}).includes('\"placeUnsent\":true')")
    phone.page.wait_for_timeout(1500)
    after = house.place()
    stored = [kind for kind, status in phone.sent if status < 300]
    print(f"{phone.name}: sent {phone.sent}; the place went from {before} to {after}, by {phone.places}", flush=True)
    assert house.notes() == [NOTE], house.notes()
    assert stored.count("notes") == 1, phone.sent
    # The save that was turned away first goes again under its own key, then the place where the reader stopped.
    keys, offsets = zip(*phone.places)
    assert len(set(keys)) == len(keys) and list(offsets) == sorted(set(offsets)), phone.places
    assert before["offset"] < after["offset"] == offsets[-1], (before, after)
    assert after["revision"] == before["revision"] + len(keys), (before, after)

    began = monotonic()
    expect(wide.line()).to_have_count(0, timeout=30000)
    print(f"{wide.name}: the line was gone there {monotonic() - began:.1f} s later", flush=True)
    house.north.keys.remove(NEW)
    # The book isn't kept in the wide window, so asking for it there finds the key refused and leads back to Home.
    wide.asks_for(house.book)
    wide.shows_the_line("line-again")
    house.north.keys.add(NEW)
    wide.links_again(NEW, "wide")

    other.goes_around()
    expect(other.line()).to_have_count(0)
    expect(other.page.get_by_text("North", exact=True).first).to_be_visible()
    other.shot("never")
    assert (phone.loads, wide.loads, other.loads) == (2, 1, 1), (phone.loads, wide.loads, other.loads)
    assert house.notes() == [NOTE], house.notes()
    for window in windows:
        assert not window.wrong, (window.name, window.wrong)
        window.context.close()


def main(pictures):
    with sync_playwright() as playwright:
        for engine in (playwright.chromium, playwright.webkit):
            with standalone() as (wp, invitation, owner, _), upstream("North") as north, upstream("South") as south, \
                    engine.launch() as browser:
                check(browser, House(wp, invitation, owner, north, south), pictures)
                print(f"{engine.name}: checked", flush=True)


if __name__ == "__main__":
    shots = Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
    main(shots)
