"""Exercise a one-use link with the connector's provider-free PassageFixture."""
import os
from pathlib import Path
import re
import subprocess

from playwright.sync_api import expect, sync_playwright
from flutter_note_review import open_note
from flutter_reader import accessible, click
from personal_passage import demo, library, signal, QUOTE


def rollback(wp, original, book):
    status = wp.request("me/intelligence?book=" + book, session=original)[0]
    assert not status.get("personalPassages") and not status.get("highlightChoices")
    _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    notes = wp.request("notebook", session=reader)[0]["notes"]
    assert len(notes) == 2
    [saved] = [n for n in notes if n["body"].endswith("\n\n#explanation")]
    assert saved["bookId"] == book and saved["quote"] == QUOTE
    usage = wp.request("me/intelligence/usage", session=reader)[0]
    assert len(usage) == 1 and usage[0]["state"] == "completed"


def verify(browser, wp, reader, host, decide=None):
    launch = signal(host)
    assert launch.endswith(".reader")
    bridge = "http://127.0.0.1:" + launch.split("?personal=")[1].split(".")[0]
    context = browser.new_context(service_workers="block", viewport=dict(width=1194, height=834))
    context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
        (wp.origin + "/", bridge + "/")) else r.abort())
    name, value = reader.split("=", 1)
    context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    page = context.new_page()
    page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
    page.set_default_timeout(12000)
    errors, steps = [], []
    page.on("pageerror", lambda e: errors.append(e.name))

    def check(r):
        if r.method == "POST" and r.url == bridge + "/passage":
            data = r.post_data_json
            assert set(data) <= {"step", "operation", "reader", "slot", "code"}
            steps.append(data["step"])

    page.on("request", check)

    def review(allow):
        # The browser's route handler runs on the Playwright event loop.
        # Let it forward the job before blocking on the fixture's stdout.
        with page.expect_response("**/books/*/intelligence/run") as started:
            with page.expect_response("**/books/*/intelligence/prepare") as prepared:
                click(page, "Explain with ChatGPT")
        assert prepared.value.ok and started.value.ok
        request = prepared.value.request.post_data_json
        assert request["choice"].startswith("passage-plan:")
        assert signal(host) == "review"
        host.stdin.write("allow\n" if allow else "decline\n")
        host.stdin.flush()
        if decide:
            decide(allow)
        return request["operationId"]

    def open_account():
        page.get_by_role("button", name=re.compile("^ChatGPT On this device")).first.click()

    try:
        with page.expect_response(bridge + "/attach") as attached:
            page.goto(launch)
        assert attached.value.ok
        accessible(page)
        open_account()
        click(page, "Continue with ChatGPT")
        click(page, "Got it")
        click(page, "Preferred model No preference")
        click(page, "Birch")
        expect(page.get_by_role("button", name="Preferred model Birch")).to_be_visible()
        if browser.browser_type.name == "chromium":
            page.goto(wp.origin + "/reader/#/notebook")
        else:
            click(page, "Back")
            click(page, "Back")
            click(page, "Notebook")
        open_note(page)
        expect(page.get_by_role("button", name="Explain with ChatGPT")).to_be_visible()
        review(False)
        expect(page.get_by_role("heading", name="Request declined")).to_be_visible()
        assert wp.request("me/intelligence/usage", session=reader)[0] == []
        click(page, "Done")
        operation = review(True)
        expect(page.get_by_role("heading", name="Your explanation")).to_be_visible()
        with page.expect_response("**/books/*/intelligence/save") as saved:
            click(page, "Save to Notes")
        assert saved.value.ok and saved.value.request.post_data_json["operationId"] == operation
        click(page, "Manage connection")
        open_account()
        click(page, "Sign out and revoke")
        assert signal(host) == "revoked"
        assert not errors and steps == ["ENROLL", "START", "STOP", "ENROLL", "START"]
    except Exception:
        print(steps, page.locator("body").aria_snapshot()[:1300], flush=True)
        raise
    finally:
        context.close()


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for engine in (browsers.chromium, browsers.webkit):
            with engine.launch() as browser, library(rollback, flutter=True) as fixture:
                wp, reader, book, connector, base, _ = fixture
                classes = demo.ROOT / "apps/connector/build/classes/kotlin/test"
                cp = os.pathsep.join((str(classes), str(Path(connector).parents[1] / "lib/*")))
                host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PassageFixture", wp.origin],
                                        env=base, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
                try:
                    verify(browser, wp, reader, host)
                finally:
                    host.stdin.close()
                    demo.stop(host)
            print(engine.name, "decline, approve, save, revoke, rollback with one synthetic receipt passed", flush=True)
