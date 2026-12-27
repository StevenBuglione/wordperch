"""Read for a long time in the Android app without closing it, and watch its memory and its place (#81).

    tools/dev/lock emulator-phone -- python3 tests/integration/flutter_long_session.py APK [--rounds 12] [--turns 150]

APK is what `tools/dev/flutter-native emulator-profile` makes. It also needs a Rust server (tests/integration/servers.py).
The emulator, the reader and both books are made for the run.

Each round turns pages in a long book, closes it, reads a little in another one and comes back. The app is never
restarted. After each round Android is asked how much memory the app holds. The place has to be the one the server has.
"""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tools/dev"), str(ROOT / "tests/fixtures")]
import sealed_tests  # noqa: E402,F401

import contents  # noqa: E402
from android_emulator import emulator_app  # noqa: E402
from flutter_app_lock import APP, Phone, Reader  # noqa: E402
from flutter_folder_library import FIXTURE, reader  # noqa: E402
from flutter_independent_accounts import standalone  # noqa: E402

LONG, OTHER = "The Harbour Wall", "The Glass Harbor"
PASSWORD = "Reading from the northern shore."
# How much more the app may hold at the end than after its first rounds, in MiB.
GREW = 40


def long_book(chapters):
    """A chapter is about 23 pages on a phone."""
    paragraph = "<p>" + contents.PROSE * 6 + "</p>\n"
    return contents.book([(f"c{i}.xhtml", f"<h2>Part {i}</h2>" + paragraph * 40) for i in range(1, chapters + 1)])


def held(phone):
    """What Android counts for the app, in MiB: everything, and its native heap."""
    said = phone.shell("dumpsys", "meminfo", APP)
    whole, native = re.search(r"TOTAL PSS:\s*(\d+)", said), re.search(r"Native Heap\s+(\d+)", said)
    assert whole and native, said[:400]
    return round(int(whole[1]) / 1024), round(int(native[1]) / 1024)


def number(phone):
    """The app's process, which stays the same as long as Android never ended it."""
    return phone.shell("pidof", APP).strip()


def turns(phone, pages):
    """Swipes on. The phone runs the loop itself, so that no swipe waits for this computer."""
    for begun in range(0, pages, 15):
        phone.shell(f"for i in $(seq {min(15, pages - begun)}); do input swipe 900 1200 200 1200 110; sleep 0.7; done")


def page(phone):
    """The page the reader says it is on."""
    return int(re.search(r"\d+", phone.find(r"\d+ of \d+, Page in the book").get("content-desc"))[0])


def reads(phone, pages):
    """Turns pages. A slow emulator may miss a swipe, but the book never jumps ahead or back."""
    last = page(phone)
    for done in range(0, pages, 30):
        asked = min(30, pages - done)
        turns(phone, asked)
        now = page(phone)
        assert last + asked // 3 <= now <= last + asked, f"on page {now}, {asked} turns after page {last}"
        last = now


def session(phone, wp, cookie, edition, rounds, pages):
    app, measured, last = Reader(phone), [], (0, -1)

    def place():
        known = wp.request(f"editions/{edition}/progress", session=cookie, status=(200, 204))[0]
        return (int(re.search(r"c(\d+)\.xhtml", known["href"])[1]), known["offset"]) if known else (0, -1)

    def opens(title):
        for _ in range(3):
            phone.tap("Library")
            time.sleep(2)
            if "Sort and view" in phone.labels():
                break
        phone.tap(rf"{title}, [\s\S]*")
        phone.tap("(Start|Resume|Read Again)")
        time.sleep(4)

    app.signs_in(wp.origin, "Alex", PASSWORD)
    process, begun = number(phone), time.monotonic()
    for turn in range(rounds):
        opens(LONG)
        reads(phone, pages)
        time.sleep(4)
        now = place()
        assert now > last, (turn, now, last)
        last = now
        closes(phone)
        assert place() == last, (place(), last)
        opens(OTHER)
        turns(phone, 1)
        closes(phone)
        time.sleep(3)
        whole, native = held(phone)
        assert number(phone) == process, "Android ended the app"
        measured.append(dict(round=turn + 1, minutes=round((time.monotonic() - begun) / 60), chapter=last[0], offset=last[1],
                             mib=whole, native=native))
        print(json.dumps(measured[-1]), flush=True)
    return measured


def closes(phone):
    phone.keys("BACK")
    phone.find("Book actions")
    phone.keys("BACK")
    phone.find("Sort and view")


def verdict(measured):
    third = max(1, len(measured) // 3)
    early, late = (median(one["mib"] for one in part) for part in (measured[1:1 + third], measured[-third:]))
    print(f"memory: {early:.0f} MiB in rounds 2 to {1 + third}, {late:.0f} MiB in the last {third}", flush=True)
    assert late - early <= GREW, f"The app grew by {late - early:.0f} MiB"


@contextmanager
def shelf(chapters=80):
    """A server with one reader and both books, the long one ready to read."""
    with standalone() as (wp, invitation, owner, state):
        cookie = reader(wp, "Alex", invitation)
        made, _ = wp.request("admin/libraries", session=owner, status=201,
                             body={"name": "Shelf", "provider": "managed", "location": "Shelf"})
        folder = state / "library-files/Shelf"
        (folder / "wall.epub").write_bytes(long_book(chapters))
        (folder / "glass.epub").write_bytes(FIXTURE["epub"]("urn:example:harbor", OTHER, "Other Fixture Author"))
        wp.request(f"admin/libraries/{made['libraries'][0]['id']}/scan", session=owner, body={})
        end = time.monotonic() + 60
        while len(books := wp.request("books", session=cookie)[0]["books"]) < 2:
            assert time.monotonic() < end, books
            time.sleep(1)
        book = next(one["id"] for one in books if one["title"] == LONG)
        yield wp, cookie, wp.request(f"books/{book}/prepare", body={}, session=cookie)[0]["editionId"]


def check(adb, rounds, pages):
    phone = Phone(adb, None)
    with shelf(max(80, rounds * pages // 20)) as (wp, cookie, edition):
        try:
            measured = session(phone, wp, cookie, edition, rounds, pages)
        except (AssertionError, subprocess.SubprocessError):
            print("On screen:", phone.labels()[:40], flush=True)
            raise
    verdict(measured)
    print(f"Read for {measured[-1]['minutes']} minutes in one go. The place was right after every round.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--rounds", type=int, default=12)
    parser.add_argument("--turns", type=int, default=150)
    options = parser.parse_args()
    with TemporaryDirectory() as made, emulator_app(Path(made), tv=False, apk=options.apk) as phone_adb:
        check(phone_adb, options.rounds, options.turns)
