"""`backup export-since` and `backup import-writes` agree across the Kotlin and Rust servers (#11, #270, M10 S2b).

    tools/dev/gradlew :services:server:installDist
    tools/dev/cargo build -p wordperch-server          # or set WORDPERCH_RUST_SERVER to a build of it
    nix shell nixpkgs#jdk17 -c python3 -I tests/integration/writes_since.py

Since M10 slice S2b the `wordperch` binary runs both commands itself (wordperch_store::writes), with no server
settings and without the Kotlin child. This replays the rollback of Kotlin's WritesSinceTest on disposable installs
in a temporary folder, with synthetic readers and no library, account or network: readers write on a server after
its snapshot (Kotlin's `backup create`); four copies are restored from that snapshot (Kotlin's `backup restore`) and
written to again; then each server exports, and each export is imported by each server.

  export    both exports print the same counts, and their files are the same bytes but for `exportedAt`, owner-only.
  import    Kotlin's export imported by Rust, Rust's by Kotlin, and each by its own server: the same counts, and the
            same reader rows (each value with its SQLite type) in all four. A second import changes nothing.
  refusals  each refusal both servers check before they write: the same message and exit status 1, and no file.

It prints one JSON report and exits 1 if a check failed.
"""
from pathlib import Path
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
REFUSAL = "WordPerch could not start or run the command: "
INSTANT = re.compile(r'"exportedAt": "\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d{3}|\.\d{6}|\.\d{9})?Z"')
# The tables of the kinds export-since carries, with the columns it compares. A restore gives each card review a new
# id, so the four restored copies are compared without it.
TABLES = {
    "reading_checkpoint": "*", "confirmed_reading_range": "*", "reader_note": "*", "reader_note_revision": "*",
    "note_draft": "*", "reader_bookmark": "*", "reader_book_mark": "*", "reader_book_rating": "*",
    "reader_finish_event": "*", "reader_reading_time": "*", "reader_reading_goal": "*", "saved_study_note": "*",
    "study_note_revision": "*", "reader_study": "*",
    "ai_card_review": "principal_id, note_id, note_revision, revision, streak, due_at",
}
SHA_A, SHA_B, SHA_C = "a" * 64, "b" * 64, "c" * 64
# Seed ids start with 5ef02b00- (M10 slice S2b).
ALICE, BOB = "5ef02b00-alice", "5ef02b00-bob"
BEFORE_SNAPSHOT = [
    "INSERT INTO library_connection(id, generation, base_url) VALUES('kavita', 1, 'https://library.test')",
    f"INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES"
    f"('{ALICE}', 'kavita', '7', 'Alice', X'A1', 1), ('{BOB}', 'kavita', '8', 'Bob', X'B0', 1)",
    "INSERT INTO library_series VALUES('harbor'), ('night')",
    f"INSERT INTO reading_edition VALUES('harbor-e', 'harbor', '{SHA_A}', 'epub-text-v1'),"
    f" ('night-e', 'night', '{SHA_B}', 'epub-text-v1')",
    f"INSERT INTO reading_resource VALUES('harbor-e', 'c1.xhtml', 'The harbor at dawn.', '{SHA_A}'),"
    f" ('night-e', 'c2.xhtml', 'Night crossing.', '{SHA_B}')",
    f"INSERT INTO reading_checkpoint VALUES('{ALICE}', 'harbor-e', 'c1.xhtml', 100, 5, 1700001000, 'tv'),"
    f" ('{BOB}', 'night-e', 'c2.xhtml', 3, 1, 1700001001, NULL)",
    f"INSERT INTO confirmed_reading_range VALUES('{ALICE}', 'harbor-e', 'c1.xhtml', 0, 100)",
    "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body,"
    " chapter, created_at, updated_at, placement, revision) VALUES"
    f"('note-1', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 0, 7, 'harbor', 'Dawn.', 1, 1700001002, 1700001002, NULL, 1),"
    f"('note-2', '{BOB}', 'night', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2, 1700001003, 1700001003, 'margin', 1),"
    f"('highlight-1', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 4, 10, 'or at', '', NULL, 1700001004, 1700001004, NULL, 1),"
    f"('card-1', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 11, 15, 'dawn', 'Who calls first?' || char(10,10) || '#flashcard',"
    " 1, 1700001005, 1700001005, NULL, 1)",
    "INSERT INTO reader_note_revision VALUES('note-1', 1, '{a}', 'harbor-e', 'c1.xhtml', 0, 7, 'harbor', 'Dawn.', 1,"
    " 'created', NULL, 1700001002)".format(a=ALICE),
    f"INSERT INTO note_draft VALUES('draft-1', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 0, 3, 'The', 'Draft.', 1,"
    f" 'phone', 1700001006), ('draft-2', '{BOB}', 'night', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Later.', NULL, NULL,"
    " 1700001007)",
    f"INSERT INTO reader_bookmark VALUES('bookmark-1', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 4, 'harbor', 1,"
    " 1700001008)",
    f"INSERT INTO reader_book_mark VALUES('{ALICE}', 'harbor', 'next', 1700001009), ('{ALICE}', 'night', 'hidden',"
    " 1700001010)",
    f"INSERT INTO reader_book_rating VALUES('{BOB}', 'night', 'loved', 1700001011)",
    f"INSERT INTO reader_finish_event VALUES('{ALICE}', 'harbor', 1700001012, 'mark')",
    f"INSERT INTO reader_reading_time VALUES('{ALICE}', 'harbor', 472222, 600000, 1200)",
    f"INSERT INTO reader_reading_goal VALUES('{ALICE}', 12, 30, 1, 1700001013)",
    f"INSERT INTO saved_study_note VALUES('study-1', '{ALICE}', 'harbor-e', 'c1.xhtml', 'job-1', 'Gulls.', 1700001014,"
    " 'Gulls at dawn.')",
    "INSERT INTO study_note_revision VALUES('study-1', 2, 'Gulls, then bells.', 'rewrite', '{\"tone\":\"plain\"}',"
    " 1700001015, NULL)",
    f"INSERT INTO reader_study VALUES('{ALICE}', 'harbor', 'harbor-e', 1, '{{\"phase\":\"asking\"}}')",
    f"INSERT INTO ai_card_review(principal_id, note_id, note_revision, revision, streak, due_at) VALUES('{ALICE}',"
    " 'card-1', 1, 1, 1, 1700086400)",
]
# Text JSON has to escape, a decimal in an INTEGER column (SQLite keeps it REAL), and a number past a double's precision.
AWKWARD = "Who's \"waiting\"? \\ tab\there\nnext line, café 🌊 \x01\x1f\u2028 end"
AFTER_SNAPSHOT = [
    f"UPDATE reading_checkpoint SET utf16_offset=200, revision=6, saved_at=1700002000, saved_by='phone'"
    f" WHERE principal_id='{ALICE}'",
    f"UPDATE confirmed_reading_range SET end_utf16=200 WHERE principal_id='{ALICE}'",
    ("INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body,"
     " chapter, created_at, updated_at) VALUES('note-9', ?, 'night', 'night-e', 'c2.xhtml', 6, 14, 'crossing', ?, 2,"
     " 1700002001, 1700002001)", (BOB, AWKWARD)),
    "UPDATE reader_note SET body='Colder.', revision=2, updated_at=1700002002 WHERE id='note-2'",
    "UPDATE reader_note SET body='First light, gulls, then bells.', revision=3, updated_at=1700002003 WHERE id='note-1'",
    "DELETE FROM reader_note WHERE id='highlight-1'",
    f"INSERT INTO reader_note_revision VALUES('note-2', 1, '{BOB}', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2,"
    " 'edit', NULL, 1700002002)",
    "DELETE FROM reader_bookmark WHERE id='bookmark-1'",
    f"INSERT INTO reader_bookmark VALUES('bookmark-2', '{BOB}', 'night', 'night-e', 'c2.xhtml', 12, 'Night crossing',"
    " 2, 1700002004), ('bookmark-same-place', '{a}', 'harbor', 'harbor-e', 'c1.xhtml', 50, 'dawn', 1, 1700002005)"
    .format(a=ALICE),
    f"DELETE FROM reader_book_mark WHERE principal_id='{ALICE}' AND mark='next'",
    f"INSERT INTO reader_book_mark VALUES('{BOB}', 'night', 'finished', 1.5e-7)",
    f"INSERT INTO reader_finish_event VALUES('{BOB}', 'night', 1700002005, 'mark')",
    f"INSERT INTO reader_book_rating VALUES('{ALICE}', 'harbor', 'liked', 1700002006)",
    f"UPDATE reader_reading_time SET millis=900000, words=9007199254740993 WHERE principal_id='{ALICE}'",
    f"UPDATE reader_reading_goal SET books_per_year=24, revision=2, updated_at=1700002007 WHERE principal_id='{ALICE}'",
    f"INSERT INTO reader_reading_goal VALUES('{BOB}', NULL, 15, 1, 1700002008)",
    f"INSERT INTO saved_study_note VALUES('study-2', '{BOB}', 'night-e', 'c2.xhtml', 'job-2', 'Crossing.', 1700002009,"
    " '')",
    "INSERT INTO study_note_revision VALUES('study-1', 3, 'Bells.', 'shorten', '{}', 1700002010, 2)",
    f"UPDATE reader_study SET revision=3, state='{{\"phase\":\"done\",\"answered\":5}}' WHERE principal_id='{ALICE}'",
    "UPDATE ai_card_review SET revision=3, streak=3, due_at=1700172800 WHERE note_id='card-1'",
    "DELETE FROM note_draft WHERE id='draft-1'",
    # A book that arrived after the snapshot: the restored server has never heard of it.
    "INSERT INTO library_series VALUES('storm')",
    "INSERT INTO library_copy VALUES('storm', 'storm', 'kavita', '3', '0', 'origin', 1700002011, NULL)",
    f"INSERT INTO reading_edition VALUES('storm-e', 'storm', '{SHA_C}', 'epub-text-v1')",
    f"INSERT INTO reading_resource VALUES('storm-e', 's1.xhtml', 'Wind.', '{SHA_C}')",
    "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body,"
    f" chapter, created_at, updated_at) VALUES('note-storm', '{ALICE}', 'storm', 'storm-e', 's1.xhtml', 0, 4, 'Wind',"
    " 'New book.', 1, 1700002012, 1700002012)",
    f"INSERT INTO reader_note_revision VALUES('note-1', 2, '{ALICE}', 'storm-e', 's1.xhtml', 0, 4, 'Wind', 'Moved.',"
    " 1, 'place', NULL, 1700002013)",
]
# What readers do on each restored copy before the import: Alice edits a note again, saves an older place, and puts
# a bookmark where the promoted server has another one (the import's insert breaks the unique place).
AFTER_ROLLBACK = [
    "UPDATE reader_note SET body='Rewritten after the rollback.', revision=2, updated_at=1700009999 WHERE id='note-1'",
    f"UPDATE reading_checkpoint SET utf16_offset=150, revision=6, saved_at=1700001500 WHERE principal_id='{ALICE}'",
    f"INSERT INTO reader_bookmark VALUES('bookmark-3', '{ALICE}', 'harbor', 'harbor-e', 'c1.xhtml', 50, 'dawn', 1,"
    " 1700009998)",
]


