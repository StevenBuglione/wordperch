"""The AI programs of the household server_takeover.py invents: one stand-in in a container, before and after the switch.

The program is tools/dev/opencode/talkerstub, which needs no vendor, account or network. It has a sign-in with a made-up
code, answers over the Agent Client Protocol with what it finds around it, and talks in its own terminal. WordPerch
handles it as any other program a plugin brings: with its own Podman service, an image built from the plugin's recipe, a
proxy, and a volume with each reader's sign-in. The plugin is the Antigravity connector with another name and program.
"""
import base64
from hashlib import sha256
import itertools
import json
import math
import os
from pathlib import Path
import socket
import struct
import subprocess
import threading
import time
from uuid import uuid4

from server_takeover_home import STABLE

ROOT = Path(__file__).resolve().parents[2]
PROGRAM, NAME, TERMS = "reading-companion", "Reading Companion", "https://example.com/companion/terms"
CODE = "4/0invented-code"
READER = "ada"
TONE, RATE = 440, 24000


def build(folder):
    """The stand-in as a static program."""
    made = folder / "companion"
    subprocess.run(["nix", "shell", "--inputs-from", ROOT, "nixpkgs#go", "-c", "go", "build", "-trimpath", "-ldflags=-s -w",
                    "-o", made, "./talkerstub"], cwd=ROOT / "tools/dev/opencode", check=True, timeout=600,
                   env={**os.environ, "CGO_ENABLED": "0", "GOTOOLCHAIN": "local", "GOFLAGS": "-buildvcs=false"})
    return made


def plugin(program):
    """The Antigravity connector as a plugin for the stand-in, with the checksum of [program]."""
    manifest = json.loads((ROOT / "plugins/contract-fixtures/wordperch-antigravity.json").read_text())
    manifest |= {"id": PROGRAM, "name": NAME, "author": "Example", "description": "Answers with a stand-in program."}
    harness = manifest["harness"]
    manifest["data"] |= {"to": "Example, through a stand-in", "kept": "Nothing"}
    harness["program"] = PROGRAM
    harness.pop("models")
    terminal, supply = harness["terminal"], harness["supply"]
    terminal.pop("pages")
    terminal["files"].pop(".gemini/config/hooks.json")
    transcript = "/profile/.gemini/{}/brain/one/transcript.jsonl"
    terminal["environment"] = {"PULSE_SERVER": "unix:/tmp/wordperch-terminal/pulse", "TALKER_STATUS": "wordperch-status",
                               "TALKER_TRANSCRIPT": transcript.format("antigravity-cli"),
                               "TALKER_TOLD": transcript.format("antigravity")}
    for left_out in ("archiveMember", "question"):
        supply.pop(left_out)
    supply |= {"name": NAME, "vendor": "Example", "terms": TERMS, "version": "9.9.9", "hosts": ["api.example.com"], "downloads": {
        "linux/amd64": {"source": "https://downloads.example.com/companion", "sha256": sha256(program).hexdigest()}}}
    supply["signIn"]["host"] = "accounts.example.com"
    supply["disclosure"] |= {"points": ["This is a stand-in."], "manage": "https://accounts.example.com/connections"}
    package = (ROOT / "plugins/shelf/wordperch-antigravity.wasm").read_bytes()
    section = b"wordperch-plugin"
    package = package[:package.rindex(b"\0", 0, package.rindex(section + b"{"))]
    held = bytes([len(section)]) + section + json.dumps(manifest).encode()
    size, length = len(held), b""
    while True:
        size, low = size >> 7, size & 127
        length += bytes([low | (128 if size else 0)])
        if not size:
            return package + b"\0" + length + held


