#!/usr/bin/env python3
"""Page, Focus and Listen start, switch and exit the same way in the production web reader.

Opening a book, resuming it, reloading, switching modes and closing a menu never start playback;
one deliberate Play does. The word survives a round trip through every mode, and Back or Escape
leaves Focus and Listen for Home in one step. Each transition's interaction count is printed.

The keep-awake request is the playback signal: the reader holds the screen on only while playing.
"""
import argparse
import os
import re
import sqlite3
import subprocess
import sys
from contextlib import closing
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from playwright.sync_api import sync_playwright  # noqa: E402

from intelligence_demo import fixture_server, sample_publication, stop, synthetic_reading, wait_for_server  # noqa: E402
from notebook_offline import PROFILES, tap  # noqa: E402
from two_devices import BOOK  # noqa: E402

# A wake lock that records each request and release, whether or not the engine has one.
RECORD_WAKE = """
window.__wake = [];
const lock = { request: async () => { window.__wake.push('request');
  return { released: false, release: async function () { this.released = true; window.__wake.push('release'); },
           addEventListener() {}, removeEventListener() {} }; } };
Object.defineProperty(Navigator.prototype, 'wakeLock', { get: () => lock, configurable: true });
localStorage.setItem('wordperch.welcomed', '1');
"""


class Flow:
    def __init__(self, page, label, screens):
        self.page, self.label, self.screens, self.counts = page, label, screens, []

    def named(self, role, name):
        found = self.page.get_by_role(role, name=name, exact=True)
        return found.last if found.count() else None

    def has(self, name):
        return any(self.named(r, name) is not None for r in ("button", "tab"))

    def press(self, name):
        target = self.named("tab", name) or self.named("button", name)
        # A screen that is still opening, such as a reader fading in over its chapter's load, gets a moment.
        waited = 0
        while target is None and waited < 8000:
            self.page.wait_for_timeout(250)
            waited += 250
            target = self.named("tab", name) or self.named("button", name)
        assert target is not None, f"{self.label}: no {name}"
        tap(target)

    def wake(self):
        return self.page.evaluate("window.__wake.slice()")

    def playing(self):
        log = self.wake()
        return log.count("request") > log.count("release")

    def step(self, name, actions, settle=1800):
        """Run the transition's actions in order and record how many it took."""
        for act in actions:
            act()
            self.page.wait_for_timeout(500)
        self.page.wait_for_timeout(settle)
        self.counts.append((name, len(actions)))
        if self.screens:
            self.page.screenshot(path=str(self.screens / f"{self.label}-{len(self.counts):02d}-{name.replace(' ', '-')}.png"))

    def reveal(self):
        """Bring up Page's controls with a tap on the text."""
        if not self.has("Focus"):
            size = self.page.viewport_size
            self.page.mouse.click(size["width"] * 0.5, size["height"] * 0.45)

    def paused(self, where, wait=3000):
        self.page.wait_for_timeout(wait)
        assert not self.playing(), f"{self.label}: playback started by itself after {where}: {self.wake()}"
        assert self.has("Play"), f"{self.label}: no Play after {where}"


def paragraph_at(chapter, at):
    """The opening words of the paragraph holding offset [at] of the chapter's text."""
    start = 0
    for gap in re.finditer(r"\n\s*\n", chapter):
        if gap.end() > at:
            break
        start = gap.end()
    return " ".join(chapter[start:].split()[:6])


def on_screen(page, words):
    """Whether the paragraph starting with [words] is drawn inside the viewport, not merely in the tree."""
    size = page.viewport_size
    for found in page.get_by_text(words).all():
        box = found.bounding_box()
        if box and box["y"] >= 0 and box["y"] + min(box["height"], 40) <= size["height"]:
            return True
    return False


def offset(wp, reader, edition):
    place, _ = wp.request(f"editions/{edition}/progress", session=reader, status=(200, 204))
    return place and place.get("offset")


