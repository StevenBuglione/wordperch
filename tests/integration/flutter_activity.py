"""Completed activity opens the relevant book privacy control without sending text."""
from contextlib import closing
import re
import sqlite3
from playwright.sync_api import expect, sync_playwright
from flutter_reader import button, click, open_reader, reading_server


def add_activity(database, book):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(reader,)] = db.execute("SELECT id FROM library_reader")
        db.execute("""INSERT INTO ai_task
            (id,principal_id,kind,status,origin,title,book_id,book_title,started_at,finished_at,problem)
            VALUES('fixture-review',?,'explain','refused','reader','Where was the lantern?',?,'The Lantern',
                   (unixepoch()-60)*1000,(unixepoch()-59)*1000,'intelligence_book_private')""", (reader, book))
        db.execute("INSERT INTO ai_book_policy VALUES(?,?,?,1)", (reader, book, 1))


def verify(engine, width, height):
    errors = []
    with reading_server(setup_data=add_activity) as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        privacy = wp.origin + f"/api/v2/me/books/{book}/intelligence"
        writes = []
        page.on("request", lambda r: writes.append(r.post_data_json)
                if r.url == privacy and r.method != "GET" else None)
        switch = page.get_by_role("switch", name=re.compile("Keep this book private"))

        def expect_change(blocked, perform):
            with page.expect_response(lambda r: r.url == privacy and r.request.method == "PUT") as response:
                perform()
            reply = response.value
            assert reply.ok and reply.request.headers.get("x-wordperch-reader")
            assert reply.json() == dict(revision=1+len(writes), private=blocked)
            expect(switch).to_be_checked(checked=blocked)

        try:
            click(page, "Close book")
            click(page, "Back")
            phone = width < 600
            if phone:
                expect(page.get_by_role("button", name="Account 1 new", exact=True)).to_be_visible()
                click(page, "Account")
                page.get_by_role("button", name=re.compile("^AI activity")).click()
            else:
                click(page, "AI tasks finished")
            review = page.get_by_role("button", name=re.compile("^Review")).first
            expect(review).to_be_visible()
            assert not writes
            review.click()
            expect(switch).to_be_checked()
            switch.click()
            click(page, "Cancel")
            assert not writes
            expect(switch).to_be_checked()
            switch.click()
            expect_change(False, lambda: click(page, "Use usual settings"))
            expect_change(True, switch.click)
            assert writes == [dict(revision=1, private=False), dict(revision=2, private=True)]
            page.keyboard.press("Escape")
            if phone:
                expect(review).to_have_count(0)
            else:
                expect(button(page, "AI tasks finished")).to_have_count(0)
            assert not errors, errors
            print(engine.name, "finished task, review, privacy cancel, confirm and restore passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1360:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
