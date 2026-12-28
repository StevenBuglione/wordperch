"""Packaged synthetic server on loopback, and the disposable fixtures other integration checks share.

Every check runs the server WORDPERCH_TEST_SERVER names (#270): `rust`, the default and only kind, is the `wordperch`
binary at WORDPERCH_RUST_SERVER (default target/release/wordperch), which prepares, migrates and serves the install
itself. Build the server and the reader first:

    tools/dev/rust-gate conformance-build   # or tools/dev/cargo build --release -p wordperch-server
    tools/dev/flutter-reader                # the web reader every server serves"""
import argparse
from base64 import b64decode, b64encode
from io import BytesIO
import json
import os
from pathlib import Path
import re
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
from answers import answered  # noqa: E402
from kavita_contract import WordPerch
from servers import rust_server, server_kind

ROOT = Path(__file__).resolve().parents[2]


GOT_IT, AGAIN = re.compile("^Got it"), re.compile("^Again")
NEEDS_ACCOUNT = "Recaps, quizzes and answers need an AI account."
# How long a page may take, in milliseconds. A busy builder draws without a graphics card, and the queue of offline
# changes waits up to half a minute between two tries.
PATIENCE = 60_000
STORY = ("Mara left the old iron key with Jory by the river. "
         "Jory promised Mara he would keep the lantern lit until morning.")


def notebook_asked(r):
    return r.url.endswith("/api/v2/notebook")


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


