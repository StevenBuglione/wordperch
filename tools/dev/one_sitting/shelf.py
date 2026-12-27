"""Fills the throwaway server through its own API: libraries, two readers, what they have read and noted, music and films.
Nothing here asks an AI, and the server has no AI account."""
from contextlib import closing
from datetime import datetime, timedelta
import json
import os
import re
import secrets
import shutil
import sqlite3
import time
from urllib.error import HTTPError, URLError
from urllib.request import ProxyHandler, Request, build_opener

from . import chat, place, words
from .books import BEES, LAMPS, LANTERN, STAIR
from .sounds import LONG, SERIES, SHOW

READERS = ("Alex", "Blair")
MUSIC, FILMS = "wordperch-music-files", "wordperch-video-files"
OPEN = build_opener(ProxyHandler({})).open


class Server:
    def __init__(self, folder, facts):
        self.folder, self.facts, self.origin = folder, facts, f"http://127.0.0.1:{facts['port']}"
        self.database = folder / "data/state/wordperch.sqlite3"

    def ask(self, path, who=None, body=None, *, method=None, headers=None):
        """The answer, and the session it hands out if there is one."""
        given = {"Origin": self.origin, "Content-Type": "application/json", **({"Cookie": who} if who else {}), **(headers or {})}
        request = Request(f"{self.origin}/api/v2/{path}", method=method or ("GET" if body is None else "POST"), headers=given,
                          data=None if body is None else json.dumps(body).encode())
        try:
            with OPEN(request, timeout=120) as reply:
                data = reply.read()
                session = "; ".join(line.split(";")[0] for line in reply.headers.get_all("Set-Cookie") or ())
                return (json.loads(data) if data[:1] in (b"{", b"[") else None), session
        except HTTPError as error:
            raise RuntimeError(f"{request.get_method()} {path}: {error.code} {error.read()[:300].decode(errors='replace')}") from None

    def answers(self):
        try:
            self.ask("setup")
            return True
        except RuntimeError:
            return True
        except (URLError, ConnectionError, TimeoutError):
            return False

    def until(self, what, look, seconds=240):
        ends = time.monotonic() + seconds
        while time.monotonic() < ends:
            if found := look():
                return found
            time.sleep(.5)
        raise RuntimeError(f"the server never {what}")

    def rows(self, sql, *values):
        with closing(sqlite3.connect(self.database, timeout=60)) as db, db:
            return db.execute(sql, values).fetchall()


def start(folder, facts):
    place.start(folder, facts, Server(folder, facts).answers)


def private(path, text):
    path.parent.mkdir(mode=0o700, exist_ok=True)
    path.unlink(missing_ok=True)
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as file:
        file.write(text)


def password():
    """Five words of the story, about 40 bits: easy to type on a phone and long enough for one afternoon."""
    known = sorted({word for text in words.NIGHT for word in re.findall(r"\b[a-z]{4,7}\b", text)})
    return "-".join(secrets.choice(known) for _ in range(5))


def write_sign_in(folder, facts):
    kept = json.loads((folder / "private/readers.json").read_text())
    lines = [f"WordPerch, build {facts['build']}, for one sitting. Everything here is made up and goes with `tools/dev/one-sitting down`.", "",
             f"On this computer: http://127.0.0.1:{facts['port']}/reader/"]
    if facts.get("address"):
        lines.append(f"On the phone:     {facts['address']}/reader/")
    lines += ["", *(f"{name + ':':8} {kept[name]}" for name in READERS), ""]
    private(folder / "private/sign-in.txt", "\n".join(lines))


def libraries(server, owner):
    """Two folder libraries. The files go into the server's own folder and are read from there."""
    for name, made in (("Books", "books"), ("Audiobooks", "recordings")):
        found, _ = server.ask("admin/libraries", owner, dict(name=name, provider="managed", location=name))
        library = next(one["id"] for one in found["libraries"] if one["name"] == name)
        shutil.copytree(server.folder / "made" / made, server.folder / "data/state/library-files" / name, dirs_exist_ok=True)
        server.ask(f"admin/libraries/{library}/scan", owner, {})


def readers(server, owner):
    kept, sessions = {}, {}
    for name in READERS:
        kept[name] = password()
        code = server.ask("admin/account-invitations", owner, dict(username=name))[0]["code"]
        _, sessions[name] = server.ask("auth/enroll", None, dict(username=name, password=kept[name], invitation=code))
    private(server.folder / "private/readers.json", json.dumps(kept))
    return sessions


