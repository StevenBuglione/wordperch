"""Verify study shortcuts against a temporary Kotlin server and a synthetic library."""
import argparse
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
from secrets import token_urlsafe
import shutil
import sqlite3
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_reader import accessible
import intelligence_demo as demo
from tv_study import CHAPTER, EXPLANATION, RECAP, seed


def check_profile_guard(wp, book, reader):
    """Use only the disposable library, including during the pre-deployment citation check."""
    wrong = {"X-WordPerch-Reader": "someone-else"}
    lookup = f"me/intelligence?book={book}"
    before = wp.request(lookup, session=reader)[0]
    wp.request(lookup, session=reader, extra_headers=wrong, status=403)
    wp.request("me/intelligence/usage", session=reader, extra_headers=wrong, status=403)
    wp.request("me/intelligence", method="PATCH", session=reader, extra_headers=wrong, status=403,
               body={"revision": before.get("revision", 0), "settings": {"defaultModel": "source"}})
    wp.request(f"me/books/{book}/intelligence", method="PUT", session=reader, extra_headers=wrong, status=403,
               body={"revision": before.get("bookRevision", 0), "private": True})
    assert wp.request(lookup, session=reader)[0] == before


@contextmanager
def saved_study(*, with_position=False, keep_place=True, flutter=False):
    """Grade up to a self-check on one reader, then let a different client resume it.

    keep_place: the walkthrough only reviews citations, so the reading position must not move. A walkthrough
    that reads in the cited passage for a while (turning the iPhone sideways) passes False.
    """
    with demo.fixture_server(compare=True, flutter=flutter) as (tmp, books, server, _, env, wp):
        books.epub = demo.sample_publication(CHAPTER)
        books.inferences = []

        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book, started = seed(tmp / "db", wp, reader)
            check_profile_guard(wp, book, reader)
            if with_position:
                # Simulate a place saved by the first device well before the citation.
                with closing(sqlite3.connect(tmp / "db/wordperch.sqlite3")) as db:
                    [(person, edition, href)] = db.execute(
                        "SELECT DISTINCT principal_id, edition_id, href FROM reader_note WHERE book_id=?", (book,)
                    ).fetchall()
                position, _ = wp.request(f"editions/{edition}/progress", method="PUT", session=reader,
                    extra_headers={"Idempotency-Key": token_urlsafe(24), "WordPerch-Reader": person, "If-None-Match": "*"},
                    body={"href": href, "offset": 21})
                assert position["offset"] == 21 and position["revision"] == 1
            questions = started["questions"]
            # Stop before the first typed answer, which a pick can't grade. Missing words now offer a
            # word bank (#112), so a quiz may have none: then grade all but the last question.
            pending = next((i for i, q in enumerate(questions) if i > 0 and len(q["options"]) == 1), len(questions) - 1)
            assert pending > 0, "The synthetic quiz needs at least two questions"
            for index in range(pending):
                wp.request(f"books/{book}/study", body=dict(mode="grade", session=started["session"],
                           index=index, picks=questions[index]["correct"]), session=reader, binary=True)

            def snapshot():
                with closing(sqlite3.connect(tmp / "db/wordperch.sqlite3")) as db:
                    [(state,)] = db.execute("SELECT state FROM reader_study WHERE book_id=?", (book,)).fetchall()
                    notes = db.execute("""SELECT id, body, quote, href, start_offset, end_offset FROM reader_note
                                           WHERE book_id=? ORDER BY id""", (book,)).fetchall()
                    checkpoints = db.execute("SELECT * FROM reading_checkpoint ORDER BY principal_id, edition_id").fetchall()
                return json.loads(state)["active"], notes, checkpoints, wp.request("me/intelligence/usage", session=reader)[0]

            before = snapshot()
            assert before[0]["session"] == started["session"] and len(before[0]["results"]) == pending
            assert len(before[1]) == 3
            assert len(before[2]) == int(with_position)
            # A native client checks the resumed question by its place and the start of its prompt, whatever its kind.
            yield wp, env["WORDPERCH_PORT"], f"{pending + 1} of {len(questions)}", questions[pending]["prompt"][:40]
            after = snapshot()
            assert not books.inferences and before[3] == after[3], "Unexpected inference or usage change"
            assert before[0] == after[0], "The original quiz or grades changed"
            assert before[1] == after[1], "The saved notes or their citations changed"
            assert not keep_place or before[2] == after[2], ("Reviewing the citation moved the reading position",
                                          [[row[3:5] for row in state[2]] for state in (before, after)])
        finally:
            demo.stop(process)


