#!/usr/bin/env python3
"""The notes trial: real notes from Claude and ChatGPT, on the four made-up books and nothing else (#330).

    tools/dev/intelligence-lab notes rehearse          every session with both programs' stand-ins, in a throwaway folder
    tools/dev/intelligence-lab notes copy              copies the lab's database and plugins, before a newer server updates them
    tools/dev/intelligence-lab notes renew-owner       a new session for the lab's made-up owner, when the old one ran out
    tools/dev/intelligence-lab notes status            is each program signed in, and how many requests are left
    tools/dev/intelligence-lab notes run codex --sessions the-last-bell-short --approved     these sessions, live
    ... run codex --sessions the-salt-road-long --again you --approved     once more, from the notebook as it was then

It uses the live-chat lab's own server, sandbox and sign-ins (chat_lab.py), with tidying on. A session puts one made-up
book on the shelf, with what its reader left behind, and waits for the server to tidy by itself. Only one book has
anything to tidy at a time.

The approval of December 23, 2026 covers 20 requests across both programs, at most 12 of them to Claude. notes-trial.json
in the lab's folder counts every start of a program before it can happen, and every further call to its provider that the
program shows. One past either number is refused, and a program that starts without being counted ends the server.

Any word about limits, terms or payment ends the trial, and so does any failed answer. One thing doesn't: the owner knows
that Claude warns of a limit while it still answers, and allowed that. Paid extra usage is never used: the trial ends if
Claude says it is, and before it could be. Nothing is tried again by itself.

It keeps the answers whole, since the books are made up. It never reads, copies or prints a sign-in.
See docs/v2.0/intelligence/provider-lab.md.
"""
import argparse
import base64
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from uuid import NAMESPACE_URL, uuid4, uuid5

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tools/dev"), str(ROOT / "tests/integration")]
import lab_state  # noqa: E402
import chat_lab  # noqa: E402
import chat_lab_build as built  # noqa: E402
from chat_lab import PROGRAMS, Refused, private, require, wait_until  # noqa: E402
from chat_lab_frames import Frames, Tap  # noqa: E402

LIMIT = 20
MOST = {"codex": LIMIT, "claude": 12}
NEARLY_FULL = .97
BOOKS = ("the-last-bell", "on-small-repairs", "the-salt-road", "the-patient-map")
FIXTURES = ROOT / "tests/fixtures/notebook-tidy"
HOUR = 3600
SHORTEST_CHAPTER = 1000
STARTS_WITHIN, ANSWERS_WITHIN = 200, 600
# A program or its provider says this when it is about to stop answering, or wants something from the owner.
WARNING = re.compile(r"\b(rate.?limit|usage limit|limit reached|quota|too many requests|429|terms|billing|payment|credits?|"
                     r"upgrade|subscription|overage|suspended)\b", re.IGNORECASE)
OWNERS = {"admin_session", "admin_session_device", "admin_account", "admin_approval", "admin_trusted_device",
          "account_invitation", "bootstrap_challenge", "installation_audit"}
TABLES = ("notebook_page", "notebook_block", "notebook_link", "notebook_source", "notebook_change", "notebook_change_page")


def sessions():
    """Every session of every book, in the order a reader comes to them: its name, its book and what was left behind."""
    found = []
    for name in BOOKS:
        book = json.loads((FIXTURES / f"{name}.json").read_text())
        for at, session in enumerate(book["sessions"]):
            found.append({"name": f"{name}-{session['length']}", "book": name, "at": at, "told": book, **session})
    return found


# ---- Twenty and no more ----

class Ledger:
    """Every request of the trial, on disk before it can be sent."""

    def __init__(self, folder):
        self.file = folder / "notes-trial.json"
        self.lock = threading.Lock()

    def entries(self):
        return json.loads(self.file.read_text()) if self.file.exists() else []

    def used(self, program=None):
        return sum(1 + one["further"] for one in self.entries() if program in (None, one["program"]))

    def spent(self, program):
        """Why no more may be sent, or None."""
        if self.used() >= LIMIT:
            return f"The approval covers {LIMIT} requests and {self.used()} were made"
        if self.used(program) >= MOST[program]:
            return f"The approval covers {MOST[program]} requests to {PROGRAMS[program]} and {self.used(program)} were made"
        return None

    def reserve(self, program, session):
        with self.lock:
            held = self.entries()
            spent = self.spent(program)
            require(not spent, f"{spent}. This one is refused")
            require(not any((one["program"], one["session"]) == (program, session) for one in held),
                    f"{PROGRAMS[program]} was already asked about {session}")
            held.append({"program": program, "session": session, "at": int(time.time()), "further": 0})
            private(self.file, json.dumps(held, indent=2))

    def further(self):
        """Counts one more call inside the last start. False when it is one too many."""
        with self.lock:
            held = self.entries()
            within = not self.spent(held[-1]["program"])
            held[-1]["further"] += 1
            private(self.file, json.dumps(held, indent=2))
            return within


