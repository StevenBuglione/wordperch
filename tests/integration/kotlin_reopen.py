"""Kotlin's Flyway reopens what the Rust front door migrated, and either finishes what the other left (#270, M10 S1).

    tools/dev/gradlew :services:server:installDist
    tools/dev/cargo build -p wordperch-server          # or set WORDPERCH_RUST_SERVER to a build of it
    nix shell nixpkgs#jdk17 -c python3 -I tests/integration/kotlin_reopen.py

Since M10 slice S1 the `wordperch` binary migrates the database (wordperch_store::migrate) before it starts the
Kotlin server as its child. That child still runs Flyway, which must find nothing to apply and accept the history
Rust wrote. Each check runs on a disposable install in its own temporary folder, with a synthetic web reader and no
library, account or network:

  new       the front door on an empty state folder: Rust creates the database, the child's Flyway logs that the
            schema is up to date, and every history row is the one Flyway writes (tests/fixtures/store).
  alone     the Kotlin server on its own, without the front door, on that database: it migrates nothing, answers
            /health/ready, and leaves the history and the installation row as they were.
  older     a database as Kotlin's Flyway left it after its first 60 migrations (made here from the migration files
            and Flyway's recorded rows): the front door finishes it and the child validates it.
  killed    the front door, and the Kotlin server, killed (SIGKILL) at several moments of that upgrade, timed from
            the start and from the moment the copy from before the upgrade appears; after each kill the other
            server starts, finishes the upgrade, and answers /health/ready.
  lock      while another process holds the schema lock (`.schema.lock`, a POSIX record lock, the kind Kotlin's
            FileChannel.lock() takes), the front door waits and changes nothing.
  newer     a database from a newer build: both servers refuse it with the same sentence and leave it byte for byte.

It prints one JSON report and exits 1 if a check failed.
"""
from pathlib import Path
import fcntl
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS = ROOT / "services/server/src/main/resources/db/migration"
FLYWAY = json.loads((ROOT / "tests/fixtures/store/flyway-table.json").read_text())
NEWEST = len(FLYWAY["rows"])
REFUSAL = "WordPerch could not start or run the command: "


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def programs():
    kotlin = ROOT / "services/server/build/install/wordperch/bin/wordperch"
    rust = Path(os.environ.get("WORDPERCH_RUST_SERVER", ROOT / "target/debug/wordperch"))
    if not kotlin.is_file():
        sys.exit("Build first: tools/dev/gradlew :services:server:installDist")
    if not rust.is_file():
        sys.exit("Build first: tools/dev/cargo build -p wordperch-server, or set WORDPERCH_RUST_SERVER")
    if not os.environ.get("JAVA_HOME") and not shutil.which("java"):
        sys.exit("The server needs Java 17: on NixOS run under `nix shell nixpkgs#jdk17 -c`.")
    return kotlin, rust


def web_reader(folder: Path):
    """The smallest reader distribution the Kotlin server accepts: its page, script, worker and one WebAssembly file."""
    folder.mkdir(parents=True)
    (folder / "index.html").write_text('<script src="wordperch.js"></script><!-- sw.js -->')
    (folder / "wordperch.js").write_text("// synthetic\n")
    (folder / "sw.js").write_text("// synthetic\n")
    (folder / "reader.wasm").write_bytes(b"\0asm\1\0\0\0")
    return folder


class Install:
    """One disposable install: state, assets, plugins, key and logs in a temporary folder."""

    def __init__(self, root: Path, name, kotlin, rust, web):
        self.home = root / name
        self.state = self.home / "state"
        self.kotlin, self.rust = kotlin, rust
        self.port = free_port()
        self.logs = []
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("WORDPERCH_")}
        self.env.update(
            HOME=str(self.home), WORDPERCH_STATE_DIR=str(self.state), WORDPERCH_ASSETS_DIR=str(self.home / "assets"),
            WORDPERCH_PLUGINS_DIR=str(self.home / "plugins"), WORDPERCH_KEY_FILE=str(self.home / "key"),
            WORDPERCH_WEB_DIR=str(web), WORDPERCH_KAVITA_URL="", WORDPERCH_BASE_PATH="", WORDPERCH_PUBLIC_ORIGIN="",
            WORDPERCH_BIND_ADDRESS="127.0.0.1", WORDPERCH_PORT=str(self.port), WORDPERCH_LOCAL_PORT=str(self.port),
            JAVA_OPTS=f"-Djava.io.tmpdir={self.home / 'java-tmp'}")
        (self.home / "java-tmp").mkdir(parents=True)
        subprocess.run([kotlin, "admin", "init-key"], env=self.env, check=True, capture_output=True, timeout=120)

    @property
    def database(self):
        return self.state / "wordperch.sqlite3"

    def start(self, kind):
        """Starts the front door (`rust`, with the Kotlin server as its child) or the Kotlin server alone, in a process
        group of its own so a kill reaches the child too."""
        env = dict(self.env)
        if kind == "rust":
            env["WORDPERCH_KOTLIN_SERVER"] = str(self.kotlin)
        log = self.home / f"{kind}-{len(self.logs)}.log"
        self.logs.append(log)
        with open(log, "wb") as out:
            return subprocess.Popen([self.rust if kind == "rust" else self.kotlin], env=env, stdout=out,
                                    stderr=subprocess.STDOUT, start_new_session=True)

    def ready(self, process, seconds=180):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(f"exited with {process.returncode} while starting:\n{self.log()[-2000:]}")
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{self.port}/health/ready", timeout=5) as reply:
                    if reply.status == 200:
                        return
            except (OSError, urllib.error.HTTPError):
                pass
            time.sleep(.05)
        raise TimeoutError(f"not ready in {seconds} s:\n{self.log()[-2000:]}")

    def log(self):
        return self.logs[-1].read_text(errors="replace")

    def run(self, kind, *, check=None):
        """Starts a server, waits until it is ready, runs [check] and stops it. Returns its log."""
        process = self.start(kind)
        try:
            self.ready(process)
            if check:
                check()
        finally:
            stop(process)
        return self.log()