def check(engine, profile, origin, session, wp, edition, chapter, screens, desktop):
    label = f"{engine.name}-{'desktop' if desktop else 'phone'}"
    browser = engine.launch(**({"executable_path": os.environ["CHROME_BIN"], "args": ["--enable-unsafe-swiftshader"]}
                               if engine.name == "chromium" and os.environ.get("CHROME_BIN") else {}))
    try:
        ctx = browser.new_context(service_workers="block", reduced_motion="reduce", **profile)
        name, value = session.split("=", 1)
        ctx.add_cookies([dict(name=name, value=value, url=origin, httpOnly=True)])
        ctx.add_init_script(RECORD_WAKE)
        page = ctx.new_page()
        page.set_default_timeout(20000)
        page.goto(f"{origin}/reader/#/")
        page.get_by_role("button", name=re.compile("^(Start|Continue) reading$")).first.wait_for()
        flow = Flow(page, label, screens)
        opener = "Continue reading" if flow.has("Continue reading") else "Start reading"

        flow.step("open book", [lambda: flow.press(opener)], 4000)
        assert "/reader/#/reader/" in page.url and not flow.has("Play"), f"{label}: Page did not open"
        assert not flow.playing(), f"{label}: opening the book started playback"

        flow.step("page to focus", [flow.reveal, lambda: flow.press("Focus")])
        flow.paused("entering Focus")
        # The page under the player is not offered to assistive tech or the keyboard.
        for hidden in ("Search in book", "Bookmark this page"):
            assert not flow.has(hidden), f"{label}: Focus still offers the page's {hidden}"

        # Focus's look is under Display, as in every mode (#73).
        flow.step("open display", [lambda: flow.press("Display")], 900)
        size = page.viewport_size
        flow.step("dismiss display", [lambda: page.mouse.click(size["width"] * 0.2, size["height"] * 0.5)], 900)
        flow.paused("closing Display by tapping outside")

        if desktop:
            flow.step("space plays", [lambda: page.keyboard.press("Space")], 1500)
            assert flow.playing(), f"{label}: Space did not start Focus"
            flow.step("space pauses", [lambda: page.keyboard.press("Space")], 1500)
            assert not flow.playing(), f"{label}: Space did not pause Focus"
        flow.step("play", [lambda: flow.press("Play")], 2500)
        assert flow.playing(), f"{label}: Play did not start Focus: {flow.wake()}"
        flow.step("pause", [lambda: page.mouse.click(size["width"] * 0.5, size["height"] * 0.45)], 2500)
        assert not flow.playing() and flow.has("Play"), f"{label}: a tap did not pause Focus"
        word = offset(wp, session, edition)
        assert word, f"{label}: pausing Focus saved no place"

        flow.step("focus to page", [lambda: flow.press("Page")])
        assert not flow.has("Play"), f"{label}: Page still shows the player"
        opening = paragraph_at(chapter, word)
        assert on_screen(page, opening), f"{label}: Page left the paragraph with the Focus word off screen ({opening!r})"
        flow.step("page to focus again", [flow.reveal, lambda: flow.press("Focus")])
        flow.paused("returning to Focus")
        flow.step("focus to listen", [lambda: flow.press("Listen")])
        flow.paused("entering Listen")

        flow.step("reload in listen", [lambda: page.reload()], 6000)
        flow.paused("reloading Listen")
        assert flow.named("tab", "Listen") is not None, f"{label}: reload left Listen"

        flow.step("listen to home", [(lambda: page.keyboard.press("Escape")) if desktop else (lambda: flow.press("Back"))], 2500)
        assert "/reader/#/reader/" not in page.url, f"{label}: one {'Escape' if desktop else 'Back'} did not leave Listen ({page.url})"
        assert offset(wp, session, edition) == word, f"{label}: the word moved from {word} to {offset(wp, session, edition)} across modes"

        # Home's main button names the mode chosen for the book ("Start listening") and opens it, still paused.
        resume = next((b for b in ("Continue listening", "Start listening", "Resume Focus", "Start Focus", "Continue reading", "Start reading")
                       if flow.has(b)), None)
        assert resume in ("Continue listening", "Start listening"), f"{label}: Home offers {resume!r}, not Listen"
        flow.step("resume", [lambda: flow.press(resume)], 4000)
        assert flow.named("tab", "Listen") is not None or flow.has("Play"), f"{label}: resuming did not reopen the chosen mode"
        flow.paused("resuming the book")
        flow.step("listen to home by back", [lambda: flow.press("Back")], 2500)
        assert "/reader/#/reader/" not in page.url, f"{label}: Back did not leave Listen"
        assert not flow.playing(), f"{label}: still holding the screen on at Home"

        # Someone who reads in Page reopens on the same paragraph after a reload.
        flow.step("resume to page", [lambda: flow.press("Start listening" if flow.has("Start listening") else "Continue listening"),
                                     lambda: flow.press("Page")], 3000)
        flow.step("reload in page", [lambda: page.reload()], 6000)
        assert not flow.has("Play"), f"{label}: reloading Page opened a player"
        assert on_screen(page, opening), f"{label}: reloading Page left {opening!r} off screen"
        flow.step("page to home", ([] if flow.has("Back") else [flow.reveal]) + [lambda: flow.press("Back")], 2500)
        assert "/reader/#/reader/" not in page.url, f"{label}: Back did not leave Page"

        print(f"{label}:")
        for name, n in flow.counts:
            print(f"  {n}  {name}")
        ctx.close()
    finally:
        browser.close()


def run(screens):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication(BOOK)
        admin = lambda a: subprocess.check_output([server, "admin", a], env=env, stderr=subprocess.DEVNULL, text=True).strip()
        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            synthetic_reading(tmp / "db", in_context=True,
                              open_book=lambda b: wp.request(f"books/{b}/prepare", method="POST", session=reader)[0])
            with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                [(edition, chapter)] = db.execute("SELECT edition_id, text FROM reading_resource").fetchall()
            with sync_playwright() as play:
                check(play.chromium, PROFILES["desktop"], wp.origin, reader, wp, edition, chapter, screens, desktop=True)
                check(play.webkit, dict(viewport=PROFILES["phone"]["viewport"], has_touch=True), wp.origin, reader, wp, edition, chapter, screens, desktop=False)
        finally:
            stop(process)
    print("Player flow passed: nothing plays without Play, the word survives every mode and one step leaves the player.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Folder for a screenshot after each step")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    run(args.screens)
