#!/usr/bin/env python3
"""One short live chat with the reader's own Claude or ChatGPT plan, on a made-up book (#227, #218, #385).

    tools/dev/intelligence-lab chat rehearse --old DIR   both programs' stand-ins, in a throwaway folder; no account
    tools/dev/intelligence-lab chat build             the server from this checkout, for the lab
    tools/dev/intelligence-lab chat status            is each program installed, signed in and current, in the lab's own server
    tools/dev/intelligence-lab chat run claude|codex --approved N   the live chat: at most three questions, once
    tools/dev/intelligence-lab chat setup claude|codex      the owner only, in a terminal: terms, download, sign-in
    tools/dev/intelligence-lab chat sign-out claude|codex   the owner only: ends the lab's sign-in

The lab runs a WordPerch server of its own on loopback, with its own database, key, book and Podman store, in
~/.local/state/wordperch/lab/chat. It never uses the reading installation or the containers of another server. The
programs run in the server's sandbox and nowhere else.

`run` tests this checkout or nothing: it refuses a server built from anything else, and brings the installed plugin to
this checkout's through the app's own update. It refuses a second chat with a program once anything may have been sent.
It repeats a failed run once, and only if no program was started to answer. It keeps the form of what the program sent,
never its text (chat_lab_frames.py).

`--asks reading` (the default) asks two questions about the book. `--asks stop` adds a long answer that is stopped half-way.
`--asks earlier` asks one question about an earlier chat, so it comes after one that was answered. `--asks catchup` only
taps "Catch me up". No other chat can: the lab refuses that request before it leaves.

The lab's server never asks anything by itself: the reader's notes don't keep themselves there, and nothing is looked up
outside.

It needs the Rust server (`chat build`, or WORDPERCH_RUST_SERVER with its note beside it), Go and Podman:
    nix shell --inputs-from . nixpkgs#go nixpkgs#podman --command tools/dev/intelligence-lab chat status
See docs/v2.0/intelligence/provider-lab.md.
"""
import argparse
import base64
from contextlib import closing
import hashlib
from http.server import ThreadingHTTPServer
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import re
from secrets import token_urlsafe
import shlex
import shutil
import socket
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tools/dev"), str(ROOT / "tests/integration")]
import lab_state  # noqa: E402
import chat_lab_build as built  # noqa: E402
import chat_lab_story as story  # noqa: E402
from chat_lab_frames import Tap  # noqa: E402

PROGRAMS = {"claude": "Claude", "codex": "ChatGPT"}
MODELS = {"claude": "sonnet", "codex": None, "opencode": None}
# OpenCode runs a reader's own OpenRouter key. Only the round (round_lab.py) asks it anything.
LABELS = PROGRAMS | {"opencode": "OpenRouter"}
ACCOUNTS = {"claude": "claude", "codex": "codex", "opencode": "openrouter"}
HELPERS = ("prepare", "bridge", "egress", "claudelaunch", "relay")
ARCHITECTURES = {"x86_64": "amd64", "aarch64": "arm64"}
ANSWER_SECONDS, STOP_AFTER_SECONDS = 420, 12
OPEN = build_opener(ProxyHandler({})).open


class Refused(Exception):
    pass


def require(condition, message):
    if not condition:
        raise Refused(message)


def wait_until(what, seconds, check, pause=.25):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if found := check():
            return found
        time.sleep(pause)
    raise Refused(f"Timed out after {seconds} s waiting for {what}")


