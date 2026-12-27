#!/usr/bin/env python3
"""Looks once at everything tools/dev/one-sitting prepares, in a browser at iPhone size.

    tests/integration/one_sitting.py FOLDER [PICTURES]

FOLDER is the one given to `tools/dev/one-sitting --folder`. It has to be up. The checks play sound with the
volume the app chooses, so run them where nobody listens.
"""

import json
import re
import sys
from pathlib import Path

from browser import sync_playwright
from flutter_reader import accessible, sign_in

FORMATS = ("", " in M4A", " in MP3", " in FLAC", " in Opus", " in Ogg Vorbis")
PICTURES = {"Passage": "the lamp house in the dark", "Edge": "not see past", "Ties": "hides it from her", "Place": "Lamp house", "Count": "gulls after"}
# Flutter's players aren't in the page, so every element that is told to play is written down.
LISTEN = """window.played = [];
const play = HTMLMediaElement.prototype.play;
HTMLMediaElement.prototype.play = function () { if (!played.includes(this)) played.push(this); return play.call(this); };
localStorage.setItem("wordperch.welcomed", "1");"""
SOUNDS = "played.map(a => ({from: a.currentSrc, plays: !a.paused, at: a.currentTime, length: a.duration, volume: a.volume}))"


class Look:
    def __init__(self, play, folder, who, pictures):
        about = json.loads((folder / "one-sitting.json").read_text())
        self.pictures, self.who, self.shots = pictures, who, 0
        self.browser = play.chromium.launch(args=["--autoplay-policy=no-user-gesture-required"])
        self.page = self.browser.new_context(viewport=dict(width=402, height=874), device_scale_factor=2).new_page()
        self.page.set_default_timeout(20_000)
        self.page.add_init_script(LISTEN)
        self.page.goto(f"http://127.0.0.1:{about['port']}/reader/")
        accessible(self.page)
        sign_in(self.page, who, json.loads((folder / "private/readers.json").read_text())[who])
        self.page.wait_for_timeout(4_000)

    def tap(self, name, wait=1_800):
        self.page.get_by_role("button", name=re.compile(name)).first.click()
        self.page.wait_for_timeout(wait)

    def words(self):
        return self.page.locator("flt-semantics-host").evaluate(
            "n => [...n.querySelectorAll('flt-semantics')].map(e => (e.getAttribute('aria-label') || '') + ' ' + (e.querySelector('flt-semantics') ? '' : e.textContent)).join('\\n')")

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
    look.sees("The River Gate", "Recently Added", label="Home")
    look.tap("^Library$")
    look.sees("Harbour Lights, 1 of 3 finished", "Finished, 1 book", "Listening, 12 books", "Low Street", label="Library")


def notebook(look):
    look.tap("^Notebook$")
    look.sees("3 cards are ready for you", "The river gate", "Bees in spring", label="Notebook")
    look.tap("^Worth remembering")
    look.tap("^Show answer")
    look.sees("Got it", label="a card with its answer")
    look.page.go_back()
    look.page.wait_for_timeout(1_500)
    look.tap("^The river gate")
    look.sees("What I know so far", "What they carry", "Find out who bakes on Tuesdays", label="a Notes page with a table")


def chat(look):
    look.tap("^Chats$")
    look.tap("^All chats")
    look.tap("in pictures", 3_500)
    look.sees("Who", "What they keep", label="the chat's table")
    found, left = "", dict(PICTURES)
    for _ in range(12):
        found += look.words()
        for name in [name for name, text in left.items() if text in found]:
            look.shot(name)
            del left[name]
        look.page.mouse.move(200, 400)
        look.page.mouse.wheel(0, -500)
        look.page.wait_for_timeout(900)
    assert not left, f"the chat has no {list(left)}: {found[:3000]}"
    print(f"ok  {look.who}: five pictures in the chat", flush=True)


def test_me(look):
    look.tap("^Resume$", 5_000)
    look.shot("the page")
    offered = look.page.get_by_role("button", name="Test me")
    for _ in range(12):
        if offered.count():
            break
        look.page.keyboard.press("ArrowRight")
        look.page.wait_for_timeout(900)
    look.shot("the end of the chapter")
    offered.first.click()
    look.page.wait_for_timeout(2_500)
    look.sees("Jory", "Mara", "Hesper", label="Test me")


def finished(look):
    look.tap("^Library$")
    look.tap("^Finished, 1")
    look.tap("^The Lamplighters")
    look.sees("The Lamplighters", label="the finished book")


def recording(look, kind):
    look.tap("^Library$")
    look.tap(f"^The Night Ferry{kind}, 2")
    look.tap(f"^The Night Ferry{kind} 1")
    look.shot(f"the recording{kind}")
    look.tap("^Listen$", 4_000)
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
    look.tap("^Play S1", 6_000)
    look.page.mouse.click(200, 300)
    look.tap("^Subtitles", 1_500)
    look.shot("choosing subtitles")
    look.tap("^English", 1_500)
    look.page.keyboard.press("Escape")
    look.page.wait_for_timeout(3_000)
    look.shot("the episode with subtitles")
    print("   ", look.words()[:600].replace("\n", " | "))


def blair(look):
    look.sees("Low Water", label="Home")
    look.tap("^Notebook$")
    look.sees("Only Blair can see this", label="Notebook")
    assert not re.search("river gate|Bees in spring|cards are ready", look.words()), look.words()
    look.tap("^Chats$")
    look.tap("^All chats")
    look.shot("chats")
    assert "in pictures" not in look.words(), look.words()
    print("ok  Blair: nothing of Alex's in Notebook and Chats", flush=True)


def main():
    folder, pictures = Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else None
    if pictures:
        pictures.mkdir(parents=True, exist_ok=True)
    only = sys.argv[3:]
    checks = [("Alex", one) for one in (library, notebook, chat, test_me, finished, following, episode)]
    checks += [("Alex", lambda look, kind=kind: recording(look, kind)) for kind in FORMATS if kind != " in MP3"]
    checks += [("Blair", blair)]
    with sync_playwright() as play:
        for who, check in checks:
            if only and check.__name__.strip("<>") not in only:
                continue
            look = Look(play, folder, who, pictures)
            try:
                check(look)
            except Exception:
                look.shot("stuck")
                raise
            finally:
                look.browser.close()
    print("one_sitting: passed")


if __name__ == "__main__":
    main()