def exercise(browser, wp, reader, out, sizes, *, touch=True, citation_only=False):
    # WebKit keeps the screen's short edge across resizes. A resized phone remains a phone.
    screen = dict(width=sizes[0][0], height=sizes[0][1])
    context = browser.new_context(viewport=screen, screen=screen, service_workers="block",
                                  has_touch=touch, reduced_motion="reduce")
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(15000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, requests = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: requests.append(r.method) if "/intelligence/" in r.url else None)
        page.goto(wp.origin + "/reader/#/")
        # Flutter builds its accessibility tree, which every check below reads, only once asked to.
        accessible(page)

        def capture(name):
            if out:
                if browser.browser_type.name == "webkit":
                    page.screenshot()
                    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
                page.screenshot(path=out / f"{browser.browser_type.name}-{name}.png")

        def button(name):
            return page.get_by_role("button", name=name)

        button("Resume quiz").wait_for()
        for width, height in sizes:
            page.set_viewport_size(dict(width=width, height=height))
            page.wait_for_timeout(550)
            if width == 320:
                page.mouse.move(width // 2, height // 2)
                page.mouse.wheel(0, 440)
                page.wait_for_timeout(600)
            capture(str(width))
            for label in ["Resume quiz", "1 card due", "Saved explanation", "Saved recap"]:
                control = button(label)
                control.wait_for()
                bounds = control.bounding_box()
                assert bounds and bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width + 1, (width, label, bounds)
                assert bounds["y"] >= 0 and bounds["y"] + bounds["height"] <= height + 1, (height, label, bounds)
                assert bounds["height"] >= 44, (width, label, bounds)
            if width == 320:
                page.mouse.wheel(0, -1000)
                page.wait_for_timeout(500)

        for label, body in [("Saved recap", RECAP), ("Saved explanation", EXPLANATION)]:
            if touch:
                button(label).tap(force=True)
            else:
                button(label).click(force=True)
            page.get_by_role("heading", name=body, exact=True).wait_for()
            button("Read passage").wait_for()
            page.wait_for_timeout(350)
            capture(f"{sizes[0][0]}-{label.split()[1]}")
            if sizes[-1] == (402, 874):
                # The compact detail hides navigation. Its last 69 points are empty
                # in this fixture. WebKit used to leave the old tab icons on screen.
                bar = dict(x=0, y=805, width=402, height=69)
                assert demo.brightness(page, bar) < .005, "Stale tab bar over the note"
        assert not errors and not requests, (errors, requests)

        # Follow the ordinary reader path, with no personal connector installed.
        # Canceling setup must use the original operation, even when motion is reduced.
        def activate(control):
            if touch:
                control.tap(force=True)
            else:
                control.click(force=True)

        if citation_only or sizes[0] == (834, 1194):
            # At the end of this short chapter, the cited paragraph cannot scroll to
            # the top of the portrait tablet. Wait past the reader's autosave debounce.
            page.set_viewport_size(screen)
            page.wait_for_timeout(500)
            activate(page.get_by_role("button", name="Read passage", exact=True).first)
            page.wait_for_url(wp.origin + "/reader/#/reader/*")
            page.get_by_text("Mara left the old iron key with Jory by the river.", exact=False).first.wait_for()
            page.wait_for_timeout(3000)
            capture("portrait-citation")
            page.go_back()
            page.get_by_role("heading", name=EXPLANATION, exact=True).wait_for()
            if citation_only:
                assert not errors and not requests, (errors, requests)
                return
            page.set_viewport_size(dict(width=sizes[-1][0], height=sizes[-1][1]))
            page.wait_for_timeout(500)

        def check_picker():
            # On a stale canvas the passage is still painted where the button should
            # be. In the fixture its serif lines fill 13–14% of this box, the button 6–8%.
            ink = demo.brightness(page, picker.bounding_box())
            assert .03 < ink < .11, ("Sources only not painted", ink)

        with page.expect_response("**/books/*/intelligence/run") as explained:
            activate(page.get_by_role("tab", name="Explain", exact=True))
        assert explained.value.ok
        original = explained.value.request.post_data_json
        picker = button("Sources only").first
        picker.wait_for()
        page.wait_for_timeout(400)
        capture(f"{sizes[0][0]}-source")
        check_picker()
        writes = []
        page.on("request", lambda r: writes.append(r) if r.method == "POST" else None)
        activate(picker)
        page.wait_for_url(wp.origin + "/reader/#/settings/intelligence")
        back = button("Back to explanation")
        back.wait_for()
        privacy = page.get_by_role("switch", name="Keep this book private")
        privacy.wait_for()
        assert privacy.get_attribute("aria-checked") == "false"
        bounds = privacy.bounding_box()
        assert bounds and bounds["height"] >= 44 and bounds["y"] + bounds["height"] <= sizes[-1][1], bounds
        page.wait_for_timeout(500)
        capture(f"{sizes[0][0]}-settings")
        # This server offers no AI accounts, so the one list says so. A provider such as ChatGPT has its own row only
        # when the server offers it: the browser's device-only "Personal accounts" previews went with #27 (4dd09683).
        page.get_by_text("None available", exact=True).wait_for()
        assert not button("ChatGPT").count()
        # A page under Intelligence opens and comes back without writing anything.
        activate(button("Recent activity").first)
        empty = page.get_by_text("No recent requests", exact=True)
        empty.wait_for()
        page.wait_for_timeout(300)
        capture(f"{sizes[0][0]}-activity")
        bounds = empty.bounding_box()
        assert demo.brightness(page, bounds) * bounds["width"] > 22, "Recent activity did not paint"
        page.go_back()
        back.wait_for()
        page.wait_for_timeout(350)
        assert not writes and page.url == wp.origin + "/reader/#/settings/intelligence"
        with page.expect_response("**/books/*/intelligence/restore") as restored:
            activate(back)
        assert restored.value.ok and restored.value.request.post_data_json == original
        page.wait_for_url(wp.origin + "/reader/#/notebook")
        button("Read passage in chapter").first.wait_for()
        picker.wait_for()
        page.wait_for_timeout(500)
        capture(f"{sizes[0][0]}-returned")
        check_picker()
        assert [r.url.split("/")[-1] for r in writes] == ["restore"]
        if not touch:
            # Simulate an edit arriving from another device during setup. Leave the
            # shared synthetic library unchanged for the checkpoint checks below.
            def newer(route):
                response = route.fetch()
                data = response.json()
                for note in data["notes"]:
                    note["revision"] = note.get("revision", 0) + 1
                route.fulfill(response=response, json=data)

            activate(picker)
            back.wait_for()
            page.route("**/api/v2/notebook", newer)
            page.go_back()
            page.get_by_text("The original note changed or is no longer available.", exact=True).wait_for()
            capture("changed-note")
            assert len(writes) == 1 and not picker.count()
            page.unroute("**/api/v2/notebook", newer)

            book = explained.value.url.split("/books/")[1].split("/")[0]
            check_book_privacy(page, wp, reader, book, capture)
            assert [r.url.split("/")[-1] for r in writes[1:]] == ["prepare", "run", "restore", "restore"]
        assert not errors
    finally:
        context.close()


def check_book_privacy(page, wp, reader, book, capture):
    """Exercise the desktop switch, conflict resolution and read-only recovery."""
    def activate(control):
        control.click(force=True)

    def button(name):
        return page.get_by_role("button", name=name)

    def stale_tab(route):
        route.continue_(headers={**route.request.headers, "x-wordperch-reader": "someone-else"})

    privacy = page.get_by_role("switch", name="Keep this book private")
    picker = button("Sources only").first
    back = button("Back to explanation")
    path = f"me/books/{book}/intelligence"
    lookup = f"me/intelligence?book={book}"
    person = wp.request("me", session=reader)[0]["id"]
    # A second session changes the policy before the first tab taps its switch.
    _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    changes = []
    page.on("request", lambda r: changes.append(r) if r.method == "PUT" and r.url.endswith(path) else None)
    page.reload()
    accessible(page)
    page.get_by_role("heading", name=EXPLANATION, exact=True).wait_for()
    page.wait_for_timeout(350)
    activate(page.get_by_role("tab", name="Explain", exact=True))
    picker.wait_for()
    page.wait_for_timeout(350)
    page.route("**/" + lookup, stale_tab, times=1)
    activate(picker)
    page.get_by_text("Your profile changed.", exact=False).wait_for()
    assert not privacy.count() and not button("Recent activity").count()
    capture("profile-changed")
    activate(button("Retry"))
    privacy.wait_for()
    with page.expect_response("**/me/intelligence/usage") as usage:
        activate(button("Recent activity"))
    assert usage.value.ok and usage.value.request.headers.get("x-wordperch-reader") == person
    page.get_by_role("heading", name="Recent activity", exact=True).wait_for()
    page.go_back()
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "false"
    wp.request(path, session=peer, method="PUT", body={"revision": 0, "private": True})
    with page.expect_response("**/" + lookup) as rechecked:
        with page.expect_response("**/" + path) as conflict:
            activate(privacy)
    assert conflict.value.status == 409 and rechecked.value.ok
    assert rechecked.value.request.headers.get("x-wordperch-reader") == person
    page.get_by_text("Privacy changed on another device.", exact=False).wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 1
    page.wait_for_timeout(350)
    capture("privacy-conflict")
    activate(back)
    picker.wait_for()
    page.wait_for_timeout(350)
    activate(picker)
    page.get_by_role("heading", name="Choose a model").wait_for()
    page.wait_for_timeout(400)
    capture("private-book")
    assert not button("Models and privacy").count()
    assert page.url == wp.origin + "/reader/#/notebook"
    assert privacy.get_attribute("aria-checked") == "true"
    activate(privacy)
    confirm = button("Use usual settings")
    confirm.wait_for()
    page.wait_for_timeout(350)
    capture("privacy-confirm")
    activate(page.get_by_role("button", name="Cancel", exact=True))
    confirm.wait_for(state="detached")
    assert len(changes) == 1
    activate(privacy)
    with page.expect_response("**/" + path) as relaxed:
        activate(confirm)
    assert relaxed.value.ok
    page.get_by_role("heading", name="Choose a model").wait_for(state="detached")
    picker.wait_for()
    page.wait_for_timeout(350)
    activate(picker)
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "false"

    # Lose the response after the server has applied the switch. No second PUT.
    def lose_receipt(route):
        assert route.fetch().ok
        route.abort()

    page.route("**/" + path, lose_receipt, times=1)
    with page.expect_response("**/" + lookup):
        activate(privacy)
    page.get_by_text("Checked the current setting on your server.").wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 3
    assert all(r.headers.get("x-wordperch-reader") == person for r in changes)
    latest = wp.request(lookup, session=peer)[0]
    assert latest["bookPrivate"] and latest["bookRevision"] == 3
    # Fail both the change and the recovery read. Recovery must stay read-only.
    activate(privacy)
    confirm.wait_for()
    for width, height in [(402, 874), (1194, 834), (1440, 900)]:
        page.set_viewport_size(dict(width=width, height=height))
        page.wait_for_timeout(450)
        assert confirm.is_visible() and privacy.get_attribute("aria-checked") == "true"
        assert len(changes) == 3
        capture(f"privacy-resize-{width}")
    page.route("**/" + path, lambda route: route.abort(), times=1)
    page.route("**/" + lookup, lambda route: route.abort(), times=1)
    activate(confirm)
    retry = button("Check privacy")
    retry.wait_for()
    assert not privacy.count() and len(changes) == 4
    capture("privacy-offline")
    activate(retry)
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 4
    assert wp.request(lookup, session=peer)[0]["bookRevision"] == 3
    # A stale tab with a different active reader can only recheck its original profile.
    activate(privacy)
    page.route("**/" + path, stale_tab, times=1)
    with page.expect_response("**/" + path) as stale:
        activate(confirm)
    assert stale.value.status == 403
    page.get_by_text("Your profile changed.", exact=False).wait_for()
    assert not privacy.count() and len(changes) == 5
    capture("privacy-stale")
    activate(retry)
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 5
    activate(back)
    picker.wait_for()


def run(out, webkit, citation_only=False):
    from playwright.sync_api import sync_playwright

    with saved_study(with_position=citation_only) as (wp, _, _, _), sync_playwright() as p:
        _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        browser = p.webkit.launch() if webkit else p.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        try:
            if citation_only:
                exercise(browser, wp, peer, out, [(834, 1194)], citation_only=True)
            else:
                exercise(browser, wp, peer, out, [(402, 874), (320, 568), (874, 402), (402, 874)])
                exercise(browser, wp, peer, out, [(834, 1194), (1194, 834)])
                exercise(browser, wp, peer, out, [(1440, 900)], touch=False)
            engine = browser.browser_type.name, browser.version
        finally:
            browser.close()
    # Report success only after saved_study has checked the server's durable state.
    print("Verified citation and reading position" if citation_only else "Verified saved study shortcuts", *engine)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Python assertions must be enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--webkit", action="store_true")
    parser.add_argument("--citation-only", action="store_true", help="Check the tablet citation before deployment")
    args = parser.parse_args()
    os.umask(0o077)
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    run(args.screens, args.webkit, args.citation_only)