def stop(process, sig=signal.SIGTERM):
    if process.poll() is None:
        try:
            os.killpg(process.pid, sig)
        except ProcessLookupError:
            pass
    try:
        process.wait(30)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(10)
    # A child left behind by a kill of its parent alone.
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


def query(database, sql):
    db = sqlite3.connect(f"file:{database}?mode=ro", uri=True)
    try:
        return db.execute(sql).fetchall()
    finally:
        db.close()


def history(database):
    return query(database, "SELECT installed_rank, version, description, type, script, checksum, installed_by, success "
                           "FROM flyway_schema_history ORDER BY installed_rank")


EXPECTED = [(r["installed_rank"], r["version"], r["description"], r["type"], r["script"], r["checksum"], "", 1)
            for r in FLYWAY["rows"]]


def flyway_left(database: Path, count):
    """A database as Kotlin's Flyway left it after its first [count] migrations: each file applied as Flyway applies
    it (in one transaction unless its .conf says otherwise) and Flyway's row recorded for it."""
    database.parent.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(database, isolation_level=None)
    try:
        for entry in reversed(FLYWAY["schema"]):
            db.execute(entry["sql"])
        for row in FLYWAY["rows"][:count]:
            sql = (MIGRATIONS / row["script"]).read_text()
            outside = (MIGRATIONS / (row["script"] + ".conf")).exists()
            db.executescript(sql if outside else f"BEGIN;\n{sql}\nCOMMIT;")
            db.execute("INSERT INTO flyway_schema_history(installed_rank, version, description, type, script, checksum,"
                       " installed_by, execution_time, success) VALUES (?, ?, ?, 'SQL', ?, ?, '', 1, 1)",
                       (row["installed_rank"], row["version"], row["description"], row["script"], row["checksum"]))
        db.execute("PRAGMA journal_mode=WAL")
    finally:
        db.close()


def finished(install, label):
    """What an upgraded database must hold: Flyway's 81 rows, no failed one, no copy left, one installation row."""
    rows = history(install.database)
    assert rows == EXPECTED, f"{label}: history {rows[-3:]}"
    assert query(install.database, "PRAGMA integrity_check") == [("ok",)], label
    assert query(install.database, "PRAGMA foreign_key_check") == [], label
    assert query(install.database, "SELECT count(*) FROM installation") == [(1,)], label
    assert not (install.state / "wordperch.before-upgrade.sqlite3").exists(), f"{label}: the copy is left"


def up_to_date(log, label):
    """The child's Flyway applied nothing: it found the schema at the newest version."""
    assert 'Schema "main" is up to date. No migration necessary.' in log, f"{label}: Flyway's log:\n{flyway(log)}"
    assert "Migrating schema" not in log, f"{label}: Flyway migrated:\n{flyway(log)}"


def flyway(log):
    return "\n".join(line for line in log.splitlines() if "flyway" in line.lower() or "schema" in line.lower())


def check_new_then_alone(install):
    """`new` and `alone`."""
    log = install.run("rust")
    up_to_date(log, "new")
    finished(install, "new")
    installation = query(install.database, "SELECT id FROM installation")
    log = install.run("kotlin")
    up_to_date(log, "alone")
    finished(install, "alone")
    assert query(install.database, "SELECT id FROM installation") == installation, "alone: the installation changed"
    # And the front door again, after Kotlin opened it: nothing to apply.
    up_to_date(install.run("rust"), "again")
    finished(install, "again")
    return {"historyRows": len(EXPECTED), "installedBy": "''", "kotlinApplied": 0}


def check_older(install):
    flyway_left(install.database, 60)
    log = install.run("rust")
    up_to_date(log, "older")
    finished(install, "older")
    return {"from": 60, "applied": NEWEST - 60}