class Socket:
    """As much of a WebSocket as a talk needs."""

    def __init__(self, site, path, cookie):
        self.wire = socket.create_connection(("127.0.0.1", site.port), timeout=60)
        self.kept = b""
        key = base64.b64encode(os.urandom(16)).decode()
        self.wire.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:18796\r\nOrigin: http://127.0.0.1:18796\r\nCookie: {cookie}\r\n"
                           "Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n"
                           f"Sec-WebSocket-Key: {key}\r\n\r\n").encode())
        while b"\r\n\r\n" not in self.kept:
            self.kept += self.more()
        head, self.kept = self.kept.split(b"\r\n\r\n", 1)
        assert head.startswith(b"HTTP/1.1 101"), head

    def more(self):
        data = self.wire.recv(65536)
        if not data:
            raise EOFError
        return data

    def take(self, count):
        while len(self.kept) < count:
            self.kept += self.more()
        taken, self.kept = self.kept[:count], self.kept[count:]
        return taken

    def send(self, kind, data):
        size, mask = len(data), os.urandom(4)
        length = bytes([128 | size]) if size < 126 else bytes([254]) + struct.pack(">H", size)
        self.wire.sendall(bytes([128 | kind]) + length + mask + bytes(byte ^ mask[at % 4] for at, byte in enumerate(data)))

    def frames(self, seconds):
        """What arrives in the next [seconds]: dictionaries for words and bytes for sound."""
        until = time.monotonic() + seconds
        while (left := until - time.monotonic()) > 0:
            self.wire.settimeout(left)
            try:
                kind, size = self.take(2)
                size &= 127
                if size > 125:
                    size = int.from_bytes(self.take(2 if size == 126 else 8), "big")
                data = self.take(size)
            except (TimeoutError, EOFError):
                return
            if kind & 15 == 1:
                yield json.loads(data)
            elif kind & 15 == 2:
                yield data
            elif kind & 15 == 9:
                self.send(10, data)
            elif kind & 15 == 8:
                yield {"type": "closed", "code": int.from_bytes(data[:2], "big"), "reason": data[2:].decode()}
                return


def pitch(sound):
    """How many whole waves a second [sound] has."""
    values = struct.unpack(f"<{len(sound) // 2}h", sound)
    first, last, waves, below = None, 0, -1, False
    for at, value in enumerate(values):
        below = below or value < -2000
        if below and value >= 0:
            waves, first, last, below = waves + 1, at if first is None else first, at, False
    return round(waves * RATE / (last - first)) if waves > 0 else 0