# ---- What the program says ----

class Heard(Frames):
    """One start of a program: its frames as they came, the calls to its provider that it shows, and any warning."""

    trial = None

    def __init__(self, program, secret):
        super().__init__(program, secret)
        self.raw, self.limits, self.replies, self.answer, self.said = [], [], 0, None, None

    def line(self, text, at):
        """A frame this can't read ends the trial: a call or a warning could pass unseen."""
        try:
            self._line(text, at)
        except Exception as why:
            self.trial.unread(f"{type(why).__name__}: {why}")

    def _line(self, text, at):
        super().line(text, at)
        try:
            frame = json.loads(text)
        except ValueError:
            return
        if not isinstance(frame, dict):
            return
        self.raw.append(frame)
        if self.called_again(frame):
            self.trial.further(self)
        if frame.get("type") == "rate_limit_event":
            self.limits.append(frame.get("rate_limit_info"))
        if why := warning(self.program, frame):
            self.trial.warned(why)
        self._answer(frame)

    def called_again(self, frame):
        """Whether this frame shows one more call to the provider than the start itself."""
        if self.program == "claude":
            # Its first frame, ui_invalidate, has an event too, and that one is a text.
            if frame.get("type") == "stream_event" and frame["event"].get("type") == "message_start":
                self.replies += 1
                return self.replies > 1
            return False
        item = frame.get("item") or {}
        looked = frame.get("type") == "item.completed" and item.get("type") == "mcp_tool_call"
        return looked or frame.get("type") == "error"

    def _answer(self, frame):
        if self.program == "claude" and frame.get("type") == "result":
            self.answer, self.said = frame.get("structured_output") or self.answer, frame.get("result")
        if self.program == "claude" and frame.get("type") == "assistant":
            # The server may end the program on this, before it sends a result.
            for part in frame["message"].get("content") or []:
                if part.get("type") == "tool_use" and part.get("name") == "StructuredOutput":
                    self.answer = part.get("input")
        item = frame.get("item") or {}
        if self.program == "codex" and frame.get("type") == "item.completed" and item.get("type") == "agent_message":
            self.said = item.get("text")
            try:
                self.answer = json.loads(self.said)
            except (TypeError, ValueError):
                self.answer = None


def warning(program, frame):
    """What a frame says about limits, terms, payment or a failure. None for an ordinary frame."""
    kind = frame.get("type")
    if kind == "rate_limit_event":
        info = frame.get("rate_limit_info") or {}
        full = info.get("utilization") or 0
        paid_next = info.get("overageEnabled") and (full / 100 if full > 1.5 else full) >= NEARLY_FULL
        still_answers = info.get("status") == "allowed" or (program, info.get("status")) == ("claude", "allowed_warning")
        if still_answers and not info.get("isUsingOverage") and not paid_next:
            return None
        return f"{PROGRAMS[program]} sent a notice about a limit: {json.dumps(info)}"
    error = frame.get("error") if isinstance(frame.get("error"), str) else (frame.get("error") or {}).get("message")
    if kind in ("error", "turn.failed"):
        return f"{PROGRAMS[program]} reported: {error or frame.get('message') or kind}"
    if kind == "result" and (frame.get("is_error") or frame.get("subtype") != "success"):
        return f"{PROGRAMS[program]} ended with {frame.get('subtype')}: {str(frame.get('result'))[:300]}"
    if kind == "item.completed" and (frame.get("item") or {}).get("type") == "error":
        return f"{PROGRAMS[program]} reported: {frame['item'].get('message')}"
    if kind == "system" and WARNING.search(json.dumps(frame.get("message") or frame.get("text") or "")):
        return f"{PROGRAMS[program]} said: {str(frame.get('message') or frame.get('text'))[:300]}"
    return None


# ---- The lab with tidying on ----

