"""A second browser reading a saved note must leave the first reader's checkpoint intact."""
from pathlib import Path
import sys
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_reader import accessible, button
from study_home import EXPLANATION, RECAP, saved_study


def check(engine):
    with saved_study(with_position=True, flutter=True) as (wp, *_), engine.launch() as browser:
        _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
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

        for shortcut, title in (("Saved recap", RECAP), ("Saved explanation", EXPLANATION)):
            page = context.new_page()
            page.on("pageerror", lambda error: errors.append(error.name))
            page.on("request", inspect)
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            page.goto(wp.origin + "/reader/#/")
            accessible(page)
            for label in ("Resume quiz", "1 card due", "Saved explanation", "Saved recap"):
                control = page.get_by_role("button", name=label).first
                control.wait_for(timeout=12000)
                box = control.bounding_box()
                assert box and box["height"] >= 44, (label, box)
                for axis, size in (("x", "width"), ("y", "height")):
                    assert box[axis] >= 0 and box[axis] + box[size] <= screen[size] + 1, (label, box)
            button(page, shortcut).tap()
            heading = page.get_by_role("heading", name=title, exact=True)
            expect(heading).to_be_visible()
            button(page, "Read passage").tap()
            page.wait_for_url(wp.origin + "/reader/#/reader/*")
            button(page, "Display").wait_for()
            # Wait beyond the autosave interval after the paragraph near the bottom is clamped.
            page.wait_for_timeout(3000)
            assert "Mara left the old iron key with Jory by the river." in page.locator("body").aria_snapshot()
            if shortcut == "Saved recap":
                page.go_back()
            else:
                button(page, "Close book").tap()
            expect(heading).to_be_visible()
            assert not errors and not writes, (errors, writes)
            page.close()
    print(engine.name, "saved recap and explanation, citations and previous checkpoint passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium)
        check(pw.webkit)