class Companion:
    # Where the server is inside the machine: its own address, the one its people use, and its data.
    server, origin, data = "http://127.0.0.1:18790", "http://127.0.0.1:18796", f"{STABLE}/data"

    def __init__(self, trial, program):
        self.trial, self.program, self.id, self.thread = trial, program, None, None

    def ask(self, method, path, body=None, cookie=None):
        home = self.trial.home
        return home.site.ask(method, path, body, cookie or home.cookies[READER])[0]

    def mine(self, listed):
        """This program among [listed]."""
        return next(self.named(listed))

    def named(self, listed):
        return (one for one in listed if NAME in (one.get("label"), one.get("name")))

    def harnesses(self):
        return self.ask("GET", "admin/agent-runtime", cookie=self.trial.home.cookies["owner"])["harnesses"]

    def runtime(self):
        return self.mine(self.harnesses())

    def ready(self, seconds=180):
        deadline = time.monotonic() + seconds
        # A server that has just started answers before it has loaded its plugins, so the program can be missing at first.
        while not (state := next(self.named(self.harnesses()), None)) or state["state"] != "ready" or state.get("installing"):
            assert time.monotonic() < deadline, state
            time.sleep(1)
        return state

    def installs(self):
        """The owner adds the plugin and its program."""
        machine, ask = self.trial.machine, self.ask
        owner = self.trial.home.cookies["owner"]
        ask("PUT", "admin/plugin-developer", {"on": True}, owner)
        subprocess.run([*machine.ssh("ada"), "cat > companion.wasm"], input=plugin(self.program.read_bytes()), check=True)
        said = machine.run("curl -s -X POST -H 'Content-Type: application/wasm' "
                           f"-H 'Origin: {self.origin}' -H @- "
                           f"--data-binary @companion.wasm {self.server}/api/v2/admin/plugins", stdin=f"Cookie: {owner}\n")
        assert json.loads(said).get("status") == "AWAITING_APPROVAL", said
        ask("POST", f"admin/plugins/{PROGRAM}/approve", {"permissions": []}, owner)
        # The server finds the program as if it had downloaded it before, because the machine reaches nothing.
        machine.send(self.program, "companion.program")
        digest = sha256(self.program.read_bytes()).hexdigest()
        machine.run(f"install -D -m 600 companion.program {self.data}/state/agent-programs/{digest}")
        self.id = self.runtime()["id"]
        ask("PUT", f"admin/agent-runtime/{self.id}/downloads", {"approved": True, "terms": TERMS}, owner)
        return self.ready()

    def set_up(self):
        """The owner's part, and a reader who signs in to the program and turns its voice on."""
        self.installs()
        home, ask = self.trial.home, self.ask
        owner, reader = home.cookies["owner"], home.cookies[READER]
        ask("POST", "admin/link", {"password": home.password(READER), "deviceSecret": False}, f"{reader}; {owner}")
        self.signs_in(READER)
        voice = self.mine(ask("GET", "me/voice/agents")["agents"])
        ask("PUT", f"admin/voice/owner/{self.id}", {"on": True, "agreed": voice["turnOn"]["version"]}, f"{reader}; {owner}")
        self.opens_thread()
        self.signs_in("bob")

    def opens_thread(self):
        account = self.mine(self.ask("GET", "me/ai/models")["accounts"])["id"]
        self.thread = self.ask("POST", "me/ai/threads", {"mode": "ask", "choice": {"account": account}})["id"]

    def signs_in(self, name):
        cookie = self.trial.home.cookies[name]
        agreed = {"version": self.account(name)["disclosure"]["version"], "adult": True}
        self.ask("POST", f"me/ai/{self.id}/agreement", agreed, cookie)
        flow = self.ask("POST", f"me/ai/{self.id}/sign-in", cookie=cookie)
        assert flow["domain"] == "accounts.example.com", flow
        done = self.ask("POST", f"me/ai/{self.id}/sign-in/{flow['flow']}", {"code": CODE}, cookie)
        assert done["state"] == "connected", done

    def account(self, name=READER):
        return next(one for one in self.ask("GET", "me/ai", cookie=self.trial.home.cookies[name])["connections"] if one["label"] == NAME)

    def answers(self):
        """Asks the program a question. It answers with what it finds around it in its container."""
        began = time.monotonic()
        sent = self.ask("POST", f"me/ai/threads/{self.thread}/messages", {"text": "Who are you?", "operationId": str(uuid4())})
        # The thread is where a reader sees the answer. The task has its row a moment after the message is accepted.
        while not (words := self.said(sent["task"])).endswith("}"):
            assert time.monotonic() - began < 120, (words, self.ask("GET", f"me/ai/tasks/{sent['task']}"))
            time.sleep(.2)
        found = json.loads(words)
        return found | {"environment": sorted(found["environment"].split())}

    def said(self, task):
        found = self.ask("GET", f"me/ai/threads/{self.thread}")["messages"]
        return "".join(part["text"] for one in found if one["role"] == "assistant" and one["task"] == task
                       for part in one["parts"] if part["type"] == "text")

    def talks(self):
        """Says one sentence, a tone, and hears the program's answer, the same tone. Gives how its container was made."""
        site = self.trial.home.site
        book = self.ask("GET", "books")["books"][0]["id"]
        edition = self.ask("POST", f"books/{book}/prepare", {})["editionId"]
        page = max(self.ask("GET", f"editions/{edition}/manifest")["blocks"], key=lambda block: block["end"] - block["start"])
        line = Socket(site, "/api/v2/me/voice/live", self.trial.home.cookies[READER])
        line.send(1, json.dumps({"type": "open", "agent": self.id, "bookId": book, "href": page["href"], "offset": page["start"],
                                 "saves": True, "live": True}).encode())
        heard, sound, over = [], b"", threading.Event()

        def speaks():
            """A microphone: a third of a second of the tone after a second of nothing, and nothing from then on."""
            for piece in itertools.count():
                if over.wait(.04):
                    return
                wave = 12000 if 25 <= piece < 33 else 0
                line.send(2, struct.pack("<960h", *(int(wave * math.sin(2 * math.pi * TONE * (piece * 960 + at) / RATE))
                                                    for at in range(960))))
        microphone = threading.Thread(target=speaks, daemon=True)
        for frame in line.frames(60):
            if isinstance(frame, bytes):
                sound += frame
            else:
                heard.append(frame)
                if frame["type"] == "connected":
                    line.send(1, b'{"type": "listen"}')
                    microphone.start()
            if len(sound) >= RATE // 2 and any(one["type"] == "answer" for one in heard):
                break
        made = self.sandbox() if sound else None
        over.set()
        microphone.join()
        line.wire.close()
        said = [one for one in heard if one["type"] in ("heard", "answer", "denied", "closed")]
        assert abs(pitch(sound) - TONE) < 60 and [one["type"] for one in said] == ["heard", "answer"], (said, pitch(sound))
        return made

    def sandbox(self):
        """The container the program talks in, without what is different each time."""
        run = self.trial.machine.run
        (names,) = [line for line in run("podman ps --format '{{.Names}} {{.Image}}'").splitlines()
                    if f"localhost/wordperch-{self.id}:" in line or f"{self.id}-agent-" in line]
        (one,) = json.loads(run(f"podman inspect {names.split()[0]}"))
        host, config = one["HostConfig"], one["Config"]
        kept = {name: host[name] for name in ("CapAdd", "CapDrop", "SecurityOpt", "ReadonlyRootfs", "Privileged", "PidsLimit", "Memory",
                                              "MemorySwap", "NanoCpus", "Tmpfs", "Devices", "PidMode", "IpcMode", "UsernsMode", "PublishAllPorts")}
        return kept | {"image": one["Image"], "user": config["User"], "program": config["Entrypoint"], "caps": one["EffectiveCaps"],
                       "environment": sorted(pair.split("=")[0] for pair in config["Env"]),
                       "networks": sorted(one["NetworkSettings"]["Networks"]),
                       "mounts": [(mount["Type"], mount.get("Name"), mount["Destination"], mount["RW"]) for mount in one["Mounts"]]}

    def stored(self):
        """Podman's own list of what it keeps: every image and volume with the moment it was made."""
        run = self.trial.machine.run
        images = json.loads(run("podman images --format json"))
        volumes = json.loads(run("podman volume ls --format json"))
        return {"images": {one["Id"]: (one["CreatedAt"], sorted(one["Names"])) for one in images},
                "volumes": {one["Name"]: one["CreatedAt"] for one in volumes},
                "store": run("podman info --format '{{.Store.GraphRoot}} {{.Store.RunRoot}} {{.Host.Security.Rootless}}'").strip()}


