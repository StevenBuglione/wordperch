"""Offline checks for the sandboxed OpenCode launcher (#157). No engine, network or key needed.

    python3 -I tools/dev/test_opencode_sandbox.py
"""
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


def harness(key=None, network=NET, env=PROXY):
    return lab["harness_spec"](network=network, profile=PROFILE, env=env, cmd=["acp"], key=key)


class SandboxGate(TestCase):
    def setUp(self):
        self.key = Path("/home/reader/.local/state/wordperch/lab/openrouter/key.json")

    def check(self, spec, role="harness", key=None):
        lab["check_spec"](spec, role, TRIAL, key)

    def test_the_launcher_specs_pass(self):
        self.check(harness(self.key), key=self.key)
        self.check(harness(network="none", env={}))
        self.check(lab["egress_spec"](network=f"wp-oc-{TRIAL}-out", allow=["openrouter.ai"]), "egress")
        self.check(lab["prepare_spec"](profile=PROFILE, env={}), "prepare")

    def test_every_missing_sandbox_property_is_refused(self):
        def mutate(path, value):
            spec = harness(self.key)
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
            "extra cap": (("HostConfig", "CapAdd"), ["SETUID", "SYS_ADMIN"]),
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
            spec = harness(self.key)
            spec["HostConfig"]["Mounts"] = [mount]
            with self.subTest(mount), self.assertRaises(Refused):
                self.check(spec, key=self.key)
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
        spec = harness(self.key)
        good = {"HostConfig": {"ReadonlyRootfs": True, "Privileged": False, "SecurityOpt": ["no-new-privileges"],
                               "NetworkMode": "bridge", "PidsLimit": 256, "Memory": 1 << 30},
                "NetworkSettings": {"Networks": {NET: {}}},
                "Mounts": [{"Type": "volume", "Destination": "/profile"},
                           {"Type": "bind", "Destination": lab["KEY_TARGET"]},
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

    def test_the_client_offers_no_file_system_or_terminal(self):
        source = (HERE / "opencode_sandbox.py").read_text()
        self.assertIn('"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False', source)


class TrialRules(TestCase):
    def test_configs_deny_everything_and_stay_on_the_free_model(self):
        for kind in ("defaults", "locked", "hardened"):
            config = lab["opencode_config"](kind)
            self.assertEqual(config["permissions"], [{"action": "*", "resource": "*", "effect": "deny"}])
            self.assertEqual(config["model"], "openrouter/meta/muse-ember-1.1:free")
            self.assertEqual(config["providers"]["openrouter"]["settings"]["apiKey"], "{env:WP_OPENROUTER_KEY}")
            routing = config["providers"]["openrouter"]["body"]["provider"]
            self.assertEqual((routing["only"], routing["allow_fallbacks"], routing["require_parameters"]),
                             (["meta"], False, True))
        hardened = lab["opencode_config"]("hardened")
        self.assertEqual((hardened["update"], hardened["share"]), ("disable", "disabled"))
        denied = {p["action"] for p in hardened["policies"] if p["effect"] == "deny" and p["resource"] == "*"}
        self.assertTrue({"tool.use", "mcp.use", "skill.use", "plugin.use", "websearch.use"} <= denied)
        self.assertEqual(set(hardened["agents"]), set(lab["HIDDEN_AGENTS"]))
        with self.assertRaises(Refused):
            lab["opencode_config"]("open")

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
