"""The front door pushes and sends automations on its own (#267, S4 and S5): with its Kotlin child stopped (SIGSTOP),
news still reaches a browser's push service and the owner's relay, and a reader's event their webhook, each exactly
once.

    WORDPERCH_RUST_SERVER=target/debug/wordperch nix shell nixpkgs#jdk17 -c python3 tests/integration/notify_frozen.py

It starts one front door with tests/integration/serve.py (the synthetic install; the push services and relay are the
stand-ins of tests/integration/receivers.py), registers a browser and an iPad, stops the Kotlin child, and leaves the
reader a reply in the Inbox. The front door's round must deliver it while the child is stopped, and no round may
deliver it again. Kotlin's own round is switched off (WORDPERCH_KOTLIN_OFF=push); FrontDoorTest shows it then starts
no round at all. Likewise a webhook automation gets a "book added" event while the child is stopped; with
`automation-sends` off, Kotlin's round sends only to plugin hooks (AutomationsTest).
"""
from base64 import urlsafe_b64encode
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.request import Request, urlopen
import json
import os
import signal
import sqlite3
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from database_backup import kotlin_child  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
# Any valid P-256 point will do (here the curve's generator): nothing here opens the message, only counts it.
P256DH = urlsafe_b64encode(bytes.fromhex(
    "04" "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296"
    "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5")).decode().rstrip("=")


def call(origin, path, *, cookie, method="GET", body=None, status=200):
    request = Request(origin + "/api/v2/" + path, method=method,
                      data=json.dumps(body).encode() if body is not None else None,
                      headers={"Origin": origin, "Content-Type": "application/json", "Cookie": cookie})
    with urlopen(request, timeout=15) as response:
        assert response.status == status, f"{method} {path}: {response.status}"
        data = response.read()
        return json.loads(data) if data else None


def requests(control, prefix):
    with urlopen(f"{control}/requests?prefix={prefix}", timeout=10) as response:
        return json.load(response)


def wait(control, prefix, count, seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if len(seen := requests(control, prefix)) >= count:
            return seen
        time.sleep(.2)
    raise AssertionError(f"{prefix}: {len(requests(control, prefix))} of {count} requests in {seconds} s")


def run():
    assert os.environ.get("WORDPERCH_RUST_SERVER"), "Set WORDPERCH_RUST_SERVER to the Rust server."
    with TemporaryDirectory(prefix="wordperch-notify-frozen-") as tmp:
        descriptor = Path(tmp) / "server.json"
        serve = subprocess.Popen([sys.executable, str(ROOT / "tests/integration/serve.py"), "--out", str(descriptor),
                                  "--server", "rust"], stdin=subprocess.PIPE, cwd=ROOT)
        try:
            deadline = time.monotonic() + 600
            while not descriptor.exists() or not descriptor.stat().st_size:
                assert serve.poll() is None and time.monotonic() < deadline, "the server didn't start"
                time.sleep(.2)
            frozen(json.loads(descriptor.read_text()))
        finally:
            serve.stdin.close()
            serve.wait(timeout=120)


def frozen(described):
    (server,) = described["servers"]
    origin, reader, control = server["origin"], described["reader_cookie"], described["receivers"]["control"]
    call(origin, "me/preferences", cookie=reader, method="PUT",
         body={"values": {"notify.admin": "every", "notify.whileReading": "alert", "notify.quiet": "off"}})
    auth = urlsafe_b64encode(b"frozen-test-auth").decode().rstrip("=")
    call(origin, "me/push/frozen-web", cookie=reader, method="PUT", status=204, body={
        "name": "Browser", "transport": "webpush", "endpoint": described["receivers"]["outside"] + "/push/frozen",
        "p256dh": P256DH, "auth": auth})
    call(origin, "me/push/frozen-ipad", cookie=reader, method="PUT", status=204, body={
        "name": "iPad", "transport": "relay", "endpoint": "ab" * 32, "form": "tablet"})
    call(origin, "me/automations", cookie=reader, method="POST", status=201, body={
        "target": "webhook", "label": "Frozen", "events": ["book.added"],
        "url": described["receivers"]["outside"] + "/hook/frozen"})
    database = Path(server["database"])
    with sqlite3.connect(database) as db:
        (principal,) = db.execute("SELECT principal_id FROM push_device WHERE device_id='frozen-web'").fetchone()
    child = kotlin_child(server["pid"])
    os.kill(child, signal.SIGSTOP)
    try:
        time.sleep(1.1)
        with sqlite3.connect(database) as db:
            db.execute("INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, created_at)"
                       " VALUES('frozen-reply', ?, 'reply', 'Your admin replied', 'While Kotlin slept.',"
                       " 'push-frozen', ?)", (principal, int(time.time())))
        wait(control, "/push/frozen", 1)
        wait(control, "/relay/", 1)
        # A few more rounds (one every two seconds) send nothing again.
        time.sleep(6)
        assert len(requests(control, "/push/frozen")) == 1, requests(control, "/push/frozen")
        assert len(requests(control, "/relay/")) == 1, requests(control, "/relay/")
        automation(database, control, principal, described["book"])
    finally:
        os.kill(child, signal.SIGCONT)
    print("With its Kotlin child stopped, the front door pushed the news once to the browser and once to the relay,"
          " and sent the reader's event once to their webhook.")


def automation(database, control, principal, book):
    """A queued event for the reader's webhook, as the library records one, sent once by the front door alone."""
    with sqlite3.connect(database) as db:
        db.execute("INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at)"
                   " VALUES('frozen-event', ?, 'book.added', 'frozen', ?, '{}', ?)", (principal, book, int(time.time())))
        db.execute("INSERT INTO automation_delivery(automation_id, event_id, state, next_at)"
                   " SELECT id, 'frozen-event', 'pending', 0 FROM automation WHERE label='Frozen'")
    (sent,) = wait(control, "/hook/frozen", 1)
    headers = {name.lower(): value for name, value in sent["headers"]}
    assert headers.get("x-wordperch-delivery") == "frozen-event", sent
    time.sleep(6)
    assert len(requests(control, "/hook/frozen")) == 1, requests(control, "/hook/frozen")


if __name__ == "__main__":
    run()
