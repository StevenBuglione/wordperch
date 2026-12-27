"""Shared study fixtures and controls for the pinned TV upgrade and citation tests."""
from contextlib import closing
import json
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import time
from uuid import uuid4
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import STORY, synthetic_reading

EXPLANATION = "Mara left the iron key with Jory."
RECAP = "Jory promised to keep the lantern lit until morning."
OPENING = "By noon the last ferry had crossed the channel."
# Keep the citation more than a screen from both ends. Opening at zero or at
# the last page must not pass just because the source is somewhere on screen.
CHAPTER = (
    OPENING,
    "From the high path Mara could see its wake folding back into the reeds.",
    "The shopkeeper had given her a basket and a folded map of the islands.",
    "There was a small red circle on the map where the road ended.",
    "She followed the track through the rushes until she heard a bell.",
    "A handful of sheep drifted across the road in front of her.",
    "Beyond the stile a narrow bridge crossed the water.",
    "The planks were smooth with rain and a little slippery.",
    "Someone had tied a boat to the far post with a length of blue cord.",
    "A voice called her name from the landing.",
    "She waved and took the last steps down to the water.",
    STORY,
    "At dusk the wind swung around and the rain stopped.",
    "The boat rocked gently against the old landing.",
    "Jory turned the wick a little higher and set the glass back in place.",
    "He found a dry seat inside the empty ferry office.",
    "On the desk lay a pile of tickets and a tin of pencils.",
    "He took one and began to sketch the outline of the opposite shore.",
    "By the time the moon rose he had filled a whole page.",
    "The clouds lifted and he could see the first stars.",
    "A single light appeared on the hill above the village.",
    "He went outside and listened for the sound of oars.",
    "A curl of white water appeared between the reeds.",
)


class Remote:
    def __init__(self, adb, screens):
        self.adb = adb
        self.screens = screens

    def press(self, *buttons):
        for button in buttons:
            self.adb("shell", "input", "keyevent", "KEYCODE_" + ("BACK" if button == "back" else "DPAD_" + button.upper()))
            time.sleep(.3)

    def wait(self, label, check, *, focus=None):
        deadline = time.monotonic() + 18
        while time.monotonic() < deadline:
            try:
                result = self.adb("shell", "uiautomator", "dump", "/data/local/tmp/study.xml")
                if b"dumped to:" not in result:
                    continue
                root = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/study.xml"))
            except (ElementTree.ParseError, subprocess.SubprocessError):
                continue
            texts = [e.get("text") for e in root.iter("node") if e.get("text")]
            focused = [n.get("text") for e in root.iter("node") if e.get("focused") == "true"
                       for n in e.iter("node") if n.get("text")]
            if check(texts) and (focus is None or any(s.startswith(focus) for s in focused)):
                return texts
        if self.screens and label.startswith("linked-"):
            (self.screens / (label + "-failure.png")).write_bytes(self.adb("exec-out", "screencap", "-p"))
        raise AssertionError(f"TV did not reach {label}" + (f" with focus on {focus}" if focus else ""))

    def screen(self, name, *visible, absent=None, detail=None, focus=None, first_paragraph=None):
        # The list and the right-hand pane must both show the selected text.
        self.wait(name, lambda texts: all(any(value in s for s in texts) for value in visible)
                  and (not detail or sum(detail in s for s in texts) >= 2)
                  and (not first_paragraph or next((s for s in texts if s in CHAPTER), None) == first_paragraph)
                  and (not absent or not any(absent in s for s in texts)), focus=focus or detail)
        if self.screens:
            (self.screens / (name + ".png")).write_bytes(self.adb("exec-out", "screencap", "-p"))
        print("Passed", name, flush=True)

    def pair(self, port, wp, reader):
        self.adb("reverse", "--no-rebind", "tcp:" + port, "tcp:" + port)
        # A cold TV launcher can finish starting after sys.boot_completed.
        for attempt in range(2):
            self.adb("shell", "am", "start", "-W", "-n", "com.wordperch.app/.MainActivity")
            try:
                self.wait("setup", lambda texts: "Connect to your server" in texts)
                break
            except AssertionError:
                if attempt:
                    raise
        # Cold start may focus the field already. Up returns to it in either case.
        self.press("down", "up", "center")
        deadline = time.monotonic() + 12
        while b"mInputShown=true" not in self.adb("shell", "dumpsys", "input_method"):
            if time.monotonic() > deadline:
                raise AssertionError("TV keyboard did not open")
            time.sleep(.25)
        address = "http://127.0.0.1:" + port
        self.adb("shell", "input", "text", address)
        self.press("back")
        self.wait("server address", lambda texts: address in texts)
        self.press("down", "center")
        pattern = re.compile("[A-Z0-9]{4} [A-Z0-9]{4}")
        labels = self.wait("display pairing", lambda texts: any(map(pattern.fullmatch, texts)))
        code, = (s.replace(" ", "") for s in labels if pattern.fullmatch(s))
        candidate = wp.request("pairings/review", body={"code": code}, session=reader)[0]
        wp.request("pairings/" + candidate["id"] + "/approve", body={"code": code, "ai": True}, session=reader,
                   status=204)


def seed(folder, wp, reader):
    book = synthetic_reading(folder, in_context=True, open_book=lambda b: wp.request(
        f"books/{b}/prepare", method="POST", session=reader)[0])
    with closing(sqlite3.connect(folder / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        for order, kind, body in [(2, "recap", RECAP), (3, "explanation", EXPLANATION)]:
            db.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,
                          quote,body,chapter,created_at,updated_at)
                          SELECT ?,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,?,chapter,?,?
                          FROM reader_note WHERE book_id=? AND body LIKE '%#flashcard'""",
                       (str(uuid4()), body + "\n\n#" + kind, order, order, book))
    path = f"books/{book}/intelligence/"
    plan = wp.request(path + "prepare", session=reader, body={
        "mode": "quiz", "choice": "source", "operationId": str(uuid4())})[0]
    run = {k: plan[k] for k in ("operationId", "preparationId")}
    started = json.loads(wp.request(path + "run", session=reader, body=run, binary=True)[0].splitlines()[-1])
    assert len(started["questions"]) > 1
    return book, started
