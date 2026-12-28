"""Pick a word on the page and go to each of its panels and back, in Chromium and in WebKit.

A window as large as a tablet shows the word picked again after Ask, Explain, Look up and Add note, and the next Escape
lets go of it and stays in the book. A low phone window ends the selection instead, and Escape leaves the chat. What is
picked is read from what Copy would take, since the page is drawn and has no selection of its own.

flutter_picked_words.py [PICTURES]"""
from pathlib import Path
import sys
from urllib.parse import quote

from browser import sync_playwright
from flutter_reader import accessible, button, click, reading_server
from model_requests import asks_a_model
from wording import WORDS

TABLETS = ((834, 1194), (1194, 834))
LOW = (874, 402)
COPIES = """window.copied = [];
if (navigator.clipboard) Object.defineProperty(navigator.clipboard, 'writeText',
    {configurable: true, value: words => { window.copied.push(words); return Promise.resolve() }})"""


class Book:
    def __init__(self, browser, wp, book, size, pictures):
        self.name, self.size, self.pictures = f"{browser.browser_type.name}-{size[0]}x{size[1]}", size, pictures
        self.context = browser.new_context(viewport=dict(width=size[0], height=size[1]), service_workers="block")
        name, value = wp.reader_session.split("=", 1)
        self.context.add_cookies([dict(name=name, value=value, url=wp.origin)])
        self.context.add_init_script(COPIES)
        self.page = self.context.new_page()
        self.page.goto(wp.origin + "/reader/#/")
        accessible(self.page)
        begins, home = button(self.page, WORDS.libraryStart), button(self.page, WORDS.settingsAccount)
        begins.or_(home).first.wait_for()
        if begins.count():
            click(self.page, WORDS.libraryStart)
        self.page.goto(f"{wp.origin}/reader/#/reader/{quote(book, safe='')}")
        button(self.page, WORDS.clientCloseBook).wait_for()
        self.page.wait_for_timeout(1500)

    def open(self):
        return button(self.page, WORDS.clientCloseBook).count() > 0

    def picked(self):
        """What Copy takes now, or None."""
        before = self.page.evaluate("copied.length")
        self.page.keyboard.press("Control+c")
        self.page.wait_for_timeout(400)
        found = self.page.evaluate("copied")
        return found[-1] if len(found) > before else None

    def until(self, what, holds):
        for _ in range(50):
            if holds():
                return
            self.page.wait_for_timeout(200)
        if self.pictures:
            self.page.screenshot(path=self.pictures / f"{self.name}-fault.png")
        raise AssertionError(f"{self.name}: {what}")

    def pick(self):
        self.page.mouse.dblclick(self.size[0] * .3, self.size[1] * .5)
        self.page.wait_for_timeout(600)
        word = self.picked()
        assert word and word.strip(), f"{self.name}: no word was picked"
        return word

    def go(self, panel):
        """Opens the panel of the picked word."""
        click(self.page, panel)
        # A mouse left where the button was shows its hint when the tools come back, and a hint takes one Escape.
        self.page.mouse.move(self.size[0] / 2, 4)
        self.page.wait_for_timeout(1800)
        if self.pictures:
            self.page.screenshot(path=self.pictures / f"{self.name}-{panel}.png")

    def escape(self):
        self.page.keyboard.press("Escape")
        self.page.wait_for_timeout(1500)


def comes_back(book):
    bar = button(book.page, WORDS.readerCloseSelection)
    for panel in (WORDS.readerAskSelection, WORDS.aiFeatureExplain, WORDS.clientLookUp, WORDS.clientAddNote):
        word = book.pick()
        book.go(panel)
        book.escape()
        if panel == WORDS.aiFeatureExplain:
            # Without an AI account, the sheet that offers one lies over the chat. Each Escape closes one of them.
            assert not bar.count(), f"{book.name}: one Escape closed both the sheet and the chat"
            book.escape()
        book.until(f"the word's tools are back after {panel}", bar.count)
        again = book.picked()
        assert again == word, f"{book.name}: {panel} left {again!r} picked instead of {word!r}"
        book.escape()
        book.until(f"Escape let go of the word after {panel}", lambda: not bar.count())
        left = book.picked()
        assert left is None, f"{book.name}: {left!r} was still picked after {panel}"
        assert book.open(), f"{book.name}: Escape left the book with the word after {panel}"


def ends(book):
    book.pick()
    book.go(WORDS.readerAskSelection)
    book.until("the chat covers the book", lambda: not book.open())
    book.escape()
    book.until("Escape left the chat", book.open)
    left = book.picked()
    assert left is None, f"{book.name}: {left!r} was still picked after the chat"


def verify(pictures):
    asks_a_model("POST /api/v2/books/{id}/word")
    with sync_playwright() as playwright, reading_server() as (wp, book):
        for engine in (playwright.chromium, playwright.webkit):
            with engine.launch() as browser:
                for size in (*TABLETS, LOW):
                    held = Book(browser, wp, book, size, pictures)
                    (ends if size == LOW else comes_back)(held)
                    held.context.close()
                    print(f"{held.name}: checked", flush=True)


if __name__ == "__main__":
    shots = Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
    verify(shots)
