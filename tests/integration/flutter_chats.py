"""Exercise the server's thread store. Only the disposable thread may change."""
import re
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, expect_no_composer, open_reader, reading_server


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

        def composer():
            if width < 600:
                expect_no_composer(page)
            else:
                expect(page.get_by_role("textbox", name=re.compile("^Ask (anything|about)")).first).to_be_visible()

        def chat_menu():
            if width < 600:
                box = saved.bounding_box()
                page.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
                page.mouse.down()
                expect(button(page, "Rename")).to_be_visible()
                page.mouse.up()
                page.wait_for_timeout(350)
            else:
                click(page, "More for " + title)

        page.on("request", lambda r: writes.append(r.method) if "/ai/" in r.url and r.method != "GET" else None)
        try:
            click(page, "Close book")
            click(page, "Back")
            click(page, "Chats")
            if width >= 600:
                expect(page).to_have_url(re.compile("#/ask$"))
                page.reload()
                accessible(page)
                composer()
                click(page, "All chats")
            expect(page).to_have_url(re.compile("#/chats$"))
            saved = page.get_by_role("button", name=re.compile("^Ferry crossing, (Pinned, )?" + ("The Lantern" if width < 600 else "Ask")))
            expect(saved).to_be_visible()
            chat_menu()
            click(page, "Pin" if width < 600 else "Pin to the top")
            assert wp.request(path, session=reader)[0]["thread"]["pinned"]
            saved.click()
            composer()
            expect(page).to_have_url(re.compile("#/chats/" + thread["id"] + "$"))
            page.reload()
            accessible(page)
            expect(button(page, "The Lantern, Another book" if width < 600 else "Don’t include The Lantern")).to_be_visible()
            # The other session changes this thread while its screen stays
            # open. No question or model request is needed for this event.
            changed = "Return ferry"
            if width < 600:
                click(page, "All chats")

            def titled(name):
                # A phone keeps the title of an unanswered chat in its list.
                if width < 600:
                    return page.get_by_role("button", name=re.compile(f"^{name}, "))
                return page.get_by_role("banner", name=re.compile(rf"^{name}\b")).or_(
                    page.get_by_role("heading", name=re.compile(rf"^{name}\b"))).first

            wp.request(path, method="PATCH", body=dict(title=changed), session=reader)
            expect(titled(changed)).to_be_visible()
            wp.request(path, method="PATCH", body=dict(title=title), session=reader)
            expect(titled(title)).to_be_visible()
            if width >= 600:
                click(page, "Don’t include The Lantern")
                click(page, "Choose a model")
                click(page, "Close")
                click(page, "Back")
            chat_menu()
            click(page, "Unpin")
            assert not wp.request(path, session=reader)[0]["thread"].get("pinned", False)
            chat_menu()
            if width >= 600:
                click(page, "Delete chat")
            click(page, "Delete")
            expect(saved).to_have_count(0)
            if width < 600:
                # A phone offers Undo for a few seconds before it tells the server.
                expect(button(page, "Chat deleted Undo")).to_be_visible()
                expect(button(page, "Chat deleted Undo")).to_have_count(0, timeout=12000)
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
