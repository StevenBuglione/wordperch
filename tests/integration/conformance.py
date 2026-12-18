"""Run WordPerch's language-neutral conformance suite against disposable servers (#262).

    python3 tests/integration/conformance.py                         # the suite against Rust
    python3 tests/integration/conformance.py --compare rust,rust     # two Rust servers, reply by reply and row by row
    python3 tests/integration/conformance.py --compare kotlin,rust   # the archived Kotlin server against Rust
    python3 tests/integration/conformance.py --oidc                  # also sign in through an OpenID Connect stand-in
    python3 tests/integration/conformance.py --load 30 --workers 8   # performance numbers, as JSON

The servers run with reader admission closed, as a household does (--reader-admission open to change it).

It starts the servers with tests/integration/serve.py (synthetic library, Kavita stand-in, no real account), runs
crates/wordperch-conformance against them and stops them. The suite only speaks HTTP; the comparison also reads
the two copies' databases. The main gate runs `--compare rust,rust --oidc` through `tools/dev/rust-gate conformance`,
with a fresh pair beside it, which proves the suite and the comparison are stable and the server deterministic. `kotlin`
is the archived Kotlin server (kotlin_server_archive.py builds it once; it needs a JDK 17); `tools/dev/rust-gate
compare-kotlin` runs `--compare kotlin,rust --oidc` against it on demand, for behaviour questions.

WORDPERCH_CONFORMANCE names a built conformance binary; otherwise it is built with tools/dev/cargo.
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
KINDS = ("rust", "kotlin")


def conformance():
    """The command that runs the conformance binary."""
    if binary := os.environ.get("WORDPERCH_CONFORMANCE"):
        return [binary]
    return [str(ROOT / "tools/dev/cargo"), "run", "--quiet", "--release", "--package", "wordperch-conformance", "--"]


def main():
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--server", choices=KINDS, default=os.environ.get("WORDPERCH_TEST_SERVER") or "rust")
    parser.add_argument("--compare", help="two kinds to compare, for example rust,rust or kotlin,rust")
    parser.add_argument("--load", type=int, metavar="SECONDS", help="measure the server under load instead")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--oidc", action="store_true", help="add the OpenID Connect stand-in and its scenarios")
    parser.add_argument("--reader-admission", choices=("open", "closed"), default="closed",
                        help="closed (the default, as a household runs) needs an invitation for a new Kavita account")
    arg = parser.parse_args()
    if arg.compare and arg.load:
        parser.error("--compare and --load are separate runs")

    command = conformance()
    if command[0].endswith("cargo"):
        # Build first, so the servers aren't left waiting on the compiler.
        subprocess.run([command[0], "build", "--quiet", "--release", "--package", "wordperch-conformance"],
                       check=True, cwd=ROOT)
    with tempfile.TemporaryDirectory(prefix="wordperch-conformance-") as tmp:
        descriptor = Path(tmp) / "servers.json"
        serve = [sys.executable, str(ROOT / "tests/integration/serve.py"), "--out", str(descriptor)]
        serve += ["--pair", arg.compare] if arg.compare else ["--server", arg.server]
        serve += ["--oidc"] if arg.oidc else []
        serve += ["--reader-admission", arg.reader_admission]
        server = subprocess.Popen(serve, stdin=subprocess.PIPE, cwd=ROOT)
        try:
            deadline = time.monotonic() + 600
            while not descriptor.exists() or not descriptor.stat().st_size:
                if server.poll() is not None:
                    sys.exit("conformance: the servers didn't start")
                if time.monotonic() > deadline:
                    sys.exit("conformance: the servers took more than ten minutes to start")
                time.sleep(.2)
            if arg.compare:
                run = [*command, "--descriptor", str(descriptor), "compare"]
            elif arg.load:
                run = [*command, "--descriptor", str(descriptor), "load", "--seconds", str(arg.load),
                       "--workers", str(arg.workers)]
            else:
                run = [*command, "--descriptor", str(descriptor), "run"]
            code = subprocess.run(run, cwd=ROOT).returncode
        finally:
            server.stdin.close()
            try:
                server.wait(timeout=60)
            except subprocess.TimeoutExpired:
                server.terminate()
                server.wait()
    if code:
        sys.exit(code)
    if not arg.load:
        print(json.dumps({"conformance": "passed", "servers": arg.compare or arg.server}))


if __name__ == "__main__":
    main()
