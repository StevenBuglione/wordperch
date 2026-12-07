"""Exercise the installed JVM inventory command against the actual V1 snapshot format."""
import hashlib
import json
from pathlib import Path
import os
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZIP_STORED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "server"))
from nas_backup import snapshot

EXEC = ROOT / "services/server/build/install/wordperch/bin/wordperch"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    with TemporaryDirectory(prefix="wordperch-v1-test-") as path:
        root = Path(path)
        data = root / "fixture"
        subprocess.run(["python3", str(ROOT / "fixtures/v2/generate.py"), str(data)], check=True)
        forbidden_state = root / "unexpected-v2-state"
        environment = {
            **os.environ,
            "WORDPERCH_STATE_DIR": str(forbidden_state),
            "WORDPERCH_ASSETS_DIR": str(root / "unexpected-assets"),
        }

        def inspect(archive, expected_error=None, mode="inventory"):
            result = subprocess.run([str(EXEC), "legacy", mode, str(archive)], capture_output=True,
                                    text=True, env=environment, timeout=15)
            if expected_error:
                assert result.returncode and expected_error in result.stderr and not result.stdout, result.stderr
                return
            assert result.returncode == 0, result.stderr
            return json.loads(result.stdout)

        for name, expected_count in (("early", 2), ("populated", 9)):
            source = data / "legacy" / name
            db = source / "library.sqlite3"
            before = digest(db)
            vault = source / "vault"
            vault.mkdir(exist_ok=True)
            archive = root / (name + ".zip")
            snapshot(db, vault, archive)
            report = inspect(archive)
            assert inspect(archive) == report
            dry = inspect(archive, mode="dry-run")
            assert dry == inspect(archive, mode="dry-run")
            assert dry["inventory"] == report
            first, second = dry["bookmarks"]
            assert first["record"] == 1 and first["disposition"] == "reanchor_review_required"
            assert first["legacyIndex"] == 1 and first["legacyUtf16Offset"] == 4
            assert len(first["sourceSha256"]) == 64
            assert second["record"] == 2 and second["disposition"] == "coarse_position"
            assert report["archiveSha256"] == digest(archive) and report["format"] == 1
            assert len(report["tables"]) == expected_count and digest(db) == before
            assert report["files"][0]["category"] == "database"
            assert len(report["files"]) == (3 if name == "populated" else 1)
            assert {r["name"]: r["rows"] for r in report["tables"]}["progress"] == 2
            if name == "populated":
                assert {r["name"]: r["rows"] for r in report["tables"]}["structured_note_revisions"] == 2
                assert all(file["category"] == "markdown_note" for file in report["files"][1:])
                assert "Renamed arrival" not in json.dumps(report)
                assert "Red stands out" not in json.dumps(report)

        traversal = root / "traversal.zip"
        with ZipFile(root / "populated.zip") as safe, ZipFile(traversal, "w") as unsafe:
            for name in safe.namelist():
                unsafe.writestr(name, safe.read(name))
            unsafe.writestr("Vault/../escaped.md", "blocked")
        inspect(traversal, "unsupported path")
        assert not (root / "escaped.md").exists()

        links = root / "symlink.zip"
        with ZipFile(root / "populated.zip") as safe, ZipFile(links, "w") as unsafe:
            for name in safe.namelist():
                unsafe.writestr(name, safe.read(name))
            link = ZipInfo("Vault/link.md")
            link.create_system = 3
            link.external_attr = 0o120777 << 16
            unsafe.writestr(link, "../outside")
        inspect(links, "unsupported path")

        corrupted = root / "corrupted.zip"
        with ZipFile(root / "populated.zip") as good, ZipFile(corrupted, "w", ZIP_STORED) as bad:
            for name in good.namelist():
                bad.writestr(name, good.read(name))
        contents = corrupted.read_bytes()
        changed = contents.replace(b"An edited note about arrival.", b"Doctored stored note content.", 1)
        assert len(changed) == len(contents) and changed != contents
        corrupted.write_bytes(changed)
        inspect(corrupted, "CRC check")
        inspect(corrupted, "CRC check", mode="dry-run")

        unknown = root / "unsupported-db.zip"
        database = root / "unrelated.sqlite3"
        with sqlite3.connect(database) as db:
            db.execute("CREATE TABLE elsewhere (id INTEGER)")
        snapshot(database, data / "legacy/early/vault", unknown)
        inspect(unknown, "Unrecognized V1 database schema")
        assert not forbidden_state.exists() and not (root / "unexpected-assets").exists()
    print("V1 snapshot inventory and bookmark dry run verified on early and populated data. Traversal, symlink, CRC and unrelated database refused.")


if __name__ == "__main__":
    main()
