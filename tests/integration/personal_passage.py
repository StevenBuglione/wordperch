"""Production Wasm against an isolated personal library. No provider access in the fixture."""
import argparse
from contextlib import closing, contextmanager, nullcontext
import os
from pathlib import Path
import select
import shutil
import sqlite3
import subprocess
import sys

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo

QUOTE = "Elin handed the blue atlas to Rowan before the ferry sailed."


@contextmanager
def library(after_disable=None, *, flutter=False):
    with demo.fixture_server(compare=True, flutter=flutter) as (tmp, books, server, base, env, wp):
        books.epub = demo.sample_publication(("Earlier, a note was left on the dock.", QUOTE,
                                             "No later chapter may be sent with the passage."))
        env["WORDPERCH_PERSONAL_PASSAGES"] = "1"
        connector = demo.binary(tmp, "apps/connector", "wordperch-connector")

        def admin(command):
            return subprocess.check_output([server, "admin", command], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        proc = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, proc)
            wp.request("setup/claim", body=dict(code=owner, name="Personal"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})

            def open_book(book):
                return wp.request(f"books/{book}/prepare", method="POST", session=reader)[0]

            book = demo.synthetic_reading(tmp / "db", open_book=open_book, in_context=True, text=QUOTE,
                                          note_text="Who received the atlas?\n\nRowan.\n\n#flashcard")
            assert wp.request("me/intelligence?book=" + book, session=reader)[0]["personalPassages"]
            with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                [(profile,)] = db.execute("SELECT id FROM library_reader").fetchall()
            yield wp, reader, book, connector, base, profile
            if after_disable is not None:
                demo.stop(proc)
                del env["WORDPERCH_PERSONAL_PASSAGES"]
                proc = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                demo.wait_for_server(wp, proc)
                after_disable(wp, reader, book)
        finally:
            demo.stop(proc)


def signal(host, timeout=12):
    assert select.select([host.stdout], [], [], timeout)[0], "Desktop did not respond"
    line = host.stdout.readline().strip()
    assert line, "Desktop stopped"
    return line


