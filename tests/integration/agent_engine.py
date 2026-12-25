#!/usr/bin/env python3
"""Run a sandboxed program on WordPerch's private Podman service with real Podman releases (#307).

Give one or more podman programs; each gets a throwaway image store of its own, so the user's own containers, images and
volumes are never touched. The program is a shell with synthetic files. No AI program, account or network is used.
Podman 4.9 and newer must pass; older ones must be refused.

  python3 tests/integration/agent_engine.py --busybox <static busybox> <podman> [<podman> ...]
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OLDEST = (4, 9)


def private_store(podman, folder):
    folder.mkdir()
    script = folder / "podman"
    options = [podman, "--root", folder / "root", "--runroot", folder / "run", "--tmpdir", folder / "tmp",
               "--network-config-dir", folder / "networks"]
    private = {"HOME": "home", "XDG_CONFIG_HOME": "config", "XDG_DATA_HOME": "data",
               "XDG_CACHE_HOME": "cache", "TMPDIR": "temporary"}
    for name in private.values():
        (folder / name).mkdir(mode=0o700)
    exports = "".join(f"export {key}={shlex.quote(str(folder / name))}\n" for key, name in private.items())
    script.write_text(f'#!/bin/sh\n{exports}exec {shlex.join(map(str, options))} "$@"\n')
    script.chmod(0o755)
    return script


def check(podman, folder, busybox):
    script = private_store(podman, folder)
    version = subprocess.run([podman, "--version"], capture_output=True, text=True, check=True).stdout.split()[-1]
    live = os.environ | {
        "WORDPERCH_LIVE_PODMAN": str(script), "WORDPERCH_LIVE_BUSYBOX": str(busybox),
        "WORDPERCH_LIVE_RUNTIME_DIR": os.environ["XDG_RUNTIME_DIR"], "WORDPERCH_LIVE_VERSION": version,
    }
    refused = tuple(map(int, version.split(".")[:2])) < OLDEST
    if refused:
        live["WORDPERCH_LIVE_REFUSAL"] = f"Podman {version} is too old. WordPerch needs 4.9 or newer"
    try:
        done = subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-testkit", "--test",
                               "agents_live", "--run-ignored", "only", "--no-capture"],
                              cwd=ROOT, env=live, capture_output=True, text=True)
    finally:
        subprocess.run([script, "unshare", "rm", "-rf", folder / "root", folder / "run"], capture_output=True)
    print(f"Podman {version}: {'failed' if done.returncode else 'refused as too old' if refused else 'passed'}")
    if done.returncode:
        print(done.stdout + done.stderr)
    return done.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("podman", nargs="+", type=Path)
    parser.add_argument("--busybox", required=True, type=Path)
    options = parser.parse_args()
    subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "-p", "wordperch-testkit", "--test", "agents_live",
                    "--no-run"], cwd=ROOT, check=True, capture_output=True)
    with tempfile.TemporaryDirectory() as temporary, ThreadPoolExecutor() as pool:
        runs = [pool.submit(check, podman, Path(temporary) / str(at), options.busybox)
                for at, podman in enumerate(options.podman)]
        sys.exit(any([run.result() for run in runs]))


if __name__ == "__main__":
    main()
