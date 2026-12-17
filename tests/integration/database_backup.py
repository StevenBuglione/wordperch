"""Exercise installed backup commands against isolated WordPerch state, and backups the owner starts in Admin → Jobs.

The backup jobs run on the server WORDPERCH_TEST_SERVER names (kotlin, the default, or rust: the front door at
WORDPERCH_RUST_SERVER, which runs backups itself, #267). Each must verify and restore with the installed commands. On
the front door a backup also runs while its Kotlin child is stopped (SIGSTOP), which shows the front door runs it.
"""
import json
from hashlib import sha256
import os
from pathlib import Path
import signal
import socket
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import stop  # noqa: E402
from kavita_contract import WordPerch  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "services/server/build/install/wordperch/bin/wordperch"
# What a restore clears or rewrites (DatabaseBackup.restore): sessions, devices, the job queue and pending work.
VOLATILE = {"admin_session", "bootstrap_challenge", "library_replacement_review", "shared_reading_receipt",
            "shared_reading", "voice_bookmark_turn", "display_command_receipt", "display_reader_session",
            "display_device", "display_pairing", "reading_evidence_writer", "reader_session", "local_provider_grant",
            "ai_operation", "ai_card_action", "ai_card_review", "metadata_schedule", "metadata_job", "server_job",
            "study_prompt_job"}


