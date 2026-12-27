"""Measure browser rendering opportunities while operating the release reader on Linux.

This counts requestAnimationFrame intervals. They describe browser cadence,
not presented app frames or physical display latency. No installed app, real
book, provider, service worker, system keyboard or remote server is used.
"""
import argparse
from contextlib import contextmanager
import json
from math import ceil
import os
from pathlib import Path
import re
import shutil
from statistics import median
from time import monotonic, sleep

from browser import expect, sync_playwright
from flutter_reader import SIZES, accessible, button, find_all_books, older_notes, playing, reading_modes, reading_server, waiting
from flutter_startup import sample
from wording import WORDS


def filled(wp, cookie, books):
    """The disposable library once every synthetic book is indexed, so no measurement shares its time with the sync."""
    deadline = monotonic() + 60 + books / 10
    while (wp.request("books", session=cookie)[0].get("counts") or {}).get("all") != books:
        assert monotonic() < deadline, "The synthetic library did not finish indexing"
        sleep(.25)


def report(values):
    ordered = sorted(values)
    return dict(n=len(values), median=round(median(ordered), 2),
                p95=round(ordered[ceil(len(values) * .95) - 1], 2), maximum=round(ordered[-1], 2))


def renderer_peak(browser):
    """Maximum per-renderer RSS high-water mark in this fresh Chromium run."""
    session = browser.new_browser_cdp_session()
    try:
        processes = session.send("SystemInfo.getProcessInfo")["processInfo"]
        peaks = []
        for process in processes:
            if process["type"] == "renderer":
                try:
                    info = Path(f"/proc/{process['id']}/status").read_text()
                except FileNotFoundError:
                    continue
                match = re.search(r"VmHWM:\s+(\d+) kB", info)
                if match:
                    peaks.append(int(match[1]) / 1024)
        assert peaks, "Expected renderer high-water marks on Linux"
        return round(max(peaks), 1)
    finally:
        session.detach()


# Use browser timestamps, including an idle calibration for each run.
BEGIN = """() => new Promise(resolve => {
    const trial = window.wpTrial = {times: [], running: true};
    requestAnimationFrame(function tick(time) {
        trial.times.push(time);
        if (trial.running) requestAnimationFrame(tick);
        resolve();
    });
})"""
END = """() => new Promise(resolve => requestAnimationFrame(() => {
    const trial = window.wpTrial;
    trial.running = false;
    resolve(trial.times.slice(1).map((t, i) => t - trial.times[i]));
}))"""