class NotesLab(chat_lab.Lab):
    tidying = False
    standing_in = False

    def environment(self):
        return super().environment() | ({"WORDPERCH_NOTEBOOK_TIDYING": "on"} if self.tidying else {})

    def call(self, path, *, timeout=300, **more):
        """With patience for a busy machine. Nothing here is sent again if it takes too long."""
        return super().call(path, timeout=max(timeout, 300), **more)

    def database(self):
        return closing(sqlite3.connect(self.folder / "db/wordperch.sqlite3", timeout=30))

    def copy(self):
        """The database and the plugins as they are, so an earlier lab can still use them. Sign-ins stay where they are."""
        out = self.folder / "before-notes-trial"
        require(not out.exists(), f"{out} already holds a copy")
        out.mkdir(mode=0o700)
        with self.database() as db, closing(sqlite3.connect(out / "wordperch.sqlite3")) as copied:
            db.backup(copied)
            [(schema,)] = copied.execute("SELECT version FROM flyway_schema_history ORDER BY installed_rank DESC LIMIT 1").fetchall()
            [(whole,)] = copied.execute("PRAGMA integrity_check").fetchall()
        shutil.copytree(self.folder / "plugins", out / "plugins", symlinks=True)
        return out, schema, whole

    def only_made_up(self):
        """Refuses anything but the lab's own state: its folder, its owner, its one reader and the made-up books."""
        lab, env = self.folder.resolve(), self.environment()
        require(self.standing_in or lab == lab_state.profile("chat").resolve(), f"{lab} isn't the lab's folder")
        for name in ("HOME", "WORDPERCH_STATE_DIR", "WORDPERCH_ASSETS_DIR", "WORDPERCH_PLUGINS_DIR", "WORDPERCH_KEY_FILE"):
            require(Path(env[name]).resolve().is_relative_to(lab), f"{name} is outside the lab's folder")
        file = self.folder / "db/wordperch.sqlite3"
        require(file.is_file() and not file.is_symlink(), "The lab has no database of its own")
        with self.database() as db:
            [(owner,)] = db.execute("SELECT owner FROM installation").fetchall()
            readers = db.execute("SELECT count(*) FROM library_reader").fetchone()[0]
            titles = {title for (title,) in db.execute("SELECT title FROM catalog_book")}
        require(owner == "Lab owner" and readers == 1, "This isn't the lab's made-up owner and reader")
        require(titles <= {"The Lantern", *(one["told"]["title"] for one in sessions())}, "The lab holds a book that isn't made up")

    def sizes(self):
        """How many rows each table holds, but for those a renewed owner may change."""
        with self.database() as db:
            names = [name for (name,) in db.execute("SELECT name FROM sqlite_master WHERE type='table'") if name not in OWNERS]
            return {name: db.execute(f'SELECT count(*) FROM "{name}"').fetchone()[0] for name in names}

    def renew_owner(self):
        """A new session for the made-up owner. The code goes from the server's own command straight into its claim."""
        require((self.folder / "before-notes-trial").is_dir(), "Copy the lab's database first: notes copy")
        self.only_made_up()
        try:
            self.owners("admin/agent-runtime")
        except Refused as why:
            require("owner_required" in str(why), str(why))
        else:
            raise Refused("The lab's owner is still signed in. Nothing to renew")
        before = self.sizes()
        _, owner = self.call("setup/claim", body={"code": self._admin("recover", self.environment()), "name": "Lab owner"})
        self.keep(owner=owner)
        after = self.sizes()
        changed = sorted(name for name in before if after[name] < before[name] or name == "credential_audit" and after[name] != before[name])
        require(not changed, f"Renewing the owner also changed {', '.join(changed)}")
        return {program: self.status(program) for program in PROGRAMS}

    def stop(self):
        """Ends the server and everything it started, at once."""
        if self.server and self.server.poll() is None:
            self.server.kill()
        subprocess.run([self.podman, "rm", "--all", "--force", "--time", "0"], capture_output=True)

    def reader_id(self, db):
        [(reader, source)] = db.execute("SELECT id, connection_id FROM library_reader").fetchall()
        return reader, source

    def choose(self, program):
        """The reader's one choice of who answers, as Settings keeps it."""
        with self.database() as db, db:
            reader, _ = self.reader_id(db)
            settings = json.dumps({"defaultModel": f"account:{program}"})
            db.execute("INSERT INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?) ON CONFLICT(principal_id) "
                       "DO UPDATE SET revision=revision+1, settings=excluded.settings", (reader, settings))

    def quiet(self):
        """Nobody has stopped reading, so nothing is due to be tidied."""
        with self.database() as db, db:
            db.execute("DELETE FROM reading_checkpoint")

    def result(self, program, session, again=None):
        return self.folder / "results" / f"notes-{program}-{session}{f'-{again}' if again else ''}.json"

    def _as_it_was(self, db, reader, program, session, book):
        """The notebook and the book as this session found them the first time, to try it again with nothing else changed."""
        db.execute("PRAGMA defer_foreign_keys=ON")
        db.execute("DELETE FROM confirmed_reading_range WHERE principal_id=? AND edition_id=?", (reader, book))
        same = [one for one in sessions() if one["book"] == session["book"]]
        for scrap in (scrap for one in same if one["at"] >= session["at"] for scrap in one["scraps"]):
            if asked := scrap.get("asked"):
                db.execute("DELETE FROM ai_place WHERE subject='message' AND subject_id IN (SELECT m.id FROM ai_message m "
                           "JOIN ai_thread t ON t.id=m.thread_id WHERE t.book_id=? AND m.text=?)", (book, asked))
                db.execute("DELETE FROM ai_message WHERE text=? AND thread_id IN (SELECT id FROM ai_thread WHERE book_id=?)", (asked, book))
                db.execute("DELETE FROM ai_thread WHERE book_id=? AND NOT EXISTS (SELECT 1 FROM ai_message WHERE thread_id=ai_thread.id)", (book,))
            else:
                db.execute("DELETE FROM reader_note WHERE principal_id=? AND book_id=? AND quote=? AND body=?",
                           (reader, book, scrap.get("quote") or "", scrap.get("note") or ""))
        for table in ("notebook_change", "notebook_page"):
            db.execute(f"DELETE FROM {table} WHERE principal_id=?", (reader,))
        if session["at"]:
            before = json.loads(self.result(program, same[session["at"] - 1]["name"]).read_text())["rows"]
            for table in TABLES:
                for row in before[table]:
                    names = ",".join(f'"{name}"' for name in row)
                    db.execute(f"INSERT INTO {table}({names}) VALUES({','.join('?' * len(row))})", tuple(row.values()))

    def leave(self, program, session, again=None):
        """Puts what this session left behind on the shelf, an hour ago, and gives the book's identifier."""
        told, now = session["told"], int(time.time())
        book = str(uuid5(NAMESPACE_URL, f"notes-trial/{program}/{session['book']}"))
        texts = ["\n".join(chapter) for chapter in told["chapters"]]
        with self.database() as db, db:
            db.execute("PRAGMA foreign_keys=ON")
            reader, source = self.reader_id(db)
            if again:
                self._as_it_was(db, reader, program, session, book)
                self._a_day_passes(db)
            elif session["at"] == 0:
                for table in ("notebook_change", "notebook_page"):
                    db.execute(f"DELETE FROM {table} WHERE principal_id=?", (reader,))
                self._shelve(db, source, book, told, texts)
            else:
                self._a_day_passes(db)
            hrefs = [f"c{number}.xhtml" for number in range(1, len(texts) + 1)]
            for href, text in list(zip(hrefs, texts))[:session["upTo"]]:
                db.execute("INSERT OR IGNORE INTO confirmed_reading_range VALUES(?,?,?,0,?)", (reader, book, href, units(text)))
            for at, scrap in enumerate(session["scraps"]):
                left = now - HOUR + 20 * at
                href, text = hrefs[scrap["chapter"] - 1], texts[scrap["chapter"] - 1]
                self._scrap(db, reader, book, told["title"], scrap, (href, text), left)
            last = session["upTo"] - 1
            db.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) "
                       "VALUES(?,?,?,?,1,?) ON CONFLICT DO UPDATE SET href=excluded.href, utf16_offset=excluded.utf16_offset, "
                       "revision=revision+1, saved_at=excluded.saved_at",
                       (reader, book, hrefs[last], units(texts[last]), now - HOUR))
        return book

    def _a_day_passes(self, db):
        """Moves all that happened in the lab a day back. The server tidies a book again only after a later stop."""
        db.execute("UPDATE server_job SET created_at=created_at-86400, started_at=started_at-86400, "
                   "finished_at=finished_at-86400 WHERE kind='notebook_tidy'")
        db.execute("UPDATE reader_note SET created_at=created_at-86400, updated_at=updated_at-86400")
        for table, columns in (("ai_task", ("started_at", "finished_at")), ("notebook_change", ("created_at",)),
                               ("notebook_page", ("created_at", "updated_at")), ("ai_message", ("created_at",)),
                               ("ai_thread", ("created_at", "updated_at"))):
            db.execute(f"UPDATE {table} SET {', '.join(f'{one}={one}-86400000' for one in columns)}")

    def _shelve(self, db, source, book, told, texts):
        upstream = str(uuid5(NAMESPACE_URL, book).int % 10**8)
        db.execute("INSERT INTO library_series(id) VALUES(?)", (book,))
        db.execute("INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at) VALUES(?,?,?,?,'origin',0)",
                   (book, book, source, upstream))
        db.execute("INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,"
                   "book_count,seen) VALUES(?,?,1,?,?,'2026-01-01','2026-01-01',1,1)", (source, upstream, told["title"], told["title"]))
        db.execute("INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,"
                   "sort_title,added_at) VALUES(?,?,'1',?,?,1,?,?,'2026-01-01')",
                   (source, upstream, book, book, told["title"], told["title"]))
        db.execute("INSERT INTO reading_edition VALUES(?,?,?,'text-v1')", (book, book, hashlib.sha256(book.encode()).hexdigest()))
        for number, (text, chapter) in enumerate(zip(texts, told["chapters"]), 1):
            # A real book's chapters are longer. Spaces no passage covers make each of these count as one.
            whole, href = text.ljust(SHORTEST_CHAPTER), f"c{number}.xhtml"
            db.execute("INSERT INTO reading_resource VALUES(?,?,?,?)", (book, href, whole, hashlib.sha256(whole.encode()).hexdigest()))
            start = 0
            for at, paragraph in enumerate(chapter):
                db.execute("INSERT INTO reading_block VALUES(?,?,?,?,?,?,?)",
                           (book, f"{href}-{at}", href, number - 1, start, start + units(paragraph),
                            hashlib.sha256(paragraph.encode()).hexdigest()))
                start += units(paragraph) + 1

    def _scrap(self, db, reader, book, title, scrap, where, left):
        href, text = where
        if asked := scrap.get("asked"):
            thread, message = str(uuid4()), str(uuid4())
            context = json.dumps([{"type": "book", "bookId": book, "title": title, "upToChapter": scrap["chapter"]}])
            db.execute("INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,created_at,updated_at) "
                       "VALUES(?,?,?,'ask',?,?,?,?)", (thread, reader, asked[:60], book, title, left * 1000, left * 1000))
            db.execute("INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq,context) "
                       "VALUES(?,?,?,'reader',?,?,?,1,?)",
                       (message, thread, reader, json.dumps([{"type": "text", "text": asked}]), asked, left * 1000, context))
            db.execute("INSERT INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own) VALUES('message',?,?,?,0,1)",
                       (message, book, scrap["chapter"] - 1))
            return
        quote = scrap.get("quote") or text.split(". ", 1)[0]
        start = units(text[:text.index(quote)])
        db.execute("INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,"
                   "created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
                   (str(uuid4()), reader, book, book, href, start, start + units(quote), scrap.get("quote") or "",
                    scrap.get("note") or "", scrap["chapter"], left, left))

    def pages(self):
        """The reader's notebook, as the app is given it."""
        listed = self.mine("me/notebook/pages")
        return [self.mine(f"me/notebook/pages/{card['id']}") for card in listed["pages"]]

    def rows(self):
        """The notebook's own rows, to show the same pages on another made-up server."""
        with self.database() as db:
            db.row_factory = sqlite3.Row
            return {table: [dict(row) for row in db.execute(f"SELECT * FROM {table}")] for table in TABLES}


