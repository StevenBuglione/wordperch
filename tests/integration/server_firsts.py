"""Books added and first opened in the newer version, taken back to the older one and forward again: an EPUB with a table of
contents and a cover, a PDF, a recording with named chapters. And what build 291 brought: a project and a new reading (#80).

tests/integration/server_mixed.py runs this in its virtual machine. What a reader sees of each book before going back is what
they have to see after it.
"""
import hashlib
import shlex
import time
import zipfile
from pathlib import Path
from uuid import uuid4

from server_nights import call, done
from server_setup import API

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
FILES = {"harbour.epub": "contents/harbour-nav.epub", "sketches.pdf": "contents/nested.pdf", "tide.m4b": "audiobooks/tale.m4b"}
TIDE = "The Tide Book"


def with_cover(book, target):
    """The same EPUB with a picture it names as its cover. Only such a book in a folder has one."""
    with zipfile.ZipFile(book) as old, zipfile.ZipFile(target, "w") as new:
        for name in old.namelist():
            data = old.read(name)
            if name.endswith(".opf"):
                item = b'<item id="picture" href="picture.png" media-type="image/png" properties="cover-image"/></manifest>'
                data = data.replace(b"</manifest>", item)
                new.writestr(name.rpartition("/")[0] + "/picture.png", (FIXTURES / "covers/stays-cream-series-1.png").read_bytes())
            new.writestr(name, data)
    return target


def cover(machine, path):
    """The picture as it arrives, or how it was refused."""
    status, picture, *_ = machine.run(f"curl -s -b jar -o picture -w '%{{http_code}} ' {shlex.quote(API + path)} && sha256sum < picture").split()
    return status, picture if status == "200" else None


class Firsts:
    def __init__(self, server):
        self.server, self.machine = server, server.machine
        self.before = {book["id"] for book in self.books()}
        self.new, self.project, self.begun = {}, None, None

    def ask(self, method, path, body=None, headers=()):
        return done(self.machine, "jar", method, path, body, headers)

    def books(self):
        return self.ask("GET", "books")["books"]

    def arrives(self, work, seconds=420):
        for name, file in FILES.items():
            made = with_cover(FIXTURES / file, work / name) if name.endswith(".epub") else FIXTURES / file
            self.machine.send(made, f"Novels/{name}")
        end = time.monotonic() + seconds
        while len(new := [book for book in self.books() if book["id"] not in self.before]) < len(FILES):
            assert time.monotonic() < end, ("the new books never came", new)
            time.sleep(3)
        self.new = {book["title"]: book["id"] for book in new}
        assert len(self.new) == len(FILES), new

    def recording(self):
        return next((one["id"] for one in self.ask("GET", "me/audiobooks")["audiobooks"] if one["title"] == TIDE), None)

    def text(self, book):
        """The book as opening it gives it: every block with its words, or the pages of a PDF, and its contents."""
        edition = "editions/" + self.ask("POST", f"books/{book}/prepare", {})["editionId"]
        blocks = self.ask("GET", f"{edition}/manifest")["blocks"]
        words = [self.ask("GET", f"{edition}/blocks/{block['id']}")["text"] for block in blocks]
        status, layout = call(self.machine, "jar", "GET", f"{edition}/pages")
        contents = self.ask("GET", f"books/{book}/detail").get("contents") or []
        assert blocks and any(words), book
        return {"edition": edition, "blocks": [block["id"] for block in blocks],
                "words": hashlib.sha256("\n".join(words).encode()).hexdigest(), "length": sum(map(len, words)),
                "pages": len(layout["pages"]) if status == 200 else None,
                "contents": [entry["title"] for entry in contents], "cover": cover(self.machine, f"books/{book}/cover")}

    def heard(self):
        whole = self.ask("GET", "me/audiobooks/" + self.recording())
        part = f"me/audiobooks/{self.recording()}/parts/0"
        sound = self.machine.run(f"curl -s -b jar -H 'Range: bytes=0-999' {shlex.quote(API + part)} | sha256sum")
        return {"chapters": [chapter.get("title") for chapter in whole["chapters"]], "parts": len(whole["parts"]),
                "narrator": whole["audiobook"].get("narrator"), "sound": sound, "cover": whole["audiobook"]["cover"]}

    def seen(self):
        """Everything that must be the same before and after going back."""
        found = {}
        for title, book in self.new.items():
            if title != TIDE:
                found[title] = self.text(book)
            answer = self.ask("GET", "search?query=" + title.split()[-1])
            found[f"search {title}"] = book in [one["id"] for one in answer.get("books") or []]
        found[TIDE] = self.heard()
        texts = [one for one in found.values() if isinstance(one, dict) and "contents" in one]
        assert any(one["contents"] for one in texts), ("no book has names of chapters", texts)
        assert any(one["cover"][0] == "200" for one in texts), ("no book has a cover", texts)
        return found

    def knows_projects(self):
        return self.server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name IN ('ai_project', 'reading_start')") == [[2]]

    def makes_project(self):
        books = [book for title, book in self.new.items() if title != TIDE]
        status, made = call(self.machine, "jar", "POST", "me/ai/projects", {"name": "Harbours", "goal": "Compare them.", "books": books})
        assert status == 200, (status, made)
        self.project = made["id"]
        status, chat = call(self.machine, "jar", "POST", "me/ai/threads", {"mode": "ask", "project": self.project})
        assert status == 200 and chat["project"] == self.project, (status, chat)
        return self.projects()

    def projects(self):
        listed = self.ask("GET", "me/ai/projects")["projects"]
        return [(one["id"], one["name"], one.get("goal"), [book["id"] for book in one["books"]]) for one in listed]

    def chats(self):
        return self.server.wp.sql("SELECT id, project_id FROM ai_thread WHERE project_id IS NOT NULL ORDER BY id")

    def begins_again(self):
        """A new reading of one of the new books: read a way in, then again from the start."""
        book = next(id for name, id in self.new.items() if name != TIDE)
        edition = "editions/" + self.ask("POST", f"books/{book}/prepare", {})["editionId"]
        block = next(one for one in self.ask("GET", f"{edition}/manifest")["blocks"] if one["end"] - one["start"] > 60)
        self.begun = edition
        for offset, extra in ((block["start"] + 50, ()), (block["start"] + 10, ("WordPerch-New-Reading: true",))):
            status, saved = call(self.machine, "jar", "GET", f"{edition}/progress")
            held = saved.get("revision", 0) if status == 200 else 0
            self.ask("PUT", f"{edition}/progress", {"href": block["href"], "offset": offset},
                     (f"WordPerch-Reader: {self.server.reader.name}", f"Idempotency-Key: {uuid4()}",
                      f'If-Match: "{held}"' if held else "If-None-Match: *", *extra))
        starts = self.starts()
        assert starts, "no new reading was kept"
        return self.place(), starts

    def place(self):
        found = self.ask("GET", f"{self.begun}/progress")
        return found["href"], found["offset"]

    def starts(self):
        return self.server.wp.sql("SELECT edition_id, revision FROM reading_start ORDER BY 1")
