"""Ask from inside a book without contacting a provider. Phones open the chat; larger screens keep a panel beside the page."""
import time

from browser import BrowserTimeout, expect, sync_playwright
from flutter_reader import button, click, expect_no_composer, hold_word, open_reader, reading_server
from wording import WORDS


COPIES = 5


def catch_copies(page):
    """Only this fixture's page can see the replacement clipboard, so the check reads the text itself."""
    page.evaluate("""() => Object.defineProperty(navigator, 'clipboard', {
        configurable: true, value: {
            writeText: async value => { window.selectedCopy = value },
            readText: async () => ''
        }
    }) && true""")


def copy_word(page, keys):
    page.evaluate("() => { window.selectedCopy = null }")
    hold_word(page, 85, 78)
    page.wait_for_timeout(300)
    page.keyboard.press(keys)
    page.wait_for_function("() => window.selectedCopy === 'lantern'")


def words_drawn(page):
    """A picture of some lines of the book, taken once it stays the same."""
    seen = None
    while True:
        now = page.screenshot(clip=dict(x=30, y=300, width=330, height=200))
        if now == seen:
            return now
        seen = now
        page.wait_for_timeout(500)


def wait_for_words(page, drawn):
    """Without assistive technology only the picture says that the book is open again. A busy computer can take long."""
    deadline = time.monotonic() + 90
    while words_drawn(page) != drawn:
        assert time.monotonic() < deadline, "the book didn't come back after a reload"
        page.wait_for_timeout(500)


def copies(engine, *, assisted):
    """The keyboard copies every selection, not only the first, with assistive technology on and off."""
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 402, 874, errors)
        if not assisted:
            drawn = words_drawn(page)
            page.reload()
            page.locator("flt-semantics-placeholder").first.wait_for(state="attached")
            wait_for_words(page, drawn)
            assert page.locator("flt-semantics").count() == 0
        catch_copies(page)
        for keys in ("Control+c", "Meta+c"):
            for turn in range(COPIES):
                try:
                    copy_word(page, keys)
                except BrowserTimeout:
                    raise AssertionError(f"{keys} copied {turn} of {COPIES} selections, {assisted=}") from None
                if assisted:
                    click(page, WORDS.readerCloseSelection)
                else:
                    page.keyboard.press("Escape")
                page.wait_for_timeout(400)
        assert not errors, errors
        print(engine.name, f"copied {COPIES} selections in a row with Control and Command, {assisted=}", flush=True)


def phone(engine):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 402, 874, errors)
        try:
            catch_copies(page)
            hold_word(page, 85, 78)
            expect(button(page, WORDS.aiFeatureExplain)).to_be_visible()
            expect(button(page, WORDS.readerCloseSelection)).to_be_visible()
            page.keyboard.press("Control+c")
            page.wait_for_function("() => window.selectedCopy === 'lantern'")
            click(page, WORDS.readerAskSelection)
            expect(page.get_by_text("lantern", exact=False).last).to_be_visible()
            expect_no_composer(page)
            expect(button(page, WORDS.studyMinimize)).to_have_count(0)
            click(page, WORDS.commonBack)
            expect(button(page, WORDS.composerConnect)).to_have_count(0)
            hold_word(page, 85, 78)
            click(page, WORDS.readerOriginalHighlight)
            expect(button(page, WORDS.readerCloseSelection)).to_have_count(0)
            page.wait_for_timeout(1000)
            _, reader = wp.sign_in()
            notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
            assert [(n["start"], n["end"]) for n in notes if n["quote"] == "lantern" and not n["body"]] == [(4, 11)]
            hold_word(page, 85, 78)
            click(page, WORDS.readerHighlighted)
            expect(button(page, WORDS.commonSave)).to_be_visible()
            assert not errors, errors
            print(engine.name, "phone chat from a selection, return to the page and highlight without any AI writes", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1390:], flush=True)
            raise


def panel(engine, width, height, turned):
    """Without an AI account, the chat beside the page offers to connect one and gives the page back when it closes."""
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            for size in ((width, height), turned):
                page.set_viewport_size(dict(width=size[0], height=size[1]))
                click(page, WORDS.clientReadingMode)
                click(page, WORDS.appTabAsk)
                expect_no_composer(page)
                expect(button(page, WORDS.composerFresh)).to_be_visible()
                click(page, WORDS.commonClose)
                expect(button(page, WORDS.composerConnect)).to_have_count(0)
                expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            assert not errors, errors
            print(engine.name, "chat beside the page, both ways up, closes back to the book without any AI writes", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1390:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        phone(pw.chromium)
        copies(pw.chromium, assisted=True)
        copies(pw.chromium, assisted=False)
        panel(pw.webkit, 1194, 834, (834, 1194))
