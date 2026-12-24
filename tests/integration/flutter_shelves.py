"""Exercise smart shelves against the production shelf API with disposable books."""
from browser import expect, sync_playwright

from flutter_reader import button, click, focus_field, open_reader, reading_server


def exercise(page, name):
    click(page, "Close book")
    click(page, "Back")
    click(page, "Library")
    if page.viewport_size["width"] < 500:
        click(page, "Sort and view")
        click(page, "Collections")
    else:
        click(page, "More filters")
        page.get_by_role("checkbox", name="Shelves", exact=True).click()
    click(page, "New smart shelf")

    def enter(field, text):
        target = page.get_by_role("textbox", name=field, exact=True).first
        focus_field(page, target)
        page.keyboard.press("End")
        page.keyboard.type(text)
        expect(target).to_have_value(name + text if text == " edited" else text)

    enter("Name", name)
    page.get_by_role("switch", name="Show on Home").click()
    click(page, "Save")
    expect(button(page, "The Lantern")).to_be_visible()
    click(page, "Edit")
    enter("Name", " edited")
    enter("Longest", "4")
    click(page, "Save")
    expect(page.get_by_role("heading", name=name + " edited", exact=True)).to_be_visible()
    click(page, "Edit")
    page.get_by_role("textbox", name="Longest").first.click()
    expect(page.get_by_role("textbox", name="Longest").first).to_have_value("4")
    click(page, "Back")
    expect(button(page, "Delete")).to_be_visible()
    click(page, "Delete")
    click(page, "Delete")
    expect(button(page, "New smart shelf")).to_be_visible()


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
