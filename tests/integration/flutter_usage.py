"""Read, mark and undo an uncertain receipt without ever starting a model task."""
from contextlib import closing
import re
import sqlite3
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


def add_receipt(database, book):
    # Only the fresh single-reader fixture reaches this callback.
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(reader,)] = db.execute("SELECT id FROM library_reader")
        db.execute("""INSERT INTO ai_operation
            (principal_id,id,book_id,task,model,destination,state,started_at,finished_at,charge,provider)
            VALUES(?,'sample-receipt',?,'explain','Synthetic plan','openai','unknown',
                   unixepoch()-90,unixepoch()-88,'allowance','chatgpt')""", (reader, book))


def verify(engine, width, height):
    errors = []
    with reading_server(setup_data=add_receipt) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        resource = wp.origin + "/api/v2/me/intelligence/usage/sample-receipt"
        mutations = []
        page.on("request", lambda r: mutations.append((r.method, r.url))
                if r.method != "GET" and "/intelligence" in r.url else None)

        def inspect(method, label):
            with page.expect_response(lambda r: r.url == resource and r.request.method == method) as response:
                click(page, label)
            receipt = response.value
            assert receipt.ok, receipt.status
            assert receipt.request.headers.get("x-wordperch-reader")
            assert receipt.json()["state"] == "unknown"
            return receipt.json().get("resolution")

        try:
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings/intelligence")
            accessible(page)
            if width < 600:
                page.get_by_role("button", name=re.compile("^AI accounts")).first.click()
            requests = re.compile("Requests and costs" if width < 600 else "Recent activity")
            page.get_by_role("button", name=requests).click()
            expect(button(page, "Check again")).to_be_visible()
            assert "Plan allowance, not confirmed" in page.locator("body").aria_snapshot()
            assert inspect("GET", "Check again") is None
            assert not mutations
            assert inspect("PUT", "Mark as not charged") == "not_charged"
            expect(button(page, "Undo")).to_be_visible()
            assert inspect("PUT", "Undo") is None
            expect(button(page, "Check again")).to_be_visible()
            click(page, "Back")
            expect(page.get_by_role("button", name=requests)).to_be_visible()
            assert mutations == [("PUT", resource)] * 2
            assert not errors, errors
            print(engine.name, "uncertain plan receipt, status check, mark and undo passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1200:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