def units(text):
    return len(text.encode("utf-16-le")) // 2


# ---- One session ----

class Trial:
    def __init__(self, lab, program):
        self.lab, self.program, self.ledger = lab, program, Ledger(lab.folder)
        self.ended, self.allowed = None, 0
        self.tap = None

    def end(self, why):
        if self.ended is None:
            self.ended = why

    def warned(self, why):
        self.end(why)

    def unread(self, why):
        self.end(f"The runner couldn't read what the program sent ({why}), so it couldn't count it")
        self.lab.stop()

    def further(self, heard):
        if not self.ledger.further():
            self.end("The program went on past the requests that were approved")
            self.lab.stop()

    def watch(self):
        """A program that started without being counted ends the server."""
        while self.tap and self.tap.on:
            started = sum(one["answers"] for one in self.tap.launched)
            if started > self.allowed:
                self.end(f"A program started {started} times and only {self.allowed} were counted")
                self.lab.stop()
                return
            time.sleep(.05)

    def begin(self):
        Heard.trial = self
        self.tap = Tap(self.lab.socket, "\0", Heard)
        threading.Thread(target=self.watch, daemon=True).start()

    def close(self):
        self.tap.close()

    def _task(self, known):
        return next((one for one in self._tidied() if one["id"] not in known), None)

    def _tidied(self):
        tasks = self.lab.mine("me/ai/tasks")
        return [one for one in [*(tasks.get("running") or []), *(tasks.get("recent") or [])] if one["kind"] == "tidy"]

    def session(self, session, again=None):
        """One tidying, from what was left behind to the pages it made."""
        known = {one["id"] for one in self._tidied()}
        log = self.lab.folder / "server.log"
        logged, before = log.stat().st_size, len(self.tap.runs)
        self.ledger.reserve(self.program, session["name"] + (f" ({again})" if again else ""))
        self.allowed += 1
        self.lab.leave(self.program, session, again)
        try:
            task = wait_until("the server to start tidying", STARTS_WITHIN, lambda: self.ended or self._task(known), 1)
            if self.ended is None:
                wait_until("the notes", ANSWERS_WITHIN, lambda: self.ended or self._over(task["id"]), .5)
        finally:
            self.lab.quiet()
        time.sleep(1)
        run = self.tap.runs[before] if len(self.tap.runs) > before else None
        if run:
            wait_until("the program to end", 90, lambda: run["ended"], .1)
        said = log.read_bytes()[logged:].decode(errors="replace")
        alive = self.lab.server.poll() is None
        return self._told(session, run, self._over(task["id"]) if alive and isinstance(task, dict) else None, said, alive)

    def _over(self, task):
        found = self.lab.mine(f"me/ai/tasks/{task}")
        found = found.get("task", found)
        return found if found["status"] not in ("queued", "running") else None

    def _told(self, session, run, task, said, alive):
        heard = run and run["frames"]
        answer, pages = heard and heard.answer, self.lab.pages() if alive else []
        refused = re.search(r"notes could not be used[^\n]*", said)
        code = refused and re.search(r"tidy_[a-z_]+", refused.group(0) + said)
        left_out = [code for line in said.splitlines() if "notes were left out" in line for code in re.findall(r"tidy_[a-z_]+", line)]
        return {
            "session": session["name"], "about": session["told"]["about"], "readTo": session["upTo"],
            "scraps": session["scraps"], "task": task,
            "asked": heard and heard.thinking if self.lab.standing_in else None,
            "answer": answer, "said": None if answer else heard and heard.said,
            "refused": code.group(0) if code else None, "leftOut": left_out, "voice": voice(answer),
            "judged": judged(session, answer, pages), "pages": pages, "rows": self.lab.rows(),
            "limits": heard.limits if heard else [], "tokens": heard and (heard.usage or heard.seen_usage), "callsSeen": heard and max(heard.replies, 1),
            "tools": [frame["item"].get("tool") for frame in (heard.raw if heard else [])
                      if frame.get("type") == "item.completed" and (frame.get("item") or {}).get("type") == "mcp_tool_call"],
            "seconds": round(heard.last - run["at"], 1) if heard and heard.last else None,
            "firstFrameSeconds": round(heard.first - run["at"], 1) if heard and heard.first else None,
            "ended": self.ended,
        }


