"""Rehearse a preference-to-Keychain import on *new* simulators only."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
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


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.headers.get("Cookie") != COOKIE + "=" + VALUE:
            self.send_error(401)
            return
        path = urlsplit(self.path).path
        book = {"id": "example", "title": "The Lantern", "library": "Stories"}
        if path == "/api/v2/me":
            body = {"name": "Synthetic", "id": "demo", "role": "reader"}
        elif path in ("/api/v2/home", "/api/v2/books"):
            body = {"books": [book], "libraries": ["Stories"], "canRead": True}
        else:
            self.send_error(404)
            return
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
        if path == "/api/v2/home":
            READY.set()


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
        prefs.write_bytes(plistlib.dumps({
            "wordperch.server": f"http://{HOST}:{port}",
            "wordperch.session.cookies": json.dumps([old]),
            "wordperch.welcomed": "1",
        }))
        for stage in ("import", "restore"):
            READY.clear()
            sim("launch", identifier, BUNDLE)
            try:
                if not READY.wait(25):
                    raise AssertionError(f"{name} did not authenticate during {stage}")
                # Preferences reach the file asynchronously. Verify the actual
                # file before terminating, so launch two cannot re-import it.
                deadline = time.monotonic() + 18
                while plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
                    if time.monotonic() >= deadline:
                        raise AssertionError("Timed out waiting for the legacy jar to clear")
                    time.sleep(.25)
                time.sleep(2)
            finally:
                sim("io", identifier, "screenshot", BUILD / f"device-check/{name}-{stage}.png")
                sim("terminate", identifier, BUNDLE)
            if plistlib.loads(prefs.read_bytes()).get("wordperch.session.cookies") != "[]":
                raise AssertionError("Legacy jar was not consumed")
            print(name, stage, "passed", flush=True)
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
