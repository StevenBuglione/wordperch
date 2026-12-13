"""Edit a note in the notebook with the network off, reopen the reader online and check it is sent once.

Runs the production Wasm reader against the packaged server with an isolated library, in phone,
tablet and desktop browser profiles. No model, provider or private account is involved.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
from uuid import uuid4

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import STORY, fixture_server, stop, synthetic_reading, wait_for_server

PROFILES = {
    "phone": dict(viewport=dict(width=402, height=874), has_touch=True, is_mobile=True),
    "tablet": dict(viewport=dict(width=1194, height=834), has_touch=True),
    "desktop": dict(viewport=dict(width=1440, height=900)),
}


def tap(target):
    """Click the centre of what Compose draws: the accessibility element itself takes no keyboard focus."""
    box = target.bounding_box()
    target.page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)


def entry(wp, reader, note):
    return next(n for n in wp.request("notebook", session=reader)[0]["notes"] if n["id"] == note)


def check(browser, wp, reader, book, profile, screens):
    label = f"{browser.browser_type.name}-{profile}"
    original, mine = f"A promise at dusk ({profile}).", f"Jory kept the lantern lit ({profile})."
    note = str(uuid4())
    wp.request(f"books/{book}/notes", session=reader, status=201, body=dict(
        id=note, body=original, quote=STORY, href="a.xhtml", start=0, end=len(STORY), chapter=1))
    initial = entry(wp, reader, note)["revision"]
    name, value = reader.split("=", 1)
    with browser.new_context(service_workers="block", reduced_motion="reduce", **PROFILES[profile]) as ctx:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        ctx.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, changes = [], []

        def watch(page):
            page.set_default_timeout(12000)
            page.on("pageerror", lambda e: errors.append(e.name))
            page.on("request", lambda r: changes.append(r.url) if r.method == "PATCH" else None)

        def shot(page, step):
            if screens:
                page.wait_for_timeout(500)
                page.screenshot(path=screens / f"{label}-{step}.png")

        page = ctx.new_page()
        watch(page)
        page.goto(wp.origin + "/reader/#/notebook")
        page.get_by_role("button").filter(has_text=original).first.wait_for()
        page.wait_for_timeout(600)
        tap(page.get_by_role("button").filter(has_text=original).first)
        edit = page.get_by_role("button", name="Edit note", exact=True)
        edit.wait_for()
        page.wait_for_timeout(400)
        tap(edit)
        save = page.get_by_role("button", name="Save changes", exact=True)
        save.wait_for()
        page.wait_for_timeout(500)
        page.keyboard.press("Home")
        page.keyboard.press("Shift+End")
        # Typing over a selection at once stops Compose for the web from updating the page (#116).
        page.wait_for_timeout(200)
        page.keyboard.type(mine, delay=30)
        page.wait_for_timeout(300)
        assert save.is_enabled(), label + " did not take the edit"

        # The network goes away before Save: the edit stays on this device and says so.
        ctx.set_offline(True)
        tap(save)
        page.get_by_text("Waiting to sync", exact=True).wait_for()
        page.get_by_text(mine, exact=True).first.wait_for()
        shot(page, "waiting")
        assert entry(wp, reader, note)["body"] == original, label + " changed the server while offline"
        page.close()

        # Back online, a fresh start of the reader sends the waiting edit once.
        assert changes == [f"{wp.origin}/api/v2/notes/{note}"], (label, changes)  # the attempt that found no network
        changes.clear()
        ctx.set_offline(False)
        page = ctx.new_page()
        watch(page)
        with page.expect_response(f"**/api/v2/notes/{note}") as sent:
            page.goto(wp.origin + "/reader/#/notebook")
        assert sent.value.ok, (label, sent.value.status)
        assert sent.value.request.post_data_json == dict(body=mine, expectedRevision=initial), label
        page.get_by_role("button").filter(has_text=mine).first.wait_for()
        page.wait_for_timeout(1500)
        assert page.get_by_text("Waiting to sync", exact=True).count() == 0, label + " still shows the edit waiting"
        shot(page, "sent")
        saved = entry(wp, reader, note)
        assert saved["body"] == mine and saved["revision"] == initial + 1, (label, saved)
        assert changes.count(f"{wp.origin}/api/v2/notes/{note}") == 1, (label, changes)
        assert not errors, (label, errors)
    print(label, browser.version, "kept the offline edit and sent it once")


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
            for profile in PROFILES:
                check(browser, wp, reader, book, profile, screens)
        finally:
            stop(process)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New directory for synthetic captures")
    parser.add_argument("--chromium", action="store_true", help="Only Chromium")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(mode=0o700, parents=True)
    with sync_playwright() as play:
        chrome = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                      args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        engines = ((play.chromium, chrome),) if args.chromium else ((play.webkit, {}), (play.chromium, chrome))
        for engine, options in engines:
            with engine.launch(**options) as browser:
                run(browser, args.screens)
