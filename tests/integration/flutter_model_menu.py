"""Exercise the real consent state on a temporary account. No provider or generation."""
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors = []
    with reading_server(flutter=True) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        terms = wp.origin + "/reader/?terms=openrouter"
        state = wp.origin + "/api/v2/me/intelligence"
        writes = []
        page.on("request", lambda r: writes.append(r.url) if r.method == "PATCH" else None)

        def visit():
            page.goto("about:blank")
            with page.expect_response(lambda r: r.url == state and r.request.method == "GET") as read:
                page.goto(terms)
                accessible(page)
            assert read.value.ok
            return read.value.json()

        try:
            before = visit()
            expect(button(page, "Use free models")).to_be_visible()
            assert not writes
            assert "terms=" not in page.url
            click(page, "Not now")
            assert not writes
            assert visit()["revision"] == before["revision"]
            with page.expect_response(lambda r: r.url == state and r.request.method == "PATCH") as save:
                click(page, "Use free models")
            assert save.value.ok, save.value.status
            assert save.value.request.post_data_json["revision"] == before["revision"]
            assert save.value.request.headers.get("x-wordperch-reader")
            after = visit()
            assert after["settings"].pop("openRouterFreeAcceptedAt") > 0
            before["settings"].pop("openRouterFreeAcceptedAt", None)
            assert before["settings"] == after["settings"]
            click(page, "Done")
            assert writes == [state]
            assert not errors, errors
            print(engine.name, "phone consent link, cancellation, acceptance and reload passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-820:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
