"""Ask from inside a book without contacting a provider. Phones open the chat; larger screens keep a panel beside the page."""
from browser import expect, sync_playwright
from flutter_reader import button, click, expect_no_composer, focus_field, hold_word, open_reader, reading_server
from wording import WORDS


def phone(engine):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 402, 874, errors)
        try:
            # Only this fixture's page can see the replacement clipboard.
            # Assert the actual selected text, not just toolbar visibility.
            page.evaluate("""() => Object.defineProperty(navigator, 'clipboard', {
                configurable: true, value: {
                    writeText: async value => { window.selectedCopy = value },
                    readText: async () => ''
                }
            }) && true""")
            hold_word(page, 85, 78)
            expect(button(page, WORDS.aiFeatureExplain)).to_be_visible()
            expect(button(page, WORDS.readerCloseSelection)).to_be_visible()
            page.keyboard.press("Control+c")
            page.wait_for_function("() => window.selectedCopy === 'lantern'")
            click(page, WORDS.readerAskSelection)
            expect(page.get_by_text("lantern", exact=False).last).to_be_visible()
            expect_no_composer(page)
            expect(button(page, WORDS.studyMinimize)).to_have_count(0)
            click(page, WORDS.commonBack)
            expect(button(page, WORDS.composerConnect)).to_have_count(0)
            hold_word(page, 85, 78)
            click(page, WORDS.readerOriginalHighlight)
            expect(button(page, WORDS.readerCloseSelection)).to_have_count(0)
            page.wait_for_timeout(1000)
            _, reader = wp.sign_in()
            notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
            assert [(n["start"], n["end"]) for n in notes if n["quote"] == "lantern" and not n["body"]] == [(4, 11)]
            hold_word(page, 85, 78)
            click(page, WORDS.readerHighlighted)
            expect(button(page, WORDS.commonSave)).to_be_visible()
            assert not errors, errors
            print(engine.name, "phone chat from a selection, return to the page and highlight without any AI writes", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1390:], flush=True)
            raise


def panel(engine, width, height, turned):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        field = page.get_by_role("textbox").last
        try:
            click(page, WORDS.clientReadingMode)
            click(page, WORDS.appTabAsk)
            focus_field(page, field)
            draft = "Why is it lit?"
            page.keyboard.type(draft)
            expect(field).to_have_value(draft)
            click(page, WORDS.studyMinimize)
            expect(button(page, WORDS.studyMinimize)).to_have_count(0)
            click(page, "Ask about The Lantern")
            page.set_viewport_size(dict(width=turned[0], height=turned[1]))
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, WORDS.aiOpenFullScreen)
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, WORDS.adminBackToReading)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            assert not errors, errors
            print(engine.name, "in-book Ask, draft survives minimization, resize, expansion and return without any AI writes", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1390:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        phone(pw.chromium)
        panel(pw.webkit, 1194, 834, (834, 1194))