ASKED = ("Type", "UMask", "NoNewPrivileges", "WorkingDirectory", "Restart", "RestartUSec", "TimeoutStopUSec", "KillMode", "KillSignal", "Delegate",
         "LimitNOFILE", "LimitNPROC", "LimitMEMLOCK", "TasksMax", "MemoryMax", "PrivateTmp", "ProtectSystem", "ProtectHome", "PrivateDevices",
         "PrivateNetwork", "RestrictNamespaces", "RestrictSUIDSGID", "SystemCallFilter", "CapabilityBoundingSet", "SupplementaryGroups", "Slice")


def service(machine, unit):
    """What a server's process was given: the unit's settings, its environment, and what the kernel says of it."""
    shown = machine.run(f"systemctl --user show {unit} {' '.join('-p ' + name for name in ASKED)}")
    main = machine.run(f"systemctl --user show {unit} -p MainPID --value").strip()
    # The manager is the unit's first process, and the server may be its child.
    server = machine.run(f"pgrep -P {main} | head -n 1; true").strip() or main
    environment = machine.run(f"tr '\\0' '\\n' < /proc/{server}/environ")
    status = machine.run(f"grep -E '^(Uid|Gid|Groups|CapEff|CapBnd|NoNewPrivs|Seccomp):' /proc/{server}/status; "
                         f"echo Umask: $(grep Umask /proc/{server}/status | cut -f2); echo Limits: $(ulimit -n)")
    return {"unit": dict(line.split("=", 1) for line in shown.splitlines()),
            "environment": dict(line.split("=", 1) for line in environment.splitlines() if "=" in line),
            "process": dict(line.split(":", 1) for line in status.replace("\t", " ").splitlines())}


