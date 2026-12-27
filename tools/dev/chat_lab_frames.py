"""What the live-chat lab keeps of a program's output: the form of each frame, never its text (#227).

`Tap` listens beside the server to the standard output of the containers that answer a question, over Podman's own
socket in the lab's store. It never attaches to a sign-in, an account check or standard error, where a renewed sign-in
passes. `shape` turns a frame into field names, kinds and lengths. `Frames` keeps those, the counts a program reports
and, in memory only, the thinking it sent, to compare with what the app was given.
"""
import http.client
import json
import re
import socket
import struct
import threading
import time
from collections import Counter

# Fields whose words say what a frame is. Every other text is kept as its length.
TELLING = {"type", "subtype", "sessionUpdate", "stopReason", "status", "role", "stop_reason", "item_type", "server", "permissionMode", "is_error"}
TELLING_WORD = re.compile(r"^[A-Za-z][A-Za-z0-9_.-]{0,40}$")
FIELD = re.compile(r"^[A-Za-z_][A-Za-z_]{0,40}$")
OUR_TOOL = re.compile(r"^(mcp__wordperch__)?[a-z_]{1,40}$")
COUNTS = re.compile(r"^[a-z_]*tokens[a-z_]*$")

# What WordPerch's own adapters read (plugins/harnesses/claude/src/events.rs and codex/src/exec.rs).
KNOWN = {
    "claude": {"system", "assistant", "user", "stream_event", "rate_limit_event", "result", "assistant/text",
               "assistant/thinking", "assistant/redacted_thinking", "assistant/tool_use", "user/tool_result", "user/own note", "tool_progress"},
    "codex": {"thread.started", "turn.started", "turn.completed", "turn.failed", "error",
              *(f"item.{when}/{what}" for when in ("started", "updated", "completed")
                for what in ("reasoning", "agent_message", "mcp_tool_call", "todo_list", "error")),
              "item.started/tool_call/exec", "item.completed/tool_call/exec", "item.completed/tool_call/wait"},
    # OpenCode speaks the Agent Client Protocol (plugins/sdk/harness/src/acp.rs). Its adapter reads the first line's and
    # leaves the second line's alone.
    "opencode": {"reply", *(f"session/update/{what}" for what in (
        "agent_message_chunk", "agent_thought_chunk", "tool_call", "tool_call_update", "config_option_update", "current_mode_update",
        "available_commands_update", "plan", "session_info_update", "usage_update", "user_message_chunk"))},
}


def shape(value, field=""):
    """The form of a frame: names, kinds and lengths."""
    if isinstance(value, dict):
        out = {}
        for name, inner in value.items():
            out[name if FIELD.match(name) else f"a name of {len(name)}"] = shape(inner, name)
        return out
    if isinstance(value, list):
        forms = []
        for inner in value:
            form = shape(inner, field)
            if form not in forms:
                forms.append(form)
        return forms[:4] + ([f"{len(forms) - 4} more forms"] if len(forms) > 4 else [])
    if isinstance(value, str):
        if field in TELLING and TELLING_WORD.match(value):
            return value
        if field == "model" or value == "StructuredOutput":
            return value[:60]
        if field in ("tool", "name") and OUR_TOOL.match(value) and ("wordperch" in value or field == "tool"):
            return value
        return "empty text" if not value else "text"
    if value is None:
        return "null"
    return "yes or no" if isinstance(value, bool) else "number"


def kinds(program, frame):
    """What a frame is, in the words of KNOWN."""
    kind = str(frame.get("type"))
    if program == "opencode":
        update = (frame.get("params") or {}).get("update") or {}
        what = f"/{update.get('sessionUpdate')}" if frame.get("method") == "session/update" else ""
        return [f"{frame['method']}{what}" if frame.get("method") else "an error" if frame.get("error") else "reply"]
    if program == "claude" and kind in ("assistant", "user"):
        content = (frame.get("message") or {}).get("content")
        if kind == "user" and frame.get("isSynthetic") is True and frame.get("parent_tool_use_id") is None \
                and isinstance(content, list) and content and all(isinstance(one, dict) and one.get("type") == "text" for one in content):
            return ["user/own note"]
        return [f"{kind}/{part.get('type')}" for part in content if isinstance(part, dict)] if isinstance(content, list) else [kind]
    if program == "codex" and kind.startswith("item."):
        item = frame.get("item") or {}
        what = item.get("type") or item.get("item_type")
        tool = f"/{item.get('tool')}" if what == "tool_call" and OUR_TOOL.match(str(item.get("tool"))) else ""
        return [f"{kind}/{what}{tool}"]
    return [kind]


