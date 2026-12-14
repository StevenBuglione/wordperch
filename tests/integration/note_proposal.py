"""Suggest changes from a selection in Notes, in the packaged reader, with an isolated library and no model.

Two synthetic notes are selected, a suggestion is asked for once, rejected without a write, asked for
again and one change applied and undone. Phones use touch; a desktop window uses only Tab and Enter.
The check watches every request the page sends and the server's notes and Intelligence usage afterwards.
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

FIRST = STORY.split(". ", 1)[0] + "."
SECOND = STORY.split(". ", 1)[1]


def check(browser, wp, reader, book, phone, screens):
    label = browser.browser_type.name + ("-phone" if phone else "-desktop")
    keys = not phone
    ids = {}
    for name, body, quote in (("question", "Who has the iron key?", FIRST), ("promise", "Jory keeps the lantern lit.", SECOND)):
        start = STORY.index(quote)
        note = dict(id=str(uuid4()), body=body, quote=quote, href="a.xhtml", start=start, end=start + len(quote), chapter=1)
        wp.request(f"books/{book}/notes", session=reader, body=note, status=201)
        ids[name] = note["id"]

    def bodies():
        notes = wp.request(f"books/{book}/notes", session=reader)[0]["notes"]
        return {n["id"]: n["body"] for n in notes if n["id"] in ids.values()}

    before = bodies()
    usage = wp.request("me/intelligence/usage", session=reader)[0]
    name, value = reader.split("=", 1)
    # A portrait desktop window holds the whole suggestion, so Tab never has to scroll the canvas.
    size = dict(width=402, height=874) if phone else dict(width=1440, height=1700)
    with browser.new_context(service_workers="block", viewport=size, has_touch=phone, reduced_motion="reduce") as ctx:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = ctx.new_page()
        page.set_default_timeout(10000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, writes = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: writes.append(r.method + " " + r.url.split("/api/v2/", 1)[-1]) if r.method != "GET" else None)

        def into_view(target):
            """Compose draws on a canvas, so scroll it with the wheel until the target clears the footer."""
            height = size["height"]
            for _ in range(12):
                box = target.bounding_box()
                if box["y"] >= 60 and box["y"] + box["height"] <= height - 110:
                    return
                page.mouse.move(size["width"] / 2, height / 2)
                page.mouse.wheel(0, box["y"] - height / 3)
                page.wait_for_timeout(400)
                if target.bounding_box() == box:
                    return  # Fixed in place, like the footer buttons.

        def fresh():
            """Show the latest frame. WebKit's capture of the canvas can trail Compose by one frame until
            something redraws it, so the window is resized by a pixel and back."""
            page.wait_for_timeout(120)
            if browser.browser_type.name == "webkit":
                page.set_viewport_size(dict(size, height=size["height"] + 1))
                page.set_viewport_size(size)
            page.wait_for_timeout(150)

        def tab_to(target, around):
            """Move Compose focus with Tab onto the target.

            The accessibility mirror does not follow Compose focus, so the check reads the target's pixels:
            it starts unfocused, and the first Tab that changes them without moving it put focus there."""
            def shot():
                box = target.bounding_box()
                x, y = max(box["x"] - around, 0), max(box["y"] - around, 0)
                area = dict(x=x, y=y, width=min(box["x"] + box["width"] + around, size["width"]) - x,
                            height=min(box["y"] + box["height"] + around, size["height"]) - y)
                return box, page.screenshot(clip=area)

            fresh()
            box, previous = shot()
            for _ in range(80):
                page.keyboard.press("Tab")
                fresh()
                moved, current = shot()
                if moved == box and current != previous:
                    return
                box, previous = moved, current
            raise AssertionError((label, "Tab never reached", target))

        def press(target, around=-3):
            """[around] widens the area read for focus: a change card draws its ring at the card's edge."""
            target.wait_for()
            page.wait_for_timeout(350)
            into_view(target)
            if keys:
                tab_to(target, around)
                page.keyboard.press("Enter")
            else:
                target.tap(force=True)
            page.wait_for_timeout(700)

        def button(text):
            return page.get_by_role("button", name=text, exact=True)

        def choose(text):
            return page.get_by_role("checkbox").filter(has_text=text).first

        def select_and_open():
            press(button("Select notes"))
            press(choose("Who has the iron key?"))
            press(choose("Jory keeps the lantern lit."))
            page.get_by_text("2 selected", exact=True).wait_for()
            press(button("Suggest for 2"))
            page.get_by_text("reads only the 2 selected notes, on this device", exact=False).wait_for()

        def flow():
            page.goto(wp.origin + "/reader/#/notebook")
            select_and_open()
            assert not writes, (label, "selecting or opening wrote", writes)
            press(button("Suggest changes"))
            page.get_by_text("Nothing was sent to a model or another server", exact=False).wait_for()
            if screens:
                page.screenshot(path=screens / (label + "-suggested.png"))
            assert not writes, (label, "suggesting wrote", writes)
            press(button("Reject"))
            page.get_by_text("Nothing changed.", exact=True).wait_for()
            assert not writes and bodies() == before, (label, "Reject changed notes", writes)

            select_and_open()
            press(button("Suggest changes"))
            link = choose("Link two notes")
            press(link, around=22)
            with page.expect_response(lambda r: r.request.method == "PATCH") as first:
                press(button("Apply 1 change"))
            assert first.value.ok
            page.get_by_text("1 change applied.", exact=True).wait_for()
            page.wait_for_timeout(500)
            after = bodies()
            tag = after[ids["question"]].rsplit(" ", 1)[-1]
            assert tag.startswith("#") and after == {i: before[i] + " " + tag for i in before}, (label, after)
            if screens:
                page.screenshot(path=screens / (label + "-applied.png"))
            press(button("Undo"))
            page.get_by_text("Undone. Your notes are as they were.", exact=True).wait_for()
            page.wait_for_timeout(500)
            assert bodies() == before, (label, "Undo left", bodies())
            patches = [w for w in writes if w.startswith("PATCH")]
            restores = [w for w in writes if w.endswith("/restore")]
            assert len(patches) == 2 and len(restores) == 2 and len(writes) == 4, (label, writes)
            assert not errors, errors

        try:
            flow()
        except Exception:
            if screens:
                page.screenshot(path=screens / (label + "-failed.png"))
            raise
    assert wp.request("me/intelligence/usage", session=reader)[0] == usage
    print(label, browser.version, "passed: one suggestion per Suggest changes, Reject wrote nothing, apply and undo restored the notes")


def run(browser, phone, screens):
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
            check(browser, wp, reader, book, phone, screens)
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
                for phone in (True, False):
                    run(browser, phone, args.screens)