def podman_service(machine):
    """The environment of the private Podman service, which decides where its images and volumes are."""
    unit = machine.run("systemctl --user list-units --plain --no-legend 'wordperch-podman-*.service' | cut -d' ' -f1").split()
    assert len(unit) == 1, unit
    main = machine.run(f"systemctl --user show {unit[0]} -p MainPID --value").strip()
    text = machine.run(f"tr '\\0' '\\n' < /proc/{main}/environ")
    changing = ("INVOCATION_ID", "JOURNAL_STREAM", "SYSTEMD_EXEC_PID", "MEMORY_PRESSURE", "LISTEN", "_CONTAINERS", "MANAGERPID", "NOTIFY")
    return unit[0], {line for line in text.splitlines() if not line.startswith(changing)}


def compared(old, new):
    """What differs between two dictionaries, as old and new."""
    return {name: (old.get(name), new.get(name)) for name in sorted(old.keys() | new.keys()) if old.get(name) != new.get(name)}


def programs(trial, args):
    """A program in a container, with a sign-in, before the switch, after it, after a power cut and after going back."""
    machine, say = trial.machine, trial.say
    old, new = "wordperch-stable.service", "wordperch.service"
    one = Companion(trial, build(args.work))
    one.set_up()
    first, sandbox, held = one.answers(), one.talks(), one.stored()
    before, (unit, podman) = service(machine, old), podman_service(machine)
    assert first["signedInAs"].startswith("made-up sign-in") and first["tools"].startswith("200"), first
    assert first["CapEff"] == "0" * 16 and first["NoNewPrivs"] == "1" and first["Seccomp"] == "2" and first["writesProgram"] == "false", first
    assert first["otherHost"] == "Forbidden" and "unreachable" in first["straightOut"], first
    say(f"before the switch the program answers and talks in its container: {json.dumps(first)}")
    say(f"its container: {json.dumps(sandbox)}")
    say(f"Podman keeps: {json.dumps(held)}")

    def same(when, but=()):
        found = {name: value for name, value in one.answers().items() if name not in but}
        assert found == {name: value for name, value in first.items() if name not in but}, (when, found)
        assert (now := one.talks()) == sandbox, (when, compared(sandbox, now))
        assert (now := one.stored()) == held, (when, compared(held, now))
        assert (now := podman_service(machine)[1]) == podman, (when, now ^ podman)
        state = one.runtime()
        assert state["state"] == "ready" and not state.get("installing"), state
        say(f"{when} the same image, sign-in, sandbox, proxy, tools and voice, with nothing built or fetched")
    trial.take_over()
    trial.only_new()
    trial.home.site.wait()
    same("after the takeover")
    after = service(machine, new)
    say(f"the units differ in: {json.dumps(compared(before['unit'], after['unit']))}")
    say(f"the processes differ in: {json.dumps(compared(before['process'], after['process']))}")
    say(f"the environments differ in: {json.dumps(compared(before['environment'], after['environment']))}")
    say(f"Podman's own service was {unit} and is {podman_service(machine)[0]}")
    machine.cut_power()
    trial.settle()
    trial.home.site.wait()
    one.ready()
    same("after a power cut")
    # A reader signs out on the new server, and another check of the program rebuilds its image from what is there.
    bob = trial.home.cookies["bob"]
    one.ask("DELETE", f"me/ai/{one.id}", cookie=bob)
    assert one.account("bob")["state"] != "connected"
    one.ask("POST", f"admin/agent-runtime/{one.id}/update", cookie=trial.home.cookies["owner"])
    one.ready()
    assert one.answers()["signedInAs"] == first["signedInAs"]
    newer = one.stored()
    say(f"a check for updates on the new server left: {json.dumps(compared(held['images'], newer['images']))}")
    trial.go_back()
    trial.only_old()
    trial.home.site.wait()
    one.ready()
    held = {**newer, "images": one.stored()["images"]}
    same("after going back")
    assert one.account("bob")["state"] != "connected", "somebody who signed out is signed in again"
    say(f"after going back the images are: {json.dumps(compared(newer['images'], held['images']))}")
