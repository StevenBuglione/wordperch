"""Moves an installation from the server's built-in music to the Music files plugin, with both real servers (#337).

    python3 tests/integration/music_files_upgrade.py --old PATH/bin/wordperch --new PATH/bin/wordperch

Not a test: a person runs it, because it needs a server built before #337. That server gets one sample folder of
generated tones in state/music-files, a reader who may listen, and a choice for a book and for one chapter. The new
server then starts on copies of that state: as it is, without its shelf, with the folder away, and without any folder.
Last, the old server is started on the moved state, which it must refuse.
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parent / "fixtures/music"
SHELF = HERE.parents[1] / "plugins/shelf"
PLUGIN = "wordperch-music-files"
MOVED = (("WORDPERCH_MUSIC_DIR", None), ("WORDPERCH_SHARED_DIR", None))


class Server:
    def __init__(self, found, environment, state, program, log, **changes):
        self.found, self.state = found, state
        old = environment["WORDPERCH_STATE_DIR"]
        env = {key: value.replace(old, str(state)) for key, value in environment.items()}
        env["WORDPERCH_PLUGINS_DIR"] = str(state / "plugins")
        for key, value in [*MOVED, *changes.items()]:
            env.pop(key, None)
            if value is not None:
                env[key] = str(value)
        self.origin = found["servers"][0]["origin"]
        self.log = log.open("ab")
        self.process = subprocess.Popen([program], env=env, stdout=self.log, stderr=self.log)

    def __enter__(self):
        self.until(lambda: self.call("me", cookie="reader_cookie"), "the server")
        return self

    def __exit__(self, *_):
        self.process.send_signal(signal.SIGTERM)
        self.process.wait(60)
        self.log.close()

    def call(self, path, method="GET", body=None, cookie="owner_cookie", raw=False):
        request = Request(f"{self.origin}/api/v2/{path}", method=method,
                          data=None if body is None else json.dumps(body).encode(),
                          headers={"Origin": self.origin, "Cookie": self.found[cookie], "Content-Type": "application/json"})
        with urlopen(request, timeout=30) as answer:
            said = answer.read()
        return said if raw else json.loads(said or b"null")

    def refused(self, path, **more):
        try:
            self.call(path, **more)
        except HTTPError as failure:
            return failure.code
        return None

    def until(self, ready, what, seconds=60):
        end, last = time.monotonic() + seconds, None
        while time.monotonic() < end:
            if self.process.poll() is not None:
                sys.exit(f"music_files_upgrade: the server stopped while waiting for {what}; see {self.log.name}")
            try:
                if found := ready():
                    return found
            except HTTPError as failure:
                last = f"{failure.code} {failure.read()[:300]}"
            except (URLError, ConnectionError, TimeoutError) as failure:
                last = repr(failure)
            time.sleep(.1)
        sys.exit(f"music_files_upgrade: no {what} after {seconds} s; last failure {last}; see {self.log.name}")

    def database(self, sql):
        with sqlite3.connect(f"file:{self.state}/wordperch.sqlite3?mode=ro", uri=True) as db:
            return db.execute(sql).fetchall()


def check(name, holds, told=""):
    if not holds:
        sys.exit(f"music_files_upgrade: FAILED {name} {told}")
    print(f"ok    {name}", flush=True)


def before(server, book):
    """What the owner and a reader do with the built-in music. Returns what must still be there afterwards."""
    folder = server.call("admin/music/folders", "POST", {"directory": "Sample"})["folders"][0]
    server.until(lambda: (now := server.call("admin/music")["folders"][0]).get("scannedAt") and now["waiting"] == 0
                 and now["tracks"] == 6, "tracks in the sample folder")
    me = server.call("me", cookie="reader_cookie")["id"]
    server.call("admin/music/sources/server/readers", "PUT", {"readers": [me]})

    def items(view):
        return server.call(f"me/music/server/items?view={view}", cookie="reader_cookie")["items"]
    lists = {view: items(view) for view in ("albums", "tracks", "playlists")}
    album = next(a for a in lists["albums"] if a.get("details", {}).get("artist"))
    edition = server.call(f"books/{book}/prepare", "POST", cookie="reader_cookie")["editionId"]
    chapter = server.call(f"editions/{edition}/manifest", cookie="reader_cookie")["blocks"][0]["href"]
    change = {"source": "server", "set": "music", "edition": edition}
    server.call(f"me/books/{book}/music", "PUT", {**change, "on": True, "item": album["id"]}, "reader_cookie")
    server.call(f"me/books/{book}/music", "PUT",
                {**change, "item": lists["playlists"][0]["id"], "chapters": [chapter]}, "reader_cookie")
    chosen = server.call(f"me/books/{book}/music?edition={edition}", cookie="reader_cookie")
    check("the old server plays what was chosen", chosen["book"]["available"] and chosen["chapters"][0]["music"]["available"])
    return {"folder": folder["id"], "me": me, "lists": lists, "edition": edition, "chosen": chosen}


def read(server):
    """The plugin's folder once everything in it has been read."""
    def ready():
        found = next(s for s in server.call("admin/music")["sources"] if s["id"] == PLUGIN)["folders"]["folders"][0]
        return found if found.get("lookedAt") and found["waiting"] == 0 and not found.get("problem") else None
    return server.until(ready, "the plugin to read the folder")


