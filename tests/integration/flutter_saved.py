"""Saved books use the existing Kotlin device index, file names and checkpoints."""
import re
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
SAVED = "JSON.parse(localStorage.getItem('wordperch.saved.books'))?.[0]"


def verify(browser, comic=False):
    fixture = {"publication": FIXTURES / "comics/sky-harbor-1.cbz"} if comic else {}
    with reading_server(flutter=True, **fixture) as (wp, book):
        errors = []
        page = open_reader(browser, wp.origin, 402, 874, errors)
        try:
            click(page, "Close book")
            expect(button(page, "Start")).to_be_visible()
            click(page, "Details")
            page.get_by_role("switch", name=re.compile("Keep on this device")).first.click()
            page.wait_for_function(f"() => {{const e = {SAVED}; return e && !e.automatic}}")
            entry = page.evaluate(SAVED)
            assert entry["bookId"] == book and entry["bytes"] > 100
            assert entry.get("pages", 0) == (10 if comic else 0)
            page.wait_for_function("() => navigator.serviceWorker?.controller != null")
            page.context.set_offline(True)
            page.reload()
            accessible(page)
            expect(page.get_by_text("Saved on this device", exact=True)).to_be_visible()
            page.get_by_role("button", name=re.compile("The Lantern")).first.click()
            expect(button(page, "Next page" if comic else "Reading mode")).to_be_visible()
            if comic:
                click(page, "Next page")
            else:
                page.keyboard.press("PageDown")
                page.wait_for_timeout(350)
            if comic:
                expect(page.get_by_role("img", name="Page 2 of 10", exact=True)).to_be_visible()
            click(page, "Close book")
            page.wait_for_function(f"() => {SAVED}?.placeUnsent === true")
            page.context.set_offline(False)
            with page.expect_response(lambda r: r.request.method == "PUT" and r.url.endswith("/progress")) as saved:
                click(page, "Try again")
            assert saved.value.ok
            checkpoint = saved.value.json()
            assert checkpoint["revision"] > 0
            page.wait_for_function(f"() => {SAVED}?.placeUnsent === false")
            # Only the static shell can enter Cache Storage, never book or API data.
            cached = page.evaluate('''async () => {
              const cachesHere = (await caches.keys()).filter(n => n.startsWith("wordperch-flutter-shell-"));
              const keys = await Promise.all(cachesHere.map(async n => (await caches.open(n)).keys()));
              return keys.flat().map(k => k.url);
            }''')
            assert cached and all(url.startswith(wp.origin + "/reader/") and "?" not in url for url in cached)
            click(page, "Back")
            click(page, "Library")
            if page.viewport_size["width"] < 600:
                click(page, "More filters")
            click(page, "Saved")
            page.get_by_role("button", name=re.compile("The Lantern")).first.click()
            expect(button(page, "Next page" if comic else "Reading mode")).to_be_visible()
            click(page, "Close book")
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
        verify(chrome)
        verify(webkit, comic=True)
