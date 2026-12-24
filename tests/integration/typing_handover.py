"""Check that a field keeps every key typed before Flutter takes it over, with an intercepted, empty origin.

With a screen reader's tree on, the browser focuses a field first and Flutter writes its old text back a
moment later. This page plays that part of Flutter, so the test needs no server and no built reader.
"""
import argparse
import os
from pathlib import Path
import shutil

from playwright.sync_api import sync_playwright


ROOT = Path(__file__).resolve().parents[2]
TYPING = ROOT / "apps/flutter/web_reader/typing.js"
PAGE = """<title>Typing test</title>
<input id="field" data-semantics-role="text-field"><textarea id="note" data-semantics-role="text-field"></textarea>
<input id="other" data-semantics-role="text-field"><input id="plain">
<script>
  const told = {};
  function takeOver(id, text) {
    const field = document.getElementById(id);
    let last = text;
    const changed = () => { if (field.value !== last) told[id] = last = field.value; };
    field.addEventListener('input', changed);
    field.value = text;
    field.setSelectionRange(text.length, text.length);
  }
  function write(id, text) {
    const field = document.getElementById(id);
    field.value = text;
    field.setSelectionRange(text.length, text.length);
  }
</script>"""


def fresh(browser):
    context = browser.new_context(service_workers="block")
    context.route("**/*", lambda r: r.fulfill(status=200, content_type="text/html", body=PAGE))
    page = context.new_page()
    page.goto("http://wordperch.test/")
    page.add_script_tag(path=str(TYPING))
    return page


def held(page, name):
    page.wait_for_timeout(80)
    return page.evaluate("id => [document.getElementById(id).value, told[id] ?? null]", name)


def check(browser):
    page = fresh(browser)
    for name in ("field", "note"):
        page.click(f"#{name}")
        page.keyboard.type("made")
        page.evaluate("id => takeOver(id, '')", name)
        page.keyboard.type(" up")
        assert held(page, name) == ["made up", "made up"], held(page, name)
        page.evaluate("id => write(id, '')", name)
        assert held(page, name) == ["made up", "made up"], "a second old text"

    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("early")
    page.evaluate("takeOver('field', 'early'); told.field = null")
    page.evaluate("write('field', 'Early')")
    assert held(page, "field")[0] == "Early", "Flutter's own correction stays"

    page = fresh(browser)
    page.evaluate("write('field', 'old')")
    page.click("#field")
    page.keyboard.press("Control+a")
    page.keyboard.type("new")
    page.evaluate("takeOver('field', 'old')")
    assert held(page, "field") == ["new", "new"], "typed over the old text"

    page = fresh(browser)
    page.click("#field")
    page.evaluate("""() => {
        const field = document.getElementById('field');
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, 'from a manager');
        field.dispatchEvent(new Event('input', {bubbles: true}));
        takeOver('field', '');
    }""")
    assert held(page, "field") == ["from a manager", "from a manager"], "a password manager's fill"

    for leave in ("Enter", "other", "wait"):
        page = fresh(browser)
        page.click("#field")
        page.keyboard.type("sent")
        page.evaluate("takeOver('field', 'sent')")
        if leave == "Enter":
            page.keyboard.press("Enter")
        elif leave == "other":
            page.click("#other")
        else:
            page.wait_for_timeout(3200)
        page.evaluate("write('field', '')")
        assert held(page, "field")[0] == "", f"cleared after {leave}"
        assert page.evaluate("!Object.hasOwn(document.getElementById('field'), 'value')"), leave

    page = fresh(browser)
    page.click("#plain")
    page.keyboard.type("x")
    page.evaluate("write('plain', '')")
    assert held(page, "plain")[0] == "", "other fields are left alone"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=("chromium", "webkit", "firefox"), default="chromium")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Typing checks require Python assertions")
    with sync_playwright() as play:
        options = {}
        if args.engine == "chromium":
            options = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                           args=["--disable-background-networking"])
        with getattr(play, args.engine).launch(**options) as browser:
            check(browser)
    print(args.engine, "every early key kept, corrections and cleared fields respected")
