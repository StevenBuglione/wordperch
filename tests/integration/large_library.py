"""Measure WordPerch on a generated library of 20,000 books (#77).

    tools/dev/rust-gate conformance-build                       # the binaries it measures
    tools/dev/rust-gate large-run                               # the gate: instructions and Kavita calls per request
    tools/dev/rust-gate large-time                              # p50 and p95 of each path, against its budget

    python3 tests/integration/large_library.py                  # what large-time runs
    python3 tests/integration/large_library.py --passes 40      # more samples
    python3 tests/integration/large_library.py --count          # what large-run runs
    python3 tests/integration/large_library.py --sizes          # bytes of each reply, plain and compressed
    python3 tests/integration/large_library.py --serve          # serves it with the built web reader until stdin closes

The library is generated from a seed by crates/testkit (`large`) and served by a stand-in Kavita on loopback. Nothing of
it is committed and no real account is involved. A reader of the whole library asks for Home, catalog pages, searches
and started books in turns, one request at a time. The timed run exits 1 when a request's p95 is over its path's
budget. It then changes most series, starts a refresh and measures again while the refresh runs.

The counted run is the one the main gate makes, because a busy builder can't change how many instructions a request
takes. What the server does by the clock is kept out of it: the catalog isn't refreshed, background work is waited for,
and the comparisons of kept copies with Kavita's are counted apart. It exits 1 when a path is over its ceiling below: about a quarter above what it took when the ceiling was set,
room for another processor's instruction sets but not for a pass over the whole library.

WORDPERCH_CONFORMANCE and WORDPERCH_RUST_SERVER name built binaries (tools/dev/rust-gate conformance-build makes them).
"""
from argparse import ArgumentParser
from contextlib import contextmanager
from pathlib import Path
from urllib.request import urlopen
import json
import os
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from conformance import ROOT, conformance  # noqa: E402
from intelligence_demo import stop, wait_for_server  # noqa: E402
from kavita_contract import WordPerch  # noqa: E402
from servers import jobs_done, rust_server  # noqa: E402

BOOKS = 20_000
# Each path's most instructions and Kavita calls per request.
CEILINGS = {"home": (205_000_000, 2), "catalog": (475_000_000, 2), "search": (285_000_000, 2), "resume": (56_000_000, 7.9)}
PATHS = tuple(CEILINGS)
# After a started book was opened from its kept copy, the server compares that copy with Kavita's in the background, at
# most this often for each book (COPY_CHECK in crates/http). These calls follow the clock and not the requests, so they
# are counted on their own: a slow machine makes more of them.
CHECKED_BY = ("Series/volumes", "Download/chapter")
CHECKED_EVERY = 10
# The server also asks by itself whether Kavita can be reached, at most this often (PROBE_REST in crates/http's alerts).
# It is the only call without a reader's key, so the stand-in counts it under a name of its own.
REACHED_BY = "Account without a key"
REACHED_EVERY = 240
STARTED_BOOKS = 5
# The server chooses the day's Home this long after its libraries last changed, and hourly after that (crates/http's
# home::spawn). On this library that costs as much as six requests for Home.
HOME_CHOSEN_AFTER = 30
# The web reader's files are checked when the server starts, and nothing here asks for one.
WEB = {"index.html": b"wordperch-flutter-reader flutter_bootstrap.js", "flutter_bootstrap.js": b"x", "main.dart.js": b"x",
       "canvaskit/canvaskit.js": b"x", "canvaskit/canvaskit.wasm": b"\0asm\1\0\0\0", "assets/AssetManifest.bin.json": b"x",
       "assets/FontManifest.json": b"x"}


