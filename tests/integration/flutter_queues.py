"""Interrupted submissions on loopback with a fresh server per engine."""
from contextlib import contextmanager
import json
import re

from browser import expect, sync_playwright

from flutter_contract import reading_server
from flutter_home import SIZES
from flutter_reader import NOTE, accessible, button, click, older_notes, open_reader


def open_note(page):
    """The Notebook opens on its front page. A reload may come back to the note itself."""
    everything = page.get_by_role("button", name=re.compile("^All highlights and notes"))
    editing, listed = button(page, "Edit note"), button(page, NOTE)
    editing.or_(listed).or_(everything).first.wait_for()
    if editing.count():
        return
    if not listed.count():
        older_notes(page)
    click(page, NOTE)


def grade(page):
    click(page, "Close book")
    click(page, "Back")
    click(page, "Notebook")
    older_notes(page)
    click(page, "Notebook tools")
    click(page, "Review cards")
    click(page, "Show answer")
    attempts = []

    def observe(request):
        if request.url.endswith("/notebook/review"):
            attempts.append(request.post_data_json)

    page.on("request", observe)
    page.context.set_offline(True)
    page.get_by_role("button", name=re.compile("^Got it")).first.click()
    expect(page.get_by_text("Saved on this device. Waiting to sync.").last).to_be_visible()
    page.wait_for_timeout(400)
    prefix = 'wordperch.cards.waiting.'
    key = page.evaluate("prefix => Object.keys(localStorage).find(k => k.startsWith(prefix))", prefix)
    assert key.startswith(prefix + page.url.split("/reader/")[0] + ".reader.")
    saved, = json.loads(page.evaluate("key => localStorage.getItem(key)", key))
    assert set(saved) == {"operationId", "reviewId", "revision", "recalled"}
    assert attempts and all(item == saved for item in attempts)
    # Stop the old document before the online event can race the new one.
    destination = page.url
    page.goto("about:blank")
    page.context.set_offline(False)
    with kept(page, "**/notebook/review") as replays:
        page.goto(destination)
        accessible(page)
        page.wait_for_function("key => localStorage.getItem(key) === null", arg=key)
    sent, status, body = replays[0]
    assert status == 200 and sent == saved, replays
    assert body["due"] is False


@contextmanager
def kept(page, pattern):
    """Each write to [pattern] as (body sent, status, body answered). The reader may move on before a response's
    body is read through page.expect_response, so these are answered through a route that keeps them."""
    replies = []

    def keep(route):
        response = route.fetch()
        if route.request.method != "GET":
            replies.append((route.request.post_data_json, response.status, response.json()))
        route.fulfill(response=response)

    page.route(pattern, keep)
    try:
        yield replies
    finally:
        page.unroute(pattern, keep)


def compare_edits(page, wp, book):
    _, other = wp.sign_in()
    open_note(page)
    click(page, "Edit note")
    field = page.get_by_role("textbox", name="Answer")
    field.click()
    expect(field).to_have_value(re.compile("Jory promised"))
    page.keyboard.press("Control+Home")
    page.keyboard.type("On this device. ")
    expect(field).to_have_value(re.compile("On this device"))
    page.context.set_offline(True)
    click(page, "Save")
    expect(page.locator("flt-semantics-host").get_by_text("Waiting to sync", exact=True)).to_be_visible()
    # The open edit stays in view on every screen size.
    initial = page.viewport_size
    for width, height in SIZES.values():
        page.set_viewport_size({"width": width, "height": height})
        expect(page.get_by_role("button", name="Back to notes", exact=True)).to_be_visible()
        expect(page.locator("flt-semantics-host").get_by_text("Waiting to sync", exact=True)).to_be_in_viewport()
        expect(page.get_by_text(re.compile("On this device")).last).to_be_in_viewport()
    page.set_viewport_size(initial)
    prefix = "wordperch.notes.waiting."
    key = page.evaluate("prefix => Object.keys(localStorage).find(k => k.startsWith(prefix))", prefix)
    assert key.startswith(prefix + wp.origin + ".reader.")
    stored, = json.loads(page.evaluate("key => localStorage.getItem(key)", key))
    assert stored["kind"] == "change" and stored["bookId"] == book
    assert "On this device." in stored["body"] and "Jory promised" in stored["body"]
    path = "notes/" + stored["id"]
    updated, _ = wp.request(path, method="PATCH", body={"body": "From the other device.",
                            "expectedRevision": stored["expectedRevision"]}, session=other)
    # Stop the old document before the online event can race the new one.
    destination = page.url
    page.goto("about:blank")
    page.context.set_offline(False)
    with page.expect_response(lambda r: r.request.method == "PATCH" and r.url.endswith(path)) as conflict:
        page.goto(destination)
        accessible(page)
    assert conflict.value.status == 409
    page.wait_for_function("key => JSON.parse(localStorage.getItem(key))[0].conflict", arg=key)
    open_note(page)
    # Flutter also reads the sentence aloud from a live region outside the page's own elements.
    expect(page.locator("flt-semantics-host").get_by_text("Changed elsewhere. Edit to compare", exact=True)).to_be_visible()
    click(page, "Edit note")
    expect(page.get_by_text("From the other device.").last).to_be_visible()
    expect(page.get_by_text(re.compile("On this device")).last).to_be_visible()
    with kept(page, "**" + path) as saves:
        click(page, "Keep mine")
        page.wait_for_function("key => localStorage.getItem(key) === null", arg=key)
    sent, status, body = saves[-1]
    assert status == 200 and sent["expectedRevision"] == updated["revision"], saves
    assert body["body"] == stored["body"]


def run():
    with sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit):
            with reading_server() as (wp, book):
                errors = []
                browser = engine.launch()
                try:
                    # The queues live in localStorage and the reader reloads only online; without the service
                    # worker, page.route sees the replays (kept).
                    page = open_reader(browser, wp.origin, 1240, 882, errors, service_workers="block")
                    grade(page)
                    compare_edits(page, wp, book)
                    assert not errors, errors
                    print(engine.name, "verified interrupted review and note, replay and conflict resolution", flush=True)
                finally:
                    browser.close()


if __name__ == "__main__":
    run()
