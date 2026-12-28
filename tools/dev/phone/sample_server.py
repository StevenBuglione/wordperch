"""A disposable WordPerch server on loopback with a made-up library, for one phone.

sample_server.py PHONES OUT: PHONES/sample has the server, its fixtures and the library. OUT gets the address.
tools/dev/look starts it and ends it by closing its input.
"""
import json
import os
from pathlib import Path
import shutil
import signal
import sys
import threading

SAMPLE, OUT = Path(sys.argv[1]).resolve() / "sample", Path(sys.argv[2])
sys.path.insert(0, str(SAMPLE / "checkout/tests/integration"))
os.environ["WORDPERCH_RUST_SERVER"] = str(SAMPLE / "server/wordperch")
import flutter_contract  # noqa: E402
import intelligence_demo as demo  # noqa: E402

DATA = json.loads((SAMPLE / "library/full.json").read_text())
COVERS = SAMPLE / "library/full"
TEXT = (
    "The ferry was late again, and nobody on the quay seemed to mind. Mara counted the ropes twice, as she did every "
    "evening, and found one more than there should have been.",
    "“You’re doing it again,” said Jory. He had flour on his sleeves and a paper bag that steamed in the cold.",
    "“Somebody has to.” She held up the spare rope. It was new, pale as straw, and it had been tied by someone who "
    "didn’t know the harbour. “This wasn’t here at noon.”",
    "Beyond the breakwater the lamps were coming on, first the red one, then the green, then the long white sweep that "
    "made the gulls lift and settle. The water held each light for a moment and let it go.",
    "They walked as far as the old river gate. The iron was wet, and the lock hung open, which it hadn’t done for "
    "eleven years.",
    "Jory put the bag down on the wall very carefully, the way a person does when they want both hands free. “We could "
    "go home,” he said. “We could have supper and talk about ropes.”",
    "“We could,” Mara agreed, and pushed the gate.",
    "It opened without a sound. Somebody had oiled it, and not long ago. On the other side the steps went down to the "
    "water, thirty-one of them, worn in the middle like spoons.",
    "At the bottom lay a boat she had never seen before, with a blanket folded on the seat and a lantern that was "
    "still warm.",
    "She thought of the key in her drawer at home, the one that fitted nothing. She thought of who had given it to "
    "her, and of how quickly they had changed the subject.",
)


def sample_books():
    """The stand-in's replies for the made-up library, by series. Series 1 stays The Lantern, which the fixture opens."""
    groups, names = {}, {}
    for book in DATA["books"]:
        groups.setdefault(book["series"] or book["id"], []).append(book)
    series, details, covers, chapter = [], {}, {}, 1000
    first = dict(id="lantern", title="The Lantern", author="Mara Quill", state="reading", percent=41, genre="Mystery",
                 about="Somebody is opening the old river gate at night.", series=None, number=None, image=True)
    for sid, (name, books) in enumerate([("lantern", [first]), *groups.items()], start=1):
        detail = []
        for book in books:
            chapter += 1
            cid = 1 if sid == 1 else chapter
            writer = names.setdefault(book["author"], 10 + len(names))
            percent = 100 if book["state"] == "finished" else book["percent"] or 0
            row = dict(id=cid, title=book["title"], titleName=book["title"], minNumber=book["number"] or 0, pages=100,
                       pagesRead=percent, lastReadingProgressUtc=demo.recent(1 + cid % 20, 9) if percent else None,
                       summary=book.get("about") or None, writers=[dict(id=writer, name=book["author"])],
                       genres=[dict(title=book["genre"])] if book.get("genre") else [], ageRating=0, language="en",
                       releaseDate="2019-06-01T00:00:00", wordCount=(book.get("minutes") or 300) * 250,
                       files=[dict(extension=".epub")], createdUtc=demo.recent(2 + cid % 90, 8))
            detail.append((book["number"] if book["series"] else None, row))
            picture = COVERS / f"{'full19' if sid == 1 else book['id']}.png"
            if picture.is_file():
                covers[cid] = picture
        details[sid] = detail
        covers[-sid] = next((covers[r["id"]] for _, r in detail if r["id"] in covers), None)
        series.append(dict(id=sid, libraryId=1, name=books[0]["series"] or books[0]["title"],
                           sortName=books[0]["series"] or books[0]["title"], created=detail[0][1]["createdUtc"],
                           lastChapterAdded=detail[-1][1]["createdUtc"], lastFolderScanned="2026-03-01T00:00:00",
                           wordCount=80000, pages=100 * len(books)))
    return series, details, covers


SERIES, DETAILS, PICTURES = sample_books()


