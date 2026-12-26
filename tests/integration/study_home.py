"""Verify study shortcuts against a temporary server and a synthetic library."""
import argparse
from contextlib import closing, contextmanager
import json
import os
import re
from pathlib import Path
from secrets import token_urlsafe
import shutil
import sqlite3
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_reader import accessible, note_errors
import intelligence_demo as demo
from tv_study import CHAPTER, EXPLANATION, RECAP, seed
from wording import WORDS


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
def saved_study(*, with_position=False, keep_place=True):
    """Grade up to a self-check on one reader, then let a different client resume it.

    keep_place: the walkthrough only reviews citations, so the reading position must not move. A walkthrough
    that reads in the cited passage for a while (turning the iPhone sideways) passes False.
    """
    with demo.fixture_server(compare=True) as (tmp, books, server, _, env, wp):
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
            _, reader = wp.join("reader")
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


def scroll_to(page, control):
    """Bring something further down the page into view. Flutter adds a row only when it comes near."""
    size = page.viewport_size
    page.wait_for_timeout(900)
    for _ in range(12):
        if control.count():
            break
        page.mouse.move(size["width"] / 2, size["height"] / 2)
        page.mouse.wheel(0, 300)
        page.wait_for_timeout(350)
    control.wait_for()
    page.wait_for_timeout(350)


