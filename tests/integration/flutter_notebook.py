"""Save a note at a checkpoint and reload the original pin through the release client."""
import re
from urllib.parse import urlsplit

from answers import answered
from browser import expect, sync_playwright
from flutter_reader import NOTE, accessible, button, click, focus_field, older_notes, open_reader, reading_server
from wording import WORDS

WRITTEN = re.compile(r"^Who kept the lantern lit\?.*The Lantern$", re.S)


def verify(engine, width, height):
    errors, writes = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        page.set_default_timeout(12000)
        try:
            for label in (WORDS.clientCloseBook, WORDS.commonBack, WORDS.appTabNotes):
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
            click(page, WORDS.notesPin)
            expect(button(page, WORDS.notesUnpin)).to_be_visible()
            # A phone gives an open note the whole screen. A wide window keeps its sections in reach.
            expect(button(page, WORDS.appTabHome)).to_have_count(0 if width < 600 else 1)
            click(page, WORDS.notesBackToList)
            page.reload()
            accessible(page)
            older_notes(page)
            click(page, NOTE)
            # The pins of this device are read after the page is up, which takes seconds on a busy computer.
            expect(button(page, WORDS.notesUnpin)).to_be_visible(timeout=20000)
            click(page, WORDS.notesUnpin)
            click(page, WORDS.notesBackToList)
            click(page, WORDS.notesNewNote)
            # A wide window lists the books with notes beside this page, so the first button may be one of those.
            page.get_by_role("button", name="The Lantern", exact=True).last.click()
            # Empty Flutter fields include the localized hint in their accessible name.
            field = page.get_by_role("textbox", name=re.compile("^Thought(?: Write a thought or add a #tag)?$"))
            focus_field(page, field)
            text = "Who kept the lantern lit? #return"
            page.keyboard.type(text)
            expect(field).to_have_value(text)
            # Switching the entry form must keep both inputs on the device.
            page.get_by_role("tab", name=WORDS.studyFormCard, exact=True).click()
            question = page.get_by_role("textbox", name=WORDS.notesKindQuestion, exact=True)
            answer = page.get_by_role("textbox", name=re.compile("^Answer(?: Write the answer)?$"))
            # A newly displayed Answer must never expose the previous Thought.
            # Flutter attaches the full value to each DOM input on focus.
            expect(answer).to_have_value("")
            focus_field(page, question)
            expect(question).to_have_value(text)
            focus_field(page, answer)
            expect(answer).to_have_value("")
            page.get_by_role("tab", name=WORDS.notesKindNote, exact=True).click()
            focus_field(page, field)
            expect(field).to_have_value(text)
            assert not any(path.endswith(("/notes", "/progress")) for path in writes), writes
            with answered(page, lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as saved:
                click(page, WORDS.commonSave)
            assert saved.value.ok, saved.value.status
            payload, first = saved.value.request.post_data_json, saved.value.json()["id"]
            assert payload["body"] == text
            assert payload["quote"] and payload["end"] - payload["start"] == len(payload["quote"].encode("utf-16-le")) // 2
            click(page, "#return")
            # The page's own field keeps its name while it is filled. A wide window has the list's field before it.
            search = page.locator("flt-semantics-host").get_by_role("textbox", name=WORDS.clientSearchNotes).last
            expect(search).to_be_visible()
            focus_field(page, search)
            expect(search).to_have_value("#return")
            expect(page.get_by_role("button", name=WRITTEN)).to_have_count(1)
            assert sum(path.endswith("/notes") for path in writes) == 1, writes
            assert all(path.endswith(("/prepare", "/notes")) and "/intelligence/" not in path for path in writes), writes
            writes.clear()
            click(page, WORDS.clientNotebookTools)
            click(page, WORDS.notesSelect)
            expect(button(page, WORDS.notesStopSelecting)).to_be_visible()
            selected = page.get_by_role("checkbox", name=WRITTEN)
            expect(selected).not_to_be_checked()
            selected.click()
            expect(selected).to_be_checked()
            click(page, "Suggest for 1")
            click(page, WORDS.notesSuggestChanges)
            click(page, WORDS.notesProposalShowText)
            click(page, WORDS.notesProposalShowChanges)
            choice = page.get_by_role("switch").first
            expect(choice).not_to_be_checked()
            choice.click()
            expect(button(page, "Apply 1 change")).to_be_visible()
            assert not writes, writes
            with answered(page, lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as created:
                click(page, "Apply 1 change")
            card = created.value.json()
            assert created.value.ok and card["body"].endswith("\n\n#flashcard")
            assert card["id"] != first
            assert card["body"].startswith("Who kept the lantern lit?")
            assert card["quote"] == payload["quote"]
            with page.expect_response(lambda r: r.request.method == "DELETE") as removed:
                click(page, WORDS.voiceUndo)
            assert removed.value.ok and removed.value.url.endswith("/notes/" + card["id"])
            assert len(writes) == 2, writes
            click(page, WORDS.commonDone)
            # Selecting has ended, and the tools offer it again.
            expect(button(page, WORDS.notesStopSelecting)).to_have_count(0)
            click(page, WORDS.clientNotebookTools)
            expect(button(page, WORDS.notesSelect)).to_be_visible()
            page.keyboard.press("Escape")
            expect(button(page, WORDS.notesSelect)).to_have_count(0)
            # An Escape too many leaves the page as it is, and the next menu still listens to the key.
            for _ in range(3):
                page.keyboard.press("Escape")
                page.wait_for_timeout(300)
                click(page, WORDS.clientNotebookTools)
                expect(button(page, WORDS.notesSelect)).to_be_visible()
                page.keyboard.press("Escape")
                expect(button(page, WORDS.notesSelect)).to_have_count(0)
            # A mouse that rests on the button shows its hint, which must not take the Escape meant for the menu.
            for _ in range(6 if width > 600 else 0):
                page.mouse.move(width * .6, height * .9)
                page.wait_for_timeout(300)
                button(page, WORDS.clientNotebookTools).click()
                expect(button(page, WORDS.notesSelect)).to_be_visible()
                page.keyboard.press("Escape")
                expect(button(page, WORDS.notesSelect)).to_have_count(0)
            assert not errors, errors
            print(engine.name, "pin reload, saved paragraph, exact tag, local suggestion, apply and undo passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1450:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
