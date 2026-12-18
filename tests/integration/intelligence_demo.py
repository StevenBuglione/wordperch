"""Packaged synthetic server on loopback, and the disposable fixtures other integration checks share.

Every check runs the server WORDPERCH_TEST_SERVER names (#270, M10 slice S7): `rust`, the default, is the `wordperch`
binary at WORDPERCH_RUST_SERVER (default target/release/wordperch), which prepares, migrates and serves the install
itself; `kotlin` is the packaged Kotlin server alone, kept until slice S9 archives it. Until slice S8 removes it, the
Rust server still runs the packaged Kotlin server as its child, so build both first:

    tools/dev/gradlew :services:server:distZip
    tools/dev/rust-gate conformance-build   # or tools/dev/cargo build --release -p wordperch-server
    tools/dev/flutter-reader                # the web reader every server serves"""
import argparse
from base64 import b64decode, b64encode
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import urllib.parse
from contextlib import closing, contextmanager
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from tempfile import TemporaryDirectory
from threading import Thread
import time
from uuid import uuid4
from xml.sax.saxutils import escape
from zipfile import ZipFile, ZipInfo

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kavita_contract import WordPerch
from servers import rust_server, server_kind

ROOT = Path(__file__).resolve().parents[2]


STORY = ("Mara left the old iron key with Jory by the river. "
         "Jory promised Mara he would keep the lantern lit until morning.")


