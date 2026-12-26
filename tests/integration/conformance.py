"""Run WordPerch's conformance suite, the server's black-box contract, against disposable servers (#262).

    python3 tests/integration/conformance.py                         # the suite against Rust
    python3 tests/integration/conformance.py --compare rust,rust     # two Rust servers, reply by reply and row by row
    python3 tests/integration/conformance.py --oidc                  # also sign in through an OpenID Connect stand-in
    python3 tests/integration/conformance.py --load 30 --workers 8   # performance numbers, as JSON
    python3 tests/integration/conformance.py --replay 100 --each     # the server's instructions per kind of request

It starts the servers with tests/integration/serve.py (synthetic library, Kavita stand-in, no real account), runs
crates/conformance against them and stops them. The suite only speaks HTTP; the comparison also reads
the two copies' databases. The main gate runs `--compare rust,rust --oidc` through `tools/dev/rust-gate conformance`,
with a fresh pair beside it, which proves the suite and the comparison are stable and the server deterministic.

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

sys.path.insert(0, str(Path(__file__).resolve().parent))
from servers import jobs_done  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
KINDS = ("rust",)
REPLAYED = ("me", "home", "library", "book", "search", "bookmarks", "highlights", "release", "manifest", "block",
            "progress", "bookmark")


def conformance():
    """The command that runs the conformance binary."""
    if binary := os.environ.get("WORDPERCH_CONFORMANCE"):
        return [binary]
    return [str(ROOT / "tools/dev/cargo"), "run", "--quiet", "--release", "--package", "wordperch-conformance", "--"]


def main():
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--server", choices=KINDS, default=os.environ.get("WORDPERCH_TEST_SERVER") or "rust")
    parser.add_argument("--compare", help="two kinds to compare: rust,rust")
    parser.add_argument("--load", type=int, metavar="SECONDS", help="measure the server under load instead")
    parser.add_argument("--replay", type=int, metavar="PASSES",
                        help="count the server's instructions over a fixed replay of a reader's requests instead")
    parser.add_argument("--each", action="store_true", help="with --replay, count each kind of request on its own")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--oidc", action="store_true", help="add the OpenID Connect stand-in and its scenarios")
    arg = parser.parse_args()
    if arg.compare and (arg.load or arg.replay):
        parser.error("--compare, --load and --replay are separate runs")
    if arg.each and not arg.replay:
        parser.error("--each needs --replay")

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
            elif arg.replay:
                code = (each if arg.each else replay)(command, descriptor, arg.replay)
                run = None
            else:
                run = [*command, "--descriptor", str(descriptor), "run"]
            if run:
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
    if not arg.load and not arg.replay:
        print(json.dumps({"conformance": "passed", "servers": arg.compare or arg.server}))


def count(command, descriptor, passes, only=None):
    """The requests one client replays and the user-space instructions the server spends on them, or None if it fails."""
    pid = json.loads(descriptor.read_text())["servers"][0]["pid"]
    client = [*command, "--descriptor", str(descriptor), "replay", *(["--only", only] if only else []), "--passes"]
    printed, spent = instructions(pid, [*client, str(passes)])
    return None if spent is None else (json.loads(printed.strip().splitlines()[-1])["requests"], spent)


def warm(command, descriptor):
    """perf counts only the threads that exist when it attaches: a short pass first starts the ones the requests use.
    What the server then still does by itself, such as checking the library's covers, is waited for."""
    subprocess.run([*command, "--descriptor", str(descriptor), "replay", "--passes", "5"], cwd=ROOT, check=True,
                   stdout=subprocess.DEVNULL)
    server = json.loads(descriptor.read_text())["servers"][0]
    jobs_done(server["database"])
    quiet(server["pid"])


def quiet(pid, still=6, most=2_000_000):
    """Waits until the server has done next to nothing for a while: work the warm-up left behind would otherwise be
    counted in some runs and not in others, which moved identical builds by up to 5%."""
    calm, end = 0, time.monotonic() + 60
    while calm < still:
        if time.monotonic() > end:
            sys.exit("conformance: the server never came to rest after the warm-up")
        spent = instructions(pid, ["sleep", "0.5"])[1]
        calm = calm + 1 if spent is not None and spent < most else 0


def instructions(pid, client):
    """What the client printed and the server's user-space instructions while it ran, or None if it failed."""
    counted = subprocess.run([os.environ.get("PERF") or "perf", "stat", "-x", ",", "-e", "instructions:u", "-p", str(pid),
                              "--", *client], cwd=ROOT, capture_output=True, text=True)
    if counted.returncode:
        sys.stderr.write(counted.stdout + counted.stderr)
        return counted.stdout, None
    return counted.stdout, next(int(line.split(",")[0]) for line in counted.stderr.splitlines()
                                if "instructions" in line and line.split(",")[0].isdigit())


def replay(command, descriptor, passes):
    """Counts the server's instructions while one client replays a reader's requests, and prints them."""
    warm(command, descriptor)
    counted = count(command, descriptor, passes)
    if not counted:
        return 1
    requests, instructions = counted
    print(json.dumps({"requests": requests, "instructions": instructions,
                      "per_request": round(instructions / requests)}))
    return 0


def each(command, descriptor, passes):
    """Prints the instructions per request of every kind, without what the client asks for before it starts."""
    warm(command, descriptor)
    kinds = {}
    for kind in REPLAYED:
        opening, counted = (count(command, descriptor, n, kind) for n in (0, passes))
        if not opening or not counted:
            return 1
        kinds[kind] = round((counted[1] - opening[1]) / counted[0])
    print(json.dumps(kinds))
    return 0


if __name__ == "__main__":
    main()
