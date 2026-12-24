"""Exercise the release label, version comparison and same-server notes link."""
import os
from pathlib import Path
import re
import sys
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_contract import reading_server
from flutter_reader import accessible, click, settings, sign_in, signed_out

ROOT = Path(__file__).resolve().parents[2]


def verify(engine, width, height):
    version = (ROOT / "VERSION").read_text().strip()
    label = version + (" Beta" if version.startswith("0.") else "")
    build = int(os.environ.get("WORDPERCH_BUILD_NUMBER", 0))
    with reading_server() as (wp, _), engine.launch() as browser:
        errors, requests = [], []
        context = browser.new_context(viewport=dict(width=width, height=height), service_workers="block",
                                      reduced_motion="reduce")
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        page = context.new_page()
        page.set_default_timeout(12000)
        page.on("pageerror", lambda error: errors.append(error.name))
        page.goto(wp.origin + "/reader/")
        accessible(page)
        signed_out(page)
        host = urlsplit(wp.origin).netloc
        named = page.get_by_text(host) if width >= 600 else page.get_by_role(
            "button", name="Home Library, your server")
        expect(named.first).to_be_visible()
        signing = page.locator("body").aria_snapshot()
        assert (f"{host} WordPerch {label}" in signing) == (width >= 600)
        assert width >= 600 or host not in signing and version not in signing
        sign_in(page)
        click(page, "Start reading")
        settings(page)

        def newer(route):
            requests.append((route.request.method, route.request.url))
            route.fulfill(json={"build": build + 1, "version": version})

        page.route("**/api/v2/release", newer)
        about = page.get_by_role("button", name=re.compile("^Help" if width < 600 else "^About")).first
        page.mouse.move(*(size // 2 for size in page.viewport_size.values()))
        for _ in range(12):
            if about.count():
                break
            page.mouse.wheel(0, 300)
            page.wait_for_timeout(200)
        about.click()
        link = page.get_by_role("button", name=re.compile("^Release notes")).first
        expect(link).to_be_visible()
        expected = ((f"Version {build}", f"A newer version is on your server (build {build + 1}). Reload this page to get it.")
                    if build else (f"Version {label}", "A development build"))
        for text in expected:
            page.get_by_text(text).first.wait_for()
        if width >= 600:
            assert f"Connected to {host}" in page.locator("body").aria_snapshot()
        assert requests == [("GET", wp.origin + "/api/v2/release")]
        with context.expect_page(timeout=8000) as opened:
            link.click()
        notes = opened.value
        notes.wait_for_url(wp.origin + "/release-notes")
        assert "WordPerch" in notes.locator("body").inner_text()
        assert not errors
        print(engine.name, "sign-in origin, build comparison and same-server release notes passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 402, 874)
        verify(pw.webkit, 1194, 834)
