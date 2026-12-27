"""What the web reader's opening says, shows and may reach, before any of the app has loaded (#386).

    python3 tests/integration/opening_page.py [--chromium]

A screen reader hears once that WordPerch is opening. Reduced motion gets one still picture. Every look starts in the
colour of the app's own page. The page may reach its own server only. It needs no build, no server and no graphics chip.
"""
import argparse
import os
from pathlib import Path
import sys
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from browser import sync_playwright  # noqa: E402

WEB = Path(__file__).resolve().parents[2] / "apps/flutter/web_reader"
START = "https://wordperch.test/reader/"
ELSEWHERE = "https://elsewhere.test/"
POLICY = "connect-src 'self' data: blob: ; font-src 'self' data: blob:"
WATCH = """
window.heard = [];
window.refused = [];
addEventListener('load', () => { window.loadedAt = performance.now(); });
addEventListener('securitypolicyviolation', event => refused.push(event.blockedURI));
new MutationObserver(() => {
    const region = document.querySelector('[aria-live]'), text = region?.textContent ?? null;
    if (text !== (heard.at(-1)?.text ?? null)) heard.push({ text, at: performance.now(), loaded: 'loadedAt' in window });
}).observe(document, { childList: true, characterData: true, subtree: true });
"""


def written(html):
    return html.replace("@OPENINGS@", '["one"]').replace("@SIZES@", "{}")


def opened(browser, saved=(), installed=False, change=written, scene="", **options):
    context = browser.new_context(service_workers="block", viewport={"width": 402, "height": 874}, **options)
    context.add_init_script(WATCH)
    for name, value in dict(saved).items():
        context.add_init_script(f"localStorage.setItem('wordperch.{name}', '{value}')")
    if installed:
        context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: true})")
    page = context.new_page()
    asked = []

    def answer(route):
        asked.append(route.request.url)
        name = urlsplit(route.request.url).path.removeprefix("/reader/")
        if name == "":
            return route.fulfill(body=change((WEB / "index.html").read_text()), content_type="text/html")
        return route.fulfill(body=scene if name.startswith("opening/") else "", content_type="application/javascript" if name.endswith(".js") else "text/plain")

    context.route("**/*", answer)
    page.goto(START)
    return context, page, asked


def heard_once(browser):
    """Words on the page before it has loaded, or just before the app takes the focus, are never spoken."""
    app = "document.body.append(Object.assign(document.createElement('button'), {id: 'app'})); document.getElementById('app').focus();"
    for name, start, after, soonest in (
            ("the app is ready at once", app + "taken = performance.now(); wordperchOpening.finish(false)", "taken", 140),
            ("the app is ready before the page has loaded", None, "loadedAt", 140),
            ("the app takes long", "", "loadedAt", 1990)):
        def early(html):
            return written(html).replace("  <dialog id=", f"  <script>{app}</script>\n  <dialog id=", 1)
        context, page, _ = opened(browser, change=early if start is None else written)
        page.evaluate(start or "")
        page.wait_for_function("heard.some(one => one.text)")
        page.evaluate("wordperchOpening.finish(false)")
        page.wait_for_function("!document.querySelector('[aria-live]')")
        heard, since = page.evaluate(f"[heard, {after}]")
        said = [one for one in heard if one["text"]]
        assert [one["text"] for one in said] == ["WordPerch is opening"], (name, heard)
        assert said[0]["loaded"] and said[0]["at"] - since >= soonest, (name, heard, since)
        assert heard[0]["text"] == "", (name, heard)
        context.close()
    context, page, _ = opened(browser)
    page.evaluate("document.getElementById('recovery').showModal()")
    page.wait_for_timeout(2300)
    assert page.locator("#words").text_content() == "", "A failed start still says that WordPerch is opening"
    context.close()
    print("Spoken once, after the app has the focus or after two seconds, and not after a failed start")


def appears_in_its_place(browser):
    """WebKit once painted the page before its script had run, with the book's light in the corner."""
    context, page, _ = opened(browser, change=lambda html: html[:html.index("  <script>\n    // The opening.")])
    shown = page.evaluate("[...document.querySelectorAll('.stage, .stage *')].filter(one => one.checkVisibility({visibilityProperty: true})).length")
    assert not shown, f"{shown} parts of the book can be seen before it has its place"
    context.close()
    context, page, _ = opened(browser)
    middle = page.evaluate("""['.left', '.right'].map(name => document.querySelector('#opening ' + name).getBoundingClientRect())
        .reduce((sum, box) => sum + box.left + box.right, 0) / 4""")
    assert page.locator("#opening .stage").evaluate("stage => getComputedStyle(stage).visibility") == "visible"
    assert abs(middle - 201) < 2, middle
    context.close()
    print("The book appears in its place, never in the corner first")


def keeps_still(browser):
    for name, options in (("the system", {"reduced_motion": "reduce"}), ("WordPerch's setting", {"saved": {"a11y.motion": "on"}})):
        context, page, asked = opened(browser, **options)
        # The line under the book tells how much has loaded, after a wait of 2.2 seconds. It is not part of the picture.
        page.evaluate("document.querySelector('#opening .line').remove()")
        before = page.screenshot()
        page.wait_for_timeout(1300)
        assert page.screenshot() == before, f"The picture moved with reduced motion from {name}"
        moving = page.evaluate("document.getAnimations().filter(one => one.playState === 'running').length")
        assert not moving, f"{moving} animations run with reduced motion from {name}"
        assert page.locator("#opening .bird").evaluate("bird => getComputedStyle(bird).opacity") == "1"
        assert not [url for url in asked if "/opening/" in url], asked
        context.close()
    print("One still picture with reduced motion, from the system and from WordPerch")


