"""Original book Ask address, with a disposable library and no provider."""
from urllib.parse import quote, urlsplit
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors, questions = [], []
    with reading_server(flutter=True) as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        reader = wp.origin + "/reader/#/ask/" + quote(book, safe="")

        def record(request):
            if request.method == "POST" and urlsplit(request.url).path.endswith("/ask"):
                questions.append(request.post_data_json)

        page.on("request", record)
        try:
            click(page, "Close book")
            page.goto("about:blank")
            page.goto(reader + "/Who%20is%20Mara%3F")
            accessible(page)
            expect(button(page, "Characters")).to_be_visible()
            expect(page).to_have_url(reader)
            assert not questions
            click(page, "Characters")
            pin = "Pin to this book on this device"
            expect(button(page, pin)).to_be_visible()
            assert len(questions) == 1
            assert questions[0]["question"] == "Who are the characters so far?"
            assert set(questions[0]) == {"operationId", "question"}
            click(page, pin)
            expect(button(page, "Unpin view")).to_be_visible()
            click(page, "View options")
            click(page, "Duplicate")
            expect(page.get_by_role("button", name="View options", exact=True)).to_have_count(2)
            click(page, "View options")
            click(page, "Remove")
            click(page, "Refine")
            click(page, "Top 5")
            expect(button(page, "View options")).to_be_visible()
            assert len(questions) == 2
            assert questions[1]["question"] == "People so far top 5"
            assert questions[1]["previous"] == questions[0]["question"]
            assert questions[1]["operationId"] != questions[0]["operationId"]
            page.reload()
            accessible(page)
            expect(button(page, "Unpin view")).to_be_visible()
            click(page, "Unpin view")
            expect(button(page, "Unpin view")).to_have_count(0)
            assert len(questions) == 2
            assert not errors, errors
            print(engine.name, "book link, pin, duplicate, refine, reload, unpin passed", flush=True)
        except Exception:
            print(len(questions), page.locator("body").aria_snapshot()[-1420:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
