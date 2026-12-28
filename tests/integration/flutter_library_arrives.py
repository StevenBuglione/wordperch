"""The first library, a new book and a corrected title reach pages that are already open, in Chromium and in WebKit.

Two readers were let in before the server has any library. One has the app open in a phone's window, the other in a wide
one. An admin adds a folder with a book, then a second book, and one reader corrects a title. Nobody touches either
window except to leave the welcome page, and neither loads again.

flutter_library_arrives.py [PICTURES]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
from time import monotonic

from browser import expect, sync_playwright
from flutter_folder_library import FIXTURE, reader
from flutter_independent_accounts import standalone
from flutter_reader import SIZES, accessible, click
from wording import WORDS

FIRST, SECOND, CORRECTED = "The Glass Harbor", "Night Crossing", "The Harbor of Glass"
SOON = 15000


class Window:
    """One reader's app in one window, with what it asked for."""

    def __init__(self, browser, wp, session, size, pictures):
        self.name, self.pictures = f"{browser.browser_type.name}-{size}", pictures
        width, height = SIZES[size]
        self.context = browser.new_context(viewport=dict(width=width, height=height))
        name, value = session.split("=", 1)
        self.context.add_cookies([dict(name=name, value=value, url=wp.origin)])
        self.page = self.context.new_page()
        self.page.set_default_timeout(20000)
        self.loads, self.asked, self.wrong = 0, [], []
        self.page.on("domcontentloaded", lambda _: setattr(self, "loads", self.loads + 1))
        self.page.on("pageerror", self.failed)
        self.page.on("request", lambda r: "/api/v2/" in r.url and self.asked.append(r.url.split("/api/v2/")[1]))
        self.page.goto(wp.origin + "/reader/#/")
        accessible(self.page)
        expect(self.page.get_by_role("button", name=WORDS.libraryCheckAccess, exact=True)).to_be_visible(timeout=SOON)

    def failed(self, error):
        # WebKit says this about a request that was under way when the page moved on.
        if "due to access control checks" not in str(error):
            self.wrong.append(str(error))

    def start(self):
        return self.page.get_by_role("button", name=WORDS.libraryStart).first.is_visible()

    def shows(self, title):
        """A shelf's heading names its books, so a title can stand inside a longer name."""
        return title in self.page.locator("body").aria_snapshot()

    def shot(self, step):
        if self.pictures:
            self.page.wait_for_timeout(700)
            self.page.screenshot(path=self.pictures / f"{self.name}-{step}.png")

    def rests(self):
        """Without a library the page waits for news, one long request at a time. It doesn't keep asking."""
        self.page.wait_for_timeout(3000)
        self.asked.clear()
        self.page.wait_for_timeout(6000)
        # The app also reports once how its start went.
        asked = [path for path in self.asked if path != "me/diagnostics/reports"]
        assert len(asked) <= 1 and all(path.startswith("devices/now?") for path in asked), (self.name, asked)


def appears(windows, what, found):
    began, waiting = monotonic(), list(windows)
    while waiting:
        for window in list(waiting):
            if found(window):
                print(f"{window.name}: {what} after {monotonic() - began:.1f} s", flush=True)
                waiting.remove(window)
        assert monotonic() - began < SOON / 1000, (what, [window.name for window in waiting])
        windows[0].page.wait_for_timeout(100)
    for window in windows:
        window.shot(what.replace(" ", "-"))


def check(browser, wp, invitation, owner, state, pictures):
    def admin(path, body, **how):
        return wp.request(path, session=owner, body=body, **how)[0]

    alex = reader(wp, "Alex", invitation)
    blair = reader(wp, "Blair", admin("admin/account-invitations", {"username": "Blair"})["code"])
    assert wp.request("me", session=blair)[0]["libraryAvailable"] is False
    windows = [Window(browser, wp, alex, "phone", pictures), Window(browser, wp, blair, "web", pictures)]
    for window in windows:
        window.rests()
        window.shot("without-a-library")

    shelf = state / "library-files" / "Shelf"
    shelf.mkdir(parents=True)

    def arrives(title):
        data = FIXTURE["epub"](f"urn:test:{title}", title, "Mara Ellison", cover=FIXTURE["fixture_cover"]())
        (shelf / f"{title}.epub").write_bytes(data)

    arrives(FIRST)
    added = admin("admin/libraries", {"name": "Shelf", "provider": "folder", "location": "Shelf"}, status=201)
    scan = "admin/libraries/" + added["libraries"][0]["id"] + "/scan"
    appears(windows, "the first library", Window.start)
    for window in windows:
        click(window.page, WORDS.libraryStart)
    admin(scan, {})
    appears(windows, "its first book", lambda w: w.shows(FIRST))
    for window in windows:
        window.page.mouse.move(2, 2)
        window.page.wait_for_timeout(2500)
    arrives(SECOND)
    admin(scan, {})
    appears(windows, "a second book", lambda w: w.shows(SECOND))

    me = wp.request("me", session=alex)[0]["id"]
    wp.request(f"admin/readers/{me}/permissions", session=owner, method="PUT", body={"metadata": True})
    books = wp.request("books", session=alex)[0]["books"]
    book = next(book["id"] for book in books if book["title"] == FIRST)
    wp.request(f"books/{book}/details/title", session=alex, method="PUT", body={"value": CORRECTED})
    appears(windows, "a corrected title", lambda w: w.shows(CORRECTED))
    for window in windows:
        assert window.loads == 1, (window.name, window.loads)
        assert not window.wrong, (window.name, window.wrong)
        window.context.close()


def main(pictures):
    with sync_playwright() as playwright:
        for engine in (playwright.chromium, playwright.webkit):
            with standalone() as (wp, invitation, owner, state), engine.launch() as browser:
                check(browser, wp, invitation, owner, state, pictures)
                print(f"{engine.name}: checked", flush=True)


if __name__ == "__main__":
    shots = Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
    main(shots)