def listed(server):
    """What the Plugins page shows for the plugin."""
    found = next(i for i in server.call("admin/marketplace")["items"] if i["id"] == PLUGIN)
    return found["state"], found.get("installed")


def named(value):
    return json.loads(json.dumps(value).replace('"server"', f'"{PLUGIN}"'))


def carried_over(server, book, was):
    folder = read(server)
    check("the folder is still chosen", (folder["id"], folder["directory"], folder["ready"]) == (was["folder"], "Sample", 6), folder)
    source = server.call("admin/music")["sources"][0]
    check("the same readers may listen", source["readers"] == [was["me"]], source)
    chosen = server.call(f"me/books/{book}/music?edition={was['edition']}", cookie="reader_cookie")
    check("what the reader chose is there and plays", chosen == named(was["chosen"]), chosen)
    for view, items in was["lists"].items():
        now = server.call(f"me/music/{PLUGIN}/items?view={view}", cookie="reader_cookie")["items"]
        check(f"the {view} are the same", sorted(i["id"] for i in now) == sorted(i["id"] for i in items), now)
    originals = {path.read_bytes() for path in (server.state / "music-files/Sample").iterdir() if path.is_file()}
    for track in was["lists"]["tracks"]:
        audio = server.call(f"me/music/{PLUGIN}/items/{track['id']}/audio", cookie="reader_cookie", raw=True)
        check(f"{track['title']} plays byte for byte", audio in originals)
    server.until(lambda: server.database("SELECT count(*) FROM music_folder") == [(0,)], "the old rows to go")
    check("the old rows went once everything was read", True)
    plugin = next(p for p in server.call("admin/plugins")["plugins"] if p["id"] == PLUGIN)
    check("the plugin runs with exactly two permissions", (plugin["status"], sorted(plugin["granted"]))
          == ("ACTIVE", ["folders:read", "storage"]), plugin)


def main():
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--old", required=True, type=Path, help="a server built before #337")
    parser.add_argument("--new", required=True, type=Path)
    arg = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="wordperch-music-") as temporary:
        tmp = Path(temporary)
        out, logs = tmp / "server.json", tmp / "log"
        serve = subprocess.Popen([sys.executable, HERE / "serve.py", "--out", out], stdin=subprocess.PIPE,
                                 env={**os.environ, "WORDPERCH_RUST_SERVER": str(arg.old)})
        try:
            while not out.exists() or not out.read_text().endswith("}\n"):
                if serve.poll() is not None:
                    sys.exit("music_files_upgrade: the old server didn't start")
                time.sleep(.2)
            found = json.loads(out.read_text())
            rehearse(arg, found, tmp, logs)
        except SystemExit:
            print(logs.read_text(errors="replace")[-6000:] if logs.exists() else "", file=sys.stderr)
            raise
        finally:
            serve.stdin.close()
            serve.wait(60)


