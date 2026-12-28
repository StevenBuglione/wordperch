#!/usr/bin/env python3
"""Looks once at everything tools/dev/one-sitting prepares, in a browser at iPhone size.

    tests/integration/one_sitting.py SIGN_IN [PICTURES] [CHECK…]

SIGN_IN is the private/sign-in.json of `tools/dev/one-sitting` or `tools/dev/sitting-machine`. The server has to be up.
The browser is muted. The checks change what they look at, such as places and a card, so set the server up anew
before somebody else uses it.
"""

from functools import partial
import json
import re
import sys
from pathlib import Path

from browser import sync_playwright
from flutter_reader import accessible, sign_in

FORMATS = ("", " in M4A", " in MP3", " in FLAC", " in Opus", " in Ogg Vorbis")
# Flutter's players aren't in the page, so every element that is told to play is written down.
LISTEN = """window.played = [];
const play = HTMLMediaElement.prototype.play;
HTMLMediaElement.prototype.play = function () { if (!played.includes(this)) played.push(this); return play.call(this); };
localStorage.setItem("wordperch.welcomed", "1");"""
SOUNDS = "played.map(a => ({from: a.currentSrc, plays: !a.paused, at: a.currentTime, length: a.duration, volume: a.volume}))"


class Look:
    def __init__(self, play, told, who, pictures):
        self.pictures, self.who, self.shots = pictures, who, 0
        self.browser = play.chromium.launch(args=["--autoplay-policy=no-user-gesture-required", "--mute-audio"])
        self.page = self.browser.new_context(viewport=dict(width=402, height=874), device_scale_factor=2).new_page()
        self.page.set_default_timeout(20_000)
        self.page.add_init_script(LISTEN)
        self.page.goto(f"{told['address']}/reader/")
        accessible(self.page)
        account = told["accounts"]["owner" if who == "Alex" else who]
        sign_in(self.page, account["username"], account["password"])
        self.page.wait_for_timeout(4_000)

    def scroll_to(self, name):
        """A long list only holds the rows near the screen, so this moves down it until the row is there."""
        row = self.page.get_by_role("button", name=re.compile(name))
        self.page.mouse.move(200, 400)
        for _ in range(20):
            if row.count():
                return
            self.page.mouse.wheel(0, 400)
            self.page.wait_for_timeout(400)
        raise AssertionError(f"Nothing in the list starts with {name}")

    def tap(self, name, wait=1_800):
        self.page.get_by_role("button", name=re.compile(name)).first.click()
        self.page.wait_for_timeout(wait)

    def press_unassisted(self, name):
        """Presses a button in a new page without the screen reader's tree. With it, music never starts by itself."""
        box = self.page.get_by_role("button", name=re.compile(name)).first.bounding_box()
        here, context = self.page.url, self.page.context
        self.page.close()
        self.page = context.new_page()
        self.page.set_default_timeout(20_000)
        self.page.add_init_script(LISTEN)
        self.page.goto(here)
        self.page.wait_for_timeout(9_000)
        self.shot("without a screen reader")
        self.page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        self.page.wait_for_timeout(5_000)

    def words(self):
        """All a screen reader finds. A heading is an element of its own kind, such as h2."""
        return self.page.locator("flt-semantics-host").evaluate(
            "n => [...n.querySelectorAll('flt-semantics, h1, h2, h3, h4, h5, h6')].map(e => (e.getAttribute('aria-label') || '') + ' ' + (e.querySelector('flt-semantics, h1, h2, h3, h4, h5, h6') ? '' : e.textContent)).join('\\n')")

    def sees(self, *wanted, label):
        self.shot(label)
        found = self.words()
        missing = [one for one in wanted if one not in found]
        assert not missing, f"{label}: {missing} not in {found[:1500]}"
        print(f"ok  {self.who}: {label}", flush=True)

    def shot(self, label):
        self.shots += 1
        if self.pictures:
            self.page.screenshot(path=self.pictures / f"{self.who}-{self.shots:02d}-{label.replace(' ', '-')}.png")

    def sound(self, label, last=None):
        self.page.wait_for_timeout(3_000)
        plays = [one for one in self.page.evaluate(SOUNDS) if one["plays"] and one["at"] > 0]
        assert plays, f"{label}: nothing plays, {self.page.evaluate(SOUNDS)}"
        return plays


def library(look):
    look.sees("The Salt Almanac", "You stopped in Chapter 6. Three weeks ago", label="Home")
    look.tap("^Library$")
    look.sees("Harbour Lights, 1 of 3 finished", "Finished, 1 book", "Low Street", label="Library")


def catch_up(look):
    look.tap("^The Salt Almanac", 3_000)
    look.shot("the main book")
    look.tap("^Resume$", 5_000)
    look.sees("Before you read on", "Three weeks ago", "Marrow Point was on the mainland", "Why eleven?", "Test me", label="Before you read on")
    look.tap("^Test me", 3_000)
    look.shot("Test me")
    print("   ", look.words()[:900].replace("\n", " | "))


