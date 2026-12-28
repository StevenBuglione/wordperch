"""A library key can fail and be replaced without ending a WordPerch session or losing what waits to be sent."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import json
import os
import re
from time import time
from uuid import uuid4

from answers import answered
from browser import expect, sync_playwright
from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from flutter_reader import accessible, button, click, focus_field
from unified_library import account, add, books, upstream
from wording import WORDS


def submit(page, path, key, status):
    field = page.get_by_role("textbox").last
    focus_field(page, field)
    page.keyboard.press("Control+a")
    page.keyboard.press("Backspace")
    page.keyboard.insert_text(key)
    with answered(page, lambda r: r.request.method == "PUT" and r.url.endswith("/" + path)) as response:
        click(page, WORDS.optionsAiConnectButton)
    assert response.value.status == status
    assert key not in response.value.text()
    assert key not in page.url


KEPT = "wordperch."
NEITHER_START_NOR_NOTE = re.compile("/api/v2/(?!me$|me/preferences|me/diagnostics|books/[^/]+/notes)")
QUEUES = "queues => queues.map(queue => localStorage.getItem(queue))"


def left_behind(wp, session, reader_id, title):
    """What an app has kept that was away: a note, a finished book and the place in another."""
    book = books(wp, session, [title])[title]
    edition = wp.request(f"books/{book}/prepare", body={}, session=session)[0]["editionId"]
    note = {"id": str(uuid4()), "href": "chapter-1.xhtml", "start": 0, "end": 8, "quote": "A lamp i",
            "body": "Whose lamp is it?", "chapter": 1}
    owner = f"{wp.origin}.reader.{reader_id}"
    return book, edition, note, {
        KEPT + "notes.waiting." + owner: json.dumps([
            {"kind": "add", "bookId": book, "id": note["id"], "input": note, "operation": str(uuid4())}]),
        KEPT + "places.left." + owner: json.dumps([
            {"bookId": book, "editionId": edition, "operation": str(uuid4()), "href": "chapter-1.xhtml", "offset": 35,
             "revision": 0, "order": ["chapter-1.xhtml"]}]),
        KEPT + "places.left.finished." + owner: json.dumps([{"bookId": book, "at": int(time()), "over": True}]),
    }


def plant(page, queues):
    """The way the app writes when the browser has no database: it then takes these over at its next start."""
    page.evaluate("queues => Object.entries(queues).forEach(([k, v]) => localStorage.setItem(k, v))",
                  {**queues, KEPT + "offline.alone": "1"})


def arrived(page, wp, session, book, edition, note, queues):
    page.wait_for_function("queues => queues.every(q => (localStorage.getItem(q) ?? '[]') === '[]')", arg=list(queues))
    found = wp.request(f"books/{book}/notes", session=session)[0]["notes"]
    assert [(n["id"], n["body"]) for n in found] == [(note["id"], note["body"])], found
    place = wp.request(f"editions/{edition}/progress", session=session)[0]
    assert (place["href"], place["offset"], place["revision"]) == ("chapter-1.xhtml", 35, 1), place
    finishes = [row for row in wp.request("me/stats", session=session)[0]["books"] if row["bookId"] == book]
    assert len(finishes) == 1 and len(finishes[0]["finishes"]) == 1, finishes


def check(browser, wp, invitation, owner, server):
    path = account(add(wp, owner, server))
    session = reader(wp, "Alex", invitation)
    initial = wp.request("me", session=session)[0]["id"]
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.set_default_timeout(18000)
    errors = []

    def failed(error):
        # WebKit says this about a request that was under way when the check left the page.
        if "due to access control checks" not in str(error):
            errors.append(error.name)

    page.on("pageerror", failed)
    page.on("request", lambda r: errors.append("key in URL") if "synthetic-" in r.url else None)
    name, value = session.split("=", 1)
    page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
    page.goto(wp.origin + "/reader/")
    accessible(page)
    button(page, WORDS.accessLibraryConnect).wait_for()
    expect(button(page, "Connect your Kavita account")).to_have_count(0)
    expect(button(page, WORDS.phoneYourServer)).to_have_count(0)
    click(page, WORDS.accessLibraryConnect)
    click(page, "Connect library")
    submit(page, path, "synthetic-invalid", 401)
    expect(page.get_by_text("The library declined this key.", exact=False).first).to_be_visible(timeout=10000)
    submit(page, path, "synthetic-reader", 200)
    click(page, WORDS.libraryStart)
    button(page, WORDS.libraryLibrary).wait_for()
    book, edition, note, queues = left_behind(wp, session, initial, server.name)
    stored = []
    page.on("response", lambda r: r.ok and r.url.endswith(("/notes", "/progress", "/marks"))
            and r.request.method != "GET" and stored.append(r.url.rsplit("/", 1)[1]))
    plant(page, queues)
    # The open app, or a question the server still has under way, would find out about the key before the note is sent.
    page.goto("about:blank")
    page.wait_for_timeout(1500)
    # The note has to be the first to meet the refused key. After any other question the server answers "no library",
    # and a note was never lost over that.
    held = []
    page.route(NEITHER_START_NOR_NOTE, lambda route: route.continue_() if held is None else held.append(route))
    server.keys.remove("synthetic-reader")
    with answered(page, lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as refused:
        page.goto(wp.origin + "/reader/")
        accessible(page)
    assert refused.value.status == 503, refused.value.status
    assert refused.value.json()["because"] == "upstream_key_rejected", refused.value.json()
    waiting, held = held, None
    for route in waiting:
        route.continue_()
    expect(page.get_by_text(WORDS.waitsForLibrary).first).to_be_attached()
    if pictures := os.environ.get("PICTURES"):
        page.screenshot(path=f"{pictures}/waits-{browser.browser_type.name}.png")
    # Now the server knows, so the app opens on the page that asks for a new key.
    page.reload()
    accessible(page)
    recovery = button(page, WORDS.libraryReconnect).or_(button(page, WORDS.settingsYourLibraries))
    recovery.first.wait_for()
    assert wp.request("me", session=session)[0]["id"] == initial
    assert wp.request("me/libraries", session=session)[0]["libraries"][0]["state"] == "needs_relink"
    assert all(json.loads(kept) for kept in page.evaluate(QUEUES, list(queues)))
    recovery.first.click()
    click(page, "Reconnect this library")
    server.keys.add("synthetic-reader")
    submit(page, path, "synthetic-reader", 200)
    assert wp.request("me/libraries", session=session)[0]["libraries"][0]["state"] == "linked"
    assert wp.request("me", session=session)[0]["id"] == initial
    arrived(page, wp, session, book, edition, note, queues)
    assert sorted(stored) == ["marks", "notes", "progress"], stored
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with standalone() as (wp, invitation, owner, _), upstream("Aurora") as server, sync_playwright() as pw:
        with pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) as browser:
            check(browser, wp, invitation, owner, server)
    print("Independent browser session survived rejected, revoked and replaced library keys")
