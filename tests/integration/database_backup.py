"""Exercise installed backup commands against isolated WordPerch state."""
import json
from hashlib import sha256
import os
from pathlib import Path
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "services/server/build/install/wordperch/bin/wordperch"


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


if __name__ == "__main__":
    run()
