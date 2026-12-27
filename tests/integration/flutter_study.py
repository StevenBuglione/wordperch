"""Exercise the same edition and saved passage in the two release browsers."""
import re
from urllib.parse import urlsplit
from browser import expect, sync_playwright
from flutter_reader import NOTE, button, choose_tab, click, focus_field, older_notes, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS


def verify(engine, width, height):
    errors, posts = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def record(req):
            path = urlsplit(req.url).path
            if req.method == "POST" and ("/intelligence/" in path or path.endswith("/study")):
                posts.append((path.rsplit("/", 1)[-1], req.post_data_json))

        page.on("request", record)
        try:
            click(page, WORDS.clientCloseBook)
            click(page, WORDS.commonBack)
            click(page, WORDS.appTabNotes)
            older_notes(page)
            click(page, NOTE)
            click(page, WORDS.notesEditNote)
            # The browser's hidden autofill inputs keep the same names, outside the semantics tree.
            field = page.locator("flt-semantics-host").get_by_role("textbox", name=WORDS.talkAnswer)
            focus_field(page, field)
            page.keyboard.press("ControlOrMeta+Home")
            page.keyboard.type("Draft. ")
            draft, saved = "Draft. Jory promised to keep it lit until morning.", "Jory promised to keep it lit until morning."
            expect(field).to_have_value(draft)
            # The editor covers the note, so Practice and Explain wait until it closes. Turning the screen and a
            # canceled Close both keep the unsaved draft.
            for size in ((height, width), (width, height)):
                page.set_viewport_size(dict(width=size[0], height=size[1]))
                page.wait_for_timeout(500)
                expect(field).to_be_focused()
                expect(field).to_have_value(draft)
            click(page, WORDS.commonClose)
            click(page, WORDS.settingsKeepWriting)
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, WORDS.commonClose)
            click(page, WORDS.commonDiscard)
            expect(field).to_have_count(0)
            choose_tab(page, WORDS.notesTabPractice)
            click(page, WORDS.notesRevealAnswer)
            expect(page.locator("flt-semantics-host").get_by_text(saved, exact=True)).to_be_visible()
            click(page, WORDS.commonTryAgain)
            assert not posts, posts
            asks_a_model("POST /api/v2/books/{id}/intelligence/run")
            choose_tab(page, WORDS.aiFeatureExplain)
            expect(page.get_by_role("checkbox", name=WORDS.clientEarlierPassages, exact=True)).to_be_visible()
            expect(button(page, WORDS.studyAboutAnswer)).to_have_count(0)
            assert [op for op, _ in posts] == ["prepare", "run"]
            assert set(posts[0][1]) == {"mode", "noteId", "operationId"}
            assert set(posts[1][1]) == {"operationId", "preparationId"}
            page.get_by_role("checkbox", name=WORDS.clientEarlierPassages, exact=True).click()
            click(page, WORDS.studyReadPassage)
            expect(button(page, WORDS.clientCloseBook)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            expect(page.get_by_role("checkbox", name=WORDS.clientEarlierPassages, exact=True)).to_be_visible()
            assert [op for op, _ in posts] == ["prepare", "run", "restore"]
            assert posts[2][1] == posts[1][1]
            expect(page.get_by_role("checkbox", name=WORDS.clientEarlierPassages, exact=True)).to_be_checked()
            assert "Draft" not in str(posts)
            # The abandoned draft changed nothing, on the note or in a new edit.
            choose_tab(page, WORDS.notesKindNote)
            click(page, WORDS.notesEditNote)
            focus_field(page, field)
            expect(field).to_have_value(saved)
            click(page, WORDS.commonClose)
            expect(button(page, WORDS.notesEditNote)).to_be_visible()
            assert not errors, errors
            print(engine.name, "practice, source-only explanation, citation return, kept draft and discarded draft passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1750:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
