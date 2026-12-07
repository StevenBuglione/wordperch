"""Exercise installed backup commands against isolated WordPerch state."""
import json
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


if __name__ == "__main__":
    run()
