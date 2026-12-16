"""Verify spoiler-bounded in-book search and X-Ray without starting a provider."""
import re

from playwright.sync_api import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_server


def verify(browser, width, height):
    errors = []
    with reading_server(flutter=True) as (wp, book):
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            click(page, "X-Ray")
            person = page.get_by_role("button", name=re.compile("^Mara 4 here"))
            person.click()
            expect(button(page, "Mentions")).to_be_visible()
            click(page, "Save")
            expect(page.get_by_text("Saved Mara to Notebook", exact=True).last).to_be_visible()
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
            saved = [n for n in notes if n["body"] == "Mara #xray"]
            assert len(saved) == 1 and saved[0]["quote"].startswith("Mara left the old iron key")
            click(page, "Mentions")
            expect(page.get_by_text("4 matches so far", exact=True).last).to_be_visible()
            page.get_by_role("button", name=re.compile("^Chapter 1 Mara left")).click()
            expect(button(page, "Close search")).to_have_count(0)
            click(page, "Close book")
            expect(button(page, "Resume reading")).to_be_visible()
            copy, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
            progress, _ = wp.request(f"editions/{copy['editionId']}/progress", session=reader)
            assert progress["offset"] == saved[0]["start"] and progress["href"] == saved[0]["href"]
            assert not errors, errors
            print(browser.browser_type.name, "X-Ray, note, mentions and checkpoint passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 402, 874)
        verify(webkit, 1194, 834)
