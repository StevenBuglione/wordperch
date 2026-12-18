"""The front door runs plugins on its own (#269, M9 slice 10): its Kotlin child runs no plugin and no automation round,
and with that child stopped (SIGSTOP) Admin's plugins, a plugin's endpoint and view, and a hook delivery all answer.

    WORDPERCH_RUST_SERVER=target/debug/wordperch nix shell nixpkgs#jdk17 -c python3 tests/integration/plugins_frozen.py

It starts one front door with tests/integration/serve.py (the synthetic install, WORDPERCH_RUST_PLUGINS unset, so on
by default) and checks the Kotlin child's environment: `plugins`, `automations` and `automation-sends` in
WORDPERCH_KOTLIN_OFF. It prepares the book while the child runs (for a chapter to highlight), then stops the child and,
as the owner, installs and approves the committed WebAssembly test plugins greeter-v1 and hook-recorder
(plugins/fixtures) and lists them. As the reader it calls greeter's endpoint and reads its Home view, adds an
automation for the recorder's hook, tests it, and makes a highlight, which the front door's round delivers to the
hook. Each request must be answered within a few seconds: one passed to the stopped child never would be. Nothing
leaves the machine: the fixtures need no network.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.request import Request, urlopen
import json
import os
import signal
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from database_backup import kotlin_child  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
ADMIN = "admin/plugins"
GREETER, HOOKS = "fixture.greeter", "fixture.hooks"


def call(origin, path, *, cookie, method="GET", body=None, raw=None, status=200, timeout=5):
    data, kind = (raw, "application/wasm") if raw is not None else (
        json.dumps(body).encode() if body is not None else None, "application/json")
    request = Request(origin + "/api/v2/" + path, method=method, data=data,
                      headers={"Origin": origin, "Content-Type": kind, "Cookie": cookie})
    with urlopen(request, timeout=timeout) as response:
        assert response.status == status, f"{method} {path}: {response.status}"
        answer = response.read()
        return json.loads(answer) if answer else None


def run():
    assert os.environ.get("WORDPERCH_RUST_SERVER"), "Set WORDPERCH_RUST_SERVER to the Rust server."
    assert "WORDPERCH_RUST_PLUGINS" not in os.environ, "This checks the default: leave WORDPERCH_RUST_PLUGINS unset."
    with TemporaryDirectory(prefix="wordperch-plugins-frozen-") as tmp:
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


def child_environment(pid):
    """The Kotlin child's environment, which its parent (this user's) may read."""
    pairs = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
    return dict(p.decode().split("=", 1) for p in pairs if b"=" in p)


def chapter(origin, reader, book):
    """The first chapter of the prepared book, read while the Kotlin child still runs."""
    edition = call(origin, f"books/{book}/prepare", cookie=reader, method="POST", timeout=60)["editionId"]
    return call(origin, f"editions/{edition}/manifest", cookie=reader, timeout=60)["blocks"][0]["href"]


def frozen(described):
    (server,) = described["servers"]
    assert server["plugins"] == "wasm", "the front door doesn't run plugins"
    origin, reader, owner, book = (server["origin"], described["reader_cookie"], described["owner_cookie"],
                                   described["book"])
    child = kotlin_child(server["pid"])
    off = set(child_environment(child).get("WORDPERCH_KOTLIN_OFF", "").split(","))
    assert {"plugins", "automations", "automation-sends"} <= off, off
    href = chapter(origin, reader, book)
    os.kill(child, signal.SIGSTOP)
    try:
        installed(origin, owner, described["plugin_fixtures"])
        served(origin, reader)
        delivered(origin, reader, book, href)
    finally:
        os.kill(child, signal.SIGCONT)
    print("The Kotlin child runs no plugin; with it stopped, the front door installed and listed plugins, answered an"
          " endpoint and a view, and delivered a highlight to a plugin's hook.")


def installed(origin, owner, fixtures):
    for name, plugin, grants in (("greeter-v1", GREETER, ["storage"]),
                                 ("hook-recorder", HOOKS, ["events:book.finished", "events:highlight.created",
                                                           "storage"])):
        package = Path(fixtures[name]["wasm"]).read_bytes()
        uploaded = call(origin, ADMIN, cookie=owner, method="POST", raw=package, status=201)
        assert uploaded["status"] == "AWAITING_APPROVAL", uploaded
        approved = call(origin, f"{ADMIN}/{plugin}/approve", cookie=owner, method="POST", body={"permissions": grants})
        assert approved["status"] == "ACTIVE", approved
    listed = {p["id"]: p["status"] for p in call(origin, ADMIN, cookie=owner)["plugins"]}
    assert listed == {GREETER: "ACTIVE", HOOKS: "ACTIVE"}, listed


def served(origin, reader):
    hello = call(origin, f"plugins/{GREETER}/api/hello/Ada", cookie=reader)
    assert hello, "greeter's endpoint answered nothing"
    views = call(origin, "plugin-views?slot=home", cookie=reader)["views"]
    assert [v["view"] for v in views] == ["greeting"], views


def delivered(origin, reader, book, href):
    targets = call(origin, "me/automations", cookie=reader)
    assert HOOKS in json.dumps(targets), "the recorder's hook isn't offered"
    made = call(origin, "me/automations", cookie=reader, method="POST", status=201, body={
        "target": "hook", "label": "Recorder", "events": ["highlight.created"], "plugin": HOOKS, "hook": "recorder"})
    automation = "me/automations/" + made["automation"]["id"]
    tested = call(origin, automation + "/test", cookie=reader, method="POST", body={})
    assert tested["state"] == "delivered", tested
    call(origin, f"books/{book}/notes", cookie=reader, method="POST", status=201,
         body={"href": href, "start": 0, "end": 4, "quote": "Mara left", "body": ""})
    deadline = time.monotonic() + 60
    while not any(d["state"] == "delivered" for d in call(origin, automation + "/deliveries", cookie=reader)["deliveries"]):
        assert time.monotonic() < deadline, "the round never delivered the highlight to the hook"
        time.sleep(.5)


if __name__ == "__main__":
    run()