class Frames:
    """One answer's frames."""

    def __init__(self, program, secret):
        self.program, self.secret = program, secret
        self.forms, self.order, self.unknown = [], [], []
        self.usage, self.seen_usage = None, {}
        self.first = self.last = self.first_thinking = None
        self.count, self.unreadable, self.named_secret = 0, 0, False
        self.thinking, self.withheld = "", 0
        self.limit_notices, self.paid_extra = [], False

    def line(self, text, at):
        if not text.strip():
            return
        self.first, self.last = self.first or at, at
        self.count += 1
        self.named_secret |= self.secret in text
        try:
            frame = json.loads(text)
            assert isinstance(frame, dict)
        except (ValueError, AssertionError):
            self.unreadable += 1
            return
        form = shape(frame)
        known = next((one for one in self.forms if one["form"] == form), None)
        if known:
            known["times"] += 1
        else:
            self.forms.append({"form": form, "times": 1})
        for kind in kinds(self.program, frame):
            if kind not in KNOWN[self.program] and kind not in self.unknown:
                self.unknown.append(kind)
        self._read(frame, at)

    def _step(self, what, at):
        if what == "thinking" and self.first_thinking is None:
            self.first_thinking = at
        if not self.order or self.order[-1] != what or what != "thinking":
            self.order.append(what)

    def _think(self, text, at):
        if text.strip():
            self.thinking += text
            self._step("thinking", at)

    def _read(self, frame, at):
        kind = frame.get("type")
        if self.program == "opencode":
            update = (frame.get("params") or {}).get("update") or {}
            if update.get("sessionUpdate") == "agent_thought_chunk":
                self._think((update.get("content") or {}).get("text") or "", at)
            elif update.get("sessionUpdate") == "tool_call":
                self._step(f"tool {str(update.get('title')).removeprefix('wordperch_')}", at)
            return
        if self.program == "codex":
            item = frame.get("item") or {}
            if kind == "item.completed" and item.get("type") == "reasoning":
                self._think(item.get("text") or "", at)
            elif kind == "item.started" and item.get("type") == "mcp_tool_call":
                self._step(f"tool {item.get('tool')}", at)
            elif kind == "turn.completed":
                self.usage = counts(frame.get("usage"))
            return
        event = frame.get("event") or {}
        if kind == "stream_event":
            delta = event.get("delta") or {}
            if delta.get("type") == "thinking_delta":
                self._think(delta.get("thinking") or "", at)
            for usage in (event.get("usage"), (event.get("message") or {}).get("usage")):
                for name, count in counts(usage).items():
                    self.seen_usage[name] = max(count, self.seen_usage.get(name, 0))
        elif kind == "assistant":
            for part in (frame.get("message") or {}).get("content") or []:
                if part.get("type") == "thinking" and not str(part.get("thinking") or "").strip():
                    self.withheld += 1
                if part.get("type") == "tool_use" and str(part.get("name")).startswith("mcp__"):
                    self._step(f"tool {part['name'].removeprefix('mcp__wordperch__')}", at)
        elif kind == "result":
            self.usage = counts(frame.get("usage"))
        elif kind == "rate_limit_event":
            info = frame.get("rate_limit_info") or {}
            self.limit_notices.append({name: info.get(name) for name in ("status", "rateLimitType", "utilization")})
            self.paid_extra |= info.get("isUsingOverage") is True

    def told(self, asked_at):
        """What the record keeps. Never the words."""
        after = lambda at: None if at is None else round(at - asked_at, 2)  # noqa: E731
        return {
            "frames": self.count, "unreadable": self.unreadable, "order": self.order,
            "formsOurAdapterDoesntKnow": self.unknown, "thinkingCharacters": len(self.thinking),
            "thinkingWithheld": self.withheld,
            "firstFrameSeconds": after(self.first), "firstThinkingSeconds": after(self.first_thinking),
            "lastFrameSeconds": after(self.last), "tokens": self.usage,
            "tokensSeenBeforeTheEnd": None if self.usage else (self.seen_usage or None),
            "limits": self.limit_notices, "paidExtraUsage": self.paid_extra,
            "programNamedTheSecret": self.named_secret, "forms": self.forms,
        }


def counts(usage):
    return {name: count for name, count in (usage or {}).items()
            if COUNTS.match(name) and isinstance(count, int) and not isinstance(count, bool)}


class Local(http.client.HTTPConnection):
    """HTTP over a Unix socket."""

    def __init__(self, path, timeout=30):
        super().__init__("podman", timeout=timeout)
        self.path = str(path)

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(self.timeout)
        self.sock.connect(self.path)


def answers(program, command):
    """Whether a container's command answers a question, and isn't a sign-in, an account check or a list of models."""
    if program == "opencode":
        return command == ["acp"]
    if program == "claude":
        return "--print" in command and "--json-schema" in command
    return command[:1] == ["exec"]