def exercise(browser, wp, reader, book, host, shots, *, live=False):
    launch = signal(host)
    settings = wp.origin + "/reader/#/settings/intelligence"
    assert launch.startswith(settings + "?personal=") and launch.endswith(".reader")
    bridge = "http://127.0.0.1:" + launch.split("?personal=")[1].split(".")[0]
    context = browser.new_context(service_workers="block", viewport=dict(width=1440, height=900))
    context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
        (wp.origin + "/", bridge + "/")) else r.abort())
    name, value = reader.split("=", 1)
    context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    page = context.new_page()
    page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
    page.set_default_timeout(12000)
    errors, requests = [], []
    page.on("pageerror", lambda e: errors.append(e.name))

    def observe(r):
        if r.request.method == "POST" and r.url.startswith((wp.origin, bridge)):
            requests.append((r.url.split("/")[-1], r.status))
            if r.url == bridge + "/passage":
                assert set(r.request.post_data_json) <= {"step", "operation", "slot", "code", "reader"}
    page.on("response", observe)

    def shot(name):
        page.wait_for_timeout(450)
        page.screenshot(path=str(shots / (name + ".png")))

    def button(label):
        return page.get_by_role("button", name=label).first

    def click(label):
        control = button(label)
        control.wait_for()
        page.wait_for_timeout(350)
        control.click(force=True)

    def account(label, action):
        with page.expect_response(lambda r: r.url == bridge + "/account" and r.request.method == "POST" and
                                  r.request.post_data_json["action"] == action, timeout=200000 if live else 12000) as result:
            click(label)
        assert result.value.ok
        return result.value.json()

    def notes():
        page.goto(wp.origin + "/reader/#/notebook")
        control = page.get_by_role("tab", name="Explain", exact=True)
        control.wait_for()
        page.wait_for_timeout(400)
        with page.expect_response("**/books/*/intelligence/run") as result:
            control.click(force=True)
        assert result.value.ok
        button("Explain with ChatGPT").wait_for()

    def review(allow):
        with page.expect_response("**/books/*/intelligence/run", timeout=75000) as result:
            with page.expect_response("**/books/*/intelligence/prepare") as preview:
                click("Explain with ChatGPT")
            assert preview.value.ok
            plan = preview.value.json()
            assert plan["model"] == title and plan["billing"] == "chatgpt-plan"
            assert [s["quote"] for s in plan["preview"]["sources"]] == [QUOTE]
            assert signal(host) == "review"
            shot("approval")
            host.stdin.write("allow\n" if allow else "decline\n")
            host.stdin.flush()
        print("Approved" if allow else "Declined", result.value.status, flush=True)
        # The run response acknowledges a job. The heading and receipts check its outcome.
        assert result.value.ok
        return plan["operationId"]

    try:
        with page.expect_response(bridge + "/attach") as attached:
            page.goto(launch)
        assert attached.value.ok
        click("ChatGPT ChatGPT plan")
        print("Opening account", flush=True)
        connection = account("Continue with ChatGPT", "CONNECT")
        assert connection["state"] == "PLAN"
        if connection.get("notice") == "FIRST_PLAN":
            page.wait_for_timeout(600)
            page.keyboard.press("Escape")
        page.wait_for_timeout(500)
        menu = account("Preferred model", "LIST_MODELS")["models"]["rows"]
        title = next(row["title"] for row in menu if row["title"].lower() == ("gpt-6.1-sol" if live else "birch"))
        assert account(title, "PREFER_MODEL")["preferredModel"] == title
        print("Saved model", flush=True)
        if not live:
            shot("model")
        notes()
        shot("highlight")
        if not live:
            review(False)
            page.get_by_role("heading", name="Request declined").wait_for()
            assert wp.request("me/intelligence/usage", session=reader)[0] == []
            click("Done")
        operation = review(True)
        page.get_by_role("heading", name="Your explanation", exact=True).wait_for()
        page.get_by_text("Supporting passage", exact=False).first.wait_for()
        shot("explanation")
        with page.expect_response("**/books/*/intelligence/save") as saved:
            click("Save to Notes")
        assert saved.value.ok
        body = saved.value.request.post_data_json
        assert body["operationId"] == operation
        note = saved.value.json()["noteId"]
        replay = wp.request("books/" + book + "/intelligence/save", body=body, session=reader)[0]
        assert replay["noteId"] == note
        notes_list = wp.request("notebook", session=reader)[0]["notes"]
        assert len(notes_list) == 2
        kept = next(n for n in notes_list if n["id"] == note)
        assert kept["quote"] == QUOTE and kept["body"].endswith("\n\n#explanation")
        assert all(word in kept["body"].lower() for word in ("rowan", "atlas"))
        usage = wp.request("me/intelligence/usage", session=reader)[0]
        assert len(usage) == 1 and usage[0]["state"] == "completed"
        shot("saved")
        print("One receipt, one cited explanation, duplicate save suppressed", flush=True)
        click("Manage connection")
        page.wait_for_url(settings)
        click("ChatGPT ChatGPT plan")
        assert account("Sign out and revoke", "REVOKE")["notice"] == "REVOKED"
        assert signal(host) == "revoked"
        assert not errors, errors
        print("Verified in-app revocation", flush=True)
    except Exception:
        print("Steps", requests[-22:], errors, flush=True)
        if not live:
            shot("error")
            print(page.locator("body").aria_snapshot()[-1100:])
        raise
    finally:
        context.close()


