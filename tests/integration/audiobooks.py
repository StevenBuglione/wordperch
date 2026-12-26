"""An audiobook in a folder library against a real server and its content helper: found, shelved, listed, streamed to a reader and
a paired TV, and one place between them (#127). The sound is generated tones.

    python3 tests/integration/audiobooks.py            # the server alone
    python3 tests/integration/audiobooks.py --player   # and the app's own player on it, as a phone and as a TV; needs Flutter
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import os
import shutil
import subprocess
from urllib.request import Request

from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from kavita_contract import OPEN
from tv_and_phone import Tv

TALES = Path(__file__).resolve().parents[1] / "fixtures/audiobooks"
MADE = {"name": "Listening", "provider": "managed", "location": "Listening"}


def stream(wp, path, session, span):
    asked = Request(f"{wp.origin}/api/v2/{path}", headers={"Cookie": session, "Range": span})
    with OPEN(asked, timeout=10) as reply:
        return reply.status, reply.headers, reply.read()


def play(wp, book, reader, session, tv):
    subprocess.run(["flutter", "test", "--no-pub", "tool/audiobook_probe.dart"], cwd=TALES.parents[2] / "apps/flutter",
                   check=True, timeout=300, env={
                       **os.environ, "WORDPERCH_PROBE_SERVER": wp.origin, "WORDPERCH_PROBE_AUDIOBOOK": book,
                       "WORDPERCH_PROBE_READER": reader, "WORDPERCH_PROBE_COOKIES": session, "WORDPERCH_PROBE_TV": tv,
                       "WORDPERCH_PROBE_FILE": str(TALES / "tale.mp3")})


def check(wp, invite, owner, state):
    alex = reader(wp, "Alex", invite)
    libraries, _ = wp.request("admin/libraries", session=owner, body=MADE, status=201)
    folder = "admin/libraries/" + libraries["libraries"][0]["id"]
    home = state / "library-files" / "Listening"
    shutil.copy(TALES / "tale.m4b", home / "The Tide Book.m4b")
    (home / "Discs").mkdir()
    for number in (2, 10):
        shutil.copy(TALES / "tale.mp3", home / f"Discs/{number}.mp3")
    (home / "Bought.aax").write_bytes(b"\x00\x00\x00\x18ftypaax made up")
    wp.request(folder + "/scan", session=owner, body={})

    listed, _ = wp.request("me/audiobooks", session=alex)
    books = {(book["title"], book["state"]): book for book in listed["audiobooks"]}
    assert listed["total"] == 3 and books[("Bought", "protected")], listed
    whole = [wp.request("me/audiobooks/" + book["id"], session=alex)[0] for book in listed["audiobooks"]]
    whole = {len(book["parts"]): book for book in whole}
    assert whole[0]["chapters"] == [], whole[0]
    names = ["One", "Two \u2014 \u00dcberfahrt", "Three"]
    single, double = whole[1], whole[2]
    assert [chapter["title"] for chapter in single["chapters"]] == names, single
    assert [chapter["startMs"] for chapter in single["chapters"]] == [0, 4000, 9500], single
    assert single["audiobook"]["authors"] == ["A. Writer"] and single["audiobook"]["narrator"] == "N. Reader"
    assert [chapter["title"] for chapter in double["chapters"]] == names * 2, double

    shelf, _ = wp.request("books?status=listening", session=alex)
    among = {book["recording"]["id"]: book for book in shelf["books"]}
    assert set(among) == {book["id"] for book in listed["audiobooks"]}, shelf
    assert all(book["recording"]["alone"] for book in among.values()) and shelf["counts"]["listening"] == 3, shelf

    tv = Tv(wp, alex, "Living room", None, None)
    here = "me/audiobooks/" + single["audiobook"]["id"]
    cover, _ = wp.request(here + "/cover?size=320", session=alex, binary=True)
    assert cover.startswith(b"\xff\xd8"), cover[:8]
    sound = (TALES / "tale.m4b").read_bytes()
    for session, path in ((alex, here), (tv.session, "display/" + here)):
        status, headers, part = stream(wp, path + "/parts/0", session, "bytes=100-40099")
        assert status == 206 and part == sound[100:40100], (status, len(part))
        assert headers["Content-Range"] == f"bytes 100-40099/{len(sound)}" and headers["Content-Type"] == "audio/mp4"

    profile = wp.request("me", session=alex)[0]
    place = {"version": single["version"], "part": 0, "atMs": 4200}
    headers = {"WordPerch-Reader": profile["id"], "Idempotency-Key": "test-audiobook-place-1", "If-None-Match": "*"}
    saved, _ = wp.request(here + "/place", method="PUT", session=alex, body=place, extra_headers=headers)
    shown, _ = wp.request("display/" + here + "/place", session=tv.session)
    assert shown == saved and shown["atMs"] == 4200, (saved, shown)
    later = place | {"atMs": 9600, "expectedRevision": saved["revision"]}
    moved, _ = wp.request("display/" + here + "/place", method="PUT", session=tv.session, body=later)
    assert moved["saved"], moved
    headers |= {"Idempotency-Key": "test-audiobook-place-2", "If-Match": f'"{saved["revision"]}"'}
    del headers["If-None-Match"]
    late, _ = wp.request(here + "/place", method="PUT", session=alex, body=place, extra_headers=headers, status=412)
    assert late["code"] == "checkpoint_changed" and late["current"] == moved["place"], late

    ongoing = wp.request("home", session=alex)[0]
    assert ongoing["featured"]["recording"]["id"] == single["audiobook"]["id"], ongoing
    own = "me/books/" + single["audiobook"]["id"] + "/music"
    quiet = {"on": True, "set": "none", "edition": single["audiobook"]["id"], "chapters": ["heard:1"]}
    kept, _ = wp.request(own, method="PUT", session=alex, body=quiet)
    assert kept["on"] and [one["href"] for one in kept["chapters"]] == ["heard:1"], kept
    assert wp.request("display/" + own, session=tv.session)[0] == kept

    (home / "The Tide Book.m4b").rename(home / "Renamed.m4b")
    wp.request(folder + "/scan", session=owner, body={})
    again, _ = wp.request(here, session=alex)
    assert again["audiobook"]["place"]["atMs"] == 9600, again
    if "--player" in sys.argv[1:]:
        play(wp, double["audiobook"]["id"], profile["id"], alex, tv.session)
    print("Audiobooks: found, shelved, listed, streamed and kept in place across a phone and a TV")


if __name__ == "__main__":
    with standalone() as (wp, invite, owner, state):
        check(wp, invite, owner, state)
