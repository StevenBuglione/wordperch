"""Mark a synthetic book, then check that revisiting the URL only reads the mark."""
from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors, writes = [], []
    with reading_server(flutter=True) as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        page.on("request", lambda req: writes.append(req.post_data_json)
                if req.method == "PUT" and req.url.endswith("/marks") else None)
        try:
            click(page, "Close book")
            click(page, "Book actions")
            click(page, "Mark as finished")
            expect(button(page, "Back to Home")).to_be_visible()
            loved = page.get_by_role("checkbox", name="Loved it", exact=True)
            loved.click()
            expect(loved).to_be_checked()
            assert writes == [{"finished": True}, {"rating": "loved"}], writes
            assert "/finished/" in page.url
            page.reload()
            accessible(page)
            expect(loved).to_be_checked()
            assert len(writes) == 2, writes
            click(page, "Back to Home")
            expect(button(page, "Library")).to_be_visible()
            page.set_viewport_size({"width": 844, "height": 390})
            page.goto(wp.origin + "/reader/#/debrief/" + book + "/1")
            page.reload()
            accessible(page)
            expect(button(page, "Keep reading")).to_be_in_viewport()
            click(page, "Keep reading")
            assert len(writes) == 2 and not errors
            print(engine.name, "finish, rating, read-only reload, chapter review passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-900:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
