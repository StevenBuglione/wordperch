"""The owner's Libraries page in the packaged web admin (#186).

The owner opens Admin, then Libraries. The library readers sign in to is listed first, from the real server's
/api/v2/admin/libraries, and Add library says that no other kind is installed: a server without #133's folders offers
none. The check runs against an isolated library with no model.

    tools/dev/gradlew :apps:web-kmp:verifyWebDistribution :services:server:distZip
    CHROME_BIN=/run/current-system/sw/bin/chromium python3 -I tests/integration/admin_libraries.py --screens /tmp/admin-libraries
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import fixture_server, stop, wait_for_server

WIDE = dict(width=1280, height=900)


def check(browser, wp, owner, screens):
    engine = browser.browser_type.name
    name, value = owner.split("=", 1)
    ctx = browser.new_context(service_workers="block", viewport=WIDE, reduced_motion="reduce")
    ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
    ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    page = ctx.new_page()
    page.set_default_timeout(15000)
    page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
    errors = []
    page.on("pageerror", lambda e: errors.append(e.name))
    asked = []
    page.on("request", lambda r: asked.append(r.method + " " + r.url.split("/api/v2/", 1)[-1]) if "/api/v2/admin/libraries" in r.url else None)

    def click(role, label):
        """Compose draws on a canvas: click the centre of the control its accessibility mirror places."""
        target = page.get_by_role(role, name=label, exact=True).first
        target.wait_for()
        page.wait_for_timeout(400)
        box = target.bounding_box()
        page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        page.wait_for_timeout(1200)

    def shot(step):
        if screens:
            # The accessibility mirror can run ahead of the canvas: let a frame paint first.
            page.wait_for_timeout(1200)
            page.screenshot(path=screens / f"{engine}-{step}.png")

    try:
        page.goto(wp.origin + "/reader/#/admin/libraries")
        page.get_by_text("Readers sign in here", exact=True).wait_for()
        page.get_by_text("Replace Kavita", exact=True).wait_for()
        assert page.get_by_role("button", name="Remove", exact=True).count() == 0, (engine, "the first library can't be removed")
        assert "GET admin/libraries" in asked, (engine, asked)
        shot("list")
        click("button", "Add library")
        page.get_by_text("No other kind of library is installed on this server.", exact=False).wait_for()
        shot("add")
        click("button", "Close")
        assert page.get_by_text("Add a library", exact=True).count() == 0, (engine, "Close hides the panel")
        assert not errors, (engine, errors)
        print(engine, browser.version, "passed: Libraries lists the first library and offers no kind to add")
    finally:
        ctx.close()


def run(browser, screens):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        code = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            _, owner = wp.request("setup/claim", body=dict(code=code, name="Synthetic"), status=201)
            check(browser, wp, owner, screens)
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
