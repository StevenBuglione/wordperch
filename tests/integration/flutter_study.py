"""Exercise the same edition and saved passage in the two release browsers."""
import re
from urllib.parse import urlsplit
from playwright.sync_api import expect, sync_playwright
from flutter_reader import button, choose_tab, click, focus_field, older_notes, open_reader, reading_server


def verify(engine, width, height):
    errors, posts = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def record(req):
            path = urlsplit(req.url).path
            if req.method == "POST" and ("/intelligence/" in path or path.endswith("/study")):
                # The quiz record the Notebook shows; the client writes `resumeOnly` and any other default too.
                if path.endswith("/study") and (req.post_data_json or {}).get("mode") == "progress":
                    return
                posts.append((path.rsplit("/", 1)[-1], req.post_data_json))

        page.on("request", record)
        try:
            click(page, "Close book")
            click(page, "Back")
            click(page, "Notebook")
            if width < 845:
                older_notes(page)
            click(page, "Chapter 1 The Lantern")
            click(page, "Edit note")
            # The browser's hidden autofill inputs keep the same names, outside the semantics tree.
            field = page.locator("flt-semantics-host").get_by_role("textbox", name="Answer")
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
                focus_field(page, field)
                expect(field).to_have_value(draft)
            click(page, "Close")
            click(page, "Keep writing")
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, "Close")
            click(page, "Discard")
            expect(field).to_have_count(0)
            choose_tab(page, "Practice")
            click(page, "Reveal answer")
            expect(page.locator("flt-semantics-host").get_by_text(saved, exact=True)).to_be_visible()
            click(page, "Try again")
            assert not posts, posts
            choose_tab(page, "Explain")
            expect(button(page, "Test myself")).to_be_visible()
            expect(button(page, "About this answer")).to_have_count(0)
            assert [op for op, _ in posts] == ["prepare", "run"]
            assert set(posts[0][1]) == {"mode", "noteId", "operationId"}
            assert set(posts[1][1]) == {"operationId", "preparationId"}
            page.get_by_role("checkbox", name="Earlier passages", exact=True).click()
            click(page, "Read passage")
            expect(button(page, "Close book")).to_be_visible()
            click(page, "Close book")
            expect(button(page, "Test myself")).to_be_visible()
            assert [op for op, _ in posts] == ["prepare", "run", "restore"]
            assert posts[2][1] == posts[1][1]
            expect(page.get_by_role("checkbox", name="Earlier passages", exact=True)).to_be_checked()
            click(page, "Test myself")
            click(page, "lantern")
            expect(button(page, "Next question")).to_be_visible()
            assert [op for op, _ in posts] == ["prepare", "run", "restore", "prepare", "run", "study"]
            assert posts[-1][1]["mode"] == "grade"
            click(page, "Read passage")
            click(page, "Close book")
            expect(button(page, "Next question")).to_be_visible()
            assert len(posts) == 7 and posts[6] == ("restore", posts[4][1])
            assert "Draft" not in str(posts)
            # The abandoned draft changed nothing, on the note or in a new edit.
            choose_tab(page, "Note")
            click(page, "Edit note")
            focus_field(page, field)
            expect(field).to_have_value(saved)
            click(page, "Close")
            expect(button(page, "Edit note")).to_be_visible()
            assert not errors, errors
            print(engine.name, "practice, source-only explanation, citation return, quiz grade, kept draft and discarded draft passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1750:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
