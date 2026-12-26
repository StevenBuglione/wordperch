"""Open original fixture markup using the Flutter release reader and a disposable server."""
from pathlib import Path
import re

from browser import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS

BOOKS = Path(__file__).resolve().parents[1] / "fixtures" / "ebooks"


def verify(browser, filename):
    errors = []
    orchard = filename.startswith("orchard")
    with reading_server(publication=BOOKS / filename) as (wp, _):
        page = open_reader(browser, wp.origin, 834, 1194, errors)
        try:
            if orchard:
                click(page, WORDS.setupContinue)
                expect(page.get_by_role("img", name="A stone well")).to_be_visible()
            marker = page.get_by_role("button", name=re.compile("^Footnote"))
            marker.click()
            note = "The slate came from the quarry" if orchard else "Oil lamps were replaced"
            expect(page.get_by_text(note).last).to_be_visible()
            click(page, WORDS.commonClose)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            if not orchard and not page.get_by_role("img").count():
                click(page, WORDS.setupContinue)
            expect(page.get_by_role("img").first).to_be_visible()
            assert not errors, errors
            print(browser.browser_type.name, filename, "illustration and footnote passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, "orchard.epub")
        verify(webkit, "lighthouse.fb2")
        verify(chrome, "lighthouse.fb2.zip")
        verify(webkit, "orchard.kepub.epub")