def voice(answer):
    """What isn't said to the reader: a line about "the reader", or one that says "I" outside of quoted words.
    A question page is the reader's own question, in their words."""
    answer = answer or {}
    said = [text for note in answer.get("notes", []) if note["kind"] != "question" for text in (note["title"], note["text"])]
    said += [(answer.get("story") or {}).get("text", ""), (answer.get("ask") or {}).get("text", "")]
    own = [re.sub(r'["\u201c][^"\u201d]*["\u201d]', "", text) for text in said]
    return [text for text in own if re.search(r"\b[Tt]he reader\b|\bReader\b|\bI\b", text)]


def judged(session, answer, pages):
    """What crates/notebook/tests/notebook/measuring.rs marks down: what is missing, invented or not linked."""
    if not answer:
        return ["no answer"]
    expects, said = session["expects"], json.dumps(answer, ensure_ascii=False).lower()
    joined = {(page["page"]["title"], link["title"]) for page in pages for link in page.get("links") or []}
    return [*(f"nothing about {words}" for words in expects["covers"] if words.lower() not in said),
            *(f"says {words}" for words in expects["never"] if words.lower() in said),
            *(f"no link between {one} and {other}" for one, other in expects["links"]
              if (one, other) not in joined and (other, one) not in joined)]


# ---- Runs ----

