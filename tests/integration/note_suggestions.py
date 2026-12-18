"""Exercise the packaged reader with an isolated library and no model or private account."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
from uuid import uuid4

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import STORY, brightness, fixture_server, stop, synthetic_reading, wait_for_server


def check(browser, wp, reader, book, phone, screens, *, flutter):
    label = browser.browser_type.name + ("-phone" if phone else "-tablet")
    entries = set()
    for body in ("", "A promise at dusk.", "Mara left the key.\n\n#explanation", "Jory waited.\n\n#recap"):
        note = dict(id=str(uuid4()), body=body, quote=STORY, href="a.xhtml", start=0, end=len(STORY), chapter=1)
        wp.request(f"books/{book}/notes", session=reader, body=note, status=201)
        if "#" not in body:
            entries.add(note["id"])
    before = wp.request("notebook", session=reader)[0]
    usage = wp.request("me/intelligence/usage", session=reader)[0]
    [proposal] = wp.request("notes/suggestions", session=reader)[0]["suggestions"]
    assert proposal["kind"] == "merge" and {proposal["note"]["id"], proposal["other"]["id"]} == entries
    name, value = reader.split("=", 1)
    size = dict(width=402, height=874) if phone else dict(width=1194, height=834)
    with browser.new_context(service_workers="block", viewport=size, has_touch=True, reduced_motion="reduce") as ctx:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = ctx.new_page()
        page.set_default_timeout(10000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, writes = [], []
        page.on("pageerror", lambda e: errors.append(e.name))

        def record(request):
            if request.method == "GET":
                return
            # Home reads quiz progress through the exact, read-only study request.
            if (flutter and request.method == "POST" and request.url == f"{wp.origin}/api/v2/books/{book}/study"
                    and (request.post_data_json or {}).get("mode") == "progress"):
                return
            writes.append(request.url)

        page.on("request", record)
        page.goto(wp.origin + "/reader/#/notebook")
        if flutter:
            from flutter_reader import accessible
            accessible(page)
            row = page.get_by_role("button", name="1 suggested change", exact=True)
        else:
            row = page.get_by_role("button").filter(has_text="1 suggested change")
        row.wait_for()
        page.wait_for_timeout(450)
        row.tap(force=True)
        skip = page.get_by_role("button", name="Skip", exact=True)
        skip.wait_for()
        if flutter:
            tree = page.locator("body").aria_snapshot()
            for caption in ("Merge two notes", "Before", "And", "After, one note", "A promise at dusk."):
                assert caption in tree, (caption, tree[-1500:])
            assert tree.count(STORY) >= 3, tree[-1600:]
            skip.scroll_into_view_if_needed()
        page.wait_for_timeout(900)
        if screens:
            page.screenshot(path=screens / (label + "-proposal.png"))
        box = page.get_by_role("button", name="Accept", exact=True).bounding_box()
        if flutter:
            assert box and 0 <= box["y"] <= size["height"] - box["height"] + 1, box
        assert box and brightness(page, box) > .4, label + " did not paint the merge preview"
        with page.expect_response("**/api/v2/notes/suggestions/*/skip") as reply:
            skip.tap(force=True)
        assert reply.value.ok
        # Flutter also sends a duplicate to the screen reader's live region.
        surface = page.locator("flt-semantics") if flutter else page
        surface.get_by_text("Nothing to suggest right now.", exact=True).wait_for()
        page.wait_for_timeout(900)
        if screens:
            page.screenshot(path=screens / (label + "-skipped.png"))
        assert brightness(page, box) < .05, label + " still shows the action after Skip"
        assert not errors and writes == [reply.value.url], (errors, writes)
    assert not wp.request("notes/suggestions", session=reader)[0].get("suggestions")
    assert wp.request("notebook", session=reader)[0] == before
    assert wp.request("me/intelligence/usage", session=reader)[0] == usage
    print(label, browser.version, "passed with unchanged notes and usage")


def run(browser, phone, screens, *, flutter):
    with fixture_server(compare=True, flutter=flutter) as (tmp, books, server, _, env, wp):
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
            check(browser, wp, reader, book, phone, screens, flutter=flutter)
        finally:
            stop(process)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--flutter", action="store_true")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(mode=0o700, parents=True, exist_ok=True)
    with sync_playwright() as play:
        chrome = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                      args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        for engine, options in ((play.webkit, {}), (play.chromium, chrome)):
            with engine.launch(**options) as browser:
                for phone in (False, True):
                    run(browser, phone, args.screens, flutter=args.flutter)