def programs():
    kotlin = ROOT / "services/server/build/install/wordperch/bin/wordperch"
    rust = Path(os.environ.get("WORDPERCH_RUST_SERVER", ROOT / "target/debug/wordperch"))
    if not kotlin.is_file():
        sys.exit("Build first: tools/dev/gradlew :services:server:installDist")
    if not rust.is_file():
        sys.exit("Build first: tools/dev/cargo build -p wordperch-server, or set WORDPERCH_RUST_SERVER")
    if not os.environ.get("JAVA_HOME") and not shutil.which("java"):
        sys.exit("The Kotlin server needs Java 17: on NixOS run under `nix shell nixpkgs#jdk17 -c`.")
    return {"kotlin": kotlin, "rust": rust}


class Install:
    """One disposable install's folders. Neither server is given any setting but its folders."""

    def __init__(self, root: Path, name, servers):
        self.home = root / name
        self.state = self.home / "state"
        self.servers = servers
        self.home.mkdir(parents=True)
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("WORDPERCH_")}
        self.env.update(HOME=str(self.home), WORDPERCH_STATE_DIR=str(self.state),
                        WORDPERCH_ASSETS_DIR=str(self.home / "assets"),
                        JAVA_OPTS=f"-Djava.io.tmpdir={self.home}")

    @property
    def database(self):
        return self.state / "wordperch.sqlite3"

    def run(self, server, *args):
        """Runs one command; returns its exit status, its last line of output and its refusal, if any."""
        done = subprocess.run([self.servers[server], *map(str, args)], env=self.env, capture_output=True, text=True,
                              timeout=300)
        lines = done.stdout.strip().splitlines()
        refusals = [line for line in done.stderr.splitlines() if line.startswith(REFUSAL)]
        return done.returncode, lines[-1] if lines else "", refusals[-1] if refusals else ""

    def ok(self, server, *args):
        status, line, refusal = self.run(server, *args)
        if status != 0:
            raise AssertionError(f"{server} {' '.join(map(str, args))}: exit {status}: {refusal}")
        return line

    def write(self, statements):
        with sqlite3.connect(self.database) as db:
            db.execute("PRAGMA foreign_keys=ON")
            for statement in statements:
                db.execute(*statement) if isinstance(statement, tuple) else db.execute(statement)
        db.close()

    def rows(self):
        """Every row export-since carries, each value as SQLite quotes it, so its type counts too."""
        with sqlite3.connect(f"file:{self.database}?mode=ro", uri=True) as db:
            found = {}
            for table, columns in TABLES.items():
                names = [row[1] for row in db.execute(f"PRAGMA table_info({table})")]
                wanted = names if columns == "*" else [c.strip() for c in columns.split(",")]
                quoted = ", ".join(f"quote({c})" for c in wanted)
                found[table] = sorted(db.execute(f"SELECT {quoted} FROM {table}").fetchall())
        db.close()
        return found


