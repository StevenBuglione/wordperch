#!/usr/bin/env python3
"""Antigravity's own live voice through WordPerch's terminal helper (#320). Developer-only, Linux x86-64 workstation.

It uses the private profile and the Bubblewrap sandbox of antigravity_explain_lab.py, and what the plugin's manifest
says, so it exercises what WordPerch would run. The passage and the tools are made up. No sound is kept.

    python3 -I tools/dev/antigravity_voice_lab.py --rehearse   # a pretend program and a tone. Offline, no account
    python3 -I tools/dev/antigravity_voice_lab.py --check      # the real program, signed out, no network
    python3 -I tools/dev/antigravity_voice_lab.py --talk       # THE OWNER ONLY: microphone, account and Google

The owner tries the voice in the app, which needs none of this. Here, sign in first with
antigravity_explain_lab.py --sign-in, and sign out with its --sign-out.
"""
import array
import base64
import contextlib
import http.server
import json
import math
import os
from pathlib import Path
import socketserver
import subprocess
import sys
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).
from antigravity_explain_lab import Lab, Stop, need, private_profile, redact  # noqa: E402

MANIFEST = HERE.parents[1] / "plugins/contract-fixtures/wordperch-antigravity.json"
PORT = 7333
TOKEN = "synthetic-lab-token"
RATE = 24000
PIECE = RATE // 50 * 2  # 20 ms of 16-bit mono
PASSAGE = "Mara left the old iron key with Jory by the river. She said the lantern would be lit when it was safe."
RULES = ("You are talking aloud with a reader about the passage on their screen. Before answering about it, call "
         "read_passage. When asked for a picture, call show_picture. Keep each answer to two short sentences.\n")
TOOLS = [
    {"name": "read_passage", "description": "The passage on the reader's screen.",
     "inputSchema": {"type": "object", "properties": {}}, "annotations": {"readOnlyHint": True}},
    {"name": "show_picture", "description": "Shows the reader a picture of what the text describes.",
     "inputSchema": {"type": "object", "properties": {"subject": {"type": "string"}}, "required": ["subject"]}},
]


def merged(base, extra):
    if not (isinstance(base, dict) and isinstance(extra, dict)):
        return extra
    return {k: merged(base[k], extra[k]) if k in base and k in extra else extra.get(k, base.get(k))
            for k in {**base, **extra}}


