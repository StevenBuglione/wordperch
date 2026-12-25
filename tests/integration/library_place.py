"""A book started in the reader's library opens where its percentage says (#387).

Runs a real server on a synthetic library. Every book here is made by tests/fixtures/contents.py.
"""
from contextlib import closing, contextmanager
import importlib.util
from pathlib import Path
import sqlite3
import tempfile
import time
from urllib.parse import urlparse

from flutter_contract import reading_server
import intelligence_demo as demo

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("contents", ROOT / "tests/fixtures/contents.py")
contents = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(contents)

STARTED = "2026-12-01T10:00:00"
LATER = "2036-12-01T10:00:00"
UNOPENED = 2
place = {}
sent = []
downloads = []


class Library(demo.ComparisonBooks):
    """The stand-in library with one book in progress and one that was never opened here."""

    def do_GET(self):
        if self.headers.get("x-api-key") == "synthetic-other" and "/api/Reader/" not in self.path:
            return super().do_GET()
        path = urlparse(self.path).path
        if path == "/api/Download/chapter":
            downloads.append(self.path)
            self.path = "/api/Download/chapter?chapterId=1"
            return super().do_GET()
        if self.command != "GET":
            sent.append((self.command, path))
        if path == "/api/Series/v2":
            return self.send_json([self.series(1), self.series(UNOPENED)] if "PageNumber=1" in self.path or
                                  "PageNumber" not in self.path else [])
        if path == f"/api/Series/{UNOPENED}":
            return self.send_json(self.series(UNOPENED))
        if path == "/api/Series/volumes" and f"seriesId={UNOPENED}" in self.path:
            return self.send_json([dict(chapters=self.detail(UNOPENED)["chapters"])])
        if path == "/api/Series/series-detail":
            return self.send_json(self.detail(UNOPENED if f"seriesId={UNOPENED}" in self.path else 1))
        if path == "/api/Reader/get-progress":
            chapter = UNOPENED if f"chapterId={UNOPENED}" in self.path else 1
            mine = self.headers.get("x-api-key") == "synthetic-reader" and chapter == 1
            return self.send_json(dict(chapterId=chapter, pageNum=place["read"] if mine or place.get("lender") else 0,
                                       bookScrollId=place.get("anchor") if mine else None, lastModifiedUtc=place["when"]))
        return super().do_GET()

    def series(self, number):
        read = place["read"] if number == 1 else 41
        return dict(id=number, libraryId=1, name=f"Lantern {number}", created="2026-01-01T00:00:00",
                    pages=place["pages"] if number == 1 else 100, pagesRead=read, latestReadDate=place["when"])

    def detail(self, number):
        read, pages = (place["read"], place["pages"]) if number == 1 else (41, 100)
        return demo.series_detail([(None, dict(
            id=number, title=f"Lantern {number}", titleName=f"Lantern {number}", minNumber=0, pages=pages, pagesRead=read,
            lastReadingProgressUtc=place["when"], files=[dict(extension=place["kind"])], createdUtc="2026-01-01T00:00:00"))])


def shown(value, book):
    """Every way a reply describes the book's progress."""
    found = []
    if isinstance(value, dict):
        if value.get("id") == book and "progressPercent" in value:
            found.append(value)
        for inner in value.values():
            found += shown(inner, book)
    elif isinstance(value, list):
        for inner in value:
            found += shown(inner, book)
    return found


def rows(wp, sql):
    with closing(sqlite3.connect(f"file:{wp.state}/db/wordperch.sqlite3?mode=ro", uri=True)) as db:
        return db.execute(sql).fetchall()


@contextmanager
def library(book, kind, pages, read, anchor=None, **server):
    place.clear()
    place.update(pages=pages, read=read, anchor=anchor, kind=kind, when=STARTED)
    sent.clear()
    downloads.clear()
    stand_in = demo.ComparisonBooks
    demo.ComparisonBooks = Library
    try:
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "book"
            file.write_bytes(book)
            with reading_server(publication=file, **server) as (wp, opened):
                until(lambda: wp.request("books", session=wp.reader_session)[0]["counts"])
                yield wp, opened
    finally:
        demo.ComparisonBooks = stand_in


def until(found):
    for _ in range(60):
        if answer := found():
            return answer
        time.sleep(.5)
    raise AssertionError("The library was never synced")


