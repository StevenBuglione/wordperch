"""An invented household on a server installed the way it was before WordPerch's manager, for server_takeover.py.

It makes the folder, the units and the start file that tools/release/household leaves, with the files from this
repository. The readers, their books and their passwords are made up. Everything goes through the web calls the apps use.
"""
from http.client import HTTPConnection, HTTPException
import io
import json
from pathlib import Path
import socket
import subprocess
import time
from uuid import uuid4
import zipfile

ROOT = Path(__file__).resolve().parents[2]
STABLE = "/home/ada/wordperch-stable"
ORIGIN = "http://127.0.0.1:18796"
PASSWORD = "Reading from the northern shore."
CHANGED = "Reading from the southern shore."
UNITS = ("wordperch-stable.service", "wordperch-backup.service", "wordperch-backup.timer")
FORWARD = ("wordperch-private.socket", "wordperch-private.service")
BOOKS = 24
# As much as a household really holds: AI programs the server fetched, music, and a database that has grown.
PROGRAMS_MB, MUSIC_MB, DATABASE_MB = 180, 110, 64
# A speech service in the house, which answers only to its key.
VOICES = """
from http.server import BaseHTTPRequestHandler, HTTPServer
class Voices(BaseHTTPRequestHandler):
    def do_GET(self):
        known = self.headers["Authorization"] == "Bearer made-up"
        body = b'{"voices": ["Ada"]}' if known else b"{}"
        self.send_response(200 if known else 401)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
HTTPServer(("127.0.0.1", 5098), Voices).serve_forever()
"""
FILL = f"""
import os, sqlite3
state = "{STABLE}/data/state"
def fill(folder, files, size):
    os.makedirs(folder, exist_ok=True)
    for number in range(files):
        with open(f"{{folder}}/{{number}}.bin", "wb") as out:
            out.write(os.urandom(size))
fill(state + "/agent-programs/invented", 6, {PROGRAMS_MB} * 1024 * 1024 // 6)
fill(state + "/music-files/invented", 220, {MUSIC_MB} * 1024 * 1024 // 220)
db = sqlite3.connect(state + "/wordperch.sqlite3", timeout=60)
for number in range({DATABASE_MB} * 4):
    with db:
        db.execute("INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?, ?, ?, 1772366300)",
                   ("invented-reader", f"invented-{{number}}", os.urandom(128 * 1024).hex()))
db.close()
"""


class Refused(AssertionError):
    def __init__(self, status, path, answer):
        super().__init__(f"{path} answered {status}: {answer}")
        self.status = status


class Site:
    """The household's web address, through an ssh tunnel that is made again whenever the machine restarts."""

    def __init__(self, machine, door=18796):
        self.machine, self.door, self.port, self.tunnel = machine, door, None, None

    def open(self):
        self.close()
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = free.getsockname()[1]
        ssh = self.machine.ssh("ada")
        self.tunnel = subprocess.Popen([*ssh[:-1], "-N", "-L", f"{self.port}:127.0.0.1:{self.door}", ssh[-1]])
        time.sleep(1)

    def close(self):
        if self.tunnel:
            self.tunnel.kill()
            self.tunnel.wait()
        self.tunnel = None

    def send(self, method, path, body=None, cookie=None, headers=None):
        if self.tunnel is None or self.tunnel.poll() is not None:
            self.open()
        connection = HTTPConnection("127.0.0.1", self.port, timeout=30)
        try:
            connection.request(method, "/api/v2/" + path, None if body is None else json.dumps(body), {
                "Host": f"127.0.0.1:{self.door}", "Origin": f"http://127.0.0.1:{self.door}", "Content-Type": "application/json",
                **({"Cookie": cookie} if cookie else {}), **(headers or {})})
            response = connection.getresponse()
            return response.status, response.getheader("Set-Cookie") or "", response.read()
        finally:
            connection.close()

    def ask(self, method, path, body=None, cookie=None, headers=None):
        status, set_cookie, data = self.send(method, path, body, cookie, headers)
        if not 200 <= status < 300:
            raise Refused(status, path, data[:300])
        answer = json.loads(data) if data[:1] in (b"{", b"[") else data.decode(errors="replace")
        return answer, set_cookie.split(";", 1)[0]

    def wait(self, seconds=120):
        deadline = time.monotonic() + seconds
        while True:
            try:
                return self.ask("GET", "setup/status")
            except (OSError, HTTPException, Refused):
                assert time.monotonic() < deadline, "the household's address never answered"
                time.sleep(.3)


def refused(site, *asked):
    try:
        site.ask(*asked)
    except Refused as why:
        return why.status in (401, 403, 404)
    return False


def shelf(orchard):
    """Different books from one original test book: each has its own title and identifier."""
    made = {}
    with zipfile.ZipFile(orchard) as source:
        files = {item.filename: source.read(item) for item in source.infolist()}
    package = next(name for name in files if name.endswith(".opf"))
    text = files[package].decode()
    title = text.split("<dc:title", 1)[1].split(">", 1)[1].split("<", 1)[0]
    name = text.split("<dc:identifier", 1)[1].split(">", 1)[1].split("<", 1)[0]
    for number in range(BOOKS):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as book:
            for path, data in files.items():
                if path == package:
                    data = text.replace(title, f"{title}, volume {number + 1}").replace(name, f"{name}-{number + 1}").encode()
                book.writestr(path, data, zipfile.ZIP_STORED if path == "mimetype" else None)
        made[f"orchard-{number + 1:02}.epub"] = out.getvalue()
    return made


