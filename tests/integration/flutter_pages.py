"""Printed-page parity against real fixture bytes and disposable server storage."""
from pathlib import Path

from answers import answered
from browser import expect, sync_playwright

from flutter_reader import accessible, announced, button, click, open_reader, reading_server
from wording import WORDS

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"


def verify(browser, fixture, count, width, height):
    with reading_server(publication=FIXTURES / fixture) as (wp, book):
        errors = []
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            text = fixture == "pdf/text.pdf"
            comic = fixture.startswith("comics/")
            if text:
                click(page, WORDS.settingsDisplay)
                # The decoded PDF image and its text hit boxes arrive independently.
                with answered(page, lambda r: r.url.endswith("/words")) as words:
                    click(page, WORDS.clientOriginalPages)
                assert words.value.ok and words.value.json()["words"]
                expect(button(page, WORDS.clientTextView)).to_be_visible()
            expect(page.get_by_role("img", name=f"Page 1 of {count}", exact=True)).to_be_visible()
            if text:
                # Long-press the title in the synthetic page. The stored range
                # must be in the same coordinate system as the text reader.
                sheet = page.get_by_role("img", name=f"Page 1 of {count}", exact=True).bounding_box()
                line = sheet["y"] + sheet["height"] * .083
                page.mouse.move(54, line)
                page.mouse.down()
                page.wait_for_timeout(800)
                page.mouse.move(115, line, steps=10)
                page.mouse.up()
                with announced(page, WORDS.readerHighlighted):
                    click(page, WORDS.readerOriginalHighlight)
                _, reader = wp.sign_in()
                notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
                assert [(n["start"], n["end"], n["quote"]) for n in notes] == [(0, 14, "The Tide Clock")]
            click(page, WORDS.tvRemoteNextPage)
            expect(page.get_by_role("img", name=f"Page 2 of {count}", exact=True)).to_be_visible()
            if text:
                # The third page is the second half of the second chapter.
                click(page, WORDS.tvRemoteNextPage)
                click(page, WORDS.clientTextView)
                click(page, WORDS.settingsDisplay)
                click(page, WORDS.clientOriginalPages)
            if comic:
                click(page, WORDS.settingsDisplay)
                direction = "Right to left" if "sky" in fixture else "Left to right"
                page.get_by_role("checkbox", name=direction, exact=True).click()
                page.keyboard.press("Escape")
                expect(button(page, WORDS.clientAddBookmark)).to_be_visible()
            target = 3 if text else 2
            click(page, WORDS.clientAddBookmark)
            expect(button(page, WORDS.readerRemoveBookmark)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.libraryBookResume)).to_be_visible()
            page.reload()
            accessible(page)
            click(page, WORDS.libraryBookResume)
            expect(button(page, WORDS.readerRemoveBookmark)).to_be_visible()
            expect(page.get_by_role("img", name=f"Page {target} of {count}", exact=True)).to_be_visible()
            click(page, WORDS.tvRemotePreviousPage)
            expect(button(page, WORDS.clientAddBookmark)).to_be_visible()
            click(page, WORDS.readerBookmarks)
            page.get_by_role("button", name=f"Page {target}").first.click()
            expect(button(page, WORDS.readerRemoveBookmark)).to_be_visible()
            click(page, WORDS.readerRemoveBookmark)
            expect(button(page, WORDS.clientAddBookmark)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.libraryBookResume)).to_be_visible()
            assert not errors, errors
            print(browser.browser_type.name, fixture, "page, mark, resume and removal passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, "pdf/text.pdf", 4, 402, 874)
        verify(webkit, "pdf/scanned.pdf", 2, 1194, 834)
        verify(chrome, "comics/sky-harbor-1.cbz", 10, 1440, 900)
        verify(webkit, "comics/lantern-alley-1.cbr", 5, 402, 874)
        verify(chrome, "comics/sky-harbor-2.cb7", 4, 834, 1194)
