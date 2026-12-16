"""Exercise one locally built reader image on a temporary loopback installation."""
import argparse
from contextlib import contextmanager
import gzip
import json
from pathlib import Path
import runpy
import socket
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from uuid import uuid4

from playwright.sync_api import sync_playwright

from flutter_install import verify as verify_install
from kavita_contract import WordPerch, docker

ROOT = Path(__file__).resolve().parents[2]


@contextmanager
def installation(image):
    config = json.loads(docker("image", "inspect", "--format", "{{json .Config}}", image))
    assert config["User"] == "10001:10001" and config["Cmd"] == ["wordperch"]
    name = "wp-flutter-check-" + uuid4().hex
    folders = ["state", "assets", "secrets"]
    mounts = []
    container = None
    created = []
    try:
        for folder in folders:
            volume = docker("volume", "create", name + "-" + folder)
            created.append(volume)
            mounts.extend(["-v", f"{volume}:/var/lib/wordperch/{folder}"])
        with socket.socket() as reserved:
            reserved.bind(("127.0.0.1", 0))
            port = reserved.getsockname()[1]
        container = docker("run", "--pull=never", "-d", "--read-only", "--cap-drop=ALL",
                           "--security-opt=no-new-privileges:true",
                           "--tmpfs", "/tmp:rw,exec,mode=0700,uid=10001,gid=10001",
                           "-p", f"127.0.0.1:{port}:8785", "-e", f"WORDPERCH_LOCAL_PORT={port}",
                           "-e", "WORDPERCH_BASE_PATH=/private", *mounts, image)
        yield container, WordPerch(port)
    finally:
        if container:
            docker("rm", "-f", container)
        for volume in created:
            docker("volume", "rm", volume)


def status(wp):
    deadline = monotonic() + 45
    while monotonic() < deadline:
        try:
            return wp.request("setup/status", timeout=2)[0]["state"]
        except OSError:
            sleep(.25)
    raise RuntimeError("The disposable installation did not become ready")


def check_static_files(container):
    verify = runpy.run_path(str(ROOT / "apps/flutter/tool/offline_shell.py"))["verify"]
    with TemporaryDirectory() as scratch:
        path = Path(scratch) / "web"
        docker("cp", f"{container}:/opt/wordperch/web", str(path))
        assets = verify(path)
        for file in path.rglob("*.gz"):
            assert gzip.decompress(file.read_bytes()) == file.with_suffix("").read_bytes()
        assert not list(path.rglob("*.jpg"))
        assert not (path / "reference").exists()
        print(f"Verified {len(assets)} pinned assets in the packaged Flutter web root", flush=True)


def check(image):
    with installation(image) as (container, wp):
        assert status(wp) == "claim_required"
        check_static_files(container)
        with sync_playwright() as pw:
            for engine in (pw.chromium, pw.webkit, pw.firefox):
                verify_install(engine, wp.origin + "/reader/", setup=True)
        code = docker("exec", container, "wordperch", "admin", "claim").splitlines()[-1]
        _, owner = wp.request("setup/claim", body={"code": code, "name": "Fixture Owner"}, status=201)
        assert owner
        docker("restart", container)
        assert status(wp) == "owner_exists"
        assert wp.request("me", session=owner)[0]["name"] == "Fixture Owner"
        print("Owner and session survived the container restart", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", help="Local image ID from docker build --iidfile")
    check(parser.parse_args().image)
