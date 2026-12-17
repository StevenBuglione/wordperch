"""Compare browser rendering opportunities while operating both release readers on Linux.

This counts requestAnimationFrame intervals. They describe browser cadence,
not presented app frames or physical display latency. No installed app, real
book, provider, service worker, system keyboard or remote server is used.
"""
import argparse
from contextlib import closing, contextmanager
import json
from math import ceil
import os
from pathlib import Path
import re
import shutil
import sqlite3
from statistics import median
from uuid import uuid4

from playwright.sync_api import expect, sync_playwright
from flutter_home import SIZES
from flutter_reader import accessible, button, reading_server
from flutter_shipping import shipping_web
from flutter_startup import sample


def fill(db_path, key):
    """Add scrollable synthetic covers to the disposable catalog."""
    with closing(sqlite3.connect(db_path)) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        source, = db.execute("SELECT connection_id FROM library_copy WHERE id=?", (key,)).fetchone()
        db.execute("UPDATE catalog_series SET added_at='2026-09-10' WHERE upstream_id=1")
        for index in range(2, 62):
            book = str(uuid4())
            title = f"Volume {index:02d}"
            db.execute("INSERT INTO library_series(id) VALUES(?)", (book,))
            db.execute("""INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at)
                          VALUES(?,?,?,?,'origin',0)""", (book, book, source, str(index)))
            db.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,
                          added_at,changed_at,book_count,seen)
                          VALUES(?,?,1,?,?,'2025-01-01','2025-01-01',1,1)""", (source, index, title, title.lower()))
            db.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,
                          book_id,position,title,sort_title,added_at) VALUES(?,?,?,?,?,1,?,?,'2025-01-01')""",
                       (source, str(index), str(index), book, book, title, title.lower()))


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


# Use browser timestamps on both clients, including an idle calibration for each.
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


def journey(browser, context, origin, flutter, size):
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
        if flutter:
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
        start = button(page, "Start reading" if width >= 900 else "Start")
        expect(start).to_be_in_viewport()
    with measure("page"):
        tap(start)
        expect(button(page, "Display")).to_be_in_viewport(timeout=15000)
    page.wait_for_timeout(500)
    page.mouse.click(width / 2, height * .4)
    mode = page.get_by_role("button" if flutter else "tab", name="Focus", exact=True)
    expect(mode).to_be_in_viewport()
    page.wait_for_timeout(400)
    tap(mode)
    play = button(page, "Play")
    expect(play).to_be_in_viewport()
    page.wait_for_timeout(600)
    with measure("rsvp"):
        tap(play)
        expect(button(page, "More")).to_have_count(0)
        page.wait_for_timeout(1400)
        page.mouse.click(width / 2, height * .4)
        expect(play).to_be_in_viewport()
    page.close()

    page = enter("notebook")
    expect(button(page, "New note")).to_be_in_viewport(timeout=15000)
    page.wait_for_timeout(500)
    tap(button(page, "New note"))
    expect(button(page, "The Lantern")).to_be_in_viewport()
    page.wait_for_timeout(400)
    text = "Mara gave Jory the old iron key by the river."
    with measure("editor"):
        tap(button(page, "The Lantern"))
        expect(page.get_by_role("textbox", name=re.compile("Thought|Write a thought"))).to_be_visible()
    with measure("typing"):
        page.keyboard.type(text, delay=25)
        expect(button(page, "Save" if flutter else "Save note")).to_be_enabled()
    with measure("rotate"):
        page.set_viewport_size(dict(width=height, height=width))
        page.wait_for_timeout(600)
        page.set_viewport_size(dict(width=width, height=height))
    with page.expect_response(lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as saved:
        tap(button(page, "Save" if flutter else "Save note"))
    assert saved.value.ok and saved.value.request.post_data_json["body"] == text
    assert not errors, errors
    page.close()
    return stats, max(peaks)


def run(engine, previous, preset, runs):
    size = SIZES[preset]
    for index in range(runs):
        # Alternate the lead client. Use a separate JVM, browser and HTTP cache each time.
        for flutter in ((False, True) if index % 2 == 0 else (True, False)):
            with reading_server(flutter=True, web_root=None if flutter else previous,
                                separate_libraries=True, setup_data=fill) as (wp, _):
                _, cookie = wp.request("auth/kavita", body={"key": "synthetic-reader"})
                key, value = cookie.split("=", 1)
                with engine.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                    ctx = browser.new_context(viewport=dict(width=size[0], height=size[1]), service_workers="block")
                    ctx.add_cookies([dict(name=key, value=value, url=wp.origin, httpOnly=True)])
                    client = "Flutter" if flutter else "Kotlin"
                    print(f"{preset} {index + 1} {client} Chromium {browser.version}", flush=True)
                    cold = sample(ctx, wp.origin, flutter)
                    warm = sample(ctx, wp.origin, flutter)
                    times, peak = journey(browser, ctx, wp.origin, flutter, size)
                    baseline = median(times["idle"])
                    frames = {k: dict(**report(v), skipped=sum(max(0, round(t / baseline)-1) for t in v))
                              for k, v in times.items()}
                    print(json.dumps(dict(client=client, preset=preset, run=index+1, cold=cold, warm=warm,
                                          peak_mib=peak, frames=frames)), flush=True)
                    ctx.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sizes", choices=SIZES, nargs="+", default=["phone", "tablet", "web"])
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    with shipping_web() as previous, sync_playwright() as pw:
        for preset in args.sizes:
            run(pw.chromium, previous, preset, args.runs)
