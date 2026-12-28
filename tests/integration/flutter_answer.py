"""How soon the web reader answers a click, Back or Escape, and the frames it misses while a book opens and closes.

    python3 tests/integration/flutter_answer.py --web now=apps/flutter/build/reader --sizes phone web --runs 3

Each step starts at the browser's own time for the input. It ends at the first frame in which the reader's canvas looks
different, which can be up to one frame after it was drawn. That is what the page drew, not when a screen showed it. A
renderer that is software says so in its name, and its times say nothing about a real device.

With a screen reader's tree on, Flutter's web engine keeps a press back for up to 200 ms (ClickDebouncer). So one page
with the tree finds where the buttons are, and the times come from a second page without it, where the address proves
each step. No real book, account or server is used, and nothing makes a sound.
"""
import argparse
import json
import os
from pathlib import Path
import re
from statistics import median

from browser import expect, sync_playwright
from flutter_home import SIZES
from flutter_motion import filled
from flutter_reader import accessible, button, find_all_books, reading_server
from wording import WORDS

RENDERER = """() => {
    const gl = new OffscreenCanvas(8, 8).getContext('webgl2');
    const told = gl && gl.getExtension('WEBGL_debug_renderer_info');
    return gl ? gl.getParameter(told ? told.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : 'no WebGL';
}"""

WATCH = """() => {
    const small = Object.assign(document.createElement('canvas'), {width: 64, height: 64});
    const paper = small.getContext('2d', {willReadFrequently: true});
    const within = root => [...root.querySelectorAll('*')].flatMap(
        node => [...(node instanceof HTMLCanvasElement ? [node] : []), ...(node.shadowRoot ? within(node.shadowRoot) : [])]);
    const look = () => {
        paper.clearRect(0, 0, 64, 64);
        for (const canvas of within(document)) if (canvas.width && canvas.height) paper.drawImage(canvas, 0, 0, 64, 64);
        return paper.getImageData(0, 0, 64, 64).data;
    };
    const differs = (a, b) => { for (let i = 0; i < a.length; i++) if (Math.abs(a[i] - b[i]) > 2) return true; return false; };
    const seen = window.wpAnswer = {times: [], input: null, answered: null, running: true, calm: true};
    let still = look();
    const heard = event => { if (seen.input === null) seen.input = event.timeStamp; };
    for (const kind of ['pointerdown', 'keydown']) addEventListener(kind, heard, {capture: true, once: true});
    requestAnimationFrame(function tick(time) {
        seen.times.push(time);
        if (seen.answered === null) {
            const now = look();
            if (differs(still, now)) seen.input === null ? (seen.calm = false, still = now) : seen.answered = performance.now();
        }
        if (seen.running) requestAnimationFrame(tick);
    });
}"""

RESULT = """() => {
    const seen = window.wpAnswer;
    seen.running = false;
    return seen;
}"""


def middle(node):
    expect(node).to_be_in_viewport()
    box = node.bounding_box()
    return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2


def enter(context, origin, errors):
    page = context.new_page()
    page.set_default_timeout(20000)
    page.on("pageerror", lambda error: errors.append(str(error)[:120]))
    page.goto(origin + "/reader/#/library")
    return page


def places(page, width):
    """Where to press: the way into all books on a phone, the book, Back, and the button that starts it."""
    accessible(page)
    turns = grid = None
    if width < 600:
        expect(button(page, WORDS.librarySortMenu)).to_be_visible()
        heading, turns = find_all_books(page)
        page.wait_for_timeout(600)
        grid = middle(heading)
        page.mouse.click(*grid)
    expect(button(page, "The Lantern")).to_be_in_viewport()
    page.wait_for_timeout(900)
    book = middle(button(page, "The Lantern"))
    page.mouse.click(*book)
    expect(button(page, WORDS.libraryStart)).to_be_in_viewport()
    page.wait_for_timeout(900)
    return turns, grid, book, middle(button(page, "Back")), middle(button(page, WORDS.libraryStart))