class Desk:
    """One reader at the server, and the books by title."""

    def __init__(self, server, session):
        self.server, self.session = server, session
        self.id = self.ask("me")["id"]
        self.books = {}

    def ask(self, path, body=None, **more):
        return self.server.ask(path, self.session, body, **more)[0]

    def find(self, wanted):
        def look():
            rows, cursor = [], ""
            while cursor is not None:
                page = self.ask(f"books?limit=100{cursor}")
                rows += page["books"]
                cursor = f"&cursor={page['nextCursor']}" if page.get("nextCursor") else None
            self.books = {one["title"]: one["id"] for one in rows}
            return wanted <= set(self.books)
        self.server.until("listed every book", look)

    def text(self, title):
        """A book's chapters in order, as (href, text), once it is ready to read."""
        book = self.books[title]
        edition = self.server.until(f"prepared {title}", lambda: (self.ask(f"books/{book}/prepare", {}) or {}).get("editionId"))
        rows = self.server.rows("SELECT href, text FROM reading_resource WHERE edition_id=?", edition)
        return edition, sorted(rows, key=lambda row: [int(n) for n in re.findall(r"\d+", row[0])])

    def read(self, title, chapters, into=0.4):
        """Has read [chapters] whole and stands [into] the next one."""
        edition, parts = self.text(title)
        for n, (href, text) in enumerate(parts[:chapters + 1]):
            end = utf16(text) if n < chapters else int(utf16(text) * into)
            if end:
                self.server.rows("INSERT INTO confirmed_reading_range VALUES(?,?,?,0,?)", self.id, edition, href, end)
        href, text = parts[min(chapters, len(parts) - 1)]
        offset = int(utf16(text) * into) if chapters < len(parts) else utf16(text) - 1
        self.ask(f"editions/{edition}/progress", dict(href=href, offset=offset), method="PUT",
                 headers={"WordPerch-Reader": self.id, "Idempotency-Key": secrets.token_urlsafe(24), "If-None-Match": "*"})

    def note(self, title, chapter, quote, body=""):
        _, parts = self.text(title)
        href, text = parts[chapter - 1]
        begins = text.index(quote)
        begins, ends = utf16(text[:begins]), utf16(text[:begins + len(quote)])
        return self.ask(f"books/{self.books[title]}/notes", dict(href=href, start=begins, end=ends, quote=quote, body=body, chapter=chapter))

    def page(self, title, blocks, book=None):
        self.ask("me/notebook/pages", dict(operationId=secrets.token_hex(12), title=title, blocks=blocks,
                                           **({"book": self.books[book]} if book else {})))


def utf16(text):
    return len(text.encode("utf-16-le")) // 2


def alex(desk):
    for title, chapters in ((LAMPS, 12), (BEES, 2), (STAIR, 3), (LANTERN, 4)):
        desk.read(title, chapters)
        time.sleep(1.1)  # The book opened last stands first on Home, and places are kept to the second.
    ended = datetime.now() - timedelta(days=2)
    desk.ask("me/stats/finishes", dict(bookId=desk.books[LAMPS], to=int(ended.timestamp())))
    first = words.chapters_of_night(1)[0][1]
    desk.note(LANTERN, 1, "found one more than there should have been", "She counts to feel safe. Who tied it?")
    desk.note(LANTERN, 1, first[2].split("”")[0].split("“")[1])
    desk.note(LANTERN, 2, words.chapters_of_night(2)[1][1][0].split(".")[0])
    desk.note(LAMPS, 1, words.chapters_of_night(1, 6)[0][1][0].split(".")[0], "The first sentence says it all.")
    for quote, front, back in (("pale as straw", "What was odd about the spare rope?", "It was new, and tied by someone who didn’t know the harbour."),
                               ("two books", "How many books does the harbour master keep?", "Two. One is open to everyone."),
                               ("thirty-one of them", "How many steps go down to the water?", "Thirty-one. When Mara was a child there were thirty.")):
        chapter = next(n for n, (_, text) in enumerate(desk.text(LANTERN)[1], 1) if quote in text)
        desk.note(LANTERN, chapter, quote, f"{front}\n\n{back}\n\n#flashcard")
    desk.page("The river gate", [
        dict(kind="heading", text="What I know so far"),
        dict(kind="paragraph", text="Somebody oils the gate at night. The harbour master knows, and he won’t say who it is."),
        dict(kind="list", text="The rope is new."), dict(kind="list", text="The lantern was still warm."),
        dict(kind="checklist", text="Look again at the second book", fields=dict(checked=True)), dict(kind="checklist", text="Find out who bakes on Tuesdays"),
        dict(kind="table", fields=dict(cells=[["Who", "Where", "What they carry"], ["Mara", "The quay", "The lantern"], ["Jory", "The bakery", "Bread"]])),
        dict(kind="callout", text="The number of steps changes.")], LANTERN)
    desk.page("Bees in spring", [dict(kind="paragraph", text="Give them room before they ask for it."),
                                 dict(kind="ordered", text="Eggs"), dict(kind="ordered", text="Food"), dict(kind="ordered", text="Room")], BEES)
    # "Test me" makes its questions from the book itself, so there is nothing to prepare but a place far enough in.
    asked = desk.ask(f"books/{desk.books[LANTERN]}/test-me")["questions"]
    if len(asked) < 2:
        raise RuntimeError(f"Test me found {len(asked)} questions in {LANTERN}")