def rollback(root, servers):
    """The promoted server, its snapshot taken before the later writes, and four restored copies written to again."""
    promoted = Install(root, "promoted", servers)
    promoted.ok("kotlin", "admin", "claim")
    promoted.write(BEFORE_SNAPSHOT)
    snapshot = root / "snapshot"
    promoted.ok("kotlin", "backup", "create", snapshot)
    promoted.write(AFTER_SNAPSHOT)
    restored = {}
    for exporter in ("kotlin", "rust"):
        for importer in ("kotlin", "rust"):
            copy = Install(root, f"{exporter}-to-{importer}", servers)
            copy.ok("kotlin", "backup", "restore", snapshot, copy.state)
            copy.write(AFTER_ROLLBACK)
            restored[(exporter, importer)] = copy
    return promoted, snapshot, restored


def check_export(root, promoted, snapshot):
    lines, texts = {}, {}
    for server in ("kotlin", "rust"):
        target = root / f"{server}.json"
        lines[server] = promoted.ok(server, "backup", "export-since", snapshot, target)
        mode = target.stat().st_mode & 0o777
        assert mode == 0o600, f"{server}'s file is {oct(mode)}"
        text = target.read_text()
        assert INSTANT.search(text), f"{server}'s exportedAt"
        texts[server] = INSTANT.sub('"exportedAt": "…"', text)
    assert lines["kotlin"] == lines["rust"], f"counts differ:\nkotlin {lines['kotlin']}\nrust   {lines['rust']}"
    if texts["kotlin"] != texts["rust"]:
        (root / "kotlin.masked").write_text(texts["kotlin"])
        (root / "rust.masked").write_text(texts["rust"])
        diff = subprocess.run(["diff", root / "kotlin.masked", root / "rust.masked"], capture_output=True, text=True)
        raise AssertionError(f"the files differ:\n{diff.stdout[-3000:]}")
    counts = json.loads(lines["rust"])
    return {"counts": counts, "bytes": len(texts["rust"].encode())}