def starts_in_its_colour(browser):
    paper, black, night, canvas = "rgb(244, 241, 234)", "rgb(0, 0, 0)", "rgb(10, 10, 11)", "rgb(21, 21, 24)"
    for mode, tab, app, bar in (("DARK", night, canvas, "#151518"), ("PAPER", paper, paper, "#f4f1ea"),
                                ("CONTRAST", black, black, "#000000")):
        for installed in (False, True):
            context, page, _ = opened(browser, saved={"mode": mode}, installed=installed)
            found = page.evaluate("""['#opening', '#recovery', 'body'].map(
                name => getComputedStyle(document.querySelector(name)).backgroundColor)""")
            assert set(found) == {app if installed else tab}, (mode, installed, found)
            shown = page.evaluate("document.querySelector('meta[name=theme-color]').content")
            assert shown == (bar if installed else "#0a0a0b"), (mode, installed, shown)
            context.close()
    print("Dark, paper and high contrast start in the app's colours, as a tab and as a Home Screen app")


CHIP = """
const END = 1.5, NIGHT = {}, DAY = {}, SCENE = {}, { max, min } = Math, mix = (a, b, t) => a + (b - a) * t;
class Performance { constructor(scene, stage) { this.stage = stage; } paint() {} }
class Stage {
    resize() {}
    close() {}
    rehearse(draw, then) { draw(); setTimeout(then, TAKES.shift()); }
}
"""


def draws_for(browser, *takes):
    """What the scene's script answers when the graphics chip takes this many milliseconds for each rehearsal."""
    run = (WEB / "opening/run.js").read_text()

    def answer(route):
        script = f"const TAKES = {list(takes)};{CHIP}{run}" if route.request.url.endswith(".js") else "<title>Chip</title>"
        route.fulfill(body=script, content_type="application/javascript" if route.request.url.endswith(".js") else "text/html")

    page = browser.new_page()
    page.route("**/*", answer)
    page.goto(START)
    said = page.evaluate("""() => new Promise(done => {
        const worker = new Worker('chip.js');
        worker.onmessage = ({ data }) => done(data);
        worker.onerror = event => done({ problem: event.message });
        const canvas = new OffscreenCanvas(1, 1);
        worker.postMessage({ canvas, place: {}, began: 0, dark: true, ground: [0, 0, 0] }, [canvas]);
    })""")
    page.close()
    return "scene" if said.get("ready") else said["problem"]


def leaves_a_slow_chip_to_the_app(browser):
    """Preparing the shaders makes the first pictures slow on any chip. Only one that stays slow gets no scene (#386)."""
    assert draws_for(browser, 5) == "scene"
    assert draws_for(browser, 600, 5) == "scene", "Waiting for the scene's shaders turned the scene away"
    assert draws_for(browser, 200, 200) == "slow"
    slow = "onmessage = () => postMessage({ closed: true, problem: 'slow', still: null, frames: [] });"
    context, page, asked = opened(browser, scene=slow)
    if not any("/opening/" in url for url in asked):
        page.wait_for_timeout(300)
    page.wait_for_function("getComputedStyle(document.querySelector('#opening .bird')).opacity === '1'")
    assert not page.evaluate("document.querySelector('#opening canvas')"), "The scene's canvas stayed"
    page.evaluate("new Promise(resolve => setTimeout(resolve, 1100)).then(() => wordperchOpening.finish(false))")
    asked.clear()
    page.reload()
    page.wait_for_timeout(300)
    assert not [url for url in asked if "/opening/" in url], "The next visit tried the scene again"
    context.close()
    print("A chip that stays slow gets no scene, and the page's own bird lands. Slow shaders alone change nothing")


def reaches_only_its_server(browser):
    context, page, asked = opened(browser)
    page.wait_for_timeout(1300)
    policies = page.evaluate("""[...document.querySelectorAll('meta[http-equiv]')]
        .filter(one => one.httpEquiv === 'Content-Security-Policy').map(one => one.content)""")
    assert policies == [POLICY], policies
    assert page.evaluate("refused") == [], "The opening asked for something its policy refuses"
    assert all(url.startswith("https://wordperch.test/") for url in asked), asked
    answer = page.evaluate("address => fetch(address, {mode: 'no-cors'}).then(() => 'answered', () => 'refused')", ELSEWHERE)
    page.wait_for_function("refused.length")
    assert answer == "refused" and ELSEWHERE not in asked, (answer, asked)
    context.close()
    print("The policy is unchanged, the opening stays within it, and another server can't be reached")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--chromium", action="store_true")
    options = args.parse_args()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) if options.chromium else p.webkit.launch()
        heard_once(browser)
        appears_in_its_place(browser)
        keeps_still(browser)
        starts_in_its_colour(browser)
        leaves_a_slow_chip_to_the_app(browser)
        reaches_only_its_server(browser)
        browser.close()