def without_a_question(program, command):
    """What a start that asks no model is for. None: the lab doesn't know it, so it may have asked something."""
    if answers(program, command):
        return None
    if program == "claude" and command[:3] == ["auth", "status", "--json"]:
        return "sign-in check"
    if command == ["--version"]:
        return "version"
    if program == "claude" and command[:3] == ["--print", "--input-format", "stream-json"] and "--mcp-config" in command \
            and command[command.index("--mcp-config") + 1] == '{"mcpServers":{}}':
        return "list of models"
    if program == "codex" and command == ["debug", "models", "--bundled"]:
        return "list of models"
    return None


class Tap:
    """Every container the lab's server starts, and the standard output of those that answer."""


    def __init__(self, path, secret, frames=Frames):
        self.path, self.secret, self.frames = path, secret, frames
        self.lock = threading.Lock()
        self.launched, self.runs, self.seen = [], [], set()
        self.problems = []
        self.on = True
        self.thread = threading.Thread(target=self._watch, daemon=True)
        self.thread.start()

    def others(self):
        """The starts that didn't answer a question, by what they were for."""
        with self.lock:
            return dict(Counter(one["without"] or "unknown" for one in self.launched if not one["answers"]))

    def starts_since(self, asked_at):
        """Every start of a program since then, and how long after it the container ran."""
        with self.lock:
            return [{"what": "answer" if one["answers"] else one["without"] or "unknown", "seconds": round(one["at"] - asked_at, 2)}
                    for one in self.launched if one["at"] >= asked_at]

    def close(self):
        self.on = False
        self.thread.join(5)

    def get(self, path):
        return self._ask(Local(self.path), path)

    @staticmethod
    def _ask(link, path):
        link.request("GET", path)
        reply = link.getresponse()
        data = reply.read()
        return json.loads(data) if reply.status == 200 else None

    def _watch(self):
        link = Local(self.path)
        while self.on:
            try:
                for one in self._ask(link, "/v1.41/containers/json?all=true") or []:
                    if one["State"] == "running":
                        self.found(one["Id"])
            except (OSError, http.client.HTTPException, ValueError) as problem:
                self.problems.append(type(problem).__name__)
                link.close()
                link = Local(self.path)
            time.sleep(.04)

    def found(self, container):
        with self.lock:
            if container in self.seen:
                return
            self.seen.add(container)
        self._started(container, time.time())

    def _started(self, container, at):
        found = self.get(f"/v1.41/containers/{container}/json")
        if not found:
            return
        config = found["Config"]
        command = [*(config.get("Entrypoint") or []), *(config.get("Cmd") or [])]
        name = " ".join(command)
        self.beside(config, container, at)
        program = next((one for one in KNOWN if f"/opt/{one}/" in name), None)
        arguments = config.get("Cmd") or []
        if not program:
            return
        answering = answers(program, arguments)
        with self.lock:
            self.launched.append({"program": program, "answers": answering, "at": at,
                                  "without": without_a_question(program, arguments)})
        if not answering:
            return
        token = re.search(r"Bearer (wpt_[A-Za-z0-9_-]+)", name)
        address = re.search(r"http://[0-9.]+:[0-9]+/mcp", name)
        run = {"container": container, "at": at, "frames": self.frames(program, self.secret), "ended": None,
               "began": (found.get("State") or {}).get("StartedAt"),
               "token": token and token.group(1), "address": address and address.group(0),
               "network": next(iter((found.get("NetworkSettings") or {}).get("Networks") or {}), None)}
        with self.lock:
            self.runs.append(run)
        threading.Thread(target=self._listen, args=(run,), daemon=True).start()

    def beside(self, config, container, at):
        """For a lab that also listens to a container that isn't a program (round_lab.py)."""

    def _listen(self, run):
        link = Local(self.path, timeout=900)
        try:
            link.connect()
            link.sock.sendall(f"POST /v1.41/containers/{run['container']}/attach?stream=1&stdout=1&stdin=0&stderr=0 HTTP/1.1\r\n"
                              "Host: podman\r\nConnection: Upgrade\r\nUpgrade: tcp\r\nContent-Length: 0\r\n\r\n".encode())
            stream = link.sock.makefile("rb")
            status = stream.readline()
            while stream.readline().strip():
                pass
            if b" 101 " not in status and b" 200 " not in status:
                self.problems.append("the listener was refused")
                return
            run["listening"] = time.time()
            kept = b""
            while len(head := stream.read(8)) == 8:
                kept += stream.read(struct.unpack(">I", head[4:])[0])
                *lines, kept = kept.split(b"\n")
                for line in lines:
                    run["frames"].line(line.decode(errors="replace"), time.time())
        except OSError as problem:
            self.problems.append(type(problem).__name__)
        finally:
            run["ended"] = time.time()
            link.close()
