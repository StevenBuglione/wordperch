"""Browser navigation on a synthetic library. No user or provider data."""
import re
from urllib.parse import quote

from browser import expect, sync_playwright
from flutter_reader import (NOTE, accessible, button, click, hold, note_errors, older_notes, reading_modes, reading_server,
                            sign_in)
from wording import WORDS


def verify(browser, width, height):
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
            # The book waits above Library while another tab is open, and Back still closes it first.
            click(page, "The Lantern")
            at(item)
            click(page, "Notebook")
            at("#/notebook")
            click(page, "Library")
            at(item)
            expect(button(page, "Book actions")).to_be_visible()
            back()
            at("#/library")
            back()
            at("#/")
            forward()
            at("#/library")
            click(page, "The Lantern")
            at(item)
            click(page, "Library")
            at("#/library")
            # Enter a fresh hash while the reader is saving its checkpoint.
            # The tab must appear even with a detail route beneath the reader.
            click(page, "The Lantern")
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            page.goto(reader + "#/notebook")
            at("#/notebook")
            older_notes(page)
            expect(button(page, NOTE)).to_be_visible()
            page.reload()
            accessible(page)
            older_notes(page)
            expect(button(page, NOTE)).to_be_visible()
            at("#/notebook")
            # A phone opens a book's notes from the Notebook tab, so Back returns there first.
            back()
            expect(button(page, WORDS.pagesNew)).to_be_visible()
            expect(button(page, NOTE)).to_have_count(0)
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
            # Search lists the book that was opened, not the letters that found it. Holding it offers to clear them all.
            recent = button(page, f"The Lantern, {WORDS.libraryKindBook}")
            expect(recent).to_be_visible()
            hold(page, recent, button(page, WORDS.libraryClearRecent))
            click(page, WORDS.libraryClearRecent)
            expect(recent).to_have_count(0)
            page.goto(reader + "#/settings/accessibility")
            expect(page.get_by_role("heading", name=WORDS.phoneThemeText)).to_be_visible()
            solid = page.get_by_role("switch", name=WORDS.settingsReduceTransparency, exact=False)
            solid.click()
            expect(solid).to_be_checked()
            page.reload()
            accessible(page)
            expect(solid).to_be_checked()
            assert not errors, errors
            print(browser.browser_type.name, "deep links, Back, Forward, overlay, tabs, display setting and reload passed", flush=True)
        finally:
            page.context.close()


# A finger from the left edge, as Flutter hears it. A browser's own swipe can't be made from a test.
DRAG = """async ([from, to, y]) => {
    const view = document.querySelector('flutter-view'), start = performance.now();
    const send = (kind, x) => view.dispatchEvent(new PointerEvent(kind, {pointerId: 7, pointerType: 'touch',
        isPrimary: true, bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y,
        buttons: kind === 'pointerup' ? 0 : 1, button: kind === 'pointermove' ? -1 : 0}));
    send('pointerdown', from);
    for (let step = 1; step <= 12; step++) {
        await new Promise(requestAnimationFrame);
        send('pointermove', from + (to - from) * step / 12);
    }
    send('pointerup', to);
}"""

# What a browser says when it has already shown its own swipe.
SWIPED = """() => {
    window.swipesRead = 0;
    Object.defineProperty(PopStateEvent.prototype, 'hasUAVisualTransition',
        {configurable: true, get() { window.swipesRead++; return true; }});
}"""


def verify_swipe(browser):
    """In a browser only the browser's swipe goes back, by one step."""
    with reading_server() as (wp, book):
        context = browser.new_context(viewport=dict(width=402, height=874), has_touch=True)
        page = context.new_page()
        page.set_default_timeout(9000)
        errors = []
        note_errors(context, wp.origin, errors)
        reader = wp.origin + "/reader/"
        item = reader + "#/book/" + quote(book, safe="")
        try:
            page.goto(reader)
            accessible(page)
            sign_in(page)
            click(page, "Start reading")
            click(page, "Library")
            expect(page).to_have_url(reader + "#/library")
            click(page, "The Lantern")
            expect(page).to_have_url(item)
            expect(button(page, "Book actions")).to_be_visible()
            steps = page.evaluate("history.length")
            page.evaluate(DRAG, [3, 330, 400])
            page.wait_for_timeout(700)
            expect(page).to_have_url(item)
            expect(button(page, "Book actions")).to_be_visible()
            assert page.evaluate("history.length") == steps
            page.evaluate(SWIPED)
            page.evaluate("history.back()")
            expect(page).to_have_url(reader + "#/library")
            expect(button(page, "Book actions")).to_have_count(0)
            assert page.evaluate("window.swipesRead") > 0
            page.wait_for_timeout(700)
            expect(page).to_have_url(reader + "#/library")
            page.evaluate("history.forward()")
            expect(page).to_have_url(item)
            expect(button(page, "Book actions")).to_be_visible()
            page.evaluate("history.back()")
            expect(page).to_have_url(reader + "#/library")
            page.evaluate("history.back()")
            expect(page).to_have_url(reader + "#/")
            assert not errors, errors
            print(browser.browser_type.name, "a drag from the edge stays, and the browser's swipe goes one step", flush=True)
        finally:
            context.close()


if __name__ == "__main__":
    with sync_playwright() as p, p.chromium.launch() as chrome, p.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(chrome, 402, 874)
        verify(webkit, 402, 874)
        verify_swipe(chrome)
        verify_swipe(webkit)
