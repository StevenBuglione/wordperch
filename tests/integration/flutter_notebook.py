"""Save a note at a checkpoint and reload the original pin through the release client."""
import re
from urllib.parse import urlsplit

from browser import expect, sync_playwright
from flutter_reader import NOTE, NOTE_ROW, accessible, button, click, focus_field, older_notes, open_reader, reading_server

TAGGED = re.compile(r"^Who kept the lantern lit\?\s+The Lantern$")


def verify(engine, width, height):
    errors, writes = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        page.set_default_timeout(12000)
        try:
            for label in ("Close book", "Back", "Notebook"):
                click(page, label)
            older_notes(page)
            click(page, NOTE)

            def record(request):
                path = urlsplit(request.url).path
                if request.method in ("POST", "PUT", "PATCH", "DELETE"):
                    # Home refreshes the read-only study progress snapshot by POST; the generated client sends
                    # the request's other fields too, empty.
                    if path.endswith("/study") and (request.post_data_json or {}).get("mode") == "progress":
                        return
                    # The app sends its own start and frame times to the reader's server.
                    if path.endswith("/me/diagnostics/reports"):
                        return
                    writes.append(path)

            page.on("request", record)
            click(page, "Pin note")
            expect(button(page, "Unpin note")).to_be_visible()
            if width < 845:
                expect(button(page, "Home")).to_have_count(0)
                click(page, "Back to notes")
            page.reload()
            accessible(page)
            older_notes(page)
            click(page, NOTE)
            # The pins of this device are read after the page is up, which takes seconds on a busy computer.
            expect(button(page, "Unpin note")).to_be_visible(timeout=20000)
            click(page, "Unpin note")
            click(page, "Back to notes")
            click(page, "New note")
            # A wide window also keeps the book in the list beside this choice.
            page.get_by_role("button", name="The Lantern", exact=True).click()
            # Empty Flutter fields include the localized hint in their accessible name.
            field = page.get_by_role("textbox", name=re.compile("^Thought(?: Write a thought or add a #tag)?$"))
            focus_field(page, field)
            text = "Who kept the lantern lit? #return"
            page.keyboard.type(text)
            expect(field).to_have_value(text)
            # Switching the entry form must keep both inputs on the device.
            page.get_by_role("tab", name="Flashcard", exact=True).click()
            question = page.get_by_role("textbox", name="Question", exact=True)
            answer = page.get_by_role("textbox", name=re.compile("^Answer(?: Write the answer)?$"))
            # A newly displayed Answer must never expose the previous Thought.
            # Flutter attaches the full value to each DOM input on focus.
            expect(answer).to_have_value("")
            focus_field(page, question)
            expect(question).to_have_value(text)
            focus_field(page, answer)
            expect(answer).to_have_value("")
            page.get_by_role("tab", name="Note", exact=True).click()
            focus_field(page, field)
            expect(field).to_have_value(text)
            assert not any(path.endswith(("/notes", "/progress")) for path in writes), writes
            with page.expect_response(lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as saved:
                click(page, "Save")
            assert saved.value.ok, saved.value.status
            payload, first = saved.value.request.post_data_json, saved.value.json()["id"]
            assert payload["body"] == text
            assert payload["quote"] and payload["end"] - payload["start"] == len(payload["quote"].encode("utf-16-le")) // 2
            click(page, "#return")
            # The browser's hidden autofill inputs come first in the page, so find the field by where it lives.
            # A wide window has a second one over the list of books, before it.
            search = page.locator("flt-semantics-host").get_by_role("textbox").last
            expect(search).to_be_visible()
            focus_field(page, search)
            expect(search).to_have_value("#return")
            expect(page.get_by_role("button", name=TAGGED)).to_have_count(1)
            expect(page.get_by_role("button", name=NOTE_ROW)).to_have_count(0)
            expect(button(page, "Edit note")).to_have_count(0)
            assert sum(path.endswith("/notes") for path in writes) == 1, writes
            assert all(path.endswith(("/prepare", "/notes")) and "/intelligence/" not in path for path in writes), writes
            writes.clear()
            click(page, "Notebook tools")
            click(page, "Select notes")
            expect(button(page, "Stop selecting")).to_be_visible()
            selected = page.get_by_role("checkbox", name=TAGGED)
            expect(selected).not_to_be_checked()
            selected.click()
            expect(selected).to_be_checked()
            click(page, "Suggest for 1")
            click(page, "Suggest changes")
            click(page, "Show as text")
            click(page, "Show changes")
            choice = page.get_by_role("switch").first
            expect(choice).not_to_be_checked()
            choice.click()
            expect(button(page, "Apply 1 change")).to_be_visible()
            assert not writes, writes
            with page.expect_response(lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as created:
                click(page, "Apply 1 change")
            card = created.value.json()
            assert created.value.ok and card["body"].endswith("\n\n#flashcard")
            assert card["id"] != first
            assert card["body"].startswith("Who kept the lantern lit?")
            assert card["quote"] == payload["quote"]
            with page.expect_response(lambda r: r.request.method == "DELETE") as removed:
                click(page, "Undo")
            assert removed.value.ok and removed.value.url.endswith("/notes/" + card["id"])
            assert len(writes) == 2, writes
            click(page, "Done")
            # Selecting has ended, and the tools offer it again.
            expect(button(page, "Stop selecting")).to_have_count(0)
            click(page, "Notebook tools")
            expect(button(page, "Select notes")).to_be_visible()
            page.keyboard.press("Escape")
            expect(button(page, "Select notes")).to_have_count(0)
            # The page behind may lose the keyboard or still hold it. The menu takes it all the same.
            for _ in range(3 if width > 600 else 0):
                page.keyboard.press("Escape")
                # A mouse that rests on the button shows its hint, and the hint's words join the button's name.
                page.mouse.move(width * .6, height * .9)
                page.wait_for_timeout(300)
                click(page, "Notebook tools")
                expect(button(page, "Select notes")).to_be_visible()
                page.keyboard.press("Escape")
                expect(button(page, "Select notes")).to_have_count(0)
            assert not errors, errors
            print(engine.name, "pin reload, saved paragraph, exact tag, local suggestion, apply and undo passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1450:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