def agree(wp, book, session=None):
    """The place the book opens at, once every screen has been checked to give its percentage."""
    session = session or wp.reader_session
    get = lambda path: wp.request(path, session=session)[0]
    before = get("home")
    detail = get(f"books/{book}/detail")
    opened = wp.request(f"editions/{detail['book']['editionId']}/progress", session=session, status=(200, 204))[0]
    sections = detail["sections"]
    lengths = [section["length"] for section in sections]
    index = [section["href"] for section in sections].index(opened["href"])
    percent = (sum(lengths[:index]) + opened["offset"]) * 100 // sum(lengths) if sum(lengths) else index * 100 // len(sections)
    percents = lambda reply: {found["progressPercent"] for found in shown(reply, book)}
    screens = dict(home=percents(get("home")), detail={get(f"books/{book}/detail")["book"]["progressPercent"]},
                   shelf={get(f"books/{book}")["progressPercent"]}, browse=percents(get("books")))
    assert all(found == {percent} for found in screens.values()), (percent, screens)
    if not place.get("anchor"):
        assert percents(before) == {percent}, (percent, percents(before))
    return opened, index, percent, detail


def unchanged(wp):
    """Opening a book saved no place, counted nothing as read and wrote nothing to the library."""
    assert rows(wp, "SELECT count(*) FROM reading_checkpoint") == [(0,)]
    assert rows(wp, "SELECT count(*) FROM confirmed_reading_range") == [(0,)]
    assert not [call for call in sent if call[1] != "/api/Series/v2"], sent


def epub(lengths):
    return contents.book([(f"c{i}.xhtml", f"<h2>Part {i}</h2>" + f"<p>{contents.PROSE}</p>\n" * n) for i, n in enumerate(lengths)])


UNEVEN = [1] * 10 + [60] * 20 + [1] * 10


def check_formats():
    cases = [
        ("files of one length", epub([20] * 40), ".epub", 40, 16, None, 16),
        ("short and long files", epub(UNEVEN), ".epub", 40, 16, None, 16),
        ("a paragraph in a long file", epub(UNEVEN), ".epub", 40, 16, "//html[1]/BODY/APP-ROOT[1]/P[31]", 16),
        ("one file for a hundred pages", epub([200]), ".epub", 100, 41, None, 0),
        ("a comic", (ROOT / "tests/fixtures/contents/bookmarks.cbz").read_bytes(), ".cbz", 4, 2, None, 2),
    ]
    for name, book, kind, pages, read, anchor, expected in cases:
        with library(book, kind, pages, read, anchor) as (wp, opened):
            at, index, percent, _ = agree(wp, opened)
            assert (index, at["revision"], at["estimate"]) == (expected, 0, True), (name, at, index)
            assert bool(at["offset"]) == bool(anchor or name.startswith("one file")), (name, at)
            assert not name.startswith("one file") or percent in (40, 41), (name, percent)
            assert "library" not in at, at
            unchanged(wp)
            print(f"{name}: page {read} of {pages} opens and shows at {percent}%", flush=True)


def check_pdf():
    with library(contents.nested_pdf(100), ".pdf", 100, 41) as (wp, book):
        at, _, percent, detail = agree(wp, book)
        layout = wp.request(f"editions/{detail['book']['editionId']}/pages", session=wp.reader_session)[0]
        assert (at["href"], at["offset"]) == (layout["pages"][40]["href"], layout["pages"][40]["offset"]), at
        assert at["estimate"]
        unchanged(wp)
        print(f"a PDF: page 41 of 100 opens on page 41, at {percent}%", flush=True)


