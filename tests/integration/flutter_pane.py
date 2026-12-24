"""Ask from inside a book without contacting a provider. Phones open the chat; larger screens keep a panel beside the page."""
from playwright.sync_api import expect, sync_playwright
from flutter_reader import button, click, expect_no_composer, focus_field, open_reader, reading_server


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
            page.mouse.dblclick(85, 78)
            expect(button(page, "Explain")).to_be_visible()
            expect(button(page, "Close selection")).to_be_visible()
            page.keyboard.press("Control+c")
            page.wait_for_function("() => window.selectedCopy === 'lantern'")
            click(page, "Ask about selection")
            expect(page.get_by_text("lantern", exact=False).last).to_be_visible()
            expect_no_composer(page)
            expect(button(page, "Minimize")).to_have_count(0)
            click(page, "Back")
            expect(button(page, "Connect an AI account")).to_have_count(0)
            page.mouse.dblclick(85, 78)
            click(page, "Highlight")
            expect(page.get_by_text("Highlighted.", exact=True).last).to_be_visible()
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
            assert [(n["start"], n["end"]) for n in notes if n["quote"] == "lantern" and not n["body"]] == [(4, 11)]
            page.mouse.dblclick(85, 78)
            click(page, "Highlighted")
            expect(button(page, "Save")).to_be_visible()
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
            click(page, "Reading mode")
            click(page, "Ask")
            focus_field(page, field)
            draft = "Why is it lit?"
            page.keyboard.type(draft)
            expect(field).to_have_value(draft)
            click(page, "Minimize")
            expect(button(page, "Minimize")).to_have_count(0)
            click(page, "Ask about The Lantern")
            page.set_viewport_size(dict(width=turned[0], height=turned[1]))
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, "Open full screen")
            focus_field(page, field)
            expect(field).to_have_value(draft)
            click(page, "Back to reading")
            expect(button(page, "Reading mode")).to_be_visible()
            assert not errors, errors
            print(engine.name, "in-book Ask, draft survives minimization, resize, expansion and return without any AI writes", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1390:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        phone(pw.chromium)
        panel(pw.webkit, 1194, 834, (834, 1194))
