"""Browse the generated library of 20,000 books in the release reader, at phone size (#77).

    tools/dev/flutter-reader && tools/dev/rust-gate conformance-build
    python3 tests/integration/flutter_large_library.py                     # its own server, then the journey
    python3 tests/integration/flutter_large_library.py --depth 6000        # scroll past this many books
    python3 tests/integration/large_library.py --serve                     # on another machine: prints origin and cookie
    python3 tests/integration/flutter_large_library.py --origin URL --cookie COOKIE   # through a tunnel to it

It opens Home, scrolls All books past --depth books, opens a book there, reads it, closes it and expects the same
covers in the same places, then searches. It prints frame intervals near the top and at the far end, page requests and
memory. Frames are requestAnimationFrame intervals, as in flutter_motion.py, so they describe the browser's cadence.
"""
import argparse
from contextlib import nullcontext
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
from time import monotonic
from urllib.parse import parse_qs, urlsplit

from browser import PATIENCE, expect, sync_playwright
from flutter_motion import BEGIN, END, report
from flutter_reader import accessible, button, find_all_books
from large_library import BOOKS, ROOT, installed
from wording import WORDS

SIZE = (402, 874)
# What a reader waits for the next page after reaching the end of the covers.
WAIT = max(15, 5 * PATIENCE)


def memory(browser, page):
    """The page's JavaScript heap after a collection, and its renderer's resident memory now, in MiB."""
    session = page.context.new_cdp_session(page)
    session.send("HeapProfiler.collectGarbage")
    session.send("Performance.enable")
    heap = next(m["value"] for m in session.send("Performance.getMetrics")["metrics"] if m["name"] == "JSHeapUsedSize")
    session.detach()
    whole = browser.new_browser_cdp_session()
    try:
        resident = []
        for process in whole.send("SystemInfo.getProcessInfo")["processInfo"]:
            status = Path(f"/proc/{process['id']}/status")
            if process["type"] == "renderer" and status.exists():
                resident.append(int(re.search(r"VmRSS:\s+(\d+) kB", status.read_text())[1]) / 1024)
        return {"heap_mib": round(heap / 2**20, 1), "renderer_mib": round(max(resident), 1)}
    finally:
        whole.detach()


class Shelf:
    """The page's requests for books, and how long each took."""

    def __init__(self, page):
        self.pages = []
        self.asked = {}
        page.on("request", self.begun)
        page.on("requestfinished", self.done)
        # A page that closes drops the request it was waiting for.
        page.on("requestfailed", lambda request: self.asked.pop(request, None))

    def begun(self, request):
        if urlsplit(request.url).path.endswith("/api/v2/books"):
            self.asked[request] = monotonic()

    def done(self, request):
        if request in self.asked:
            self.pages.append((monotonic() - self.asked.pop(request), "cursor" in parse_qs(urlsplit(request.url).query)))


def covers(page):
    """The covers on screen: each one's name and place."""
    shown = []
    for node in page.get_by_role("button").all():
        box, name = node.bounding_box(), node.get_attribute("aria-label") or node.inner_text()
        if box and 100 < box["width"] < 140 and box["height"] > 140 and 60 < box["y"] < SIZE[1] - 260:
            shown.append((name, round(box["x"]), round(box["y"])))
    return shown


