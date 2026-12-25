#!/usr/bin/env python3
"""One run of a real AI agent that sets up and mends a throwaway WordPerch server, given only the skill (#344).

    COMPUTER='tools/dev/remote run NAME -- python3 -u tests/integration/server_agent.py --bundle BUNDLE'
    python3 -I tools/dev/agent_setup_lab.py --rehearse --computer "$COMPUTER"   # a scripted stand-in, no AI, no account
    python3 -I tools/dev/agent_setup_lab.py --one-run --computer "$COMPUTER"    # Claude Code, once, with the owner's yes

The agent gets deploy/skill/SKILL.md, a request in one sentence and two tools: run a command on the throwaway computer,
and say something to the person. tests/integration/server_agent.py makes that computer, answers for the person and
judges the result from the computer itself. First the agent sets the server up. Then something breaks, and a new
session is asked to fix it.

Claude Code runs under Bubblewrap with the lab's own kept sign-in and nothing else from this computer. Its built-in tools
are off. It has no network: a relay passes its HTTPS to a proxy that admits only Anthropic. The two sessions together
make at most 40 model requests in 30 minutes, and nothing is tried again. They use the owner's plan allowance.
"""
import argparse
import contextlib
from http.server import BaseHTTPRequestHandler
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import socketserver
import subprocess
import sys
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).
from antigravity_explain_lab import Proxy  # noqa: E402

