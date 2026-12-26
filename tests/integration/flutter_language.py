"""The reader keeps its UI language without touching books or user content."""
import re
from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server, settings
from wording import WORDS, Words

SPANISH = Words("es")


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def choose(label):
            name = re.compile(label)
            page.get_by_role("button", name=name).or_(page.get_by_role("checkbox", name=name)).first.click()

        def select(language, tag):
            with page.expect_response(lambda r: r.url.endswith("/me/preferences") and
                                      r.request.method == "PUT") as reply:
                choose("^" + language)
            assert reply.value.ok
            assert reply.value.request.post_data_json == {"values": {"ui.language": tag}}

        try:
            for label in (WORDS.clientCloseBook, WORDS.commonBack):
                click(page, label)
            settings(page)
            choose("^" + WORDS.phoneThemeText)
            choose("^" + WORDS.languageTitle)
            select("Español", "es")
            expect(page.get_by_role("heading", name=SPANISH.phoneThemeText)).to_be_visible()
            assert page.evaluate("localStorage.getItem('wordperch.ui.language')") == "es"
            if width < 600:
                click(page, SPANISH.commonBack)
                click(page, SPANISH.commonClose)
            click(page, SPANISH.appTabHome)
            expect(button(page, SPANISH.appTabHome)).to_be_visible()
            expect(button(page, SPANISH.appTabNotes)).to_be_visible()
            click(page, SPANISH.appTabLibrary)
            expect(button(page, "The Lantern")).to_be_visible()
            page.evaluate("localStorage.removeItem('wordperch.ui.language')")
            page.reload()
            accessible(page)
            expect(button(page, SPANISH.appTabLibrary)).to_be_visible()
            expect(button(page, "The Lantern")).to_be_visible()
            assert page.url.endswith("#/library")
            click(page, SPANISH.appTabHome)
            click(page, SPANISH.settingsAccount)
            choose("^" + SPANISH.phoneThemeText)
            choose("^" + SPANISH.languageTitle)
            select(SPANISH.languageDevice, "device")
            expect(page.get_by_role("heading", name=WORDS.phoneThemeText)).to_be_visible()
            assert page.evaluate("localStorage.getItem('wordperch.ui.language')") is None
            assert not errors, errors
            print(engine.name, "Spanish, unchanged title, server preference, device default passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1450:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
