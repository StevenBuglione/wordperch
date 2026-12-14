"""Each tab keeps its place in the packaged web reader, and the browser's Back follows it (#103).

From Library a book is opened, read to the end of its last section and finished, and Finished's link opens Notes. Library on the tab
bar comes back to Finished at the same history depth, and the browser's Back steps through the reader
and the book to Library. From another tab's root, Back goes Home. Selecting the tab that is showing
keeps the address and the depth. The check runs against an isolated library with no model.

    tools/dev/gradlew :apps:web-kmp:verifyWebDistribution :services:server:distZip
    CHROME_BIN=/run/current-system/sw/bin/chromium python3 -I tests/integration/tab_history.py --screens /tmp/tab-history
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import fixture_server, stop, synthetic_reading, wait_for_server

# A phone-width window: the tab bar at the foot, and Finished's link to Notes.
NARROW = dict(width=402, height=874)


def check(browser, wp, reader, book, screens):
    engine = browser.browser_type.name
    name, value = reader.split("=", 1)
    ctx = browser.new_context(service_workers="block", viewport=NARROW, reduced_motion="reduce")
    ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
    ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    page = ctx.new_page()
    page.set_default_timeout(15000)
    page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
    errors = []
    page.on("pageerror", lambda e: errors.append(e.name))

    def click(role, label):
        """Compose draws on a canvas: click the centre of the control its accessibility mirror places."""
        target = page.get_by_role(role, name=label, exact=True).first
        target.wait_for()
        page.wait_for_timeout(400)
        box = target.bounding_box()
        page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        page.wait_for_timeout(1200)

    def where():
        return page.url.split("#", 1)[1], page.evaluate("history.state && history.state.wpDepth")

    def expect(step, address, depth):
        assert where() == (address, depth), (engine, step, "expected", (address, depth), "got", where())
        assert not errors, (engine, step, errors)
        if screens:
            page.screenshot(path=screens / f"{engine}-{step.replace(' ', '-')}.png")
        print(engine, step, "passed:", address, depth)

    try:
        page.goto(wp.origin + "/reader/#/library")
        page.get_by_role("tab", name="Library", exact=True).wait_for()
        page.wait_for_timeout(800)
        expect("library", "/library", 2)
        click("button", "The Lantern")
        expect("book", f"/book/{book}", 3)
        click("button", "Start")
        expect("reader", f"/reader/{book}", 4)
        # The synthetic book is one section: its end-of-chapter step (#181) offers Finish, which opens Finished. Finished
        # offers the book's notes, which opens the Notes tab. Library keeps what was open behind it.
        click("button", "Finish")
        expect("finished", f"/finished/{book}", 5)
        click("button", "Your notes")
        expect("notes from a finished book", "/notebook", 2)
        click("tab", "Library")
        expect("library keeps its screens", f"/finished/{book}", 5)
        # The browser's Back steps through Library's own screens.
        for step, address, depth in (("back to the reader", f"/reader/{book}", 4), ("back to the book", f"/book/{book}", 3),
                                     ("back to library", "/library", 2)):
            page.go_back()
            page.wait_for_timeout(1500)
            expect(step, address, depth)
        # Selecting the tab already showing moves nothing in the history.
        click("tab", "Library")
        expect("library reselected", "/library", 2)
        # From another tab's root, Back goes Home.
        click("tab", "Notebook")
        expect("notes", "/notebook", 2)
        page.go_back()
        page.wait_for_timeout(1200)
        expect("back to home", "/", 1)
        click("tab", "Library")
        expect("library at its root", "/library", 2)
        print(engine, browser.version, "passed: tabs keep their place and the browser's Back follows each tab")
    finally:
        ctx.close()


def run(browser, screens):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = synthetic_reading(tmp / "db", open_book=lambda b: wp.request(
                f"books/{b}/prepare", method="POST", session=reader)[0])
            check(browser, wp, reader, book, screens)
        finally:
            stop(process)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(mode=0o700, parents=True, exist_ok=True)
    with sync_playwright() as play:
        chrome = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                      args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        for engine, options in ((play.webkit, {}), (play.chromium, chrome)):
            with engine.launch(**options) as browser:
                run(browser, args.screens)
