"""The front door runs Intelligence on its own (#268, S9): its Kotlin child runs no model or agent, and with that child
stopped (SIGSTOP) a conversation is answered, the AI task stream carries the answer, and Stop and the owner's agent
runtime answer at once.

    WORDPERCH_RUST_SERVER=target/debug/wordperch nix shell nixpkgs#jdk17 -c python3 tests/integration/intelligence_frozen.py

It starts one front door with tests/integration/serve.py (the synthetic install, WORDPERCH_RUST_INTELLIGENCE unset, so
on by default) and checks the Kotlin child's environment: `intelligence-runs`, `ai-sweep` and `device-code` in
WORDPERCH_KOTLIN_OFF, and WORDPERCH_FRONT_DOOR_URL set. It then stops the child, opens the reader's task stream, makes
a conversation and sends it a question that the book's own table answers (no reader has an AI account, so no model
runs and no provider is contacted), waits for the answer on the stream, stops the conversation, asks to stop its
operation (no task ran) and reads the owner's agent runtime. Each request must be answered within a few seconds: one passed to the stopped child never would be.
No container engine is used: the servers look only at fixed rootful places, where none may run agents.
"""
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.error import HTTPError
from urllib.request import Request, urlopen
import json
import os
import signal
import subprocess
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from database_backup import kotlin_child  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
THREADS = "me/ai/threads"
OPERATION = "5eedf000-0000-4000-8000-000000000001"


def call(origin, path, *, cookie, method="GET", body=None, status=200, timeout=5):
    request = Request(origin + "/api/v2/" + path, method=method,
                      data=json.dumps(body).encode() if body is not None else None,
                      headers={"Origin": origin, "Content-Type": "application/json", "Cookie": cookie})
    with urlopen(request, timeout=timeout) as response:
        assert response.status == status, f"{method} {path}: {response.status}"
        data = response.read()
        return json.loads(data) if data else None


def run():
    assert os.environ.get("WORDPERCH_RUST_SERVER"), "Set WORDPERCH_RUST_SERVER to the Rust server."
    assert "WORDPERCH_RUST_INTELLIGENCE" not in os.environ, "This checks the default: leave WORDPERCH_RUST_INTELLIGENCE unset."
    with TemporaryDirectory(prefix="wordperch-intelligence-frozen-") as tmp:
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


class Stream(threading.Thread):
    """The reader's AI task stream, line by line, until the server ends it or the test does."""

    def __init__(self, origin, cookie):
        super().__init__(daemon=True)
        request = Request(origin + "/api/v2/me/ai/tasks/events",
                          headers={"Cookie": cookie, "Accept": "application/x-ndjson"})
        self.response = urlopen(request, timeout=30)
        self.lines = []

    def run(self):
        try:
            for line in self.response:
                self.lines.append(json.loads(line))
        except (OSError, ValueError, AttributeError):
            pass  # the test closed it

    def wait_for(self, test, seconds=10):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if any(test(line) for line in list(self.lines)):
                return
            time.sleep(.1)
        raise AssertionError(f"the stream never carried it: {self.lines}")


def frozen(described):
    (server,) = described["servers"]
    origin, reader, owner = server["origin"], described["reader_cookie"], described["owner_cookie"]
    child = kotlin_child(server["pid"])
    env = child_environment(child)
    off = set(env.get("WORDPERCH_KOTLIN_OFF", "").split(","))
    assert {"intelligence-runs", "ai-sweep", "device-code"} <= off, off
    assert env.get("WORDPERCH_FRONT_DOOR_URL", "").startswith("http://127.0.0.1:"), "no WORDPERCH_FRONT_DOOR_URL"
    os.kill(child, signal.SIGSTOP)
    try:
        answered(origin, reader, owner, described["book"])
    finally:
        os.kill(child, signal.SIGCONT)
    print("The Kotlin child runs no Intelligence; with it stopped, the front door answered a conversation, streamed"
          " the answer, stopped the conversation and showed the owner its agent runtime.")


def answered(origin, reader, owner, book):
    stream = Stream(origin, reader)
    stream.start()
    stream.wait_for(lambda line: line["type"] == "snapshot")
    thread = call(origin, THREADS, cookie=reader, method="POST", body={"mode": "ask", "book": book})
    path = f"{THREADS}/{thread['id']}"
    call(origin, path + "/messages", cookie=reader, method="POST", body={
        "text": "Show me a table of the characters", "operationId": OPERATION,
        "choice": {"account": "account:openrouter"}})
    deadline = time.monotonic() + 15
    while len(call(origin, path, cookie=reader)["messages"]) < 2:
        assert time.monotonic() < deadline, "the conversation was never answered"
        time.sleep(.1)
    # The answer is written in the background under the message's operation, and the stream carries each change.
    stream.wait_for(lambda line: line["type"] == "thread" and line["thread"].get("liveTask") == OPERATION)
    stream.wait_for(lambda line: line["type"] == "message" and line["message"]["thread"] == thread["id"]
                    and line["message"]["role"] == "assistant")
    assert call(origin, path + "/stop", cookie=reader, method="POST")["id"] == thread["id"]
    # The book's own table needed no model, so no task ran: Stop says so at once.
    try:
        call(origin, f"me/ai/tasks/{OPERATION}/cancel", cookie=reader, method="POST")
        raise AssertionError("a task ran for the book's own table")
    except HTTPError as refused:
        assert refused.code == 404 and json.load(refused)["code"] == "ai_task_not_found", refused.code
    runtime = call(origin, "admin/agent-runtime", cookie=owner)
    assert "engine" in runtime and "harnesses" in runtime, runtime
    stream.response.close()


if __name__ == "__main__":
    run()
