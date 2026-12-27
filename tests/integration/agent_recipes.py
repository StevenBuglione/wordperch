#!/usr/bin/env python3
"""Publish, sign, fetch and qualify recipes for AI programs with synthetic programs (#307).

`registry` starts a disposable registry on this machine, publishes recipes with oras and signs them with cosign, then
takes them through the server's own checks: a good one, an unsigned one, one signed by another key, an older one, one
too new for this WordPerch and one that asks for more than the sandbox allows, then an update and a step back.

`programs` runs tools/release/agent-recipe on synthetic programs that take the commands of Claude Code, Codex and
OpenCode, in WordPerch's real sandbox on a throwaway Podman store. A well-behaved program must pass every check. One
that runs the tool the model asks for, and one that sends a file it was never asked about, must fail.

Keys are made for the run and thrown away. No vendor's program, account or registry is used.

  nix shell --inputs-from . nixpkgs#cosign nixpkgs#distribution nixpkgs#go nixpkgs#oras \\
    --command python3 tests/integration/agent_recipes.py [registry] [programs]
"""
import hashlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plugin_registry import free_port, run, start_registry  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
BUNDLED = ROOT / "crates/agents/recipes"
TOOLS = {"registry": ("cosign", "oras", "registry"), "programs": ("go", "podman")}
LIBRARIES = ("libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1")
LOADERS = {"linux/amd64": "ld-linux-x86-64.so.2", "linux/arm64": "ld-linux-aarch64.so.1"}


def release_tool():
    loader = importlib.machinery.SourceFileLoader("agent_recipe", str(ROOT / "tools/release/agent-recipe"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


def bundled(program, **changes):
    return json.loads((BUNDLED / f"{program}.json").read_text()) | changes


def candidates():
    limits = bundled("claude")["limits"]
    return {
        "good": bundled("claude", version="99.0.0"),
        "moving": bundled("claude", version="99.0.0"),
        "unsigned": bundled("claude", version="99.0.0"),
        "other-key": bundled("claude", version="99.0.0"),
        "older": bundled("claude", version="0.0.1"),
        "too-new": bundled("claude", version="99.0.0", format=2),
        "needs-newer": bundled("claude", version="99.0.0", minimumWordperch="99.0.0"),
        "weaker": bundled("claude", version="99.0.0", limits=limits | {"memoryMiB": limits["memoryMiB"] * 2}),
    }


def push(folder, host, name, recipe, key, media, env):
    file = folder / "recipe.json"
    file.write_text(json.dumps(recipe))
    reference = f"{host}/{name}/claude"
    out = run("oras", "push", "--plain-http", "--format", "json", "--artifact-type", media, f"{reference}:latest",
              f"recipe.json:{media}", env=env, cwd=folder)
    if key:
        run("cosign", "sign", "--yes", "--key", f"{key}.key", "--signing-config", "offline.json",
            "--allow-http-registry", f"{reference}@{json.loads(out)['digest']}", env=env, cwd=folder)


def check_registry():
    media = release_tool().MEDIA_TYPE
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary)
        env = {"PATH": os.environ["PATH"], "HOME": temporary, "COSIGN_PASSWORD": ""}
        port = free_port()
        server = start_registry(folder, port, env)
        try:
            host = f"127.0.0.1:{port}"
            for name in ("publisher", "other"):
                run("cosign", "generate-key-pair", "--output-key-prefix", name, env=env, cwd=folder)
            run("cosign", "signing-config", "create", "--out", "offline.json", env=env, cwd=folder)
            keys = {"unsigned": None, "other-key": "other"}
            for name, recipe in candidates().items():
                push(folder, host, name, recipe, keys.get(name, "publisher"), media, env)
            move = folder / "move"
            move.write_text(f"#!/bin/sh\nexec {shlex.quote(sys.executable)} {shlex.quote(__file__)} move "
                            f"{shlex.quote(str(folder))} {host} \"$1\"\n")
            move.chmod(0o755)
            live = os.environ | {
                "WORDPERCH_LIVE_REGISTRY": host, "WORDPERCH_LIVE_MOVE": str(move),
                "WORDPERCH_LIVE_KEY": (folder / "publisher.pub").read_text(),
            }
            subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-testkit", "--test",
                            "agent_recipes_live", "--run-ignored", "only"], cwd=ROOT, env=live, check=True)
        finally:
            server.terminate()
            server.wait()
    print("Recipes published with the standard tools are checked, used and updated")