def sample_publication(paragraphs=(STORY,)):
    """Keep a single set of bytes for the lifetime of the disposable Kavita edition."""
    buf = BytesIO()
    with ZipFile(buf, "w") as book:
        book.writestr("mimetype", "application/epub+zip")
        book.writestr("META-INF/container.xml", """<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""")
        book.writestr("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">lantern</dc:identifier>
            <dc:language>en</dc:language><dc:title>The Lantern</dc:title></metadata>
            <manifest><item id="story" href="a.xhtml" media-type="application/xhtml+xml"/></manifest>
            <spine><itemref idref="story"/></spine></package>""")
        body = "".join(f"<p>{escape(text)}</p>" for text in paragraphs)
        book.writestr("a.xhtml", f"""<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter 1</title></head>
            <body>{body}</body></html>""")
    return buf.getvalue()


# The stand-in's Kavita accounts: an API key each, and a username and password Kavita's login trades for that key.
KAVITA_ACCOUNTS = {
    "reader": dict(key="synthetic-reader", username="reader", password="synthetic-reader-password"),
    "other": dict(key="synthetic-other", username="other", password="synthetic-other-password"),
    # A reader whose first catalogue sync never runs, so their library is always listed live (serve.py holds it back).
    "third": dict(key="synthetic-third", username="third", password="synthetic-third-password"),
}
# Administrators' keys, for connecting the library and replacing its source, by the installation each belongs to:
# the stand-in's own, and another installation answering at the same address (a Kavita set up again).
KAVITA_ADMINS = {"synthetic-admin": "synthetic-install-0001", "synthetic-admin-moved": "synthetic-install-0002"}


# A synthetic catalogue for the second account's "Archive" library, big enough to page, sort, search and group:
# series 2 to 41. Only the conformance fixture turns it on; the first reader's "Stories" stays as it is.
WRITERS = [(11, "Ana Ruiz"), (12, "Ben Okafor"), (13, "Élodie Marchand"), (14, "chen wei"), (15, "Dara Novak"),
           (16, "Ivo Petrov"), (17, "Lena Berg"), (18, "Marta Silva")]
GENRES = ["Fantasy", "Mystery", "Science Fiction", "History", "Poetry"]
TITLES = ["Harbour Lights", "Harbour Lights Returns", "the quiet harbour", "Árbol de Luz", "Zebra Crossing", "Amber Road",
          "Night Ferry", "Glass Orchard", "Copper Hill", "Salt and Cedar", "Winter Quay", "Paper Lanterns", "Ölberg",
          "Kite Season", "Distant Bells", "Iron Meadow", "Blue Hour", "Fennel & Fog", "Moth Lantern", "River of Keys",
          "Small Hours", "Tidewater", "Umber", "Velvet Map", "Wren's Atlas", "Yarrow", "Ash Garden", "Bramble Gate",
          "Cinder Tales", "Dune Letters", "Echo Valley", "Fable Street", "Gull Island", "Hollow Pine", "Ivory Coast Line",
          "Juniper", "Kestrel", "Lumen", "Marrow", "North Light"]


# Books the Archive gained lately, for the Inbox's news, as (days ago, hour) in UTC from when the stand-in starts:
# four on one day (one piece of news), two on another, and one too long ago to be news.
RECENT = {30: (2, 9), 31: (2, 10), 32: (2, 11), 33: (2, 12), 34: (9, 8), 35: (9, 14), 36: (40, 9)}


def recent(days, hour):
    return time.strftime("%Y-%m-%dT%H:30:00", time.gmtime((int(time.time()) // 86_400 - days) * 86_400 + hour * 3_600))


def synthetic_catalog():
    """Series 2 to 41: the first eight with several volumes (series 2 lacks volume 3), the rest one book each."""
    series, books = [], {}
    chapter = 1000
    for n, title in enumerate(TITLES):
        sid = n + 2
        volumes = [1, 2, 4, 5] if sid == 2 else list(range(1, 4 + n % 3)) if sid < 10 else [None]
        series.append(dict(id=sid, libraryId=2, name=title, sortName=title, created=f"2026-02-{1 + n % 28:02d}T08:00:00",
                           lastChapterAdded="2026-03-01T00:00:00", lastFolderScanned="2026-03-01T00:00:00",
                           wordCount=40000 * len(volumes), pages=100 * len(volumes)))
        detail = []
        for v, number in enumerate(volumes):
            chapter += 1
            writer = WRITERS[(n + v) % len(WRITERS)]
            read = 100 if chapter % 7 == 0 else 40 if chapter % 5 == 0 else 0
            book = dict(id=chapter, title=f"{title} {number}" if number else title, titleName="" if number else title,
                        minNumber=number or 0, pages=100, pagesRead=read,
                        lastReadingProgressUtc="2026-03-02T10:00:00" if read else None,
                        summary=f"A synthetic story numbered {chapter}." if v == 0 else None,
                        writers=[dict(id=writer[0], name=writer[1])] + ([dict(id=18, name="Marta Silva")] if n % 9 == 4 else []),
                        genres=[dict(title=GENRES[n % len(GENRES)]), dict(title=GENRES[(n + v + 1) % len(GENRES)])],
                        ageRating=0, releaseDate=f"{1990 + n % 30}-06-01T00:00:00", language="en", wordCount=40000 + 2000 * n,
                        files=[dict(extension=".epub")],
                        createdUtc=recent(*RECENT[sid]) if sid in RECENT else f"2026-02-{1 + (n * 3 + v) % 28:02d}T{v:02d}:30:00")
            detail.append((number, book))
        books[sid] = detail
    return series, books


def series_detail(found):
    """Kavita's series detail: numbered books as volumes, a lone book as a loose chapter."""
    volumes = [dict(name=str(number), minNumber=number, chapters=[book]) for number, book in found if number]
    chapters = [book for number, book in found if not number]
    return dict(volumes=volumes, chapters=chapters, specials=[], storylineChapters=[])


CATALOG_SERIES, CATALOG_BOOKS = synthetic_catalog()
# Reading lists: one with books (one of them twice, one the first library's series 1), an empty promoted one.
READING_LISTS = [dict(id=7, title="Summer", itemCount=4, promoted=False), dict(id=8, title="Classics", itemCount=0, promoted=True),
                 dict(id=9, title="awards", itemCount=2, promoted=False)]
READING_ITEMS = {7: [dict(id=71, order=2, seriesId=3, chapterId=1005), dict(id=72, order=1, seriesId=2, chapterId=1001),
                     dict(id=73, order=3, seriesId=1, chapterId=1), dict(id=74, order=4, seriesId=2, chapterId=1001)],
                 9: [dict(id=91, order=1, seriesId=20, chapterId=CATALOG_BOOKS[20][0][1]["id"]),
                     dict(id=92, order=2, seriesId=4, chapterId=CATALOG_BOOKS[4][1][1]["id"])]}


# What the live listing reads, before a reader's first sync: Kavita's writers (one listed twice, one an ISBN slip, one
# padded and lower-case, one with no name), its collections (one with a blank title) and its search.
LIVE_WRITERS = ([dict(id=i, name=n) for i, n in WRITERS] + [dict(id=12, name="Ben Okafor"), dict(id=19, name="9780306406157"),
                dict(id=20, name="  zoë quill "), dict(id=21)])
LIVE_COLLECTIONS = [dict(id=5, title="Sea Stories", itemCount=6), dict(id=6, title="  ", itemCount=1),
                    dict(id=7, title="awards shortlist", itemCount=2), dict(id=8, title="Ölberg and After", itemCount=1)]


def live_writers(sid):
    """A series' writers in Kavita's metadata for the live listing: none for every seventh, a blank one first for
    series 5, else its first book's."""
    if sid % 7 == 0 or sid not in CATALOG_BOOKS:
        return []
    writers = [dict(name=w["name"]) for w in CATALOG_BOOKS[sid][0][1]["writers"]]
    return [dict(name="   ")] + writers if sid == 5 else writers


def live_search(query):
    """Kavita's search over the Archive, and the first library's series too, which the Archive's readers can't see."""
    words = query.lower()
    found = [s for s in [dict(id=1, libraryId=1, name="The Lantern")] + CATALOG_SERIES if words in s["name"].lower()]
    return dict(series=[dict(seriesId=s["id"], libraryId=s["libraryId"], name=s["name"]) for s in found])


def catalog_reply(path, live=False):
    """The Archive's synthetic catalogue, or None for a path it doesn't answer. With `live`, as the reader whose
    library is listed live reads it: each series' metadata names its writers."""
    route, _, query = path.partition("?")
    params = dict(p.partition("=")[::2] for p in query.split("&") if p)
    if route == "/api/Series/v2":
        number, size = int(params.get("PageNumber", 1)), int(params.get("PageSize", 50))
        return CATALOG_SERIES[(number - 1) * size:number * size]
    if route == "/api/Series/series-detail" and int(params.get("seriesId", 0)) in CATALOG_BOOKS:
        return series_detail(CATALOG_BOOKS[int(params["seriesId"])])
    if route == "/api/Series/metadata":
        totals = {2: 6, 3: 3, 4: 0}
        sid = int(params.get("seriesId", 0))
        return dict(summary=None, genres=[], releaseYear=0, writers=live_writers(sid) if live else [],
                    totalCount=totals.get(sid, 0))
    if route == "/api/Metadata/people-by-role" and params.get("role") == "3":
        return LIVE_WRITERS
    if route == "/api/Collection":
        return LIVE_COLLECTIONS
    if route == "/api/Search/search":
        return live_search(urllib.parse.unquote_plus(params.get("queryString", "")))
    if route == "/api/ReadingList/lists":
        return READING_LISTS
    if route == "/api/ReadingList/items":
        return READING_ITEMS.get(int(params.get("readingListId", 0)), [])
    # One series, as a book's access check asks for it.
    sid = route.removeprefix("/api/Series/")
    if sid.isdigit() and int(sid) in CATALOG_BOOKS:
        found = next(s for s in CATALOG_SERIES if s["id"] == int(sid))
        return dict(id=found["id"], libraryId=found["libraryId"], name=found["name"])
    return None


# A synthetic PNG, two pixels by three.
PNG = b64decode("iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAIAAAA2iEnWAAAAFUlEQVQI12P8//8/AwMDEwMDA4ICADkbAwPRhX8nAAAAAElFTkSuQmCC")
MIB = 1024 * 1024
# The covers of some of the Archive's one-book series, by series, for the cover and sign-in wall scenarios: Kavita's
# status, type and bytes. Every other Archive cover is the PNG with its series or book named after it.
ARCHIVE_COVERS = {
    10: (200, "image/jpeg", b"\xff\xd8\xff\xe0 synthetic jpeg"),
    11: (200, "image/gif", b"GIF89a synthetic"),
    12: (200, "image/webp;charset=binary", b"RIFF\x10\x00\x00\x00WEBP synthetic"),
    13: (404, "application/json", b'"No cover"'),
    14: (200, "image/svg+xml", b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
    15: (200, "image/png", PNG + bytes(2 * MIB + 1 - len(PNG))),
    16: (500, "application/json", b'"Kavita failed"'),
    17: (200, "image/png", b""),
    18: (200, "image/png", PNG + bytes(2 * MIB - len(PNG))),
    19: (403, "application/json", b'"Not yours"'),
}


def archive_cover(path):
    """An Archive cover as Kavita answers it: (status, type, bytes)."""
    route, _, query = path.partition("?")
    params = dict(p.partition("=")[::2] for p in query.split("&") if p)
    if route == "/api/Image/chapter-cover":
        return 200, "image/png", PNG + f"chapter {params.get('chapterId')}".encode()
    sid = int(params.get("seriesId", 0) or 0)
    return ARCHIVE_COVERS.get(sid, (200, "image/png", PNG + f"series {sid}".encode()))


def oversized_epub():
    """A well-formed EPUB just over the 32 MiB an EPUB may be, its padding stored so it is built in an instant."""
    out = BytesIO()
    with ZipFile(out, "w") as z:
        z.writestr(ZipInfo("mimetype"), "application/epub+zip")
        z.writestr("META-INF/container.xml", '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
                   '<rootfiles><rootfile full-path="book.opf"/></rootfiles></container>')
        z.writestr("book.opf", '<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest/><spine/></package>')
        z.writestr("padding.bin", bytes(32 * MIB + 1))
    return out.getvalue()


# What downloading chapter 1 gives for each switch of the stand-in (POST /stand-in/download), for the preparation
# scenarios (#266): the repository's text PDF, KEPUB, FB2 and Kindle books, Kavita's refusals, an empty answer and a
# file over the EPUB limit.
DOWNLOADS = {
    "epub": None,
    "pdf": lambda: (200, "application/pdf", (ROOT / "tests/fixtures/pdf/text.pdf").read_bytes()),
    "missing": lambda: (404, "application/json", b'"Chapter not found"'),
    "denied": lambda: (403, "application/json", b'"Download is not allowed"'),
    "empty": lambda: (200, "application/epub+zip", b""),
    "oversized": lambda: (200, "application/epub+zip", oversized_epub()),
    "kepub": lambda: (200, "application/epub+zip", (ROOT / "tests/fixtures/ebooks/orchard.kepub.epub").read_bytes()),
    "fb2": lambda: (200, "application/xml", (ROOT / "tests/fixtures/ebooks/lighthouse.fb2").read_bytes()),
    "fb2zip": lambda: (200, "application/zip", (ROOT / "tests/fixtures/ebooks/lighthouse.fb2.zip").read_bytes()),
    "kindle": lambda: (200, "application/octet-stream", (ROOT / "tests/fixtures/ebooks/locked.azw3").read_bytes()),
    "plain-kindle": lambda: (200, "application/octet-stream", (ROOT / "tests/fixtures/ebooks/plain.azw3").read_bytes()),
    "cbz": lambda: (200, "application/zip", (ROOT / "tests/fixtures/comics/sky-harbor-1.cbz").read_bytes()),
    "cb7": lambda: (200, "application/x-7z-compressed", (ROOT / "tests/fixtures/comics/sky-harbor-2.cb7").read_bytes()),
    "cbr": lambda: (200, "application/vnd.rar", (ROOT / "tests/fixtures/comics/lantern-alley-1.cbr").read_bytes()),
    "damaged-comic": lambda: (200, "application/vnd.rar",
                              (ROOT / "tests/fixtures/formats/corpus/comics/truncated.cbr").read_bytes()),
}


class Books(BaseHTTPRequestHandler):
    # Keep connections alive across the authorization, markup and cover reads
    # that arrive together on return from a citation. Every reply has a length.
    protocol_version = "HTTP/1.1"
    # Headers and body are written apart; with Nagle's algorithm on, each reply could wait ~40 ms for the server's
    # delayed ACK, a delay no real library has (the same fix as the Gradle stand-ins').
    disable_nagle_algorithm = True

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.path == "/stand-in/down":
            return self.switch_down(body)
        if self.path == "/stand-in/download":
            return self.switch_download(body)
        if self.path == "/api/Account/login":
            return self.login(body)
        if self.path == "/api/ReadingList/create" and not getattr(self.server, "down", False):
            return self.created_list(body)
        self.do_GET()

    def created_list(self, body):
        """Kavita's new reading list, numbered after the stand-in's own; the stand-in's lists stay as they are."""
        title = json.loads(body).get("title", "")
        payload = json.dumps(dict(id=10, title=title, itemCount=0, promoted=False)).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def switch_down(self, body):
        """For a test: while down, every Kavita API call is answered 503, as a library that is briefly away."""
        self.server.down = body.strip() == b"true"
        self.send_response(204)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def switch_download(self, body):
        """For a test: what downloading chapter 1 gives until the next switch (DOWNLOADS); empty for the book."""
        mode = body.strip().decode() or "epub"
        if mode not in DOWNLOADS:
            self.send_response(400)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.server.download = mode
        self.send_response(204)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def chapter_download(self):
        """Chapter 1's file as the switch has it: (status, type, bytes)."""
        mode = getattr(self.server, "download", "epub")
        if mode == "epub":
            return 200, "application/epub+zip", self.server.epub
        return DOWNLOADS[mode]()

    def unavailable(self):
        payload = b'"Kavita is restarting"'
        self.send_response(503)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def login(self, body):
        """Kavita's password sign-in: the account's API key for its username and password, or 401."""
        try:
            request = json.loads(body)
        except ValueError:
            request = {}
        account = next((a for a in KAVITA_ACCOUNTS.values() if isinstance(request, dict)
                        and request.get("username") == a["username"] and request.get("password") == a["password"]), None)
        if account is None:
            payload, status = b'"Your account is not found or the password is wrong"', 401
        else:
            payload, status = json.dumps(dict(username=account["username"], apiKey=account["key"],
                                              token="synthetic-session")).encode(), 200
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if getattr(self.server, "down", False) and self.path.startswith("/api/"):
            return self.unavailable()
        body = []
        other = self.headers.get("x-api-key") == "synthetic-other"
        third = self.headers.get("x-api-key") == "synthetic-third"
        archive = (other or third) and getattr(self.server, "separate_libraries", False)
        if getattr(self.server, "separate_libraries", False) and self.path.startswith("/api/Image/"):
            status, kind, image = archive_cover(self.path) if archive and getattr(self.server, "catalog", False) \
                else (200, "image/png", PNG)
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(image)))
            self.end_headers()
            self.wfile.write(image)
            return
        installation = KAVITA_ADMINS.get(self.headers.get("x-api-key"))
        if installation and self.path == "/api/Account":
            body = dict(id=3, username="admin", kavitaVersion="v0.9.1.4", createdUtc="2026-01-01T00:00:00",
                        roles=["Admin", "Download"])
        elif installation and self.path == "/api/Server/server-info-slim":
            body = dict(installId=installation)
        elif self.path == "/api/Account" and third:
            body = dict(id=4, username="third", kavitaVersion="0.9.1.4", createdUtc="2026-01-01T00:00:00Z", roles=["Download"])
        elif self.path == "/api/Account":
            body = dict(id=2 if other else 1, username="other" if other else "reader",
                        kavitaVersion="0.9.1.4", createdUtc="2026-01-01T00:00:00Z", roles=["Download"])
        elif archive and getattr(self.server, "catalog", False) and catalog_reply(self.path, third) is not None:
            body = catalog_reply(self.path, third)
        elif self.path == "/api/Library/libraries":
            body = [dict(id=2, name="Archive")] if archive else [dict(id=1, name="Stories")]
        elif self.path.startswith("/api/Series/v2?"):
            body = [] if archive else [dict(id=1, libraryId=1, name="The Lantern")]
        elif self.path == "/api/Series/1":
            body = dict(id=1, libraryId=1, name="The Lantern")
        elif self.path == "/api/Series/volumes?seriesId=1" and getattr(self.server, "epub", None):
            body = [dict(chapters=[dict(id=1, titleName="The Lantern")])]
        if self.path == "/api/Download/chapter?chapterId=1" and getattr(self.server, "epub", None):
            status, kind, payload = self.chapter_download()
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            return
        payload = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        if installation and self.path.startswith("/api/Series/v2?"):
            self.send_header("Pagination", json.dumps(dict(currentPage=1, totalPages=1, totalItems=len(body))))
        elif third and archive and getattr(self.server, "catalog", False) and self.path.startswith("/api/Series/v2?"):
            # The live listing's newest series, with Kavita's count of them.
            size = int(dict(p.partition("=")[::2] for p in self.path.partition("?")[2].split("&")).get("PageSize", 50))
            self.send_header("Pagination", json.dumps(dict(currentPage=1, totalPages=-(-len(CATALOG_SERIES) // size),
                                                           totalItems=len(CATALOG_SERIES))))
        self.end_headers()
        self.wfile.write(payload)


class ComparisonBooks(Books):
    """A second pair of endpoints on the disposable loopback fixture. No real provider or account."""
    pins = {"Atlas": "a" * 64, "Birch": "b" * 64}
    answers = {"Atlas": "Mara left the iron key with Jory.",
               "Birch": "Jory promised to keep the lantern lit until morning."}

    def send_json(self, body):
        payload = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path == "/api/tags":
            return self.send_json(dict(models=[dict(name=name, digest=pin) for name, pin in self.pins.items()]))
        super().do_GET()

    def do_POST(self):
        if self.path != "/api/chat":
            return super().do_POST()
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        model = request["model"]
        self.server.inferences.append((model, json.dumps(request["messages"])))
        content = json.dumps(dict(items=[dict(component="Recap", source=0, point=self.answers[model])]))
        self.send_json(dict(model=model, done=True, done_reason="stop", message=dict(role="assistant", content=content)))


def check_study_handoff(browser, wp, reader, book, output):
    """Start a round elsewhere. Reopening a saved recap or resuming the round must never infer."""
    path = f"books/{book}/intelligence/"
    plan, _ = wp.request(path + "prepare", body=dict(mode="quiz", choice="source", operationId=str(uuid4())), session=reader)
    run = {k: plan[k] for k in ("operationId", "preparationId")}
    stream, _ = wp.request(path + "run", body=run, session=reader, binary=True)
    started = json.loads(stream.splitlines()[-1])
    assert started["session"] and len(started["questions"]) == 1
    _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    assert peer != reader
    home = wp.request("home", session=peer)[0]
    assert home["featured"]["id"] == book and home["featured"].get("progressPercent", 0) == 0
    note = next(n for n in home["notes"] if n["body"].endswith("\n\n#recap"))
    title = note["body"].removesuffix("\n\n#recap")
    assert title in ComparisonBooks.answers.values()
    context = browser.new_context(service_workers="block", viewport=dict(width=1194, height=834))
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = peer.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(9500)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        calls, errors = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: calls.append(r.url.split("/")[-1]) if "/intelligence/" in r.url else None)

        def capture(name):
            page.wait_for_timeout(650)
            page.screenshot(path=output / f"handoff-{name}.png")

        url = wp.origin + "/reader/#/"
        resume = page.get_by_role("button", name="Resume quiz")
        page.goto(url)
        resume.wait_for()
        capture("home")
        page.get_by_role("button", name="Saved recap", exact=True).click(force=True)
        page.get_by_role("heading", name=title, exact=True).wait_for()
        page.get_by_role("button", name="Read passage").wait_for()
        capture("recap")
        assert not calls
        page.get_by_role("tab", name="Home", exact=True).click(force=True)
        resume.wait_for()
        page.wait_for_timeout(650)
        # Read the no-store bodies before Compose consumes the stream.
        replies = {}
        def observe(route):
            response = route.fetch(max_redirects=0)
            assert "no-store" in response.headers.get("cache-control", "")
            replies[route.request.url.split("/")[-1]] = json.loads(response.body().splitlines()[-1])
            route.fulfill(response=response)
        page.route("**/intelligence/prepare", observe, times=1)
        page.route("**/intelligence/run", observe, times=1)
        with page.expect_response("**/intelligence/prepare") as offer, page.expect_response("**/intelligence/run") as result:
            resume.click(force=True)
        assert result.value.ok and offer.value.request.post_data_json["resumeOnly"]
        assert replies["prepare"]["destination"] == "source"
        current = replies["run"]
        assert current["cached"] and current["session"] == started["session"] and current["questions"] == started["questions"]
        capture("quiz")
        page.set_viewport_size(dict(width=402, height=874))
        capture("quiz-phone")
        # Another device finishes after this reader has already seen the shortcut.
        page.keyboard.press("Escape")
        page.wait_for_url(url)
        resume.wait_for()
        capture("home-phone")
        bounds = resume.bounding_box()
        assert bounds and bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= 402, bounds
        wp.request(f"books/{book}/study", body=dict(mode="grade", session=started["session"],
                   picks=started["questions"][0]["correct"]), session=reader, binary=True)
        with page.expect_response("**/intelligence/prepare") as stale:
            resume.click(force=True)
        assert stale.value.status == 409
        page.get_by_text("This quiz is no longer available. No new round was started.").wait_for()
        capture("stale")
        page.get_by_role("button", name="Done", exact=True).click(force=True)
        page.wait_for_url(url)
        page.wait_for_timeout(900)
        assert resume.count() == 0
        assert calls == ["prepare", "run", "prepare"], calls
        assert not errors, errors
    finally:
        context.close()
    print("Study handoff passed • saved recap, same quiz, stale resume rejected")


