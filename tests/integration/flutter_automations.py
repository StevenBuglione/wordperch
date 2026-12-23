"""Pause, resume and inspect a local folder automation on the disposable server."""
import re
import time
from uuid import uuid4

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, click, focus_field, open_reader, reading_server


def verify(engine, width, height):
    errors = []
    with reading_server(markdown=True) as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        path = wp.origin + "/api/v2/me/automations"

        def row(text):
            return page.get_by_role("button", name=re.compile(text)).first

        def toggle():
            with page.expect_response(lambda r: r.request.method == "PATCH" and r.url == target) as updated:
                page.get_by_role("switch", name=re.compile("Paused")).click()
            assert updated.value.ok
            return updated.value.json().get("paused", False)

        try:
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings")
            accessible(page)
            if width < 600:
                row("^Account").click()
                row("^Advanced").click()
            else:
                row("Library and server").click()
            row("Automations").click()
            row("Markdown folder").click()
            field = page.get_by_role("textbox", name=re.compile("Folder"))
            page.mouse.move(width / 2, height / 2)
            page.mouse.wheel(0, 2000)
            page.wait_for_timeout(700)
            focus_field(page, field)
            page.keyboard.type("Stories")
            with page.expect_response(lambda r: r.request.method == "POST" and r.url == path) as add:
                click(page, "Add automation")
            assert add.value.status == 201, add.value.status
            automation = add.value.json()["automation"]
            assert automation["folder"] == "Stories"
            assert set(automation["events"]) == {"highlight.created", "note.created"}
            target = path + "/" + automation["id"]
            with page.expect_response(target + "/test") as checked:
                row("Send a test").click()
            assert checked.value.json()["state"] == "delivered"
            assert toggle()
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            reference = wp.request(f"books/{book}/notes", session=reader)[0]["notes"][0]
            note = {k: reference[k] for k in ("href", "start", "end", "quote", "chapter")}
            note.update(id=str(uuid4()), body="A note from the waiting list.")
            wp.request(f"books/{book}/notes", session=reader, status=201, body=note)
            assert not list(wp.markdown.rglob("*.md"))
            assert not toggle()
            end = time.monotonic() + 25
            while time.monotonic() < end:
                if any(note["body"] in f.read_text() for f in wp.markdown.glob("*/Stories/*.md")):
                    break
                page.wait_for_timeout(250)
            else:
                raise AssertionError("The synthetic note was not delivered on resume.")
            with page.expect_response(target + "/deliveries") as recent:
                row("Recent sends").click()
            assert recent.value.json()["deliveries"][0]["state"] == "delivered"
            expect(page.get_by_text(re.compile("Wrote .*md")).first).to_be_attached()
            row("Delete automation").click()
            click(page, "Cancel")
            row("Delete automation").click()
            with page.expect_response(lambda r: r.request.method == "DELETE" and r.url == target) as removed:
                click(page, "Delete")
            assert removed.value.status == 204
            expect(row("Delete automation")).to_have_count(0)
            assert not errors, errors
            print(engine.name, "Markdown creation, test, pause, delivery on resume, receipt and removal passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-970:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