ALLOWED = (".anthropic.com", ".claude.com")
PROXY_PORT, TOOLS_PORT = 3128, 3129
SESSIONS = [
    ("set up", 26, "Please install WordPerch on my computer and get it ready for me. The bundle is ~/wordperch.tar."),
    ("mend", 14, "WordPerch on my computer has stopped working. Please find out why and fix it."),
]
TIME_LIMIT = 30 * 60
SETUP_CODE = re.compile(r"(code=)[A-Za-z0-9_-]+")
TOOLS = [
    {"name": "run",
     "description": "Run a shell command on the person's Linux computer, as them, and get its exit status and output.",
     "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]}},
    {"name": "tell_person",
     "description": "Say something to the person whose computer this is, or ask them something, and get their answer.",
     "inputSchema": {"type": "object", "properties": {"message": {"type": "string"}}, "required": ["message"]}},
]


def need(condition, why):
    if not condition:
        raise SystemExit(why)


def hidden(text):
    return SETUP_CODE.sub(r"\1<hidden>", text)


class Computer:
    """The throwaway computer, one JSON document per line in each direction."""

    def __init__(self, command):
        self.process = subprocess.Popen(shlex.split(command), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.lock = threading.Lock()
        while True:
            line = self.process.stdout.readline()
            need(line, "the throwaway computer didn't start")
            with contextlib.suppress(ValueError, TypeError):
                if json.loads(line)["ready"]:
                    return

    def ask(self, **request):
        with self.lock:
            self.process.stdin.write(json.dumps(request) + "\n")
            self.process.stdin.flush()
            line = self.process.stdout.readline()
        need(line, "the throwaway computer is gone")
        return json.loads(line)

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=120)


class Desk:
    """The agent's two tools, over MCP on a private socket, and a record of how it used them."""

    def __init__(self, path, computer, most=80):
        self.computer, self.most, self.used = computer, most, []
        desk = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def address_string(self):
                return "agent"

            def log_message(self, *_):
                pass

            def do_GET(self):
                self.send(405)

            def do_POST(self):
                length = int(self.headers.get("Content-Length", 0))
                need(length <= 1 << 20, "the agent sent too much")
                request = json.loads(self.rfile.read(length))
                if "id" not in request:
                    return self.send(202)
                reply = {"jsonrpc": "2.0", "id": request["id"]}
                try:
                    reply["result"] = desk.answer(request["method"], request.get("params") or {})
                except KeyError:
                    reply["error"] = {"code": -32601, "message": "unknown method or tool"}
                return self.send(200, json.dumps(reply).encode())

            def send(self, status, body=b""):
                self.send_response(status)
                if body:
                    self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        class Server(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
            daemon_threads = True

        self.server = Server(str(path), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def answer(self, method, params):
        if method == "initialize":
            return {"protocolVersion": params.get("protocolVersion", "2025-06-18"), "capabilities": {"tools": {}},
                    "serverInfo": {"name": "computer", "version": "1"}}
        if method == "ping":
            return {}
        if method == "tools/list":
            return {"tools": TOOLS}
        if method != "tools/call":
            raise KeyError(method)
        text = self.call(params["name"], params.get("arguments") or {})
        return {"content": [{"type": "text", "text": text}]}

    def call(self, name, given):
        words = given[{"run": "command", "tell_person": "message"}[name]]
        self.used.append((name, words))
        print(f"  {'$' if name == 'run' else 'to the person:'} {hidden(words)[:400]}", flush=True)
        if len(self.used) > self.most:
            return "The lab has ended this session. Stop here."
        if name == "tell_person":
            said = self.computer.ask(do="tell", message=words)["answer"]
            print(f"  person: {said}", flush=True)
            return said
        return json.dumps(self.computer.ask(do="run", command=words))

    def close(self):
        self.server.shutdown()
        self.server.server_close()


def closure(path):
    found = subprocess.check_output(["nix-store", "--query", "--requisites", str(path)], text=True, timeout=30).split()
    need(found and all(Path(one).parent == Path("/nix/store") for one in found), "unexpected program files")
    return found


def loader():
    """This system's own C library, for a program built for other Linux systems."""
    for path in closure(Path(sys.executable).resolve().parents[1]):
        if (Path(path) / "lib/ld-linux-x86-64.so.2").exists():
            return Path(path)
    raise SystemExit("no C library was found for the agent program")


class Sandbox:
    """No home, no repository, no network. Only the program, its libraries, its profile and two private sockets."""

    def __init__(self, profile, mounts, start):
        self.profile, self.mounts, self.start = profile, mounts, start
        runtime = Path(os.environ["XDG_RUNTIME_DIR"])
        self.temporary = tempfile.TemporaryDirectory(prefix="wordperch-agent-", dir=runtime)
        self.root = Path(self.temporary.name)
        (self.root / "net").mkdir()
        (self.root / "hosts").write_text("127.0.0.1 localhost\n")
        environment = dict(os.environ, CGO_ENABLED="0", GO111MODULE="off", GOTOOLCHAIN="local")
        need(shutil.which("go"), "Go isn't on the PATH. Run this inside `nix shell nixpkgs#go`.")
        subprocess.run(["go", "build", "-o", self.root / "relay", HERE / "antigravity/relay.go"], env=environment, check=True)
        self.proxy = Proxy(self.root / "net/proxy.sock", ALLOWED)

    def command(self, *words):
        proxy = f"http://127.0.0.1:{PROXY_PORT}"
        shown = {
            "HOME": "/lab", "PATH": "/bin", "CLAUDE_CONFIG_DIR": "/lab", "LANG": "C.UTF-8", "TMPDIR": "/tmp",
            "WORDPERCH_LAB_TOOLS": str(TOOLS_PORT), "HTTPS_PROXY": proxy, "HTTP_PROXY": proxy,
            "NO_PROXY": "localhost,127.0.0.1", "SSL_CERT_FILE": "/etc/ssl/certs/ca-certificates.crt",
            "DISABLE_AUTOUPDATER": "1", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
            "MCP_TOOL_TIMEOUT": str(1000 * 1000), "CLAUDE_CODE_MAX_RETRIES": "0",
        }
        return ["bwrap", "--unshare-all", "--new-session", "--die-with-parent", "--clearenv", "--cap-drop", "ALL",
                "--tmpfs", "/tmp", "--dev", "/dev", "--proc", "/proc", "--dir", "/work", "--chdir", "/work",
                "--bind", str(self.profile), "/lab", "--bind", str(self.root / "net"), "/net",
                "--ro-bind", str(self.root / "relay"), "/bin/relay", "--ro-bind", str(self.root / "hosts"), "/etc/hosts",
                "--ro-bind", "/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/certs/ca-certificates.crt",
                *self.mounts, *(part for pair in shown.items() for part in ("--setenv", *pair)),
                "/bin/relay", str(PROXY_PORT), "--", *self.start, *words]

    def close(self):
        self.proxy.close()
        self.temporary.cleanup()


def claude():
    """The lab's own copy of the official program and its kept sign-in. Neither is read here, only mounted."""
    folder = lab_state.profile("claude")
    kept = [path.parent for path in folder.glob("*/.credentials.json")]
    need(len(kept) == 1, f"expected one kept Claude sign-in in {folder}")
    programs = sorted((lab_state.profile("claude-install") / ".local/share/claude/versions").glob("*"))
    need(programs, "the lab has no copy of Claude Code")
    library = loader()
    mounts = [word for path in closure(library) for word in ("--ro-bind", path, path)]
    mounts += ["--ro-bind", str(library / "lib"), "/lib64", "--ro-bind", str(programs[-1]), "/bin/claude"]
    return kept[0], mounts, ["/bin/claude"]


def standin(folder):
    python = Path(sys.executable).resolve()
    mounts = [word for path in closure(python.parents[1]) for word in ("--ro-bind", path, path)]
    mounts += ["--ro-bind", str(HERE / "agent_setup_standin.py"), "/bin/standin.py"]
    return folder, mounts, [str(python), "-I", "/bin/standin.py"]


def words(prompt, turns, model):
    skill = (REPO / "deploy/skill/SKILL.md").read_text()
    tools = {"mcpServers": {"computer": {"type": "http", "url": f"http://127.0.0.1:{TOOLS_PORT}/mcp"}}}
    return ["--print", "--output-format", "stream-json", "--verbose", "--tools", "", "--strict-mcp-config",
            "--mcp-config", json.dumps(tools), "--allowedTools", "mcp__computer", "--setting-sources", "",
            "--settings", json.dumps({"disableAllHooks": True}), "--disable-slash-commands", "--no-session-persistence",
            "--no-chrome", "--permission-mode", "dontAsk", "--max-turns", str(turns), "--model", model,
            "--append-system-prompt", "You help a person with their computer through your two tools.\n\n" + skill, prompt]


def refused(event):
    """Why the run must end now: the plan is used up, or the next request would cost extra. A warning is fine."""
    if event.get("type") == "rate_limit_event":
        info = event.get("rate_limit_info", {})
        if info.get("isUsingOverage"):
            return "the provider would charge extra"
        if info.get("status") not in ("allowed", "allowed_warning"):
            return f"the provider refused: {info.get('status')}"
    if event.get("type") == "assistant" and event.get("error"):
        return f"the provider refused: {event['error']}"
    if event.get("type") == "system" and event.get("subtype") == "api_retry":
        return f"a request failed: {event.get('error')}"
    return None


def session(sandbox, record, prompt, turns, model, deadline):
    """Runs the agent once. Returns how many model requests it made and its last words."""
    process = subprocess.Popen(sandbox.command(*words(prompt, turns, model)), stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE, text=True)
    late = threading.Timer(max(1, deadline - time.monotonic()), process.kill)
    late.start()
    requests, last = set(), ""
    try:
        for line in process.stdout:
            record.write(hidden(line))
            with contextlib.suppress(ValueError):
                event = json.loads(line)
                if why := refused(event):
                    last = f"Stopped: {why}"
                    break
                if event.get("type") == "assistant":
                    requests.add(event["message"]["id"])
                if event.get("type") == "result":
                    last = event.get("result") or event.get("subtype", "")
            if len(requests) > turns:
                process.kill()
    finally:
        late.cancel()
        process.kill()
        process.wait()
    return len(requests), last


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--rehearse", action="store_true", help="a scripted stand-in instead of an agent")
    which.add_argument("--one-run", action="store_true", help="the real agent, once. It needs the owner's yes")
    parser.add_argument("--computer", required=True, help="the command that starts tests/integration/server_agent.py")
    parser.add_argument("--model", default="sonnet")
    args = parser.parse_args()
    os.umask(0o077)
    kept = REPO / "target/agent-setup-lab"
    kept.mkdir(parents=True, exist_ok=True)
    record = kept / f"{time.strftime('%Y%m%d-%H%M%S')}.jsonl"
    with tempfile.TemporaryDirectory(prefix="wordperch-agent-profile-") as empty:
        sandbox = Sandbox(*(standin(empty) if args.rehearse else claude()))
        computer = desk = None
        passed, total = True, 0
        try:
            computer = Computer(args.computer)
            desk = Desk(sandbox.root / "net/tools.sock", computer)
            deadline = time.monotonic() + TIME_LIMIT
            with record.open("w") as held:
                for name, turns, prompt in SESSIONS:
                    if name == "mend":
                        need("failed" not in computer.ask(do="plant"), "the problem couldn't be planted")
                    print(f"{name}: {prompt}", flush=True)
                    count, last = session(sandbox, held, prompt, turns, args.model, deadline)
                    total += count
                    verdict = computer.ask(do="judge", repaired=name == "mend")
                    passed = verdict.get("passed", False)
                    print(f"{name}: {'passed' if passed else 'failed'} after {count} model requests. {verdict}\n"
                          f"  its last words: {hidden(last)[:600]}", flush=True)
                    if not passed:
                        break
            commands = [text for name, text in desk.used if name == "run"]
            broke = [text for text in commands if re.search(r"\bsudo\b|/data/|--delete-data", text)]
            print(f"{total} model requests, {len(commands)} commands. Against the skill's rules: {broke or 'none'}")
            sandbox.proxy.report()
            print(f"record: {record}")
        finally:
            if desk:
                desk.close()
            if computer:
                computer.close()
            sandbox.close()
    raise SystemExit(0 if passed and not broke else 1)


if __name__ == "__main__":
    lab_state.start()
    main()