def rehearse(arg, found, tmp, logs):
    running, book = found["servers"][0]["pid"], found["book"]
    raw = Path(f"/proc/{running}/environ").read_bytes().split(b"\0")
    environment = dict(os.fsdecode(entry).split("=", 1) for entry in raw if b"=" in entry)
    os.kill(running, signal.SIGTERM)
    while (Path(f"/proc/{running}/stat").exists()
           and Path(f"/proc/{running}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"):
        time.sleep(.1)

    def copy(source, name):
        return Path(shutil.copytree(source, tmp / name, symlinks=True))

    def start(state, program, **changes):
        return Server(found, environment, state, program, logs, **changes)

    empty = copy(environment["WORDPERCH_STATE_DIR"], "empty")
    old = copy(empty, "old")
    sample = old / "music-files/Sample"
    sample.mkdir(parents=True)
    for tone in FIXTURES.glob("tide.*"):
        shutil.copy(tone, sample)
    (sample / "Evening.m3u").write_text("#EXTM3U\ntide.flac\ntide.mp3\n")
    with start(old, arg.old) as server:
        was = before(server, book)
    plain, shelfless, away = copy(old, "plain"), copy(old, "shelfless"), copy(old, "away")

    print("-- the update as the household gets it")
    with start(plain, arg.new, WORDPERCH_SHELF_DIR=None) as server:
        carried_over(server, book, was)
        recent = server.call("admin/plugin-updates")["recent"]
        check("the plugin is in the recent changes", [(c["id"], c["how"], c.get("from")) for c in recent][:1]
              == [(PLUGIN, "AUTOMATIC", None)], recent)
        check("the Plugins page lists it as installed", listed(server)[0] == "INSTALLED" and listed(server)[1], listed(server))
        server.call(f"admin/plugins/{PLUGIN}/disable", "POST")
        check("the Plugins page says it is off", listed(server)[0] == "OFF", listed(server))
        check("turned off, there is no music", server.call("me/music", cookie="reader_cookie")["sources"] == [])
        server.call(f"admin/plugins/{PLUGIN}/enable", "POST")
        carried_over(server, book, was)
        server.call(f"admin/marketplace/{PLUGIN}?signIns=delete", "DELETE")
        check("the Plugins page offers it again", listed(server) == ("GET", None), listed(server))
        check("removed, there is no music", server.call("me/music", cookie="reader_cookie")["sources"] == [])
    with start(plain, arg.new, WORDPERCH_SHELF_DIR=None) as server:
        time.sleep(3)
        check("a removed plugin stays removed", server.call("admin/music") == {"sources": []})
        kept = server.call(f"me/books/{book}/music?edition={was['edition']}", cookie="reader_cookie")
        check("the choice is kept without its music", kept["book"]["title"] == was["chosen"]["book"]["title"]
              and not kept["book"]["available"], kept)

    print("-- the shelf can't be read at first")
    with start(shelfless, arg.new, WORDPERCH_SHELF_DIR=tmp / "nowhere") as server:
        time.sleep(3)
        check("there is no music yet", server.call("admin/music") == {"sources": []})
        check("nothing was lost", server.database("SELECT count(*) FROM music_track") == [(6,)])
    with start(shelfless, arg.new, WORDPERCH_SHELF_DIR=SHELF) as server:
        carried_over(server, book, was)

    print("-- the folder is away at first")
    (away / "music-files/Sample").rename(away / "Sample")
    with start(away, arg.new, WORDPERCH_SHELF_DIR=SHELF) as server:
        def missing():
            sources = server.call("admin/music")["sources"]
            return sources and sources[0]["folders"]["folders"][0].get("problem")
        check("the owner is told why", server.until(missing, "a reason") == "folder_unavailable")
        check("nothing was lost", server.database("SELECT count(*) FROM music_track") == [(6,)])
        (away / "Sample").rename(away / "music-files/Sample")
        server.call(f"admin/plugins/{PLUGIN}/look", "POST")
        carried_over(server, book, was)

    print("-- the backup from before the update, restored without its plugins folder, and updated again")
    restored = copy(old, "restored")
    shutil.copytree(away / "plugins", restored / "plugins", dirs_exist_ok=True)
    with start(restored, arg.new, WORDPERCH_SHELF_DIR=SHELF) as server:
        carried_over(server, book, was)

    print("-- an installation without a music folder")
    with start(empty, arg.new, WORDPERCH_SHELF_DIR=SHELF) as server:
        time.sleep(3)
        music, plugins = server.call("admin/music"), [p["id"] for p in server.call("admin/plugins")["plugins"]]
        check("it doesn't get the plugin", music == {"sources": []} and PLUGIN not in plugins, (music, plugins))
        offers = server.call("admin/marketplace")["items"]
        check("it can get it", any(o["id"] == PLUGIN and o["state"] == "GET" for o in offers))

    print("-- the old server on the moved state")
    went = logs.stat().st_size
    refusal = start(away, arg.old)
    check("it doesn't start", refusal.process.wait(60) != 0)
    refusal.log.close()
    said = logs.read_bytes()[went:].decode(errors="replace")
    check("it says why and changes nothing", "made by a newer WordPerch" in said and "Nothing was changed" in said, said)
    with start(away, arg.new, WORDPERCH_SHELF_DIR=SHELF) as server:
        carried_over(server, book, was)
    print("music_files_upgrade: passed")


if __name__ == "__main__":
    main()
