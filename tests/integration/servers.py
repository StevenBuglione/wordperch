"""Which WordPerch server an integration check runs (#270).

WORDPERCH_TEST_SERVER names it: `rust`, the default and only kind, is the `wordperch` binary at WORDPERCH_RUST_SERVER
(default target/release/wordperch), which prepares and migrates an install with its own commands and serves it.
"""
from contextlib import closing
import os
from pathlib import Path
import shutil
import sqlite3
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
KINDS = ("rust",)


def server_kind():
    """The server WORDPERCH_TEST_SERVER names: `rust`."""
    kind = os.environ.get("WORDPERCH_TEST_SERVER") or "rust"
    if kind not in KINDS:
        sys.exit(f"WORDPERCH_TEST_SERVER is {kind!r}; use one of: {', '.join(KINDS)}")
    return kind


def rust_server():
    """The Rust server's `wordperch` binary: WORDPERCH_RUST_SERVER, or the release build."""
    rust = Path(os.environ.get("WORDPERCH_RUST_SERVER") or ROOT / "target/release/wordperch")
    if not rust.is_file():
        sys.exit("Set WORDPERCH_RUST_SERVER to the Rust server, or build it (docs/contributing/rust.md).")
    return rust.resolve()


def jobs_done(database, patience=600):
    """Waits until the server at [database] has no job left to run, so a measurement counts none of its own work. A
    sync queues the check of its covers before it ends, so there is no moment between the two without a job. The jobs
    serve.py seeds never run."""
    begun = time.monotonic()
    while True:
        with closing(sqlite3.connect(f"file:{database}?mode=ro", uri=True)) as db:
            waiting = db.execute("SELECT kind, state, done, total FROM server_job WHERE kind<>'seeded'"
                                 " AND state IN ('queued', 'running')").fetchall()
        if not waiting:
            return
        if time.monotonic() - begun > patience:
            raise TimeoutError(f"The server's own jobs never ended: {waiting}")
        time.sleep(.2)


def installed_server(env):
    """The executable for the server WORDPERCH_TEST_SERVER names. [env] is the server's environment, which it
    doesn't need changed."""
    del env
    server_kind()
    return rust_server()


# A packaged server's bin/wordperch when Rust serves, as a Preview release lays it out (tools/release/preview).
FRONT_DOOR = """#!/bin/sh
# The Rust server. Written by tests/integration/servers.py.
release="$(cd "$(dirname "$0")/.." && pwd -P)"
exec "$release/rust/bin/wordperch" "$@"
"""


def packaged_server(dest):
    """A self-contained server folder at [dest] whose bin/wordperch runs the server WORDPERCH_TEST_SERVER names, for
    checks that copy a release elsewhere. It holds the Rust binary and its content helper in rust/bin, and the
    plugins that ship with it, as the Nix package does."""
    server_kind()
    rust = rust_server()
    (dest / "rust/bin").mkdir(parents=True)
    for program in (rust, rust.with_name("wordperch-content-helper")):
        if program.is_file():
            shutil.copy2(program, dest / "rust/bin" / program.name)
    shelf = rust.parent.parent / "share/wordperch/shelf"
    shutil.copytree(shelf if shelf.is_dir() else ROOT / "plugins/shelf", dest / "rust/share/wordperch/shelf")
    (dest / "bin").mkdir()
    (dest / "bin/wordperch").write_text(FRONT_DOOR)
    (dest / "bin/wordperch").chmod(0o700)
    return dest
