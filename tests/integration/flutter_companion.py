"""Two Flutter sessions with a real Kotlin broker and its provider-free JVM fixture."""
from contextlib import contextmanager
from pathlib import Path
import os
import pty
import re
import subprocess
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server
from intelligence_demo import ROOT, binary, stop, wait_for


@contextmanager
def computer(origin):
    classes = ROOT / "apps/connector/build/classes/kotlin/test"
    assert (classes / "wordperch/connector/ReaderFixture.class").is_file(), "Run :apps:connector:testClasses"
    with TemporaryDirectory() as folder:
        path = binary(Path(folder), "apps/connector", "wordperch-connector")
        cp = os.pathsep.join((str(classes), str(Path(path).parents[1] / "lib/*")))
        master, slave = pty.openpty()
        process = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.ReaderFixture", origin],
                                   env={"HOME": folder, "PATH": os.environ["PATH"], "LANG": "C.UTF-8"},
                                   stdin=slave, stdout=slave, stderr=slave)
        try:
            wait_for(master, b"Code from Settings")
            yield master
        finally:
            stop(process)
            os.close(slave)
            os.close(master)


def verify(engine):
    errors = []
    with reading_server(flutter=True, companion=True) as (wp, _), engine.launch() as browser:
        desktop = open_reader(browser, wp.origin, 1366, 920, errors)
        phone = open_reader(browser, wp.origin, 390, 844, errors)
        url = wp.origin + "/reader/#/settings/intelligence"

        def settings(page):
            page.goto("about:blank")
            page.goto(url)
            accessible(page)

        def tap(page, label):
            page.get_by_role("button", name=re.compile("^" + label)).first.click()

        with computer(wp.origin) as terminal:
            settings(desktop)
            tap(desktop, "Personal connections")
            tap(desktop, "Link a computer")
            expect(button(desktop, "Cancel")).to_be_visible()
            click(desktop, "Cancel")
            with desktop.expect_response(lambda r: r.url.endswith("/intelligence/pairings")
                                         and r.request.method == "POST") as pair:
                tap(desktop, "Link a computer")
            assert pair.value.ok
            os.write(terminal, pair.value.json()["code"].encode() + b"\n")
            message = wait_for(terminal, b"same code")
            expect(button(desktop, "Confirm")).to_be_visible()
            with desktop.expect_response("**/intelligence/pairings/confirm") as confirmation:
                click(desktop, "Confirm")
            assert confirmation.value.ok
            assert confirmation.value.request.post_data_json["confirmation"].encode() in message
            wait_for(terminal, b"Models ready.")
            expect(button(desktop, "Model Sample A")).to_be_visible(timeout=14000)
            click(desktop, "Model Sample A")
            click(desktop, "Sample B")
            settings(phone)
            expect(button(phone, "Request sample")).to_be_visible()
            with phone.expect_response("**/intelligence/companion") as started:
                click(phone, "Request sample")
            handoff = started.value.json()
            assert handoff["target"] == "Reader"
            assert started.value.request.post_data_json == {"operation": handoff["operation"]}
            expect(button(desktop, "Review Reader request")).to_be_visible(timeout=12000)
            with desktop.expect_response("**/intelligence/companion/review") as review:
                click(desktop, "Review Reader request")
            assert review.value.status == 204
            body = review.value.request.post_data_json
            assert body["code"] == handoff["code"] and body["operation"] == handoff["operation"]
            prompt = wait_for(terminal, b"Type EXPLAIN")
            assert b"Simulation" in prompt and b"Sample B" in prompt
            os.write(terminal, b"EXPLAIN\n")
            wait_for(terminal, b"Trial finished.")
            expect(button(phone, "Done")).to_be_visible(timeout=12000)
            answer = "Mara left the key in Jory"
            assert answer in phone.locator("body").aria_snapshot()
            assert answer not in desktop.locator("body").aria_snapshot()
            click(phone, "Done")
            desktop.bring_to_front()
            with desktop.expect_response(lambda r: r.url.endswith("/me/intelligence/devices") and r.ok) as updated:
                desktop.wait_for_timeout(50)
            assert "Mara left the key in Jory" not in updated.value.text()
            click(desktop, "Disconnect")
            expect(button(desktop, "Cancel")).to_be_visible()
            with desktop.expect_response(lambda r: "/me/intelligence/devices/" in r.url and r.request.method == "DELETE") as removed:
                desktop.get_by_role("button", name="Disconnect", exact=True).last.click()
            assert removed.value.status == 204
            expect(desktop.get_by_role("button", name=re.compile("^Link a computer"))).to_be_visible()
            assert not errors, errors
            print(engine.name, "pairing, cancellation, approval, private sample and disconnect passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for selected in (browsers.chromium, browsers.webkit):
            verify(selected)
