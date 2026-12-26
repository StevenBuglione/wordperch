"""Type into the sign-in page the moment a field has focus, with a screen reader's tree on.

While the field keeps focus until Flutter listens to it, every key must arrive with typing.js. Without it keys must
still be lost: once they aren't, Flutter has fixed its side and typing.js can go. Run it on each Flutter upgrade, in
Chromium and WebKit.
"""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401

import argparse
import json

from browser import sync_playwright

from flutter_contract import reading_server
from wording import WORDS


FILL = """text => {
    let field = document.activeElement;
    while (field?.shadowRoot?.activeElement) field = field.shadowRoot.activeElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, text);
    field.dispatchEvent(new Event('input', {bubbles: true}));
}"""


# A password manager in one go: both fields, and with `press` the button too, before Flutter gets a turn.
TOGETHER = """([texts, press]) => {
    const all = (root, wanted) => [...root.querySelectorAll('*')].flatMap(
        node => [...(node.matches(wanted) ? [node] : []), ...(node.shadowRoot ? all(node.shadowRoot, wanted) : [])]);
    for (const [name, text] of Object.entries(texts)) {
        const field = all(document, `[aria-label="${name}"]`)[0];
        field.focus();
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, text);
        field.dispatchEvent(new Event('input', {bubbles: true}));
    }
    if (press) all(document, '[role=button]').find(node => node.textContent.trim() === press).click();
}"""


def opened(browser, origin, *, kept, sent):
    context = browser.new_context(viewport={"width": 402, "height": 874}, service_workers="block", reduced_motion="reduce")
    context.set_default_timeout(20000)

    def refuse(route):
        sent.append(json.loads(route.request.post_data))
        route.fulfill(status=401, content_type="application/json", body='{"code": "sign_in_failed", "message": "no"}')

    context.route("**/api/v2/auth/wordperch", refuse)
    if not kept:
        context.route("**/typing.js", lambda route: route.fulfill(content_type="text/javascript", body=""))
    page = context.new_page()
    page.goto(origin + "/reader/")
    page.locator("flt-semantics-placeholder").first.evaluate("node => node.click()")
    page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True).wait_for()
    page.wait_for_timeout(1500)
    return page


def enter(page, way, text):
    if way == "fill":
        page.evaluate(FILL, text)
    else:
        for letter in text:
            page.keyboard.type(letter)
            if way in ("person", "tab"):
                page.wait_for_timeout(60)


def attempt(page, way, number, sent):
    username, password = f"reader{number:02d}", f"a made-up password {number:02d}"
    before = len(sent)
    if way in ("together", "pressed"):
        page.evaluate(TOGETHER, [{WORDS.settingsUsername: username, WORDS.settingsPassword: password}, WORDS.optionsAccountSignIn if way == "pressed" else None])
        page.wait_for_timeout(1200)
        if way == "together":
            page.get_by_role("button", name=WORDS.optionsAccountSignIn, exact=True).click()
            page.wait_for_timeout(900)
        return wrong(sent, before, username, password)
    field = page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True)
    field.focus()
    page.keyboard.press("Control+a")
    enter(page, way, username)
    secret = page.get_by_role("textbox", name=WORDS.settingsPassword, exact=True)
    if way == "tab":
        page.keyboard.press("Tab")
        page.wait_for_timeout(100)
    else:
        page.wait_for_timeout({"person": 300, "hurry": 0}.get(way, 1000))
        secret.focus()
    page.keyboard.press("Control+a")
    enter(page, way, password)
    page.wait_for_timeout(1200)
    page.get_by_role("button", name=WORDS.optionsAccountSignIn, exact=True).click()
    page.wait_for_timeout(900)
    return wrong(sent, before, username, password)


def wrong(sent, before, username, password):
    got = sent[-1] if len(sent) > before else {}
    lost = {name: got.get(name) for name, wanted in (("username", username), ("password", password)) if got.get(name) != wanted}
    if lost:
        print("   made-up text, as sent:", json.dumps(lost), flush=True)
    return list(lost)


def check(browser, origin, tries):
    lost = {}
    for kept in (True, False):
        for way in ("person", "atonce", "fill", "tab", "hurry", "together", "pressed"):
            sent = []
            page = opened(browser, origin, kept=kept, sent=sent)
            missing = [name for n in range(tries) for name in attempt(page, way, n, sent)]
            page.context.close()
            lost[kept, way] = missing
            print(f"{'with' if kept else 'without'} typing.js, {way}: {len(missing)} of {2 * tries} fields lost keys"
                  f" ({missing.count('username')} usernames, {missing.count('password')} passwords)", flush=True)
    assert not any(missing for (kept, _), missing in lost.items() if kept), "typing.js lost keys"
    assert any(missing for (kept, _), missing in lost.items() if not kept), (
        "Flutter keeps early keys on its own now: remove typing.js, this test and typing_handover.py")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=("chromium", "webkit"), default="chromium")
    parser.add_argument("--tries", type=int, default=10)
    parser.add_argument("--web", type=Path, help="a built reader, if not this checkout's")
    args = parser.parse_args()
    with reading_server(owner=True, web_root=args.web) as (wp, _, _), sync_playwright() as play:
        with getattr(play, args.engine).launch() as browser:
            check(browser, wp.origin, args.tries)
    print(args.engine, "early keys reach Flutter")
