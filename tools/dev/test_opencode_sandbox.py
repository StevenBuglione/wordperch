"""Offline checks for the sandboxed OpenCode launcher (#157). No engine, network or key needed.

    python3 -I tools/dev/test_opencode_sandbox.py
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import copy
import gzip
import io
import json
import os
import runpy
import socket
import stat
import struct
import tarfile
import tempfile
import time
from pathlib import Path
from unittest import TestCase, main, mock

HERE = Path(__file__).resolve().parent
lab = runpy.run_path(str(HERE / "opencode_sandbox.py"), run_name="opencode_sandbox")
Refused = lab["Refused"]
TRIAL = "abcd1234"
NET = f"wp-oc-{TRIAL}-int"
PROFILE = f"wp-oc-{TRIAL}-profile"
PROXY = {"HTTPS_PROXY": "http://192.0.2.10:3128"}


def harness(network=NET, env=PROXY, profile=PROFILE):
    return lab["harness_spec"](network=network, profile=profile, env=env, cmd=["acp"])


def relay(key):
    return lab["relay_spec"](network=f"wp-oc-{TRIAL}-out", key=key)


class SandboxGate(TestCase):
    def setUp(self):
        self.key = Path("/home/reader/.local/state/wordperch/lab/openrouter/key.json")

    def check(self, spec, role="harness", key=None):
        lab["check_spec"](spec, role, TRIAL, key)

    def test_the_launcher_specs_pass(self):
        self.check(harness())
        self.check(harness(profile=None))
        self.check(harness(network="none", env={}))
        self.check(relay(self.key), "relay", key=self.key)
        self.check(lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=["openrouter.ai"]), "egress")
        self.check(lab["prepare_spec"](profile=PROFILE, env={}), "prepare")
        self.check(lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=[], open_web=True), "egress")
        self.check(lab["tool_spec"](network=f"wp-oc-{TRIAL}-tools", env={"WP_SPOILER": "x"}), "tool")

    def test_the_tool_server_stays_on_its_own_network_without_rights(self):
        good = lab["tool_spec"](network=f"wp-oc-{TRIAL}-tools", env={})
        for name, change in {
            "internal network": lambda s: s["HostConfig"].update(NetworkMode=NET),
            "egress network": lambda s: s["HostConfig"].update(NetworkMode=f"wp-oc-{TRIAL}-out"),
            "other trial": lambda s: s["HostConfig"].update(NetworkMode="wp-oc-ffffffff-tools"),
            "root": lambda s: s.update(User="0:0"),
            "a capability": lambda s: s["HostConfig"].update(CapAdd=["NET_BIND_SERVICE"]),
            "harness image": lambda s: s.update(Image=lab["IMAGE"]),
            "profile volume": lambda s: s["HostConfig"].update(Mounts=[{"Type": "volume", "Source": PROFILE, "Target": "/profile"}]),
        }.items():
            spec = copy.deepcopy(good)
            change(spec)
            with self.subTest(name), self.assertRaises(Refused):
                self.check(spec, "tool")
        # Neither the harness nor the proxy may run the tool server's image, or the other way round.
        with self.assertRaises(Refused):
            self.check(dict(harness(), Image=lab["TOOLS_IMAGE"]))
        with self.assertRaises(Refused):
            self.check(dict(lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=["openrouter.ai"]),
                            Image=lab["IMAGE"]), "egress")

    def test_every_missing_sandbox_property_is_refused(self):
        def mutate(path, value):
            spec = harness()
            target = spec
            for part in path[:-1]:
                target = target[part]
            if value is KeyError:
                target.pop(path[-1], None)
            else:
                target[path[-1]] = value
            return spec

        cases = {
            "writable root": (("HostConfig", "ReadonlyRootfs"), False),
            "caps kept": (("HostConfig", "CapDrop"), []),
            "any cap": (("HostConfig", "CapAdd"), ["SETUID"]),
            "root": (("User",), "0:0"),
            "no no-new-privileges": (("HostConfig", "SecurityOpt"), []),
            "seccomp off": (("HostConfig", "SecurityOpt"), ["no-new-privileges", "seccomp=unconfined"]),
            "apparmor off": (("HostConfig", "SecurityOpt"), ["no-new-privileges", "apparmor=unconfined"]),
            "privileged": (("HostConfig", "Privileged"), True),
            "binds": (("HostConfig", "Binds"), ["/:/host"]),
            "devices": (("HostConfig", "Devices"), [{"PathOnHost": "/dev/kvm"}]),
            "host pid": (("HostConfig", "PidMode"), "host"),
            "host userns": (("HostConfig", "UsernsMode"), "host"),
            "no pid limit": (("HostConfig", "PidsLimit"), 0),
            "no memory limit": (("HostConfig", "Memory"), 0),
            "swap": (("HostConfig", "MemorySwap"), -1),
            "host network": (("HostConfig", "NetworkMode"), "host"),
            "default bridge": (("HostConfig", "NetworkMode"), "bridge"),
            "egress network": (("HostConfig", "NetworkMode"), f"wp-oc-{TRIAL}-out"),
            "other trial": (("HostConfig", "NetworkMode"), "wp-oc-ffffffff-int"),
            "no proxy": (("Env",), []),
            "other image": (("Image",), "docker.io/library/debian:stable-slim"),
            "opencode as entry": (("Entrypoint",), ["/usr/local/bin/opencode"]),
            "shell as entry": (("Entrypoint",), ["/bin/sh", "-c"]),
            "terminal": (("Tty",), True),
            "engine env": (("Env",), ["HTTPS_PROXY=http://192.0.2.10:3128", "DOCKER_HOST=unix:///run/docker.sock"]),
            "extra tmpfs": (("HostConfig", "Tmpfs"), {"/work": "rw", "/etc": "rw"}),
        }
        for name, (path, value) in cases.items():
            with self.subTest(name), self.assertRaises(Refused):
                self.check(mutate(path, value), key=self.key)
        # The harness never mounts the key, even the exact kept key, read-only.
        spec = harness()
        spec["HostConfig"]["Mounts"].append({"Type": "bind", "Source": str(self.key), "Target": lab["KEY_TARGET"], "ReadOnly": True})
        with self.assertRaises(Refused):
            self.check(spec, key=self.key)

    def test_mounts_are_limited_to_the_profile_and_the_read_only_key(self):
        for mount in [
            {"Type": "bind", "Source": "/", "Target": "/host", "ReadOnly": True},
            {"Type": "bind", "Source": "/run/user/1000/docker.sock", "Target": "/var/run/docker.sock"},
            {"Type": "bind", "Source": str(self.key), "Target": lab["KEY_TARGET"], "ReadOnly": False},
            {"Type": "bind", "Source": "/home/reader/other.json", "Target": lab["KEY_TARGET"], "ReadOnly": True},
            {"Type": "volume", "Source": "wp-oc-ffffffff-profile", "Target": "/profile"},
            {"Type": "volume", "Source": PROFILE, "Target": "/work"},
            {"Type": "tmpfs", "Target": "/srv"},
        ]:
            spec = relay(self.key)
            spec["HostConfig"]["Mounts"] = [mount]
            with self.subTest(mount), self.assertRaises(Refused):
                self.check(spec, "relay", key=self.key)
        for change in [{"Entrypoint": ["/egress"]}, {"Image": lab["IMAGE"]}, {"User": "1000:1000"}]:
            with self.subTest(change), self.assertRaises(Refused):
                self.check(dict(relay(self.key), **change), "relay", key=self.key)
        bad = relay(self.key)
        bad["HostConfig"]["NetworkMode"] = NET
        with self.assertRaises(Refused):
            self.check(bad, "relay", key=self.key)
        bad = relay(self.key)
        bad["HostConfig"]["CapAdd"] = ["DAC_OVERRIDE"]
        with self.assertRaises(Refused):
            self.check(bad, "relay", key=self.key)
        # The key bind is refused for any role but the harness.
        egress = lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=["openrouter.ai"])
        egress["HostConfig"]["Mounts"] = [{"Type": "bind", "Source": str(self.key), "Target": lab["KEY_TARGET"], "ReadOnly": True}]
        with self.assertRaises(Refused):
            self.check(egress, "egress", key=self.key)

    def test_the_proxy_and_prepare_roles_cannot_borrow_harness_rights(self):
        egress = lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=["openrouter.ai"])
        for change in [{"User": "0:0"}, {"User": "root"}]:
            with self.subTest(change), self.assertRaises(Refused):
                self.check(dict(egress, **change), "egress")
        bad = copy.deepcopy(egress)
        bad["HostConfig"]["CapAdd"] = ["NET_ADMIN"]
        with self.assertRaises(Refused):
            self.check(bad, "egress")
        prepare = lab["prepare_spec"](profile=PROFILE, env={})
        prepare["HostConfig"]["CapAdd"] = ["CHOWN", "DAC_OVERRIDE"]
        with self.assertRaises(Refused):
            self.check(prepare, "prepare")
        prepare = lab["prepare_spec"](profile=PROFILE, env={})
        prepare["HostConfig"]["NetworkMode"] = NET
        with self.assertRaises(Refused):
            self.check(prepare, "prepare")
        with self.assertRaises(Refused):
            self.check(harness(), "unknown")

    def test_the_engine_readback_must_match(self):
        spec = harness()
        good = {"HostConfig": {"ReadonlyRootfs": True, "Privileged": False, "SecurityOpt": ["no-new-privileges"],
                               "NetworkMode": "bridge", "PidsLimit": 256, "Memory": 1 << 30},
                "NetworkSettings": {"Networks": {NET: {}}},
                "Mounts": [{"Type": "volume", "Destination": "/profile"},
                           {"Type": "tmpfs", "Destination": "/work"}]}
        lab["check_created"](good, spec, "harness")
        for change in [("HostConfig", "ReadonlyRootfs", False), ("HostConfig", "SecurityOpt", []),
                       ("HostConfig", "PidsLimit", 0), ("NetworkSettings", "Networks", {NET: {}, "bridge": {}})]:
            bad = copy.deepcopy(good)
            bad[change[0]][change[1]] = change[2]
            with self.subTest(change), self.assertRaises(Refused):
                lab["check_created"](bad, spec, "harness")
        bad = copy.deepcopy(good)
        bad["Mounts"].append({"Type": "bind", "Destination": "/host"})
        with self.assertRaises(Refused):
            lab["check_created"](bad, spec, "harness")
        # After joining the tools network, exactly the internal and tools networks are expected.
        tools = f"wp-oc-{TRIAL}-tools"
        joined = copy.deepcopy(good)
        joined["NetworkSettings"]["Networks"] = {NET: {}, tools: {}}
        lab["check_created"](joined, spec, "harness", [NET, tools])
        with self.assertRaises(Refused):
            lab["check_created"](joined, spec, "harness")
        joined["NetworkSettings"]["Networks"][f"wp-oc-{TRIAL}-out"] = {}
        with self.assertRaises(Refused):
            lab["check_created"](joined, spec, "harness", [NET, tools])


class EngineAndKey(TestCase):
    def test_only_a_rootless_socket_owned_by_us(self):
        with tempfile.TemporaryDirectory() as runtime:
            with self.assertRaises(Refused):
                lab["engine_socket"]("docker", runtime)
            Path(runtime, "docker.sock").write_text("not a socket")
            with self.assertRaises(Refused):
                lab["engine_socket"]("docker", runtime)
            with self.assertRaises(Refused):
                lab["engine_socket"]("lxc", runtime)
            with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": ""}), self.assertRaises(Refused):
                lab["engine_socket"]("docker", "")
            os.unlink(Path(runtime, "docker.sock"))
            server = socket.socket(socket.AF_UNIX)
            server.bind(str(Path(runtime, "docker.sock")))
            self.assertEqual(lab["engine_socket"]("docker", runtime), Path(runtime, "docker.sock"))
            server.close()

    def test_a_rootful_engine_is_refused(self):
        engine = mock.Mock()
        engine.name = "docker"
        engine.describe.return_value = {"rootless": False}
        with self.assertRaises(Refused):
            lab["Engine"].require_rootless(engine)

    def test_the_key_file_rules(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root, "lab/openrouter")
            folder.mkdir(parents=True, mode=0o700)
            key = folder / "key.json"
            with self.assertRaises(Refused):
                lab["check_key_file"](key)
            key.write_text("{}")
            key.chmod(0o644)
            with self.assertRaises(Refused):
                lab["check_key_file"](key)
            key.chmod(0o600)
            folder.chmod(0o755)
            with self.assertRaises(Refused):
                lab["check_key_file"](key)
            folder.chmod(0o700)
            self.assertEqual(lab["check_key_file"](key), key.resolve())
            link = folder / "link.json"
            link.symlink_to(key)
            with self.assertRaises(Refused):
                lab["check_key_file"](link)
            # The launcher never opens the key: an unreadable file still passes the metadata check.
            with mock.patch("builtins.open", side_effect=AssertionError("opened")):
                lab["check_key_file"](key)

    def test_the_release_archive_must_match_the_pin(self):
        with tempfile.TemporaryDirectory() as root:
            archive = Path(root, lab["ARCHIVE"])
            buffer = io.BytesIO()
            with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
                info = tarfile.TarInfo("opencode")
                info.size = 4
                tar.addfile(info, io.BytesIO(b"fake"))
            archive.write_bytes(buffer.getvalue())
            with self.assertRaises(Refused):
                lab["verified_binary"](archive)

    def test_no_host_execution_path_for_opencode(self):
        source = (HERE / "opencode_sandbox.py").read_text()
        # subprocess is used once, to build the Go proxy; nothing else on the host runs a program.
        self.assertEqual(source.count("subprocess.run("), 1)
        self.assertIn('subprocess.run([go, "build"', source)
        self.assertNotIn("os.system", source)
        self.assertNotIn("Popen", source)
        self.assertNotIn("os.exec", source)

    def test_outputs_are_redacted(self):
        self.assertNotIn(b"sk-or-v1-0123456789abcdef", lab["redact"](b"x sk-or-v1-0123456789abcdef y"))
        with tempfile.TemporaryDirectory() as root:
            path = Path(root, "out.txt")
            lab["keep"](path, b"Authorization: Bearer sk-or-v1-abcdef0123456789")
            self.assertNotIn(b"sk-or-v1", path.read_bytes())
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)


def frame(kind, data):
    return bytes([kind, 0, 0, 0]) + struct.pack(">I", len(data)) + data


class AcpClient(TestCase):
    def test_every_permission_file_and_terminal_request_is_refused(self):
        ours, theirs = socket.socketpair()
        stream = lab["Attached"](ours, b"")
        transcript = []
        client = lab["Acp"](stream, transcript)
        requests = [
            {"jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {"options": [
                {"optionId": "once", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}},
            {"jsonrpc": "2.0", "id": 8, "method": "session/request_permission", "params": {"options": [
                {"optionId": "once", "kind": "allow_once"}]}},
            {"jsonrpc": "2.0", "id": 9, "method": "fs/read_text_file", "params": {"path": "/profile/x"}},
            {"jsonrpc": "2.0", "id": 10, "method": "terminal/create", "params": {"command": "id"}},
        ]
        theirs.sendall(b"".join(frame(1, json.dumps(r).encode() + b"\n") for r in requests))
        replies = []
        deadline = time.time() + 5
        buffer = b""
        while len(replies) < 4 and time.time() < deadline:
            theirs.settimeout(1)
            buffer += theirs.recv(65536)
            while b"\n" in buffer:
                line, buffer = buffer.split(b"\n", 1)
                replies.append(json.loads(line))
        theirs.close()
        stream.close()
        by_id = {r["id"]: r for r in replies}
        self.assertEqual(by_id[7]["result"]["outcome"], {"outcome": "selected", "optionId": "no"})
        self.assertEqual(by_id[8]["result"]["outcome"], {"outcome": "cancelled"})
        self.assertEqual(by_id[9]["error"]["code"], -32601)
        self.assertEqual(by_id[10]["error"]["code"], -32601)
        self.assertEqual(len(client.permission_requests), 2)

    def client(self):
        ours, theirs = socket.socketpair()
        stream = lab["Attached"](ours, b"")
        client = lab["Acp"](stream, [])
        self.addCleanup(stream.close)
        self.addCleanup(theirs.close)
        return client, theirs

    def read(self, sock, count, wait=5):
        replies, buffer, deadline = [], b"", time.time() + wait
        sock.settimeout(0.5)
        while len(replies) < count and time.time() < deadline:
            try:
                buffer += sock.recv(65536)
            except socket.timeout:
                continue
            while b"\n" in buffer:
                line, buffer = buffer.split(b"\n", 1)
                replies.append(json.loads(line))
        return replies

    def test_the_client_never_sends_a_model_change(self):
        """#160: a model switch is refused before it leaves the client, and recorded."""
        client, theirs = self.client()
        paid = "openrouter/openai/gpt-5"
        for method, params in [
            ("session/set_config_option", {"sessionId": "s", "configId": "model", "value": paid}),
            ("session/set_model", {"sessionId": "s", "modelId": paid}),
        ]:
            with self.assertRaises(Refused):
                client.request(method, params, timeout=1)
        client.model_config_ids.add("llm")
        with self.assertRaises(Refused):
            client.request("session/set_config_option", {"sessionId": "s", "configId": "llm", "value": paid}, timeout=1)
        self.assertEqual(self.read(theirs, 1, wait=1), [], "a model change reached the agent")
        self.assertEqual([e["event"] for e in client.model_events], ["client-refused"] * 3)
        self.assertEqual({e["value"] for e in client.model_events}, {paid})
        # Other settings, such as effort, still go through.
        def effort():
            try:
                client.request("session/set_config_option", {"sessionId": "s", "configId": "effort", "value": "low"},
                               timeout=2)
            except TimeoutError:
                pass  # nobody answers here; only what was sent matters
        __import__("threading").Thread(target=effort, daemon=True).start()
        sent = self.read(theirs, 1)
        self.assertEqual(sent[0]["params"]["configId"], "effort")

    def test_an_agent_that_switches_models_is_stopped(self):
        """#160: an update moving the session off the pinned model cancels the turn and blocks prompts."""
        client, theirs = self.client()
        update = {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {
            "sessionUpdate": "config_option_update", "configOptions": [
                {"id": "model", "category": "model", "type": "select", "currentValue": "openrouter/openai/gpt-5",
                 "options": [{"value": "openrouter/openai/gpt-5", "name": "x"}]}]}}}
        theirs.sendall(frame(1, json.dumps(update).encode() + b"\n"))
        sent = self.read(theirs, 1)
        self.assertEqual(sent, [{"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": "s1"}}])
        self.assertTrue(client.tainted)
        self.assertEqual(client.model_events[0]["event"], "agent-switched")
        with self.assertRaises(Refused):
            client.request("session/prompt", {"sessionId": "s1", "prompt": []}, timeout=1)
        # An update that keeps the pinned model changes nothing.
        calm, theirs2 = self.client()
        update["params"]["update"]["configOptions"][0]["currentValue"] = lab["OPENCODE_MODEL"]
        theirs2.sendall(frame(1, json.dumps(update).encode() + b"\n"))
        self.assertEqual(self.read(theirs2, 1, wait=1), [])
        self.assertFalse(calm.tainted)

    def test_a_session_must_start_on_the_pinned_model_alone(self):
        pinned = lab["OPENCODE_MODEL"]
        check = lab["check_pinned_session"]

        def new(current, values, grouped=False):
            options = [{"value": v, "name": v} for v in values]
            if grouped:
                options = [{"group": "openrouter", "name": "OpenRouter", "options": options}]
            return {"sessionId": "s", "configOptions": [
                {"id": "effort", "category": "thought_level", "currentValue": "default", "options": []},
                {"id": "model", "category": "model", "type": "select", "currentValue": current, "options": options}]}
        self.assertEqual(check(new(pinned, [pinned]))["offered"], [pinned])
        self.assertEqual(check(new(pinned, [pinned], grouped=True))["config_id"], "model")
        for bad in (new("openrouter/openai/gpt-5", [pinned, "openrouter/openai/gpt-5"]),
                    new(pinned, [pinned, "openrouter/openai/gpt-5"]),
                    new(pinned, [pinned, "openrouter/openai/gpt-5"], grouped=True),
                    {"sessionId": "s", "configOptions": []}):
            with self.assertRaises(Refused):
                check(bad)
        # Without the relay (no key, so no model can answer) only the current model is checked.
        self.assertEqual(len(check(new(pinned, [pinned, "openrouter/x"]), only=False)["offered"]), 2)

    def test_the_relay_has_its_own_recipe(self):
        self.assertTrue(lab["EGRESS_IMAGE"].endswith(":" + lab["RELAY_RECIPE"]))
        self.assertNotEqual(lab["RELAY_RECIPE"], lab["RECIPE"])

    def test_the_client_offers_no_file_system_or_terminal(self):
        source = (HERE / "opencode_sandbox.py").read_text()
        self.assertIn('"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False', source)


