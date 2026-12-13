"""Build V1-format test archives for the Kotlin migration commands, including committed WAL pages."""
import json
from pathlib import Path
import sqlite3
import tempfile
import time
from zipfile import ZIP_DEFLATED, ZipFile


def snapshot(database, vault, destination):
    if not database.is_file() or not vault.is_dir():
        raise FileNotFoundError("The database and Obsidian vault must both exist.")
    # A DB copy includes committed writes even when the source has a WAL.
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch:
        copy = Path(scratch) / "library.sqlite3"
        source = sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True, timeout=15)
        backup = sqlite3.connect(copy)
        try:
            source.backup(backup, pages=128, sleep=.05)
            if backup.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
                raise ValueError("The snapshot did not pass SQLite integrity_check.")
        finally:
            backup.close()
            source.close()
        count = 0
        with ZipFile(destination, "x", compression=ZIP_DEFLATED, compresslevel=5) as archive:
            archive.write(copy, "library.sqlite3")
            for path in sorted(vault.rglob("*")):
                relative = path.relative_to(vault)
                if path.is_symlink() or not path.is_file() or any(part in (".git", ".trash") for part in relative.parts):
                    continue
                try:
                    data = path.read_bytes()
                except FileNotFoundError:
                    continue  # Obsidian moved a note while the vault was being copied.
                archive.writestr("Vault/" + relative.as_posix(), data)
                count += 1
            archive.writestr("manifest.json", json.dumps({"format": 1, "created": time.time_ns(),
                "vaultFiles": count, "database": "library.sqlite3"}))
    with ZipFile(destination) as archive:
        failing_member = archive.testzip()
        if failing_member:
            raise ValueError("The snapshot ZIP failed its checksum test.")
    return count
