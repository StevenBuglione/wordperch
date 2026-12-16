"""Rehearse a preference-to-Keychain import on *new* simulators only."""
import argparse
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
TITLE = "The Lantern"
READY = Event()
INBOX = Event()
CONTACT = Event()
SIGNED_OUT = Event()
HOLD_POSITION = Event()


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
        if urlsplit(self.path).path == "/api/v2/me" and not self.headers.get("Cookie"):
            SIGNED_OUT.set()
        if self.headers.get("Cookie") != COOKIE + "=" + VALUE:
            self.send_error(401)
            return
        path = urlsplit(self.path).path
        book = {"id": "example", "title": TITLE, "library": "Stories", "coverPath": ""}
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
            # Leave the pending position for the app being tested. The old
            # client also reconciles it whenever the server is available.
            if HOLD_POSITION.is_set():
                self.send_error(503)
                return
            # The other device is further along. No position should be submitted.
            body = {"href": "one", "offset": 8, "revision": 2}
        elif path in ("/api/v2/home", "/api/v2/books"):
            body = {"books": [book], "libraries": ["Stories"], "readerName": "Synthetic", "canRead": True}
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


def install(identifier, app):
    # A simulator may relocate its data container on replacement. Always look
    # up the current one and compare the contents, not the absolute path.
    expected = plistlib.loads((app / "Info.plist").read_bytes())
    if expected["CFBundleIdentifier"] != BUNDLE or expected.get("DTPlatformName") != "iphonesimulator":
        raise AssertionError("Expected a WordPerch simulator build")
    sim("install", identifier, app)
    app_dir = Path(sim("get_app_container", identifier, BUNDLE, "app"))
    actual = plistlib.loads((app_dir / "Info.plist").read_bytes())
    for field in ("CFBundleIdentifier", "CFBundleExecutable", "CFBundleVersion"):
        if actual[field] != expected[field]:
            raise AssertionError(f"Wrong installed {field}")
    home = Path(sim("get_app_container", identifier, BUNDLE, "data"))
    return home / "Library/Preferences" / (BUNDLE + ".plist"), home / "Library/Application Support/saved/book-example"


def check_kotlin(identifier, name, *, rollback):
    READY.clear()
    SIGNED_OUT.clear()
    sim("launch", identifier, BUNDLE)
    try:
        if rollback:
            if not SIGNED_OUT.wait(30) or READY.is_set():
                raise AssertionError(f"{name} rollback did not request a new sign-in")
        elif not READY.wait(30):
            raise AssertionError(f"{name} original Kotlin app did not authenticate")
        print(name, "Kotlin requested sign-in after rollback" if rollback else "Kotlin reached Home", flush=True)
    finally:
        sim("terminate", identifier, BUNDLE)


def seed(port, prefs, saved):
    prefs.parent.mkdir(parents=True, exist_ok=True)
    old = {"name": COOKIE, "value": VALUE, "domain": HOST, "path": "/", "secure": False, "expires": None}
    saved.parent.mkdir(parents=True, exist_ok=True)
    text = TITLE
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


def rendered(screenshot, *labels):
    # API requests can succeed even when an old scene failed to attach a window.
    subprocess.run(["swift", Path(__file__).with_name("flutter_signin.swift"), *labels, screenshot],
                   check=True, timeout=60)