class Household:
    def __init__(self, machine, build):
        self.machine, self.build = machine, build
        self.site = Site(machine)
        self.cookies, self.names, self.keys, self.screens, self.changed = {}, {}, {}, {}, set()

    def password(self, name):
        return CHANGED if name in self.changed else PASSWORD

    def lay_out(self, server):
        """[server] is a command that puts the server at releases/<build>/server on this machine."""
        run, folder = self.machine.run, f"{STABLE}/releases/{self.build}"
        run(f"umask 077; mkdir -p {folder} {STABLE}/data/state {STABLE}/data/assets {STABLE}/data/plugins "
            f"{STABLE}/agents {STABLE}/backups ~/.config/systemd/user ~/Books && : > {STABLE}/.maintenance")
        run(server.format(folder=folder), timeout=600)
        run(f"ln -sfn {folder} {STABLE}/current && echo '{{\"commit\": \"{'0' * 40}\"}}' > {folder}/release.json")
        for source, target in ((ROOT / "deploy/household/start", "start"), (ROOT / "tools/release/household", "household")):
            run(f"umask 077; cat > {STABLE}/{target}; chmod 700 {STABLE}/{target}", stdin=source.read_text())
        run(f"umask 077; cat > {STABLE}/server.env", stdin=f"export WORDPERCH_PUBLIC_ORIGIN={ORIGIN}\n"
            "export WORDPERCH_UPDATE_CHECK=off WORDPERCH_OUTSIDE_SOURCES=off\n"
            "export WORDPERCH_KAVITA_URL=http://127.0.0.1:5099 WORDPERCH_ALLOW_PRIVATE_HTTP=true\n")
        # An AI program the household tool keeps, named by the build's own settings.
        run(f"umask 077; mkdir -p {STABLE}/agents/invented && printf '#!/bin/sh\\nexit 0\\n' > {STABLE}/agents/invented/agent && "
            f"chmod 700 {STABLE}/agents/invented/agent && "
            f"echo 'export WORDPERCH_INVENTED_PROGRAM=\"$PWD/agents/invented/agent\"' > {STABLE}/agents/{self.build}.env")
        proxy = run("ls /run/current-system/sw/lib/systemd/systemd-socket-proxyd /usr/lib/systemd/systemd-socket-proxyd "
                    "2>/dev/null; true").split()[0]
        for unit in UNITS + FORWARD:
            text = (ROOT / "deploy/household" / unit).read_text()
            run(f"cat > ~/.config/systemd/user/{unit}",
                stdin=text.replace("/run/current-system/sw/lib/systemd/systemd-socket-proxyd", proxy))
        self.start_command("admin init-key")
        run(f"test -s {STABLE}/data/key.tink")

    def start_command(self, words):
        """A command of the old server with the settings its service has."""
        database = f"{STABLE}/data/state/wordperch.sqlite3"
        settings = (f"export WORDPERCH_STATE_DIR={STABLE}/data/state WORDPERCH_ASSETS_DIR={STABLE}/data/assets "
                    f"WORDPERCH_KEY_FILE={STABLE}/data/key.tink WORDPERCH_PLUGINS_DIR={STABLE}/data/plugins "
                    f"WORDPERCH_WEB_DIR={STABLE}/current/web WORDPERCH_BIND_ADDRESS=127.0.0.1 WORDPERCH_PORT=18790 "
                    "WORDPERCH_LOCAL_PORT=18790")
        return self.machine.run(f"cd {STABLE} && . ./server.env && {settings} && : {database} && "
                                f"umask 077 && current/server/bin/wordperch {words}")

    def begins(self, orchard):
        run = self.machine.run
        for name, data in shelf(orchard).items():
            subprocess.run([*self.machine.ssh("ada"), f"cat > Books/{name}"], input=data, check=True, timeout=60)
        code = self.start_command("admin claim").strip().splitlines()[-1]
        self.start_command("plugins install /home/ada/openlibrary.wasm")
        self.start_command("admin books /home/ada/Books")
        run("systemctl --user daemon-reload && systemctl --user enable --now wordperch-stable.service "
            "wordperch-backup.timer wordperch-private.socket")
        self.site.wait()
        ask = self.site.ask
        _, owner = ask("POST", "setup/claim", {"code": code, "name": "Ada"})
        for name in ("ada", "bob", "cleo", "dora"):
            invited, _ = ask("POST", "admin/account-invitations", {"username": name}, owner)
            _, self.cookies[name] = ask("POST", "auth/enroll", {"username": name, "password": PASSWORD, "invitation": invited["code"]})
            self.names[name] = ask("GET", "me", cookie=self.cookies[name])[0]["id"]
        self.cookies["owner"] = owner
        deadline = time.monotonic() + 240
        while len(books := ask("GET", "books", cookie=self.cookies["bob"])[0]["books"]) < BOOKS:
            assert time.monotonic() < deadline, f"only {len(books)} of {BOOKS} books were found"
            time.sleep(2)
        self.editions = [ask("POST", f"books/{book['id']}/prepare", {}, self.cookies["bob"])[0]["editionId"]
                         for book in sorted(books, key=lambda book: book["title"])[:4]]
        for offset, name in enumerate(("ada", "bob", "cleo", "dora")):
            for edition in self.editions[:3]:
                self.reads_to(name, edition, 40 + offset)
        # The server seals the key to the speech service. Readers get its voices only while the server can open that.
        run("cat > voices.py", stdin=VOICES)
        run("cat > ~/.config/systemd/user/voices.service", stdin="[Service]\nExecStart=/usr/bin/env python3 -I %h/voices.py\n"
            "[Install]\nWantedBy=default.target\n")
        run("systemctl --user daemon-reload && systemctl --user enable --now voices.service && "
            "for i in $(seq 100); do curl -s http://127.0.0.1:5098 >/dev/null && exit 0; sleep .1; done; exit 1")
        ask("PUT", "admin/speech", {"address": "http://127.0.0.1:5098", "key": "made-up"}, owner)
        for label in ("kept script", "withdrawn script"):
            self.keys[label] = ask("POST", "admin/keys", {"label": label, "scopes": ["admin"]}, owner)[0]
        for screen, name in (("Living room", "bob"), ("Bedroom", "dora"), ("Kitchen", "ada")):
            self.screens[screen] = self.pairs(screen, name)
        run("python3 -", stdin=FILL, timeout=300)

    def pairs(self, screen, name):
        ask = self.site.ask
        offer, _ = ask("POST", "pairings", {"name": screen, "apiMajor": 2})
        code = {"code": offer["code"]}
        found, _ = ask("POST", "pairings/review", code, self.cookies[name])
        ask("POST", f"pairings/{found['id']}/approve", code, self.cookies[name])
        return ask("POST", f"pairings/{offer['id']}/exchange", {"proof": offer["proof"]})[1]

    def place(self, name, edition):
        try:
            return self.site.ask("GET", f"editions/{edition}/progress", cookie=self.cookies[name])[0]
        except Refused as why:
            if why.status == 404:
                return None
            raise

    def reads_to(self, name, edition, offset):
        held = self.place(name, edition)
        if not held:
            manifest = self.site.ask("GET", f"editions/{edition}/manifest", cookie=self.cookies[name])[0]
            held = {"href": max(manifest["blocks"], key=lambda block: block["end"] - block["start"])["href"]}
        revision = held.get("revision")
        self.site.ask("PUT", f"editions/{edition}/progress", {"href": held["href"], "offset": offset}, self.cookies[name],
                      {"WordPerch-Reader": self.names[name], "Idempotency-Key": str(uuid4()),
                       **({"If-Match": f'"{revision}"'} if revision else {"If-None-Match": "*"})})

    def photo(self):
        """What the apps are told, reader by reader."""
        seen = {}
        for path in ("setup/status", "auth/methods"):
            seen[path] = self.site.ask("GET", path)[0]
        for name in self.names:
            for path in ("me", "books", "home", "devices", "me/plugins", "me/sign-in", "me/speech", "me/speech/server/voices",
                         *(f"editions/{edition}/progress" for edition in self.editions[:3])):
                seen[f"{name}: {path}"] = self.answer(path, self.cookies[name])
        for path in ("admin/readers", "admin/plugins", "admin/libraries", "admin/keys", "admin/settings", "admin/speech"):
            seen[f"owner: {path}"] = self.answer(path, self.cookies["owner"])
        # A key's own record of its last requests grows with every photo.
        for key in seen["owner: admin/keys"][1]["keys"]:
            key.pop("recent"), key.pop("lastUsedAt")
        for screen, cookie in self.screens.items():
            for path in ("display", "display/home"):
                seen[f"{screen}: {path}"] = self.answer(path, cookie)
        for name, key in self.keys.items():
            status, _, data = self.site.send("GET", "admin/readers",
                                              headers={"Authorization": f"Bearer {key['secret']}"})
            seen[f"{name}: admin/readers"] = [status, json.loads(data)]
        return seen

    def answer(self, path, cookie):
        status, _, data = self.site.send("GET", path, cookie=cookie)
        return [status, json.loads(data) if data[:1] in (b"{", b"[") else data.decode(errors="replace")]


def leaves(value, path=""):
    if isinstance(value, dict):
        for key, held in value.items():
            yield from leaves(held, f"{path}/{key}")
    elif isinstance(value, list):
        for index, held in enumerate(value):
            yield from leaves(held, f"{path}/{index}")
    else:
        yield path, value


def differences(before, after):
    first, second = dict(leaves(before)), dict(leaves(after))
    return {path: (first.get(path), second.get(path)) for path in sorted(first.keys() | second.keys())
            if first.get(path) != second.get(path)}
