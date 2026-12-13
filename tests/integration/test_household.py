"""Rehearse the private host's release guardrails without a real service or device."""
from contextlib import closing
import os
from pathlib import Path
import runpy
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]


class HouseholdTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.root = Path(d.name)
        with patch.dict(os.environ, WORDPERCH_HOME=d.name):
            self.h = runpy.run_path(str(ROOT / "tools/release/household"))
        for item in ["data/assets", "data/state", "data/plugins", "backups", "releases",
                     "server/bin", "web"]:
            (self.root / item).mkdir(parents=True)
        (self.root / "data/key.tink").write_text("synthetic fixture only")
        (self.root / "server/bin/wordperch").write_text("fixture")
        (self.root / "web/index.html").write_text("fixture")
        (self.root / "app.apk").write_text("fixture")
        self.db = self.root / "data" / self.h["DB"]
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("""
                create table flyway_schema_history(installed_rank, version, success);
                insert into flyway_schema_history values(1, '42', 1);
                create table reading_edition(source_sha256);
                create table reader_note(id, body);
                insert into reader_note values(1, 'original');
            """)
        for number in [200, 201]:
            self.h["stage"](number, "fixture", self.root / "server", self.root / "web", self.root / "app.apk")
        self.h["select"](self.h["release"](200))

    def edit(self):
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("update reader_note set body='later'")

    def test_corrupt_snapshot_and_artifact_are_rejected(self):
        snap = self.h["backup"]("manual")
        (snap / "data/key.tink").write_text("different key")
        with self.assertRaisesRegex(RuntimeError, "checksum"):
            self.h["verify"](snap)
        (self.h["release"](201) / "web/index.html").write_text("tampered")
        with self.assertRaisesRegex(RuntimeError, "verification"):
            self.h["promote"](201)
        self.assertEqual("200", (self.root / "current").resolve().name)

    def test_guard_detects_changed_note_even_if_row_count_is_unchanged(self):
        snap = self.h["backup"]("manual")
        self.edit()
        with self.assertRaisesRegex(RuntimeError, "reader_note"):
            self.h["inspect"](self.root / "data", snap / "data")

    def test_restore_retains_newer_edits_and_matches_code_to_data(self):
        snap = self.h["backup"]("manual")
        self.h["select"](self.h["release"](201))
        self.edit()
        calls = []
        with patch.dict(self.h["restore"].__globals__, service=calls.append, ready=lambda: None):
            self.h["restore"](snap.name)
        self.assertEqual(["stop", "start"], calls)
        self.assertEqual("200", (self.root / "current").resolve().name)
        for file, value in [(self.db, "original"), (next(self.root.glob("retained-*/state/*.sqlite3")), "later")]:
            with closing(sqlite3.connect(file)) as conn:
                self.assertEqual(value, conn.execute("select body from reader_note").fetchone()[0])

    def test_missing_original_never_publishes_snapshot(self):
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("insert into reading_edition values('" + 'a' * 64 + "')")
        with self.assertRaises(FileNotFoundError):
            self.h["backup"]("manual")
        self.assertEqual([], list((self.root / "backups").iterdir()))

    def test_failed_rehearsal_leaves_the_live_service_running(self):
        calls = []

        def fail(build, snapshot):
            raise RuntimeError("incompatible upgrade")

        with patch.dict(self.h["promote"].__globals__, service=calls.append, ready=lambda: None, rehearse=fail):
            with self.assertRaisesRegex(RuntimeError, "incompatible"):
                self.h["promote"](201)
        self.assertEqual([], calls)
        self.assertEqual("200", (self.root / "current").resolve().name)

    def test_damaged_recovery_still_verifies_backup_and_keeps_damaged_files(self):
        snap = self.h["backup"]("manual")
        self.db.write_bytes(b"damaged")
        calls = []
        with patch.dict(self.h["restore"].__globals__, service=calls.append, ready=lambda: None):
            with self.assertRaises(sqlite3.DatabaseError):
                self.h["restore"](snap.name)
            self.assertEqual(b"damaged", self.db.read_bytes())
            self.h["restore"](snap.name, damaged=True)
            (snap / "data/key.tink").write_text("altered")
            with self.assertRaisesRegex(RuntimeError, "checksum"):
                self.h["restore"](snap.name, damaged=True)
        self.assertEqual(["stop", "start", "stop", "start"], calls)
        self.assertEqual(b"damaged", next(self.root.glob("retained-damaged-*/state/*.sqlite3")).read_bytes())
        self.assertEqual("42", self.h["inspect"](self.root / "data"))
