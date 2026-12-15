"""Exercise the isolated Kotlin/Wasm review. Requires Python Playwright and a local browser."""
import argparse
import os
import re
import shutil
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import expect, sync_playwright


ROOT = Path(__file__).resolve().parents[2]
DIST = ROOT / "apps/web-kmp/build/designReview/dist/wasmJs/productionExecutable"


class Assets(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def check(page, origin):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    images = set()
    page.on("request", lambda request: images.add(request.url.rsplit("/", 1)[-1])
            if request.url.lower().endswith((".jpg", ".jpeg", ".png", ".webp")) else None)
    page.goto(origin)
    page.locator("#splash").wait_for(state="hidden", timeout=30000)
    run, position = page.locator("#run"), page.locator("#position")
    page.locator("#play").click()
    expect(run).to_have_text("Pause")
    expect(position).to_have_value("1", timeout=12000)
    run.click()
    expect(run).to_have_text("Play")
    page.locator("#forward").click()
    expect(position).to_have_value("2")
    expect(position.locator("option:checked")).to_have_text(re.compile("Meet the author$"))
    page.locator("#prev").click()
    expect(position).to_have_value("1")
    page.reload()
    page.locator("#splash").wait_for(state="hidden", timeout=30000)
    expect(position).to_have_value("1")
    expect(run).to_have_text("Play")
    run.click()
    expect(run).to_have_text("Pause")
    page.touchscreen.tap(200, 350)
    expect(run).to_have_text("Play")

    # The cast progression must be reviewable without completing the book.
    first = next(text for text in position.locator("option").all_text_contents()
                 if text.endswith("Before reading · the author"))
    position.select_option(label=first)
    for caption in ["After chapter 2 · Mara and Elin", "What we know about Mara",
                    "After chapter 6 · Jory joins the cast", "Revisit Mara’s story"]:
        page.locator("#forward").click()
        expect(position.locator("option:checked")).to_have_text(re.compile(re.escape(caption) + "$"))
    expect(run).to_have_text("Play")

    # The author chapter follows the cast, including the route back to a specific series.
    for caption in ["Mae Linden · 58 books", "Browse all 58 books", "Find a series",
                    "Follow the reading order", "Look inside Northbound", "Back to the same series"]:
        page.locator("#forward").click()
        expect(position.locator("option:checked")).to_have_text(re.compile(re.escape(caption) + "$"))

    # Browsing the following volume must leave the current book available until it is completed.
    for caption in ["Browse the library", "Search for North", "Choose The North Line",
                    "See what follows Signal Fire", "Return to book three", "Finish Signal Fire", "Start Cold Iron"]:
        page.locator("#forward").click()
        expect(position.locator("option:checked")).to_have_text(re.compile(re.escape(caption) + "$"))

    # The lookup, return and simulated handoff share the active review session.
    for caption in ["Start on Home", "Open Search", "Describe it by voice", "See why The Last Light matches",
                    "Open The Last Light", "Return to the same match", "Repeat or remove a recent search",
                    "Try a misspelling", "Accept the correction", "Narrow to books", "Inspect Signal Fire",
                    "Keep the filter and your place", "Return to Home"]:
        page.locator("#forward").click()
        expect(position.locator("option:checked")).to_have_text(re.compile(re.escape(caption) + "$"))
    for caption in ["See matches as you type", "Open the original note", "Review before sharing"]:
        position.select_option(label=next(text for text in position.locator("option").all_text_contents()
                                          if text.endswith(caption)))
        expect(page.locator("#caption")).to_have_text(caption)
    expect(page.locator("#paired")).to_have_text("Show TV")
    page.locator("#forward").click()
    expect(page.locator("#caption")).to_have_text("See the next book on TV")
    expect(page.locator("#paired")).to_be_hidden()

    # Stepping through unrelated parts of the tour reconstructs the scripted workspace.
    position.select_option(label=next(text for text in position.locator("option").all_text_contents()
                                      if text.endswith("Read privately on the phone")))
    expect(page.locator("#paired")).to_have_text("Show TV")
    page.locator("#settings").click()
    page.locator('[data-tour="SEARCH"]').click()
    expect(page.locator("#caption")).to_have_text("Start on Home")
    page.locator("#settings").click()
    page.locator('[data-tour="CATALOG"]').click()
    count = page.locator("#example option").count()
    expect(position.locator("option")).to_have_count(count)
    position.select_option(str(count - 1))
    expect(run).to_have_text("Play")
    run.click()
    expect(run).to_have_text("Replay", timeout=10000)
    run.click()
    expect(position).to_have_value("0")
    expect(run).to_have_text("Pause")
    page.locator("#settings").click()
    page.locator("#explore").click()
    expect(page.locator("#play")).to_be_visible()
    assert images == {"river-gate.jpg", "more-jackets.jpg", "audio-review.jpg", "library-review.jpg"}, images
    assert not errors, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--webkit", action="store_true")
    args = parser.parse_args()
    assert (DIST / "review.js").is_file(), "Build the design review distribution first"
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Assets, directory=str(DIST))) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            with sync_playwright() as play:
                browser = play.webkit.launch() if args.webkit else play.chromium.launch(
                    executable_path=os.getenv("CHROME_BIN") or shutil.which("chromium"),
                    args=["--enable-unsafe-swiftshader"])
                page = browser.new_page(viewport={"width": 402, "height": 874}, has_touch=True, is_mobile=True)
                check(page, f"http://127.0.0.1:{server.server_port}/")
                browser.close()
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
