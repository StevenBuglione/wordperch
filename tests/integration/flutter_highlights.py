"""Verify release Highlights with the disposable account's actual server note."""
import re
from urllib.parse import parse_qs, urlsplit

from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, focus_field, open_reader, reading_server
from wording import WORDS


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        requested = []

        def record(req):
            addr = urlsplit(req.url)
            if addr.path.endswith("/highlights"):
                requested.append(parse_qs(addr.query))

        page.on("request", record)
        try:
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/highlights")
            accessible(page)
            expect(button(page, WORDS.notesHighlightsExportLabel)).to_be_visible()
            field = page.get_by_role("textbox").first
            focus_field(page, field)
            page.keyboard.type("zzyyxx")
            expect(page.get_by_text(WORDS.notesHighlightsNoMatchTitle, exact=True)).to_be_visible()
            page.keyboard.press("ControlOrMeta+a")
            page.keyboard.type("Jory")
            expect(button(page, WORDS.notesHighlightsExportLabel)).to_be_visible()
            assert requested[-1] == {"q": ["Jory"]}, requested
            click(page, WORDS.notesHighlightsAllTags)
            page.get_by_role("checkbox", name="#flashcard", exact=True).click()
            expect(button(page, WORDS.notesHighlightsExportLabel)).to_be_visible()
            assert requested[-1] == {"q": ["Jory"], "tag": ["flashcard"]}, requested
            for md in (True, False):
                click(page, WORDS.notesHighlightsExportLabel)
                if not md:
                    page.get_by_role("button", name=re.compile("^CSV")).click()
                with page.expect_download() as file:
                    click(page, WORDS.notesExportDownload)
                raw = file.value.path().read_text()
                assert "Jory" in raw
                assert file.value.suggested_filename.endswith(".md" if md else ".csv")
                assert page.url.endswith("#/highlights")
            page.get_by_role("button", name=re.compile("Jory")).first.click()
            expect(button(page, WORDS.clientCloseBook)).to_be_visible()
            assert "Jory" not in page.url and "flashcard" not in page.url
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.notesHighlightsExportLabel)).to_be_visible()
            click(page, WORDS.libraryNotes)
            expect(button(page, WORDS.clientNotebookTools)).to_be_visible()
            assert page.url.endswith("#/notebook") and not errors, errors
            print(engine.name, "highlight search, tag, Markdown, CSV, opening and returning passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1040:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1210, 828)
        verify(pw.webkit, 402, 874)