def numbered_library(path, count):
    """The first library grown to `count` one-book series for a scrolling check, The Lantern still its newest: the
    reply for its listing or one of its later books, or None for any other path."""
    route, _, query = path.partition("?")
    params = dict(p.partition("=")[::2] for p in query.split("&") if p)
    if route == "/api/Series/v2":
        number, size = int(params.get("PageNumber", 1)), int(params.get("PageSize", 50))
        series = [dict(id=1, libraryId=1, name="The Lantern", created="2026-09-10T00:00:00")] + [
            dict(id=i, libraryId=1, name=f"Volume {i:02d}", created="2025-01-01T00:00:00") for i in range(2, count + 1)]
        return series[(number - 1) * size:number * size]
    sid = params.get("seriesId") if route in {"/api/Series/series-detail", "/api/Series/volumes"} \
        else route.removeprefix("/api/Series/")
    if not sid or not sid.isdigit() or not 1 <= int(sid) <= count:
        return None
    sid = int(sid)
    title = "The Lantern" if sid == 1 else f"Volume {sid:02d}"
    if route == "/api/Series/series-detail":
        return series_detail([(None, dict(id=sid, title=title, titleName=title, minNumber=0, pages=100, pagesRead=0,
                                          files=[dict(extension=".epub")], createdUtc="2025-01-01T00:00:00"))])
    if route == "/api/Series/volumes":
        return [dict(chapters=[dict(id=sid, titleName=title)])]
    return dict(id=sid, libraryId=1, name=title)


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
BIOGRAPHIES = {18: "<p>Marta Silva kept bees &amp; wrote at night.</p>"}
LIVE_WRITERS = ([dict(id=i, name=n, description=BIOGRAPHIES.get(i)) for i, n in WRITERS] + [dict(id=12, name="Ben Okafor"), dict(id=19, name="9780306406157"),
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
        elif not archive and getattr(self.server, "series", 1) > 1 \
                and numbered_library(self.path, self.server.series) is not None:
            body = numbered_library(self.path, self.server.series)
        elif self.path == "/api/Library/libraries":
            body = [dict(id=2, name="Archive")] if archive else [dict(id=1, name="Stories")]
        elif self.path.startswith("/api/Series/v2?"):
            body = [] if archive else [dict(id=1, libraryId=1, name="The Lantern")]
        elif self.path in {f"/api/Series/{series}" for series in range(9011, 9015)}:
            body = dict(id=int(self.path.rsplit("/", 1)[1]), libraryId=90, name="Unshared archive")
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


def turn_on(page):
    """Ask the reader for its accessibility tree. Each load of the page starts without one."""
    page.locator("flt-semantics-placeholder").first.evaluate("(node) => node.click()")


def tap(page, name):
    page.get_by_role("button", name=name, exact=isinstance(name, str)).first.click()
    page.wait_for_timeout(450)


def older_notes(page):
    """On a phone, every highlight and note is one step inside the Notes tab."""
    tap(page, re.compile("^All highlights and notes"))


def shown(page, words):
    page.locator("flt-semantics-host").get_by_text(words).first.wait_for()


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
    turn_on(tab)
    older_notes(tab)
    tap(tab, "1 due")
    tap(tab, "Show answer")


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
        tab.set_default_timeout(PATIENCE)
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
    tap(a, GOT_IT)
    tap(b, AGAIN)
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
    _, second = wp.join("other" if web_locks else "third")
    assert second != reader and wp.request("notebook", session=second)[0]["notes"] == []
    def switch(session):
        name, value = session.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    context.unroute(target, unavailable)
    sent = []
    b.on("response", lambda r: sent.append(r.request) if r.url.endswith("/notebook/review") else None)
    switch(second)
    with answered(b, notebook_asked) as other:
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


def open_editor(page, body):
    """Edit the note with these words. Its row in the Notebook starts with them."""
    tap(page, re.compile("^" + re.escape(body)))
    tap(page, "Edit note")


def rewrite(page, body):
    """Replace the whole note in the open editor."""
    field = page.locator("flt-semantics-host").get_by_role("textbox").first
    field.click()
    page.wait_for_timeout(300)
    page.keyboard.press("Control+A")
    page.keyboard.type(body, delay=45)
    page.wait_for_timeout(300)


def waiting_notes(page):
    """The note changes this device still holds, across every reader who used it."""
    return page.evaluate("""() => Object.keys(localStorage).filter(k => k.startsWith('wordperch.notes.waiting.'))
        .flatMap(k => JSON.parse(localStorage.getItem(k)))""")


def check_edits(wp, reader, context, book, errors, output):
    """Race a phone draft with edits made elsewhere. Only the revision the reader compared can be replaced."""
    original = wp.request("notebook", session=reader)[0]["notes"][0]
    note = original["id"]
    endpoint = "notes/" + note
    mine = "I think the key is a sign of trust."

    def elsewhere(body, revision):
        changed, _ = wp.request(endpoint, method="PATCH", session=reader, body=dict(body=body, expectedRevision=revision))
        assert changed["revision"] == revision + 1 and changed["body"] == body

    written = "Mara leaves an iron key by the river."
    elsewhere(written, original["revision"])
    initial = original["revision"] + 1
    page = context.new_page()
    page.on("pageerror", lambda error: errors.append(error.name))
    page.set_default_timeout(PATIENCE)
    page.set_viewport_size(dict(width=402, height=874))

    def capture(name):
        page.wait_for_timeout(600)
        page.screenshot(path=str(output / ("edit-" + name + ".png")))

    with answered(page, notebook_asked) as seen:
        page.goto(wp.origin + "/reader/#/notebook")
    assert seen.value.json()["notes"][0]["id"] == note
    turn_on(page)
    older_notes(page)
    open_editor(page, written)
    rewrite(page, mine)

    # Chromium can evict a failed PATCH body as the Wasm client refreshes.
    # Forward the real loopback response unchanged and inspect it before delivery.
    edits = []

    def forward_edit(route):
        response = route.fetch(max_redirects=0)
        edits.append(response.json())
        route.fulfill(response=response)

    page.route(wp.origin + "/api/v2/" + endpoint, forward_edit)

    def save(button, revision, status):
        before = len(edits)
        with page.expect_response("**/api/v2/" + endpoint) as change:
            tap(page, button)
        assert len(edits) == before + 1
        assert change.value.status == status
        assert change.value.request.headers.get("x-wordperch-reader")
        assert change.value.request.post_data_json == dict(body=mine, expectedRevision=revision)
        if status == 409:
            assert edits[-1]["code"] == "note_changed"
        else:
            assert edits[-1]["revision"] == revision + 1

    def compared(synced):
        """The reader sees both versions, word for word, before choosing."""
        shown(page, mine)
        shown(page, synced)

    first, second = "Jory has promised to keep the light on.", "The light must stay on until morning."
    elsewhere(first, initial)
    save("Save", initial, 409)
    compared(first)
    capture("compare")
    # Leaving the comparison keeps the draft on this device and sends nothing.
    tap(page, "Decide later")
    shown(page, "Changed elsewhere. Edit to compare")
    kept, = waiting_notes(page)
    assert kept["body"] == mine and kept["conflict"]
    capture("draft")
    tap(page, "Edit note")
    compared(first)
    # Another edit lands while the comparison is open. Keeping mine must not replace a version nobody has seen.
    elsewhere(second, initial + 1)
    save("Keep mine", initial + 1, 409)
    shown(page, "Changed elsewhere. Edit to compare")
    tap(page, "Edit note")
    compared(second)
    capture("updated")
    save("Keep mine", initial + 2, 200)
    page.wait_for_function("() => !Object.keys(localStorage).some(k => k.startsWith('wordperch.notes.waiting.'))")
    saved = next(n for n in wp.request("notebook", session=reader)[0]["notes"] if n["id"] == note)
    assert saved["body"] == mine and saved["revision"] == initial + 3 and saved["bookId"] == book
    shown(page, mine)
    capture("saved")

    # Keeping the other version should just show it, without another mutation.
    tap(page, "Edit note")
    mine = "A second thought."
    rewrite(page, mine)
    synced = "The lantern is still lit."
    elsewhere(synced, initial + 3)
    save("Save", initial + 3, 409)
    compared(synced)
    mutations = []
    page.on("request", lambda request: mutations.append(request.method) if request.url.endswith("/" + endpoint) else None)
    tap(page, "Keep synced")
    shown(page, synced)
    assert not mutations and not waiting_notes(page)
    kept = next(n for n in wp.request("notebook", session=reader)[0]["notes"] if n["id"] == note)
    assert kept["body"] == synced and kept["revision"] == initial + 4
    page.close()
    print("Wasm edits passed • draft survived Decide later, rechecked a racing edit, saved the chosen version once")


def check_edit_tabs(wp, reader, context, errors, output):
    """Two tabs edit one revision offline. Both drafts are kept, the first is saved and the second is compared."""
    base = wp.request("notebook", session=reader)[0]["notes"][0]
    assert base["body"] == "The lantern is still lit."
    target = wp.origin + "/api/v2/notes/" + base["id"]
    drafts = ["The river is near.", "Jory has the key."]
    tabs = []

    def drop(route):
        route.abort()

    # Open both editors before either saves: the tabs share this browser's storage.
    context.route(target, drop)
    for draft in drafts:
        tab = context.new_page()
        tab.set_default_timeout(PATIENCE)
        tab.on("pageerror", lambda err: errors.append(err.name))
        tab.set_viewport_size(dict(width=402, height=874))
        with answered(tab, notebook_asked) as notebook:
            tab.goto(wp.origin + "/reader/#/notebook")
        assert notebook.value.json()["notes"][0]["revision"] == base["revision"]
        turn_on(tab)
        older_notes(tab)
        open_editor(tab, base["body"])
        rewrite(tab, draft)
        tabs.append(tab)
    for index, tab in enumerate(tabs):
        tap(tab, "Save")
        tab.wait_for_function("""count => Object.keys(localStorage).filter(k => k.startsWith('wordperch.notes.waiting.'))
            .flatMap(k => JSON.parse(localStorage.getItem(k))).length === count""", arg=index + 1)
        tab.screenshot(path=str(output / f"edit-offline-{index}.png"))
    assert [(n["body"], n["expectedRevision"]) for n in waiting_notes(tabs[1])] == [(d, base["revision"]) for d in drafts]
    assert wp.request("notebook", session=reader)[0]["notes"][0]["body"] == base["body"]
    sent = []

    def forward(route):
        response = route.fetch(max_redirects=0)
        sent.append((route.request.post_data_json, response.status))
        route.fulfill(response=response)

    context.unroute(target, drop)
    context.route(target, forward)
    first, second = tabs
    # The queue retries by itself, at most half a minute apart.
    second.wait_for_function("""() => {
        const kept = Object.keys(localStorage).filter(k => k.startsWith('wordperch.notes.waiting.'))
            .flatMap(k => JSON.parse(localStorage.getItem(k)));
        return kept.length === 1 && kept[0].conflict;
    }""")
    assert sent == [(dict(body=drafts[0], expectedRevision=base["revision"]), 200),
                    (dict(body=drafts[1], expectedRevision=base["revision"]), 409)], sent
    first.close()
    shown(second, "Changed elsewhere. Edit to compare")
    tap(second, "Edit note")
    for draft in drafts:
        shown(second, draft)
    second.screenshot(path=str(output / "edit-two-tabs.png"))
    tap(second, "Keep mine")
    second.wait_for_function("() => !Object.keys(localStorage).some(k => k.startsWith('wordperch.notes.waiting.'))")
    assert sent[2:] == [(dict(body=drafts[1], expectedRevision=base["revision"] + 1), 200)], sent
    final = wp.request("notebook", session=reader)[0]["notes"][0]
    assert final["id"] == base["id"] and final["body"] == drafts[1] and final["revision"] == base["revision"] + 2
    context.unroute(target, forward)
    second.close()
    print("Two Wasm editors passed • retained both offline drafts, checked the conflict and the exact chosen revision")


def check_prepared_study(wp, reader, book):
    """The server's own passages and questions: prepared, run with opaque identifiers only, and joined again."""
    for task in ("recap", "quiz"):
        prepared, sent = wp.request(f"books/{book}/intelligence/prepare", body=dict(mode=task, operationId=str(uuid4())),
                                    session=reader, binary=True)
        plan = json.loads(prepared)
        assert plan["destination"] == "source" and plan["task"] == task
        chosen = {k: plan[k] for k in ("operationId", "preparationId")}
        (first, streamed), (again, _) = (wp.request(f"books/{book}/intelligence/run", body=chosen, session=reader,
                                                    binary=True) for _ in range(2))
        assert "no-store" in sent["cache-control"] and "no-store" in streamed["cache-control"]
        state, _ = wp.request("intelligence/operations/" + plan["operationId"], session=reader)
        assert state == {"operation": plan["operationId"], "status": "completed"}, state["status"]
        final = json.loads(first.splitlines()[-1])
        assert json.loads(again.splitlines()[-1]) == final
        assert final["mode"] == task and final["sources"] and final["questions" if task == "quiz" else "blocks"]


def check_browser(wp, reader, output, book, database):
    """Optional Wasm test. Use the synthetic loopback server and an isolated browser profile."""
    from browser import sync_playwright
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
        # Nothing stands in for a recap or a quiz. Without an AI account the client says one is needed,
        # offers to connect it, and asks the server for nothing.
        page.set_default_timeout(PATIENCE)
        asked = []
        page.on("request", lambda r: asked.append(r.url) if r.method == "POST" and "/intelligence/" in r.url else None)
        for task, width, height in [("Recap", 1440, 900), ("Quiz", 402, 874)]:
            page.set_viewport_size(dict(width=width, height=height))
            page.goto(f"{wp.origin}/reader/?{task}#/ask/{book}/{task}")
            turn_on(page)
            page.get_by_text(NEEDS_ACCOUNT).wait_for()
            page.get_by_role("button", name="Connect an AI account", exact=True).wait_for()
            page.screenshot(path=str(output / ("needs-account-" + task.lower() + ".png")))
            assert not asked, asked
        check_prepared_study(wp, reader, book)
        # Disconnect only the review endpoint. Restart the Wasm app before the pending
        # self-grade can be delivered. No book content should be staged for synchronization.
        page.set_viewport_size(dict(width=402, height=874))
        with answered(page, notebook_asked) as notebook:
            page.goto(wp.origin + "/reader/#/notebook")
        card = notebook.value.json()["notes"][0]["review"]
        assert card["due"] and card["revision"] == 0
        turn_on(page)
        older_notes(page)
        page.wait_for_timeout(900)
        page.screenshot(path=str(output / "cards-due.png"))
        tap(page, "1 due")
        page.screenshot(path=str(output / "cards-prompt.png"))
        tap(page, "Show answer")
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
        tap(page, GOT_IT)
        page.wait_for_function("() => window.writeFailed === true")
        page.wait_for_timeout(400)
        assert page.evaluate("() => !Object.keys(localStorage).some(k => k.startsWith('wordperch.cards.waiting.'))")
        assert page.evaluate("async () => (await indexedDB.databases()).some(db => db.name === 'wordperch.offline.lock')")
        page.screenshot(path=str(output / "cards-storage.png"))
        with page.expect_request(target) as dropped:
            tap(page, GOT_IT)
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
        print(f"Chromium {browser.version} passed • Wasm, five viewports, deep links, the AI account notice, prepared study and review recovery")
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


def painted(page, region, accept):
    """The brightness of [region] once [accept] agrees with it, otherwise the last one seen.

    Headless WebKit on Linux can leave the last frame undrawn until the app makes another one, however long the
    page waits. There, one row less and back asks for frames, and the picture is checked again until it is right.
    Other engines get a single look."""
    lit = brightness(page, region)
    if page.context.browser.browser_type.name != "webkit":
        return lit
    size = page.viewport_size
    for _ in range(12):
        if accept(lit):
            break
        for height in (size["height"] - 1, size["height"]):
            page.set_viewport_size(dict(width=size["width"], height=height))
            page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
        lit = brightness(page, region)
    return lit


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
def fixture_server(*, compare=False):
    """Create disposable books and a packaged server environment. The caller owns the server process.

    The server is the one WORDPERCH_TEST_SERVER names (server_kind); `wp.kind` says which runs. Every server serves
    the Flutter web reader."""
    os.umask(0o077)
    kind = server_kind()
    rust = rust_server()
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
        base = {"HOME": folder, "PATH": os.environ["PATH"], "LANG": "C.UTF-8"}
        # A server built outside Nix has no PDF library of its own.
        if library := os.environ.get("WORDPERCH_PDFIUM_LIBRARY"):
            base["WORDPERCH_PDFIUM_LIBRARY"] = library
        env = dict(base, WORDPERCH_STATE_DIR=str(tmp / "db"), WORDPERCH_ASSETS_DIR=str(tmp / "assets"),
                   WORDPERCH_PLUGINS_DIR=str(tmp / "plugins"), WORDPERCH_WEB_DIR=str(web),
                   WORDPERCH_SHELF_DIR=str(ROOT / "plugins/shelf"),
                   WORDPERCH_KEY_FILE=str(tmp / "key"), WORDPERCH_BIND_ADDRESS="127.0.0.1",
                   WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port),
                   WORDPERCH_ALLOW_PRIVATE_HTTP="true", WORDPERCH_OUTSIDE_SOURCES="off",
                   WORDPERCH_KAVITA_URL="http://127.0.0.1:%d" % books.server_port)
        server = str(rust)

        wp = WordPerch(port)
        wp.origin = f"http://127.0.0.1:{port}"
        wp.kind = kind
        try:
            yield tmp, books, server, base, env, wp
        finally:
            books.shutdown()


def run(screens=None):
    # The two-model comparison mode (--compare) needed local models, retired in M10 (#271).
    with fixture_server() as (tmp, books, server, base, env, wp):

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Trial"), status=201)
            _, reader = wp.join("reader")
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
    args = parser.parse_args()
    run(args.screens)