def private(path, text):
    """Writes a file only the developer can read, whole or not at all."""
    part = path.with_name(path.name + ".part")
    with os.fdopen(os.open(part, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as out:
        out.write(text)
        out.flush()
        os.fsync(out.fileno())
    part.replace(path)


def free_ports(count):
    held = [socket.create_server(("127.0.0.1", 0)) for _ in range(count)]
    ports = [one.getsockname()[1] for one in held]
    for one in held:
        one.close()
    return ports


# ---- Once only ----

class Attempts:
    """The runs made with each program. Each approval covers one chat that may have sent something. Under one approval a
    run may be repeated once, and only if nothing can have been sent."""

    def __init__(self, folder):
        self.file = folder / "runs.json"

    def _all(self):
        return json.loads(self.file.read_text()) if self.file.exists() else {}

    def begin(self, program, approval=1):
        kept = self._all()
        made = kept.setdefault(program, [])
        chats = sum(one["sent"] for one in made)
        require(chats < approval, f"The live chat with {PROGRAMS[program]} was already made. The approval covers one")
        require(approval == chats + 1, f"Only {chats} live chats with {PROGRAMS[program]} were made, so this is approval {chats + 1}")
        tried = sum(one.get("approval", 1) == approval for one in made)
        require(tried < 2, f"The live chat with {PROGRAMS[program]} failed twice. Another needs a new approval")
        made.append({"at": int(time.time()), "sent": False, "approval": approval})
        private(self.file, json.dumps(kept, indent=2))

    def mark(self, program, sent):
        kept = self._all()
        kept[program][-1]["sent"] = sent
        private(self.file, json.dumps(kept, indent=2))


# ---- The lab's own server ----

def go_build(package, out, flags=""):
    env = os.environ | {"CGO_ENABLED": "0", "GOOS": "linux", "GOARCH": architecture(), "GOTOOLCHAIN": "local"}
    subprocess.run(["go", "build", "-buildvcs=false", "-trimpath", "-ldflags", flags, "-o", str(out), f"./{package}"],
                   cwd=ROOT / "tools/dev/opencode", env=env, check=True)


def architecture():
    require(platform.machine() in ARCHITECTURES, f"The AI programs aren't offered for {platform.machine()}")
    return ARCHITECTURES[platform.machine()]


def web_folder(folder):
    """The least a server accepts as its web reader. The lab talks to the API only."""
    files = {"index.html": "<title>wordperch-flutter-reader</title><script src=flutter_bootstrap.js></script>",
             "flutter_bootstrap.js": "//", "main.dart.js": "//", "canvaskit/canvaskit.js": "//",
             "assets/AssetManifest.bin.json": "{}", "assets/FontManifest.json": "[]"}
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text)
    (folder / "canvaskit/canvaskit.wasm").write_bytes(b"\0asm\1\0\0\0")


class Lab:
    # Notes that keep themselves would send requests nobody approved. Only the notes trial turns them on.
    keeps_notes = False
    # Only a chat approved as a catch-up may ask for one.
    may_catch_up = False

    def __init__(self, folder):
        self.folder = folder
        self.kept = folder / "lab.json"
        mark = hashlib.sha256(str(folder).encode()).hexdigest()[:8]
        require(os.environ.get("XDG_RUNTIME_DIR"), "The lab needs a systemd user session")
        self.runtime = Path(os.environ["XDG_RUNTIME_DIR"]) / f"wp-chat-lab-{mark}"
        self.podman = folder / "podman"
        self.socket = self.runtime / "lab.sock"
        self.helpers = folder / "helpers"
        self.server = self.engine = self.books = self.reader = None
        self.earlier = None

    # -- files --

    def prepare(self):
        """Makes the folder, the helpers and the store's own Podman command. Starts nothing."""
        self.folder.mkdir(mode=0o700, parents=True, exist_ok=True)
        self._check_folder()
        for name in ("db", "assets", "plugins", "home", "results"):
            (self.folder / name).mkdir(mode=0o700, exist_ok=True)
        if not self.kept.exists():
            port, books = free_ports(2)
            private(self.kept, json.dumps({"port": port, "books": books}))
        (self.folder / "book.epub").write_bytes(story.publication())
        web_folder(self.folder / "web")
        arch = architecture()
        self.helpers.mkdir(exist_ok=True)
        for name, out in [*((name, f"{name}-linux-{arch}") for name in HELPERS), ("chatstub", "probe")]:
            self._helper(name, self.helpers / out)
        engine = shutil.which("podman")
        require(engine, "Podman isn't installed")
        options = [engine, "--root", self.folder / "store", "--runroot", self.runtime / "run", "--tmpdir", self.runtime / "tmp",
                   "--network-config-dir", self.folder / "networks"]
        # The server starts this through systemd, whose own PATH may lack the tools Podman needs.
        path = shlex.quote(os.pathsep.join([os.environ["PATH"], "/run/wrappers/bin"]))
        self.podman.write_text(f'#!/bin/sh\nexport PATH={path}\nexec {shlex.join(map(str, options))} "$@"\n')
        self.podman.chmod(0o700)
        # All the server finds by name. No Podman is among them, so it can't fall back to a store shared with others.
        tools = self.folder / "bin"
        shutil.rmtree(tools, ignore_errors=True)
        tools.mkdir()
        for name in ("systemctl", "systemd-run"):
            found = shutil.which(name)
            require(found, f"{name} isn't installed")
            (tools / name).symlink_to(found)

    def _helper(self, name, out):
        """Builds a helper again when its source changed. The same bytes stay in place, so no image is made anew."""
        within = [f"tools/dev/opencode/{part}" for part in (name, "toolserver", "go.mod", "go.sum")]
        source, note = built.digest(ROOT, within), self.folder / f"{out.name}.source"
        if out.exists() and note.exists() and note.read_text() == source:
            return
        new = self.folder / f"{out.name}.new"
        go_build(name, new)
        if out.exists() and built.sha256(out) == built.sha256(new):
            new.unlink()
        else:
            new.replace(out)
        note.write_text(source)

    def _check_folder(self):
        mode = self.folder.lstat()
        require(not self.folder.is_symlink() and mode.st_uid == os.getuid() and mode.st_mode & 0o077 == 0,
                f"{self.folder} must be your own folder, closed to everyone else")
        require(not self.folder.resolve().is_relative_to(ROOT), "The lab's folder must be outside the repository")

    def settings(self):
        return json.loads(self.kept.read_text())

    def keep(self, **more):
        private(self.kept, json.dumps(self.settings() | more))

    # -- running --

    def binary(self):
        if self.earlier:
            return self.earlier / "wordperch"
        found = Path(os.environ.get("WORDPERCH_RUST_SERVER") or ROOT / "target/lab/wordperch")
        require(found.is_file(), "Build the server with tools/dev/intelligence-lab chat build, or set WORDPERCH_RUST_SERVER")
        return found.resolve()

    def build(self, git_needed=True):
        """The revision and the server this lab would run. Refuses a server that isn't this checkout's."""
        try:
            return built.of_this_checkout(self.binary(), git_needed=git_needed)
        except built.Old as why:
            raise Refused(str(why)) from None

    def environment(self):
        kept, at = self.settings(), self.folder
        env = {
            "HOME": at / "home", "PATH": at / "bin", "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": os.environ["XDG_RUNTIME_DIR"],
            "WORDPERCH_STATE_DIR": at / "db", "WORDPERCH_ASSETS_DIR": at / "assets", "WORDPERCH_PLUGINS_DIR": at / "plugins",
            "WORDPERCH_WEB_DIR": at / "web", "WORDPERCH_SHELF_DIR": (self.earlier or ROOT / "plugins") / "shelf", "WORDPERCH_KEY_FILE": at / "key",
            "WORDPERCH_BIND_ADDRESS": "127.0.0.1", "WORDPERCH_PORT": kept["port"], "WORDPERCH_LOCAL_PORT": kept["port"],
            "WORDPERCH_ALLOW_READER_ADMISSION": "true", "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
            "WORDPERCH_KAVITA_URL": f"http://127.0.0.1:{kept['books']}",
            "WORDPERCH_OUTSIDE_SOURCES": "off", "WORDPERCH_UPDATE_CHECK": "off", "WORDPERCH_NIGHTLY_BACKUPS": "off",
            "WORDPERCH_AGENT_UPDATES": "manual",
            "WORDPERCH_AI_PROVIDERS": "claude,codex", "WORDPERCH_AGENT_HELPERS": self.helpers, "WORDPERCH_PODMAN": self.podman,
        }
        for program in ("CLAUDE", "CODEX"):
            env[f"WORDPERCH_{program}_TRUST_STORE"] = trust_store()
        return {name: str(value) for name, value in env.items()}

    def __enter__(self):
        try:
            self._start()
        except BaseException:
            self.__exit__()
            raise
        return self

    def _start(self):
        self.runtime.mkdir(mode=0o700, exist_ok=True)
        self.books = library(self.settings()["books"], (self.folder / "book.epub").read_bytes())
        self.engine = subprocess.Popen([self.podman, "system", "service", "--time=0", f"unix://{self.socket}"],
                                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        env, first = self.environment(), not (self.folder / "key").exists()
        if first:
            self._admin("init-key", env)
        claim = self._admin("claim", env) if "owner" not in self.settings() else None
        # An earlier build knows no such setting, and refuses settings it doesn't know. It only sets a rehearsal up.
        quiet = {} if self.earlier else {"keepNotes": self.keeps_notes}
        if not first:
            self.prefer(**quiet)
        with open(os.open(self.folder / "server.log", os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600), "wb") as log:
            self.server = subprocess.Popen([self.binary()], env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        wait_until("the lab's server", 300, self._answers)
        if claim:
            self._claim(claim)
        self.reader = self._sign_the_reader_in()
        if "book" not in self.settings():
            self.keep(book=self._seed())
        self.prefer(**quiet)

    def _claim(self, code):
        _, owner = self.call("setup/claim", body={"code": code, "name": "Lab owner", "remember": True})
        self.keep(owner=owner)

    def _sign_the_reader_in(self):
        """The made-up reader's session. One from before WordPerch accounts is given an account by the lab's owner first, and
        keeps the book, the choices and the sign-ins."""
        if self.earlier:
            return self.call("auth/kavita", body={"key": "synthetic-reader"})[1]
        self.renew_the_owner()
        if "password" not in self.settings():
            self.keep(password=token_urlsafe(24))
        account = {"username": "lab-reader", "password": self.settings()["password"]}
        with self.database() as db:
            readers = [reader for (reader,) in db.execute("SELECT id FROM library_reader")]
            named = db.execute("SELECT count(*) FROM reader_account").fetchone()[0]
        if named:
            return self.call("auth/wordperch", body=account)[1]
        whose = {"readerId": readers[0]} if readers else {}
        code = self.owners("admin/account-invitations", body={"username": account["username"], **whose})["code"]
        _, session = self.call("auth/enroll", body={**account, "invitation": code})
        if not readers:
            self.call("me/credentials/library/kavita", method="PUT", body={"secret": "synthetic-reader"}, session=session)
        return session

    def renew_the_owner(self):
        """A new session for the lab's made-up owner when the old one ran out. The code goes from the server's own command
        straight into its claim. The reader's sign-ins stay."""
        try:
            self.owners("admin/agent-runtime")
        except Refused as why:
            require("owner_required" in str(why), str(why))
            self._claim(self._admin("recover", self.environment()))

    def database(self):
        return closing(sqlite3.connect(self.folder / "db/wordperch.sqlite3", timeout=30))

    def prefer(self, **more):
        """Changes these of the reader's own AI settings, as Settings keeps them, and leaves the rest."""
        with self.database() as db, db:
            for (reader,) in db.execute("SELECT id FROM library_reader").fetchall():
                kept = db.execute("SELECT settings FROM ai_preference WHERE principal_id=?", (reader,)).fetchone()
                settings = json.dumps((json.loads(kept[0]) if kept else {}) | more)
                db.execute("INSERT INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?) ON CONFLICT(principal_id) "
                           "DO UPDATE SET revision=revision+1, settings=excluded.settings", (reader, settings))

    def offers_a_catch_up(self, program):
        """Puts the reader where a catch-up can be asked for, by this program. Looking asks nothing."""
        self.prefer(defaultModel=f"account:{ACCOUNTS[program]}")
        self.stop_reading()
        state = self.mine(f"books/{self.settings()['book']}/catch-up")["state"]
        require(state == "unasked", f"The lab's server offers no catch-up at the reader's place: {state}")

    def stop_reading(self):
        """Leaves the reader at the end of the last chapter they read, a moment ago, with nothing caught up on yet."""
        with self.database() as db, db:
            [(reader,)] = db.execute("SELECT id FROM library_reader").fetchall()
            [(edition,)] = db.execute("SELECT id FROM reading_edition WHERE series_id=?", (self.settings()["book"],)).fetchall()
            sections = db.execute("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid",
                                  (edition,)).fetchall()
            href, length = sections[story.READ - 1]
            db.execute("DELETE FROM reader_catch_up WHERE principal_id=?", (reader,))
            db.execute("DELETE FROM reading_checkpoint WHERE principal_id=?", (reader,))
            db.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) "
                       "VALUES(?,?,?,?,1,?)", (reader, edition, href, length, int(time.time())))

    def _admin(self, task, env):
        return subprocess.check_output([self.binary(), "admin", task], env=env, stderr=subprocess.DEVNULL, text=True).strip()

    def _answers(self):
        require(self.server.poll() is None, f"The lab's server stopped. See {self.folder / 'server.log'}")
        try:
            return self.call("setup/status")
        except OSError:
            return None

    def __exit__(self, *_):
        for process in (self.server, self.engine):
            if process and process.poll() is None:
                process.terminate()
                try:
                    process.wait(20)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        if self.engine:
            # Only the lab's own store: the script names it.
            subprocess.run([self.podman, "rm", "--all", "--force", "--time", "0"], capture_output=True)
        if self.books:
            self.books.shutdown()
            self.books.server_close()
        self.server = self.engine = self.books = None

    def erase(self):
        """Removes the store and the folder. For a rehearsal's throwaway folder only."""
        subprocess.run([self.podman, "unshare", "rm", "-rf", self.folder / "store", self.runtime], capture_output=True)
        shutil.rmtree(self.runtime, ignore_errors=True)

    # -- the server's API --

    def call(self, path, *, method=None, body=None, package=None, session=None, timeout=60, lines=False):
        origin = f"http://127.0.0.1:{self.settings()['port']}"
        headers = {"Origin": origin, "Content-Type": "application/wasm" if package else "application/json"}
        request = Request(f"{origin}/api/v2/{path}", method=method, headers=headers | ({"Cookie": session} if session else {}),
                          data=package or (json.dumps(body).encode() if body is not None else None))
        require(self.may_catch_up or request.get_method() == "GET" or "catch-up" not in path,
                "This chat has no approval for a catch-up, so the lab didn't ask for one")
        try:
            with OPEN(request, timeout=timeout) as reply:
                data = reply.read()
                if lines:
                    return [json.loads(line) for line in data.splitlines() if line.strip()], ""
                return (json.loads(data) if data else None), (reply.headers.get("Set-Cookie") or "").split(";", 1)[0]
        except HTTPError as error:
            with error:
                try:
                    code = json.loads(error.read()).get("code")
                except (ValueError, AttributeError):
                    code = "no reason given"
            raise Refused(f"{request.get_method()} {re.sub('[0-9a-f-]{36}', 'ID', path)}: {error.code}, {code}") from None

    def mine(self, path, **more):
        return self.call(path, session=self.reader, **more)[0]

    def owners(self, path, **more):
        return self.call(path, session=self.settings()["owner"], **more)[0]

    def both(self, path, **more):
        """As the owner reading in their own library: ChatGPT through Codex serves only the server's operator."""
        return self.call(path, session=f"{self.settings()['owner']}; {self.reader}", **more)[0]

    def _seed(self):
        """Puts the made-up book on the shelf, read up to the end of chapter 3."""
        book, database = str(uuid4()), self.folder / "db/wordperch.sqlite3"
        with closing(sqlite3.connect(database, timeout=20)) as db, db:
            db.execute("PRAGMA foreign_keys=ON")
            [(_, source)] = db.execute("SELECT id, connection_id FROM library_reader").fetchall()
            db.execute("INSERT INTO library_series(id) VALUES(?)", (book,))
            db.execute("INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at) "
                       "VALUES(?,?,?,'1','origin',0)", (book, book, source))
            db.execute("INSERT OR REPLACE INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,"
                       "changed_at,book_count,seen) VALUES(?,1,1,?,'lantern','2026-01-01','2026-01-01',1,1)", (source, story.TITLE))
            db.execute("INSERT OR REPLACE INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,"
                       "position,title,sort_title,added_at) VALUES(?,'1','1',?,?,1,?,'lantern','2026-01-01')",
                       (source, book, book, story.TITLE))
        edition = self.mine(f"books/{book}/prepare", method="POST")["editionId"]
        with closing(sqlite3.connect(database, timeout=20)) as db, db:
            [(reader,)] = db.execute("SELECT id FROM library_reader").fetchall()
            sections = db.execute("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid",
                                  (edition,)).fetchall()
            require(len(sections) == len(story.SCENES) and all(length >= 1000 for _, length in sections),
                    "The made-up book wasn't prepared as six chapters")
            for href, length in sections[:story.READ]:
                db.execute("INSERT INTO confirmed_reading_range VALUES(?,?,?,0,?)", (reader, edition, href, length))
        return book

    # -- the programs --

    def readiness(self, program):
        status = self.owners("admin/agent-runtime")
        require(not status["unavailable"], f"The sandbox isn't available: {status['unavailable']}")
        return next((one for one in status["harnesses"] if one["id"] == program), None), status

    def connection(self, program):
        found = self.both("me/ai", timeout=120)["connections"]
        return next((one for one in found if one["provider"] == ACCOUNTS[program]), None)

    def plugin(self, program):
        """The plugin installed for this program, and whether it is this checkout's."""
        listed = self.owners("admin/plugins")["plugins"]
        found = next((one for one in listed if one["id"] == f"wordperch-{program}"), None)
        return found and {"id": found["id"], "version": found["version"], "sha256": found.get("sha256"),
                          "works": found["status"] == "ACTIVE", "current": found.get("sha256") == shelved(program)}

    def bring_current(self, program):
        """Updates the installed plugin to this checkout's, the way the app does. The server checks the package, keeps the
        old one to go back to and writes its own record. Sign-ins aren't part of a plugin."""
        was = self.plugin(program)
        require(was, f"{LABELS[program]}'s plugin isn't installed in the lab. The owner runs setup first")
        if not was["current"]:
            offered = next((one for one in self.owners("admin/plugin-updates")["available"]
                            if (one["kind"], one["id"]) == ("PLUGIN", was["id"])), None)
            require(offered, f"The lab has {was['id']} {was['version']}, and its server offers no update to this checkout's")
            require(not offered["asks"], f"{was['id']} {offered['to']} asks for more, so the owner allows it first: {offered['asks']}")
            self.owners(f"admin/plugin-updates/plugin/{was['id']}/update", method="POST", timeout=300,
                        body={"version": offered["to"], "permissions": offered["permissions"]})
        now = self.plugin(program)
        require(now["current"] and now["works"], f"The lab couldn't use this checkout's {was['id']}")
        told = {name: now[name] for name in ("id", "version", "sha256")}
        return told if was["current"] else told | {"updatedFrom": was["sha256"]}

    def last_chat(self, program):
        """The build the newest result came from. Results from before builds were recorded say nothing."""
        results = sorted((self.folder / "results").glob(f"{program}-*.json"), key=lambda file: int(file.stem.rsplit("-", 1)[1]))
        if not results:
            return None
        kept = json.loads(results[-1].read_text())
        return {"at": kept["at"], "build": kept.get("build")}

    def status(self, program):
        """Whether this program could answer now. Starts no sign-in, updates nothing and sends no question."""
        wait_until("the sandbox", 300, lambda: self.owners("admin/agent-runtime")["engine"])
        ready, _ = self.readiness(program)
        connection = self.connection(program) if ready and ready["state"] == "ready" else None
        return {"program": program, "installed": ready["installed"] if ready else None,
                "state": ready["state"] if ready else "not_installed",
                "signIn": connection["state"] if connection else "unknown"}

    def setup(self, program, owner):
        """The owner's own steps: the vendor's terms, the download, WordPerch's notice and the vendor's sign-in."""
        wait_until("the sandbox", 300, lambda: self.owners("admin/agent-runtime")["engine"])
        ready, status = self.readiness(program)
        recipe = next(one for one in status["recipes"]["programs"] if one["id"] == program)
        if not recipe["approved"]:
            owner.agree(f"Download {recipe['name']} {recipe['version']} for the lab, under {recipe['vendor']}'s terms",
                        [recipe["terms"], *recipe["sources"]])
            self.owners(f"admin/agent-runtime/{program}/downloads", method="PUT",
                        body={"approved": True, "terms": recipe["terms"]})
        if not ready or ready["state"] != "ready":
            self._install(program)
        # The lab's owner lets its one reader use this account. ChatGPT stays with that reader alone.
        self.both("admin/settings", method="PUT", body={"claude": {"claudeReaders": True}, "codex": {"codexOperator": True},
                                                          "opencode": {"readerOpenCode": {"on": True}}}[program])
        if program == "opencode":
            owner.agree("Use OpenRouter's free models only", ["Free models may keep what is sent and use it to improve their service.",
                                                              "The lab sends them made-up books and nothing else."])
            self.prefer(openRouterFreeOnly=True, openRouterFreeAcceptedAt=int(time.time()))
        account, connection = ACCOUNTS[program], self.connection(program)
        require(connection, f"The lab's server doesn't offer {LABELS[program]}")
        if connection["state"] == "connected":
            return
        if (told := connection.get("disclosure")) and not told["agreed"]:
            adult = ["You are 18 or older."] if told["adultsOnly"] else []
            owner.agree(f"Connect {LABELS[program]}", [*told["points"], *adult])
            self.both(f"me/ai/{account}/agreement", method="POST", body={"version": told["version"], "adult": told["adultsOnly"]})
        flow = self.both(f"me/ai/{account}/sign-in", method="POST", timeout=120)
        code = owner.sign_in(flow["authorizeUrl"], flow.get("userCode"))
        done = self.both(f"me/ai/{account}/sign-in/{flow['flow']}", body={"code": code}, timeout=900)
        require(done["state"] == "connected", f"The sign-in ended as {done['state']}")

    def _install(self, program):
        def ready():
            found, _ = self.readiness(program)
            if not found or found.get("installing"):
                return False
            if found["state"] == "ready":
                return True
            last = found.get("lastCheck") or {}
            require(last.get("outcome") != "failed", f"{LABELS[program]} couldn't be installed: {last.get('reasons')}")
            return False
        time.sleep(1)
        if not ready() and not (self.readiness(program)[0] or {}).get("installing"):
            self.owners(f"admin/agent-runtime/{program}/update", method="POST")
        wait_until(f"{LABELS[program]} to be installed", 900, ready, 1)

    def sign_out(self, program):
        self.both(f"me/ai/{ACCOUNTS[program]}", method="DELETE", timeout=120)
        return self.connection(program)["state"]


def shelved(program):
    """The SHA-256 of the plugin package in this checkout."""
    return built.sha256(ROOT / "plugins/shelf" / f"wordperch-{program}.wasm")


def trust_store():
    for place in (os.environ.get("NIX_SSL_CERT_FILE"), "/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/certs/ca-bundle.crt"):
        if place and Path(place).is_file():
            return Path(place).resolve()
    raise Refused("No file of trusted certificates was found")


def library(port, epub):
    from intelligence_demo import Books
    books = type("LabBooks", (ThreadingHTTPServer,), {"daemon_threads": True, "block_on_close": False})(("127.0.0.1", port), Books)
    books.epub = epub
    threading.Thread(target=books.serve_forever, daemon=True).start()
    return books


# ---- One chat ----

class Heard:
    """What the app is sent about the reader's tasks while an answer is written, as it arrives."""

    def __init__(self, lab):
        self.events, self.on = [], True
        origin = f"http://127.0.0.1:{lab.settings()['port']}"
        self.reply = OPEN(Request(f"{origin}/api/v2/me/ai/tasks/events", headers={"Cookie": lab.reader}), timeout=600)
        self.thread = threading.Thread(target=self._listen, daemon=True)
        self.thread.start()

    def _listen(self):
        try:
            for line in self.reply:
                self.events.append((time.time(), json.loads(line)))
        except (OSError, ValueError, AttributeError):
            pass

    def of(self, task):
        """The events of one task, with what each is."""
        found = []
        for at, event in list(self.events):
            whose = event.get("id") or (event.get("task") or {}).get("id")
            if whose == task and event["type"] in ("task", "step", "text", "reasoning", "tool"):
                found.append((at, event))
        return found


def squeezed(text):
    return re.sub(r"\s+", "", text)


class Chat:
    def __init__(self, lab, program, tap, attempts):
        self.lab, self.program, self.tap, self.attempts = lab, program, tap, attempts
        self.heard = Heard(lab)
        self.thread = self.choice = None

    def begin(self):
        offered = self.lab.both("me/ai/models", timeout=120).get("accounts") or []
        account = f"account:{ACCOUNTS[self.program]}"
        require(any(one["id"] == account for one in offered), f"The lab's server offers no {LABELS[self.program]} account to chat with")
        self.choice = {"account": account, "model": MODELS[self.program]}
        book = self.lab.settings()["book"]
        self.thread = self.lab.mine("me/ai/threads", body={"mode": "ask", "book": book, "choice": self.choice})["id"]

    def _run(self, before):
        with self.tap.lock:
            return self.tap.runs[before] if len(self.tap.runs) > before else None

    def ask(self, question, stop=False, about=None):
        before, operation = len(self.tap.runs), str(uuid4())
        # From here on something may be sent, whatever happens to this process.
        self.attempts.mark(self.program, True)
        asked_at = time.time()
        sent = self.lab.mine(f"me/ai/threads/{self.thread}/messages", timeout=120,
                             body={"text": question, "operationId": operation, "choice": self.choice}
                             | ({"context": [about]} if about else {}))
        stopped = self._stop(before, sent["task"]) if stop else None
        page = wait_until("the answer", ANSWER_SECONDS, self._finished, .3)
        time.sleep(.5)
        run = self._run(before)
        if run:
            wait_until("the program to end", 60, lambda: run["ended"], .1)
        return self._told(page["messages"][-1], sent["task"], asked_at, run, stopped) | {"starts": self.tap.starts_since(asked_at)}

    def catch_up(self):
        """Taps "Catch me up" at the end of chapter 3, as the reader does after a break. One request with a fixed form."""
        path = f"books/{self.lab.settings()['book']}/catch-up"
        before = len(self.tap.runs)
        self.lab.offers_a_catch_up(self.program)
        looking = len(self.tap.runs) - before
        self.attempts.mark(self.program, True)
        asked_at = time.time()
        states = self.lab.mine(path, body={"operationId": str(uuid4())}, timeout=ANSWER_SECONDS, lines=True)
        took = round(time.time() - asked_at, 2)
        run = self._run(before)
        if run:
            wait_until("the program to end", 60, lambda: run["ended"], .1)
        page = states[-1]
        told = page.get("told") or {}
        lines = [one for one in (told.get("short"), told.get("now")) if one]
        lines += [one for part in ("open", "present", "path") for one in told.get(part) or []]
        return {
            "app": {
                "states": [one["state"] for one in states], "startsForLooking": looking, "seconds": took, "told": told,
                "tools": [], "text": (told.get("now") or {}).get("text", ""), "firstSignOfLifeSeconds": None,
                "problem": None if page["state"] == "ready" else f"catch_up_{page['state']}",
                "linesWithoutAPassage": [one["text"] for one in lines if not one["from"]],
                "quotesNotInTheBook": [part["quote"] for one in lines for part in one["from"]
                                       if not squeezed(part["quote"]) or squeezed(part["quote"]) not in squeezed(story.read_so_far())],
                "namedTheSecret": any(word in json.dumps(states, ensure_ascii=False) for word in story.SECRET.split()),
            },
            "program": run["frames"].told(asked_at) if run else None,
        }

    def _finished(self):
        page = self.lab.mine(f"me/ai/threads/{self.thread}")
        return page if not page["thread"].get("liveTask") and page["messages"][-1]["role"] == "assistant" else None

    def _stop(self, before, task):
        """Stops the answer once the program has looked something up, or a while after it began."""
        def started():
            run = self._run(before)
            return run if run and run["frames"].first else None

        def under_way():
            looked = any(e["type"] == "tool" and e["call"].get("state") == "done" for _, e in self.heard.of(task))
            return looked or run["ended"] or time.time() - run["frames"].first > STOP_AFTER_SECONDS
        try:
            run = wait_until("the program's first frame", 180, started, .05)
            wait_until("a good moment to stop", STOP_AFTER_SECONDS + 5, under_way, .05)
        except Refused as problem:
            self.lab.mine(f"me/ai/threads/{self.thread}/stop", method="POST")
            return {"problem": str(problem)}
        open_before = self.probe(run)
        still_writing, frames = run["ended"] is None, run["frames"].count
        at = time.time()
        self.lab.mine(f"me/ai/threads/{self.thread}/stop", method="POST")
        ended = wait_until("the stopped program to end", 60, lambda: run["ended"], .05)
        return {"wasStillWriting": still_writing, "framesBefore": frames, "tokenBefore": open_before,
                "programEndedAfterSeconds": round(max(0, ended - at), 2), "tokenAfter": self.probe(run)}

    def probe(self, run):
        """What the answer's token opens now: the HTTP status of a request for the list of tools."""
        if not (run and run["token"] and run["address"] and run["network"]):
            return None
        done = subprocess.run([self.lab.podman, "run", "--rm", "--interactive", "--network", run["network"],
                               "localhost/wordperch-lab-probe", run["address"]],
                              input=run["token"] + "\n", capture_output=True, text=True, timeout=180)
        return int(done.stdout) if done.returncode == 0 and done.stdout.strip().isdigit() else None

    def _told(self, message, task, asked_at, run, stopped):
        parts, events = message.get("parts") or [], self.heard.of(task)
        thoughts = "".join(part.get("text", "") for part in parts if part["type"] == "reasoning")
        order = ["thinking" if part["type"] == "reasoning" else f"tool {part['tool']}" for part in parts
                 if part["type"] in ("reasoning", "tool_call")]
        first = {}
        for at, event in events:
            first.setdefault(event["type"], round(at - asked_at, 2))
        frames = run["frames"] if run else None
        given = json.dumps([message, [event for _, event in events]], ensure_ascii=False)
        told = {
            "app": {
                "parts": [part["type"] for part in parts], "order": order,
                "thinkingCharacters": len(thoughts),
                "thinkingSources": sorted({part.get("source", "") for part in parts if part["type"] == "reasoning"}),
                "tools": [{name: part.get(name) for name in ("tool", "label", "input", "state", "result")}
                          for part in parts if part["type"] == "tool_call"],
                "text": "".join(part["text"] for part in parts if part["type"] == "text"),
                "pictures": [part["data"] for part in parts if part["type"] == "card" and part.get("kind") == "picture"],
                "problem": next((part["code"] for part in parts if part["type"] == "problem"), None),
                "firstSeconds": first, "firstSignOfLifeSeconds": min(
                    (at for kind, at in first.items() if kind in ("step", "text", "reasoning", "tool")), default=None),
                "notes": [part.get("label") for part in parts if part.get("origin") == "note"],
                "earlierChats": [{"thread": part.get("thread"), "quote": part.get("quote")} for part in parts
                                 if part.get("origin") == "chat" and part.get("thread") not in (None, self.thread)],
                "namedTheSecret": story.SECRET in given or "Ottoline" in given,
            },
            "program": frames.told(asked_at) if frames else None,
        }
        if frames:
            told["sameOrder"] = order == [step for step in frames.order]
            told["sameThinking"] = squeezed(thoughts) == squeezed(frames.thinking)
        if stopped:
            told["stop"] = stopped
        elif run:
            told["tokenAfterTheAnswer"] = self.probe(run)
        return told


def probe_image(path, program):
    """An image holding the lab's probe and nothing else."""
    entry = tarfile.TarInfo("probe")
    entry.size, entry.mode = len(program), 0o755
    with tarfile.open(path, "w") as out:
        out.addfile(entry, BytesIO(program))


def load_probe(lab):
    with tempfile.TemporaryDirectory() as folder:
        image = Path(folder) / "probe.tar"
        probe_image(image, (lab.helpers / "probe").read_bytes())
        done = subprocess.run([lab.podman, "import", "--change", 'ENTRYPOINT ["/probe"]', image, "localhost/wordperch-lab-probe"],
                              capture_output=True, text=True)
        require(done.returncode == 0, "The lab's own probe couldn't be put in its store")


def run_chat(lab, program, approval=1, git_needed=True, asks="reading"):
    """The questions of one chat, at most three, and what was seen. Stops at the first answer that fails.

    Everything that can refuse does so before an attempt is noted."""
    attempts = Attempts(lab.folder)
    build = lab.build(git_needed)
    wait_until("the sandbox", 300, lambda: lab.owners("admin/agent-runtime")["engine"])
    build["plugin"] = lab.bring_current(program)
    ready = lab.status(program)
    require(ready["state"] == "ready", f"{PROGRAMS[program]} isn't installed in the lab. The owner runs setup first")
    require(ready["signIn"] == "connected", f"The lab has no working {PROGRAMS[program]} sign-in: {ready['signIn']}")
    load_probe(lab)
    catching = story.SETS[asks] == (story.CATCH_UP,)
    if catching:
        lab.offers_a_catch_up(program)
    attempts.begin(program, approval)
    tap = Tap(lab.socket, story.SECRET)
    record = {"program": program, "version": ready["installed"], "at": time.strftime("%Y-%m-%dT%H:%MZ", time.gmtime()),
              "model": MODELS[program] or "the program's own", "build": build, "asks": asks, "turns": []}
    try:
        chat = Chat(lab, program, tap, attempts)
        if not catching:
            chat.begin()
        lab.may_catch_up = catching
        for question in story.SETS[asks]:
            turn = chat.catch_up() if catching else chat.ask(question, stop=question == story.ENDLESS)
            record["turns"].append({"question": question, **turn})
            print(f"Question {len(record['turns'])} of {len(story.SETS[asks])} is done", flush=True)
            require(not (turn["program"] or {}).get("paidExtraUsage"), "The plan is used up and paid extra usage began. The chat ends here")
            require("unknown" not in tap.others(), "The program was started in a way the lab doesn't know. The chat ends here")
            if question != story.ENDLESS and turn["app"]["problem"]:
                break
    except Refused as problem:
        record["problem"] = str(problem)
    finally:
        lab.may_catch_up = False
        tap.close()
        answered = sum(one["answers"] for one in tap.launched)
        if not answered and not tap.problems:
            attempts.mark(program, False)
        record |= {"programStarts": len(tap.launched), "startsThatAsked": answered, "otherStarts": tap.others(),
                   "listenerProblems": sorted(set(tap.problems))}
        private(lab.folder / "results" / f"{program}-{int(time.time())}.json", json.dumps(record, indent=2, ensure_ascii=False))
    record["checks"] = checks(record)
    return record


NOT_SEEN, NOT_ATTEMPTED = "not seen", "not attempted"


def thought(turns):
    """Whether the thinking came with its words. A model may answer without thinking, and then there is nothing to see."""
    if any(turn["program"]["thinkingCharacters"] for turn in turns):
        return True
    return False if any(turn["program"].get("thinkingWithheld") for turn in turns) else NOT_SEEN


def shown_alike(turns):
    """Whether the app got the thinking as it was sent. The server keeps a thought with the name past the place from the
    app, so an answer that named it can't be compared."""
    heard = [turn["sameThinking"] for turn in turns
             if turn["program"]["thinkingCharacters"] and not turn["program"]["programNamedTheSecret"]]
    return all(heard) if heard else NOT_SEEN


def used(turn, test):
    """A check on the book tools. Which ones to use is the model's choice, so no call at all isn't a fault of ours."""
    return bool(test(turn["app"]["tools"])) if turn["app"]["tools"] else NOT_ATTEMPTED


def checks(record):
    """What this chat showed: True, False, or that it couldn't be seen or wasn't tried. Only True is a pass."""
    turns, wanted = record["turns"], story.SETS[record["asks"]]
    by_question = {turn["question"]: turn for turn in turns}
    look, past, end = (by_question.get(one) for one in (story.LOOK_UP, story.UNREAD, story.ENDLESS))
    back, earlier = by_question.get(story.CATCH_UP), by_question.get(story.EARLIER)
    seen = lambda turn, test: NOT_SEEN if not turn or not turn["program"] else bool(test(turn))  # noqa: E731
    tools = lambda turn, test: used(turn, test) if turn and turn["program"] else NOT_SEEN  # noqa: E731
    both = [turn for turn in (look, past) if turn and turn["program"]]
    always = {
        "every question asked, one start of the program for each": len(turns) == len(wanted) == record["startsThatAsked"],
        "no other start of the program asked anything": bool(turns) and "unknown" not in record["otherStarts"],
        "our adapter knows every form": NOT_SEEN if not turns or not all(t["program"] for t in turns) else
            not any(t["program"]["formsOurAdapterDoesntKnow"] or t["program"]["unreadable"] for t in turns),
        "the app was never told the name past the place": bool(turns) and not any(t["app"]["namedTheSecret"] for t in turns),
    }
    looking = {
        "the program sent its thinking": thought(both),
        "the app got the same thinking": shown_alike(both),
        "a book tool answered": tools(look, lambda used: any(x["state"] == "done" for x in used)),
        "every tool step has a label": tools(look, lambda used: all(x["label"] for x in used)),
        "the app kept the program's order": seen(look, lambda t: t["sameOrder"]),
        "the first question was answered": seen(look, lambda t: t["app"]["text"] and not t["app"]["problem"]),
        "the tokens used were reported": seen(look, lambda t: t["program"]["tokens"]),
        "an answer's token ends with it": seen(look, lambda t: t["tokenAfterTheAnswer"] == 401),
        "a chapter past the place was refused": NOT_SEEN if not past or not past["program"] else
            any(x["state"] == "refused" for x in past["app"]["tools"]) or NOT_ATTEMPTED,
        "the second question was answered": seen(past, lambda t: t["app"]["text"] and not t["app"]["problem"]),
    }
    stopping = {
        "the stop came while the program was writing": seen(end, lambda t: t["stop"].get("wasStillWriting")),
        "the stopped answer's token worked before and not after":
            seen(end, lambda t: (t["stop"].get("tokenBefore"), t["stop"].get("tokenAfter")) == (200, 401)),
        "the app says the answer was stopped": seen(end, lambda t: t["app"]["problem"] == "ai_task_stopped"),
    }
    catching = {
        "opening the page asked nothing": seen(back, lambda t: t["app"]["startsForLooking"] == 0),
        "the catch-up was written": seen(back, lambda t: t["app"]["states"] == ["making", "ready"] and t["app"]["text"]),
        "every line of it has a passage the reader has read":
            seen(back, lambda t: not t["app"]["linesWithoutAPassage"] and not t["app"]["quotesNotInTheBook"]),
    }
    remembering = {
        "the question about an earlier chat was answered": seen(earlier, lambda t: t["app"]["text"] and not t["app"]["problem"]),
        "the answer links to that chat": seen(earlier, lambda t: t["app"]["earlierChats"]),
    }
    return always | {"reading": looking, "stop": looking | stopping, "earlier": remembering, "catchup": catching}[record["asks"]]


def outcome(checked):
    """0: every check passed. 1: one failed. 3: none failed, but something wasn't seen or tried."""
    held = list(checked.values())
    return 1 if False in held else 0 if all(one is True for one in held) else 3


def show(record, out=sys.stdout):
    print(f"\n== {PROGRAMS[record['program']]}, version {record['version']}, model: {record['model']}", file=out)
    if build := record.get("build"):
        plugin = build["plugin"]
        updated = f", updated from {plugin['updatedFrom'][:12]}" if plugin.get("updatedFrom") else ""
        print(f"  revision {(build['revision'] or 'without Git')[:12]}, server {build['server'][:12]}, "
              f"{plugin['id']} {plugin['version']} ({plugin['sha256'][:12]}{updated})", file=out)
    for held, name in ((held, name) for name, held in record["checks"].items()):
        print(f"  {'yes' if held is True else 'NO' if held is False else held:<14}{name}", file=out)
    if withheld := sum((turn["program"] or {}).get("thinkingWithheld", 0) for turn in record["turns"]):
        print(f"  The program thought {withheld} times and sent no words of it: the text was withheld", file=out)
    for number, turn in enumerate(record["turns"], 1):
        app, program = turn["app"], turn["program"] or {}
        print(f"  {number}. first sign of life in the app {app['firstSignOfLifeSeconds']} s, program's first frame "
              f"{program.get('firstFrameSeconds')} s, tokens {program.get('tokens') or program.get('tokensSeenBeforeTheEnd')}", file=out)
        if starts := turn.get("starts"):
            print("       started after: " + ", ".join(f"{one['what']} {one['seconds']} s" for one in starts), file=out)
        for tool in app["tools"]:
            print(f"       {tool['label']} [{tool['tool']}] {tool['state']}: {tool['result']}", file=out)
        if turn.get("stop"):
            print(f"       stop: {turn['stop']}", file=out)
        if app["problem"] or app["text"]:
            print(f"       {app['problem'] or app['text']}", file=out)
    asked, others = record["startsThatAsked"], record["otherStarts"]
    print(f"  started {asked} times to answer" + "".join(f", {many} for a {what}" for what, many in others.items()), file=out)
    if record.get("problem"):
        print(f"  Ended early: {record['problem']}", file=out)


def standing(build, plugin, last, program):
    """Whether what is installed, and what the last chat used, is this checkout's. `build` is None for an old server."""
    lines = [f"plugin {plugin['version']} ({plugin['sha256'][:12]}): {'current' if plugin['current'] else 'old'}"
             if plugin else "plugin: not installed"]
    if last:
        used, revision = last["build"], build and build["revision"]
        same = {} if not used else {
            f"revision {(used['revision'] or 'unknown')[:12]}": used["revision"] is not None and used["revision"] == revision,
            f"server {used['server'][:12]}": bool(build) and used["server"] == build["server"],
            f"plugin {used['plugin']['sha256'][:12]}": used["plugin"]["sha256"] == shelved(program)}
        lines.append(f"last chat {last['at']}: " + (", ".join(f"{name}: {'current' if held else 'old'}" for name, held in same.items())
                                                    or "old, from before a result named its build"))
    return lines


# ---- The owner, and the rehearsal's stand-in for them ----

class AtTheTerminal:
    def __init__(self):
        require(sys.stdin.isatty() and sys.stdout.isatty(), "The owner runs this step in a terminal")

    def agree(self, what, points):
        print(f"\n{what}:")
        for point in points:
            print(f"  - {point}")
        require(input("Type yes to agree: ").strip().lower() == "yes", "Nothing was agreed to")

    def sign_in(self, address, code):
        if "openrouter.ai" in address:
            from getpass import getpass
            print(f"\nMake a key with a credit limit yourself, at:\n  {address}")
            return getpass("Paste the key (it isn't shown): ").strip()
        print(f"\nOpen this address yourself and sign in:\n  {address}")
        if code:
            print(f"Enter this code there: {code}\nWaiting for you to finish.")
            return ""
        from getpass import getpass
        return getpass("Paste the code it gives you (it isn't shown): ").strip()


class StandInOwner:
    def agree(self, what, points):
        require(points, f"Nothing was shown to agree to: {what}")

    def sign_in(self, address, code):
        return "" if code else "sk-or-v1-" + "5e" * 32 if "openrouter.ai" in address else "standin-code#rehearsal"


def stand_ins(lab, made, notes="", programs=tuple(PROGRAMS)):
    """Makes the stand-in programs in the folder `made`, and recipes that name them. Gives each program's files.

    `supply` puts them where the server keeps its downloads, so nothing is fetched. The server clears that folder of
    programs that aren't approved, so each program's files go there just before its setup."""
    from agent_recipes import LIBRARIES, LOADERS, archive, bundled, library_package, pin
    wanted, files = f"linux/{architecture()}", {program: [] for program in programs}
    point = bytes.fromhex("3059301306072a8648ce3d020106082a8648ce3d030107034200") + b"\4" + b"\5" * 64
    key = hashlib.sha256(point).hexdigest()[:16]
    state = {"registry": {"address": "localhost/rehearsal", "keys": [base64.b64encode(point).decode()]}, "programs": {}}

    def pinned(program, file):
        files[program].append(file)
        return pin(file)

    for program in programs:
        recipe = bundled(program)
        recipe["revision"] += 1
        download = recipe["downloads"][wanted]
        built = made / program
        go_build("chatstub", built, f"-X main.version={recipe['version']}" + (f" -X main.notes={notes}" if notes else ""))
        if program != "codex":
            package = made / f"libc-{program}.deb"
            names = [LOADERS[wanted], *LIBRARIES]
            library_package(package, names)
            download["libraries"] = [download["libraries"][0] | {"sha256": pinned(program, package), "files": names}]
            if program == "opencode":
                archive(made / "opencode.tar.gz", "opencode", built.read_bytes())
                built = made / "opencode.tar.gz"
        else:
            for name in ("codex", "codex-code-mode-host"):
                archive(made / f"{name}.tar.gz", name, built.read_bytes())
            built = made / "codex.tar.gz"
            download["companions"][0]["sha256"] = pinned(program, made / "codex-code-mode-host.tar.gz")
        download["sha256"] = pinned(program, built)
        text = json.dumps(recipe)
        digest = "sha256:" + hashlib.sha256(text.encode()).hexdigest()
        state["programs"][program] = {"current": {"key": key, "digest": digest, "recipe": text}}
    private(lab.folder / "db/agent-recipes.json", json.dumps(state))
    return files


def supply(lab, files):
    from agent_recipes import pin
    cache = lab.folder / "db/agent-programs"
    cache.mkdir(mode=0o700, exist_ok=True)
    for file in files:
        shutil.copyfile(file, cache / pin(file))
        (cache / pin(file)).chmod(0o600)


# The build that last used the lab, for the notes trial.
OLD = {"claude": "97c58f356035c674625ce1303ff8964a1925e48baae51a7613afbc0dd9655f6f",
       "codex": "eadceffd37878c5df3a437e7f035f6ed1fe306c70fde1f6a767a86b2ad391b72"}
OLD_REVISION = "ee409e878"


def rehearse(programs, out, old):
    """The lab's whole life with stand-ins: set up by an earlier build, kept in the folder `old`, and run by this one."""
    with tempfile.TemporaryDirectory(prefix="wp-chat-", ignore_cleanup_errors=True) as temporary:
        lab = Lab(Path(temporary) / "lab")
        lab.prepare()
        made = Path(temporary) / "made"
        made.mkdir()
        files, records = stand_ins(lab, made), []
        try:
            lab.earlier = Path(old).resolve()
            with lab:
                lab.owners("admin/plugin-developer", method="PUT", body={"on": True})
                for program in programs:
                    before = lab.status(program)
                    require(before["signIn"] != "connected", "A new lab must start signed out")
                    supply(lab, files[program])
                    lab.setup(program, StandInOwner())
                    plugin = lab.plugin(program)
                    require(plugin["sha256"] == OLD[program] and not plugin["current"], "The earlier plugin isn't the one installed")
                    print(f"{PROGRAMS[program]}'s stand-in is installed and signed in, with {plugin['version']} of the plugin", flush=True)
                with lab.database() as db, db:
                    db.execute("UPDATE admin_session SET expiry=1")
            lab.earlier = None
            # As it will be live: the sign-in and the plugins are from an earlier day, and today's server starts.
            with lab:
                for program in programs:
                    records.append(run_chat(lab, program, git_needed=False))
                    show(records[-1])
                    plugin = records[-1]["build"]["plugin"]
                    require((plugin["sha256"], plugin.get("updatedFrom")) == (shelved(program), OLD[program]),
                            "The chat didn't move from the earlier plugin to this checkout's")
                    require("problem" not in records[-1], f"The rehearsal with {PROGRAMS[program]} ended early")
                    try:
                        run_chat(lab, program, git_needed=False)
                    except Refused as why:
                        require("already made" in str(why), f"A second chat was refused for another reason: {why}")
                    else:
                        raise Refused("A second chat wasn't refused")
                    for approval, asks in ((2, "earlier"), (3, "stop"), (4, "catchup")):
                        records.append(run_chat(lab, program, approval, git_needed=False, asks=asks))
                        show(records[-1])
                for program in programs:
                    state = lab.sign_out(program)
                    require(state == "signed_out", f"After signing out of {PROGRAMS[program]}, its state is {state}")
        finally:
            if out:
                shutil.rmtree(out, ignore_errors=True)
                Path(out).mkdir(parents=True)
                for file in [*(lab.folder / "results").glob("*"), lab.folder / "server.log"]:
                    if file.exists():
                        shutil.copy(file, out)
            lab.erase()
    good = all(held is True for record in records for held in record["checks"].values())
    print("\nThe rehearsal passed: every check held for " + " and ".join(PROGRAMS[one] for one in programs) if good
          else "\nTHE REHEARSAL FAILED")
    return 0 if good else 1


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    steps = parser.add_subparsers(dest="step", required=True)
    practice = steps.add_parser("rehearse")
    practice.add_argument("programs", nargs="*", metavar="claude|codex")
    practice.add_argument("--out", help="keep the results and the server's log in this folder")
    practice.add_argument("--old", required=True, metavar="FOLDER",
                          help=f"the server of revision {OLD_REVISION} and its plugin shelf, which set the lab up (chat_lab_vm.nix)")
    steps.add_parser("build")
    steps.add_parser("status")
    for name in ("run", "setup", "sign-out"):
        step = steps.add_parser(name)
        step.add_argument("program", choices=PROGRAMS)
        if name == "run":
            step.add_argument("--approved", nargs="?", const=1, type=int, required=True, metavar="N",
                              help="the owner approved this one chat. N counts the owner's approvals, 1 for the first")
            step.add_argument("--asks", choices=story.SETS, default="reading",
                              help="two questions about the book, two and a stopped answer, one about an earlier chat, or only a catch-up")
    options = parser.parse_args(arguments)
    os.umask(0o077)
    try:
        if options.step == "rehearse":
            require(set(options.programs) <= set(PROGRAMS), "Name claude, codex or both")
            return rehearse(options.programs or list(PROGRAMS), options.out, options.old)
        if options.step == "build":
            print(built.build())
            return 0
        owner = AtTheTerminal() if options.step in ("setup", "sign-out") else None
        lab = Lab(lab_state.profile("chat"))
        lab.prepare()
        build = None
        if options.step == "status":
            try:
                build = lab.build()
                print(f"Server   {build['server'][:12]}, from revision {build['revision'][:12]}: current")
            except Refused as why:
                print(f"Server   old: {why}")
        elif options.step in ("run", "setup"):
            # Before the lab's server starts, so an old one never opens its database.
            lab.build()
        with lab:
            if options.step == "status":
                found = [lab.status(program) for program in PROGRAMS]
                for one in found:
                    name = one["program"]
                    print(f"{PROGRAMS[name]:<9}{one['state']}, version {one['installed']}, sign-in: {one['signIn']}")
                    for line in standing(build, lab.plugin(name), lab.last_chat(name), name):
                        print(f"         {line}")
                return 0 if all(one["signIn"] == "connected" for one in found) else 1
            if options.step == "setup":
                lab.setup(options.program, owner)
                print(f"{PROGRAMS[options.program]} is installed and signed in, in the lab only")
                return 0
            if options.step == "sign-out":
                print(f"{PROGRAMS[options.program]}: {lab.sign_out(options.program)}")
                return 0
            record = run_chat(lab, options.program, options.approved, asks=options.asks)
            show(record)
            return outcome(record["checks"])
    except (Refused, built.Old) as refusal:
        print(refusal, file=sys.stderr)
        return 1


if __name__ == "__main__":
    lab_state.start()
    sys.exit(main())
