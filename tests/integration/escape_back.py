"""One Escape press goes back exactly one step in the packaged web reader, with an isolated library and no model.

Escape reaches the app two ways: Compose's own key handling when one of its controls has focus, and a window
`keyup` listener for when none does, which skips events Compose consumed. Each case presses Escape once from a
book page, a shelf, the reader, an open sheet and an open menu, both after a pointer click and after Tab moved
Compose focus. A screen goes back one history entry; a sheet or menu closes and the screen under it stays.
A window listener records whether Compose consumed each press, so the run proves it exercised both handlers.

    tools/dev/gradlew :apps:web-kmp:verifyWebDistribution :services:server:distZip
    CHROME_BIN=/run/current-system/sw/bin/chromium python3 -I tests/integration/escape_back.py --screens /tmp/escape-back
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

DESKTOP = dict(width=1440, height=1000)
# The Series and Authors shelves open from buttons in the phone-width Library header.
NARROW = dict(width=402, height=874)
RECORD = """window.__escapes = [];
window.addEventListener('keyup', (e) => { if (e.key === 'Escape') window.__escapes.push(e.defaultPrevented); });"""


def check(browser, wp, reader, book, screens):
    engine = browser.browser_type.name
    name, value = reader.split("=", 1)
    handled = set()

    def open_page(size):
        ctx = browser.new_context(service_workers="block", viewport=size, reduced_motion="reduce")
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = ctx.new_page()
        page.set_default_timeout(15000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.add_init_script(RECORD)
        errors = []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.goto(wp.origin + "/reader/#/library")
        page.get_by_role("tab", name="Library", exact=True).wait_for()
        return ctx, page, errors

    def click(page, role, label):
        """Compose draws on a canvas: click the centre of the control its accessibility mirror places."""
        target = page.get_by_role(role, name=label, exact=True).first
        target.wait_for()
        page.wait_for_timeout(400)
        box = target.bounding_box()
        page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        page.wait_for_timeout(1200)

    def where(page):
        return page.url.split("#", 1)[1], page.evaluate("history.state && history.state.wpDepth")

    def case(label, size, steps, leaves, marker=None):
        """[leaves]: the address one Escape returns to, or None when it only closes [marker]."""
        for keyboard in (False, True):
            tag = f"{engine} {label} ({'Tab' if keyboard else 'pointer'})"
            ctx, page, errors = open_page(size)
            try:
                for role, text in steps:
                    click(page, role, text)
                if marker:
                    page.get_by_text(marker, exact=True).first.wait_for()
                address, depth = where(page)
                if keyboard:
                    page.keyboard.press("Tab")
                    page.wait_for_timeout(300)
                page.evaluate("window.__escapes.length = 0")
                page.keyboard.press("Escape")
                page.wait_for_timeout(1500)
                presses = page.evaluate("window.__escapes")
                assert len(presses) == 1, (tag, "expected one keyup", presses)
                handled.add(presses[0])
                after, after_depth = where(page)
                if leaves is None:
                    assert page.get_by_text(marker, exact=True).count() == 0, (tag, "Escape left it open")
                    assert (after, after_depth) == (address, depth), (tag, "Escape also left the screen", address, depth, after, after_depth)
                else:
                    assert (after, after_depth) == (leaves, depth - 1), (tag, "not one step back", address, depth, after, after_depth)
                assert not errors, (tag, errors)
                if screens:
                    page.screenshot(path=screens / f"{engine}-{label.replace(' ', '-')}-{'tab' if keyboard else 'pointer'}.png")
                print(tag, "passed:", address, "->", after, "consumed by Compose" if presses[0] else "window listener")
            finally:
                ctx.close()

    lantern = ("button", "The Lantern")
    case("book page", DESKTOP, [lantern], "/library")
    case("reader", DESKTOP, [lantern, ("button", "Start reading")], f"/book/{book}")
    case("shelf", NARROW, [("button", "Series")], "/library")
    case("sheet", DESKTOP, [lantern, ("button", "Start reading"), ("button", "Contents")], None, "This book has no chapter list.")
    case("menu", DESKTOP, [lantern, ("button", "More")], None, "Mark as finished")
    # Both paths ran: Compose consumed some presses itself, and the window listener caught the rest.
    assert handled == {True, False}, (engine, "only one Escape handler was exercised", handled)
    print(engine, browser.version, "passed: every Escape went back exactly one step")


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