def journey(page, size, found, rows, errors):
    turns, grid, book, back, start = found
    # Without the tree nothing says when the shelves are there. The address after the first press proves that they were.
    page.locator("flutter-view").first.wait_for(state="attached")
    page.wait_for_timeout(5000)
    if grid:
        page.mouse.move(size[0] * .5, size[1] * .5)
        for _ in range(turns):
            page.mouse.wheel(0, 240)
            page.wait_for_timeout(80)
        page.wait_for_timeout(600)
        page.mouse.click(*grid)
        page.wait_for_timeout(1500)
    shelf = page.url

    def step(name, act, address):
        page.wait_for_timeout(900)
        page.evaluate(WATCH)
        page.wait_for_timeout(350)
        page.wait_for_function("window.wpAnswer.times.length > 5")
        act()
        page.wait_for_function("window.wpAnswer.answered !== null", timeout=10000)
        page.wait_for_timeout(900)
        got = page.evaluate(RESULT)
        expect(page).to_have_url(address)
        assert not errors, errors
        gaps = list(zip(got["times"], got["times"][1:]))
        beat = median([b - a for a, b in gaps if b < got["input"]])
        during = [b - a for a, b in gaps if b >= got["input"]]
        rows.append(dict(step=name, answer_ms=round(got["answered"] - got["input"], 1), beat_ms=round(beat, 1),
                         missed=sum(max(0, round(gap / beat) - 1) for gap in during), longest_ms=round(max(during), 1),
                         calm=got["calm"]))

    for _ in range(2):
        step("open a book", lambda: page.mouse.click(*book), re.compile("#/book/"))
        step("Back to the shelf", lambda: page.mouse.click(*back), shelf)
    if size[0] >= 900:
        step("open a book", lambda: page.mouse.click(*book), re.compile("#/book/"))
        step("Escape to the shelf", lambda: page.keyboard.press("Escape"), shelf)
    step("open a book", lambda: page.mouse.click(*book), re.compile("#/book/"))
    step("start reading", lambda: page.mouse.click(*start), re.compile("#/reader/"))


def run(engine, label, web, preset, index, args):
    width, height = SIZES[preset]
    with reading_server(separate_libraries=True, series=61, web_root=web) as (wp, _):
        _, cookie = wp.sign_in()
        filled(wp, cookie, 61)
        key, value = cookie.split("=", 1)
        options = dict(args=args) if engine.name == "chromium" else {}
        with engine.launch(**options) as browser:
            context = browser.new_context(viewport=dict(width=width, height=height), service_workers="block")
            context.add_cookies([dict(name=key, value=value, url=wp.origin, httpOnly=True)])
            context.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            errors, rows = [], []
            finder = enter(context, wp.origin, errors)
            found = places(finder, width)
            finder.close()
            page = enter(context, wp.origin, errors)
            renderer = page.evaluate(RENDERER)
            if engine.name == "webkit":
                renderer += " (the name WebKit always gives, whatever draws)"
            try:
                journey(page, SIZES[preset], found, rows, errors)
            finally:
                for row in rows:
                    print(json.dumps(dict(build=label, size=preset, run=index + 1, tree=False, browser=engine.name, version=browser.version,
                                          renderer=renderer, load=round(os.getloadavg()[0], 1), **row)), flush=True)
                context.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--web", nargs="+", default=["now=apps/flutter/build/reader"], help="LABEL=FOLDER of a built web reader")
    parser.add_argument("--engines", nargs="+", choices=["chromium", "webkit"], default=["chromium"])
    parser.add_argument("--sizes", nargs="+", choices=SIZES, default=["phone", "tablet", "web"])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--chromium-flag", action="append", default=[], help="Such as --use-angle=vulkan for a real renderer")
    chosen = parser.parse_args()
    expect.set_options(timeout=20000)
    with sync_playwright() as pw:
        for index in range(chosen.runs):
            for engine in chosen.engines:
                for preset in chosen.sizes:
                    for one in chosen.web:
                        name, folder = one.split("=", 1)
                        run(getattr(pw, engine), name, Path(folder), preset, index,
                            ["--disable-background-networking", "--enable-unsafe-swiftshader", *chosen.chromium_flag])