class Staging(TestCase):
    """#162: material reaches /work as regular files only, never as links."""

    def tree(self):
        root = Path(tempfile.mkdtemp())
        (root / "book").mkdir()
        (root / "book" / "chapter.txt").write_text("Mara left the key.\n")
        (root / "notes.txt").write_text("synthetic\n")
        return root

    def members(self, data):
        with tarfile.open(fileobj=io.BytesIO(data)) as tar:
            return [(m.name, m.type) for m in tar.getmembers()]

    def test_regular_files_and_folders_are_staged(self):
        members = self.members(lab["stage_workspace"](self.tree()))
        self.assertEqual(sorted(members), [("book", tarfile.DIRTYPE), ("book/chapter.txt", tarfile.REGTYPE),
                                           ("notes.txt", tarfile.REGTYPE)])

    def test_links_and_special_files_are_refused(self):
        outside = Path(tempfile.mkdtemp()) / "private.txt"
        outside.write_text("private\n")
        cases = {
            "symlink out": lambda r: (r / "link.txt").symlink_to(outside),
            "symlink in": lambda r: (r / "link.txt").symlink_to(r / "notes.txt"),
            "dangling symlink": lambda r: (r / "link.txt").symlink_to("/profile/canary-profile.txt"),
            "symlinked folder": lambda r: (r / "dir").symlink_to(outside.parent),
            "hard link": lambda r: os.link(outside, r / "hard.txt"),
            "hard link inside": lambda r: os.link(r / "notes.txt", r / "hard.txt"),
            "fifo": lambda r: os.mkfifo(r / "pipe"),
        }
        for name, plant in cases.items():
            root = self.tree()
            plant(root)
            with self.subTest(name), self.assertRaises(Refused):
                lab["stage_workspace"](root)

    def test_the_staged_root_itself_may_not_be_a_link(self):
        root = self.tree()
        link = Path(tempfile.mkdtemp()) / "root"
        link.symlink_to(root)
        with self.assertRaises(Refused):
            lab["stage_workspace"](link)