def run():
    with TemporaryDirectory(prefix="wordperch-backup-test-") as temp:
        directory = Path(temp)
        active, target, snapshot = (directory / item for item in ("active", "restored", "snapshot"))

        def command(*args, state=active, expected=0):
            env = {**os.environ, "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(directory / "assets")}
            run = subprocess.run([BIN, *args], env=env, text=True, capture_output=True, timeout=20)
            assert run.returncode == expected, run.stderr
            return run.stdout.strip().splitlines()[-1] if run.stdout.strip() else ""

        # A typo must not create or upgrade a database.
        command("backup", "unknown", snapshot, expected=1)
        assert not active.exists() and not (directory / "assets").exists()

        command("admin", "claim")
        with sqlite3.connect(active / "wordperch.sqlite3") as db:
            db.execute("UPDATE installation SET owner='Fixture Owner' WHERE singleton=1")
            db.execute("INSERT INTO installation_audit(action,occurred_at) VALUES('fixture-pre-backup',1)")
        captured = json.loads(command("backup", "create", snapshot))
        assert captured == json.loads(command("backup", "verify", snapshot))
        with sqlite3.connect(active / "wordperch.sqlite3") as db:
            db.execute("INSERT INTO installation_audit(action,occurred_at) VALUES('fixture-post-backup',2)")
        assert captured == json.loads(command("backup", "restore", snapshot, target))
        with sqlite3.connect(target / "wordperch.sqlite3") as db:
            assert db.execute("SELECT owner FROM installation").fetchone() == ("Fixture Owner",)
            assert db.execute("SELECT 1 FROM installation_audit WHERE action='fixture-pre-backup'").fetchone() == (1,)
            assert db.execute("SELECT 1 FROM installation_audit WHERE action='fixture-post-backup'").fetchone() is None
        assert len(command("admin", "recover", state=target)) == 43
        command("backup", "restore", snapshot, target, expected=1)
        with (snapshot / "wordperch.sqlite3").open("ab") as file:
            file.write(b"invalid fixture trailer")
        command("backup", "verify", snapshot, expected=1)
        rejected = directory / "rejected"
        command("backup", "restore", snapshot, rejected, expected=1)
        assert not rejected.exists()
        print("Installed SQLite backup, checksum verification, isolated restore and corruption refusal passed.")
        originals = directory / "assets" / "originals"
        originals.mkdir()
        original = b"Synthetic original for snapshot membership and checksum coverage."
        fingerprint = sha256(original).hexdigest()
        name = fingerprint + ".epub"
        (originals / name).write_bytes(original)
        (originals / ("f" * 64 + ".epub")).write_bytes(b"Unreferenced fixture bytes")
        with sqlite3.connect(active / "wordperch.sqlite3") as db:
            db.execute("PRAGMA foreign_keys=ON")
            db.execute("INSERT INTO library_connection(id, generation, base_url) VALUES('synthetic',1,'https://fixture.example')")
            db.execute("INSERT INTO library_series(id) VALUES('series')")
            db.execute("INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at) VALUES('series','series','synthetic','1','origin',0)")
            db.execute("INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('edition','series',?,'text-v1')", (fingerprint,))
        paired = directory / "paired"
        bundle = json.loads(command("backup", "create-with-originals", paired))
        assert bundle["format"] == 2 and bundle["originals"] == [{"sha256": fingerprint, "bytes": len(original)}]
        assert sorted(item.name for item in (paired / "originals").iterdir()) == [name]
        restored = directory / "paired-state"
        assert bundle == json.loads(command("backup", "restore", paired, restored))
        assert (restored / "originals" / name).read_bytes() == original
        (paired / "originals" / name).write_bytes(b"tampered")
        command("backup", "verify", paired, expected=1)
        command("backup", "restore", paired, directory / "tampered", expected=1)
        assert not (directory / "tampered").exists()
        (originals / name).unlink()
        command("backup", "create-with-originals", directory / "missing", expected=1)
        assert not (directory / "missing").exists()
        print("Matched database/original restore passed with exact membership and corrupt or absent originals refused.")


def synthetic_original(state: Path, assets: Path):
    """An original the editions name, as a book the server prepared would leave."""
    original = b"Synthetic original for a backup job."
    fingerprint = sha256(original).hexdigest()
    (assets / "originals").mkdir(parents=True, exist_ok=True)
    (assets / "originals" / (fingerprint + ".epub")).write_bytes(original)
    with sqlite3.connect(state / "wordperch.sqlite3") as db:
        db.execute("INSERT INTO library_connection(id, generation, base_url) VALUES('synthetic',1,'https://fixture.example')")
        db.execute("INSERT INTO library_series(id) VALUES('series')")
        db.execute("INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('edition','series',?,'text-v1')",
                   (fingerprint,))
    return fingerprint, original


def kotlin_child(rust: int) -> int:
    """The Kotlin server the front door runs."""
    children = []
    for task in Path(f"/proc/{rust}/task").iterdir():
        children += (task / "children").read_text().split()
    assert len(children) == 1, f"the front door runs {children}"
    return int(children[0])


def wait_done(db_path: Path, job: str, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        with sqlite3.connect(db_path) as db:
            row = db.execute("SELECT state, failure, done, total FROM server_job WHERE id=?", (job,)).fetchone()
        if row and row[0] not in ("queued", "running"):
            assert row[:2] == ("done", None) and row[2] == row[3], f"the backup ended {row}"
            return
        time.sleep(.2)
    raise TimeoutError(f"backup {job} did not finish")


def restored_alike(directory: Path, command, live: Path, backup: Path, fingerprint: str, original: bytes):
    """The installed commands verify the backup and restore it into a new state equal to the live one."""
    manifest = json.loads(command("backup", "verify", backup))
    assert manifest["format"] == 2 and manifest["originals"] == [{"sha256": fingerprint, "bytes": len(original)}]
    target = directory / ("restored-" + backup.name)
    assert manifest == json.loads(command("backup", "restore", backup, target))
    assert (target / "originals" / (fingerprint + ".epub")).read_bytes() == original
    with sqlite3.connect(live) as a, sqlite3.connect(target / "wordperch.sqlite3") as b:
        tables = [t for (t,) in a.execute("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'")]
        compared = 0
        for table in tables:
            if table in VOLATILE:
                continue
            rows = [sorted(map(repr, db.execute(f'SELECT * FROM "{table}"'))) for db in (a, b)]
            assert rows[0] == rows[1], f"{table} differs after restore"
            compared += 1
    assert compared > 50, compared


def jobs():
    """Backups the owner starts in Admin → Jobs, restored with the installed commands."""
    kind = os.environ.get("WORDPERCH_TEST_SERVER", "kotlin")
    with TemporaryDirectory(prefix="wordperch-backup-job-") as temp:
        directory = Path(temp)
        state, assets, backups = directory / "state", directory / "assets", directory / "backups"
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        env = {"HOME": str(directory), "PATH": os.environ["PATH"], "LANG": "C.UTF-8",
               "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(assets),
               "WORDPERCH_PLUGINS_DIR": str(directory / "plugins"), "WORDPERCH_KEY_FILE": str(directory / "key"),
               "WORDPERCH_BACKUP_DIR": str(backups), "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
               "WORDPERCH_WEB_DIR": str(ROOT / "apps/flutter/build/reader"),
               "WORDPERCH_PORT": str(port), "WORDPERCH_LOCAL_PORT": str(port)}

        def command(*args, expected=0):
            run = subprocess.run([BIN, *args], env=env, text=True, capture_output=True, timeout=60)
            assert run.returncode == expected, run.stderr
            return run.stdout.strip().splitlines()[-1] if run.stdout.strip() else ""
        command("admin", "init-key")
        claim = command("admin", "claim")
        fingerprint, original = synthetic_original(state, assets)
        server = [BIN]
        if kind == "rust":
            rust = Path(os.environ.get("WORDPERCH_RUST_SERVER", ROOT / "target/release/wordperch"))
            assert rust.is_file(), "Set WORDPERCH_RUST_SERVER to the Rust server, or build it (docs/contributing/rust.md)."
            server, env["WORDPERCH_KOTLIN_SERVER"] = [rust], str(BIN)
        log = (directory / "server.log").open("w")
        process = subprocess.Popen(server, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            wp = WordPerch(port)
            wp.origin = f"http://127.0.0.1:{port}"
            deadline = time.monotonic() + 120
            while True:
                try:
                    wp.request("setup/status")
                    break
                except OSError:
                    assert time.monotonic() < deadline and process.poll() is None, \
                        "the server did not start: " + (directory / "server.log").read_text()[-3000:]
                    time.sleep(.1)
            _, owner = wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
            listed, _ = wp.request("admin/jobs/backup", body={}, session=owner)
            (job,) = [j["id"] for j in listed["jobs"] if j["kind"] == "backup"]
            wait_done(state / "wordperch.sqlite3", job)
            (first,) = list(backups.iterdir())
            restored_alike(directory, command, state / "wordperch.sqlite3", first, fingerprint, original)
            print(f"A backup job on {kind} verified and restored with the installed commands.")
            if kind == "rust":
                frozen_kotlin(directory, command, state, backups, process.pid, (fingerprint, original), first)
        finally:
            stop(process)


def frozen_kotlin(directory, command, state, backups, rust, original, first):
    """A backup queued while the Kotlin child is stopped runs all the same: the front door runs backups."""
    child = kotlin_child(rust)
    os.kill(child, signal.SIGSTOP)
    try:
        now = int(time.time())
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            (position,) = db.execute("SELECT coalesce(max(position), 0) + 1 FROM server_job").fetchone()
            db.execute("INSERT INTO server_job(id, kind, subject, title, state, position, created_at)"
                       " VALUES('frozen', 'backup', 'server', 'Back up the server', 'queued', ?, ?)", (position, now))
        wait_done(state / "wordperch.sqlite3", "frozen")
    finally:
        os.kill(child, signal.SIGCONT)
    (second,) = [b for b in backups.iterdir() if b != first]
    restored_alike(directory, command, state / "wordperch.sqlite3", second, *original)
    print("With its Kotlin child stopped, the front door ran a backup that verified and restored.")


if __name__ == "__main__":
    run()
    jobs()
