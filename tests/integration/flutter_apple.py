"""Rehearse a preference-to-Keychain import on *new* simulators only."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from hashlib import sha256
from pathlib import Path
import plistlib
import subprocess
from threading import Event, Thread
import time
from urllib.parse import urlsplit
from uuid import uuid4

BUNDLE = "com.wordperch.app"
BUILD = Path(__file__).resolve().parents[2] / "apps/flutter/build"
HOST = "127.0.0.1"
COOKIE = "wordperch-reader"
VALUE = "simulator-fixture"
READY = Event()
INBOX = Event()
CONTACT = Event()


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        CONTACT.set()
        if self.headers.get("Cookie") != COOKIE + "=" + VALUE:
            self.send_error(401)
            return
        if urlsplit(self.path).path != "/api/v2/books/example/study":
            self.send_error(404)
            return
        if json.loads(self.rfile.read(int(self.headers["Content-Length"]))) != {"mode": "progress"}:
            self.send_error(400)
            return
        self.reply({"mode": "progress"})

    def do_GET(self):
        CONTACT.set()
        if self.headers.get("Cookie") != COOKIE + "=" + VALUE:
            self.send_error(401)
            return
        path = urlsplit(self.path).path
        book = {"id": "example", "title": "The Lantern", "library": "Stories"}
        if path == "/api/v2/me":
            body = {"name": "Synthetic", "id": "demo", "role": "reader"}
        elif path == "/api/v2/me/preferences":
            body = {"values": {"notify.newBooks": "every", "notify.reminder": "21:00", "ui.language": "es"}}
        elif path == "/api/v2/me/push/config":
            body = {"webPushKey": "", "relay": False}
        elif path == "/api/v2/me/inbox":
            body = {"unread": 0, "items": []}
            INBOX.set()
        elif path == "/api/v2/editions/example-ed/progress":
            # The other device is further along. No position should be submitted.
            body = {"href": "one", "offset": 8, "revision": 2}
        elif path in ("/api/v2/home", "/api/v2/books"):
            body = {"books": [book], "libraries": ["Stories"], "canRead": True}
            if path == "/api/v2/home":
                body["featured"] = book
        else:
            self.send_error(404)
            return
        self.reply(body)
        if path == "/api/v2/home":
            READY.set()

    def reply(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def sim(*args):
    return subprocess.check_output(["xcrun", "simctl", *args], text=True, timeout=180).strip()


def exercise(port, runtime, kind, name):
    identifier = sim("create", "WordPerch-" + uuid4().hex, "com.apple.CoreSimulator.SimDeviceType." + kind, runtime)
    try:
        sim("bootstatus", identifier, "-b")
        sim("install", identifier, BUILD / "native/simulator/Runner.app")
        home = Path(sim("get_app_container", identifier, BUNDLE, "data"))
        prefs = home / "Library/Preferences" / (BUNDLE + ".plist")
        prefs.parent.mkdir(parents=True, exist_ok=True)
        old = {"name": COOKIE, "value": VALUE, "domain": HOST, "path": "/", "secure": False, "expires": None}
        saved = home / "Library/Application Support/saved/book-example"
        saved.parent.mkdir(parents=True, exist_ok=True)
        text = "The Lantern"
        manifest = {"editionId": "example-ed", "sourceSha256": "demo", "textVersion": "1", "blocks": [
            {"id": "first", "href": "one", "start": 0, "end": len(text), "spineIndex": 0,
             "sha256": sha256(text.encode()).hexdigest()}
        ]}
        entry = {"bookId": "example", "title": text, "editionId": "example-ed", "savedAt": 1}
        saved.write_text(json.dumps({**entry, "manifest": manifest, "texts": {"first": text},
                                     "placeUnsent": True, "place": {"href": "one", "offset": 1, "revision": 1}}))
        prefs.write_bytes(plistlib.dumps({
            "wordperch.notes.lastReader": f"http://{HOST}:{port}.reader.demo",
            "wordperch.saved.books": json.dumps([{**entry, "bytes": saved.stat().st_size}]),
            "wordperch.server": f"http://{HOST}:{port}",
            "wordperch.session.cookies": json.dumps([old]),
            "wordperch.welcomed": "1",
            "wordperch.reader.paragraphs": "small",
            "wordperch.reader.indent@example": "2.25",
            "wordperch.appearance.v1": json.dumps({"order": ["library", "home", "chats", "notebook"]}),
            "wordperch.alerts.device": "on",
            "wordperch.alerts.seen": "1",
        }))
        for stage in ("import", "restore"):
            READY.clear()
            sim("launch", identifier, BUNDLE)
            try:
                if not READY.wait(25):
                    raise AssertionError(f"{name} did not reach authenticated Home during {stage}")
                # Preferences reach the file asynchronously. Verify the actual
                # file before terminating, so launch two cannot re-import it.
                deadline = time.monotonic() + 18
                while plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
                    if time.monotonic() >= deadline:
                        raise AssertionError("Timed out waiting for the legacy jar to clear")
                    time.sleep(.25)
                while json.loads(saved.read_text())["placeUnsent"]:
                    if time.monotonic() >= deadline:
                        raise AssertionError("Kotlin saved place was not reconciled")
                    time.sleep(.25)
                updated = json.loads(saved.read_text())
                assert updated["place"]["offset"] == 8 and updated["texts"] == {"first": text}
                while plistlib.loads(prefs.read_bytes()).get("wordperch.push.state") != "background":
                    if time.monotonic() >= deadline:
                        raise AssertionError("The installed alert preference was not restored")
                    time.sleep(.25)
                while plistlib.loads(prefs.read_bytes()).get("wordperch.ui.language") != "es":
                    if time.monotonic() >= deadline:
                        raise AssertionError("Server language preference was not restored")
                    time.sleep(.25)
                if stage == "restore":
                    INBOX.clear()
                    # The simulator injects this silent wake-up locally. No APNs service or production token.
                    subprocess.run(["xcrun", "simctl", "push", identifier, BUNDLE, "-"],
                                   input='{"aps":{"content-available":1}}', text=True, check=True, timeout=20)
                    if not INBOX.wait(25):
                        raise AssertionError("Background wake did not reach the authenticated Inbox")
                    print(name, "background Inbox check passed", flush=True)
                time.sleep(2)
            finally:
                sim("io", identifier, "screenshot", BUILD / f"device-check/{name}-{stage}.png")
                sim("terminate", identifier, BUNDLE)
            if plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
                raise AssertionError("Legacy jar was not consumed")
            restored = plistlib.loads(prefs.read_bytes())
            if (restored.get("wordperch.reader.indent@example") != "2.25" or
                    restored.get("wordperch.reader.paragraphs") != "small"):
                raise AssertionError("Stored page appearance changed")
            print(name, stage, "passed", flush=True)

        # Keychain items may survive removal. A clean installation on the same
        # disposable simulator must not attach to the previous server.
        sim("uninstall", identifier, BUNDLE)
        sim("install", identifier, BUILD / "native/simulator/Runner.app")
        CONTACT.clear()
        sim("launch", identifier, BUNDLE)
        try:
            if CONTACT.wait(6):
                raise AssertionError("Reinstallation contacted the previous server")
            sim("io", identifier, "screenshot", BUILD / f"device-check/{name}-fresh.png")
        finally:
            sim("terminate", identifier, BUNDLE)
        print(name, "fresh install stayed offline", flush=True)
    finally:
        try:
            sim("shutdown", identifier)
        finally:
            sim("delete", identifier)


def run():
    (BUILD / "device-check").mkdir(exist_ok=True)
    runtimes = json.loads(sim("list", "runtimes", "-j"))["runtimes"]
    available = [r for r in runtimes if r["isAvailable"] and ".iOS-" in r["identifier"]]
    runtime = max(available, key=lambda r: tuple(map(int, r["version"].split("."))))["identifier"]
    with ThreadingHTTPServer((HOST, 0), Fixture) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            for kind, name in [("iPhone-17-Pro", "phone"), ("iPad-Pro-11-inch-M5-12GB", "tablet")]:
                exercise(server.server_port, runtime, kind, name)
        finally:
            server.shutdown()


if __name__ == "__main__":
    run()
