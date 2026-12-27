"""The order of a series whose recordings are ordinary files, against a real server and its content helper: the page of the
series, the next one, the author's page and a paired TV say the same (#127). ffmpeg writes the tags, as audiobook tools do.

    python3 tests/integration/series_order.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
# Before the checks beside this file, one of which has the same name.
from one_sitting.sounds import named_in_mp4

# isort: split
import shutil
import subprocess
from urllib.parse import quote

from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from tv_and_phone import Tv

TALES = Path(__file__).resolve().parents[1] / "fixtures/audiobooks"
MADE = {"name": "Listening", "provider": "managed", "location": "Listening"}
# A series, and for each of its recordings the title, the format and the number its file tells.
SERIES = {
    "No Numbers": [("Harbour 10", "mp3", None), ("Harbour 2", "m4b", None), ("Harbour 1", "opus", None)],
    "All Numbered": [("Zinc", "m4b", "1"), ("Amber", "mp3", "2"), ("Copper", "flac", "2.5"), ("Brass", "opus", "3"),
                     ("Iron", "ogg", "10")],
    "Some Numbered": [("Lamp 10", "mp3", None), ("Wick", "mp3", "2"), ("Lamp 9", "m4b", None), ("Oil", "flac", "1")],
}
ORDER = {
    "No Numbers": ["Harbour 1", "Harbour 2", "Harbour 10"],
    "All Numbered": ["Zinc", "Amber", "Copper", "Brass", "Iron"],
    "Some Numbered": ["Oil", "Wick", "Lamp 9", "Lamp 10"],
}


def tagged(folder, series, title, suffix, number):
    target = folder / f"{title}.{suffix}"
    if suffix == "m4b":
        shutil.copy(TALES / "tale.m4b", target)
        source = target.with_suffix(".old.m4b")
        target.rename(source)
        subprocess.run(["ffmpeg", "-v", "error", "-i", source, "-map", "0:a", "-c", "copy", "-metadata", f"title={title}",
                        "-metadata", f"album={title}", target], check=True)
        source.unlink()
        named_in_mp4(target, "SERIES", series)
        if number:
            named_in_mp4(target, "SERIES-PART", number)
        return
    tags = {"title": title, "album": title, "series": series} | ({"series-part": number} if number else {})
    where = "-metadata:s:a:0" if suffix in ("opus", "ogg") else "-metadata"
    told = [part for name, value in tags.items() for part in (where, f"{name}={value}")]
    subprocess.run(["ffmpeg", "-v", "error", "-i", TALES / f"tale.{suffix}", "-map", "0:a", "-c", "copy", *told, target], check=True)


def named(books):
    return [(book["title"], book.get("number")) for book in books]


def one_after_another(ask, first):
    heard, book = [first["title"]], first
    while book := ask(f"books/{book['id']}/next-issue")["book"]:
        heard.append(book["title"])
        assert len(heard) < 20, heard
    return heard


def agree(asked, order, numbers):
    for name, ask in asked.items():
        shelf = {one["name"]: one["id"] for one in ask("series")["series"]}
        assert set(order) == set(shelf), (name, shelf)
        for series, titles in order.items():
            page = ask(f"series/{quote(shelf[series], safe='')}")
            wanted = [(title, numbers[title]) for title in titles]
            assert named(page["books"]) == wanted, (name, series, named(page["books"]))
            assert one_after_another(ask, page["books"][0]) == titles, (name, series)
        author = ask("authors")["authors"][0]["id"]
        books = named(ask(f"authors/{quote(author, safe='')}")["books"])
        for titles in order.values():
            assert [book for book in books if book[0] in titles] == [(title, numbers[title]) for title in titles], (name, books)


def check(wp, invite, owner, state):
    alex = reader(wp, "Alex", invite)
    libraries, _ = wp.request("admin/libraries", session=owner, body=MADE, status=201)
    folder = "admin/libraries/" + libraries["libraries"][0]["id"]
    home = state / "library-files" / "Listening"
    for series, recordings in SERIES.items():
        for title, suffix, number in recordings:
            tagged(home, series, title, suffix, number)
    wp.request(folder + "/scan", session=owner, body={})
    tv = Tv(wp, alex, "Living room", None, None)
    asked = {
        "phone": lambda path: wp.request(path, session=alex)[0],
        "TV": lambda path: wp.request("display/" + path, session=tv.session)[0],
    }
    numbers = {title: number and float(number) for recordings in SERIES.values() for title, _, number in recordings}
    agree(asked, ORDER, numbers)

    books = {book["title"]: book["id"] for book in asked["phone"]("books?limit=100")["books"]}
    person = asked["phone"]("me")["id"]
    wp.request(f"admin/readers/{person}/permissions", method="PUT", session=owner, body={"metadata": True})
    wp.request(f"books/{books['Lamp 10']}/details/number", method="PUT", session=alex, body={"value": 1.5})
    wp.request(folder + "/scan", session=owner, body={})
    agree(asked, ORDER | {"Some Numbered": ["Oil", "Lamp 10", "Wick", "Lamp 9"]}, numbers | {"Lamp 10": 1.5})
    print("Series: ordinary files are in one order on the page, as the next one, on the author's page and on a TV")


if __name__ == "__main__":
    with standalone() as (wp, invite, owner, state):
        check(wp, invite, owner, state)
