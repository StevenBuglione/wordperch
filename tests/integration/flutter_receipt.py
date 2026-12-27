"""A synthetic cached explanation over a real source run. No provider."""
import json
from browser import expect, sync_playwright

from flutter_reader import NOTE, button, choose_tab, click, older_notes, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS


def verify(engine, width, height):
    errors, reads, operations = [], [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")

        def cached(route):
            response = route.fetch()
            assert response.ok
            answer = json.loads(response.text().splitlines()[-1])
            assert answer["mode"] == "explain" and answer["sources"]
            answer["blocks"] = [{"kind": "Meaning", "text": "The promise matters to Jory.",
                                 "sources": [len(answer["sources"]) - 1], "ai": True}]
            operations.append(route.request.post_data_json["operationId"])
            route.fulfill(response=response, body=json.dumps(answer) + "\n")

        def read(route):
            req = route.request
            assert req.method == "GET" and req.headers.get("x-wordperch-reader")
            operation = req.url.split("/")[-1]
            reads.append(operation)
            route.fulfill(json={"id": operation, "model": "Fixture A", "requestedModel": "Fixture B",
                                "task": "explain", "state": "completed", "time": 1000000000,
                                "destination": "local", "provider": "ollama", "inputTokens": 1040})

        page.route("**/intelligence/run", cached)
        page.route("**/me/intelligence/usage/*", read)
        try:
            for label in (WORDS.clientCloseBook, WORDS.commonBack, WORDS.appTabNotes):
                click(page, label)
            older_notes(page)
            click(page, NOTE)
            asks_a_model("POST /api/v2/books/{id}/intelligence/run")
            choose_tab(page, WORDS.aiFeatureExplain)
            expect(button(page, WORDS.studyAboutAnswer)).to_be_visible()
            assert not reads
            click(page, WORDS.studyAboutAnswer)
            expect(page.get_by_text("1,040 in")).to_be_visible()
            expect(page.get_by_text("The provider answered with Fixture A. You chose Fixture B.")).to_be_visible()
            click(page, WORDS.commonDone)
            expect(button(page, WORDS.studyAboutAnswer)).to_be_visible()
            assert reads == operations and len(operations) == 1 and not errors, (reads, operations, errors)
            print(engine.name, "reader-scoped receipt, substituted model and return passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1500:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
