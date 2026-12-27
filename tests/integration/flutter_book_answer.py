"""Hide Study on a disposable server, preserving the real /ask handler."""
from browser import expect, sync_playwright
from flutter_reader import NOTE, button, click, older_notes, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS


def verify(engine, width, height):
    errors, requests = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers='block')

        def old_server(route):
            """An app can be newer than its server. This server's answer names no reading limit, as the book has no place yet."""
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
            for label in (WORDS.clientCloseBook, WORDS.commonBack, WORDS.appTabNotes):
                click(page, label)
            older_notes(page)
            click(page, NOTE)
            asks_a_model("POST /api/v2/books/{id}/study", "POST /api/v2/books/{id}/ask")
            page.get_by_role("tab", name=WORDS.aiFeatureExplain).or_(button(page, WORDS.aiFeatureExplain)).first.click()
            for _ in range(40):
                if len(requests) == 3:
                    break
                page.wait_for_timeout(150)
            expect(button(page, WORDS.studyReadPassage)).to_be_visible()
            assert [name for name, _ in requests] == ["prepare", "study", "ask"]
            assert requests[2][1] == {
                "noteId": requests[0][1]["noteId"],
                "question": "Explain the first passage in plain language. Why does it matter?",
            }
            click(page, WORDS.studyReadPassage)
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.studyReadPassage)).to_be_visible()
            assert len(requests) == 3
            assert not errors, errors
            print(engine.name, "original note explanation and passage return passed", flush=True)
        except Exception:
            print([name for name, _ in requests], page.locator("body").aria_snapshot()[-1250:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
