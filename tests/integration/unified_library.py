"""Two independent loopback catalogues with the same external identifiers."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
from contextlib import contextmanager
from hashlib import sha256
from http.server import ThreadingHTTPServer
from threading import Thread
from time import monotonic, sleep
from uuid import uuid4

from flutter_folder_library import FIXTURE, reader
from flutter_independent_accounts import standalone
from intelligence_demo import PNG, ComparisonBooks, series_detail


class Source(ComparisonBooks):
    def do_GET(self):
        sleep(self.server.wait)
        if self.server.down:
            return self.unavailable()
        key = self.headers.get("x-api-key")
        if key not in self.server.keys:
            self.send_error(401)
            return
        row = self.server
        path = self.path.partition("?")[0]
        if path == "/api/Server/server-info-slim":
            return self.send_json({"installId": "fixture-" + row.name})
        if path == "/api/Series/v2":
            return self.send_json(
                [
                    {
                        "id": 1,
                        "libraryId": 1,
                        "name": row.name,
                        "sortName": row.name,
                        "created": "2026-01-01T00:00:00",
                        "lastChapterAdded": "2026-01-03T00:00:00",
                        "lastFolderScanned": "2026-01-03T00:00:00",
                        "wordCount": 50,
                        "pages": 5,
                    }
                ]
            )
        if path == "/api/Series/1":
            return self.send_json({"id": 1, "libraryId": 1, "name": row.name})
        if path == "/api/Series/series-detail":
            chapter = {
                "id": 1,
                "title": row.name,
                "titleName": row.name,
                "pages": 5,
                "pagesRead": 0,
                "writers": [{"id": 1, "name": row.name + " Writer"}],
                "ageRating": 0,
                "language": "en",
                "files": [{"extension": ".epub"}],
                "createdUtc": "2026-01-02T00:00:00",
            }
            return self.send_json(series_detail([(None, chapter)]))
        if path.startswith("/api/Image/"):
            data = PNG + row.name.encode()
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        return super().do_GET()


@contextmanager
def upstream(name):
    with ThreadingHTTPServer(("127.0.0.1", 0), Source) as server:
        server.down = False
        server.wait = 0
        server.keys = {"synthetic-admin", "synthetic-reader", "synthetic-other"}
        server.name = name
        server.epub = FIXTURE["epub"]("urn:book:" + name, name, name + " Writer")
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield server
        finally:
            server.shutdown()


def add(wp, owner, server):
    wp.add_plugin("wordperch-kavita", owner)
    body = {
        "provider": "kavita",
        "location": f"http://127.0.0.1:{server.server_port}",
        "name": server.name,
        "credential": "synthetic-admin",
        "readerAccounts": True,
    }
    rows = wp.request("admin/libraries", session=owner, body=body, status=201)[0][
        "libraries"
    ]
    return next(r["id"] for r in rows if r["name"] == server.name)


def account(source):
    return "me/libraries/" + source.removeprefix("member-")


def link(wp, session, source, key="synthetic-reader"):
    result = wp.request(
        account(source), method="PUT", session=session, body={"secret": key}
    )[0]
    assert key not in str(result)
    assert any(
        row["id"] == source[7:] and row["state"] == "linked"
        for row in result["libraries"]
    )


def books(wp, session, titles):
    # A new library's shelf fills after its first reading. That takes under two seconds, but every answer waits its turn
    # on a busy builder. A reading that fails is tried again after 120 seconds, so this still catches one.
    deadline = monotonic() + 60
    while True:
        shelf = wp.request("books", session=session, timeout=60)[0]
        rows = {b["title"]: b["id"] for b in shelf["books"]}
        if set(rows) == set(titles):
            return rows
        assert monotonic() < deadline, (rows, titles)
        sleep(0.3)


def annotate(wp, session, book, source, edition):
    quote = FIXTURE["READING"]["resources"][0]["sections"][0]["paragraphs"][0][:20]
    body = {
        "id": str(uuid4()),
        "body": source,
        "quote": quote,
        "href": "chapter-1.xhtml",
        "start": 0,
        "end": len(quote),
        "chapter": 1,
    }
    wp.request("books/" + book + "/notes", session=session, body=body, status=201)
    profile = wp.request("me", session=session)[0]
    path = "editions/" + edition + "/progress"
    wp.request(
        path,
        method="PUT",
        session=session,
        body={"href": "chapter-1.xhtml", "offset": 35},
        extra_headers={
            "WordPerch-Reader": profile["id"],
            "Idempotency-Key": str(uuid4()),
            "If-None-Match": "*",
        },
    )
    return path


def notes(wp, reader, book):
    return {
        note["body"]
        for note in wp.request("books/" + book + "/notes", session=reader)[0]["notes"]
    }


def reversible(wp, owner, alice, rows):
    path = "admin/works/decisions"
    a, b = rows.values()
    wp.request(path, session=owner, body={"a": a, "b": b, "same": True}, status=204)
    [work] = wp.request("books", session=alice)[0]["books"]
    assert notes(wp, alice, work["id"]) == set(rows)
    wp.request(path + "/" + a + "/" + b, session=owner, method="DELETE", status=204)
    assert books(wp, alice, list(rows)) == rows
    for title, book in rows.items():
        assert notes(wp, alice, book) == {title}
    print("Group and split retained both originals")


def study(wp, session, book):
    path = f"books/{book}/intelligence/"
    plan = wp.request(
        path + "prepare",
        session=session,
        body={"mode": "quiz", "choice": "source", "operationId": str(uuid4())},
    )[0]
    body = {k: plan[k] for k in ("operationId", "preparationId")}
    events = wp.request(path + "run", session=session, body=body, binary=True)[
        0
    ].splitlines()
    started = json.loads(events[-1])
    assert started.get("questions"), str(started)[:530]
    return started


def transfer(wp, invite, owner, state, a, b):
    b.epub = a.epub
    first = add(wp, owner, a)
    alice = reader(wp, "Alex", invite)
    link(wp, alice, first)
    book = books(wp, alice, [a.name])[a.name]
    opened = wp.request("books/" + book + "/prepare", body={}, session=alice)[0]
    card = "Which color is the bird?\n\nIt is red.\n\n#flashcard"
    progress = annotate(wp, alice, book, card, opened["editionId"])
    wp.request("books/" + book + "/read-to-place", session=alice, body={})
    quiz = study(wp, alice, book)
    wp.request(
        "admin/libraries/" + first, session=owner, method="DELETE", status=(200, 204)
    )
    link(wp, alice, add(wp, owner, b))
    other = books(wp, alice, [b.name])[b.name]
    new = wp.request("books/" + other + "/prepare", body={}, session=alice)[0]
    assert new["editionId"] == opened["editionId"], (new, opened)
    assert books(wp, alice, [b.name])[b.name] == book
    assert wp.request(progress, session=alice)[0]["offset"] == 35
    assert notes(wp, alice, book) == {card}
    saved = wp.request(f"books/{book}/study", session=alice, body={"mode": "progress"})[
        0
    ]
    assert saved["record"]["total"] == len(quiz["questions"])
    grade = {
        "mode": "grade",
        "session": quiz["session"],
        "index": 0,
        "picks": quiz["questions"][0]["correct"],
    }
    feedback = wp.request(
        f"books/{book}/study", session=alice, body=grade, binary=True
    )[0]
    result = json.loads(feedback.splitlines()[-1])
    assert (
        result.get("results") == [True] and result.get("session") == quiz["session"]
    ), str(result)[-440:]
    print("Cross-source move retains edition, progress, study and notes")


def check(wp, invite, owner, state, a, b):
    first = add(wp, owner, a)
    second = add(wp, owner, b)
    alice = reader(wp, "Alex", invite)
    link(wp, alice, first)
    link(wp, alice, second)
    rows = books(wp, alice, [a.name, b.name])
    print("Both independent libraries visible")
    shelves = wp.request("me/shelves", session=alice)[0]["libraries"]
    assert {row["id"] for row in shelves} == {
        "@" + i[7:] + "/1" for i in (first, second)
    }, shelves
    search = wp.request("search?query=North", session=alice)[0]
    assert [row["id"] for row in search["books"]] == [rows[a.name]], search
    from urllib.parse import quote

    authors = wp.request("authors", session=alice)[0]
    assert {item["name"] for item in authors["authors"]} == {
        "North Writer",
        "South Writer",
    }
    home = wp.request("home", session=alice)[0]
    assert "North" in str(home) and "South" in str(home), str(home)[:500]
    filtered = wp.request("home?query=South", session=alice)[0]
    # A library that is still being read is named in the notice, whatever Home is filtered by.
    found = {name: value for name, value in filtered.items() if name != "arrivingFrom"}
    assert b.name in str(found) and a.name not in str(found), str(found)
    for member, instance in [(first, a), (second, b)]:
        person = "@" + member[7:] + "/1"
        author = wp.request("authors/" + quote(person, safe=""), session=alice)[0]
        assert instance.name + " Writer" in str(author), str(author)[:350]
    print("Scoped shelves, search, authors and home passed")
    assert len(set(rows.values())) == 2
    progress = {}
    for source in (a, b):
        work = "books/" + rows[source.name]
        cover = wp.request(work + "/cover", session=alice, binary=True)[0]
        assert cover == PNG + source.name.encode(), cover[-10:]
        prepared = wp.request(work + "/prepare", body={}, session=alice)[0]
        assert prepared["sourceSha256"] == sha256(source.epub).hexdigest()
        progress[source.name] = annotate(
            wp, alice, rows[source.name], source.name, prepared["editionId"]
        )
    print("Cover and download routes isolated")
    reversible(wp, owner, alice, rows)
    arranged = wp.request(
        "admin/libraries/order",
        session=owner,
        method="PUT",
        body={"ids": [second, first]},
    )[0]["libraries"]
    assert [item["id"] for item in arranged] == [second, first]
    a.down = True
    assert books(wp, alice, [b.name])[b.name] == rows[b.name]
    a.down = False
    wp.request(
        "admin/libraries/" + first, session=owner, method="DELETE", status=(200, 204)
    )
    books(wp, alice, [b.name])
    assert add(wp, owner, a) == first
    assert books(wp, alice, [a.name, b.name]) == rows
    print("Offline, removed and restored sources passed")
    invitation = wp.request(
        "admin/account-invitations", session=owner, body={"username": "Blair"}
    )[0]["code"]
    bob = reader(wp, "Blair", invitation)
    link(wp, bob, second, "synthetic-other")
    books(wp, bob, [b.name])
    wp.request("books/" + rows[a.name] + "/cover", session=bob, binary=True, status=404)
    principal = wp.request("me", session=bob)[0]["id"]
    link(wp, bob, first, "synthetic-other")
    books(wp, bob, [a.name, b.name])
    limited = wp.request(
        "admin/readers/" + principal + "/permissions",
        session=owner,
        method="PUT",
        body={"libraries": ["@" + second[7:] + "/1"]},
    )[0]
    assert len(limited["libraries"]) == 2, limited
    books(wp, bob, [b.name])
    assert not wp.request("search?query=North", session=bob)[0]["books"]
    wp.request("books/" + rows[a.name] + "/prepare", session=bob, body={}, status=404)
    path = "admin/works/decisions"
    wp.request(
        path,
        session=owner,
        body={"a": rows[a.name], "b": rows[b.name], "same": True},
        status=204,
    )
    wp.request(progress[a.name], session=bob, status=404)
    wp.request(progress[b.name], session=bob, status=204)
    assert "North" not in str(wp.request("home", session=bob)[0])
    wp.request(
        path + "/" + rows[a.name] + "/" + rows[b.name],
        session=owner,
        method="DELETE",
        status=204,
    )
    wp.request(account(second), session=alice, method="DELETE")
    books(wp, alice, [a.name])
    books(wp, bob, [b.name])
    print("Two readers and unlink isolation passed")


def regroup(wp, invite, owner, state):
    alice = reader(wp, "Alex", invite)
    wp.request(
        "admin/libraries",
        session=owner,
        body={"name": "Family", "provider": "managed", "location": "Books"},
        status=201,
    )
    folders = wp.request("admin/libraries", session=owner)[0]["libraries"]
    folder = "admin/libraries/" + folders[0]["id"]
    directory = state / "library-files" / "Books"
    directory.mkdir(exist_ok=True, parents=True)
    for title in ("East", "West"):
        (directory / (title + ".epub")).write_bytes(
            FIXTURE["epub"]("urn:example:" + title, title, "Reader")
        )
    wp.request(folder + "/scan", session=owner, body={})
    original = books(wp, alice, ["East", "West"])
    opened = wp.request(
        "books/" + original["East"] + "/prepare", session=alice, body={}
    )[0]
    progress = annotate(wp, alice, original["East"], "A note", opened["editionId"])
    entries = wp.request(folder + "/entries", session=owner)[0]
    for row in entries:
        edit = {
            "title": row["metadata"]["title"],
            "authors": ["Reader"],
            "series": "Directions",
        }
        wp.request(
            folder + "/entries/" + row["id"],
            method="PUT",
            session=owner,
            body={"correction": edit},
        )
        assert books(wp, alice, original) == original
    assert wp.request(progress, session=alice)[0]["offset"] == 35
    assert notes(wp, alice, original["East"]) == {"A note"}
    print("Reorganizing the series kept both book identities and the original position")


if __name__ == "__main__":
    with standalone() as context:
        regroup(*context)
    with standalone() as context, upstream("North") as a, upstream("South") as b:
        check(*context, a, b)
    with standalone() as context, upstream("North") as a, upstream("South") as b:
        transfer(*context, a, b)
