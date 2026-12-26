"""A second browser reading a saved note must leave the first reader's checkpoint intact."""
from pathlib import Path
import re
import sys
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from browser import expect, sync_playwright
from flutter_reader import accessible, button, older_notes
from study_home import EXPLANATION, RECAP, saved_study
from wording import WORDS


def check(engine):
    with saved_study(with_position=True) as (wp, *_), engine.launch() as browser:
        _, reader = wp.sign_in()
        name, value = reader.split("=", 1)
        screen = dict(width=834, height=1194)
        context = browser.new_context(viewport=screen, screen=screen, service_workers="block",
                                      has_touch=True, reduced_motion="reduce")
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        errors, writes = [], []

        def inspect(request):
            path = urlsplit(request.url).path
            if request.method != "GET" and ("/intelligence/" in path or path.endswith("/progress")):
                writes.append((path.rsplit("/", 1)[-1], request.method))

        for title in (RECAP, EXPLANATION):
            page = context.new_page()
            page.on("pageerror", lambda error: errors.append(error.name))
            page.on("request", inspect)
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            page.goto(wp.origin + "/reader/#/notebook")
            accessible(page)
            older_notes(page)
            row = page.get_by_role("button", name=re.compile("^" + re.escape(title))).first
            row.wait_for(timeout=12000)
            box = row.bounding_box()
            assert box and box["height"] >= 44, (title, box)
            for axis, size in (("x", "width"), ("y", "height")):
                assert box[axis] >= 0 and box[axis] + box[size] <= screen[size] + 1, (title, box)
            row.tap()
            heading = page.get_by_role("heading", name=title, exact=True)
            expect(heading).to_be_visible()
            button(page, WORDS.studyReadPassage).tap()
            page.wait_for_url(wp.origin + "/reader/#/reader/*")
            button(page, WORDS.clientReadingMode).wait_for()
            # Wait beyond the autosave interval after the paragraph near the bottom is clamped.
            page.wait_for_timeout(3000)
            assert "Mara left the old iron key with Jory by the river." in page.locator("body").aria_snapshot()
            if title == RECAP:
                page.go_back()
            else:
                button(page, WORDS.clientCloseBook).tap()
            expect(heading).to_be_visible()
            assert not errors and not writes, (errors, writes)
            page.close()
    print(engine.name, "saved recap and explanation, citations and previous checkpoint passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium)
        check(pw.webkit)