def open_saved(page, body, press):
    """Open a saved note through the Notebook's list of all of them."""
    for name in (re.compile("^" + WORDS.readerNotebook), re.compile("^" + WORDS.pagesAll),
                 re.compile("^" + re.escape(body))):
        step = page.get_by_role("button", name=name).first
        scroll_to(page, step)
        press(step)
    page.get_by_role("heading", name=body, exact=True).wait_for()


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
        note_errors(context, wp.origin, errors)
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

        def sideways_phone(width, height):
            return screen["width"] < 600 and width > height

        button(WORDS.readerNotebook).first.wait_for()
        for width, height in sizes:
            page.set_viewport_size(dict(width=width, height=height))
            page.wait_for_timeout(550)
            if width == 320:
                page.mouse.move(width // 2, height // 2)
                page.mouse.wheel(0, 440)
                page.wait_for_timeout(600)
            capture(str(width))
            shortcuts = ["1 card due", "Saved explanation", "Saved recap"]
            if not sideways_phone(width, height):
                # Only a phone held sideways has study shortcuts on Home. Everywhere else the Notebook has them.
                assert not any(button(label).count() for label in shortcuts), (width, height)
                shortcuts = []
            for label in shortcuts:
                control = button(label)
                control.wait_for()
                bounds = control.bounding_box()
                assert bounds and bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width + 1, (width, label, bounds)
                assert bounds["y"] >= 0 and bounds["y"] + bounds["height"] <= height + 1, (height, label, bounds)
                assert bounds["height"] >= 44, (width, label, bounds)
            if width == 320:
                page.mouse.wheel(0, -1000)
                page.wait_for_timeout(500)

        # The card that is due waits in the Notebook, whatever the window.
        button(WORDS.readerNotebook).first.click(force=True)
        button(re.compile(re.escape(WORDS.pagesWorthOne))).first.wait_for()
        for label, body in [("Saved recap", RECAP), ("Saved explanation", EXPLANATION)]:
            # A saved item opens in the Notebook, so each one starts from Home.
            if page.url != wp.origin + "/reader/#/":
                page.goto(wp.origin + "/reader/#/")
                # The Notebook tab keeps its open page, so start over.
                page.reload()
                accessible(page)
            open_saved(page, body, lambda step: step.tap(force=True) if touch else step.click(force=True))
            button("Read passage").wait_for()
            page.wait_for_timeout(350)
            capture(f"{sizes[0][0]}-{label.split()[1]}")
            if sizes[-1] == (402, 874):
                # The compact detail hides navigation. Its last 69 points are empty
                # in this fixture. WebKit used to leave the old tab icons on screen.
                bar = dict(x=0, y=805, width=402, height=69)
                assert demo.painted(page, bar, lambda lit: lit < .005) < .005, "Stale tab bar over the note"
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
            activate(page.get_by_role("button", name=WORDS.studyReadPassage, exact=True).first)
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
            ink = demo.painted(page, picker.bounding_box(), lambda lit: .03 < lit < .11)
            assert .03 < ink < .11, ("Sources only not painted", ink)

        with page.expect_response("**/books/*/intelligence/run") as explained:
            activate(page.get_by_role("tab", name=WORDS.aiFeatureExplain, exact=True))
        assert explained.value.ok
        original = explained.value.request.post_data_json
        picker = button("Sources only").first
        picker.wait_for()
        page.wait_for_timeout(400)
        capture(f"{sizes[0][0]}-source")
        check_picker()
        writes = []
        # The app sends its own start and frame times to the reader's server.
        page.on("request", lambda r: writes.append(r) if r.method == "POST"
                and not r.url.endswith("/me/diagnostics/reports") else None)

        def asked():
            """Every request about an answer since the explanation, by its last part."""
            return [r.url.split("/")[-1] for r in writes if "/intelligence/" in r.url]

        open_settings(page, activate)
        back = page.get_by_role("button", name=WORDS.commonBack, exact=True)
        privacy = page.get_by_role("switch", name=WORDS.optionsPrivacyKeepPrivate)
        privacy.wait_for()
        assert privacy.get_attribute("aria-checked") == "false"
        bounds = privacy.bounding_box()
        assert bounds and bounds["height"] >= 44 and bounds["y"] + bounds["height"] <= sizes[-1][1], bounds
        title = page.get_by_role("heading", name=WORDS.settingsIntelligenceSummary, exact=True).bounding_box()
        assert bounds["y"] >= title["y"] + title["height"], ("The page starts under its title", title, bounds)
        page.wait_for_timeout(500)
        capture(f"{sizes[0][0]}-settings")
        # This server offers no AI accounts, and the page says so. A provider such as ChatGPT has its own row only
        # when the server offers it: the browser's device-only "Personal accounts" previews went with #27 (4dd09683).
        page.get_by_text("No model connected", exact=False).first.wait_for()
        assert not button("ChatGPT").count()
        # A page under Models and privacy opens and comes back without writing anything.
        listing = WORDS.phoneAiRequests
        activate(button(listing).first)
        empty = page.get_by_text(WORDS.settingsNoRecentRequests, exact=True)
        empty.wait_for()
        page.wait_for_timeout(300)
        capture(f"{sizes[0][0]}-activity")
        bounds = empty.bounding_box()
        # The sentence lights about 500 pixels at every size, however tall its row is. A stale canvas lights none.
        area = bounds["width"] * bounds["height"]
        lit = demo.painted(page, bounds, lambda share: share * area > 440) * area
        assert lit > 440, (f"{listing} did not paint", lit)
        page.go_back()
        privacy.wait_for()
        page.wait_for_timeout(350)
        assert not writes and page.url == wp.origin + "/reader/#/notebook"
        activate(back)
        picker.wait_for()
        page.wait_for_timeout(500)
        capture(f"{sizes[0][0]}-back")
        check_picker()
        assert not writes
        # Following the citation and coming back shows the first answer again instead of asking for another.
        def follow_citation():
            passage = button("Read passage").first
            passage.wait_for()
            activate(passage)
            page.wait_for_url(wp.origin + "/reader/#/reader/*")
            # On a phone the passage starts on the last line of a page and ends on the next.
            page.get_by_text("Mara left the old iron key", exact=False).first.wait_for()
            page.wait_for_timeout(500)

        follow_citation()
        with page.expect_response("**/books/*/intelligence/restore") as restored:
            page.go_back()
        assert restored.value.ok and restored.value.request.post_data_json == original
        page.wait_for_url(wp.origin + "/reader/#/notebook")
        button("Read passage").first.wait_for()
        picker.wait_for()
        page.wait_for_timeout(500)
        capture(f"{sizes[0][0]}-returned")
        check_picker()
        assert asked() == ["restore"]
        if not touch:
            # Simulate the server refusing the first answer because its note or passage changed on another device.
            # Leave the shared synthetic library unchanged for the checkpoint checks below.
            def changed(route):
                route.fulfill(status=409, json={"error": "intelligence_conflict"})

            follow_citation()
            page.route("**/books/*/intelligence/restore", changed)
            page.go_back()
            page.get_by_text("No new request was sent to a model.", exact=False).first.wait_for()
            capture("changed-note")
            assert asked() == ["restore", "restore"] and not picker.count()
            page.unroute("**/books/*/intelligence/restore", changed)

            book = explained.value.url.split("/books/")[1].split("/")[0]
            check_book_privacy(page, wp, reader, book, capture)
            assert asked()[2:] == ["prepare", "run"]
        assert not errors
    finally:
        context.close()


@contextmanager
def answered(page, url, answer):
    """Answer requests to url with answer until the block ends, and yield their methods.

    A route with times=1 is taken away the moment it answers. In WebKit that collides now and then with the app's next
    request, and Playwright reports "Route is already handled" when the browser closes.
    """
    methods = []

    def handle(route):
        methods.append(route.request.method)
        answer(route)

    page.route(url, handle)
    try:
        yield methods
    finally:
        page.unroute(url, handle)


def open_settings(page, activate):
    """Open the page about models and this book's privacy from the explanation's source menu."""
    activate(page.get_by_role("button", name=WORDS.settingsSourcesOnly).first)
    item = page.get_by_role("button", name=WORDS.settingsIntelligenceSummary, exact=True)
    item.wait_for()
    page.wait_for_timeout(350)
    activate(item)
    page.get_by_role("heading", name=WORDS.settingsIntelligenceSummary, exact=True).wait_for()


def check_book_privacy(page, wp, reader, book, capture):
    """Exercise the desktop switch, conflict resolution and read-only recovery."""
    def activate(control):
        control.click(force=True)

    def button(name):
        return page.get_by_role("button", name=name)

    def stale_tab(route):
        route.continue_(headers={**route.request.headers, "x-wordperch-reader": "someone-else"})

    # The page of settings and the picker of a model name the same switch differently.
    privacy = page.get_by_role("switch", name=re.compile("|".join(
        re.escape(name) for name in (WORDS.optionsPrivacyKeepPrivate, WORDS.libraryMenuKeepPrivate))))
    picker = button("Sources only").first
    back = page.get_by_role("button", name=WORDS.commonBack, exact=True)
    path = f"me/books/{book}/intelligence"
    lookup = f"me/intelligence?book={book}"
    person = wp.request("me", session=reader)[0]["id"]
    # A second session changes the policy before the first tab taps its switch.
    _, peer = wp.sign_in()
    changes = []
    page.on("request", lambda r: changes.append(r) if r.method == "PUT" and r.url.endswith(path) else None)

    def leave_settings():
        activate(back)
        picker.wait_for()
        page.wait_for_timeout(350)

    def open_private_picker():
        activate(picker)
        page.get_by_text(WORDS.composerPickModel, exact=True).wait_for()
        privacy.wait_for()
        page.wait_for_timeout(400)

    page.goto(wp.origin + "/reader/#/")
    page.reload()
    accessible(page)
    open_saved(page, EXPLANATION, activate)
    page.wait_for_timeout(350)
    activate(page.get_by_role("tab", name=WORDS.aiFeatureExplain, exact=True))
    picker.wait_for()
    page.wait_for_timeout(350)
    # A tab left open while the browser moved to another reader shows neither reader's settings.
    page.route(lambda url: "/me/intelligence" in url, stale_tab)
    open_settings(page, activate)
    page.get_by_text("Your profile changed.", exact=False).first.wait_for()
    page.wait_for_timeout(350)
    assert not privacy.count() and not button(WORDS.phoneAiRequests).count()
    capture("profile-changed")
    page.unroute_all()
    leave_settings()
    open_settings(page, activate)
    privacy.wait_for()
    with page.expect_response("**/me/intelligence/usage") as usage:
        activate(button(WORDS.phoneAiRequests))
    assert usage.value.ok and usage.value.request.headers.get("x-wordperch-reader") == person
    page.get_by_role("heading", name=WORDS.phoneAiRequests, exact=True).wait_for()
    page.go_back()
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "false"
    wp.request(path, session=peer, method="PUT", body={"revision": 0, "private": True})
    with page.expect_response("**/" + lookup) as rechecked:
        with page.expect_response("**/" + path) as conflict:
            activate(privacy)
    assert conflict.value.status == 409 and rechecked.value.ok
    assert rechecked.value.request.headers.get("x-wordperch-reader") == person
    page.get_by_text("Privacy changed on another device.", exact=False).first.wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 1
    page.wait_for_timeout(350)
    capture("privacy-conflict")
    leave_settings()
    open_private_picker()
    capture("private-book")
    assert not button(WORDS.settingsIntelligenceSummary).count()
    assert page.url == wp.origin + "/reader/#/notebook"
    assert privacy.get_attribute("aria-checked") == "true"
    activate(privacy)
    confirm = button(WORDS.optionsPrivacyUseUsual)
    confirm.wait_for()
    page.wait_for_timeout(350)
    capture("privacy-confirm")
    activate(page.get_by_role("button", name=WORDS.commonCancel, exact=True))
    confirm.wait_for(state="detached")
    assert len(changes) == 1
    activate(privacy)
    with page.expect_response("**/" + path) as relaxed:
        activate(confirm)
    assert relaxed.value.ok
    confirm.wait_for(state="detached")
    # Once the book isn't private, the picker offers the usual settings again.
    with page.expect_response("**/" + lookup):
        page.keyboard.press("Escape")
    picker.wait_for()
    page.wait_for_timeout(350)
    open_settings(page, activate)
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "false"

    # Lose the response after the server has applied the switch. No second PUT.
    def lose_receipt(route):
        assert route.fetch().ok
        route.abort()

    with answered(page, "**/" + path, lose_receipt) as lost:
        with page.expect_response("**/" + lookup):
            activate(privacy)
        page.get_by_text("Checked the current setting on your server.").first.wait_for()
    assert lost == ["PUT"], lost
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
    retry = button(WORDS.optionsPrivacyCheck)
    with (answered(page, "**/" + path, lambda route: route.abort()) as change,
          answered(page, "**/" + lookup, lambda route: route.abort()) as recovery):
        activate(confirm)
        retry.wait_for()
    assert (change, recovery) == (["PUT"], ["GET"]), (change, recovery)
    assert not privacy.count() and len(changes) == 4
    capture("privacy-offline")
    activate(retry)
    privacy.wait_for()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 4
    assert wp.request(lookup, session=peer)[0]["bookRevision"] == 3
    # A stale tab with a different active reader stops there. Opening the choice again rechecks its original profile.
    activate(privacy)
    with answered(page, "**/" + path, stale_tab) as refused:
        with page.expect_response("**/" + path) as stale:
            activate(confirm)
        assert stale.value.status == 403
        page.get_by_text("Your profile changed.", exact=False).first.wait_for()
    assert refused == ["PUT"], refused
    assert not privacy.count() and not retry.count() and len(changes) == 5
    capture("privacy-stale")
    leave_settings()
    open_private_picker()
    assert privacy.get_attribute("aria-checked") == "true" and len(changes) == 5
    assert wp.request(lookup, session=peer)[0]["bookRevision"] == 3
    page.keyboard.press("Escape")
    picker.wait_for()


def run(out, webkit, citation_only=False):
    from browser import sync_playwright

    with saved_study(with_position=citation_only) as (wp, _, _, _), sync_playwright() as p:
        _, peer = wp.sign_in()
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