def run(lab, program, names, git_needed=True, again=None):
    """These sessions, one after another. Everything that can refuse does so before a request is counted."""
    wanted = [one for one in sessions() if one["name"] in names]
    require(len(wanted) == len(set(names)), f"The sessions are {', '.join(one['name'] for one in sessions())}")
    if again:
        # What a session leaves behind gets new names here, and a later session of the book would take it for new.
        wanted.reverse()
    build = lab.build(git_needed)
    wait_until("the sandbox", 300, lambda: lab.owners("admin/agent-runtime")["engine"])
    build["plugin"] = lab.bring_current(program)
    ready = lab.status(program)
    require(ready["state"] == "ready", f"{PROGRAMS[program]} isn't installed in the lab. The owner runs setup first")
    require(ready["signIn"] == "connected",
            f"The lab has no working {PROGRAMS[program]} sign-in: {ready['signIn']}. The owner renews it, nobody else")
    with lab.database() as db:
        require(not db.execute("SELECT 1 FROM reading_checkpoint").fetchall(), "Another book in the lab could be tidied too")
    for one in wanted:
        done = {held["session"] for held in Ledger(lab.folder).entries() if held["program"] == program}
        earlier = [other["name"] for other in sessions() if other["book"] == one["book"] and other["at"] < one["at"]]
        missing = [name for name in earlier if name not in done and name not in names]
        require(not missing, f"{one['name']} builds on {', '.join(missing)}")
        require(not again or lab.result(program, one["name"]).exists(), f"{one['name']} has no first answer to compare with")
    lab.choose(program)
    trial, results = Trial(lab, program), []
    trial.begin()
    try:
        for one in wanted:
            told = trial.session(one, again) | {"program": program, "version": ready["installed"], "build": build}
            private(lab.result(program, one["name"], again), json.dumps(told, indent=1, ensure_ascii=False))
            results.append(told)
            show(told, trial.ledger.used())
            if trial.ended or not told["answer"]:
                print(f"\nTHE TRIAL STOPS HERE: {trial.ended or 'there was no answer'}", flush=True)
                break
    finally:
        trial.close()
    return results, trial.ended