def check_killed(root, kotlin, rust, web, first, delays, *, on_copy=False):
    """Kills [first] while it upgrades from the first 60 migrations, then starts the other server, which must finish
    the upgrade. Each delay runs from the start, or with [on_copy] from the moment the copy from before the upgrade
    appears, which is while the server migrates."""
    then = "kotlin" if first == "rust" else "rust"
    outcomes = []
    for index, delay in enumerate(delays):
        install = Install(root, f"killed-{first}-{'copy' if on_copy else 'start'}-{index}", kotlin, rust, web)
        flyway_left(install.database, 60)
        copy = install.state / "wordperch.before-upgrade.sqlite3"
        process = install.start(first)
        if on_copy:
            deadline = time.monotonic() + 120
            while not copy.exists() and process.poll() is None and time.monotonic() < deadline:
                time.sleep(.001)
            assert copy.exists(), f"{first} made no copy before upgrading:\n{install.log()[-2000:]}"
        time.sleep(delay)
        stop(process, signal.SIGKILL)
        rows = len(history(install.database))
        left = copy.exists()
        install.run(then)
        finished(install, f"{first} killed after {delay} s")
        outcomes.append({"after_s": delay, "historyRowsWhenKilled": rows, "copyLeft": left})
    return outcomes


def check_lock(install):
    flyway_left(install.database, 60)
    lock = open(install.state / ".schema.lock", "a+b")
    fcntl.lockf(lock, fcntl.LOCK_EX)
    process = install.start("rust")
    try:
        time.sleep(4)
        assert process.poll() is None, install.log()
        assert len(history(install.database)) == 60, "migrated while another process held the lock"
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{install.port}/health/ready", timeout=2)
            raise AssertionError("answered while waiting for the lock")
        except OSError:
            pass
        fcntl.lockf(lock, fcntl.LOCK_UN)
        lock.close()
        install.ready(process)
        finished(install, "lock")
    finally:
        stop(process)
    return {"waitedSeconds": 4}


def refusal(install, kind):
    env = dict(install.env)
    if kind == "rust":
        env["WORDPERCH_KOTLIN_SERVER"] = str(install.kotlin)
    run = subprocess.run([install.rust if kind == "rust" else install.kotlin], env=env, capture_output=True, text=True,
                         timeout=180)
    lines = [line for line in (run.stdout + run.stderr).splitlines() if line.startswith(REFUSAL)]
    assert run.returncode == 1 and len(lines) == 1, f"{kind}: exit {run.returncode}\n{run.stdout}{run.stderr}"
    return lines[0]


def check_newer(install):
    install.run("rust")
    db = sqlite3.connect(install.database, isolation_level=None)
    db.execute("INSERT INTO flyway_schema_history(installed_rank, version, description, type, script, checksum,"
               " installed_by, execution_time, success) VALUES (?, '999', 'from the future', 'SQL',"
               " 'V999__from_the_future.sql', 1, '', 1, 1)", (NEWEST + 1,))
    db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    db.close()
    before = install.database.read_bytes()
    said = {kind: refusal(install, kind) for kind in ("rust", "kotlin")}
    assert said["rust"] == said["kotlin"], said
    assert "made by a newer WordPerch" in said["rust"], said
    assert install.database.read_bytes() == before, "the refusal changed the database"
    return {"refusal": said["rust"][len(REFUSAL):]}


def main():
    kotlin, rust = programs()
    report, failed = {}, False
    with tempfile.TemporaryDirectory(prefix="wordperch-kotlin-reopen-") as tmp:
        root = Path(tmp)
        web = web_reader(root / "web")
        checks = {
            "new": lambda: check_new_then_alone(Install(root, "new", kotlin, rust, web)),
            "older": lambda: check_older(Install(root, "older", kotlin, rust, web)),
            "killedRust": lambda: check_killed(root, kotlin, rust, web, "rust", (0.05, 0.1, 0.2, 0.4, 0.8)),
            "killedKotlin": lambda: check_killed(root, kotlin, rust, web, "kotlin", (0.8, 1.2, 1.6, 2.0, 2.5, 3.0)),
            "killedRustMigrating": lambda: check_killed(root, kotlin, rust, web, "rust", (0, .01, .03), on_copy=True),
            "killedKotlinMigrating": lambda: check_killed(root, kotlin, rust, web, "kotlin", (0, .01, .03, .06),
                                                          on_copy=True),
            "lock": lambda: check_lock(Install(root, "lock", kotlin, rust, web)),
            "newer": lambda: check_newer(Install(root, "newer", kotlin, rust, web)),
        }
        for name, check in checks.items():
            try:
                report[name] = {"ok": True, **({"detail": detail} if (detail := check()) else {})}
            except Exception as problem:  # noqa: BLE001 - every check reports, the run fails at the end
                failed = True
                report[name] = {"ok": False, "problem": str(problem)[-3000:]}
    print(json.dumps(report, indent=2))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