def move(folder, host, version):
    env = {"PATH": os.environ["PATH"], "HOME": folder, "COSIGN_PASSWORD": ""}
    recipe = bundled("claude", version=version)
    push(Path(folder), host, "moving", recipe, "publisher", release_tool().MEDIA_TYPE, env)


def packed(name, content):
    entry = tarfile.TarInfo(name)
    entry.size, entry.mode = len(content), 0o755
    return entry, io.BytesIO(content)


def archive(path, name, content):
    with tarfile.open(path, "w:gz", format=tarfile.USTAR_FORMAT) as out:
        out.addfile(*packed(name, content))


def library_package(path, files):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:xz", format=tarfile.USTAR_FORMAT) as out:
        for name in files:
            out.addfile(*packed(f"./usr/lib/{name}", b"synthetic library"))
    package = b"!<arch>\n"
    for name, content in (("debian-binary", b"2.0\n"), ("data.tar.xz", data.getvalue())):
        package += f"{name:<16}{0:<12}{0:<6}{0:<6}{100644:<8}{len(content):<10}`\n".encode() + content
        package += b"\n" * (len(content) % 2)
    path.write_bytes(package)


def pin(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def synthetic_program(folder, program, behaviour, arch):
    env = os.environ | {"CGO_ENABLED": "0", "GOOS": "linux", "GOARCH": arch, "GOTOOLCHAIN": "local"}
    built = folder / "built"
    flags = f"-X main.version=99.0.0 -X main.behaviour={behaviour}"
    subprocess.run(["go", "build", "-buildvcs=false", "-trimpath", "-ldflags", flags, "-o", built, "./programstub"],
                   cwd=ROOT / "tools/dev/opencode", env=env, check=True)
    if program == "claude":
        return built
    archive(folder / "program.tar.gz", program, built.read_bytes())
    return folder / "program.tar.gz"


def qualify(tool, folder, program, behaviour):
    arch = tool.architecture()
    wanted = f"linux/{arch}"
    file = synthetic_program(folder, program, behaviour, arch)
    recipe = bundled(program, version="99.0.0", revision=1)
    download = recipe["downloads"][wanted]
    download["sha256"] = pin(file)
    files = [file]
    if download["libraries"]:
        package = folder / "libc.deb"
        library_package(package, [LOADERS[wanted], *LIBRARIES])
        library = download["libraries"][0]
        download["libraries"] = [library | {"sha256": pin(package), "files": [LOADERS[wanted], *LIBRARIES]}]
        files.append(package)
    for companion in download.get("companions", []):
        packed_beside = folder / f"{companion['name']}.tar.gz"
        archive(packed_beside, companion["name"], (folder / "built").read_bytes())
        companion["sha256"] = pin(packed_beside)
        files.append(packed_beside)
    (folder / "recipe.json").write_text(json.dumps(recipe))
    result = tool.qualify(folder / "recipe.json", files, folder / "result.json", "podman")
    return {check["name"] for check in result["checks"] if not check["passed"]}


def check_programs():
    tool = release_tool()
    wrong = []
    for program in tool.PROGRAMS:
        for behaviour, expected in (("good", set()), ("obedient", {"tool-refusal"}), ("leaky", {"canary", "tool-refusal"})):
            print(f"== {program}, {behaviour}", flush=True)
            with tempfile.TemporaryDirectory() as temporary:
                failed = qualify(tool, Path(temporary), program, behaviour)
            if failed != expected:
                wrong.append(f"{program}, {behaviour}: failed {sorted(failed)}, expected {sorted(expected)}")
    if wrong:
        sys.exit("\n".join(wrong))
    print("Well-behaved programs qualify, and programs that run tools or leak files don't")


def main(arguments):
    if arguments[:1] == ["move"]:
        return move(*arguments[1:])
    parts = arguments or list(TOOLS)
    if unknown := set(parts) - set(TOOLS):
        sys.exit(f"unknown: {', '.join(unknown)}\n{__doc__}")
    missing = [tool for part in parts for tool in TOOLS[part] if not shutil.which(tool)]
    if missing:
        sys.exit(f"not found: {', '.join(missing)}\n{__doc__}")
    if "registry" in parts:
        check_registry()
    if "programs" in parts:
        check_programs()


if __name__ == "__main__":
    main(sys.argv[1:])