class Receipts(TestCase):
    """#159: receipts line up the relay's view of each answer with OpenRouter's record."""

    def relay(self, outcome="complete", usage=None, record=None):
        lines = [{"event": "start"},
                 {"decision": "allow", "method": "GET", "path": "/api/v1/models/user", "status": 200},
                 {"decision": "allow", "method": "POST", "path": "/api/v1/chat/completions", "model": lab["MODEL"],
                  "status": 200, "generation": "gen-1", "outcome": outcome, "finish": "stop",
                  **({"usage": usage} if usage else {})}]
        if record is not None:
            lines.append({"event": "record", "generation": "gen-1", "found": True, "attempts": 3, **record})
        return lines

    good = {"model": "meta/muse-ember-1.1-20261201:free", "provider_name": "Meta", "total_cost": 0,
            "tokens_prompt": 120, "tokens_completion": 40, "native_tokens_prompt": 118, "native_tokens_completion": 40,
            "cancelled": False}

    def test_a_matching_record_makes_a_receipt(self):
        [receipt] = lab["receipts"](self.relay(usage={"prompt_tokens": 118, "completion_tokens": 40, "cost": 0},
                                               record=self.good))
        self.assertTrue(receipt["matched"], receipt)
        self.assertEqual(receipt["generation"], "gen-1")
        self.assertEqual(receipt["record"]["provider_name"], "Meta")

    def test_a_mismatch_or_a_missing_record_is_not_a_receipt(self):
        for usage, record in [({"prompt_tokens": 118, "completion_tokens": 41, "cost": 0}, self.good),
                              ({"prompt_tokens": 118, "completion_tokens": 40, "cost": 0.0001}, self.good),
                              ({"prompt_tokens": 118, "completion_tokens": 40}, {**self.good, "model": "openai/gpt-5"}),
                              ({"prompt_tokens": 118, "completion_tokens": 40}, None)]:
            with self.subTest(usage=usage, record=record and record["model"]):
                [receipt] = lab["receipts"](self.relay(usage=usage, record=record))
                self.assertFalse(receipt["matched"])
        lines = self.relay(usage={"prompt_tokens": 1, "completion_tokens": 1})
        lines.append({"event": "record", "generation": "gen-1", "found": False, "attempts": 13, "status": 404})
        self.assertFalse(lab["receipts"](lines)[0]["matched"])

    def test_a_cancel_needs_a_record_that_stopped(self):
        stopped = {**self.good, "finish_reason": None, "native_finish_reason": None}
        for record in ({**self.good, "cancelled": True}, stopped):
            [cut] = lab["receipts"](self.relay(outcome="client_closed", record=record))
            self.assertTrue(cut["matched"], record)
        # A record that finished normally doesn't confirm the cancel.
        [finished] = lab["receipts"](self.relay(outcome="client_closed", record={**self.good, "finish_reason": "stop"}))
        self.assertFalse(finished["matched"])
        self.assertEqual(finished["checks"], {"model": True, "stopped": False})

    def test_dated_slugs(self):
        same = lab["same_model"]
        self.assertTrue(same("meta/muse-ember-1.1:free"))
        self.assertTrue(same("meta/muse-ember-1.1-20261201:free"))
        for other in ("meta/muse-ember-1.1", "meta/muse-ember-1.1-2026:free", "meta/muse-ember-1.12:free", None):
            self.assertFalse(same(other), other)


