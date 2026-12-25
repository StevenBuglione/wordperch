"""The web reader leaves out its opening scene after one that stood still, but only if it stood still while it played.

    python3 tests/integration/opening_memory.py [--chromium]

A browser with an empty graphics cache stops for more than 100 ms when the app first draws its glass. By then the
opening is leaving, and the wait says nothing about the scene (#386). This runs the page and the scene's own clock with
a stand-in for the graphics chip that stops at a chosen moment. It needs no build, no server and no graphics chip.
"""
import argparse
import json
import os
from pathlib import Path
import sys
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from browser import sync_playwright  # noqa: E402

WEB = Path(__file__).resolve().parents[2] / "apps/flutter/web_reader"
START = "https://wordperch.test/reader/"
STOPS = 180
CHIP = """
const { min, max } = Math, END = 1.5, mix = (a, b, t) => a + (b - a) * t, SCENE = {}, NIGHT = {}, DAY = {};
const stops = '%s';
// Time moves only with the pictures, so a busy computer adds no stop of its own.
let clock = 0, from = Infinity;
const performance = { timeOrigin: 0, now: () => clock };
self.requestAnimationFrame = run => setTimeout(() => run(clock += 16), 1);
self.cancelAnimationFrame = asked => clearTimeout(asked);
const chip = {
  SIGNALED: 1, fenceSync: () => ({}), flush() {}, deleteSync() {},
  getSyncParameter: () => clock >= from && clock < from + %d ? 0 : 1,
};
class Stage {
  constructor() { this.gl = chip; }
  resize() {}
  close() {}
  rehearse(draw, then) { setTimeout(then, 0); }
}
class Performance {
  constructor(scene, stage) { this.stage = stage; }
  paint() {}
}
self.addEventListener('message', ({ data }) => {
  if (stops === 'playing' && data.from !== undefined) from = clock + 300;
  if (stops === 'leaving' && data.leaving) from = clock;
});
"""


def visit(context, stops):
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def answer(route):
        name = urlsplit(route.request.url).path.removeprefix("/reader/")
        if name == "":
            html = (WEB / "index.html").read_text().replace("@OPENINGS@", '["one", "two"]').replace("@SIZES@", "{}")
            return route.fulfill(body=html, content_type="text/html")
        if name.startswith("opening/"):
            body = CHIP % (stops, STOPS) + (WEB / "opening/run.js").read_text()
            return route.fulfill(body=body, content_type="application/javascript")
        return route.fulfill(body="", content_type="application/javascript" if name.endswith(".js") else "text/plain")

    page.route("**/*", answer)
    page.goto(START)
    # A visit under one second would play the short opening next time, whatever else happened.
    page.wait_for_function("performance.now() > 1200")
    page.evaluate("wordperchOpening.finish(false)")
    page.wait_for_function("!document.getElementById('opening')")
    page.wait_for_timeout(200)
    report = page.evaluate("wordperchOpening.report")
    memory = json.loads(page.evaluate("localStorage.getItem('wordperch.opening')"))["first"]
    page.close()
    assert not errors, errors
    return report, memory


def check(browser, stops, *, left_out):
    context = browser.new_context(service_workers="block", viewport={"width": 402, "height": 874})
    report, memory = visit(context, stops)
    assert report["played"], f"No scene played: {report}"
    counted = round(memory["still"] * 1000)
    assert (counted > 100) == left_out, f"A stop of {STOPS} ms while {stops} was counted as {counted} ms"
    report, _ = visit(context, "never")
    assert report["stuck"] == left_out and bool(report["played"]) != left_out, f"After a stop while {stops}: {report}"
    context.close()
    print(f"A stop while {stops}: {counted} ms counted, next visit {'without' if left_out else 'with'} a scene")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--chromium", action="store_true")
    options = args.parse_args()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) if options.chromium else p.webkit.launch()
        check(browser, "playing", left_out=True)
        check(browser, "leaving", left_out=False)
        browser.close()
