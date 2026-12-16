"""Hide Study on a disposable Kotlin server, preserving the real /ask handler."""
from playwright.sync_api import expect, sync_playwright
from flutter_reader import button, click, focus_field, open_reader, reading_server


def verify(engine, width, height):
    errors, requests = [], []
    with reading_server(flutter=True) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers='block')

        def old_server(route):
            req = route.request
            if req.post_data_json.get("mode") == "progress":
                return route.continue_()
            kind = req.url.rsplit("/", 1)[-1]
            requests.append((kind, req.post_data_json))
            if kind == "ask":
                return route.continue_()
            route.fulfill(status=404, json={"code": "not_found"})

        for path in ("intelligence/prepare", "study", "ask"):
            page.route("**/books/*/" + path, old_server)
        try:
            for label in ("Close book", "Back", "Notebook", "Chapter 1 The Lantern", "Edit note"):
                click(page, label)
            field = page.get_by_role("textbox", name="Answer")
            focus_field(page, field)
            page.keyboard.press("ControlOrMeta+Home")
            page.keyboard.type("Draft. ")
            click(page, "Explain")
            expect(button(page, "Read passage")).to_be_visible()
            assert [name for name, _ in requests] == ["prepare", "study", "ask"]
            assert requests[2][1] == {
                "noteId": requests[0][1]["noteId"],
                "question": "Explain the first passage in plain language. Why does it matter?",
            }
            assert "Draft" not in str(requests)
            click(page, "Read passage")
            click(page, "Close book")
            expect(button(page, "Read passage")).to_be_visible()
            click(page, "Done")
            focus_field(page, field)
            expect(field).to_have_value("Draft. Jory promised to keep it lit until morning.")
            assert len(requests) == 3
            assert not errors, errors
            print(engine.name, "original note explanation, passage return and draft passed", flush=True)
        except Exception:
            print([name for name, _ in requests], page.locator("body").aria_snapshot()[-1250:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