class Install:
    """A claimed server on the generated library, with one reader whose catalog has synced."""

    def __init__(self, folder, books, web=None):
        self.command = conformance()
        self.folder = Path(folder)
        self.web = web or self.folder / "web"
        self.kavita = subprocess.Popen([*self.command, "large-kavita", "--books", str(books)], cwd=ROOT,
                                       stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.process = None
        try:
            self.start(json.loads(self.kavita.stdout.readline()))
        except BaseException:
            self.close()
            raise

    def start(self, stand_in):
        self.base = stand_in["base"]
        for name, content in WEB.items() if self.web.parent == self.folder else ():
            path = self.web / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        env = {"HOME": str(self.folder), "PATH": os.environ["PATH"], "LANG": "C.UTF-8",
               "WORDPERCH_STATE_DIR": str(self.folder / "db"), "WORDPERCH_ASSETS_DIR": str(self.folder / "assets"),
               "WORDPERCH_PLUGINS_DIR": str(self.folder / "plugins"), "WORDPERCH_WEB_DIR": str(self.web),
               "WORDPERCH_SHELF_DIR": str(ROOT / "plugins/shelf"),
               "WORDPERCH_KEY_FILE": str(self.folder / "key"), "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
               "WORDPERCH_PORT": str(port), "WORDPERCH_LOCAL_PORT": str(port), "WORDPERCH_KAVITA_URL": self.base,
               "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
               "WORDPERCH_NIGHTLY_BACKUPS": "off", "WORDPERCH_UPDATE_CHECK": "off", "WORDPERCH_OUTSIDE_SOURCES": "off"}
        server = str(rust_server())
        admin = lambda task: subprocess.run([server, "admin", task], env=env, check=True, capture_output=True,  # noqa: E731
                                            text=True).stdout.strip()
        admin("init-key")
        claim = admin("claim")
        log = (self.folder / "server.log").open("w")
        self.process = subprocess.Popen([server], env=env, stdout=log, stderr=log)
        self.wp = WordPerch(port)
        self.wp.origin = f"http://127.0.0.1:{port}"
        wait_for_server(self.wp, self.process)
        self.wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
        _, self.cookie = self.wp.join("reader", stand_in["keys"][0])
        self.signed_in = time.monotonic()
        self.wp.request("books", session=self.cookie, timeout=60)
        self.sync_seconds = self.synced(900)

    def sync(self):
        """The reader's last sync: (finished_at, series_total, series_done, failure)."""
        with sqlite3.connect(f"file:{self.folder / 'db/wordperch.sqlite3'}?mode=ro", uri=True) as db:
            return db.execute("SELECT finished_at, series_total, series_done, failure FROM catalog_sync").fetchone()

    def synced(self, patience):
        begun = time.monotonic()
        while True:
            state = self.sync()
            if state and state[3]:
                raise RuntimeError(f"The library's sync stopped: {state[3]}")
            if state and state[0]:
                return round(time.monotonic() - begun, 1)
            if time.monotonic() - begun > patience:
                raise TimeoutError(f"The library didn't sync: {state}")
            time.sleep(.2)

    def ask(self, *arguments, before=()):
        """Runs the conformance tool's reader against this server."""
        return subprocess.run([*before, *self.command, "large-library", "--origin", self.wp.origin, "--cookie", self.cookie,
                               *arguments], cwd=ROOT, capture_output=True, text=True)

    def calls(self):
        """The Kavita calls since last asked, by route."""
        with urlopen(self.base + "/api/control/calls", timeout=10) as reply:
            return json.load(reply)

    def refresh(self, series):
        """Changes some series in the stand-in, and makes the reader's next request refresh the catalog."""
        with urlopen(f"{self.base}/api/control/revise?series={series}&at=2026-06-01T00:00:00", timeout=10) as reply:
            json.load(reply)
        with sqlite3.connect(self.folder / "db/wordperch.sqlite3", timeout=30) as db:
            db.execute("UPDATE catalog_sync SET started_at=1, finished_at=1")
        self.wp.request("books", session=self.cookie)

    def stay_fresh(self):
        """Keeps the catalog from refreshing by the clock, however long the measurement takes, and lets the day's Home be
        chosen first."""
        with sqlite3.connect(self.folder / "db/wordperch.sqlite3", timeout=30) as db:
            db.execute("UPDATE catalog_sync SET finished_at=finished_at+864000")
        time.sleep(max(0, self.signed_in + HOME_CHOSEN_AFTER + 2 - time.monotonic()))

    def edited(self):
        """Gives two books what people change by hand, a cover and a title, so that every list pays for looking them up."""
        with sqlite3.connect(self.folder / "db/wordperch.sqlite3", timeout=30) as db:
            pictured, drawn = [row[0] for row in db.execute("SELECT copy_id FROM catalog_book ORDER BY copy_id LIMIT 2")]
            db.execute("INSERT INTO own_cover(copy_id,version,chosen_at,picture) VALUES(?,'large',1,?)",
                       (pictured, bytes(200_000)))
            db.execute("INSERT INTO own_cover(copy_id,chosen_at) VALUES(?,1)", (drawn,))
            db.execute("INSERT INTO own_detail(copy_id,field,value,edited_at) VALUES(?,'title','\"A title of our own\"',1)",
                       (pictured,))
            db.execute("UPDATE catalog_book SET title='A title of our own',sort_title='title of our own' WHERE copy_id=?",
                       (pictured,))

    def settle(self, still=1.0, patience=120):
        """Waits until the server does nothing by itself: its jobs have ended, the check of every cover after the first
        sync among them, and it has come to rest, as a finished sync still builds Home's snapshot, for one. A busy
        machine can leave the server without a turn for a second, so rest alone doesn't tell that a job has ended."""
        jobs_done(self.folder / "db/wordperch.sqlite3")
        begun, last, since = time.monotonic(), None, time.monotonic()
        while time.monotonic() - since < still:
            fields = Path(f"/proc/{self.process.pid}/stat").read_text().rpartition(")")[2].split()
            spent = int(fields[11]) + int(fields[12])
            # A tick is 10 ms. The server's own clocks cost one now and then.
            if last is None or spent > last + 1:
                last, since = spent, time.monotonic()
            if time.monotonic() - begun > patience:
                raise TimeoutError("The server never came to rest")
            time.sleep(.1)

    def refreshing(self):
        return self.sync()[0] == 1

    def close(self):
        if self.process:
            stop(self.process)
        self.kavita.stdin.close()
        try:
            self.kavita.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.kavita.kill()
            self.kavita.wait()


@contextmanager
def installed(books=BOOKS, web=None):
    with tempfile.TemporaryDirectory(prefix="wordperch-large-") as folder:
        install = Install(folder, books, web)
        try:
            yield install
        finally:
            install.close()


def replayed(reply):
    if reply.returncode:
        sys.exit(reply.stdout + reply.stderr)
    return json.loads(reply.stdout.strip().splitlines()[-1])


def caused(calls):
    """The calls the requests caused, by route, without those the server makes by the clock."""
    return {route: count for route, count in sorted(calls.items()) if route not in (*CHECKED_BY, REACHED_BY)}


def count(install, passes):
    """Each path's user-space instructions and Kavita calls per request, and how often kept copies were compared."""
    perf = os.environ.get("PERF") or "perf"
    install.stay_fresh()
    install.edited()
    found = {}
    for path in PATHS:
        ask = ("--path", path, "--passes")
        # perf counts only the threads that exist when it attaches, and a first visit fills the caches.
        replayed(install.ask(*ask, "3"))
        install.settle()
        install.calls()
        # The tool's own first look finds its pages and books: a run of no passes costs only that.
        spent, compared, reached, begun = [], 0, 0, time.monotonic()
        for turns in (0, passes):
            reply = install.ask(*ask, str(turns), before=(perf, "stat", "-x", ",", "-e", "instructions:u", "-p",
                                                          str(install.process.pid), "--"))
            requests = replayed(reply)["requests"]
            instructions = next(int(line.split(",")[0]) for line in reply.stderr.splitlines()
                                if "instructions" in line and line.split(",")[0].isdigit())
            calls = install.calls()
            compared = max(compared, *(calls.get(route, 0) for route in CHECKED_BY))
            reached += calls.get(REACHED_BY, 0)
            routes = caused(calls)
            spent.append((requests, instructions, sum(routes.values())))
        (_, idle, idle_calls), (requests, instructions, calls) = spent
        found[path] = {"requests": requests, "instructions": round((instructions - idle) / requests),
                       "kavita_calls": round((calls - idle_calls) / requests, 2), "copies_compared": compared,
                       "reached": reached, "routes": routes,
                       "seconds": round(time.monotonic() - begun, 1)}
    return found


def over(paths):
    """What each path that is over its ceiling took."""
    said = [f"{path}: {paths[path][what]:,} {what.replace('_', ' ')} per request, more than {most:,}"
            for path, ceilings in CEILINGS.items() for what, most in zip(("instructions", "kavita_calls"), ceilings)
            if paths[path][what] > most]
    for path, took in paths.items():
        most = STARTED_BOOKS * (2 + int(took["seconds"] // CHECKED_EVERY)) if path == "resume" else 0
        if took["copies_compared"] > most:
            said.append(f"{path}: kept copies were compared {took['copies_compared']} times in {took['seconds']} seconds, "
                        f"more than {most}")
        most = 1 + int(took["seconds"] // REACHED_EVERY)
        if took["reached"] > most:
            said.append(f"{path}: the server asked {took['reached']} times in {took['seconds']} seconds whether Kavita can be "
                        f"reached, more than {most}")
    return said


def measured(install, passes):
    """Each path's latency, and whether every request kept to its budget."""
    reply = install.ask("--passes", str(passes))
    if reply.returncode not in (0, 1) or not reply.stdout:
        sys.exit(reply.stdout + reply.stderr)
    return json.loads(reply.stdout.strip().splitlines()[-1]), reply.returncode == 0


def main():
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--books", type=int, default=BOOKS)
    parser.add_argument("--passes", type=int, default=20)
    parser.add_argument("--count", action="store_true", help="count instructions and Kavita calls, not time")
    parser.add_argument("--sizes", action="store_true", help="reply sizes, and what each gzip level saves and costs")
    parser.add_argument("--serve", action="store_true",
                        help="print the address and a signed-in cookie for flutter_large_library.py, and keep serving")
    parser.add_argument("--changed", type=int, default=9000, help="series changed for the refresh, 0 for none")
    arg = parser.parse_args()
    with installed(arg.books, ROOT / "apps/flutter/build/reader" if arg.serve else None) as install:
        report = {"books": arg.books, "sync_seconds": install.sync_seconds}
        if arg.serve:
            print(json.dumps({**report, "origin": install.wp.origin, "cookie": install.cookie}), flush=True)
            sys.stdin.read()
            return 0
        if arg.sizes:
            print(json.dumps({**report, "replies": replayed(install.ask("--sizes"))}, ensure_ascii=False))
            return 0
        if arg.count:
            paths = count(install, arg.passes)
            print(json.dumps({**report, "paths": paths}))
            for line in (slow := over(paths)):
                print(f"large-library: {line}", file=sys.stderr)
            return 1 if slow else 0
        install.settle()
        report["paths"], kept = measured(install, arg.passes)
        if arg.changed:
            install.refresh(arg.changed)
            report["refreshing"], also = measured(install, 1)
            # Only a measurement that ended before the refresh did says anything about it.
            report["refresh_outlasted_it"] = install.refreshing()
            kept = kept and also
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0 if kept else 1


if __name__ == "__main__":
    sys.exit(main())
