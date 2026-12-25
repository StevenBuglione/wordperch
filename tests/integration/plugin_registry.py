#!/usr/bin/env python3
"""Publish, sign, browse, install and update a plugin with the standard OCI tools (#307).

Starts a disposable registry on this machine, publishes two Greeter versions and the reviewed shelf with wkg, the
catalog with oras and every signature with cosign, then installs them through the server's own plugin host. Keys are
made for the run and thrown away. Nothing leaves the machine and no registry account is used.

  nix shell --inputs-from . nixpkgs#cosign nixpkgs#distribution nixpkgs#oras nixpkgs#wkg \\
    --command python3 tests/integration/plugin_registry.py
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
CATALOG = "application/vnd.wordperch.plugin.catalog.v1+json"
SHELF = ROOT / "plugins/shelf"
TOOLS = ("cosign", "oras", "registry", "wkg")


def run(*command, env, cwd=None):
    done = subprocess.run([str(part) for part in command], env=env, cwd=cwd, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{' '.join(map(str, command))}\n{done.stdout}{done.stderr}")
    return done.stdout


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def plugin_tool(*command):
    return run(ROOT / "tools/dev/cargo", "run", "-q", "--manifest-path", ROOT / "plugins/Cargo.toml",
               "--bin", "wordperch-plugin", "--", *command, env=os.environ)


def without_manifest(package):
    """The component as it was before `wordperch-plugin pack` appended its manifest section."""
    name = package.rindex(b"wordperch-plugin{")
    start = package.rindex(b"\0", 0, name)
    return package[:start]


def greeter(folder, version):
    source = ROOT / f"plugins/fixtures/greeter-v{version}"
    manifest = json.loads((source / "plugin.json").read_text())
    manifest["author"] = "Example"
    (folder / "plugin.json").write_text(json.dumps(manifest))
    (folder / "component.wasm").write_bytes(without_manifest((source / f"greeter-v{version}.wasm").read_bytes()))
    package = folder / f"greeter-v{version}.wasm"
    plugin_tool("pack", folder / "component.wasm", folder / "plugin.json", package)
    return package


def start_registry(folder, port, env):
    config = folder / "registry.yml"
    config.write_text(json.dumps({
        "version": 0.1, "log": {"level": "error"}, "http": {"addr": f"127.0.0.1:{port}"},
        "storage": {"delete":{"enabled": True}, "filesystem": {"rootdirectory": str(folder / "registry")}},
    }))
    server = subprocess.Popen(["registry", "serve", config], env=env, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL)
    for _ in range(600):
        if server.poll() is not None:
            sys.exit(f"Local Distribution exited with status {server.returncode}")
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/v2/", timeout=1).close()
            return server
        except OSError:
            time.sleep(0.05)
    server.kill()
    sys.exit("the registry didn't start")


def release_channel(folder, host, env, listed, native, sign):
    def document(name, kind, role, data):
        filename = f"{name}.json"
        repository = f"example/{name}"
        (folder / filename).write_bytes(data)
        out = run("oras", "push", "--plain-http", "--format", "json", "--artifact-type", kind,
                  f"{host}/{repository}:beta", f"{filename}:{kind}", env=env, cwd=folder)
        digest = json.loads(out)["digest"]
        sign(repository, digest, role)
        return {"repository": repository, "digest": digest}

    clock = int(time.time())
    (folder / "clock").write_text(str(clock))
    pin, file = listed.split("=", 1)
    repository, digest = pin.split("@")
    inputs = {"namespace": "example", "revision": 1, "minimumHost": "0.1.0", "platforms": ["wasm"],
              "package": {"repository": repository, "digest": digest}}
    (folder / "inputs.json").write_text(json.dumps(inputs))
    descriptor = folder / "wikipedia.json"
    plugin_tool("release", "prepare", folder / "inputs.json", file, descriptor)
    plugin_tool("release", "check", descriptor, file)
    body = descriptor.read_bytes()
    release = document("release", "application/vnd.wordperch.plugin.release.v1+json", "publisher", body)
    stamp = "1" * 64
    checks = [{"check": name, "status": "passed"} for name in ["manifest", "contract", "facts@1"]]
    statement = {
        "_type": "https://in-toto.io/Statement/v1", "predicateType": "https://wordperch.org/qualification/v1",
        "subject": [{"name": "wikipedia", "digest": {"sha256": hashlib.sha256(body).hexdigest()}}],
        "predicate": {"issuedAt": clock - 60, "expiresAt": clock + 7200, "host": stamp, "sdk": stamp, "platform": "wasm",
                      "runner": stamp, "policy": stamp, "outcomes": checks},
    }
    evidence = document("qualification", "application/vnd.in-toto+json", "verifier", json.dumps(statement).encode())
    channel = {
        "namespace": "example", "channel": "beta", "serial": 3, "issuedAt": clock - 90, "expiresAt": clock + 7400,
        "plugins": [{"id": "wikipedia", "release": release, "evidence": [{"platform": "wasm", "statement": evidence}]}],
    }
    pin, file = native.split("=", 1)
    repository, digest = pin.split("@")
    recipe = document("instructions", "application/vnd.wordperch.agent.recipe.v1+json",
                      "publisher", (ROOT / "crates/agents/recipes/codex.json").read_bytes())
    scenario = {"name": "conversation", "operation": "conversation", "initial": [{"write": "initialize"}],
                "steps": [{"send": {"line": json.dumps({"id": 1, "result": {}})},
                           "expect": [{"write": "initialized"}, {"write": "account/read"}]}]}
    suite = document("scenarios", "application/vnd.wordperch.plugin.scenarios.v1+json", "publisher",
                     json.dumps({"scenarios": [scenario]}).encode())
    inputs.update(package={"repository": repository, "digest": digest},
                  platforms=["linux-amd64"], suite=suite, recipe=recipe)
    (folder / "native.json").write_text(json.dumps(inputs))
    descriptor = folder / "adapter.json"
    plugin_tool("release", "prepare", folder / "native.json", file, descriptor)
    plugin_tool("release", "check", descriptor, file)
    body = descriptor.read_bytes()
    release = document("adapter-release", "application/vnd.wordperch.plugin.release.v1+json", "publisher", body)
    native_checks = ["manifest", "contract", "agent-harness@1", "local-build", "isolation", "sign-in-cancel",
                     "model-list", "stream", "stop", "tool-refusal", "duplex", "interrupt", "reconnect", "publisher-suite"]
    statement["subject"] = [{"name": "wordperch-codex", "digest": {"sha256": hashlib.sha256(body).hexdigest()}}]
    statement["predicate"].update(helpers=stamp, platform="linux-amd64",
                                  outcomes=[{"check": name, "status": "passed"} for name in native_checks])
    proof = document("fixture-proof", "application/vnd.in-toto+json", "verifier", json.dumps(statement).encode())
    channel["plugins"].append({"id": "wordperch-codex", "release": release,
                               "evidence": [{"platform": "linux-amd64", "statement": proof}]})
    selection = document("selection", "application/vnd.wordperch.plugin.channel.v2+json", "other", json.dumps(channel).encode())
    (folder / "selection.digest").write_text(selection["digest"])


def wikipedia_candidate(folder):
    supplied = os.environ.get("WORDPERCH_TEST_WIKIPEDIA")
    packed = Path(supplied) if supplied else SHELF / "wikipedia.wasm"
    original = packed.read_bytes()
    if original != (SHELF / "wikipedia.wasm").read_bytes():
        raise ValueError("The independent pilot no longer matches the shipped component")
    marker = b"wordperch-plugin{"
    start = original.rindex(marker) + len(marker) - 1
    manifest = json.JSONDecoder().raw_decode(original[start:].decode())[0]
    major, minor, patch = map(int, manifest["version"].split("."))
    manifest["version"] = f"{major}.{minor}.{patch + 1}"
    (folder / "wikipedia-update.json").write_text(json.dumps(manifest))
    (folder / "wikipedia-module.wasm").write_bytes(without_manifest(original))
    package = folder / "wikipedia-next.wasm"
    plugin_tool("pack", folder / "wikipedia-module.wasm", folder / "wikipedia-update.json", package)
    return package


def publish(folder, host, env):
    for name in ("publisher", "other", "verifier", "retired", "community"):
        run("cosign", "generate-key-pair", "--output-key-prefix", name, env=env, cwd=folder)
    run("cosign", "signing-config", "create", "--out", "offline.json", env=env, cwd=folder)

    def sign(repository, digest, role="publisher"):
        run("cosign", "sign", "--yes", "--key", f"{role}.key", "--signing-config", "offline.json",
            "--allow-http-registry", f"{host}/{repository}@{digest}", env=env, cwd=folder)

    def upload(repository, version, package, role="publisher"):
        out = run("wkg", "oci", "push", "--insecure", host, f"{host}/{repository}:{version}", package, env=env)
        digest = next(line.split()[-1] for line in out.splitlines() if line.startswith("digest:"))
        sign(repository, digest, role)
        return f"{repository}@{digest}={package}"

    listed = [upload("example/plugins/greeter", f"{v}.0.0", greeter(folder, v)) for v in (1, 2)]
    plugin_tool("catalog", "Example plugins", folder / "catalog.json", *listed)
    sample = os.environ.get("WORDPERCH_TEST_COMMUNITY")
    example = Path(sample) if sample else ROOT / "plugins/samples/hello-provider/hello-provider.wasm"
    community = upload("example/community/provider", "test", example, "community")
    plugin_tool("catalog", "Community", folder / "community.json", "--publisher", "Sample publisher", community)
    shelf = json.loads((SHELF / "shelf.json").read_text())
    packages = [upload("example/shelf/" + item["id"], "test", SHELF / item["file"]) for item in shelf["items"]]
    wikipedia = next(item for item in packages if item.startswith("example/shelf/wikipedia@"))
    native = next(item for item in packages if item.startswith("example/shelf/wordperch-codex@"))
    release_channel(folder, host, env, wikipedia, native, sign)
    plugin_tool("catalog", "Shelf", folder / "shelf.json", "--publisher", "WordPerch", *packages)
    trial = upload("example/pilot/wikipedia", "test", wikipedia_candidate(folder))
    plugin_tool("catalog", "Independent pilot", folder / "pilot.json", trial)
    catalogs = {"example/plugins": "catalog.json", "example/unsigned": "catalog.json", "example/shelf": "shelf.json",
                "example/pilot": "pilot.json", "example/community": "community.json"}
    for repository, filename in catalogs.items():
        out = run("oras", "push", "--plain-http", "--format", "json", "--artifact-type", CATALOG,
                  f"{host}/{repository}:latest", f"{filename}:{CATALOG}", env=env, cwd=folder)
        if repository != "example/unsigned":
            sign(repository, json.loads(out)["digest"], "community" if repository == "example/community" else "publisher")


def promotion(folder, host, env, live, tool):
    mirror_root = folder / "mirror"
    mirror_root.mkdir()
    port = free_port()
    target = f"127.0.0.1:{port}"
    registry = start_registry(mirror_root, port, env)
    try:
        stamp = "1" * 64
        policy = folder / "trust.json"
        state = folder / "state.json"
        trust = {
            "namespace": "example", "channel": "beta", "minimumSerial": 3, "maximumAge": 8000,
            "host": stamp, "sdk": stamp, "policy": stamp, "runner": stamp,
            "targets": [{"plugin": "wikipedia", "platform": "wasm"},
                        {"plugin": "wordperch-codex", "platform": "linux-amd64", "helpers": stamp}],
            "publishers": [live["WORDPERCH_LIVE_KEY"]], "curators": [live["WORDPERCH_LIVE_OTHER_KEY"]],
            "verifiers": [live["WORDPERCH_LIVE_VERIFIER"]],
        }
        policy.write_text(json.dumps(trust))
        args = [tool, "--host", ROOT, "--source", host, "--mirror", target, "--tag", "beta",
                "--repository", "example/selection", "--record", state, "--policy", policy,
                "--digest", (folder / "selection.digest").read_text()]
        subprocess.run(args, check=True)
        initial = state.read_bytes()
        saved = json.loads(initial)
        if len(saved["objects"]) != 8 or saved["serial"] != 3:
            raise RuntimeError("Incomplete mirror")
        test = (ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-plugins", "--test", "oci_live",
                "--run-ignored", "only", "-E", "test(channel_)")
        isolated = live | {"WORDPERCH_LIVE_REGISTRY": target}
        subprocess.run(test, cwd=ROOT, env=isolated, check=True)
        state.write_text(json.dumps(saved | {"serial": 4}))
        if subprocess.run(args, capture_output=True).returncode == 0:
            raise RuntimeError("Serial rollback succeeded")
        state.write_bytes(initial)
        lost = next(obj for obj in saved["objects"] if obj.startswith("example/qualification@"))
        run("oras", "manifest", "delete", "--force", "--plain-http", target + "/" + lost, env=env)
        if subprocess.run(test, env=isolated, capture_output=True).returncode == 0:
            raise RuntimeError("Missing evidence was accepted")
        subprocess.run(args, check=True)
        if state.read_bytes() != initial:
            raise RuntimeError("Restored a different release")
        print("Restored a collected proof from the origin and verified the same checkpoint")
    finally:
        registry.terminate()
        registry.wait()


def main():
    missing = [tool for tool in TOOLS if not shutil.which(tool)]
    if missing:
        sys.exit(f"not found: {', '.join(missing)}\n{__doc__}")
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary)
        env = {"PATH": os.environ["PATH"], "HOME": temporary, "COSIGN_PASSWORD": ""}
        port = free_port()
        server = start_registry(folder, port, env)
        try:
            host = f"127.0.0.1:{port}"
            publish(folder, host, env)
            live = os.environ | {
                "WORDPERCH_LIVE_REGISTRY": host,
                "WORDPERCH_LIVE_CLOCK": (folder / "clock").read_text(),
                "WORDPERCH_LIVE_KEY": (folder / "publisher.pub").read_text(),
                "WORDPERCH_LIVE_VERIFIER": (folder / "verifier.pub").read_text(),
                "WORDPERCH_RETIRED_KEY": (folder / "retired.pub").read_text(),
                "WORDPERCH_COMMUNITY_KEY": (folder / "community.pub").read_text(),
                "WORDPERCH_COMMUNITY_ID": "sample-provider" if os.environ.get("WORDPERCH_TEST_COMMUNITY") else "hello-provider",
                "WORDPERCH_LIVE_OTHER_KEY": (folder / "other.pub").read_text(),
            }
            subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-plugins", "--test",
                            "oci_live", "--run-ignored", "only"], cwd=ROOT, env=live, check=True)
            if tool := os.environ.get("WORDPERCH_PROMOTE"):
                promotion(folder, host, env, live, tool)
        finally:
            server.terminate()
            server.wait()
    print("The standard OCI tools' plugins install and update")


if __name__ == "__main__":
    main()