def notebook(look):
    look.tap("^Notebook$")
    look.sees("8 cards are ready for you", "The ninth of March", "Bees in spring", label="Notebook")
    look.tap("^Worth remembering")
    look.tap("^Show answer")
    look.sees("Got it", label="a card with its answer")
    look.page.go_back()
    look.page.wait_for_timeout(1_500)
    look.tap("^All highlights and notes")
    look.scroll_to("^There is one step more")
    look.tap("^There is one step more")
    look.sees("On this passage", "Read passage", label="the saved explanation")
    look.page.go_back()
    look.page.wait_for_timeout(1_500)
    look.page.go_back()
    look.page.wait_for_timeout(1_500)
    look.tap("^The ninth of March")
    look.sees("The day Casimir didn’t come back", "Perpetua", label="a Notes page with a link")


def chat(look):
    look.tap("^Chats$")
    look.tap("^All chats")
    look.tap("in pictures", 3_500)
    look.sees("Who", "What they keep", label="the chat's table")
    for _ in range(10):
        look.page.mouse.move(200, 400)
        look.page.mouse.wheel(0, -500)
        look.page.wait_for_timeout(900)
        look.shot("further up in the chat")


def finished(look):
    look.tap("^Library$")
    look.tap("^Finished, 1")
    look.tap("^The Lamplighters")
    look.sees("By Tobias Wren", "One Rope More Completed", label="the finished book")


def recording(look, kind):
    look.tap("^Library$")
    look.tap(f"^The Night Ferry{kind}, 2")
    look.tap(f"The Night Ferry{kind} 1")
    look.shot(f"the recording{kind}")
    if kind:
        look.tap("^Listen$", 4_000)
    else:
        look.press_unassisted("^Listen$")
    plays = look.sound(kind)
    assert any(200 < one["length"] < 400 for one in plays), plays
    if not kind:
        assert len(plays) == 2 and min(one["volume"] for one in plays) < 1, f"no music beneath the first recording: {plays}"
    look.shot(f"listening{kind}")
    print(f"ok  {look.who}: The Night Ferry{kind} plays{' over its music' if not kind else ''}", flush=True)


def following(look):
    recording(look, " in MP3")
    first = look.sound("before the end")[0]["from"]
    look.page.evaluate("played.filter(a => !a.paused && a.duration > 200).forEach(a => a.currentTime = a.duration - 6)")
    look.page.wait_for_timeout(14_000)
    after = look.sound("after the end")
    assert any(one["from"] != first and one["at"] < 60 for one in after), after
    look.sees("The Night Ferry in MP3 2", label="the next recording starts by itself")


def episode(look):
    look.tap("^Library$")
    look.tap("^Low Street")
    look.sees("The Lamp", "The Map", label="the series")
    look.tap("^(Play|Resume) S1", 6_000)
    look.page.mouse.click(200, 300)
    look.tap("^Subtitles", 1_500)
    look.shot("choosing subtitles")
    look.page.get_by_role("checkbox", name="English").click()
    look.page.wait_for_timeout(1_500)
    look.page.wait_for_timeout(5_000)
    for _ in range(4):
        look.shot("the episode with subtitles")
        look.page.wait_for_timeout(2_500)
    print("ok  Alex: subtitles are chosen. Look at the pictures for their words", flush=True)


def blair(look):
    look.sees("Low Water", label="Home")
    look.tap("^Notebook$")
    look.sees("Blair’s own page", label="Notebook")
    assert not re.search("Salt Almanac|ninth of March|Bees in spring|cards are ready", look.words()), look.words()
    look.tap("^Chats$")
    look.tap("^All chats")
    look.sees("Blair’s own question", label="All chats")
    assert not re.search("in pictures|Who is who", look.words()), look.words()
    print("ok  Blair: nothing of Alex's in Notebook and Chats", flush=True)


def main():
    told, pictures = json.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2]) if len(sys.argv) > 2 else None
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
    only = sys.argv[3:]
    checks = [("Alex", one) for one in (library, catch_up, notebook, chat, finished, following, episode)]
    checks += [("Alex", partial(recording, kind=kind)) for kind in FORMATS if kind != " in MP3"]
    checks += [("Blair", blair)]
    failed = []
    with sync_playwright() as play:
        for who, check in checks:
            if only and getattr(check, "__name__", "recording") not in only:
                continue
            look = Look(play, told, who, pictures)
            try:
                check(look)
            except Exception as trouble:
                look.shot("stuck")
                failed.append(f"{who}, {getattr(check, '__name__', 'recording')}: {str(trouble)[:600]}")
            finally:
                look.browser.close()
    if failed:
        sys.exit("\n\n".join(["one_sitting: failed", *failed]))
    print("one_sitting: passed")


if __name__ == "__main__":
    main()
