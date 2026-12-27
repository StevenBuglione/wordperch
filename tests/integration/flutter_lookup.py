"""Verify spoiler-bounded in-book search and X-Ray without starting a provider."""
import re

from browser import expect, sync_playwright

from flutter_reader import button, click, hold_word, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS


def verify(browser, width, height):
    errors = []
    with reading_server() as (wp, book):
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            if width == 402:
                # Select the second word on the first line of the phone fixture.
                hold_word(page, 85, 78)
                asks_a_model("POST /api/v2/books/{id}/word")
                click(page, WORDS.clientLookUp)
                expect(page.get_by_text("A lamp in a protective case.").last).to_be_visible()
                click(page, WORDS.readerWordSave)
                expect(button(page, WORDS.clientCloseWord)).to_have_count(0)
            click(page, WORDS.clientReadingMode)
            click(page, WORDS.settingsXray)
            person = page.get_by_role("button", name=re.compile("^Mara, 4 times in this chapter"))
            person.click()
            expect(button(page, WORDS.readerXrayMentionsShort)).to_be_visible()
            click(page, WORDS.commonSave)
            expect(page.get_by_text("Saved Mara to Notebook", exact=True).last).to_be_visible()
            _, reader = wp.sign_in()
            notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
            if width == 402:
                words = [n for n in notes if n["body"].endswith("#word")]
                assert [(n["quote"], n["start"], n["end"]) for n in words] == [("lantern", 4, 11)]
            saved = [n for n in notes if n["body"] == "Mara #xray"]
            assert len(saved) == 1 and saved[0]["quote"].startswith("Mara left the old iron key")
            click(page, WORDS.readerXrayMentionsShort)
            expect(page.get_by_text("4 matches", exact=True).last).to_be_visible()
            page.get_by_role("button", name=re.compile("^(Chapter 1 )?Mara left")).click()
            expect(button(page, WORDS.clientCloseSearch)).to_have_count(0)
            page.wait_for_timeout(1000)
            click(page, WORDS.clientCloseBook)
            resume = page.get_by_role("button", name=re.compile("^Resume( The Lantern|$)")).first
            expect(resume).to_be_visible()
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
