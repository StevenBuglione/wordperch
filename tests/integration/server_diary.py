"""What build 290 brought, taken on the trip between two versions: the order of a series of recordings, a reading diary, a
helper that is paused, and how far looking up an added book has come (#80).

tests/integration/server_mixed.py runs this in its virtual machine. ffmpeg writes the recordings' tags, as audiobook tools
do. No outside source is asked: what one would have answered goes into the database by hand.
"""
import json
import subprocess
import time
from pathlib import Path
from urllib.parse import quote
from uuid import uuid4

from server_nights import call, done

TALE = Path(__file__).resolve().parents[1] / "fixtures/audiobooks/tale.mp3"
SERIES = "The Perch"
RECORDINGS = {"Zinc": 1, "Amber": 2}
HEARD = 1200
DIARY = "reading-diary"


def records(machine, work):
    """A series of two recordings, whose order only the numbers in their files tell."""
    for title, number in RECORDINGS.items():
        file = work / f"{title}.mp3"
        subprocess.run(["ffmpeg", "-v", "error", "-i", TALE, "-map", "0:a", "-c", "copy", "-metadata", f"title={title}",
                        "-metadata", f"album={title}", "-metadata", "artist=A. Writer", "-metadata", f"series={SERIES}",
                        "-metadata", f"series-part={number}", file], check=True)
        machine.send(file, f"Novels/{title}.mp3")


def shelved(machine):
    """The series as its page shows it: each title with its number."""
    found = [one["id"] for one in done(machine, "jar", "GET", "series")["series"] if one["name"] == SERIES]
    if not found:
        return []
    page = done(machine, "jar", "GET", "series/" + quote(found[0], safe=""))
    return [(book["title"], book.get("number")) for book in page["books"]]


def printed(server):
    """The book that gets finished. The apps go on reading The Lantern, and a finished book has no Resume."""
    return next(book["id"] for book in done(server.machine, "jar", "GET", "books")["books"] if book["title"] == "The Quiet Orchard")


def knows_numbers(server):
    return server.wp.sql("SELECT count(*) FROM pragma_table_info('audiobook') WHERE name='series_number'") == [[1]]


def in_order(server, seconds=300):
    """By the numbers where this version reads them. An older one has both recordings, without a number or a promised order."""
    numbered = knows_numbers(server)
    wanted = list(RECORDINGS.items()) if numbered else sorted((title, None) for title in RECORDINGS)
    end = time.monotonic() + seconds
    while (found := shelved(server.machine) if numbered else sorted(shelved(server.machine))) != wanted:
        assert time.monotonic() < end, ("the order of the series", found)
        time.sleep(3)


def place(server):
    held = {one["title"]: one["id"] for one in done(server.machine, "jar", "GET", "me/audiobooks")["audiobooks"]}
    return "me/audiobooks/" + held["Zinc"]


def listens(server, at):
    """Zinc is heard up to here."""
    here = place(server)
    status, before = call(server.machine, "jar", "GET", here + "/place")
    revision = before.get("revision", 0) if status == 200 else 0
    whole = done(server.machine, "jar", "GET", here)
    done(server.machine, "jar", "PUT", here + "/place", {"version": whole["version"], "part": 0, "atMs": at},
         (f"WordPerch-Reader: {server.reader.name}", f"Idempotency-Key: {uuid4()}",
          f'If-Match: "{revision}"' if revision else "If-None-Match: *"))
    heard(server, at)


def heard(server, at):
    found = done(server.machine, "jar", "GET", place(server) + "/place")
    assert found["atMs"] == at, found


def helpers(server):
    """The page of all helpers, which one of them must never be able to break."""
    return {one["example"]: one for one in done(server.machine, "jar", "GET", "me/helpers")["helpers"]}


def knows_diaries(server):
    return any(one["id"] == DIARY for one in done(server.machine, "jar", "GET", "me/helpers")["examples"])


def keeps_a_diary(server):
    ask = lambda method, path, body: done(server.machine, "jar", method, path, body)
    wanted = {"example": DIARY, "changes": [], "zone": "America/New_York"}
    preview = ask("POST", "me/helpers/preview", wanted)
    return ask("POST", "me/helpers", {**wanted, "fingerprint": preview["fingerprint"], "operationId": str(uuid4())})["id"]


def pauses(server, example):
    done(server.machine, "jar", "PATCH", "me/helpers/" + helpers(server)[example]["id"], {"on": False})
    assert helpers(server)[example]["state"] == "paused"


def written(server, diary, seconds=300):
    """The page the diary writes when the reader marks a book as finished. A finish on an earlier day doesn't reach it."""
    done(server.machine, "jar", "PUT", f"me/books/{printed(server)}/marks", {"finished": True})
    end = time.monotonic() + seconds
    while True:
        card = done(server.machine, "jar", "GET", "me/helpers/" + diary)["card"]
        page = card.get("diary", {}).get("page")
        if page:
            break
        assert time.monotonic() < end, card
        time.sleep(3)
    return on_paper(server, page)


def on_paper(server, page):
    whole = done(server.machine, "jar", "GET", "me/notebook/pages/" + page)
    lines = [block["text"] for block in whole["blocks"]]
    assert lines, whole
    return {"page": page, "lines": lines}


LOOKED_UP = "SELECT book, state, asked FROM book_lookup ORDER BY book"
CHOSEN = "SELECT book, source, outcome, records FROM book_answer WHERE chosen=1 ORDER BY book"


def looks_up(server):
    """A person was asked about one book and said which it is."""
    sql = server.wp.sql
    record = json.dumps([{"title": "The Lantern", "authors": ["A. Writer"]}]).replace("'", "''")
    sql("INSERT INTO source_state(source,name,enabled) VALUES('made-up','Made up',0) ON CONFLICT DO NOTHING")
    sql("INSERT INTO book_lookup(connection_id,book,state,asked) SELECT 'native-folders',id,'certain',1 FROM folder_entry ORDER BY id LIMIT 1")
    sql("INSERT INTO book_answer(connection_id,book,source,outcome,records,chosen,source_version,shape,asked_at,again_at) "
        f"SELECT 'native-folders',id,'made-up','found','{record}',1,'1',1,1800000000,4000000000 FROM folder_entry ORDER BY id LIMIT 1")
    found = looked_up(server)
    assert all(found.values()), found
    return found


def looked_up(server):
    return {"how far": server.wp.sql(LOOKED_UP), "what was chosen": server.wp.sql(CHOSEN)}