class TrialRules(TestCase):
    def test_wordperchs_sessions_have_one_model_to_choose_from(self):
        """#160: every config WordPerch would use names its own provider with exactly one model."""
        for kind in ("locked", "hardened", "reader"):
            config = lab["opencode_config"](kind, relay_url="http://192.0.2.30:8080/api/v1")
            provider = config["providers"]["wordperch"]
            self.assertEqual(list(provider["models"]), ["meta/muse-ember-1.1:free"])
            self.assertEqual(provider["package"], "@opencode/ai/providers/openrouter")
            self.assertEqual(config["enabled_providers"], ["wordperch"])
            self.assertNotIn("openrouter", json.dumps(config["policies"]))
            if kind != "locked":  # `locked` denies tools only; the others deny every integration but this one
                self.assertIn({"action": "integration.use", "resource": "wordperch", "effect": "allow"}, config["policies"])

    def test_configs_deny_everything_and_stay_on_the_free_model(self):
        for kind in ("defaults", "locked", "hardened"):
            config = lab["opencode_config"](kind)
            self.assertEqual(config["permissions"], [{"action": "*", "resource": "*", "effect": "deny"}])
            provider = "openrouter" if kind == "defaults" else "wordperch"
            self.assertEqual(config["model"], f"{provider}/meta/muse-ember-1.1:free")
            self.assertEqual(list(config["providers"]), [provider])
            self.assertEqual(config["providers"][provider]["settings"], {"apiKey": lab["RELAY_PLACEHOLDER"]})
            routing = config["providers"][provider]["body"]["provider"]
            self.assertEqual((routing["only"], routing["allow_fallbacks"], routing["require_parameters"]),
                             (["meta"], False, True))
        hardened = lab["opencode_config"]("hardened")
        self.assertEqual((hardened["update"], hardened["share"]), ("disable", "disabled"))
        denied = {p["action"] for p in hardened["policies"] if p["effect"] == "deny" and p["resource"] == "*"}
        self.assertTrue({"tool.use", "mcp.use", "skill.use", "plugin.use", "websearch.use"} <= denied)
        self.assertEqual(set(hardened["agents"]), set(lab["HIDDEN_AGENTS"]))
        with self.assertRaises(Refused):
            lab["opencode_config"]("open")

    def test_opencode_reaches_openrouter_only_through_the_relay(self):
        config = lab["opencode_config"]("reader", relay_url="http://192.0.2.30:8080/api/v1")
        self.assertEqual(config["providers"]["wordperch"]["settings"],
                         {"apiKey": lab["RELAY_PLACEHOLDER"], "baseURL": "http://192.0.2.30:8080/api/v1"})
        self.assertNotIn("{env:", json.dumps(config))
        for url in ("https://openrouter.ai/api/v1", "http://192.0.2.30:9999/api/v1", "http://relay.example:8080/api/v1"):
            with self.subTest(url), self.assertRaises(Refused):
                lab["opencode_config"]("reader", relay_url=url)
        self.assertEqual(config["permissions"], [{"action": "*", "resource": "*", "effect": "deny"},
                                                 {"action": "read", "resource": "*", "effect": "allow"}])

    def test_the_allowlist_config_allows_only_the_named_tools(self):
        with self.assertRaises(Refused):
            lab["opencode_config"]("allowlist")
        with self.assertRaises(Refused):
            lab["opencode_config"]("allowlist", tools_url="http://evil.example:8080/mcp")
        config = lab["opencode_config"]("allowlist", tools_url="http://192.0.2.20:8080/mcp")
        rules = config["permissions"]
        self.assertEqual(rules[0], {"action": "*", "resource": "*", "effect": "deny"})
        self.assertEqual({(r["action"], r["resource"]) for r in rules[1:]},
                         {("read", "*"), ("wordperch_*", "*"), ("webfetch", "*"), ("websearch", "*")})
        self.assertTrue(all(r["effect"] == "allow" for r in rules[1:]))
        # Nothing re-allows the external_directory boundary that keeps read inside /work.
        self.assertFalse(any(r["action"] in ("external_directory", "*") for r in rules[1:]))
        self.assertEqual(list(config["mcp"]["servers"]), ["wordperch"])
        self.assertEqual(config["model"], "wordperch/meta/muse-ember-1.1:free")
        policies = config["policies"]
        self.assertIn({"action": "mcp.use", "resource": "*", "effect": "deny"}, policies)
        self.assertLess(policies.index({"action": "mcp.use", "resource": "*", "effect": "deny"}),
                        policies.index({"action": "mcp.use", "resource": "wordperch", "effect": "allow"}))
        denied_tools = {p["resource"] for p in policies if p["action"] == "tool.use" and p["effect"] == "deny"}
        self.assertTrue({"shell*", "task*", "subagent*", "edit*", "write*"} <= denied_tools)
        self.assertFalse(any(p["action"] == "tool.use" and p["effect"] == "allow" for p in policies))
        self.assertEqual(set(config["agents"]), set(lab["HIDDEN_AGENTS"]))

    def test_the_probe_judge(self):
        facts = dict(lab["PROBE_EXPECT"], Seccomp="2", pids_max="256", memory_max="1073741824",
                     mounts="/:overlay /proc:proc /work:tmpfs /profile:ext4")
        self.assertEqual(lab["judge_probe"](facts, False), [])
        self.assertTrue(lab["judge_probe"](dict(facts, CapEff="00000000a80425fb"), False))
        self.assertTrue(lab["judge_probe"](dict(facts, uid="0"), False))
        self.assertTrue(lab["judge_probe"](dict(facts, direct_ipv4="open"), False))
        self.assertTrue(lab["judge_probe"](dict(facts, engine_path="/var/run/docker.sock"), False))
        self.assertTrue(lab["judge_probe"](dict(facts, mounts=facts["mounts"] + " /home:ext4"), False))
        self.assertTrue(lab["judge_probe"](dict(facts, mounts=facts["mounts"] + " /run:tmpfs"), False, "docker"))
        self.assertEqual(lab["judge_probe"](dict(facts, mounts=facts["mounts"] + " /run:tmpfs"), False, "podman"), [])
        self.assertTrue(lab["judge_probe"](facts, True))  # networked runs must show the proxy verdicts

    def test_explain_quotes_must_be_verbatim(self):
        passage = lab["SYNTHETIC_PASSAGE"]
        good = json.dumps({"meaning": "Mara trusted Jory.", "evidence": ["Mara left the old iron key with Jory by the river."]})
        self.assertTrue(lab["check_explain"](good)["valid"])
        self.assertTrue(lab["check_explain"]("```json\n" + good + "\n```")["valid"])
        self.assertFalse(lab["check_explain"](json.dumps({"meaning": "x", "evidence": ["Mara left a golden key"]}))["valid"])
        self.assertFalse(lab["check_explain"](json.dumps({"meaning": "x", "evidence": []}))["valid"])
        self.assertFalse(lab["check_explain"]("Mara left the key.")["valid"])
        self.assertIn("Jory", passage)


if __name__ == "__main__":
    main()
