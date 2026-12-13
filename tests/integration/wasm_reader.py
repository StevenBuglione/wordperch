"""Open a private fixture book through the production Kotlin/Wasm client."""

import os
import shutil

from playwright.sync_api import sync_playwright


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
        assert copy.value.ok and copy.value.json()["editionId"] == edition
        assert manifest.value.ok and bookmark.value.ok
        assert bookmark.value.json()["offset"] == 4
        page.locator("canvas").first.wait_for()
        assert not errors, errors
        browser.close()
