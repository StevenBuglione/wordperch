"""Rehearse upgrading an existing library, then rolling the adapter back."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import json
import os
import subprocess
from contextlib import contextmanager
from hashlib import sha256
from io import BytesIO
from statistics import median
from time import perf_counter
from zipfile import ZIP_STORED, ZipFile

from flutter_folder_library import reader
from intelligence_demo import fixture_server, stop, wait_for_server
from unified_library import add, annotate, books, link, notes, upstream


@contextmanager
def launch(server, env, wp, adapter):
    process = subprocess.Popen(
        [server],
        env={**env, "WORDPERCH_KAVITA_ADAPTER": adapter},
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        wait_for_server(wp, process)
        yield process.pid
    finally:
        stop(process)


def large_book(data):
    archive = BytesIO(data)
    with (
        ZipFile(archive, "a", compression=ZIP_STORED) as package,
        package.open("appendix.bin", "w") as output,
    ):
        for _ in range(24):
            output.write(bytes(1024 * 1024))
    return archive.getvalue()


def measure(wp, pid, session, book):
    times = []
    for _ in range(11):
        start = perf_counter()
        page = wp.request("books", session=session)[0]
        assert [row["id"] for row in page["books"]] == [book]
        times.append((perf_counter() - start) * 1000)
    result = {"medianShelfMs": round(median(times), 2)}
    status = Path(f"/proc/{pid}/status")
    if status.exists():
        result["peakKiB"] = int(status.read_text().split("VmHWM:")[1].split()[0])
    return result


@contextmanager
def enrolled(service, server, env, wp, adapter):
    env.pop("WORDPERCH_KAVITA_URL")
    env.pop("WORDPERCH_ALLOW_READER_ADMISSION")

    def admin(action):
        return subprocess.check_output(
            [server, "admin", action], env=env, text=True, stderr=subprocess.DEVNULL
        ).strip()

    admin("init-key")
    code = admin("claim")
    with launch(server, env, wp, adapter) as pid:
        _, owner = wp.request(
            "setup/claim", body={"code": code, "name": "Synthetic"}, status=201
        )
        invite = wp.request(
            "admin/account-invitations", session=owner, body={"username": "Alex"}
        )[0]
        session = reader(wp, "Alex", invite["code"])
        key = add(wp, owner, service)
        link(wp, session, key)
        book = books(wp, session, [service.name])[service.name]
        yield pid, session, book


def verify(service, server, env, wp):
    previous = os.environ.get("WORDPERCH_PREVIOUS_SERVER", server)
    with enrolled(service, previous, env, wp, "native") as (pid, session, book):
        path = f"books/{book}"
        title = wp.request(path + "/cover", session=session, binary=True)[0]
        opened = wp.request(path + "/prepare", session=session, body={})[0]
        progress = annotate(wp, session, book, "My original note", opened["editionId"])
        print("before", json.dumps(measure(wp, pid, session, book)))
    for adapter in ("wasm", "native"):
        with launch(server, env, wp, adapter) as pid:
            assert books(wp, session, [service.name]) == {service.name: book}
            assert wp.request(path + "/cover", session=session, binary=True)[0] == title
            assert notes(wp, session, book) == {"My original note"}
            assert wp.request(progress, session=session)[0]["offset"] == 35
            restored = wp.request(path + "/prepare", session=session, body={})[0]
            assert restored["editionId"] == opened["editionId"]
            assert restored["sourceSha256"] == sha256(service.epub).hexdigest()
            print(adapter, json.dumps(measure(wp, pid, session, book)))


def stream(service, server, env, wp, adapter):
    with enrolled(service, server, env, wp, adapter) as (pid, session, book):
        start = perf_counter()
        result = wp.request(
            f"books/{book}/prepare", session=session, body={}, timeout=60
        )[0]
        elapsed = perf_counter() - start
        assert result["sourceSha256"] == sha256(service.epub).hexdigest()
        print(
            adapter,
            len(service.epub),
            "bytes",
            round(elapsed, 2),
            "seconds",
            measure(wp, pid, session, book),
        )


if __name__ == "__main__":
    with upstream("Orchard") as source:
        with fixture_server() as (_, _, binary, _, environment, site):
            verify(source, binary, environment, site)
        source.epub = large_book(source.epub)
        for mode in ("native", "wasm"):
            with fixture_server() as (_, _, binary, _, environment, site):
                stream(source, binary, environment, site, mode)