def blair(desk):
    desk.read("Low Water", 2)
    desk.note("Low Water", 1, words.chapters_of_night(1, 5)[0][1][0].split(".")[0], "Blair’s own note.")
    desk.page("Blair’s own page", [dict(kind="paragraph", text="Only Blair can see this.")])


def plugin(server, owner, desks, name, directory, readers_at):
    """Gets a plugin from the shelf the release brings along and shows it one folder."""
    offered = next(one for one in server.ask("admin/marketplace", owner)[0]["items"] if one["id"] == name)
    server.ask(f"admin/marketplace/{name}/get", owner, dict(version=offered["version"], permissions=offered["permissions"], allow=True))
    server.until(f"started {name}", lambda: any(one["id"] == name for one in server.ask("admin/plugins", owner)[0]["plugins"]))
    server.ask(f"admin/plugins/{name}/folders", owner, dict(directory=directory))
    wanted = [one.id for one in desks]

    def given():
        """Until the server knows the plugin's folder it answers this with 200 and keeps nobody."""
        sources = server.ask(f"admin/{readers_at}/sources/{name}/readers", owner, dict(readers=wanted), method="PUT")[0]["sources"]
        return any(one["id"] == name and set(wanted) <= set(one["readers"]) for one in sources)
    server.until(f"offered {directory} to the readers", given)


def music(server, owner, desks):
    plugin(server, owner, desks, MUSIC, "Music", "music")
    desk = desks[0]
    items = server.until("found the music", lambda: desk.ask(f"me/music/{MUSIC}/items?view=playlists").get("items"))
    recording = next(one["id"] for one in desk.ask("me/audiobooks")["audiobooks"] if one["title"] == f"{SERIES} 1")
    for book in (desk.books[LANTERN], recording):
        desk.ask(f"me/books/{book}/music", dict(on=True, set="music", source=MUSIC, item=items[0]["id"]), method="PUT")


def films(server, owner, desks):
    plugin(server, owner, desks, FILMS, "Films", "video")
    server.until("measured both episodes", lambda: measured(desks[0]))


def measured(desk):
    works = desk.ask("me/video")["works"]
    seasons = desk.ask(f"me/video/works/{works[0]['work']}")["seasons"] if works else []
    return [one for season in seasons for one in season["episodes"] if one.get("durationMs")][1:]


def fill(folder, facts, say):
    data = folder / "data"
    for one in (data / "state", data / "assets", data / "plugins", data / "home"):
        one.mkdir(parents=True)
    place.admin(folder, facts, "init-key")
    claim = place.admin(folder, facts, "claim").split()[-1]
    start(folder, facts)
    server = Server(folder, facts)
    _, owner = server.ask("setup/claim", None, dict(code=claim, name="One sitting"))
    private(folder / "private/owner.json", json.dumps(dict(session=owner)))
    say("Adding the books, the recordings and the two readers…")
    libraries(server, owner)
    desks = [Desk(server, session) for session in readers(server, owner).values()]
    made = {file.stem for file in (folder / "made/books").glob("*.epub") if file.stem in (LANTERN, STAIR, BEES, LAMPS, "Low Water")}
    for desk in desks:
        desk.find(made)
    series = {f"{SERIES} {n}" for n in (1, 2)} | ({LONG} if (folder / "made/recordings" / LONG).is_dir() else set())
    server.until("listed the recordings", lambda: series <= {one["title"] for one in desks[0].ask("me/audiobooks")["audiobooks"]})
    say("Preparing notes, cards, a quiz and a chat…")
    alex(desks[0])
    blair(desks[1])
    chat.prepare(desks[0], STAIR)
    say("Adding the music and the films…")
    music(server, owner, desks)
    films(server, owner, desks)
    shutil.rmtree(folder / "made")
    write_sign_in(folder, facts)
