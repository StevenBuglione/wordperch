"""No provider. Simulated signed explanation and restoration via the Kotlin server."""
from contextlib import contextmanager
import json
import re
from unittest.mock import patch
from playwright.sync_api import expect, sync_playwright
from flutter_approval import lab, review_window
from flutter_reader import accessible, button, click


def open_note(page):
    page.get_by_role("button", name=re.compile("^Chapter 1 ")).first.click()
    expect(button(page, "Read passage")).to_be_visible()
    expect(button(page, "Practice")).to_be_visible()
    with page.expect_response("**/books/*/intelligence/run") as first:
        click(page, "Explain")
    assert first.value.ok


def verify(browser, models):
    with lab.preview(browser, False, flutter=True, notes=models, highlight=not models) as session:
        page, host, wp, reader, device, bridge = session
        errors, writes = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: writes.append(r.url.split("/")[-1])
                if r.method == "POST" and "/intelligence/" in r.url else None)
        if not models:
            page.set_viewport_size({"width": 402, "height": 874})
        accessible(page)
        try:
            if models:
                click(page, "Start practice")
                click(page, "Open sample note")
            open_note(page)
            if models:
                click(page, "Practice models")
                click(page, "Sample B")
            else:
                click(page, "My computer")
            expect(button(page, "Send for approval")).to_be_visible()
            assert writes == ["prepare", "run"], writes
            with page.expect_response("**/books/*/intelligence/prepare") as prepared:
                click(page, "Send for approval")
            assert prepared.value.ok
            request = prepared.value.request.post_data_json
            assert set(request) == {"operationId", "noteId", "mode", "choice"}
            expect(page.get_by_role("heading", name="Waiting for approval")).to_be_visible()
            line = host.receive()
            assert line.startswith("REVIEW ")
            review = json.loads(line[7:])
            assert review["model"] == ("Sample B" if models else "Practice reader")
            assert lab.pending(wp, reader, device, review)

            @contextmanager
            def interact(browser, request, live, highlight, *, flutter):
                assert flutter
                assert not live and highlight != models and review == request
                with review_window(browser, request, False, highlight, flutter=True) as dialog:
                    accessible(dialog)
                    click(dialog, "Allow once")
                    assert dialog.evaluate("window.wpReview.decision") is True
                    yield dialog

            with patch.object(lab, "review_window", interact):
                lab.prompt(browser, page, host, wp, reader, device, review, flutter=True)
            expect(page.get_by_role("heading", name="Your explanation")).to_be_visible()
            with page.expect_response("**/books/*/intelligence/save") as saved:
                click(page, "Save to Notes")
            assert saved.value.ok and saved.value.request.post_data_json["operationId"] == request["operationId"]
            page.get_by_role("button", name=re.compile("Read passage in chapter")).first.click()
            click(page, "Close book")
            expect(page.get_by_role("heading", name="Your explanation")).to_be_visible()
            expect(page.get_by_text("Saved", exact=True).last).to_be_visible()
            assert writes == ["prepare", "run"] * 2 + ["save", "restore", "restore"], writes
            click(page, "Done")
            expect(button(page, "Practice")).to_be_visible()
            assert not errors
            print(browser.browser_type.name, review["model"], "approved, saved, cited, reopened without regeneration", flush=True)
        except Exception:
            print(writes, page.locator("body").aria_snapshot()[:1330], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for engine in (browsers.chromium, browsers.webkit):
            with engine.launch() as browser:
                for models in (True, False):
                    verify(browser, models)