def journey(browser, origin, cookie, depth, shots):
    name, value = cookie.split("=", 1)
    context = browser.new_context(viewport=dict(width=SIZE[0], height=SIZE[1]), service_workers="block")
    context.add_cookies([dict(name=name, value=value, url=origin, httpOnly=True)])
    context.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
    context.set_default_timeout(20_000)
    errors, found = [], {}

    def tap(page, node):
        expect(node).to_be_in_viewport()
        box = node.bounding_box()
        at = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        page.mouse.click(*at)
        return at

    def shot(page, label):
        if shots:
            page.screenshot(path=Path(shots) / f"{label}.png")

    def frames(page, move):
        page.evaluate(BEGIN)
        move()
        page.wait_for_timeout(300)
        times = page.evaluate(END)
        return {**report(times), "over_34_ms": sum(t > 34 for t in times), "over_100_ms": sum(t > 100 for t in times)}

    def screens(page, sign=1):
        """Ten screens at a reader's pace: a flick each, then a moment to look."""
        for _ in range(10):
            for _ in range(8):
                page.mouse.wheel(0, sign * 90)
                page.wait_for_timeout(16)
            page.wait_for_timeout(250)

    page = context.new_page()
    page.on("pageerror", lambda e: errors.append(str(e)[:200]))
    begun = monotonic()
    page.goto(origin + "/reader/#/")
    accessible(page)
    expect(button(page, WORDS.libraryLibrary)).to_be_visible()
    found["home_ms"] = round((monotonic() - begun) * 1000)
    page.wait_for_timeout(1500)
    shot(page, "home")
    page.goto(origin + "/reader/#/library")
    page.reload()
    accessible(page)
    expect(button(page, WORDS.librarySortMenu)).to_be_visible(timeout=15000)
    heading, turns = find_all_books(page)
    books = tap(page, heading)
    page.wait_for_timeout(800)
    page.close()

    page = context.new_page()
    page.on("pageerror", lambda e: errors.append(str(e)[:200]))
    shelf = Shelf(page)
    page.goto(origin + "/reader/#/library")
    # On a slow machine Library is still empty after five seconds, and a click where "All books" will be does nothing.
    waits, last = monotonic(), monotonic()
    while monotonic() - last < 3:
        assert monotonic() - waits < 8 * WAIT, "Library never finished loading"
        size = len(shelf.pages)
        page.wait_for_timeout(250)
        if not size or len(shelf.pages) != size or shelf.asked:
            last = monotonic()
    page.mouse.move(SIZE[0] * .5, SIZE[1] * .5)
    for _ in range(turns):
        page.mouse.wheel(0, 240)
        page.wait_for_timeout(80)
    page.mouse.click(*books)
    page.wait_for_timeout(1500)
    shot(page, "books-top")
    page.mouse.move(SIZE[0] * .5, SIZE[1] * .5)
    found["idle"] = frames(page, lambda: page.wait_for_timeout(1500))
    found["memory_top"] = memory(browser, page)
    found["near_the_top"] = frames(page, lambda: screens(page))

    begun, quiet, reached = monotonic(), monotonic(), len(shelf.pages)
    while len(shelf.pages) * 30 < depth:
        page.mouse.wheel(0, 700)
        page.wait_for_timeout(30)
        if len(shelf.pages) != reached:
            reached, quiet = len(shelf.pages), monotonic()
        assert monotonic() - quiet < WAIT, f"no page came for {WAIT} s after {reached} pages"
    page.wait_for_timeout(1500)
    took = sorted(t for t, _ in shelf.pages)
    found["scroll"] = {"pages": len(shelf.pages), "seconds": round(monotonic() - begun, 1),
                       "page_ms_median": round(median(took) * 1000), "page_ms_worst": round(took[-1] * 1000)}
    found["memory_far"] = memory(browser, page)
    for _ in range(3):
        screens(page, -1)
    found["far_end_up"] = frames(page, lambda: screens(page, -1))
    found["far_end_down"] = frames(page, lambda: screens(page))
    shot(page, "books-far")

    accessible(page)
    page.wait_for_timeout(1000)
    before = covers(page)
    assert len(before) >= 6, before
    chosen = before[len(before) // 2]
    asked = len(shelf.pages)
    page.mouse.click(chosen[1] + 60, chosen[2] + 70)
    begin = page.get_by_role("button", name=re.compile("^(Start|Resume|Continue)")).first
    expect(begin).to_be_in_viewport()
    shot(page, "details")
    page.wait_for_timeout(600)
    page.go_back()
    page.wait_for_timeout(1500)
    assert covers(page) == before, ("Details", before, covers(page))
    found["requests_after_details"] = len(shelf.pages) - asked

    page.mouse.click(chosen[1] + 60, chosen[2] + 70)
    page.wait_for_timeout(800)
    tap(page, begin)
    page.wait_for_timeout(3000)
    shot(page, "reading")
    asked, begun = len(shelf.pages), monotonic()
    page.go_back()
    page.wait_for_timeout(1200)
    if not covers(page):
        page.go_back()
        page.wait_for_timeout(1200)
    settled = monotonic()
    while monotonic() - settled < 2:
        size = len(shelf.pages) + len(shelf.asked)
        page.wait_for_timeout(250)
        if len(shelf.pages) + len(shelf.asked) != size or shelf.asked:
            settled = monotonic()
    found["after_reading"] = {"requests": len(shelf.pages) - asked, "seconds": round(monotonic() - begun - 2, 1)}
    after = covers(page)
    shot(page, "books-back")
    assert [c for c in after] == before, ("Reading", before, after)
    found["memory_back"] = memory(browser, page)

    tap(page, button(page, WORDS.appTabSearch))
    field = page.get_by_role("textbox").first
    expect(field).to_be_visible()
    field.click()
    begun = monotonic()
    with page.expect_response(lambda r: urlsplit(r.url).path.endswith("/api/v2/search") and "lantern" in r.url) as reply:
        page.keyboard.type("lantern", delay=60)
    assert reply.value.ok
    page.wait_for_timeout(1200)
    shot(page, "search")
    found["search_ms"] = round((monotonic() - begun - 1.2) * 1000)
    assert not errors, errors
    context.close()
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--books", type=int, default=BOOKS)
    parser.add_argument("--depth", type=int, default=3000, help="how many books to scroll past")
    parser.add_argument("--origin", help="a server that large_library.py --serve started")
    parser.add_argument("--cookie", help="and the cookie it printed")
    parser.add_argument("--shots", help="a folder for screenshots")
    arg = parser.parse_args()
    if arg.shots:
        Path(arg.shots).mkdir(parents=True, exist_ok=True)
    running = nullcontext() if arg.origin else installed(arg.books, ROOT / "apps/flutter/build/reader")
    with running as install, sync_playwright() as pw, pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
        origin, cookie = (arg.origin, arg.cookie) if arg.origin else (install.wp.origin, install.cookie)
        print(json.dumps({"browser": browser.version, **journey(browser, origin, cookie, arg.depth, arg.shots)},
                         indent=2))


if __name__ == "__main__":
    main()
