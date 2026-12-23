"""Exercise the server's thread store. Only the disposable thread may change."""
import re
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        base = "me/ai/threads"
        title = "Ferry crossing"
        thread, _ = wp.request(base, body=dict(mode="ask", book=book, title=title), session=reader)
        path = base + "/" + thread["id"]
        writes = []

        def allowed(method):
            return method, "/api/v2/" + path

        page = open_reader(browser, wp.origin, width, height, errors,
                           allowed_ai_writes={allowed("PATCH"), allowed("DELETE")})
        page.on("request", lambda r: writes.append(r.method) if "/ai/" in r.url and r.method != "GET" else None)
        try:
            click(page, "Close book")
            click(page, "Back")
            click(page, "Chats")
            expect(page).to_have_url(re.compile("#/ask$"))
            page.reload()
            accessible(page)
            expect(page.get_by_role("textbox", name=re.compile("^Ask (anything|about)")).first).to_be_visible()
            click(page, "All chats")
            expect(page).to_have_url(re.compile("#/chats$"))
            saved = page.get_by_role("button", name=re.compile("^Ferry crossing, Ask"))
            expect(saved).to_be_visible()
            click(page, "More for " + title)
            click(page, "Pin to the top")
            assert wp.request(path, session=reader)[0]["thread"]["pinned"]
            saved.click()
            expect(page.get_by_role("textbox", name=re.compile("^Ask (anything|about)")).first).to_be_visible()
            expect(page).to_have_url(re.compile("#/chats/" + thread["id"] + "$"))
            page.reload()
            accessible(page)
            expect(button(page, "Don’t include The Lantern")).to_be_visible()
            # The other session changes this thread while its screen stays
            # open. No question or model request is needed for this event.
            changed = "Return ferry"
            wp.request(path, method="PATCH", body=dict(title=changed), session=reader)
            expect(page.get_by_role('banner', name=re.compile('^'+changed+r'\b')).or_(page.get_by_role('heading', name=re.compile('^'+changed+r'\b'))).first).to_be_visible()
            wp.request(path, method="PATCH", body=dict(title=title), session=reader)
            expect(page.get_by_role('banner', name=re.compile('^'+title+r'\b')).or_(page.get_by_role('heading', name=re.compile('^'+title+r'\b'))).first).to_be_visible()
            click(page, "Don’t include The Lantern")
            click(page, "Choose a model")
            click(page, "Close")
            click(page, "Back")
            click(page, "More for " + title)
            click(page, "Unpin")
            assert not wp.request(path, session=reader)[0]["thread"].get("pinned", False)
            click(page, "More for " + title)
            click(page, "Delete chat")
            click(page, "Delete")
            expect(saved).to_have_count(0)
            assert not wp.request(base, session=reader)[0].get("threads")
            assert writes == ["PATCH", "PATCH", "DELETE"], writes
            assert not errors, errors
            print(engine.name, "reader history, pin, reload, streamed title, context, unpin and delete passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-900:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