def synthetic_reviews(file):
    """Fictional paired results for two pinned fixture revisions. Never use as a real benchmark."""
    answerable = ("handoff short emoji accent dialogue negative quantity unit reason time spanish french "
                  "correction repeated metaphor boundary promise").split()
    skipped = "permission speaker motive cause missing-chapter destination ambiguous".split()
    runs = []
    for name, pin in ComparisonBooks.pins.items():
        model_id = "local:" + sha256(f"{name}@{pin}".encode()).hexdigest()[:32]
        fast = name == "Atlas"
        cases = [dict(id=case, outcome="incomplete" if fast and case == "short" else "useful",
                      coldMs=1400 if fast else 1600, warmMs=580 if fast else 880) for case in answerable]
        cases += [dict(id=case, outcome="abstain") for case in skipped]
        runs.append(dict(modelId=model_id, safetyFailures=0, cases=cases))
    file.write_text(json.dumps(dict(task="explain", pack="explain-v1", cohort="a" * 64, runs=runs)))
    return str(file)


def check_guide(page, wp, reader, output, books):
    page.goto(wp.origin + "/reader/#/settings/intelligence")
    page.get_by_role("button", name="By feature").click(force=True)
    page.get_by_role("button", name="Explain").click(force=True)
    page.get_by_role("tab", name="Quality").click(force=True)
    use = page.get_by_role("button", name="Use Birch", exact=True)
    use.wait_for()
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "guide-quality.png"))
    with page.expect_response(lambda r: r.request.method == "PATCH" and r.url.endswith("/me/intelligence")) as saved:
        use.click(force=True)
    assert saved.value.ok
    page.get_by_role("button", name="Explain Birch").wait_for()
    prefs, _ = wp.request("me/intelligence", session=reader)
    birch = next(item["id"] for item in prefs["models"] if item["label"] == "Birch")
    assert prefs["settings"]["tasks"] == {"explain": birch}
    assert prefs["settings"].get("defaultModel", "auto") == "auto"
    assert not books.inferences
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "guide-pinned.png"))


