"""Exercise installed backup commands against isolated WordPerch state, and backups the owner starts in Admin → Jobs.

The commands and backup jobs run on the server at WORDPERCH_RUST_SERVER (default target/release/wordperch), which runs
the `admin` and `backup` commands and backup jobs itself (#267). Each backup must verify and restore with the installed
commands, the restored state must start, and each refusal must exit 1 with its reason and write nothing.
"""
from collections import Counter
import json
from hashlib import sha256
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import stop  # noqa: E402
from kavita_contract import WordPerch  # noqa: E402
from servers import rust_server, server_kind  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
KIND = server_kind()
# The installed commands: the server's own.
CLI = rust_server()
# What a restore clears or rewrites (sessions, devices, the job queue and pending work), and what the server notices
# about itself while it runs (its alerts and the newest version it saw).
VOLATILE = {"admin_session", "bootstrap_challenge", "library_replacement_review", "shared_reading_receipt",
            "shared_reading", "voice_bookmark_turn", "display_command_receipt", "display_reader_session",
            "display_device", "display_pairing", "reading_evidence_writer", "reader_session", "local_provider_grant",
            "ai_operation", "ai_card_action", "ai_card_review", "metadata_schedule", "metadata_job", "server_job",
            "study_prompt_job", "server_alert", "server_release", "session_device", "admin_account",
            "admin_trusted_device", "admin_session_device", "admin_approval"}
# What a restore adds: the plugins the backup used are checked at the next start, and copying backups isn't set up any
# more, since no backup holds the storage's address and keys.
NOTED = {"server_setting": [repr(("backups.storage_lost", "yes")), repr(("plugins.restored", "yes"))]}


# The parts of the server that became plugins. The first start notes each one as done.
PARTS = ("wordperch-kavita", "s3-storage", "wordperch-realtime")


def same_after_restore(table: str, live: list[str], restored: list[str], when="after restore"):
    """The restored rows are the live ones and what a restore adds. Anything else is named."""
    expected = sorted(live + NOTED.get(table, []))
    missing, extra = Counter(expected) - Counter(restored), Counter(restored) - Counter(expected)
    assert not missing and not extra, \
        f"{table} differs {when}: missing {list(missing.elements())}, unexpected {list(extra.elements())}"


def wait_plugins(db_path: Path, process, seconds=60):
    """Wait until the first start has finished with its plugins, which it does while it already answers. It notes
    each part as done, putting in the ones that were in use, and then keeps the shelf's block list."""
    deadline = time.monotonic() + seconds
    notes, blocks = {}, []
    while time.monotonic() < deadline and process.poll() is None:
        with sqlite3.connect(db_path) as db:
            notes = dict(db.execute("SELECT name, value FROM server_setting WHERE name LIKE 'plugins.adopt.%'"))
            blocks = [source for (source,) in db.execute("SELECT source FROM plugin_block_list")]
        if notes == {f"plugins.adopt.{part}": "done" for part in PARTS} and blocks == ["wordperch"]:
            return
        time.sleep(.1)
    raise AssertionError(f"the start never finished with its plugins: {notes}, block lists {blocks}")


