"""Production Wasm against an isolated personal library. No provider access in the fixture."""
import argparse
from contextlib import closing, contextmanager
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
def library():
    with demo.fixture_server(compare=True) as (tmp, books, server, base, env, wp):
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


def check(shots, webkit=False):
    shots.mkdir(mode=0o700, parents=True, exist_ok=True)
    with library() as (wp, reader, book, connector, base, _), sync_playwright() as play:
        browser = play.webkit.launch() if webkit else play.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        cp = os.pathsep.join((str(demo.ROOT / "apps/connector/build/classes/kotlin/test"),
                              str(Path(connector).parents[1] / "lib/*")))
        host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PassageFixture", wp.origin],
                                env=base, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        try:
            exercise(browser, wp, reader, book, host, shots)
        finally:
            host.stdin.close()
            demo.stop(host)
            browser.close()


if __name__ == "__main__":
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("shots", type=Path)
    arg.add_argument("--webkit", action="store_true")
    opts = arg.parse_args()
    check(opts.shots, opts.webkit)