def check_comparison(wp, reader, output, book, state, books):
    from playwright.sync_api import sync_playwright
    output.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        [(owner,)] = db.execute("SELECT id FROM library_reader").fetchall()
        for model, pin in ComparisonBooks.pins.items():
            db.execute("INSERT INTO local_provider_grant(principal_id,profile,granted_at) VALUES(?,?,?)",
                       (owner, model + "@" + pin, int(time.time())))
    models, _ = wp.request("me/intelligence", session=reader)
    assert len(models["models"]) == 2
    assert sorted((r["useful"], r["warmP95Ms"]) for r in models["reviews"]) == [(16, 580), (17, 880)]
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        context = browser.new_context(service_workers="block", viewport=dict(width=1440, height=900))
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, operations = [], []
        page.on("pageerror", lambda error: errors.append(error.name))
        page.on("request", lambda req: operations.append(req.post_data_json)
                if req.url.endswith("/intelligence/run") else None)
        page.set_default_timeout(12000)

        check_guide(page, wp, reader, output, books)

        def shot(label):
            page.wait_for_timeout(900)
            page.screenshot(path=str(output / ("comparison-" + label + ".png")))

        with page.expect_response(lambda r: r.url.endswith("/intelligence/prepare")) as prep, \
                page.expect_response(lambda r: r.url.endswith("/intelligence/run")) as first:
            page.goto(f"{wp.origin}/reader/#/ask/{book}/Recap")
            # A recap starts with its setup (#61): nothing is prepared until Recap.
            page.get_by_role("button", name="Recap", exact=True).click(force=True)
        assert first.value.ok and prep.value.json()["comparisonAllowed"]
        shot("first")
        assert len(books.inferences) == 1
        page.mouse.click(400, 330)
        shot("approval")
        assert len(books.inferences) == 1
        with page.expect_response(lambda r: r.url.endswith("/intelligence/prepare")) as second, \
                page.expect_response(lambda r: r.url.endswith("/intelligence/run")) as answer:
            page.keyboard.press("Enter")
        assert answer.value.ok and second.value.json()["compareTo"] == prep.value.json()["operationId"]
        assert second.value.json()["model"] == "Birch"
        attempt = second.value.request.post_data_json
        assert all(set(op) == {"operationId", "preparationId"} for op in operations)
        for profile, width, height in [("web", 1440, 900), ("phone", 402, 874), ("phone-landscape", 874, 402),
                                       ("tablet", 1194, 834), ("wide", 1920, 1080)]:
            page.set_viewport_size(dict(width=width, height=height))
            shot(profile)
            if profile == "phone":
                with page.expect_response(lambda r: r.url.endswith("/intelligence/save")) as saved:
                    page.mouse.click(216, 455)
                assert saved.value.ok
                body = saved.value.request.post_data_json
                assert body["operationId"] == second.value.json()["operationId"]
                assert set(body) == {"operationId", "block", "format"} and body["format"] == "note"
                shot("saved")
                page.mouse.click(54, 147)
                shot("switched")
                with page.expect_response(lambda r: r.url.endswith("/intelligence/save")) as earlier:
                    page.mouse.click(216, 430)
                assert earlier.value.ok
                assert earlier.value.request.post_data_json["operationId"] == prep.value.json()["operationId"]
                assert earlier.value.json()["noteId"] != saved.value.json()["noteId"]
                restores = []
                page.on("response", lambda response: restores.append((response.status, response.request.post_data_json))
                        if response.url.endswith("/intelligence/restore") else None)
                with page.expect_response(f"{wp.origin}/api/v2/books/{book}/prepare") as edition:
                    page.mouse.click(84, 408)
                assert edition.value.ok
                shot("chapter")
                page.go_back()
                shot("resumed")
                assert restores == [(200, op) for op in operations]
        page.keyboard.press("Escape")
        shot("returned")
        assert not errors and len(operations) == 2
        assert [model for model, _ in books.inferences] == ["Atlas", "Birch"]
        assert books.inferences[0][1] == books.inferences[1][1]
        assert ComparisonBooks.answers["Atlas"] not in books.inferences[1][1]
        receipts, _ = wp.request("me/intelligence/usage", session=reader)
        assert len(receipts) == 2 and all(r["state"] == "completed" for r in receipts)
        check_study_handoff(browser, wp, reader, book, output)
        assert len(books.inferences) == 2 and wp.request("me/intelligence/usage", session=reader)[0] == receipts
        browser.close()
    print("Comparison passed • explicit approval, identical inputs, separate receipts and notes, resize, Escape, no replay")
    return attempt


def check_comparison_rollback(wp, reader, book, state, books, previous):
    """After restart both local models remain granted. Only comparison has been switched off."""
    path = f"books/{book}/intelligence/prepare"
    settings, _ = wp.request("me/intelligence", session=reader)
    assert len(settings["models"]) == 2 and not settings.get("reviews")
    assert settings["settings"]["tasks"] == {"explain": next(
        item["id"] for item in settings["models"] if item["label"] == "Birch")}
    primary, _ = wp.request(path, body=dict(mode="recap", operationId=str(uuid4())), session=reader)
    assert primary["model"] == "Atlas" and not primary.get("comparisonAllowed")
    wp.request(path, body=previous, session=reader, status=409)
    wp.request(path, body=dict(previous, operationId=str(uuid4()), compareTo=primary["operationId"]),
               session=reader, status=409)
    receipts, _ = wp.request("me/intelligence/usage", session=reader)
    assert len(receipts) == 2 and len(books.inferences) == 2
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db:
        notes = db.execute("SELECT quote,body FROM reader_note WHERE book_id=? AND body LIKE '%#recap'", (book,)).fetchall()
        assert len(notes) == 2 and len({note[0] for note in notes}) == 1
        assert {note[1] for note in notes} == {answer + "\n\n#recap" for answer in ComparisonBooks.answers.values()}
    print("Comparison rollback passed • previous and new attempts rejected, two notes and receipts preserved")


def binary(tmp, project, name, root=ROOT):
    path = max((root / project / "build/distributions").glob(name + "*.zip"), key=lambda p: p.stat().st_mtime)
    folder = tmp / project
    with ZipFile(path) as archive:
        archive.extractall(folder)
    executable = next(folder.glob("*/bin/" + name))
    # The device-side connector was retired (#260). A server distribution never carries its account code.
    root = executable.parents[1]
    for jar in (root / "lib").glob("*.jar"):
        with ZipFile(jar) as archive:
            assert not any(entry.startswith("wordperch/connector/") for entry in archive.namelist()), \
                "Connector code in server distribution"
    executable.chmod(0o700)
    return str(executable)


