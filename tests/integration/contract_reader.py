"""Open a private fixture book through the production web reader."""

import os
import re
import shutil

from browser import sync_playwright


def verify_reader(origin, reader_cookie, book, edition):
    with sync_playwright() as play:
        browser = play.chromium.launch(
            executable_path=os.getenv("CHROME_BIN") or shutil.which("chromium") or shutil.which("google-chrome"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
        )
        context = browser.new_context(service_workers="block", viewport={"width": 402, "height": 874})
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(origin + "/") else r.abort())
        name, value = reader_cookie.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=origin + "/", httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors = []
        page.on("pageerror", lambda error: errors.append(error.name))
        api = origin + "/api/v2"
        with page.expect_response(f"{api}/books/{book}/prepare") as copy, \
                page.expect_response(f"{api}/editions/{edition}/manifest") as manifest, \
                page.expect_response(f"{api}/editions/{edition}/progress") as bookmark:
            page.goto(f"{origin}/reader/#/reader/{book}")
        # Their contents can't be relied on here. Chromium sometimes calls a request aborted that the app has read to the
        # end, and drops what it got. The addresses name the edition, and the app shows the place.
        assert copy.value.ok and manifest.value.ok and bookmark.value.ok
        from flutter_reader import WORDS, accessible, button, click, reading_modes
        assert page.locator('meta[name="wordperch-flutter-reader"]').get_attribute("content") == "1"
        accessible(page)
        button(page, "Reading mode").wait_for()
        page.get_by_role("button", name=re.compile("^The Glass Harbor, ")).first.wait_for()
        assert "A📖 red bird The bell rang. Don’t turn." in page.locator("body").aria_snapshot()
        reading_modes(page)
        click(page, WORDS.readerChromeModeFocus)
        # Four characters into the chapter, where the last checkpoint left the reader. A lost place would be at "A📖".
        page.get_by_role("button", name=re.compile(rf"^{WORDS.readerChromePlay} red [\d,.]+ wpm$")).wait_for()
        assert not errors, errors
        browser.close()
