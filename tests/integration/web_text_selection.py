"""Type over selected text in a web text field at once, as a quick typist does, and keep the page live.

Compose Multiplatform 1.13 restores a field's previous selection onto its hidden browser input after
the text has already been shortened, and the browser rejects that (#116). Runs the production Wasm
reader against the packaged server with an isolated library, with no pause between selecting and typing.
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
from notebook_offline import PROFILES, entry, tap

# What each step selects, then what is typed straight after it. Every step ends shorter than it began.
STEPS = (
    (("ControlOrMeta+a",), "Jory kept the lantern lit."),
    (("End", "Shift+Home"), "Kept."),
    (("ControlOrMeta+a", "Backspace"), "Lit."),
)


def check(browser, wp, reader, book, profile, screens):
    label = f"{browser.browser_type.name}-{profile}"
    original = f"A promise at dusk, written on the {profile} before anyone else was awake."
    note = str(uuid4())
    wp.request(f"books/{book}/notes", session=reader, status=201, body=dict(
        id=note, body=original, quote=STORY, href="a.xhtml", start=0, end=len(STORY), chapter=1))
    name, value = reader.split("=", 1)
    with browser.new_context(service_workers="block", reduced_motion="reduce", **PROFILES[profile]) as ctx:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        ctx.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page = ctx.new_page()
        page.set_default_timeout(12000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(wp.origin + "/reader/#/notebook")
        row = page.get_by_role("button").filter(has_text=original).first
        row.wait_for()
        page.wait_for_timeout(600)
        tap(row)
        edit = page.get_by_role("button", name="Edit note", exact=True)
        edit.wait_for()
        page.wait_for_timeout(400)
        tap(edit)
        save = page.get_by_role("button", name="Save changes", exact=True)
        save.wait_for()
        field = page.get_by_role("textbox").first
        page.wait_for_timeout(500)
        typed = original
        for keys, typed in STEPS:
            for key in keys:
                page.keyboard.press(key)
            page.keyboard.type(typed, delay=30)
            page.wait_for_timeout(600)
            assert not errors, (label, keys, errors)
            shown = field.evaluate("e => 'value' in e ? e.value : e.textContent")
            assert shown == typed, (label, keys, shown)
            # The page still updates: Save notices the change.
            assert save.is_enabled(), (label, keys, "Save did not notice the change")
        if screens:
            page.screenshot(path=screens / f"{label}-typed.png")
        with page.expect_response(f"**/api/v2/notes/{note}") as sent:
            tap(save)
        assert sent.value.ok and sent.value.request.post_data_json["body"] == typed, label
        assert entry(wp, reader, note)["body"] == typed, label
        page.get_by_role("button", name="Edit note", exact=True).wait_for()
        assert not errors, (label, errors)
    print(label, browser.version, "kept the page live and saved what was typed")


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
