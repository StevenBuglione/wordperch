"""Exercise actual browser input and the reader's per-book layout preferences."""
import re

from browser import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS


def verify(engine):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, 1194, 834, errors)
        try:
            passages = page.get_by_text(re.compile("The lantern by the quay"))

            def layout(name):
                return page.get_by_role("checkbox", name=name, exact=True)

            def progress(percent):
                return page.get_by_role("progressbar", name=re.compile(f"Chapter progress {percent}$"))

            def check_position():
                expect(progress(at)).to_be_visible()

            expect(progress(0)).to_be_visible()
            expect(passages.first).to_be_visible()
            page.wait_for_timeout(650)
            page.mouse.move(650, 340)
            page.mouse.wheel(0, 640)
            moved = page.get_by_role("progressbar", name=re.compile(r"Chapter progress [1-9]\d*$"))
            expect(moved).to_be_visible()
            at = int(re.search(r"Chapter progress (\d+)", moved.get_attribute("aria-label"))[1])
            click(page, WORDS.settingsDisplay)
            expect(button(page, WORDS.readerScroll)).to_have_attribute("aria-current", "true")
            click(page, WORDS.clientPageLayout)
            click(page, "First-line indent Book")
            layout("1.5 em").click()
            expect(button(page, "First-line indent 1.5 em")).to_be_visible()
            click(page, WORDS.commonBack)
            click(page, WORDS.readerPages)
            click(page, WORDS.commonClose)
            check_position()
            for width, height in [(834, 1194), (1194, 834)]:
                page.set_viewport_size({"width": width, "height": height})
                expect(passages).to_have_count(1 if width < 980 else 2)
                check_position()
            click(page, WORDS.settingsDisplay)
            click(page, WORDS.clientPageLayout)
            expect(button(page, "First-line indent 1.5 em")).to_be_visible()
            click(page, WORDS.commonClose)
            check_position()
            click(page, WORDS.settingsDisplay)
            click(page, WORDS.readerScroll)
            click(page, WORDS.commonClose)
            check_position()
            expect(passages.first).to_be_visible()
            page.wait_for_timeout(650)
            page.mouse.move(650, 340)
            page.mouse.wheel(0, -1200)
            expect(progress(0)).to_be_visible()
            assert not errors, errors
            print(engine.name, "scroll, rotate, spread and restore passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium)
        verify(pw.webkit)
