"""Scroll a book and compare the place the server keeps with the words at the top of the page.

Every sentence of the sample says its chapter and number, so the page itself tells which words are shown. The place is
read from the server after each move: from the middle of a chapter, after picking a word, and across a chapter's border
in both directions. A pull down at a chapter's start may never close the book while the chapter before is still being
laid out, so one run opens the chapter after a very long one and pulls at once."""
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile
from time import monotonic
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context
import re
import tempfile

from browser import PATIENCE, expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS

SENTENCE = "In part {} the lantern {:04} glowed. "
LENGTH = len(SENTENCE.format(1, 0))
COUNT, LONG = 290, 12000
CHAPTERS = ["a.xhtml", "b.xhtml", "c.xhtml"]
SAYS = re.compile(r"In part (\d) the lantern (\d{4}) glowed\.")
# The app calls a section without a name by its first words, in curly quotes. The page's own text has none.
PIECES = """() => {
  const found = [];
  const walk = root => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) walk(e.shadowRoot);
      if (e.children.length || !/lantern \\d{4}/.test(e.textContent)) continue;
      if (e.textContent.includes('“')) continue;
      found.push([e.textContent, e.getBoundingClientRect().top]);
    }
  };
  walk(document);
  return found;
}"""
ON_SCREEN = """() => {
  const found = [];
  const walk = root => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) walk(e.shadowRoot);
      const says = e.getAttribute('aria-label') || (e.children.length ? '' : e.textContent.trim());
      if (says && e.checkVisibility() && !['SCRIPT', 'STYLE'].includes(e.tagName)) found.push(says.slice(0, 60));
    }
  };
  walk(document.body);
  return [...new Set(found)].slice(0, 25);
}"""


def publication(first=COUNT):
    data = BytesIO()
    with ZipFile(data, "w") as book:
        book.writestr("mimetype", "application/epub+zip")
        book.writestr("META-INF/container.xml", """<container version="1.0"
            xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"
            media-type="application/oebps-package+xml"/></rootfiles></container>""")
        items = "".join(f'<item id="c{i}" href="{name}" media-type="application/xhtml+xml"/>'
                        for i, name in enumerate(CHAPTERS))
        spine = "".join(f'<itemref idref="c{i}"/>' for i in range(len(CHAPTERS)))
        book.writestr("book.opf", f"""<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">lantern-scroll</dc:identifier>
            <dc:language>en</dc:language><dc:title>The Lantern</dc:title></metadata>
            <manifest>{items}</manifest><spine>{spine}</spine></package>""")
        for i, name in enumerate(CHAPTERS):
            count = COUNT if i else first
            # A paragraph as long as a very long chapter would be laid out in one piece.
            size = count if count == COUNT else 8
            text = "</p><p>".join("".join(SENTENCE.format(i + 1, n % 10000) for n in range(at, at + size)).strip()
                                  for at in range(0, count, size))
            book.writestr(name, f"""<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Part {i + 1}</title></head>
                <body><p>{text}</p></body></html>""")
    return data.getvalue()


