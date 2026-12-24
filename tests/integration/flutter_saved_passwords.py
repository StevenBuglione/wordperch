"""Check what a password manager in the browser is given, and when: the first account, signing in, a new password."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401

import subprocess

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, focus_field, settings, sign_out, signed_out
from flutter_setup import printed_link
from intelligence_demo import fixture_server, stop, wait_for_server

FIRST = "Six blue lanterns by the sea."
SECOND = "Three umbrellas in the park."

# A browser and its password manager offer to save when a form is sent, and read the fields' autocomplete names.
WATCH = """addEventListener('submit', (event) => {
  window.offers = window.offers || [];
  window.offers.push([...event.target.elements].filter((field) => field.type !== 'submit')
    .map((field) => [field.autocomplete, field.value]));
}, true)"""


def offers(page):
    return page.evaluate("() => { const all = window.offers || []; window.offers = []; return all; }")


def enter(page, label, value):
    focus_field(page, page.get_by_role("textbox", name=label, exact=True))
    page.keyboard.press("ControlOrMeta+a")
    page.keyboard.insert_text(value)
    page.wait_for_timeout(180)


def middle(box):
    return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2


def by_touch(browser, origin, places):
    """The same page as a reader without assistive technology has it, where Flutter draws every field itself."""
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.add_init_script(WATCH)
    page.goto(origin + "/reader/")
    page.wait_for_timeout(6500)

    def fill(password):
        for place, value in ((places["Username"], "Alex"), (places["Password"], password)):
            page.mouse.click(*place)
            page.wait_for_timeout(400)
            page.keyboard.press("ControlOrMeta+a")
            page.keyboard.insert_text(value)
            page.wait_for_timeout(200)
        page.keyboard.press("Enter")

    with page.expect_response(lambda r: r.url.endswith("/auth/wordperch")) as refused:
        fill("not the right one")
    assert refused.value.status == 401
    page.wait_for_timeout(1500)
    assert offers(page) == [], "a refused password was offered for saving"
    with page.expect_response(lambda r: r.url.endswith("/auth/wordperch")) as accepted:
        fill(SECOND)
    assert accepted.value.ok
    page.wait_for_function("() => window.offers?.length", timeout=15000)
    assert offers(page) == [[["username", "Alex"], ["current-password", SECOND]]]
    page.close()


def verify(browser):
    with fixture_server() as (tmp, _, server, _, env, wp):
        env.pop("WORDPERCH_KAVITA_URL")
        log = tmp / "server.log"
        with log.open("w") as output:
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=output)
        page = browser.new_page(viewport={"width": 402, "height": 874})
        page.set_default_timeout(16000)
        page.add_init_script(WATCH)
        try:
            wait_for_server(wp, process)
            link, _ = printed_link(log, process)
            page.goto(wp.origin + "/reader/" + link[link.index("#"):])
            accessible(page)
            click(page, "Continue")

            page.get_by_role("heading", name="Create your account", exact=True).wait_for()
            enter(page, "Username", "Alex")
            enter(page, "Password", "short")
            click(page, "Continue")
            page.get_by_text("at least 15 characters").first.wait_for()
            assert offers(page) == [], "a password nobody accepted was offered for saving"
            enter(page, "Password", FIRST)
            click(page, "Continue")
            page.get_by_role("heading", name="Save your password and code", exact=True).wait_for()
            assert offers(page) == [[["username", "Alex"], ["new-password", FIRST]]]
            click(page, "I’ve saved them")
            click(page, "Finish later")
            button(page, "Continue setup").wait_for()

            settings(page)
            page.get_by_role("button", name="Alex").first.click()
            page.wait_for_timeout(500)
            click(page, "Password")
            page.get_by_role("heading", name="Choose a new password", exact=True).wait_for()
            enter(page, "Current password", FIRST)
            enter(page, "New password", SECOND)
            click(page, "Change password")
            page.get_by_role("heading", name="Save your password and code", exact=True).wait_for()
            saved = offers(page)
            assert len(saved) == 1 and dict(saved[0]) == {
                "username": "Alex", "current-password": FIRST, "new-password": SECOND}, saved
            click(page, "I’ve saved them")
            click(page, "Back")
            sign_out(page)
            signed_out(page)
            places = {name: middle(page.get_by_role("textbox", name=name, exact=True).bounding_box())
                      for name in ("Username", "Password")}

            enter(page, "Username", "Alex")
            enter(page, "Password", FIRST)
            click(page, "Sign in")
            page.get_by_text("Check your username").first.wait_for()
            assert offers(page) == [], "a refused password was offered for saving"
            enter(page, "Password", SECOND)
            click(page, "Sign in")
            expect(button(page, "Continue setup")).to_be_visible()
            assert offers(page) == [[["username", "Alex"], ["current-password", SECOND]]]
            page.close()
            by_touch(browser, wp.origin, places)
            print(browser.browser_type.name, "saves an accepted password with its username, and no other", flush=True)
        finally:
            stop(process)


if __name__ == "__main__":
    with sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit):
            with engine.launch() as browser:
                verify(browser)