def run():
    with TemporaryDirectory(prefix="wordperch-backup-test-") as temp:
        directory = Path(temp)
        active, target, snapshot = (directory / item for item in ("active", "restored", "snapshot"))

        def command(*args, state=active, expected=0):
            env = {**os.environ, "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(directory / "assets")}
            run = subprocess.run([CLI, *args], env=env, text=True, capture_output=True, timeout=60)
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
            same_after_restore(table, *rows)
            compared += 1
    assert compared > 50, compared


def jobs():
    """Backups the owner starts in Admin → Jobs, restored with the installed commands."""
    kind = KIND
    with TemporaryDirectory(prefix="wordperch-backup-job-") as temp:
        directory = Path(temp)
        state, assets, backups = directory / "state", directory / "assets", directory / "backups"
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        env = {"HOME": str(directory), "PATH": os.environ["PATH"], "LANG": "C.UTF-8",
               "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(assets),
               "WORDPERCH_PLUGINS_DIR": str(directory / "plugins"), "WORDPERCH_KEY_FILE": str(directory / "key"),
               "WORDPERCH_SHELF_DIR": str(ROOT / "plugins/shelf"),
               "WORDPERCH_BACKUP_DIR": str(backups), "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
               "WORDPERCH_UPDATE_CHECK": "off", "WORDPERCH_OUTSIDE_SOURCES": "off", "WORDPERCH_NIGHTLY_BACKUPS": "off",
               "WORDPERCH_WEB_DIR": str(ROOT / "apps/flutter/build/reader"),
               "WORDPERCH_PORT": str(port), "WORDPERCH_LOCAL_PORT": str(port)}

        def command(*args, expected=0):
            run = subprocess.run([CLI, *args], env=env, text=True, capture_output=True, timeout=60)
            assert run.returncode == expected, run.stderr
            return run.stdout.strip().splitlines()[-1] if run.stdout.strip() else ""
        command("admin", "init-key")
        claim = command("admin", "claim")
        fingerprint, original = synthetic_original(state, assets)
        server = [CLI]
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
            wait_plugins(state / "wordperch.sqlite3", process)
            listed, _ = wp.request("admin/jobs/backup", body={}, session=owner)
            (job,) = [j["id"] for j in listed["jobs"] if j["kind"] == "backup"]
            wait_done(state / "wordperch.sqlite3", job)
            (first,) = list(backups.iterdir())
            restored_alike(directory, command, state / "wordperch.sqlite3", first, fingerprint, original)
            print(f"A backup job on {kind} verified and restored with the installed commands.")
        finally:
            stop(process)


def installed(binary: Path, state: Path, assets: Path, *args, expected=0, env=None):
    """One command of `binary` on that state: its answer's last line, or its refusal's last line on stderr."""
    env = {**os.environ, **(env or {}), "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(assets)}
    run = subprocess.run([binary, *map(str, args)], env=env, text=True, capture_output=True, timeout=60)
    assert run.returncode == expected, (binary, args, run.stderr)
    stream = run.stdout if expected == 0 else run.stderr
    assert expected == 0 or run.stdout == "", run.stdout
    return stream.strip().splitlines()[-1] if stream.strip() else ""


def round_trips():
    """Each kind of backup verifies and restores with the same answer, into a state equal to the live one that starts
    again."""
    with TemporaryDirectory(prefix="wordperch-backup-round-trip-") as temp:
        directory = Path(temp)
        state, assets = directory / "state", directory / "assets"
        installed(CLI, state, assets, "admin", "claim")
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            db.execute("UPDATE installation SET owner='Fixture Owner' WHERE singleton=1")
        fingerprint, original = synthetic_original(state, assets)
        for create in ("create", "create-with-originals"):
            snapshot = directory / create
            made = installed(CLI, state, assets, "backup", create, snapshot)
            assert made == installed(CLI, state, assets, "backup", "verify", snapshot)
            target = directory / f"{create}-restored"
            assert made == installed(CLI, state, assets, "backup", "restore", snapshot, target)
            if create == "create-with-originals":
                assert json.loads(made)["originals"] == [{"sha256": fingerprint, "bytes": len(original)}]
                assert (target / "originals" / (fingerprint + ".epub")).read_bytes() == original
            with sqlite3.connect(state / "wordperch.sqlite3") as a, sqlite3.connect(target / "wordperch.sqlite3") as b:
                tables = [t for (t,) in a.execute("SELECT name FROM sqlite_schema WHERE type='table'")]
                for table in tables:
                    if table not in VOLATILE and not table.startswith("sqlite_"):
                        rows = [sorted(map(repr, db.execute(f'SELECT * FROM "{table}"'))) for db in (a, b)]
                        same_after_restore(table, *rows, when=f"after the {create} backup restored")
            # The restored state starts.
            assert len(installed(CLI, target, directory / "restored-assets", "admin", "recover")) == 43
        print("The installed commands verified and restored both kinds of backup.")


def refusals():
    """Each command line the server must refuse exits 1 with its reason on stderr and nothing on stdout."""
    with TemporaryDirectory(prefix="wordperch-backup-refusals-") as temp:
        root = Path(temp)
        state, assets = root / "state", root / "assets"
        seen = [installed(CLI, state, assets, "backup", "unknown", root, expected=1),
                installed(CLI, state, assets, "admin", "init-key", expected=1),
                installed(CLI, state, assets, "admin", "recover", expected=1)]
        installed(CLI, state, assets, "admin", "claim")
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            db.execute("UPDATE installation SET owner='Fixture Owner' WHERE singleton=1")
        seen.append(installed(CLI, state, assets, "admin", "claim", expected=1))
        installed(CLI, state, assets, "backup", "create", root / "snapshot")
        seen += [installed(CLI, state, assets, "backup", "create", root / "snapshot", expected=1),
                 installed(CLI, state, assets, "backup", "restore", root / "snapshot", state, expected=1),
                 installed(CLI, state, assets, "backup", "verify", root / "nothing", expected=1)]
        with (root / "snapshot" / "wordperch.sqlite3").open("ab") as file:
            file.write(b"invalid fixture trailer")
        seen.append(installed(CLI, state, assets, "backup", "verify", root / "snapshot", expected=1))
        key = root / "key"
        assert installed(CLI, state, assets, "admin", "init-key", env={"WORDPERCH_KEY_FILE": str(key)}) == ""
        assert key.stat().st_mode & 0o777 == 0o600
        seen.append(installed(CLI, state, assets, "admin", "init-key", expected=1, env={"WORDPERCH_KEY_FILE": str(key)}))
        assert all(seen), seen
        print(f"The installed commands refused {len(seen)} command lines with their reasons.")


if __name__ == "__main__":
    run()
    round_trips()
    refusals()
    jobs()