class Tools:
    """Pretend WordPerch tools on a Unix socket. Records which methods and tools were used."""

    def __init__(self, path, clock):
        self.methods, self.used = [], []
        lab = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *_):
                pass

            def address_string(self):
                return "sandbox"

            def reply(self, status, body=None):
                raw = json.dumps(body).encode() if body is not None else b""
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

            def do_GET(self):
                self.reply(405)

            def do_DELETE(self):
                self.reply(200)

            def do_POST(self):
                size = int(self.headers.get("Content-Length") or 0)
                raw = self.rfile.read(min(size, 1 << 20))
                if self.headers.get("Authorization") != "Bearer " + TOKEN:
                    return self.reply(401)
                try:
                    message = json.loads(raw)
                except ValueError:
                    return self.reply(400)
                method = message.get("method", "")
                lab.methods.append(method)
                if "id" not in message:
                    return self.reply(202)
                self.reply(200, {"jsonrpc": "2.0", "id": message["id"], **lab.answer(method, message, clock)})

        class Server(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
            daemon_threads = True

        self.server = Server(str(path), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def answer(self, method, message, clock):
        params = message.get("params") or {}
        if method == "initialize":
            return {"result": {"protocolVersion": params.get("protocolVersion", "2025-06-18"),
                               "capabilities": {"tools": {}}, "serverInfo": {"name": "wordperch", "version": "lab"}}}
        if method == "tools/list":
            return {"result": {"tools": TOOLS}}
        if method == "ping":
            return {"result": {}}
        if method != "tools/call":
            return {"error": {"code": -32601, "message": "unknown method"}}
        name, arguments = params.get("name"), params.get("arguments") or {}
        self.used.append(name)
        clock(f"tool {name} {json.dumps(arguments)[:200]}")
        if name == "show_picture":
            clock(f"PICTURE SHOWN: {str(arguments.get('subject'))[:120]}")
        text = PASSAGE if name == "read_passage" else "Shown."
        known = name in [tool["name"] for tool in TOOLS]
        return {"result": {"content": [{"type": "text", "text": text}], "isError": not known}}

    def close(self):
        self.server.shutdown()
        self.server.server_close()


class Clock:
    def __init__(self):
        self.start = time.monotonic()
        self.lock = threading.Lock()

    def __call__(self, text):
        with self.lock:
            print(f"{time.monotonic() - self.start:7.2f}  {redact(text)}", flush=True)


def settings(profile, harness):
    """The files the plugin's manifest asks for, with the lab's address and token."""
    files = merged(harness["supply"]["files"], harness["terminal"]["files"])
    for name, value in files.items():
        text = json.dumps(value, indent=2)
        text = text.replace("$toolsUrl", f"http://127.0.0.1:{PORT}/mcp").replace("$toolsToken", TOKEN)
        write(profile / name, text)
    write(profile / harness["terminal"]["rules"], RULES)


def write(path, text):
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    need(not path.is_symlink(), f"{path.name} is a link")
    if path.is_dir():
        path.rename(path.with_name(f"{path.name}.kept-{time.time_ns()}"))
    path.write_text(text)
    path.chmod(0o600)


def rest(profile, harness):
    """Leaves no address, token or rules behind."""
    write(profile / ".gemini/config/mcp_config.json", "{}")
    write(profile / harness["terminal"]["rules"], "")


def build(lab):
    folder = HERE / "opencode"
    for name in ("terminal", "talkerstub"):
        subprocess.run(["go", "build", "-o", lab.root / name, "./" + name], cwd=folder, check=True, timeout=180,
                       env={**os.environ, "CGO_ENABLED": "0", "GOTOOLCHAIN": "local", "GOFLAGS": "-buildvcs=false"})


class Conversation:
    """One run of the helper. `source` yields 24 kHz pieces, `sink` takes them."""

    def __init__(self, lab, profile, harness, clock, answer=None, pretend=None):
        self.clock, self.lab = clock, lab
        about = {k: v for k, v in harness["terminal"].items() if k not in ("environment", "files", "rules")}
        # What the server adds, in crates/providers/src/harness/starting.rs.
        about["keys"] = {**about["keys"], "stop": "\x1b"}
        about["transcripts"] = {"told": "/.gemini/antigravity/", "written": "/.gemini/antigravity-cli/"}
        about["guard"] = {"calls": "/tool_calls"}
        if pretend is None:
            about["guard"] |= {"log": ".gemini/antigravity-cli/cli.log",
                               "loaded": "loaded 1 named hooks from 1 hooks.json file(s)"}
        program = [lab.binary, *harness["conversation"]["arguments"]]
        extra = ["--ro-bind", str(lab.root / "terminal"), "/bin/terminal",
                 "--setenv", "WORDPERCH_LAB_TOOLS", str(PORT), "--setenv", "LANG", "C.UTF-8",
                 "--setenv", "TERM", "xterm-256color"]
        for name, value in harness["terminal"].get("environment", {}).items():
            extra += ["--setenv", name, value]
        about["answer"] = answer
        if pretend is not None:
            about["version"] = "9.9.9"
            program = ["/bin/talkerstub"]
            extra += ["--ro-bind", str(lab.root / "talkerstub"), "/bin/talkerstub",
                      "--setenv", "TALKER_MODE", pretend, "--setenv", "TALKER_STATUS", about["status"]["command"],
                      "--setenv", "TALKER_TRANSCRIPT", "/lab/brain/transcript.jsonl"]
        whole = lab.command(profile)
        at = whole.index("/bin/relay", len(whole) - 5)
        command = [*whole[:at], *extra, *whole[at:at + 3], "/bin/terminal", json.dumps(about), *program]
        self.proc = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=lab.stderr)
        self.lock = threading.Lock()
        self.voice, self.over = threading.Event(), threading.Event()
        self.states, self.pieces, self.words, self.why = [], 0, 0, None
        self.passed = []
        self.play = lambda pcm: None
        threading.Thread(target=self.read, daemon=True).start()

    def order(self, **what):
        with self.lock, contextlib.suppress(OSError, ValueError):
            self.proc.stdin.write(json.dumps(what).encode() + b"\n")
            self.proc.stdin.flush()

    def read(self):
        for line in self.proc.stdout:
            event = json.loads(line)
            kind = event["event"]
            if kind == "sound":
                pcm = base64.b64decode(event["pcm"])
                if not self.pieces:
                    self.clock("first sound of an answer")
                self.pieces += 1
                self.play(pcm)
                continue
            if kind == "transcript":
                self.words += 1
            if kind == "state":
                if event.get("state") == "idle" and "idle" not in self.states:
                    self.order(do="press", key="start")
                self.states.append(event.get("state"))
            if kind == "failed":
                self.why = " at ".join(filter(None, [event.get("why"), event.get("line")]))
            if kind in ("page", "answered"):
                self.passed.append(event.get("line"))
            self.clock(json.dumps({k: v for k, v in event.items() if v not in (None, "", False)})[:600])
            if kind == "failed":
                self.over.set()
            if kind == "speaking" and not event.get("on"):
                self.pieces = 0
            if kind == "voice":
                (self.voice if event["on"] else self.over).set()
        self.over.set()

    def starts(self, patience):
        """Waits for the voice and says what it waits for. The helper itself ends a start at an unknown screen."""
        said, until = None, time.monotonic() + patience
        while not self.voice.is_set():
            need(not self.over.is_set(), "voice did not start: " + (self.why or "the program ended"))
            state, page = (self.states or ["nothing yet"])[-1], (self.passed or ["none"])[-1]
            waiting = f"waiting for the voice. The program says: {state}. Last page answered: {page}"
            need(time.monotonic() < until, "voice did not start in time, " + waiting)
            if waiting != said:
                self.clock(waiting)
                said = waiting
            time.sleep(.2)

    def close(self):
        with self.lock, contextlib.suppress(OSError):
            self.proc.stdin.close()
        try:
            self.proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()


@contextlib.contextmanager
def laboratory(offline):
    clock = Clock()
    harness = json.loads(MANIFEST.read_text())["harness"]
    with Lab() as lab:
        if offline:
            lab.proxy.close()
            (lab.root / "net/proxy.sock").unlink()
        build(lab)
        tools = Tools(lab.root / "net/tools.sock", clock)
        try:
            yield lab, harness, tools, clock
        finally:
            tools.close()


def step_rehearse():
    """A pretend program asks Google's first questions, then answers a tone with the same tone."""
    with laboratory(True) as (lab, harness, _tools, clock), tempfile.TemporaryDirectory(dir=lab.root) as scratch:
        settings(Path(scratch), harness)
        lost = Conversation(lab, Path(scratch), harness, clock, answer=False, pretend="first-run:another")
        need(lost.over.wait(30) and lost.why.startswith("unknown_page"), "an unknown screen did not end the start")
        lost.close()
        talk = Conversation(lab, Path(scratch), harness, clock, answer=False, pretend="first-run:")
        heard = []
        talk.play = heard.append
        try:
            talk.starts(30)
            need(talk.passed == ["colors", "terms"], "the first pages were not answered")
            samples = [int(12000 * math.sin(2 * math.pi * 440 * n / RATE)) for n in range(RATE * 3 // 5)]
            sound = array.array("h", samples).tobytes() + bytes(RATE * 2)
            for at in range(0, len(sound), PIECE):
                talk.order(do="sound", pcm=base64.b64encode(sound[at:at + PIECE]).decode())
                time.sleep(.02)
            time.sleep(1.5)
        finally:
            talk.close()
        need(sum(map(len, heard)) > RATE // 2, "no answer came back")
        need(talk.words >= 2, "the words of the question and the answer are missing")
        print("Rehearsal passed: the tone went in, the answer and both transcripts came back.")


def step_check():
    """The real program without an account: it reports its version and state and connects to the tools."""
    with laboratory(True) as (lab, harness, tools, clock), tempfile.TemporaryDirectory(dir=lab.root) as scratch:
        settings(Path(scratch), harness)
        talk = Conversation(lab, Path(scratch), harness, clock)
        try:
            time.sleep(6)
        finally:
            talk.close()
        need("authenticating" in talk.states, "the program did not report its state")
        need({"initialize", "tools/list"} <= set(tools.methods), "the program did not load WordPerch's tools")
        print("Check passed: state reported, tools listed in the interactive program, nothing was typed.")


def harness_question():
    """The owner's own answer to Google's question. Nothing is assumed: only yes allows it."""
    question = json.loads(MANIFEST.read_text())["harness"]["supply"]["question"]
    print("\n" + "\n".join(question["points"]))
    for link in question["links"]:
        print(f"  {link['label']}: {link['address']}")
    choice = question["choice"]
    print(f"{choice['label']}: {choice['about']} {choice['reach']}")
    return input("Type yes to allow that, or press Enter to leave it off: ").strip().lower() == "yes"


def step_talk():
    """The owner's own account, microphone and speaker."""
    for player in ("pw-record", "pw-cat"):
        need(Path("/run/current-system/sw/bin", player).exists(), f"{player} is missing")
    print("This uses your own Antigravity account and allowance, and sends your voice to Google.")
    print("WordPerch starts voice by typing a command. Google's terms don't mention that way.")
    need(input("Type TALK to start: ").strip() == "TALK", "nothing was started")
    choice = harness_question()
    profile = private_profile()
    form = ["--rate", str(RATE), "--channels", "1", "--format", "s16", "-"]
    with laboratory(False) as (lab, harness, tools, clock):
        settings(profile, harness)
        talk = Conversation(lab, profile, harness, clock, answer=choice)
        speaker = listener = None
        stopped = None
        try:
            talk.starts(60)
            speaker = subprocess.Popen(["pw-cat", "--playback", *form], stdin=subprocess.PIPE)

            def play(pcm):
                with contextlib.suppress(OSError):
                    speaker.stdin.write(pcm)
                    speaker.stdin.flush()
            talk.play = play
            listener = subprocess.Popen(["pw-record", *form], stdout=subprocess.PIPE)

            def listen():
                while piece := listener.stdout.read(PIECE):
                    talk.order(do="sound", pcm=base64.b64encode(piece).decode())
            threading.Thread(target=listen, daemon=True).start()
            print("\nTalk now. Ask: who has the key? Then: show me a picture of the river.")
            print("Press Enter to interrupt an answer. Type q and Enter to finish.\n", flush=True)
            while not talk.over.is_set() and input().strip() != "q":
                talk.order(do="hush")
        except (Stop, KeyboardInterrupt, EOFError) as stop:
            stopped = str(stop) or "you stopped it"
        finally:
            for sound in (listener, speaker):
                if sound:
                    sound.terminate()
            talk.close()
            rest(profile, harness)
            private_profile()
        print("\nResults")
        print("  first pages answered:          ", ", ".join(talk.passed) or "none were shown")
        print("  tools listed while interactive:", "tools/list" in tools.methods)
        print("  passage read while talking:    ", "read_passage" in tools.used)
        print("  picture shown while talking:   ", "show_picture" in tools.used)
        print("  transcript lines:              ", talk.words)
        print("  ended because:                 ", stopped or talk.why or "you finished")
        lab.proxy.report()
        lab.errors()


STEPS = {"--rehearse": step_rehearse, "--check": step_check, "--talk": step_talk}

if __name__ == "__main__":
    lab_state.start()
    try:
        need(len(sys.argv) == 2 and sys.argv[1] in STEPS, "choose one of " + ", ".join(STEPS))
        STEPS[sys.argv[1]]()
    except (Stop, KeyboardInterrupt) as stop:
        sys.exit(f"Antigravity voice lab stopped: {stop or 'by you'}. Nothing was retried.")
