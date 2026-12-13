#!/usr/bin/env python3
"""One personal Google ACP qualification. No provider HTTP, OAuth code or API key handling."""
import json
import os
from pathlib import Path
import re
import resource
import select
import stat
import subprocess
import sys
import tempfile
import time
from urllib.parse import parse_qs, urlsplit

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from intelligence_harness_lab import check, FLAGS, INITIALIZE, preflight, prepare_antigravity, sandbox


def open_login(path):
    descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(descriptor, "rb") as stream:
        check(stat.S_ISREG(os.fstat(descriptor).st_mode))
        raw = stream.read(8193).decode("ascii")
    url = urlsplit(raw)
    check(len(raw) <= 8192 and url.scheme == "https" and url.netloc == "accounts.google.com" and
          url.path == "/o/oauth2/auth" and not url.fragment)
    fields = parse_qs(url.query, keep_blank_values=True)
    check(set(fields) == {"client_id", "code_challenge", "code_challenge_method", "redirect_uri",
                          "response_type", "scope", "state", "access_type", "prompt"} and
          all(len(x) == 1 for x in fields.values()))
    check(fields["code_challenge_method"] == ["S256"] and fields["response_type"] == ["code"])
    port = urlsplit(fields["redirect_uri"][0]).port
    check(port and fields["redirect_uri"][0] == f"http://localhost:{port}/auth/callback")
    subprocess.Popen(["xdg-open", raw], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    print("Antigravity opened its official Google authorization page.", flush=True)


class ACP:
    def __init__(self, process, path):
        self.proc, self.path = process, path
        self.number = 0
        self.output = ""
        self.session = None
        self.buffer = bytearray()

    def send(self, payload):
        line = json.dumps(dict(jsonrpc="2.0", **payload)).encode() + b"\n"
        check(self.proc.stdin.write(line) == len(line))

    def call(self, method, params, timeout=22):
        print("ACP", method, flush=True)
        self.number += 1
        self.send(dict(id=self.number, method=method, params=params))
        deadline = time.monotonic() + timeout
        launched = False
        while time.monotonic() < deadline:
            if method == "authenticate" and not launched and self.path.exists() and self.path.stat().st_size:
                open_login(self.path)
                launched = True
            # A partial JSON line must not defeat the deadline. Preserve the next
            # message if two updates arrive in one pipe read.
            split = self.buffer.find(b"\n")
            if split < 0:
                check(len(self.buffer) < 262144)
                if not select.select([self.proc.stdout], [], [], .2)[0]:
                    continue
                chunk = os.read(self.proc.stdout.fileno(), 16384)
                check(chunk)
                self.buffer.extend(chunk)
                continue
            check(0 < split < 262144)
            raw = self.buffer[:split]
            del self.buffer[:split+1]
            msg = json.loads(raw)
            check(msg.get("jsonrpc") == "2.0")
            if "method" in msg and "id" in msg:
                self.send(dict(id=msg["id"], error={"code":-32601, "message":"No client tools"}))
                raise RuntimeError()
            if "id" in msg:
                check(msg["id"] == self.number)
                if "error" in msg:
                    error = json.dumps(msg["error"]).lower()
                    print("Refused", [word for word in ("authentication","permission","quota","unavailable",
                          "timeout","model","invalid","not supported","sign in","credit") if word in error])
                    raise RuntimeError()
                return msg.get("result") or {}
            if msg.get("method") != "session/update":
                continue
            payload = msg["params"]
            update = payload["update"]
            what = update["sessionUpdate"]
            check(what not in ("tool_call", "tool_call_update"))
            if method == "session/prompt":
                check(payload["sessionId"] == self.session)
                if what == "agent_message_chunk":
                    check(update["content"]["type"] == "text")
                    self.output += update["content"]["text"]
                    check(len(self.output) <= 800)
                check(what not in ("config_option_update", "current_mode_update"))
        raise TimeoutError()

    def run(self):
        init = self.call("initialize", INITIALIZE["params"])
        check(init["protocolVersion"] == 1 and any(x["id"] == "oauth-personal" for x in init["authMethods"]))
        self.call("authenticate", {"methodId":"oauth-personal"}, 185)
        state = self.call("session/new", {"cwd":"/work", "mcpServers":[]}, 35)
        self.session = state["sessionId"]
        check(self.session)
        config = {item["id"]:item for item in state["configOptions"]}
        check(config["mode"]["currentValue"] == "default")
        choices = config["model"]["options"]
        # Choose only an explicitly named Gemini option. Prefer a low-cost Flash variant.
        def family(item):
            label = item.get("name", "").lower()
            return "gemini" in label and not any(x in label for x in ("auto", "image", "agent", "router"))
        matches = [item for item in choices if family(item)]
        print("Model options", len(choices), "Gemini choices", len(matches), flush=True)
        check(matches)
        choice = min(matches, key=lambda x: ("flash" not in x["name"].lower(), "high" in x["name"].lower()))
        print("Selected", "Gemini Flash" if "flash" in choice["name"].lower() else "Gemini", flush=True)
        if config["model"]["currentValue"] != choice["value"]:
            changed = self.call("session/set_config_option", {"sessionId":self.session,
                "configId":"model", "value":choice["value"]})
            check(any(x["id"] == "model" and x["currentValue"] == choice["value"] for x in changed["configOptions"]))
        text = ("Use no tools, files, memory, web or commands. Explain this fictional statement in one short English "
                "sentence using only the supplied facts. Include Mara, Jory, the key and the river. "
                "Mara left the old iron key with Jory by the river.")
        result = self.call("session/prompt", {"sessionId":self.session, "prompt":[{"type":"text","text":text}]}, 45)
        check(result["stopReason"] == "end_turn" and matches_sample(self.output))
        print("Gemini selection and one synthetic explanation verified through ACP.")


def matches_sample(text):
    words = re.findall(r"[a-z]+", text.lower())
    return (10 <= len(text) <= 360 and "://" not in text and not any(ch.isdigit() for ch in text)
            and all(w in words for w in ("mara", "jory", "key", "river"))
            and words.index("mara") < words.index("jory")
            and not set(words).intersection({"no", "not", "never", "nothing", "nobody"})
            and not re.search(r"n['’]t\b", text, re.I))


def run():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    os.umask(0o077)
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    info = runtime.lstat()
    check(runtime.is_absolute() and info.st_uid == os.getuid() and stat.S_ISDIR(info.st_mode) and
          stat.S_IMODE(info.st_mode) == 0o700 and
          subprocess.check_output(["stat", "-fc", "%T", runtime], text=True).strip() == "tmpfs")
    with tempfile.TemporaryDirectory(dir=runtime) as tmp:
        root = Path(tmp)
        opener = root / "xdg-open"
        subprocess.run(["go", "build", "-o", opener, HERE / "antigravity/open.go"],
                       env=dict(os.environ, CGO_ENABLED="0", GO111MODULE="off", GOTOOLCHAIN="local"),
                       check=True, timeout=90, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        mounts, binary = prepare_antigravity()
        profile, outbox = root / "profile", root / "open"
        outbox.mkdir()
        settings = profile / ".gemini/antigravity-cli/settings.json"
        settings.parent.mkdir(parents=True)
        rules = [name + "(*)" for name in ("read_file","write_file","read_url","execute_url","command","mcp")]
        settings.write_text(json.dumps(dict(permissions=dict(deny=rules), toolPermission="strict")))
        preflight("antigravity", sandbox(profile, mounts, binary))
        cmd = sandbox(profile, mounts, binary, online=True)
        # The browser is opened on the same desktop. No display socket, shell, MCP, personal
        # configuration or book files are mounted. The CLI handles the callback itself.
        cmd[-1:-1] = ["--ro-bind", opener, "/bin/xdg-open", "--bind", outbox, "/open",
                      "--setenv","PATH","/bin","--setenv","BROWSER","/bin/xdg-open",
                      "--setenv","DISPLAY",os.environ["DISPLAY"],
                      "--setenv","WAYLAND_DISPLAY",os.environ["WAYLAND_DISPLAY"],
                      "--dir", "/work", "--chdir", "/work"]
        proc = subprocess.Popen([*cmd,"acp",*FLAGS],stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, bufsize=0)
        try:
            ACP(proc, outbox / "request").run()
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


if __name__ == "__main__":
    check(sys.argv[1:] == ["--one-personal-explain"])
    try:
        run()
    except Exception:
        sys.exit("Antigravity qualification incomplete. No fallback or second invocation.")
    finally:
        print("Review Google Account connections for provider-side access.")