def show(told, used):
    tokens = told["tokens"] or {}
    limits = [{name: one.get(name) for name in ("status", "rateLimitType", "utilization", "resetsAt", "isUsingOverage",
                                                "overageEnabled")} for one in told["limits"]]
    print(f"\n== {told['session']} ({PROGRAMS[told['program']]} {told['version']}), request {used} of {LIMIT}\n"
          f"   {told['seconds']} s, tokens {tokens}, calls seen {told['callsSeen']}, tools {told['tools']}\n"
          f"   server: {(told['task'] or {}).get('status')}, refused: {told['refused']}, "
          f"left out: {', '.join(told['leftOut']) or 'nothing'}, not said to the reader: {len(told['voice'])}, judged: {'; '.join(told['judged']) or 'good'}\n"
          f"   {len((told['answer'] or {}).get('notes', []))} notes, {len(told['pages'])} pages in the notebook\n   limits: {limits or 'nothing said'}", flush=True)


def written_answers():
    held = [{"title": one["told"]["title"], "scraps": len(one["scraps"]), "answer": one["answer"]} for one in sessions()]
    return base64.b64encode(json.dumps(held).encode()).decode()


def rehearse(programs, out, only=None, again=()):
    with tempfile.TemporaryDirectory(prefix="wp-notes-", ignore_cleanup_errors=True) as temporary:
        lab = NotesLab(Path(temporary) / "lab")
        lab.prepare()
        lab.standing_in = True
        made = Path(temporary) / "made"
        made.mkdir()
        files, problems, every = chat_lab.stand_ins(lab, made, written_answers()), [], [one["name"] for one in sessions() if one["name"] in (only or [one["name"]])]
        try:
            with lab:
                lab.owners("admin/plugin-developer", method="PUT", body={"on": True})
                for program in programs:
                    chat_lab.supply(lab, files[program])
                    lab.setup(program, chat_lab.StandInOwner())
            lab.copy()
            with lab:
                was = {program: lab.status(program) for program in PROGRAMS}
                with lab.database() as db, db:
                    db.execute("UPDATE admin_session SET expiry=1")
                now = lab.renew_owner()
                require(was == now, f"Renewing the owner changed a sign-in: {was} became {now}")
                print(f"The owner was renewed and both sign-ins stayed: {[one['signIn'] for one in now.values()]}", flush=True)
            lab.tidying = True
            for program in programs:
                # As it will be live: one session, then the rest in a run of their own.
                for names, once_more in filter(lambda one: one[0], ((every[:1], None), (every[1:], None), (again, "again"))):
                    with lab:
                        results, ended = run(lab, program, names, git_needed=False, again=once_more)
                    problems += [f"{program}: {ended}"] if ended else []
                    problems += [f"{program} {one['session']}: {one['refused'] or ''} {'; '.join([*one['judged'], *one['leftOut'], *one['voice']])}" for one in results
                                 if one["refused"] or one["judged"] or one["leftOut"] or one["voice"] or (one["task"] or {}).get("status") != "done"]
            ledger = Ledger(lab.folder)
            if len(ledger.entries()) != (len(every) + len(again)) * len(programs):
                problems.append(f"{len(ledger.entries())} requests were counted")
            for program in ("claude", "codex"):
                number = 0
                while not ledger.spent(program):
                    ledger.reserve(program, f"spare-{number}")
                    number += 1
                try:
                    ledger.reserve(program, "one-too-many")
                    problems.append(f"One request too many to {PROGRAMS[program]} wasn't refused")
                except Refused as why:
                    print(f"\n{why}")
        except Refused as why:
            problems.append(str(why))
        finally:
            if out:
                shutil.rmtree(out, ignore_errors=True)
                Path(out).mkdir(parents=True)
                for file in [*(lab.folder / "results").glob("*"), lab.folder / "server.log", lab.folder / "notes-trial.json"]:
                    if file.exists():
                        shutil.copy(file, out)
            lab.erase()
    print("\nTHE REHEARSAL FAILED\n  " + "\n  ".join(problems) if problems else "\nThe rehearsal passed", flush=True)
    return 1 if problems else 0


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    steps = parser.add_subparsers(dest="step", required=True)
    practice = steps.add_parser("rehearse")
    practice.add_argument("programs", nargs="*", metavar="claude|codex")
    practice.add_argument("--out", help="keep the results and the server's log in this folder")
    practice.add_argument("--sessions", nargs="+", help="only these sessions")
    practice.add_argument("--again", nargs="+", default=[], help="then these once more")
    steps.add_parser("copy")
    steps.add_parser("renew-owner")
    steps.add_parser("status")
    live = steps.add_parser("run")
    live.add_argument("program", choices=PROGRAMS)
    live.add_argument("--sessions", nargs="+", required=True)
    live.add_argument("--again", metavar="NAME", help="once more from the same start, kept beside the first answers under this name")
    live.add_argument("--approved", action="store_true", required=True, help="the owner approved this trial with this program")
    options = parser.parse_args(arguments)
    os.umask(0o077)
    try:
        if options.step == "rehearse":
            require(set(options.programs) <= set(PROGRAMS), "Name claude, codex or both")
            return rehearse(options.programs or list(MOST), options.out, options.sessions, options.again)
        lab = NotesLab(lab_state.profile("chat"))
        if options.step == "copy":
            out, schema, whole = lab.copy()
            print(f"Copied to {out}, schema {schema}, check: {whole}")
            return 0
        require((lab.folder / "before-notes-trial").is_dir(), "Copy the lab's database first: notes copy")
        lab.prepare()
        lab.build()
        lab.tidying = options.step == "run"
        with lab:
            if options.step in ("status", "renew-owner"):
                known = lab.renew_owner() if options.step == "renew-owner" else {name: lab.status(name) for name in PROGRAMS}
                for program, one in known.items():
                    print(f"{PROGRAMS[program]:<9}{one['state']}, version {one['installed']}, sign-in: {one['signIn']}")
                ledger = Ledger(lab.folder)
                print(f"{ledger.used()} of {LIMIT} requests were made, {ledger.used('claude')} of {MOST['claude']} to Claude")
                return 0
            results, ended = run(lab, options.program, options.sessions, again=options.again)
            return 1 if ended or not all(one["answer"] for one in results) else 0
    except (Refused, built.Old) as refusal:
        print(refusal, file=sys.stderr)
        return 1


if __name__ == "__main__":
    lab_state.start()
    sys.exit(main())
