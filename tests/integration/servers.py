"""Which WordPerch server an integration check runs (#270, M10 slice S7).

WORDPERCH_TEST_SERVER names it: `rust`, the default, is the `wordperch` binary at WORDPERCH_RUST_SERVER (default
target/release/wordperch), which prepares and migrates an install with its own commands and serves it; `kotlin` is the
packaged Kotlin server alone, kept until slice S9 archives it. Until slice S8 removes the child, the Rust server still
starts the Kotlin server named by WORDPERCH_KOTLIN_SERVER to serve, so a check running Rust needs that build too.
"""
import os
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
KINDS = ("rust", "kotlin")
# The Kotlin server as `tools/dev/gradlew :services:server:installDist` leaves it.
KOTLIN_INSTALL = ROOT / "services/server/build/install/wordperch/bin/wordperch"


def server_kind():
    """The server WORDPERCH_TEST_SERVER names: `rust` unless it says `kotlin`."""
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


def installed_server(env, kotlin=KOTLIN_INSTALL):
    """The executable for the server WORDPERCH_TEST_SERVER names, given the Kotlin server's [kotlin] executable. For
    Rust, [env] gains WORDPERCH_KOTLIN_SERVER, its child until slice S8."""
    if server_kind() == "kotlin":
        return Path(kotlin)
    env["WORDPERCH_KOTLIN_SERVER"] = str(kotlin)
    return rust_server()


# A packaged server's bin/wordperch when Rust serves: as a Preview release lays it out (tools/release/preview), the Rust
# server beside the Kotlin server it runs as its child until slice S8.
FRONT_DOOR = """#!/bin/sh
# The Rust server, running the Kotlin server in ../kotlin as its child. Written by tests/integration/servers.py.
release="$(cd "$(dirname "$0")/.." && pwd -P)"
export WORDPERCH_KOTLIN_SERVER="$release/kotlin/bin/wordperch"
exec "$release/rust/bin/wordperch" "$@"
"""


def packaged_server(dest, kotlin=KOTLIN_INSTALL.parents[1]):
    """A self-contained server folder at [dest] whose bin/wordperch runs the server WORDPERCH_TEST_SERVER names, for
    checks that copy a release elsewhere. [kotlin] is the Kotlin server's installDist folder. For Rust it holds the
    Rust binary and its content helper in rust/bin, and the Kotlin server in kotlin/."""
    if server_kind() == "kotlin":
        shutil.copytree(kotlin, dest, symlinks=True)
        return dest
    rust = rust_server()
    shutil.copytree(kotlin, dest / "kotlin", symlinks=True)
    (dest / "rust/bin").mkdir(parents=True)
    for program in (rust, rust.with_name("wordperch-content-helper")):
        if program.is_file():
            shutil.copy2(program, dest / "rust/bin" / program.name)
    (dest / "bin").mkdir()
    (dest / "bin/wordperch").write_text(FRONT_DOOR)
    (dest / "bin/wordperch").chmod(0o700)
    return dest