def check_import(root, restored):
    first, second, rows = {}, {}, {}
    for (exporter, importer), copy in restored.items():
        name = f"{exporter} export, {importer} import"
        first[name] = copy.ok(importer, "backup", "import-writes", root / f"{exporter}.json")
        rows[name] = copy.rows()
        second[name] = copy.ok(importer, "backup", "import-writes", root / f"{exporter}.json")
        assert copy.rows() == rows[name], f"{name}: the second import changed rows"
    for answers in (first, second):
        assert len(set(answers.values())) == 1, f"the imports differ: {json.dumps(answers, indent=2)}"
    reference = rows["kotlin export, kotlin import"]
    for name, found in rows.items():
        for table, table_rows in reference.items():
            assert found[table] == table_rows, f"{name}: {table} differs:\n{found[table]}\n{table_rows}"
    result = json.loads(next(iter(first.values())))
    assert result["skipped"] and result["keptNewer"] and result["removed"] and result["applied"], result
    return {"first": result, "again": json.loads(next(iter(second.values())))}


def writes_file(installation, kinds, fmt=1):
    return json.dumps({"format": fmt, "installation": installation, "snapshotSchema": 84, "sourceSchema": 84,
                       "exportedAt": "2026-12-18T00:00:00Z", "kinds": kinds})


