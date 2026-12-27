"""Saved books use the device index, file names and checkpoints."""
import re
from pathlib import Path

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
SAVED = "JSON.parse(localStorage.getItem('wordperch.saved.books'))?.[0]"
# How many entries the report that couldn't be sent holds.
KEPT = """() => Object.keys(localStorage).filter(k => k.startsWith("wordperch.diagnostics."))
  .map(k => JSON.parse(localStorage.getItem(k))).find(r => r.batch)?.inBatch ?? 0"""


def verify_auto(browser):
    with reading_server() as (wp, book):
        errors = []
        page = open_reader(browser, wp.origin, 402, 874, errors)
        context = page.context
        try:
            page.wait_for_function(f"() => {SAVED}?.automatic === true")
            assert page.evaluate(SAVED)["bookId"] == book
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.libraryStart)).to_be_visible()
            page.close()
            page = context.new_page()
            requests = []
            page.on("request", lambda req: requests.append(req.url))
            page.goto(wp.origin + "/reader/")
            accessible(page)
            click(page, "The Lantern")
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            assert any("/manifest" in r for r in requests)
            assert not any("/blocks/" in r for r in requests)
            assert not errors, errors
            print(browser.browser_type.name, "reopened with a fresh manifest and no text requests", flush=True)
        finally:
            context.close()


def verify(browser, comic=False):
    fixture = {"publication": FIXTURES / "comics/sky-harbor-1.cbz"} if comic else {}
    with reading_server(**fixture) as (wp, book):
        errors = []
        page = open_reader(browser, wp.origin, 402, 874, errors)
        try:
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.libraryStart)).to_be_visible()
            click(page, WORDS.libraryDetails)
            page.get_by_role("switch", name=re.compile("Keep on this device")).first.click()
            page.wait_for_function(f"() => {{const e = {SAVED}; return e && !e.automatic}}")
            entry = page.evaluate(SAVED)
            assert entry["bookId"] == book and entry["bytes"] > 100
            assert entry.get("pages", 0) == (10 if comic else 0)
            page.wait_for_function("() => navigator.serviceWorker?.controller != null")
            page.context.set_offline(True)
            page.reload()
            assert page.evaluate(KEPT) > 0, "The report the reload cut off was lost."
            accessible(page)
            expect(page.get_by_text(WORDS.libraryHomeSavedHere, exact=True)).to_be_visible()
            page.get_by_role("button", name=re.compile("The Lantern")).first.click()
            expect(button(page, WORDS.tvRemoteNextPage if comic else WORDS.clientReadingMode)).to_be_visible()
            if comic:
                click(page, WORDS.tvRemoteNextPage)
            else:
                page.keyboard.press("PageDown")
                page.wait_for_timeout(350)
            if comic:
                expect(page.get_by_role("img", name="Page 2 of 10", exact=True)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            page.wait_for_function(f"() => {SAVED}?.placeUnsent === true")
            page.context.set_offline(False)
            with page.expect_response(lambda r: r.request.method == "PUT" and r.url.endswith("/progress")) as saved:
                click(page, WORDS.commonTryAgain)
            assert saved.value.ok
            # WebKit doesn't keep this answer's body, so ask the server what it holds.
            assert wp.request(saved.value.url.split("/api/v2/")[1], session=wp.reader_session)[0]["revision"] > 0
            page.wait_for_function(f"() => {SAVED}?.placeUnsent === false")
            # Only the static shell can enter Cache Storage, never book or API data.
            cached = page.evaluate('''async () => {
              const cachesHere = (await caches.keys()).filter(n => n.startsWith("wordperch-flutter-shell-"));
              const keys = await Promise.all(cachesHere.map(async n => (await caches.open(n)).keys()));
              return keys.flat().map(k => k.url);
            }''')
            assert cached and all(url.startswith(wp.origin + "/reader/") and "?" not in url for url in cached)
            click(page, WORDS.commonBack)
            click(page, WORDS.libraryLibrary)
            # A library of fewer than eight books shows only the books, without a heading for the saved ones.
            expect(page.get_by_role("heading", name=WORDS.libraryLibrary, exact=True)).to_be_visible()
            page.get_by_role("button", name=re.compile("The Lantern")).first.click()
            click(page, WORDS.libraryBookResume)
            expect(button(page, WORDS.tvRemoteNextPage if comic else WORDS.clientReadingMode)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            assert not errors, errors
            print(browser.browser_type.name, "comic" if comic else "text",
                  "saved, opened offline, turned page, replayed place", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[:700], errors, flush=True)
            raise
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify_auto(chrome)
        verify_auto(webkit)
        verify(chrome)
        verify(webkit, comic=True)