class Scrolled:
    def __init__(self, page, wp, width, height, touch):
        self.page, self.wp, self.width, self.height = page, wp, width, height
        self.touch = page.context.new_cdp_session(page) if touch else None
        self.edition = None
        page.on("request", self.heard)

    def heard(self, request):
        if found := re.search(r"/editions/([^/]+)/progress$", request.url):
            self.edition = found[1]

    def kept(self):
        if self.edition is None:
            return None
        # The app has begun to save, but the server may not have the first place yet.
        at = self.wp.request(f"editions/{self.edition}/progress", session=self.wp.reader_session, status=(200, 204))[0]
        return at and (CHAPTERS.index(at["href"]) + 1, at["offset"])

    def pieces(self):
        """Where each piece of text starts, as (top, chapter, offset), from the top of the page down."""
        found = []
        for text, top in self.page.evaluate(PIECES):
            says = SAYS.search(text)
            found.append((top, int(says[1]), int(says[2]) * LENGTH - says.start()))
        return sorted(found)

    def measure(self):
        """At a chapter's start: how far down the page begins, and how many characters a pixel holds."""
        (self.top, _, _), (below, _, offset) = self.pieces()[:2]
        self.dense = offset / (below - self.top)
        assert .1 < self.dense < 10, f"The page's text can't be measured: {self.pieces()[:3]}"

    def below(self):
        """The pieces under the top of the page. A page without any is a failure that says what is there instead."""
        started = monotonic()
        while True:
            if found := [piece for piece in self.pieces() if piece[0] > self.top + 1]:
                return found
            home = button(self.page, WORDS.appTabHome).count()
            assert not home, f"The book closed by itself. Home is on the screen, the server keeps {self.kept()}"
            assert monotonic() - started < 3 * PATIENCE, (
                f"The page shows no text, the server keeps {self.kept()}. On the screen: {self.page.evaluate(ON_SCREEN)}")
            self.page.wait_for_timeout(100)

    def shown(self):
        """The words at the top of the page, counted back from the next piece below it."""
        top, chapter, offset = self.below()[0]
        at = offset - (top - self.top) * self.dense
        if at >= 0 or chapter == 1:
            return chapter, max(0, round(at))
        return None

    def scroll(self, by):
        x, y = self.width // 2, self.height // 2
        if self.touch:
            self.touch.send("Input.synthesizeScrollGesture", dict(
                x=x, y=y + (by // 2), yDistance=-by, gestureSourceType="touch", speed=1200, preventFling=True))
        else:
            self.page.mouse.move(x, y)
            self.page.mouse.wheel(0, by)
        self.page.wait_for_timeout(600)

    def agree(self, why):
        """Wait until the server holds the words shown. The reader saves a moment after the page stands still."""
        lines = 3 * self.dense * 30
        started = monotonic()
        while True:
            shown, kept = self.shown(), self.kept()
            near = shown and kept and shown[0] == kept[0] and abs(shown[1] - kept[1]) <= lines
            if near or monotonic() - started > (8 if shown else 3) * PATIENCE:
                break
            self.page.wait_for_timeout(200)
        print(f"  {why}: shows {shown}, server keeps {kept}", flush=True)
        assert near or shown is None, (why, shown, kept)
        return kept


def scroll_instead(page):
    click(page, WORDS.settingsDisplay)
    row = page.get_by_role("button", name=re.compile("^" + WORDS.readerTurnTitle))
    row.click()
    name = re.compile("^" + WORDS.readerTurnScroll)
    page.get_by_role("checkbox", name=name).or_(page.get_by_role("menuitemradio", name=name)).or_(
        page.get_by_role("button", name=name)).first.click()
    expect(row).to_have_accessible_name(re.compile(WORDS.readerTurnScroll))
    click(page, WORDS.commonClose)


def verify_pull(engine, width, height):
    errors = []
    with tempfile.TemporaryDirectory() as folder:
        book = Path(folder) / "book.epub"
        book.write_bytes(publication(first=LONG))
        with reading_server(publication=book) as (wp, _), engine.launch() as browser:
            page = open_reader(browser, wp.origin, width, height, errors)
            try:
                on = Scrolled(page, wp, width, height, touch=True)
                scroll_instead(page)
                page.wait_for_timeout(1200)
                click(page, WORDS.readerContents)
                # A chapter without a title is listed by its first words.
                page.get_by_role("button", name=re.compile("In part 2 ")).first.click()
                on.top = 0
                rested, started = 0, monotonic()
                while (on.kept() or [0])[0] != 2:
                    assert monotonic() - started < 5 * PATIENCE, "The server never heard of chapter 2"
                    page.wait_for_timeout(100)
                while True:
                    on.scroll(-height * 3 // 5)
                    on.below()
                    if (on.kept() or [0])[0] == 1:
                        break
                    rested += 1
                    assert monotonic() - started < 30 * PATIENCE, "The long chapter before never joined"
                assert rested, "The chapter before was ready at once, so this run proves nothing"
                assert not errors, errors
                print(engine.name, width, f"{rested} pulls at a chapter's start left the book open", flush=True)
            except Exception:
                print(page.locator("body").aria_snapshot()[-1450:], flush=True)
                raise
            finally:
                page.context.close()


def verify(engine, width, height, *, touch=False):
    errors = []
    with tempfile.TemporaryDirectory() as folder:
        book = Path(folder) / "book.epub"
        book.write_bytes(publication())
        with reading_server(publication=book) as (wp, _), engine.launch() as browser:
            page = open_reader(browser, wp.origin, width, height, errors)
            try:
                print(engine.name, width, "by finger" if touch else "by wheel", flush=True)
                on = Scrolled(page, wp, width, height, touch)
                scroll_instead(page)
                page.wait_for_timeout(1200)
                on.measure()
                step = height * 3 // 5

                def again():
                    page.reload()
                    accessible(page)
                    expect(page.get_by_role("button", name=WORDS.clientAddBookmark, exact=True)).to_be_attached()
                    page.wait_for_timeout(2500)

                def move(by, times, why):
                    was = on.kept()
                    for _ in range(times):
                        on.scroll(by)
                        now = on.agree(why)
                        assert (now > was) == (by > 0), (why, was, now)
                        was = now

                for _ in range(3):
                    on.scroll(step)
                on.agree("from the start")
                again()
                on.agree("opened again in the middle")
                move(step, 3, "on from the middle")
                move(-step, 2, "back from the middle")
                page.mouse.dblclick(width // 2, height // 2)
                expect(page.get_by_role("button", name=WORDS.readerCloseSelection, exact=True)).to_be_attached()
                page.wait_for_timeout(900)
                move(step, 4, "on after picking a word")
                for _ in range(40):
                    if on.kept()[0] == 2:
                        break
                    on.scroll(step)
                move(step, 1, "past the border")
                again()
                on.agree("opened again past the border")
                for _ in range(6):
                    if on.kept()[0] == 1:
                        break
                    on.scroll(-step)
                move(-step, 2, "back before the border")
                again()
                on.agree("opened again before the border")
                move(step, 1, "on again towards the border")
                assert not errors, errors
                print(engine.name, width, "the server keeps the words at the top of the page", flush=True)
            finally:
                page.context.close()


def alone(case):
    name, width, height, touch = case
    with sync_playwright() as pw:
        if touch == "pull":
            verify_pull(getattr(pw, name), width, height)
        else:
            verify(getattr(pw, name), width, height, touch=touch)


CASES = [("chromium", 402, 874, "pull"), ("chromium", 402, 874, True), ("chromium", 402, 874, False),
         ("chromium", 1194, 834, False), ("webkit", 402, 874, False), ("webkit", 1194, 834, False)]

if __name__ == "__main__":
    # One after another these take longer than a commit may wait.
    with ProcessPoolExecutor(len(CASES), mp_context=get_context("spawn")) as pool:
        list(pool.map(alone, CASES))
