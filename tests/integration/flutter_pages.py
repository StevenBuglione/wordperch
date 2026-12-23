"""Printed-page parity against real fixture bytes and disposable server storage."""
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"


def verify(browser, fixture, count, width, height):
    with reading_server(publication=FIXTURES / fixture) as (wp, book):
        errors = []
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            text = fixture == "pdf/text.pdf"
            comic = fixture.startswith("comics/")
            if text:
                click(page, "Display")
                # The decoded PDF image and its text hit boxes arrive independently.
                with page.expect_response(lambda r: r.url.endswith("/words")) as words:
                    click(page, "Original pages")
                assert words.value.ok and words.value.json()["words"]
                expect(button(page, "Text view")).to_be_visible()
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
                click(page, "Highlight")
                expect(page.get_by_text("Highlighted", exact=True).last).to_be_visible()
                _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
                notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
                assert [(n["start"], n["end"], n["quote"]) for n in notes] == [(0, 14, "The Tide Clock")]
            click(page, "Next page")
            expect(page.get_by_role("img", name=f"Page 2 of {count}", exact=True)).to_be_visible()
            if text:
                # The third page is the second half of the second chapter.
                click(page, "Next page")
                click(page, "Text view")
                click(page, "Display")
                click(page, "Original pages")
            if comic:
                click(page, "Display")
                direction = "Right to left" if "sky" in fixture else "Left to right"
                page.get_by_role("checkbox" if width < 600 else "button", name=direction, exact=True).click()
                page.keyboard.press("Escape")
                expect(button(page, "Add bookmark")).to_be_visible()
            target = 3 if text else 2
            click(page, "Add bookmark")
            expect(button(page, "Remove bookmark")).to_be_visible()
            click(page, "Close book")
            expect(button(page, "Resume" if width < 900 else "Continue reading")).to_be_visible()
            page.reload()
            accessible(page)
            click(page, "Resume" if width < 900 else "Continue reading")
            expect(button(page, "Remove bookmark")).to_be_visible()
            expect(page.get_by_role("img", name=f"Page {target} of {count}", exact=True)).to_be_visible()
            click(page, "Previous page")
            expect(button(page, "Add bookmark")).to_be_visible()
            click(page, "Bookmarks")
            page.get_by_role("button", name=f"Page {target}").first.click()
            expect(button(page, "Remove bookmark")).to_be_visible()
            click(page, "Remove bookmark")
            expect(button(page, "Add bookmark")).to_be_visible()
            click(page, "Close book")
            expect(button(page, "Resume" if width < 900 else "Continue reading")).to_be_visible()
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