def stop(process):
    process.terminate()
    try:
        process.wait(10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def synthetic_reading(state, *, open_book=None, in_context=False, text=STORY, note_text=None, prepare_only=False):
    """Seed only this test's new, single-reader database with one confirmed passage."""
    book, edition = str(uuid4()), str(uuid4())
    start, chapter = 0, text
    quote = text
    body = note_text or "Who agreed to keep the lantern lit?\n\nJory promised to keep it lit until morning.\n\n#flashcard"
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(reader, source)] = db.execute("SELECT id,connection_id FROM library_reader").fetchall()
        db.execute("INSERT INTO library_series(id) VALUES(?)", (book,))
        db.execute("INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at) VALUES(?,?,?,'1','origin',0)",
                   (book, book, source))
        if open_book is not None:
            db.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
                         VALUES(?,1,1,'The Lantern','lantern','2026-01-01','2026-01-01',1,1)""", (source,))
            db.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,added_at)
                         VALUES(?,'1','1',?,?,1,'The Lantern','lantern','2026-01-01')""", (source,book,book))
            db.commit()
            edition = open_book(book)["editionId"]
            if prepare_only:
                return book
            [(href, chapter)] = db.execute("SELECT href, text FROM reading_resource WHERE edition_id=?", (edition,)).fetchall()
            assert href == "a.xhtml"
            if in_context:
                assert chapter.count(text) == 1
                start = chapter.index(text)
                assert start > 0 and start + len(text) < len(chapter)
            else:
                assert chapter == text
        else:
            db.execute("INSERT INTO reading_edition VALUES(?,?,'source','text-v1')", (edition, book))
            db.execute("INSERT INTO reading_resource VALUES(?,'a.xhtml',?,'hash')", (edition, text))
            db.execute("INSERT INTO reading_block VALUES(?,'b','a.xhtml',0,0,?,'hash')", (edition, len(text)))
        db.execute("INSERT INTO confirmed_reading_range VALUES(?,?,'a.xhtml',0,?)", (reader, edition, len(chapter)))
        db.execute("""INSERT INTO reader_note(id, principal_id, book_id, edition_id, href,
            start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES(?,?,?,?,'a.xhtml',?,?,?,?,1,1,1)""",
                   (str(uuid4()), reader, book, edition, start, start + len(quote), quote, body))
    return book


def abandon_jobs(state, book):
    """Seed a crash snapshot after stopping the disposable server. No provider is installed at restart."""
    owner, batch, study, chapter = (str(uuid4()) for _ in range(4))
    now = int(time.time())
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(source, edition)] = db.execute("""SELECT b.connection_id,e.id FROM library_copy b
            JOIN reading_edition e ON e.series_id=b.work_id WHERE b.work_id=?""", (book,)).fetchall()
        db.execute("""INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
            VALUES(?,?,987654,'Offline fixture',X'00',1)""", (owner, source))
        db.execute("""INSERT INTO study_prompt_job(id,principal_id,owner_session,edition_id,href,profile,operation,
            state,expires_at,lease_until,fence,created_at,scheduled_at)
            VALUES(?,?,zeroblob(32),?,'a.xhtml','removed','study','running',?,?,'old-study',?,?)""",
            (study, owner, edition, now + 900, now - 1, now - 1500, now - 1400))
        db.execute("""INSERT INTO metadata_batch(id,principal_id,operation_id,request_hash,recipe,language,
            visibility,provider_profile,created_at) VALUES(?,?,'test','fixture','chapter_summary','en',
            'private','removed',?)""", (batch, owner, now - 1500))
        db.execute("""INSERT INTO metadata_job(id,batch_id,principal_id,series_id,edition_id,recipe,language,
            visibility,provider_profile,state,fence,lease_until,created_at,updated_at)
            VALUES(?,?,?,?,?,'chapter_summary','en','private','removed','running','old-chapter',?,?,?)""",
            (chapter, batch, owner, book, edition, now - 1, now - 1500, now - 1400))
        db.executemany("""INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at,
            finished_at) VALUES(?,?,?,?,'removed','local',?,?,?)""", [
            (owner, study, book, "study_prompt", "started", now - 1400, None),
            (owner, chapter, book, "chapter_summary", "started", now - 1400, None),
            (owner, str(uuid4()), book, "explain", "completed", now - 1500, now - 1498),
        ])
    return owner


def check_source_study(wp, reader, book):
    """Disabling a provider must leave saved evidence and study without a model usable."""
    path = f"books/{book}/intelligence/"
    before = wp.request("me/intelligence/usage", session=reader)[0]
    for mode in ("recap", "quiz"):
        plan, _ = wp.request(path + "prepare", body={"mode": mode, "operationId": str(uuid4())}, session=reader)
        assert plan["task"] == mode and plan["destination"] == "source"
        run = {key: plan[key] for key in ("operationId", "preparationId")}
        stream, headers = wp.request(path + "run", body=run, session=reader, binary=True)
        assert "no-store" in headers["cache-control"]
        answer = json.loads(stream.splitlines()[-1])
        assert answer["mode"] == mode and answer["sources"]
        for source in answer["sources"]:
            assert source["href"] == "a.xhtml"
            assert 0 <= source["start"] < source["end"] <= len(STORY)
            assert STORY[source["start"]:source["end"]] == source["quote"]
        parts = answer["questions" if mode == "quiz" else "blocks"]
        assert parts and all(not part.get("ai") for part in parts)
        for part in parts:
            refs = [part["source"]] if mode == "quiz" else part["sources"]
            assert refs and all(0 <= ref < len(answer["sources"]) for ref in refs)
    assert wp.request("me/intelligence/usage", session=reader)[0] == before
    print("Rollback passed • source-only recap and quiz, exact passage references, no new usage entries")


def check_abandoned_jobs(state, owner):
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db:
        for _ in range(50):
            rows = db.execute("""SELECT task,state,model,finished_at IS NOT NULL FROM ai_operation
                WHERE principal_id=? ORDER BY task""", (owner,)).fetchall()
            if all(row[-1] for row in rows):
                break
            time.sleep(.1)
        assert rows == [("chapter_summary", "unknown", "removed", 1), ("explain", "completed", "removed", 1),
                        ("study_prompt", "unknown", "removed", 1)]
        for table, status in [("study_prompt_job", "failed"), ("metadata_job", "blocked")]:
            assert db.execute(f"SELECT state,reason,fence FROM {table} WHERE principal_id=?", (owner,)).fetchall() == [
                (status, "provider_outcome_unknown", None)]
        assert db.execute("SELECT count(*) FROM enrichment_field_revision WHERE owner_principal_id=?", (owner,)).fetchone() == (0,)
    print("Restart passed • removed model, two abandoned claims, no replay, completed receipt preserved")


def reveal_card(wp, tab, selected):
    tab.set_viewport_size(dict(width=402, height=874))
    # Simulate two different filtered decks. The note, revision and schedule come from SQLite.
    def select_card(route):
        response = route.fetch()
        data = response.json()
        data["notes"] = [n for n in data["notes"] if n["review"]["id"] == selected["review"]["id"]]
        assert len(data["notes"]) == 1
        route.fulfill(response=response, json=data)
    tab.route("**/api/v2/notebook", select_card)
    with tab.expect_response(lambda r: r.url.endswith("/api/v2/notebook")):
        tab.goto(wp.origin + "/reader/#/notebook")
    tab.wait_for_timeout(1000)
    tab.mouse.click(228, 43)
    tab.wait_for_timeout(550)
    tab.mouse.click(200, 827)
    tab.wait_for_timeout(550)