def refusals(root, servers, promoted, snapshot, restored):
    """Each case: who runs it, the command line, and an output file that must not appear."""
    other = Install(root, "other", servers)
    other.ok("kotlin", "admin", "claim")
    other.ok("kotlin", "backup", "create", root / "other-snapshot")
    empty = Install(root, "empty", servers)
    empty.state.mkdir(parents=True)
    tampered = root / "tampered"
    shutil.copytree(snapshot, tampered)
    manifest = json.loads((tampered / "manifest.json").read_text())
    (tampered / "manifest.json").write_text(json.dumps({**manifest, "sha256": "0" * 64}, indent=4) + "\n")
    target = next(iter(restored.values()))
    installation = sqlite3.connect(target.database).execute("SELECT id FROM installation").fetchone()[0]
    files = {
        "format2.json": writes_file(installation, {}, fmt=2),
        "true.json": writes_file(installation, {"places": {"changed": [{"principal_id": ALICE, "edition_id": True}]}}),
        "keyless.json": writes_file(installation, {"places": {"changed": [{"principal_id": ALICE, "href": "c1.xhtml"}]}}),
    }
    for name, text in files.items():
        (root / name).write_text(text)
    fresh = root / "never.json"
    return {
        "existing file": (promoted, ("export-since", snapshot, root / "kotlin.json"), None),
        "no database": (empty, ("export-since", snapshot, fresh), fresh),
        "no snapshot": (promoted, ("export-since", root / "missing", fresh), fresh),
        "tampered snapshot": (promoted, ("export-since", tampered, fresh), fresh),
        "other installation's snapshot": (promoted, ("export-since", root / "other-snapshot", fresh), fresh),
        "other installation": (other, ("import-writes", root / "kotlin.json"), None),
        "no writes file": (target, ("import-writes", root / "missing.json"), None),
        "format 2": (target, ("import-writes", root / "format2.json"), None),
        "a value no column holds": (target, ("import-writes", root / "true.json"), None),
        "a row without its key": (target, ("import-writes", root / "keyless.json"), None),
    }


def check_refusals(root, servers, promoted, snapshot, restored):
    found = {}
    for name, (install, args, never) in refusals(root, servers, promoted, snapshot, restored).items():
        before = install.rows() if install.database.exists() else None
        answers = {server: install.run(server, "backup", *args) for server in ("kotlin", "rust")}
        assert answers["kotlin"][0] == 1 and answers["kotlin"][2], f"{name}: Kotlin {answers['kotlin']}"
        assert answers["kotlin"] == answers["rust"], f"{name}: kotlin {answers['kotlin']}, rust {answers['rust']}"
        assert never is None or not never.exists(), f"{name}: {never} was written"
        assert before is None or install.rows() == before, f"{name}: rows changed"
        found[name] = answers["rust"][2].removeprefix(REFUSAL)
    return found


def main():
    servers = programs()
    report, failed = {}, False
    with tempfile.TemporaryDirectory(prefix="wordperch-writes-since-") as tmp:
        root = Path(tmp)
        try:
            promoted, snapshot, restored = rollback(root, servers)
            checks = {
                "export": lambda: check_export(root, promoted, snapshot),
                "import": lambda: check_import(root, restored),
                "refusals": lambda: check_refusals(root, servers, promoted, snapshot, restored),
            }
        except Exception as problem:  # noqa: BLE001 - reported like a check
            checks, failed = {}, True
            report["setup"] = {"ok": False, "problem": str(problem)[-3000:]}
        for name, check in checks.items():
            try:
                report[name] = {"ok": True, "detail": check()}
            except Exception as problem:  # noqa: BLE001 - every check reports, the run fails at the end
                failed = True
                report[name] = {"ok": False, "problem": str(problem)[-3000:]}
    print(json.dumps(report, indent=2, ensure_ascii=False))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