def reply(path, count):
    del count
    route, _, query = path.partition("?")
    params = dict(p.partition("=")[::2] for p in query.split("&") if p)
    if route == "/api/Series/v2":
        number, size = int(params.get("PageNumber", 1)), int(params.get("PageSize", 50))
        return SERIES[(number - 1) * size:number * size]
    sid = params.get("seriesId") or route.removeprefix("/api/Series/")
    if not sid.isdigit() or int(sid) not in DETAILS:
        return None
    detail = DETAILS[int(sid)]
    if route == "/api/Series/series-detail":
        return demo.series_detail(detail)
    if route == "/api/Series/volumes":
        return [dict(chapters=[row]) for _, row in detail]
    if route == "/api/Series/metadata":
        row = detail[0][1]
        return dict(summary=row["summary"], genres=row["genres"], releaseYear=2019, writers=row["writers"], totalCount=0)
    if route == f"/api/Series/{sid}":
        return dict(id=int(sid), libraryId=1, name=SERIES[int(sid) - 1]["name"])
    return None


class Library(demo.ComparisonBooks):
    def do_GET(self):
        route, _, query = self.path.partition("?")
        params = dict(p.partition("=")[::2] for p in query.split("&") if p)
        if route.startswith("/api/Image/"):
            key = int(params.get("chapterId", 0)) or -int(params.get("seriesId", 0))
            picture = PICTURES.get(key)
            if not picture:
                return self.whole(404, "application/json", b'"No cover"')
            return self.whole(200, "image/png", picture.read_bytes())
        if route == "/api/Download/chapter" and self.server.epub:
            return self.whole(200, "application/epub+zip", self.server.epub)
        super().do_GET()

    def whole(self, status, kind, payload):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


def shelve_recordings(wp, owner):
    """The made-up audiobooks in library/recordings, if there are any, in a folder library of their own.

    shelf.json there says, by title, how far each has been heard ("heard": 0.4) and whether it is the same book as a
    text of that title ("joins": true).
    """
    files = SAMPLE / "library/recordings"
    if not (files / "shelf.json").is_file():
        return
    made = dict(name="Audiobooks", provider="managed", location="Audiobooks")
    libraries, _ = wp.request("admin/libraries", session=owner, body=made, status=201)
    folder = next(one["id"] for one in libraries["libraries"] if one["name"] == made["name"])
    for file in sorted(files.glob("*.m4b")):
        shutil.copy(file, wp.state / "db/library-files/Audiobooks" / file.name)
    wp.request(f"admin/libraries/{folder}/scan", session=owner, body={})
    reader = wp.reader_session
    wp.request("books?limit=1", session=reader)
    profile = wp.request("me", session=reader)[0]["id"]
    shelf = json.loads((files / "shelf.json").read_text())
    listed = {one["title"]: one["id"] for one in wp.request("me/audiobooks", session=reader)[0]["audiobooks"]}
    for title, how in shelf.items():
        if "heard" not in how:
            continue
        book = wp.request("me/audiobooks/" + listed[title], session=reader)[0]
        at = int(book["audiobook"]["lengthMs"] * how["heard"])
        wp.request(f"me/audiobooks/{listed[title]}/place", method="PUT", session=reader,
                   body=dict(version=book["version"], part=0, atMs=at),
                   extra_headers={"WordPerch-Reader": profile, "Idempotency-Key": f"sample-place-{listed[title][:20]}",
                                  "If-None-Match": "*"})
    for pair in wp.request("admin/works/matches", session=owner)[0]["suggestions"]:
        if shelf.get(pair["a"]["title"], {}).get("joins") and pair["a"].get("recording") != pair["b"].get("recording"):
            wp.request("admin/works/decisions", session=owner, status=204,
                       body=dict(a=pair["a"]["work"], b=pair["b"]["work"], same=True))


demo.ComparisonBooks = Library
demo.numbered_library = reply
made = demo.sample_publication
flutter_contract.sample_publication = lambda parts: made([*TEXT * 3, demo.STORY, *TEXT * 6])

stopped = threading.Event()
for name in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(name, lambda *_: stopped.set())


def until_input_ends():
    while os.read(0, 4096):
        pass
    stopped.set()


threading.Thread(target=until_input_ends, daemon=True).start()
with flutter_contract.reading_server(owner=True, web_root=SAMPLE / "checkout/apps/flutter/build/reader",
                                     series=len(SERIES), settings=dict(WORDPERCH_OUTSIDE_SOURCES="off")) as (wp, book, owner):
    shelve_recordings(wp, owner)
    found = dict(origin=wp.origin, port=int(wp.origin.rsplit(":", 1)[1]), book=book, username="reader",
                 password=flutter_contract.PASSPHRASE, pid=os.getpid(), reader=wp.reader_session, owner=owner)
    part = OUT.with_suffix(".part")
    part.write_text(json.dumps(found))
    part.rename(OUT)
    stopped.wait()
