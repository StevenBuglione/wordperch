"""Waits until the graphics card has room for a browser, so that a full card is never mistaken for a fault of the app.

With the card's memory full, WebKit's page crashes while it sets up WebGL, on an empty page too. One phone emulator can
hold 5.6 of 8 GB. tests/integration/browser.py asks here before a check's first Chromium or WebKit. The answer comes from
nvidia-smi. Without that program, or with an answer it can't read, the check goes on as before.
"""
from pathlib import PurePath
import subprocess
import sys
import time
from xml.etree import ElementTree

NEEDED = 2048  # MiB
PATIENCE = 300
PAUSE = 5
CANT_RUN = 77  # tools/dev/test-files names the check as not run, and the main gate fails


def _size(text):
    return int((text or "").removesuffix(" MiB"))


def _ask():
    return subprocess.run(["nvidia-smi", "-q", "-x"], capture_output=True, text=True, timeout=30, check=True).stdout


def emptiest(answer):
    """The free and whole memory of the card with the most room, and its largest user, all in MiB."""
    cards = []
    for card in ElementTree.fromstring(answer).iter("gpu"):
        users = []
        for user in card.iter("process_info"):
            try:
                program = PurePath((user.findtext("process_name") or "").split(" ")[0]).name
                users.append((_size(user.findtext("used_memory")), program, user.findtext("pid")))
            except ValueError:
                continue
        memory = card.find("fb_memory_usage")
        cards.append((_size(memory.findtext("free")), _size(memory.findtext("total")), max(users, default=None)))
    return max(cards, key=lambda card: card[0])


def _look():
    try:
        return emptiest(_ask())
    except (OSError, subprocess.SubprocessError, ElementTree.ParseError, AttributeError, ValueError):
        return None


def _say(words):
    print(words, file=sys.stderr, flush=True)


def wait_for_room():
    until = time.monotonic() + PATIENCE
    waiting = False
    while (seen := _look()) and seen[0] < NEEDED:
        free, whole, user = seen
        if time.monotonic() >= until:
            largest = f" The largest user is {user[1]}, process {user[2]}, with {user[0]} MiB." if user else ""
            _say(f"The graphics card is full: {free} of {whole} MiB are free, and a browser needs {NEEDED}.{largest} "
                 f"The check waited {PATIENCE // 60} minutes and tested nothing.")
            raise SystemExit(CANT_RUN)
        if not waiting:
            _say(f"Waiting up to {PATIENCE // 60} minutes for room on the graphics card: {free} of {whole} MiB are free.")
        waiting = True
        time.sleep(PAUSE)