def check_tabs(wp, reader, context, state, errors, *, web_locks):
    """Race two independent Wasm instances over real storage and the real review endpoint."""
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        [row] = db.execute("""SELECT principal_id, book_id, edition_id, href, start_offset, end_offset, quote
                              FROM reader_note ORDER BY created_at LIMIT 1""").fetchall()
        for index in range(2):
            db.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,
                quote,body,chapter,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,1,2,2)""",
                       (str(uuid4()), *row, f"Which river {index if web_locks else index + 2}?\n\nThe river by the key.\n\n#flashcard"))
    owner = row[0]
    notes = wp.request("notebook", session=reader)[0]["notes"]
    due = [n for n in notes if n["review"]["due"]]
    assert len(due) == 2
    target = "**/api/v2/notebook/review"
    aborted = []
    def unavailable(route):
        aborted.append(route.request.post_data_json)
        route.abort()
    context.route(target, unavailable)
    views = []
    for selected in due:
        tab = context.new_page()
        tab.set_default_timeout(15000)
        views.append(tab)
        tab.on("pageerror", lambda error: errors.append(error.name))
        tab.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        if not web_locks:
            tab.add_init_script("""Object.defineProperty(navigator, 'locks', {value: undefined});
                const transact = IDBDatabase.prototype.transaction;
                window.writes = 0;
                IDBDatabase.prototype.transaction = function(store, mode, ...args) {
                    if (this.name === 'wordperch.offline.lock' && mode === 'readwrite') window.writes++;
                    return transact.call(this, store, mode, ...args);
                };""")
        reveal_card(wp, tab, selected)
    a, b = views
    # Synchronize both writers to start with an empty queue, then release them together.
    if web_locks:
        a.evaluate("""() => new Promise(ready => { navigator.locks.request('wordperch.offline', () =>
            new Promise(release => { window.unlock = release; ready(); })); })""")
    else:
        # Hold a real transaction until both browser instances have asked for a turn.
        a.evaluate("""() => new Promise((ready, reject) => {
            const request = indexedDB.open('wordperch.offline.lock', 1);
            request.onupgradeneeded = () => request.result.createObjectStore('lock');
            request.onerror = reject;
            request.onsuccess = () => {
                const db = request.result;
                const tx = db.transaction('lock', 'readwrite');
                const store = tx.objectStore('lock');
                const deadline = performance.now() + 6000;
                window.unlock = () => { window.released = true; };
                const hold = () => {
                    if (!window.released && performance.now() < deadline) store.get('hold').onsuccess = hold;
                };
                tx.oncomplete = () => db.close();
                hold();
                ready();
            };
        })""")
        for tab in views:
            tab.evaluate("window.writes = 0")
    a.mouse.click(301, 827)
    b.mouse.click(92, 827)
    if web_locks:
        a.wait_for_function("""async () => (await navigator.locks.query()).pending.filter(
            lock => lock.name === 'wordperch.offline').length >= 2""")
    else:
        for tab in views:
            tab.wait_for_function("window.writes > 0", timeout=2600)
            assert not tab.evaluate("Object.keys(localStorage).some(k => k.startsWith('wordperch.cards.waiting.'))")
    # An exclusive lock need not make another renderer's localStorage writes visible yet.
    # Force both tabs to see an older sequence once, while the real transaction is held.
    for tab in views:
        tab.evaluate("""() => {
            const marker = 'wordperch.offline.sequence';
            if (!(Number(localStorage.getItem(marker)) > 0)) throw Error('Missing queue sequence');
            const read = Storage.prototype.getItem;
            const write = Storage.prototype.setItem;
            window.sequenceReads = 0;
            window.staleWrite = false;
            Storage.prototype.getItem = function(key) {
                if (key === marker && ++window.sequenceReads === 1) return '0';
                return read.call(this, key);
            };
            Storage.prototype.setItem = function(key, value) {
                if (key.startsWith('wordperch.cards.waiting.') && window.sequenceReads < 2)
                    window.staleWrite = true;
                return write.call(this, key, value);
            };
        }""")
    a.evaluate("() => window.unlock()")
    key = "wordperch.cards.waiting." + wp.origin + ".reader." + owner
    for tab in views:
        tab.wait_for_function("""key => JSON.parse(localStorage.getItem(key) || '[]').length === 2""", arg=key, polling=50)
        assert tab.evaluate("window.sequenceReads >= 2 && !window.staleWrite")
    operations = a.evaluate("key => JSON.parse(localStorage.getItem(key))", key)
    assert {x["reviewId"]: x["recalled"] for x in operations} == {due[0]["review"]["id"]: True, due[1]["review"]["id"]: False}
    assert all(set(x) == {"reviewId", "revision", "operationId", "recalled"} for x in operations)
    assert len({x["operationId"] for x in operations}) == 2
    a.wait_for_timeout(900)
    assert aborted
    assert all(n["review"]["due"] for n in wp.request("notebook", session=reader)[0]["notes"]
               if n["review"]["id"] in {op["reviewId"] for op in operations})
    for op in operations:
        wp.request("notebook/review", body=op, session=reader, status=403,
                   extra_headers={"X-WordPerch-Reader": "another-reader"})
    a.close()
    # Keep the same origin and storage. Switch the actual session cookie while both
    # grades are still pending, and restore service under the other reader first.
    notebook = b.url
    b.goto(wp.origin + "/api/v2/setup/status")
    b.unroute("**/api/v2/notebook")
    _, second = wp.request("auth/kavita", body={"key": "synthetic-other"})
    assert second != reader and wp.request("notebook", session=second)[0]["notes"] == []
    def switch(session):
        name, value = session.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    context.unroute(target, unavailable)
    sent = []
    b.on("response", lambda r: sent.append(r.request) if r.url.endswith("/notebook/review") else None)
    switch(second)
    with b.expect_response("**/api/v2/notebook") as other:
        b.goto(notebook)
    assert other.value.json()["notes"] == []
    b.wait_for_timeout(1600)
    assert not sent and b.evaluate("key => JSON.parse(localStorage.getItem(key))", key) == operations
    b.goto(wp.origin + "/api/v2/setup/status")
    switch(reader)
    b.goto(notebook)
    b.wait_for_function("key => !localStorage.getItem(key)", arg=key)
    assert [request.post_data_json for request in sent] == operations
    assert all(request.headers["x-wordperch-reader"] == owner for request in sent)
    current = {n["review"]["id"]: n["review"] for n in wp.request("notebook", session=reader)[0]["notes"]}
    for op in operations:
        item = current[op["reviewId"]]
        assert item["revision"] == 1 and item["streak"] == int(op["recalled"]) and not item["due"]
    b.close()
    print("Two Wasm tabs passed •", "Web Locks" if web_locks else "IndexedDB",
          "• concurrent offline grades, account switch, owner return, two acknowledged revisions")


def check_edits(wp, reader, context, book, errors, output):
    """Race a phone draft with two edits and confirm only the visible revision can be replaced."""
    original = wp.request("notebook", session=reader)[0]["notes"][0]
    note = original["id"]
    endpoint = "notes/" + note
    mine = "I think the key is a sign of trust."

    def elsewhere(body, revision):
        changed, _ = wp.request(endpoint, method="PATCH", session=reader, body=dict(body=body, expectedRevision=revision))
        assert changed["revision"] == revision + 1 and changed["body"] == body

    elsewhere("Mara leaves an iron key by the river.", original["revision"])
    initial = original["revision"] + 1
    page = context.new_page()
    page.on("pageerror", lambda error: errors.append(error.name))
    page.set_default_timeout(12000)
    page.set_viewport_size(dict(width=402, height=874))

    def capture(name):
        page.wait_for_timeout(600)
        page.screenshot(path=str(output / ("edit-" + name + ".png")))

    with page.expect_response("**/api/v2/notebook") as seen:
        page.goto(wp.origin + "/reader/#/notebook")
    assert seen.value.json()["notes"][0]["id"] == note
    page.wait_for_timeout(1100)
    page.mouse.click(160, 272)
    page.wait_for_timeout(600)
    page.mouse.click(357, 33)
    page.wait_for_timeout(700)
    page.keyboard.press("Home")
    page.keyboard.press("Shift+End")
    page.wait_for_timeout(200)
    page.keyboard.type(mine, delay=55)
    page.wait_for_timeout(300)

    # Chromium can evict a failed PATCH body as the Wasm client refreshes.
    # Forward the real loopback response unchanged and inspect it before delivery.
    edits = []

    def forward_edit(route):
        response = route.fetch(max_redirects=0)
        edits.append(response.json())
        route.fulfill(response=response)

    page.route(wp.origin + "/api/v2/" + endpoint, forward_edit)

    def save(y, revision, status):
        before = len(edits)
        with page.expect_response("**/api/v2/" + endpoint) as change:
            page.mouse.click(110, y)
        assert len(edits) == before + 1
        assert change.value.status == status
        assert change.value.request.headers.get("x-wordperch-reader")
        assert change.value.request.post_data_json == dict(body=mine, expectedRevision=revision)
        if status == 409:
            assert edits[-1]["code"] == "note_changed"
        else:
            assert edits[-1]["revision"] == revision + 1

    elsewhere("Jory has promised to keep the light on.", initial)
    save(398, initial, 409)
    capture("compare")
    page.keyboard.press("Escape")
    capture("draft")
    save(398, initial, 409)
    page.wait_for_timeout(600)
    elsewhere("The light must stay on until morning.", initial + 1)
    save(517, initial + 1, 409)
    capture("updated")
    with page.expect_response("**/api/v2/notebook") as refreshed:
        save(490, initial + 2, 200)
    saved = next(n for n in refreshed.value.json()["notes"] if n["id"] == note)
    assert saved["body"] == mine and saved["revision"] == initial + 3 and saved["bookId"] == book
    capture("saved")

    # Keeping the other version should just reload it, without another mutation.
    page.mouse.click(357, 33)
    page.wait_for_timeout(700)
    page.keyboard.press("Home")
    page.keyboard.press("Shift+End")
    page.wait_for_timeout(200)
    mine = "A second thought."
    page.keyboard.type(mine, delay=55)
    page.wait_for_timeout(300)
    synced = "The lantern is still lit."
    elsewhere(synced, initial + 3)
    save(398, initial + 3, 409)
    page.wait_for_timeout(650)
    mutations = []
    page.on("request", lambda request: mutations.append(request.method) if request.url.endswith("/" + endpoint) else None)
    with page.expect_response("**/api/v2/notebook") as refreshed:
        page.mouse.click(289, 490)
    kept = next(n for n in refreshed.value.json()["notes"] if n["id"] == note)
    assert not mutations and kept["body"] == synced and kept["revision"] == initial + 4
    page.close()
    print("Wasm edits passed • draft survived Escape, rechecked a racing edit, saved the chosen version once")


def check_edit_tabs(wp, reader, context, errors, output, *, peer=None):
    """Keep both offline drafts visible. Reconnect the same two editors against one revision."""
    base = wp.request("notebook", session=reader)[0]["notes"][0]
    assert base["body"] == "The lantern is still lit."
    target = wp.origin + "/api/v2/notes/" + base["id"]
    drafts = ["The river is near.", "Jory has the key."]
    tabs = []
    def drop(route):
        route.abort()
    for index, draft in enumerate(drafts):
        tab = (peer if index and peer else context).new_page()
        tab.route(target, drop)
        tab.set_default_timeout(12000)
        tab.on("pageerror", lambda err: errors.append(err.name))
        tab.set_viewport_size(dict(width=402, height=874))
        with tab.expect_response("**/api/v2/notebook") as notebook:
            tab.goto(wp.origin + "/reader/#/notebook")
        assert notebook.value.json()["notes"][0]["revision"] == base["revision"]
        tab.wait_for_timeout(1100)
        tab.mouse.click(160, 272)
        tab.wait_for_timeout(610)
        tab.mouse.click(357, 33)
        tab.wait_for_timeout(720)
        tab.keyboard.press("Home")
        tab.keyboard.press("Shift+End")
        tab.wait_for_timeout(200)
        tab.keyboard.type(draft, delay=45)
        tab.wait_for_timeout(300)
        with tab.expect_request(target) as lost:
            tab.mouse.click(110, 398)
        assert lost.value.post_data_json == dict(body=draft, expectedRevision=base["revision"])
        tab.wait_for_timeout(680)
        tab.screenshot(path=str(output / f"edit-offline-{index}.png"))
        tabs.append(tab)
    assert wp.request("notebook", session=reader)[0]["notes"][0]["body"] == base["body"]
    for tab in tabs:
        tab.unroute(target, drop)
    for index, tab in enumerate(tabs):
        with tab.expect_response(target) as retry:
            tab.mouse.click(110, 432)
        assert retry.value.request.post_data_json == dict(body=drafts[index], expectedRevision=base["revision"])
        assert retry.value.status == (200 if index == 0 else 409)
        tab.wait_for_timeout(750)
    first, second = tabs
    second.screenshot(path=str(output / "edit-two-tabs.png"))
    with second.expect_response(target) as chosen:
        second.mouse.click(110, 490)
    assert chosen.value.ok and chosen.value.request.post_data_json == dict(
        body=drafts[1], expectedRevision=base["revision"] + 1)
    final = wp.request("notebook", session=reader)[0]["notes"][0]
    assert final["id"] == base["id"] and final["body"] == drafts[1] and final["revision"] == base["revision"] + 2
    first.close()
    second.close()
    print("Two Wasm editors passed • retained both offline drafts, checked the conflict and the exact chosen revision")


def check_browser(wp, reader, output, book, database):
    """Optional Wasm test. Use the synthetic loopback server and an isolated browser profile."""
    from playwright.sync_api import sync_playwright
    output.mkdir(parents=True, exist_ok=True)
    screens = [("web", 1440, 900), ("phone", 402, 874), ("tablet", 1194, 834),
               ("phone-landscape", 874, 402), ("wide", 1920, 1080)]
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        context = browser.new_context(service_workers="block")
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors = []
        page.on("pageerror", lambda error: errors.append(error.name))
        settings = wp.origin + "/reader/#/settings/intelligence"
        for profile, width, height in screens:
            page.set_viewport_size(dict(width=width, height=height))
            if profile == "web":
                with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence")) as response:
                    page.goto(settings)
                assert response.value.status == 200
            else:
                page.goto(settings)
            page.wait_for_selector("canvas")
            page.wait_for_timeout(1500)
            assert page.url == settings
            page.screenshot(path=str(output / (profile + ".png")))
        page.set_viewport_size(dict(width=1440, height=900))
        page.goto(wp.origin + "/reader/#/settings/privacy")
        page.wait_for_timeout(800)
        assert page.url.endswith("#/settings/privacy")
        with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence")) as back:
            page.goto(settings)
        assert back.value.ok
        page.wait_for_timeout(800)
        # Service workers are disabled here. Assert that the real Wasm client only sends
        # opaque identifiers in the second step, and the server never invokes a model.
        page.set_default_timeout(12000)
        endpoint = f"/api/v2/books/{book}/intelligence"
        for task, width, height in [("Recap", 1440, 900), ("Quiz", 402, 874)]:
            page.set_viewport_size(dict(width=width, height=height))
            with page.expect_response(lambda r: r.url.endswith(endpoint + "/prepare")) as prep, \
                    page.expect_response(lambda r: r.url.endswith(endpoint + "/run")) as run:
                page.goto(f"{wp.origin}/reader/#/ask/{book}/{task}")
                if task == "Recap":
                    page.get_by_role("button", name="Recap", exact=True).click(force=True)
            assert prep.value.ok and run.value.ok
            assert "no-store" in prep.value.headers["cache-control"] and "no-store" in run.value.headers["cache-control"]
            plan = prep.value.json()
            assert plan["destination"] == "source" and plan["task"] == task.lower()
            assert run.value.request.post_data_json == {k: plan[k] for k in ("operationId", "preparationId")}
            page.wait_for_timeout(1200)
            page.screenshot(path=str(output / ("source-" + task.lower() + ".png")))
            state, _ = wp.request("intelligence/operations/" + plan["operationId"], session=reader)
            assert state == {"operation": plan["operationId"], "status": "completed"}, state["status"]
            # Chromium can discard a consumed no-store stream. Rejoin the completed operation
            # over HTTP with the same session to verify the exact terminal frame.
            frames, _ = wp.request(f"books/{book}/intelligence/run", body=run.value.request.post_data_json,
                                   session=reader, binary=True)
            final = json.loads(frames.splitlines()[-1])
            assert final["mode"] == task.lower() and final["sources"]
            assert final["questions" if task == "Quiz" else "blocks"]
        # Disconnect only the review endpoint. Restart the Wasm app before the pending
        # self-grade can be delivered. No book content should be staged for synchronization.
        page.set_viewport_size(dict(width=402, height=874))
        with page.expect_response(lambda r: r.url.endswith("/api/v2/notebook")) as notebook:
            page.goto(wp.origin + "/reader/#/notebook")
        card = notebook.value.json()["notes"][0]["review"]
        assert card["due"] and card["revision"] == 0
        page.wait_for_timeout(900)
        page.screenshot(path=str(output / "cards-due.png"))
        page.mouse.click(228, 43)
        page.wait_for_timeout(500)
        page.screenshot(path=str(output / "cards-prompt.png"))
        page.mouse.click(201, 827)
        page.wait_for_timeout(550)
        page.screenshot(path=str(output / "cards-answer.png"))
        target = "**/api/v2/notebook/review"
        page.route(target, lambda route: route.abort())
        # Simulate a LAN browser without Web Locks and a device refusing the first write.
        no_locks = "Object.defineProperty(navigator, 'locks', {value: undefined})"
        page.add_init_script(no_locks)
        page.evaluate(no_locks)
        page.evaluate("""() => {
            const original = Storage.prototype.setItem;
            Storage.prototype.setItem = function (key, value) {
                if (key.startsWith('wordperch.cards.waiting.')) {
                    Storage.prototype.setItem = original;
                    window.writeFailed = true;
                    throw new DOMException("Simulated quota", "QuotaExceededError");
                }
                return original.call(this, key, value);
            };
        }""")
        page.mouse.click(301, 827)
        page.wait_for_function("() => window.writeFailed === true")
        page.wait_for_timeout(400)
        assert page.evaluate("() => !Object.keys(localStorage).some(k => k.startsWith('wordperch.cards.waiting.'))")
        assert page.evaluate("async () => (await indexedDB.databases()).some(db => db.name === 'wordperch.offline.lock')")
        page.screenshot(path=str(output / "cards-storage.png"))
        with page.expect_request(target) as dropped:
            page.mouse.click(301, 827)
        lost = dropped.value.post_data_json
        assert set(lost) == {"reviewId", "revision", "recalled", "operationId"}
        assert lost["reviewId"] == card["id"] and lost["recalled"]
        page.wait_for_timeout(500)
        page.screenshot(path=str(output / "cards-offline.png"))
        pending = page.evaluate("""() => Object.keys(localStorage).filter(k => k.startsWith(
            "wordperch.cards.waiting.")).map(k => JSON.parse(localStorage.getItem(k)))""")
        assert pending == [[lost]]
        assert wp.request("notebook", session=reader)[0]["notes"][0]["review"] == card
        # Unload the offline instance before enabling the network. Otherwise its retry
        # can win the race against navigation and leave Chromium with no response body.
        previous = page.url
        page.goto(wp.origin + "/api/v2/setup/status")
        page.unroute(target)
        # Capture the server's exact acknowledgement before Chromium can discard
        # a consumed no-store body. Forward it unchanged to the real offline queue.
        acknowledgements = []

        def capture_review(route):
            response = route.fetch(max_redirects=0)
            acknowledgements.append(response.json())
            route.fulfill(response=response)

        page.route(target, capture_review, times=1)
        with page.expect_response(target) as synced:
            page.goto(previous)
        assert synced.value.ok and synced.value.request.post_data_json == lost
        review, = acknowledgements
        assert review["revision"] == 1 and not review["due"]
        page.wait_for_function("""() => !Object.keys(localStorage).some(k => k.startsWith("wordperch.cards.waiting."))""")
        assert wp.request("notebook/review", body=lost, session=reader)[0] == review
        wp.request("notebook/review", body=dict(lost, operationId=str(uuid4())), session=reader, status=409)
        assert wp.request("notebook", session=reader)[0]["notes"][0]["review"]["revision"] == 1
        assert wp.request("me/intelligence/usage", session=reader)[0] == []
        page.close()
        for web_locks in (True, False):
            check_tabs(wp, reader, context, database, errors, web_locks=web_locks)
        check_edits(wp, reader, context, book, errors, output)
        check_edit_tabs(wp, reader, context, errors, output)
        assert not errors, errors
        print(f"Chromium {browser.version} passed • Wasm, five viewports, deep links, Escape, prepared study and review recovery")
        browser.close()


def brightness(page, region):
    """Inspect the frame under the accessibility node. A populated tree can hide a stale canvas."""
    image = b64encode(page.screenshot(clip=region)).decode()
    return page.evaluate("""async data => {
        const img = new Image()
        img.src = "data:image/png;base64," + data
        await img.decode()
        const canvas = document.createElement("canvas")
        canvas.width = img.width
        canvas.height = img.height
        const ctx = canvas.getContext("2d")
        ctx.drawImage(img, 0, 0)
        const pixels = ctx.getImageData(0, 0, img.width, img.height).data
        let count = 0
        for (let i = 0; i < pixels.length; i += 4) {
            if (pixels[i] > 180) count++
        }
        return count / (pixels.length / 4)
    }""", image)


def wait_for_server(wp, process):
    for _ in range(120):
        if process.poll() is not None:
            raise RuntimeError("Isolated server exited early")
        try:
            wp.request("setup/status")
            return
        except OSError:
            time.sleep(.2)
    raise TimeoutError("Isolated server did not start")


@contextmanager
def fixture_server(*, compare=False, flutter=True):
    """Create disposable books and a packaged server environment. The caller owns the server process.

    The server is the one WORDPERCH_TEST_SERVER names (server_kind). The Rust one runs the unpacked Kotlin server as
    its child until slice S8; `wp.kind` and `wp.kotlin` say which runs and where that Kotlin server is. Every server
    serves the Flutter web reader: the Compose one it once chose with `flutter=False` (apps/web-kmp) is retired."""
    os.umask(0o077)
    kind = server_kind()
    rust = rust_server() if kind == "rust" else None
    # The Kotlin server, alone or as the Rust server's child, needs a JDK until slice S8.
    assert shutil.which("java"), "Run with a JDK on PATH (nix shell nixpkgs#jdk17)."
    web = ROOT / "apps/flutter/build/reader"
    assert (web / "main.dart.js").is_file(), "Run tools/dev/flutter-reader first."
    with TemporaryDirectory() as folder, ThreadingHTTPServer(("127.0.0.1", 0), ComparisonBooks if compare else Books) as books:
        tmp = Path(folder)
        if compare:
            books.epub = sample_publication()
        Thread(target=books.serve_forever, daemon=True).start()
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        kotlin = binary(tmp, "services/server", "wordperch")
        base = {"HOME": folder, "PATH": os.environ["PATH"], "LANG": "C.UTF-8"}
        env = dict(base, WORDPERCH_STATE_DIR=str(tmp / "db"), WORDPERCH_ASSETS_DIR=str(tmp / "assets"),
                   WORDPERCH_PLUGINS_DIR=str(tmp / "plugins"), WORDPERCH_WEB_DIR=str(web),
                   WORDPERCH_KEY_FILE=str(tmp / "key"), WORDPERCH_BIND_ADDRESS="127.0.0.1",
                   WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port),
                   WORDPERCH_ALLOW_READER_ADMISSION="true",
                   WORDPERCH_ALLOW_PRIVATE_HTTP="true", WORDPERCH_KAVITA_URL="http://127.0.0.1:%d" % books.server_port)
        server = kotlin
        if rust is not None:
            # Its `admin` and `backup` commands run in Rust; serving still starts the Kotlin server as its child.
            env["WORDPERCH_KOTLIN_SERVER"] = kotlin
            server = str(rust)

        wp = WordPerch(port)
        wp.origin = f"http://127.0.0.1:{port}"
        wp.kind, wp.kotlin = kind, kotlin
        try:
            yield tmp, books, server, base, env, wp
        finally:
            books.shutdown()


def run(screens=None, compare=False):
    with fixture_server(compare=compare) as (tmp, books, server, base, env, wp):
        if compare:
            books.inferences = []
            env["WORDPERCH_MODEL_REVIEWS"] = synthetic_reviews(tmp / "reviews.json")
            env.update(WORDPERCH_MODEL_COMPARISON="true", WORDPERCH_LOCAL_OLLAMA_ORIGIN=env["WORDPERCH_KAVITA_URL"],
                       WORDPERCH_LOCAL_OLLAMA_MODEL="Atlas", WORDPERCH_LOCAL_OLLAMA_DIGEST=ComparisonBooks.pins["Atlas"],
                       WORDPERCH_LOCAL_OLLAMA_PINS=json.dumps({"Birch": ComparisonBooks.pins["Birch"]}))

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            if compare:
                wp.request("setup/claim", body=dict(code=owner, name="Comparison"), status=201)
                _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
                def open_book(book):
                    return wp.request(f"books/{book}/prepare", method="POST", session=reader)[0]
                book = synthetic_reading(tmp / "db", open_book=open_book)
                previous = check_comparison(wp, reader, screens, book, tmp / "db", books)
                stop(process)
                del env["WORDPERCH_MODEL_COMPARISON"], env["WORDPERCH_MODEL_REVIEWS"]
                process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                wait_for_server(wp, process)
                check_comparison_rollback(wp, reader, book, tmp / "db", books, previous)
                return
            wp.request("setup/claim", body=dict(code=owner, name="Trial"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            book = synthetic_reading(tmp / "db")
            if screens is not None:
                check_browser(wp, reader, screens, book, tmp / "db")
            # Restart over a crash snapshot without changing the reader or restoring the database.
            stop(process)
            offline = abandon_jobs(tmp / "db", book)
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            wait_for_server(wp, process)
            assert wp.request("me/intelligence/usage", session=reader)[0] == []
            assert not wp.request("me/intelligence", session=reader)[0].get("models")
            check_source_study(wp, reader, book)
            check_abandoned_jobs(tmp / "db", offline)
        finally:
            stop(process)
    print("Packaged server passed • source-only study, restart over abandoned jobs")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Run Chromium via Python Playwright and capture the Wasm UI")
    parser.add_argument("--compare", action="store_true", help="Run the independent two-model browser fixture")
    args = parser.parse_args()
    if args.compare and not args.screens:
        parser.error("--compare requires --screens")
    run(args.screens, args.compare)
