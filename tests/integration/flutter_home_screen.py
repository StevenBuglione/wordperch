"""Open the reader as an app saved to a phone's Home Screen and check that it fills the screen (#358).

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_home_screen.py

Chromium reports the safe areas it is told to, as an iPhone does with its clock and home indicator. The page must keep
its full size, with no padding of its own, and Flutter's controls must move inside the safe areas. The bar iOS draws
and the keyboard need an iPhone or its simulator.
"""
import re

from playwright.sync_api import expect, sync_playwright

from flutter_reader import open_reader, reading_server

UPRIGHT = {"width": 402, "height": 874}
SIDEWAYS = {"width": 874, "height": 402}
CLOCK = {"top": 62, "bottom": 34, "left": 0, "right": 0}
SIDES = {"top": 0, "bottom": 20, "left": 62, "right": 62}
NONE = dict.fromkeys(CLOCK, 0)
SHELL = """() => {
    const box = e => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
    const page = getComputedStyle(document.body);
    return {looks: document.documentElement.classList.contains('installed'), view: box(document.querySelector('flutter-view')), screen: [0, 0, innerWidth, innerHeight],
            padding: page.padding, back: page.backgroundColor,
            colour: document.querySelector('meta[name="theme-color"]').content};
}"""


def protect(page, devtools, size, insets):
    """The page at this size with these safe areas. Flutter measures again when the size changes, as in a rotation."""
    devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": insets})
    page.set_viewport_size({"width": size["width"], "height": size["height"] - 1})
    page.set_viewport_size(size)
    page.wait_for_timeout(700)
    shell = page.evaluate(SHELL)
    assert shell["view"] == shell["screen"], shell
    assert shell["padding"] == "0px", shell
    return shell


def edges(page):
    """The distances from the page's highest and lowest buttons to the top and bottom of the screen."""
    boxes = [b.bounding_box() for b in page.get_by_role("button").all() if b.is_visible()]
    tall = page.viewport_size["height"]
    return min(b["y"] for b in boxes), tall - max(b["y"] + b["height"] for b in boxes)


def fills(browser, origin):
    errors = []
    page = open_reader(browser, origin, UPRIGHT["width"], UPRIGHT["height"], errors)
    try:
        devtools = page.context.new_cdp_session(page)
        plain = protect(page, devtools, UPRIGHT, NONE)
        assert plain["colour"] == "#0a0a0b", "an ordinary tab keeps its colour"
        controls = page.get_by_role("button", name=re.compile("^Reading mode")).first
        if not controls.is_visible():
            page.mouse.click(200, 430)
        expect(controls).to_be_visible()
        top, bottom = edges(page)
        protect(page, devtools, UPRIGHT, CLOCK)
        lower, higher = edges(page)
        assert lower - top > 40 and lower >= CLOCK["top"], f"The top controls moved from {top} to {lower}"
        assert higher > bottom, f"The bottom controls moved from {bottom} to {higher}"
        protect(page, devtools, SIDEWAYS, SIDES)
        for control in page.get_by_role("button").all():
            box = control.bounding_box() if control.is_visible() else None
            if box and box["width"] < 300:
                assert box["x"] >= SIDES["left"] - 1, (control.get_attribute("aria-label"), box)
        protect(page, devtools, UPRIGHT, CLOCK)
        assert edges(page) == (lower, higher), "turning back restores the safe areas"
        assert not errors, errors
    finally:
        page.context.close()


def matches(browser, origin):
    """What the browser paints outside an installed page has the colour of the page shown."""
    errors = []
    page = open_reader(browser, origin, UPRIGHT["width"], UPRIGHT["height"], errors)
    try:
        page.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true})")
        reading = page.url
        for address, back, colour in ((reading, "rgb(22, 21, 20)", "#161514"), (origin + "/reader/#/", "rgb(21, 21, 24)", "#151518")):
            page.goto("about:blank")
            page.goto(address)
            page.wait_for_selector("flutter-view", state="attached")
            page.wait_for_function("back => document.body.style.backgroundColor === back", arg=back)
            shell = page.evaluate(SHELL)
            assert shell["looks"] and shell["colour"] == colour, (address, shell)
        assert not errors, errors
    finally:
        page.context.close()


def opens(browser, origin):
    """The opening and recovery pages, in each look, before Flutter has started."""
    for mode, back, colour in (("DARK", "rgb(21, 21, 24)", "#151518"), ("PAPER", "rgb(244, 241, 234)", "#f4f1ea"),
                               ("CONTRAST", "rgb(21, 21, 24)", "#151518")):
        context = browser.new_context(viewport=UPRIGHT, service_workers="block")
        context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true});"
                                f"localStorage.setItem('wordperch.mode', '{mode}');")
        context.route("**/flutter_bootstrap.js", lambda route: route.fulfill(body="", content_type="text/javascript"))
        page = context.new_page()
        context.new_cdp_session(page).send("Emulation.setSafeAreaInsetsOverride", {"insets": CLOCK})
        page.goto(origin + "/reader/")
        found = page.evaluate("""() => {
            const at = id => { const e = document.getElementById(id), s = getComputedStyle(e);
              return [s.paddingTop, s.paddingBottom, s.backgroundColor, e.getBoundingClientRect().height]; };
            const opening = at('opening');
            document.getElementById('recovery').showModal();
            return {opening, recovery: at('recovery'), back: getComputedStyle(document.body).backgroundColor,
                    colour: document.querySelector('meta[name="theme-color"]').content};
        }""")
        assert found == {"opening": ["62px", "34px", back, 874], "recovery": ["86px", "58px", back, 874],
                         "back": back, "colour": colour}, (mode, found)
        context.close()


if __name__ == "__main__":
    with reading_server() as (wp, _), sync_playwright() as pw, pw.chromium.launch() as chromium:
        opens(chromium, wp.origin)
        fills(chromium, wp.origin)
        matches(chromium, wp.origin)
        print("The reader fills a Home Screen app and keeps its controls inside the safe areas")