def check_not_opened():
    with library(epub([20] * 4), ".epub", 4, 1) as (wp, _):
        get = lambda path: wp.request(path, session=wp.reader_session)[0]
        name = f"Lantern {UNOPENED}"
        book = until(lambda: next((b for b in get("books")["books"] if b["title"] == name), None))
        assert (book["startedIn"], book["status"]) == ("Kavita", "reading"), book
        assert "estimate" not in book, book
        home = shown(get("home"), book["id"])
        assert home and all(found["startedIn"] == "Kavita" for found in home), home

        def standing(*names):
            replies = dict(home=lambda: shown(get("home"), book["id"]), shelf=lambda: [get(f"books/{book['id']}")],
                           browse=lambda: shown(get("books"), book["id"]),
                           page=lambda: [get(f"books/{book['id']}/detail")["book"]])
            screens = {name: replies[name]() for name in names or replies}
            assert all(screens.values()), screens
            return {(found["progressPercent"], found.get("startedIn"), found.get("estimate"))
                    for screen in screens.values() for found in screen}

        theirs = {(41, "Kavita", None)}
        lists = ("home", "shelf", "browse")
        prepared = lambda: rows(wp, f"SELECT count(*) FROM reading_edition WHERE series_id='{book['id']}'")
        assert standing(*lists) == theirs
        assert prepared() == [(0,)] and not [path for path in downloads if path.endswith(f"={UNOPENED}")], downloads
        downloads.clear()
        for words in ("Lantern", "Mara", "quay"):
            get(f"search?query={words}")
        time.sleep(1)
        assert not downloads and prepared() == [(0,)], downloads
        assert standing(*lists) == theirs
        print("a search downloads and prepares nothing", flush=True)

        assert standing() == theirs, "looking at its page isn't opening it"
        until(lambda: prepared() == [(1,)])
        assert standing() == theirs
        prepare = lambda how: wp.request(f"books/{book['id']}/prepare{how}", method="POST", session=wp.reader_session)[0]
        edition = prepare("?opening=false")["editionId"]
        assert standing() == theirs
        assert prepare("")["editionId"] == edition
        (_, started, estimate), = standing()
        assert (started, estimate) == (None, True)
        print("a book prepared in the background is shown as before, until it is opened", flush=True)
        print("a book never opened here says where it was started", flush=True)


def save(wp, edition, href, offset, revision):
    who = wp.request("me", session=wp.reader_session)[0]["id"]
    condition = {"If-Match": f'"{revision}"'} if revision else {"If-None-Match": "*"}
    return wp.request(f"editions/{edition}/progress", method="PUT", session=wp.reader_session,
                      body=dict(href=href, offset=offset),
                      extra_headers={**condition, "Idempotency-Key": f"library-place-{revision:04}", "WordPerch-Reader": who})[0]


def check_offer():
    with library(epub(UNEVEN), ".epub", 40, 16) as (wp, book):
        _, _, _, detail = agree(wp, book)
        edition, sections = detail["book"]["editionId"], detail["sections"]
        saved = save(wp, edition, sections[12]["href"], 50, 0)
        at, *_ = agree(wp, book)
        assert (at["href"], at["offset"], at["revision"]) == (saved["href"], 50, 1), at
        assert "estimate" not in at and "library" not in at, at

        place.update(read=25, when=LATER)
        at, *_ = agree(wp, book)
        assert (at["href"], at["offset"], at["revision"]) == (saved["href"], 50, 1), "the place saved here stays"
        offer = at["library"]
        assert (offer["name"], offer["href"], offer["offset"]) == ("Kavita", sections[25]["href"], 0), offer
        before = sum(section["length"] for section in sections[:25])
        assert offer["progressPercent"] == before * 100 // sum(section["length"] for section in sections), offer

        place.update(read=12)
        at, *_ = agree(wp, book)
        assert "library" not in at, "the same file isn't offered"

        place.update(read=25)
        save(wp, edition, offer["href"], offer["offset"], 1)
        assert "library" not in agree(wp, book)[0], "taken"
        save(wp, edition, saved["href"], saved["offset"], 2)
        at, *_ = agree(wp, book)
        assert (at["href"], at["offset"], at["revision"]) == (saved["href"], 50, 3), "and undone"

        place.update(when=STARTED)
        with closing(sqlite3.connect(f"{wp.state}/db/wordperch.sqlite3")) as db, db:
            db.execute("UPDATE catalog_progress SET last_read_at=?", (STARTED,))
        assert "library" not in agree(wp, book)[0], "a place saved here since ends the offer"
        print("a newer place in the library is offered, and never replaces the one saved here", flush=True)


def check_loan():
    with library(epub([20] * 4), ".epub", 4, 2, separate_libraries=True) as (wp, book):
        profile, other = wp.join("other")
        place["lender"] = True
        wp.request(f"books/{book}/loans", method="POST", body=dict(borrower=profile["id"]), session=wp.reader_session, status=201)
        edition = wp.request(f"books/{book}/prepare", method="POST", session=other)[0]["editionId"]
        at = wp.request(f"editions/{edition}/progress", session=other, status=(200, 204))[0]
        assert at is None, "a borrower doesn't open at the lender's place"
        assert rows(wp, f"SELECT count(*) FROM catalog_progress WHERE principal_id='{profile['id']}' AND pages_read>0") == [(0,)]
        print("a borrowed book doesn't open at the lender's place", flush=True)


if __name__ == "__main__":
    check_formats()
    check_pdf()
    check_not_opened()
    check_offer()
    check_loan()
