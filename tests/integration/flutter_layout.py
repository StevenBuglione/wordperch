"""Turn, scroll, rotate and justify a book in a wide browser window. The place in the book stays through all of it."""
import re

from browser import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS

PAGE = re.compile(r"^(?:About )?(\d+) of (\d+)$")


def verify(engine):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 1194, 834, errors)
        try:
            # The app names a chapter without a title by its first words, in curly quotes. Only the page itself counts.
            passages = page.get_by_text(re.compile("^[^“]*The lantern by the quay"))

            def pages():
                return [int(n) for n in PAGE.match(page.get_by_role("button", name=PAGE).first.inner_text()).groups()]

            def settled(wanted):
                for _ in range(60):
                    at, whole = pages()
                    if wanted(at, whole):
                        return at, whole
                    page.wait_for_timeout(200)
                raise AssertionError(f"The page is {at} of {whole}")

            def same_place():
                """Another layout has other pages. The place may move by the page it falls into, never further."""
                settled(lambda at, whole: abs((at - .5) / whole - place) <= .5 / whole + .5 / count)

            def turning(kind):
                click(page, WORDS.settingsDisplay)
                row = page.get_by_role("button", name=re.compile("^" + WORDS.readerTurnTitle))
                row.click()
                name = re.compile("^" + kind)
                page.get_by_role("checkbox", name=name).or_(page.get_by_role("menuitemradio", name=name)).or_(
                    page.get_by_role("button", name=name)).first.click()
                expect(row).to_have_accessible_name(re.compile(kind))
                click(page, WORDS.commonClose)

            def justified():
                click(page, WORDS.settingsDisplay)
                click(page, WORDS.rsvpCustomize)
                return page.get_by_role("switch", name=WORDS.readerJustify)

            expect(passages).to_have_count(2)
            settled(lambda at, whole: at == 1)
            justified().click()
            expect(page.get_by_role("switch", name=WORDS.readerJustify)).to_be_checked()
            click(page, WORDS.commonClose)
            for _ in range(2):
                page.keyboard.press("PageDown")
                page.wait_for_timeout(700)
            at, count = settled(lambda at, whole: at > 2)
            place = (at - .5) / count
            for width, height in [(834, 1194), (1194, 834)]:
                page.set_viewport_size({"width": width, "height": height})
                expect(passages).to_have_count(1 if width < 980 else 2)
                same_place()
            turning(WORDS.readerTurnScroll)
            same_place()
            expect(justified()).to_be_checked()
            click(page, WORDS.commonClose)
            now = pages()[0]
            page.wait_for_timeout(700)
            page.mouse.move(600, 340)
            page.mouse.wheel(0, 900)
            settled(lambda at, whole: at > now)
            for _ in range(8):
                page.mouse.wheel(0, -1200)
            settled(lambda at, whole: at == 1)
            assert not errors, errors
            print(engine.name, "two pages, one page, scroll, justify and the same place through each passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium)
        verify(pw.webkit)
