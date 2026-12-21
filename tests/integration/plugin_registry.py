#!/usr/bin/env python3
"""Publish, sign, browse, install and update a plugin with the standard OCI tools (#307).

Starts a disposable registry on this machine, publishes the Open Library package and a newer copy of it with wkg, the
catalog with oras and every signature with cosign, then installs them through the server's own plugin host. Keys are
made for the run and thrown away. Nothing leaves the machine and no registry account is used.

  nix shell --inputs-from . nixpkgs#cosign nixpkgs#distribution nixpkgs#oras nixpkgs#wkg \\
    --command python3 tests/integration/plugin_registry.py
"""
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
SHIPPED = ROOT / "plugins/open-library"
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


def newer_package(folder):
    manifest = json.loads((SHIPPED / "plugin.json").read_text())
    manifest["version"] = "2.0.1"
    (folder / "plugin.json").write_text(json.dumps(manifest))
    (folder / "component.wasm").write_bytes(without_manifest((SHIPPED / "openlibrary.wasm").read_bytes()))
    plugin_tool("pack", folder / "component.wasm", folder / "plugin.json", folder / "newer.wasm")
    return folder / "newer.wasm"


def start_registry(folder, port, env):
    config = folder / "registry.yml"
    config.write_text(json.dumps({
        "version": 0.1, "log": {"level": "error"}, "http": {"addr": f"127.0.0.1:{port}"},
        "storage": {"filesystem": {"rootdirectory": str(folder / "registry")}},
    }))
    server = subprocess.Popen(["registry", "serve", config], env=env, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL)
    for _ in range(100):
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/v2/", timeout=1).close()
            return server
        except OSError:
            time.sleep(0.05)
    server.kill()
    sys.exit("the registry didn't start")


def publish(folder, host, env):
    for name in ("publisher", "other"):
        run("cosign", "generate-key-pair", "--output-key-prefix", name, env=env, cwd=folder)
    run("cosign", "signing-config", "create", "--out", "offline.json", env=env, cwd=folder)

    def sign(repository, digest):
        run("cosign", "sign", "--yes", "--key", "publisher.key", "--signing-config", "offline.json",
            "--allow-http-registry", f"{host}/{repository}@{digest}", env=env, cwd=folder)

    listed = []
    shutil.copy(SHIPPED / "openlibrary.wasm", folder / "shipped.wasm")
    for version, package in (("2.0.0", folder / "shipped.wasm"), ("2.0.1", newer_package(folder))):
        repository = "example/plugins/open-library"
        out = run("wkg", "oci", "push", "--insecure", host, f"{host}/{repository}:{version}", package, env=env)
        digest = next(line.split()[-1] for line in out.splitlines() if line.startswith("digest:"))
        sign(repository, digest)
        listed.append(f"{repository}@{digest}={package}")
    plugin_tool("catalog", "Example plugins", folder / "catalog.json", *listed)
    for repository in ("example/plugins", "example/unsigned"):
        out = run("oras", "push", "--plain-http", "--format", "json", "--artifact-type", CATALOG,
                  f"{host}/{repository}:latest", f"catalog.json:{CATALOG}", env=env, cwd=folder)
        if repository == "example/plugins":
            sign(repository, json.loads(out)["digest"])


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
                "WORDPERCH_LIVE_KEY": (folder / "publisher.pub").read_text(),
                "WORDPERCH_LIVE_OTHER_KEY": (folder / "other.pub").read_text(),
            }
            subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-plugins", "--test",
                            "oci_live", "--run-ignored", "only"], cwd=ROOT, env=live, check=True)
        finally:
            server.terminate()
            server.wait()
    print("The standard OCI tools' plugins install and update")


if __name__ == "__main__":
    main()
