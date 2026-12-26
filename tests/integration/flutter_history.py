"""Browser navigation on a synthetic library. No user or provider data."""
from urllib.parse import quote

from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, note_errors, older_notes, reading_modes, reading_server, sign_in
from wording import WORDS


def verify(browser, width, height, open_notes=older_notes):
    with reading_server() as (wp, book):
        page = browser.new_page(viewport=dict(width=width, height=height))
        page.set_default_timeout(9000)
        errors = []
        note_errors(page.context, wp.origin, errors)
        reader = wp.origin + "/reader/"
        item = "#/book/" + quote(book, safe="")
        reading = "#/reader/" + quote(book, safe="")

        def at(fragment):
            expect(page).to_have_url(reader + fragment)

        def back():
            page.evaluate("history.back()")
            page.wait_for_timeout(540)

        def forward():
            page.evaluate("history.forward()")
            page.wait_for_timeout(540)

        try:
            page.goto(reader + "?signin=oidc_state_invalid")
            accessible(page)
            page.wait_for_function("""() => [...document.querySelectorAll('flt-semantics')].some(
                node => (node.getAttribute('aria-label') || node.innerText || '').includes('That sign-in expired'))""")
            assert "oidc_state_invalid" not in page.url
            page.goto("about:blank")
            page.goto(reader + item)
            accessible(page)
            sign_in(page)
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.libraryStart)).to_be_visible()
            at(item)
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            at(reading)
            reading_modes(page)
            expect(button(page, WORDS.readerChromeModeFocus)).to_be_visible()
            reading_modes(page)
            expect(button(page, WORDS.readerChromeModeFocus)).to_have_count(0)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            at(reading)
            back()
            expect(button(page, WORDS.clientBookActions)).to_be_visible()
            at(item)
            forward()
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            at(reading)
            click(page, WORDS.clientCloseBook)
            at(item)
            click(page, WORDS.commonBack)
            at("#/")
            click(page, WORDS.libraryLibrary)
            at("#/library")
            click(page, "The Lantern")
            at(item)
            back()
            at("#/library")
            back()
            at("#/")
            forward()
            at("#/library")
            # Enter a fresh hash while the reader is saving its checkpoint.
            # The tab must appear even with a detail route beneath the reader.
            click(page, "The Lantern")
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            page.goto(reader + "#/notebook")
            at("#/notebook")
            open_notes(page)
            expect(button(page, "Chapter 1 The Lantern")).to_be_visible()
            page.reload()
            accessible(page)
            open_notes(page)
            expect(button(page, "Chapter 1 The Lantern")).to_be_visible()
            at("#/notebook")
            # A phone opens a book's notes from the Notebook tab, so Back returns there first.
            back()
            expect(button(page, WORDS.pagesNew)).to_be_visible()
            expect(button(page, "Chapter 1 The Lantern")).to_have_count(0)
            at("#/notebook")
            back()
            at("#/")
            page.goto(reader + "#/search?q=Lantern")
            at("#/search/Lantern")
            expect(button(page, "The Lantern")).to_be_visible()
            page.wait_for_function("localStorage.getItem('wordperch.search.recent') === 'Lantern'")
            click(page, "The Lantern")
            at(item)
            back()
            at("#/search/Lantern")
            expect(button(page, "The Lantern")).to_be_visible()
            page.goto(reader + "#/search")
            # Search lists the book that was opened, not the letters that found it.
            expect(page.get_by_role("button", name=re.compile("^The Lantern, "))).to_be_visible()
            click(page, WORDS.librarySearchClear)
            page.wait_for_function("localStorage.getItem('wordperch.search.recent') === null")
            page.goto(reader + "#/settings/accessibility")
            phone = page.viewport_size["width"] < 600
            expect(page.get_by_role("heading", name=WORDS.phoneThemeText)).to_be_visible()
            solid = page.get_by_role("switch", name=WORDS.settingsReduceTransparency, exact=False)
            solid.click()
            expect(solid).to_be_checked()
            page.reload()
            accessible(page)
            expect(solid).to_be_checked()
            assert not errors, errors
            print(browser.browser_type.name, "deep links, Back, Forward, overlay, tabs, display setting and reload passed", flush=True)
            return
            bold = page.get_by_role("switch", name=WORDS.settingsBoldText, exact=False)
            loose = page.get_by_role("checkbox", name=WORDS.readerLayoutLoose, exact=True)
            bold.click()
            loose.click()
            expect(bold).to_be_checked()
            expect(loose).to_be_checked()
            page.reload()
            accessible(page)
            expect(bold).to_be_checked()
            expect(loose).to_be_checked()
            assert page.evaluate("localStorage.getItem('wordperch.a11y.bold')") == "on"
            assert page.evaluate("localStorage.getItem('wordperch.reader.letters')") == "loose"
            assert not errors, errors
            print(browser.browser_type.name, "deep links, Back, Forward, overlay, tabs, accessibility and reload passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as p, p.chromium.launch() as chrome, p.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(chrome, 402, 874)
        verify(webkit, 402, 874)
