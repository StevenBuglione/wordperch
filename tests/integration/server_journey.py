"""One server's whole life, with the same person, book and reading from the first command to the last (#342).

tests/integration/server_manager.py runs this with --journey-only in each of its virtual machines. A person sets up a
clean computer, reads a page and updates to a version with a newer database. They read on, go back, and meet a version
that starts and never becomes ready. Then they uninstall, keep the books, and find everything again after installing.
Reading goes through the same web calls as the app. A version that isn't ready is given ten minutes, so this takes
a quarter of an hour on each system.
"""
import shlex
import time
from uuid import uuid4

import server_setup
from server_nights import call, done, opens_book

FOLDER = "/home/ada/.local/share/wordperch"
SCHEMA = "SELECT max(CAST(version AS INTEGER)) FROM flyway_schema_history WHERE success=1"
# It changes the database like the real server, stops, and leaves a process that runs and never answers.
NEVER_READY = """#!/bin/sh
if [ $# -eq 0 ] && [ "$WORDPERCH_REHEARSAL" != 1 ]; then
  WORDPERCH_BIND_ADDRESS=192.0.2.1 "${0%/*}/wordperch-real"
  exec sleep infinity
fi
exec "${0%/*}/wordperch-real" "$@"
"""


class Reader:
    def __init__(self, machine, wp):
        self.machine, self.wp = machine, wp
        self.edition = opens_book(machine, wp, "jar")
        self.block = max(self.call("GET", "manifest")["blocks"], key=lambda block: block["end"] - block["start"])
        self.name = done(machine, "jar", "GET", "me")["id"]
        self.page = self.text()
        self.kept = self.files()
        self.schema = wp.sql(SCHEMA)[0][0]

    def call(self, method, path, body=None, headers=()):
        return done(self.machine, "jar", method, f"{self.edition}/{path}", body, headers)

    def text(self):
        return self.call("GET", f"blocks/{self.block['id']}")["text"]

    def files(self):
        return self.machine.run(f"sha256sum Novels/orchard.epub {FOLDER}/data/key.tink")

    def reads_to(self, place):
        status, saved = call(self.machine, "jar", "GET", f"{self.edition}/progress")
        revision = saved["revision"] if status == 200 else 0
        self.call("PUT", "progress", {"href": self.block["href"], "offset": place},
                  (f"WordPerch-Reader: {self.name}", f"Idempotency-Key: {uuid4()}",
                   f'If-Match: "{revision}"' if revision else "If-None-Match: *"))

    def finds(self, build, place, newer_database):
        status = self.wp.status()
        assert (status["ready"], status["release"]["build"]) == (True, build), status
        assert self.text() == self.page and len(self.page) > 100
        found = self.call("GET", "progress")
        assert (found["href"], found["offset"]) == (self.block["href"], place), found
        assert self.files() == self.kept
        schema = self.wp.sql(SCHEMA)[0][0]
        assert schema > self.schema if newer_database else schema == self.schema, (schema, self.schema)


def begins(machine, wp, book):
    machine.run("mkdir -p Novels && tar -xf one.tar wordperch")
    machine.send(book, "Novels/orchard.epub")
    wp.command = "./wordperch"
    server_setup.setup(machine, wp, "--file one.tar --unsigned --no-wait", 8)
    wp.command = "~/.local/bin/wordperch"
    shown = server_setup.setup(machine, wp, "--books Novels --no-wait", 8)
    server_setup.person_opens(machine, shown["person"]["link"])
    assert server_setup.setup(machine, wp, "", 0)["finished"]


def check(machine, wp, files, book):
    one, three = (files[name][1] for name in ("one", "three"))
    say = lambda words: print(f"{machine.system}: {words}", flush=True)
    begins(machine, wp, book)
    reader = Reader(machine, wp)
    reader.reads_to(40)
    reader.finds(one, 40, False)
    say(f"set up a clean computer and read a page of {len(reader.page)} characters")

    wp.ask("update --file three.tar --unsigned")
    reader.finds(three, 40, True)
    reader.reads_to(90)
    say("updated to a version with a newer database and read on")

    kept = wp.ask("rollback")["kept"]
    assert kept["brought"] >= 1 and not kept["addBack"], kept
    reader.finds(one, 90, False)
    machine.run(f"~/.local/bin/wordperch backup import-writes {shlex.quote(kept['file'])}")
    reader.finds(one, 90, False)
    say("went back to the older database, and what was read since came along")

    began = time.monotonic()
    problem = wp.ask("update --file stuck.tar --unsigned", expected=6, timeout=1200)
    assert problem["code"] == "update_went_back" and problem["details"]["running"]["build"] == one, problem
    assert time.monotonic() - began > 500, "it never waited for the version that wasn't ready"
    reader.finds(one, 90, False)
    say(f"a version that never became ready was undone after {time.monotonic() - began:.0f} s, with all the reading")

    assert wp.ask("uninstall")["outcome"] == "uninstalled"
    assert reader.files() == reader.kept
    machine.run(f"test ! -e ~/.local/bin/wordperch && test ! -e {FOLDER}/releases")
    machine.run("! curl -sf http://127.0.0.1:8785/health/ready")
    wp.command = "./wordperch"
    assert wp.ask("install --file one.tar --unsigned")["outcome"] == "installed"
    wp.command = "~/.local/bin/wordperch"
    reader.finds(one, 90, False)
    say("uninstalled, kept the books, and found the same page after installing again")

    assert wp.ask("uninstall --delete-data --confirm wordperch")["outcome"] == "uninstalled"
    machine.run(f"test ! -e {FOLDER} && test -s Novels/orchard.epub")
