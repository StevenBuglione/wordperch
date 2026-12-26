"""Interrupted submissions on loopback with a fresh server per engine."""
from contextlib import contextmanager
import json
import re

from browser import expect, sync_playwright

from flutter_contract import reading_server
from flutter_home import SIZES
from flutter_reader import accessible, click, older_notes, open_reader
from wording import WORDS


def grade(page):
    click(page, WORDS.clientCloseBook)
    click(page, WORDS.commonBack)
    click(page, WORDS.appTabNotes)
    older_notes(page)
    click(page, WORDS.clientNotebookTools)
    click(page, WORDS.clientReviewCards)
    click(page, WORDS.clientShowAnswer)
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
    older_notes(page)
    click(page, "Chapter 1 The Lantern")
    click(page, WORDS.notesEditNote)
    field = page.get_by_role("textbox", name=WORDS.talkAnswer)
    field.click()
    expect(field).to_have_value(re.compile("Jory promised"))
    page.keyboard.press("Control+Home")
    page.keyboard.type("On this device. ")
    expect(field).to_have_value(re.compile("On this device"))
    page.context.set_offline(True)
    click(page, WORDS.commonSave)
    expect(page.locator("flt-semantics-host").get_by_text(WORDS.notesWaitingToSync, exact=True)).to_be_visible()
    click(page, WORDS.notesBackToList)
    expect(page.locator("flt-semantics-host").get_by_text("1 note waiting to sync", exact=True)).to_be_visible()
    click(page, "Chapter 1 The Lantern")
    # The open note stays in view in a window of any size.
    initial = page.viewport_size
    for width, height in SIZES.values():
        page.set_viewport_size({"width": width, "height": height})
        expect(page.get_by_role("button", name=WORDS.notesBackToList, exact=True)).to_have_count(1)
        expect(page.locator("flt-semantics-host").get_by_text(WORDS.notesWaitingToSync, exact=True)).to_be_in_viewport()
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
    older_notes(page)
    click(page, "Chapter 1 The Lantern")
    # Flutter also reads the sentence aloud from a live region outside the page's own elements.
    expect(page.locator("flt-semantics-host").get_by_text(WORDS.notesChangedElsewhere, exact=True)).to_be_visible()
    click(page, WORDS.notesEditNote)
    expect(page.get_by_text("From the other device.").last).to_be_visible()
    expect(page.get_by_text(re.compile("On this device")).last).to_be_visible()
    with kept(page, "**" + path) as saves:
        click(page, WORDS.notesCompareKeepMine)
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
