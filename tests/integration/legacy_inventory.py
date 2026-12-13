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
sys.path.insert(0, str(Path(__file__).resolve().parent))
from snapshot_fixture import snapshot

EXEC = ROOT / "services/server/build/install/wordperch/bin/wordperch"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    with TemporaryDirectory(prefix="wordperch-v1-test-") as path:
        root = Path(path)
        data = root / "fixture"
        subprocess.run(["python3", str(ROOT / "tests/fixtures/generate.py"), str(data)], check=True)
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
        state = root / "isolated-v2-state"
        apply_environment = {**environment, "WORDPERCH_STATE_DIR": str(state), "WORDPERCH_ASSETS_DIR": str(root / "isolated-assets")}
        subprocess.run([str(EXEC), "admin", "claim"], env=apply_environment, check=True, capture_output=True, timeout=15)
        review = inspect(root / "populated.zip", mode="dry-run")
        fingerprint = review["bookmarks"][0]["sourceSha256"]
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            db.execute("PRAGMA foreign_keys=ON")
            db.execute("INSERT INTO library_connection(id,generation,base_url) VALUES('fixture',1,'https://fixture.example')")
            db.execute("INSERT INTO library_active_source VALUES(1,'fixture')")
            db.execute("INSERT INTO library_series(id,connection_id,upstream_id) VALUES('book','fixture',1)")
            db.execute("INSERT INTO reading_edition VALUES('edition','book',?,'wp-epub-text-1')", (fingerprint,))
            db.execute("INSERT INTO reading_resource VALUES('edition','chapter-1.xhtml','A📖 red bird','hash')")
            for number, reader in enumerate(("reader", "other"), 1):
                db.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'fixture',?,'Fixture',X'01',1)",
                           (reader, number))
        approval = {"archiveSha256": review["inventory"]["archiveSha256"], "record": 1, "reader": "reader",
                    "edition": "edition", "href": "chapter-1.xhtml", "offset": 4, "quote": "red bird", "expectedRevision": 0}
        selection = root / "selection.json"
        original_archive = digest(root / "populated.zip")

        def apply(expected=None, **changes):
            selection.write_text(json.dumps({**approval, **changes}))
            result = subprocess.run([str(EXEC), "legacy", "apply-bookmark", str(root / "populated.zip"), str(selection)],
                                    env=apply_environment, text=True, capture_output=True, timeout=15)
            if expected:
                assert result.returncode != 0 and expected in result.stderr, result.stderr
                return None
            assert result.returncode == 0, result.stderr
            return json.loads(result.stdout.strip().splitlines()[-1])

        apply("reviewed V1 archive", archiveSha256="f" * 64)
        apply("verified EPUB", record=2)
        apply("UTF-16", offset=2)
        apply("revision or earlier import", expectedRevision=5)
        imported = apply()
        assert imported["checkpoint"] == {"href": "chapter-1.xhtml", "offset": 4, "revision": 1}
        assert imported == apply()
        apply("different reviewed import", reader="other")
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            assert db.execute("SELECT principal_id,utf16_offset,revision FROM reading_checkpoint").fetchall() == [("reader", 4, 1)]
            assert db.execute("SELECT count(*) FROM installation_audit WHERE action='legacy-bookmark-applied'").fetchone() == (1,)
            assert db.execute("SELECT count(*) FROM legacy_bookmark_receipt").fetchone() == (1,)
        approved_note = {key: approval[key] for key in ("archiveSha256", "reader", "edition", "href")}
        approved_note.update(note="10000000-0000-4000-8000-000000000001", offset=0)

        def apply_note(expected=None, **changes):
            selection.write_text(json.dumps({**approved_note, **changes}))
            result = subprocess.run([str(EXEC), "legacy", "apply-note", str(root / "populated.zip"), str(selection)],
                                    env=apply_environment, text=True, capture_output=True, timeout=15)
            if expected:
                assert result.returncode != 0 and expected in result.stderr, result.stderr
                return None
            assert result.returncode == 0, result.stderr
            return json.loads(result.stdout.strip().splitlines()[-1])

        apply_note("reviewed V1 archive", archiveSha256="f" * 64)
        apply_note("reviewed UTF-16 position", offset=2)
        apply_note("Missing or invalid V1 structured note", note="unknown")
        note = apply_note()
        assert note["revisions"] == 2 and note == apply_note()
        apply_note("different reviewed import", reader="other")
        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            owner, original, content = db.execute(
                "SELECT principal_id,original_reflection,content FROM saved_study_note WHERE id=?", (note["noteId"],)
            ).fetchone()
            assert owner == "reader" and original == "Red stands out."
            assert json.loads(content) == {"question": "The red bird", "quote": "A📖 red bird", "href": "chapter-1.xhtml",
                                           "start": 0, "end": 12}
            assert db.execute("SELECT revision,reflection FROM study_note_revision").fetchall() == [(2, "The bird marks the arrival.")]
            history = json.loads(db.execute("SELECT history_json FROM legacy_note_receipt").fetchone()[0])
            assert [item["revision"][-1] for item in history] == ["2", "3"]
            assert history[1]["blocks"][0]["text"] == "The bird marks the arrival."

        # Import Markdown-only vault notes, TV boards, and dictation recordings with conflict quarantine.
        assets_dir = root / "isolated-assets"
        def apply_assets(expected=None, **changes):
            selection.write_text(json.dumps({"archiveSha256": review["inventory"]["archiveSha256"], "reader": "reader", **changes}))
            result = subprocess.run([str(EXEC), "legacy", "apply-assets", str(root / "populated.zip"), str(selection)],
                                    env=apply_environment, text=True, capture_output=True, timeout=15)
            if expected:
                assert result.returncode != 0 and expected in result.stderr, result.stderr
                return None
            assert result.returncode == 0, result.stderr
            return json.loads(result.stdout.strip().splitlines()[-1])

        apply_assets("reviewed V1 archive", archiveSha256="f" * 64)
        migrated_assets = apply_assets()
        assert migrated_assets["markdownImported"] == 1
        assert migrated_assets["markdownConflictQuarantined"] == 1
        assert migrated_assets["boardsImported"] == 1
        assert migrated_assets["recordingsImported"] == 1
        # Replay is strictly idempotent with zero duplicates.
        assert migrated_assets == apply_assets()
        # Substituted reader for the same archive is rejected.
        apply_assets("different reader", reader="other")

        with sqlite3.connect(state / "wordperch.sqlite3") as db:
            md_rows = db.execute("SELECT vault_path, status FROM legacy_markdown_note ORDER BY vault_path").fetchall()
            assert len(md_rows) == 2 and {status for _, status in md_rows} == {"imported", "conflict_quarantined"}
            board_sha = db.execute("SELECT asset_sha256 FROM legacy_board WHERE source_board_id='test-board'").fetchone()[0]
            assert (assets_dir / "legacy-boards" / f"{board_sha}.bin").is_file()
            rec_sha, rec_bytes = db.execute("SELECT pcm_sha256, pcm_bytes FROM legacy_recording").fetchone()
            assert rec_bytes == 16000 and (assets_dir / "legacy-recordings" / f"{rec_sha}.pcm").stat().st_size == 16000

        # Full count reconciliation accounts for 100% of inputs across all categories.
        rec_out = subprocess.run([str(EXEC), "legacy", "reconcile", str(root / "populated.zip")],
                                 env=apply_environment, text=True, capture_output=True, timeout=15)
        assert rec_out.returncode == 0, rec_out.stderr
        reconciled = json.loads(rec_out.stdout.strip().splitlines()[-1])
        assert reconciled["totalUnaccounted"] == 0
        by_cat = {item["category"]: item for item in reconciled["categories"]}
        assert by_cat["bookmarks"] == {"category": "bookmarks", "total": 2, "imported": 1, "quarantined": 1, "pendingReview": 0, "expired": 0, "unaccounted": 0}
        assert by_cat["structured_notes"]["imported"] == 1 and by_cat["structured_notes"]["pendingReview"] == 0
        assert by_cat["markdown_notes"]["imported"] == 1 and by_cat["markdown_notes"]["quarantined"] == 1
        assert by_cat["boards"]["imported"] == 1
        assert by_cat["recordings"]["imported"] == 1
        assert by_cat["display_drafts"]["expired"] == 1

        # Import per-origin device-local outboxes (web + iphone) with idempotency and cross-reader refusal.
        for origin_name, expected_recs in (("web", 0), ("iphone", 1)):
            outbox_file = data / "legacy" / "populated" / "device-inputs" / f"{origin_name}.json"
            outbox_sha = digest(outbox_file)
            selection.write_text(json.dumps({"origin": origin_name, "reader": "reader", "payloadSha256": outbox_sha}))
            out = subprocess.run([str(EXEC), "legacy", "apply-outbox", str(outbox_file), str(selection)],
                                 env=apply_environment, text=True, capture_output=True, timeout=15)
            assert out.returncode == 0, out.stderr
            receipt = json.loads(out.stdout.strip().splitlines()[-1])
            assert receipt["origin"] == origin_name and receipt["pendingNotes"] == 1 and receipt["pendingRecordings"] == expected_recs and receipt["hasProgress"]
            # Replay returns exact receipt without duplicates.
            out2 = subprocess.run([str(EXEC), "legacy", "apply-outbox", str(outbox_file), str(selection)],
                                  env=apply_environment, text=True, capture_output=True, timeout=15)
            assert out2.returncode == 0 and json.loads(out2.stdout.strip().splitlines()[-1]) == receipt
            # Different reader rejected.
            selection.write_text(json.dumps({"origin": origin_name, "reader": "other", "payloadSha256": outbox_sha}))
            bad = subprocess.run([str(EXEC), "legacy", "apply-outbox", str(outbox_file), str(selection)],
                                 env=apply_environment, text=True, capture_output=True, timeout=15)
            assert bad.returncode != 0 and "different reader" in bad.stderr

        # Verify restored backup retains migrated bookmark, structured note, Markdown notes, board, recording, and device outboxes.
        backup_dir = root / "migrated-backup"
        restored_dir = root / "migrated-restored"
        subprocess.run([str(EXEC), "backup", "create", str(backup_dir)], env=apply_environment, check=True, capture_output=True, timeout=15)
        subprocess.run([str(EXEC), "backup", "restore", str(backup_dir), str(restored_dir)], env=apply_environment, check=True, capture_output=True, timeout=15)
        with sqlite3.connect(restored_dir / "wordperch.sqlite3") as db:
            assert db.execute("SELECT count(*) FROM reading_checkpoint").fetchone() == (1,)
            assert db.execute("SELECT count(*) FROM saved_study_note").fetchone() == (1,)
            assert db.execute("SELECT count(*) FROM legacy_markdown_note").fetchone() == (2,)
            assert db.execute("SELECT count(*) FROM legacy_board").fetchone() == (1,)
            assert db.execute("SELECT count(*) FROM legacy_recording").fetchone() == (1,)
            assert db.execute("SELECT count(*) FROM legacy_client_outbox").fetchone() == (2,)

        assert digest(root / "populated.zip") == original_archive
        print("Reviewed exact bookmark import passed with duplicate, substituted principal, stale and invalid anchor cases.")
        print("Reviewed structured note import preserved the exact quote, revision chain and full original payload without duplicates.")
        print("Legacy Markdown notes (with conflict quarantine), boards, recordings, backup/restore and zero-unaccounted reconciliation passed.")
    print("V1 snapshot inventory and bookmark dry run verified on early and populated data. Traversal, symlink, CRC and unrelated database refused.")


if __name__ == "__main__":
    main()
