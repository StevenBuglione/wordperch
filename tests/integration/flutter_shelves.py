"""Exercise smart shelves against the production shelf API with disposable books."""
from browser import expect, sync_playwright

from flutter_reader import button, click, focus_field, open_reader, reading_server
from wording import WORDS


def exercise(page, name):
    click(page, WORDS.clientCloseBook)
    click(page, WORDS.commonBack)
    click(page, WORDS.libraryLibrary)
    click(page, WORDS.librarySortMenu)
    click(page, WORDS.libraryCollections)
    click(page, WORDS.libraryShelfNewSmart)

    def enter(field, text):
        target = page.get_by_role("textbox", name=field, exact=True).first
        focus_field(page, target)
        page.keyboard.press("End")
        page.keyboard.type(text)
        expect(target).to_have_value(name + text if text == " edited" else text)

    enter("Name", name)
    page.get_by_role("switch", name=WORDS.libraryMenuShowHome).click()
    click(page, WORDS.commonSave)
    expect(button(page, "The Lantern")).to_be_visible()
    click(page, WORDS.libraryHomeEdit)
    enter("Name", " edited")
    enter("Longest", "4")
    click(page, WORDS.commonSave)
    expect(page.get_by_role("heading", name=name + " edited", exact=True)).to_be_visible()
    click(page, WORDS.libraryHomeEdit)
    page.get_by_role("textbox", name="Longest").first.click()
    expect(page.get_by_role("textbox", name="Longest").first).to_have_value("4")
    click(page, WORDS.commonBack)
    expect(button(page, WORDS.settingsDelete)).to_be_visible()
    click(page, WORDS.settingsDelete)
    click(page, WORDS.settingsDelete)
    expect(button(page, WORDS.libraryShelfNewSmart)).to_be_visible()


def verify():
    errors = []
    with reading_server() as (wp, _), sync_playwright() as pw:
        for engine, w, h in [(pw.chromium, 1440, 920), (pw.webkit, 402, 874)]:
            with engine.launch() as browser:
                page = open_reader(browser, wp.origin, w, h, errors)
                try:
                    exercise(page, "Short " + engine.name)
                except Exception:
                    print(page.locator("body").aria_snapshot()[-1700:], flush=True)
                    raise
                print(engine.name, "smart shelf CRUD passed", flush=True)
    assert not errors, errors


if __name__ == "__main__":
    verify()
