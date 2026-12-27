"""The server that gets the content: the closed box of this tool, or the machine of tools/dev/sitting-machine."""
from contextlib import closing
import json
import os
import shlex
import shutil
import sqlite3
import subprocess
import time
from urllib.error import HTTPError, URLError
from urllib.request import ProxyHandler, Request, build_opener

OPEN = build_opener(ProxyHandler({})).open
LIBRARIES = "state/library-files"
SQL = """import json, sqlite3, sys
asked = json.load(sys.stdin)
with sqlite3.connect(asked["database"], timeout=60) as db:
    print(json.dumps([db.execute(sql, values).fetchall() for sql, values in asked["steps"]]))"""


def private(path, text):
    path.parent.mkdir(mode=0o700, exist_ok=True)
    path.unlink(missing_ok=True)
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as file:
        file.write(text)


class Site:
    """[kept] is the private file with the address and the accounts. Whoever asks is a dict of cookies, which the answers
    fill."""

    def __init__(self, kept):
        self.kept = kept

    def told(self):
        return json.loads(self.kept.read_text())

    @property
    def origin(self):
        return self.told()["address"]

    def keep_account(self, key, name, password):
        told = self.told()
        told["accounts"][key] = dict(username=name, password=password)
        private(self.kept, json.dumps(told, indent=1) + "\n")

    def ask(self, path, who=None, body=None, *, method=None, headers=None):
        given = {"Origin": self.origin, "Content-Type": "application/json", **(headers or {})}
        if who:
            given["Cookie"] = "; ".join(f"{name}={value}" for name, value in who.items())
        request = Request(f"{self.origin}/api/v2/{path}", method=method or ("GET" if body is None else "POST"), headers=given,
                          data=None if body is None else json.dumps(body).encode())
        try:
            with OPEN(request, timeout=120) as reply:
                data = reply.read()
                for line in reply.headers.get_all("Set-Cookie") or ():
                    name, _, value = line.split(";")[0].partition("=")
                    if who is not None:
                        who[name] = value
                return json.loads(data) if data[:1] in (b"{", b"[") else None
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
        return self.steps([(sql, values)])[0]

    def sign_in(self, key):
        account, who = self.told()["accounts"][key], {}
        self.ask("auth/wordperch", who, dict(username=account["username"], password=account["password"]))
        return who

    def frames(self, reader):
        """What this reader's devices told of their frames, as the server keeps it."""
        asked = "SELECT fields FROM record WHERE kind='device_frames' AND reader=?"
        return [row[0] for row in self.steps([(asked, (reader,))], "telemetry.sqlite3")[0]]


class Box(Site):
    def __init__(self, folder):
        super().__init__(folder / "private/sign-in.json")
        self.folder = folder
        self.session = folder / "private/session.json"

    def stay(self, who):
        """Keeps the administrator's sign-in, since a new one would have to be approved first."""
        private(self.session, json.dumps(who))

    def signed_in(self):
        who = json.loads(self.session.read_text())
        self.ask("me/admin/open", who, dict(password=self.told()["accounts"]["owner"]["password"]))
        return who

    def steps(self, steps, file="wordperch.sqlite3"):
        with closing(sqlite3.connect(self.folder / "data/state" / file, timeout=60)) as db, db:
            return [db.execute(sql, values).fetchall() for sql, values in steps]

    def put_library(self, source, name):
        shutil.copytree(source, self.folder / "data" / LIBRARIES / name, dirs_exist_ok=True)

    def put_shared(self, source, name):
        shutil.copytree(source, self.folder / "shared" / name, dirs_exist_ok=True)


class Machine(Site):
    """[command] is `tools/dev/sitting-machine --folder FOLDER`, as words."""
    DATA, SHARED = "/home/ada/.local/share/wordperch/data", "/home/ada/sitting-shared"

    def __init__(self, command, kept):
        super().__init__(kept)
        self.command = shlex.split(command)

    def run(self, *words, given=None):
        return subprocess.run([*self.command, "run", "--", *words], input=given, stdout=subprocess.PIPE, text=True, check=True).stdout

    def signed_in(self):
        """The administrator's sign-in that sitting-machine leaves in its machine, with administration open."""
        lines = self.run("cat", "sitting-session").splitlines()
        parts = [line.removeprefix("#HttpOnly_").split("\t") for line in lines if line.count("\t") == 6]
        who = {part[5]: part[6] for part in parts}
        self.ask("me/admin/open", who, dict(password=self.told()["accounts"]["owner"]["password"]))
        return who

    def steps(self, steps, file="wordperch.sqlite3"):
        asked = dict(database=f"{self.DATA}/state/{file}", steps=steps)
        return [[tuple(row) for row in rows] for rows in json.loads(self.run("python3", "-c", SQL, given=json.dumps(asked)))]

    def put(self, source, target):
        subprocess.run([*self.command, "copy", str(source), target], check=True)

    def put_library(self, source, name):
        self.put(source, f"{self.DATA}/{LIBRARIES}/{name}")

    def put_shared(self, source, name):
        self.put(source, f"{self.SHARED}/{name}")