def reopen(browser, wp, original, book, shots):
    """Go back to the normal distribution and review the durable copy in a new session."""
    status = wp.request("me/intelligence?book=" + book, session=original)[0]
    assert not status.get("personalPassages") and not status.get("highlightChoices")
    usage = wp.request("me/intelligence/usage", session=original)[0]
    assert len(usage) == 1 and usage[0]["state"] == "completed"
    _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    entries = wp.request("notebook", session=reader)[0]["notes"]
    assert len(entries) == 2
    [kept] = [note for note in entries if note["body"].endswith("\n\n#explanation")]
    assert kept["bookId"] == book and kept["quote"] == QUOTE
    title = kept["body"].removesuffix("\n\n#explanation")
    context = browser.new_context(service_workers="block", has_touch=True, reduced_motion="reduce",
                                  viewport=dict(width=1194, height=834))
    try:
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.set_default_timeout(14000)
        errors, calls = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        def check_request(request):
            if request.method == "GET":
                return
            # Since you last read fetches the existing quiz record via this read-only mode.
            if request.url.endswith("/study") and request.post_data_json.get("mode") == "progress":
                return
            if "/intelligence/" in request.url or request.url.endswith(("/study", "/ask")):
                calls.append(request.url.split("/")[-1])
        page.on("request", check_request)

        def capture(label):
            page.wait_for_timeout(450)
            page.screenshot(path=shots / ("reopen-" + label + ".png"))

        def tap(label):
            node = page.get_by_role("button", name=label, exact=True)
            node.wait_for()
            page.wait_for_timeout(350)
            node.tap(force=True)

        page.goto(wp.origin + "/reader/#/")
        page.get_by_role("button", name="Saved explanation", exact=True).wait_for()
        capture("home")
        tap("Saved explanation")
        page.get_by_role("heading", name=title, exact=True).wait_for()
        page.get_by_text(QUOTE, exact=True).first.wait_for()
        capture("notes")
        tap("Flashcard Who received the atlas?")
        page.get_by_role("heading", name="Who received the atlas?", exact=True).wait_for()
        tap("Saved explanation " + title)
        page.get_by_role("heading", name=title, exact=True).wait_for()
        for width, height in ((874, 402), (402, 874)):
            page.set_viewport_size(dict(width=width, height=height))
            capture(str(width))
            # Between this book's short title and the edit buttons, the top
            # of the landscape detail is empty. In portrait the bottom is clear.
            empty = (dict(x=270, y=25, width=330, height=35) if width > height
                     else dict(x=0, y=805, width=402, height=69))
            assert demo.brightness(page, empty) < .005, "Navigation obscured the saved explanation"
        tap("Read passage")
        page.wait_for_url(wp.origin + "/reader/#/reader/" + book)
        line = page.get_by_text(QUOTE, exact=False).first
        line.wait_for()
        page.wait_for_timeout(1800)
        capture("citation")
        bounds = line.bounding_box()
        assert bounds and 0 <= bounds["y"] and bounds["y"] + bounds["height"] <= 874
        assert demo.brightness(page, bounds) > .015, "Citation was accessible but not drawn"
        assert not errors and not calls, (errors, calls)
        assert wp.request("me/intelligence/usage", session=reader)[0] == usage
        assert wp.request("notebook", session=reader)[0]["notes"] == entries
        print("Fresh session after restart: Home, Notes, original card and exact passage, no inference", flush=True)
    finally:
        context.close()


@contextmanager
def virtual_display():
    # Never send test keystrokes to an existing desktop.
    process = subprocess.Popen(["Xvfb", "-displayfd", "1", "-nolisten", "tcp", "-screen", "0", "900x800x24"],
                               stdout=subprocess.PIPE, text=True)
    try:
        number = signal(process)
        assert number.isdecimal() and process.poll() is None
        yield ":" + number
    finally:
        demo.stop(process)


def check(shots, webkit=False, desktop=False):
    shots.mkdir(mode=0o700, parents=True, exist_ok=True)
    with sync_playwright() as play:
        browser = play.webkit.launch() if webkit else play.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        try:
            def rollback(server, session, book_id):
                reopen(browser, server, session, book_id, shots)

            with (virtual_display() if desktop else nullcontext()) as display, library(rollback) as fixture:
                wp, reader, book, connector, base, _ = fixture
                classpath = str(Path(connector).parents[1] / "lib/*")
                host_env = base.copy()
                args = ["java"]
                if display:
                    host_env["DISPLAY"] = display
                    classpath = (demo.ROOT / "apps/personal/build/desktop.classpath").read_text().strip()
                    args.extend(["-Duser.home=" + str(base["HOME"]), "-Dwp.fixture.display=" + display,
                                 "-Dwp.fixture.shots=" + str(shots.resolve())])
                cp = os.pathsep.join((str(demo.ROOT / "apps/connector/build/classes/kotlin/test"), classpath))
                host = subprocess.Popen([*args, "-cp", cp, "wordperch.connector.PassageFixture", wp.origin],
                                        env=host_env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
                try:
                    exercise(browser, wp, reader, book, host, shots)
                finally:
                    host.stdin.close()
                    demo.stop(host)
        finally:
            browser.close()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Python assertions must be enabled")
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("shots", type=Path)
    arg.add_argument("--webkit", action="store_true")
    arg.add_argument("--desktop", action="store_true", help="Use the Compose review window on an isolated Xvfb display")
    opts = arg.parse_args()
    check(opts.shots, opts.webkit, opts.desktop)
