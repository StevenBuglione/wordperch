"""Snapshot a Wordperch workspace and publish it via a restricted Synology SFTP key."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import sqlite3
import subprocess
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


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def publish(local, host, folder, identity, known_hosts):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+@[A-Za-z0-9.-]+", host):
        raise ValueError("Invalid SFTP destination.")
    if not re.fullmatch(r"/[A-Za-z0-9_/-]+", folder) or ".." in PurePosixPath(folder).parts:
        raise ValueError("Invalid NAS folder.")
    expected = digest(local)
    remote = str(PurePosixPath(folder) / local.name)
    verify = local.with_name("verified-" + local.name)
    commands = ["sftp", "-q", "-b", "-", "-i", str(identity), "-oIdentitiesOnly=yes",
        "-oStrictHostKeyChecking=yes", "-oUserKnownHostsFile=" + str(known_hosts),
        "-oConnectTimeout=12", "-oServerAliveInterval=20", "-oServerAliveCountMax=3", host]
    def batch(*lines):
        subprocess.run(commands, input="\n".join(lines) + "\n", text=True, check=True, timeout=240)
    batch(f'put "{local}" "{remote}.partial"', f'get "{remote}.partial" "{verify}"')
    if digest(verify) != expected:
        raise ValueError("Synology returned different bytes. The snapshot was left unpublished.")
    batch(f'rename "{remote}.partial" "{remote}"')
    return expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("db", "vault", "identity", "known-hosts"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--host", required=True)
    parser.add_argument("--folder", required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="wordperch-snapshot-") as directory:
        filename = time.strftime("wordperch-%Y%m%dT%H%M%SZ.zip", time.gmtime())
        path = Path(directory) / filename
        files = snapshot(args.db, args.vault, path)
        sha = publish(path, args.host, args.folder, args.identity, args.known_hosts)
        print(f"Verified Synology snapshot {filename} | vault files: {files} | sha256: {sha}")


if __name__ == "__main__":
    main()