def check_flutter(identifier, name, prefs, saved, stage):
    screenshot = BUILD / f"device-check/{name}-{stage}.png"
    READY.clear()
    CONTACT.clear()
    SIGNED_OUT.clear()
    sim("launch", identifier, BUNDLE)
    try:
        if not READY.wait(30):
            status = "no request" if not CONTACT.is_set() else (
                "missing session" if SIGNED_OUT.is_set() else "no authenticated Home")
            raise AssertionError(f"{name} failed during {stage} ({status})")
        # Preferences reach the file asynchronously. Verify the actual
        # file before terminating, so launch two cannot re-import it.
        deadline = time.monotonic() + 18
        while plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
            if time.monotonic() >= deadline:
                raise AssertionError("Timed out waiting for the legacy jar to clear")
            time.sleep(.25)
        while json.loads(saved.read_text()).get("placeUnsent", False):
            if time.monotonic() >= deadline:
                raise AssertionError("Kotlin saved place was not reconciled")
            time.sleep(.25)
        updated = json.loads(saved.read_text())
        if updated["place"]["offset"] != 8 or updated["texts"] != {"first": TITLE}:
            raise AssertionError("Saved position or text changed")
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
        sim("io", identifier, "screenshot", screenshot)
        sim("terminate", identifier, BUNDLE)
    if plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
        raise AssertionError("Legacy jar was not consumed")
    restored = plistlib.loads(prefs.read_bytes())
    if (restored.get("wordperch.reader.indent@example") != "2.25" or
            restored.get("wordperch.reader.paragraphs") != "small"):
        raise AssertionError("Stored page appearance changed")
    rendered(screenshot, TITLE)
    print(name, stage, "passed", flush=True)


def check_reinstall(identifier, name):
    # Keychain items may survive removal. A clean installation on the same
    # disposable simulator must not attach to the previous server.
    sim("uninstall", identifier, BUNDLE)
    sim("install", identifier, BUILD / "native/simulator/Runner.app")
    CONTACT.clear()
    sim("launch", identifier, BUNDLE)
    try:
        if CONTACT.wait(6):
            raise AssertionError("Reinstallation contacted the previous server")
        screenshot = BUILD / f"device-check/{name}-fresh.png"
        sim("io", identifier, "screenshot", screenshot)
    finally:
        sim("terminate", identifier, BUNDLE)
    rendered(screenshot, "Connect to your server", "books.example.com")
    print(name, "fresh install stayed offline", flush=True)


def exercise(port, runtime, kind, name, original=None):
    identifier = sim("create", "WordPerch-" + uuid4().hex, "com.apple.CoreSimulator.SimDeviceType." + kind, runtime)
    try:
        sim("bootstatus", identifier, "-b")
        flutter = BUILD / "native/simulator/Runner.app"
        prefs, saved = install(identifier, original or flutter)
        seed(port, prefs, saved)
        if original:
            HOLD_POSITION.set()
            try:
                check_kotlin(identifier, name, rollback=False)
            finally:
                HOLD_POSITION.clear()
            prefs, saved = install(identifier, flutter)
            if json.loads(saved.read_text()).get("placeUnsent") is not True:
                raise AssertionError("Missing pending position at handoff")
        check_flutter(identifier, name, prefs, saved, "import")
        if original:
            check_flutter(identifier, name, prefs, saved, "restart")
            prefs, saved = install(identifier, original)
            check_kotlin(identifier, name, rollback=True)
            if not saved.is_file() or json.loads(saved.read_text())["place"]["offset"] != 8:
                raise AssertionError("Kotlin rollback lost the saved position")
            prefs, saved = install(identifier, flutter)
        check_flutter(identifier, name, prefs, saved, "restore")
        check_reinstall(identifier, name)
    finally:
        try:
            sim("shutdown", identifier)
        finally:
            sim("delete", identifier)


def run(original=None):
    if original and plistlib.loads((original / "Info.plist").read_bytes())["CFBundleExecutable"] != "WordPerch":
        raise AssertionError("Supply the original Kotlin simulator build")
    (BUILD / "device-check").mkdir(exist_ok=True)
    runtimes = json.loads(sim("list", "runtimes", "-j"))["runtimes"]
    available = [r for r in runtimes if r["isAvailable"] and ".iOS-" in r["identifier"]]
    runtime = max(available, key=lambda r: tuple(map(int, r["version"].split("."))))["identifier"]
    print(runtime, flush=True)
    with ThreadingHTTPServer((HOST, 0), Fixture) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            for kind, name in [("iPhone-17-Pro", "phone"), ("iPad-Pro-11-inch-M5-12GB", "tablet")]:
                exercise(server.server_port, runtime, kind, name, original)
        finally:
            server.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kotlin-simulator", type=Path, help="also install the shipping Kotlin app before and after import")
    args = parser.parse_args()
    run(args.kotlin_simulator)