def journey(browser, context, origin, size):
    errors = []
    stats = {}
    peaks = []
    width, height = size

    def enter(route):
        page = context.new_page()
        page.set_default_timeout(18000)
        page.on("pageerror", lambda e: errors.append(str(e)[:120]))
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.goto(origin + "/reader/#/" + route)
        accessible(page)
        return page

    def tap(node):
        expect(node).to_be_in_viewport(timeout=15000)
        box = node.bounding_box()
        page.mouse.click(box["x"] + box["width"]/2, box["y"] + box["height"]/2)

    @contextmanager
    def measure(name):
        page.evaluate(BEGIN)
        yield
        page.wait_for_timeout(300)
        intervals = page.evaluate(END)
        assert intervals and min(intervals) > 0, name
        stats[name] = intervals
        assert not errors, errors
        peaks.append(renderer_peak(browser))

    page = enter("library")
    expect(button(page, WORDS.librarySortMenu)).to_be_visible(timeout=15000)
    if width < 600:
        # A phone's Library opens on its shelves. The whole grid is one step in. Wider windows show it at once.
        tap(find_all_books(page)[0])
    book = button(page, "The Lantern")
    expect(book).to_be_in_viewport(timeout=15000)
    page.wait_for_timeout(600)
    with measure("idle"):
        page.wait_for_timeout(300)
    with measure("scroll"):
        page.mouse.move(width * .55, height * .68)
        for _ in range(10):
            page.mouse.wheel(0, 90)
        expect(book).not_to_be_in_viewport()
        for _ in range(11):
            page.mouse.wheel(0, -90)
        expect(book).to_be_in_viewport()
    with measure("details"):
        tap(book)
        start = button(page, WORDS.libraryStart)
        expect(start).to_be_in_viewport()
    with measure("page"):
        tap(start)
        expect(button(page, WORDS.clientReadingMode)).to_be_in_viewport(timeout=15000)
    page.wait_for_timeout(500)
    page.mouse.click(width / 2, height * .4)
    reading_modes(page)
    mode = page.get_by_role("button", name=WORDS.readerChromeModeFocus, exact=True)
    expect(mode).to_be_in_viewport()
    page.wait_for_timeout(400)
    tap(mode)
    play = waiting(page)
    expect(play).to_be_in_viewport()
    page.wait_for_timeout(600)
    with measure("rsvp"):
        tap(play)
        expect(playing(page)).to_be_attached()
        page.wait_for_timeout(1400)
        page.mouse.click(width / 2, height * .4)
        expect(play).to_be_in_viewport()
    page.close()

    page = enter("notebook")
    older_notes(page)
    expect(button(page, WORDS.notesNewNote)).to_be_in_viewport(timeout=15000)
    page.wait_for_timeout(500)
    tap(button(page, WORDS.notesNewNote))
    # A wide window lists the books with notes beside this page, so the first button may be one of those.
    book = page.get_by_role("button", name="The Lantern", exact=True).last
    expect(book).to_be_in_viewport()
    page.wait_for_timeout(400)
    text = "Mara gave Jory the old iron key by the river."
    with measure("editor"):
        tap(book)
        expect(page.get_by_role("textbox", name=re.compile("Thought|Write a thought"))).to_be_visible()
    with measure("typing"):
        page.keyboard.type(text, delay=25)
        expect(button(page, WORDS.commonSave)).to_be_enabled()
    with measure("rotate"):
        page.set_viewport_size(dict(width=height, height=width))
        page.wait_for_timeout(600)
        page.set_viewport_size(dict(width=width, height=height))
    with page.expect_response(lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as saved:
        tap(button(page, WORDS.commonSave))
    assert saved.value.ok and saved.value.request.post_data_json["body"] == text
    assert not errors, errors
    page.close()
    return stats, max(peaks)


def run(engine, preset, runs, books):
    size = SIZES[preset]
    for index in range(runs):
        # Use a separate server, browser and HTTP cache each time.
        with reading_server(separate_libraries=True, series=books) as (wp, _):
            _, cookie = wp.sign_in()
            filled(wp, cookie, books)
            key, value = cookie.split("=", 1)
            with engine.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                               args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                ctx = browser.new_context(viewport=dict(width=size[0], height=size[1]), service_workers="block")
                ctx.add_cookies([dict(name=key, value=value, url=wp.origin, httpOnly=True)])
                print(f"{preset} {index + 1} Chromium {browser.version}", flush=True)
                cold = sample(ctx, wp.origin)
                warm = sample(ctx, wp.origin)
                times, peak = journey(browser, ctx, wp.origin, size)
                baseline = median(times["idle"])
                frames = {k: dict(**report(v), skipped=sum(max(0, round(t / baseline)-1) for t in v))
                          for k, v in times.items()}
                print(json.dumps(dict(preset=preset, books=books, run=index+1, cold=cold, warm=warm,
                                      peak_mib=peak, frames=frames)), flush=True)
                ctx.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sizes", choices=SIZES, nargs="+", default=["phone", "tablet", "web"])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--books", type=int, default=61, help="How many synthetic books the library holds")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    if args.books < 61:
        parser.error("--books must be at least 61, enough to scroll at every size")
    with sync_playwright() as pw:
        for preset in args.sizes:
            run(pw.chromium, preset, args.runs, args.books)
