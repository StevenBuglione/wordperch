"""Rehearse the private host's release guardrails without a real service or device."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from contextlib import chdir, closing, nullcontext
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]

# A stand-in for the built server (#193). `backup …` does nothing. `plugins install` and `agents check` record what
# they saw beside the releases folder and answer as the server does. Started plainly, it does what the test's
# startup.json, beside the releases folder, asks: rewrite the database as it starts, never become ready or ignore
# SIGTERM. It records what it saw in startup-seen.json, then answers /health/ready on its port until stopped.
STUB_SERVER = r"""#!/usr/bin/env python3
import json, os, signal, socket, sqlite3, sys, time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
if sys.argv[1:2] == ["backup"]:
    sys.exit(0)
home = Path(__file__).resolve().parents[4]
plan = json.loads((home / "startup.json").read_text()) if (home / "startup.json").exists() else {}
def outside():
    with socket.socket() as probe:
        probe.settimeout(2)
        return probe.connect_ex(("192.0.2.1", 80))
if sys.argv[1:3] == ["plugins", "install"]:
    if plan.get("plugins_fail"):
        sys.exit(1)
    with (home / "plugins-seen.jsonl").open("a") as seen:
        seen.write(json.dumps(dict(package=Path(sys.argv[3]).name, rest=sys.argv[4:],
                                   state=os.environ["WORDPERCH_STATE_DIR"])) + "\n")
    print("plugin openlibrary 2.0.0 is awaiting_approval")
    sys.exit(0)
if sys.argv[1:3] == ["agents", "check"]:
    listed = [p for p in os.environ.get("WORDPERCH_AI_PROVIDERS", "").split(",") if p]
    (home / "agents-seen.json").write_text(json.dumps(dict(listed=listed, outside=outside(),
                                                           runtime=os.environ.get("XDG_RUNTIME_DIR"))))
    if plan.get("agents_fail"):
        sys.exit(1)
    offered = plan.get("offered", listed)
    print(json.dumps({"ready": False, "providers": {p: {"ready": False, "reason": "Waiting" if p in offered else
                      "This build of WordPerch doesn't offer " + p} for p in listed}}))
    sys.exit(0)
state = Path(os.environ["WORDPERCH_STATE_DIR"])
if plan.get("sql"):
    with sqlite3.connect(state / "wordperch.sqlite3") as db:
        db.executescript(plan["sql"])
(home / "startup-seen.json").write_text(json.dumps(dict(
    port=int(os.environ["WORDPERCH_PORT"]), bind=os.environ["WORDPERCH_BIND_ADDRESS"], state=str(state),
    key=os.environ["WORDPERCH_KEY_FILE"], web=os.environ["WORDPERCH_WEB_DIR"], outside=outside())))
if plan.get("stubborn"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
if plan.get("hang"):
    while True:
        time.sleep(1)
class Ready(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b'{"status":"ok"}' if self.path == "/health/ready" else b""
        self.send_response(200 if body else 404)
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *args):
        pass
HTTPServer(("127.0.0.1", int(os.environ["WORDPERCH_PORT"])), Ready).serve_forever()
"""

# The launcher a release from before the generic one ran with: it serves and ignores arguments.
LEGACY_LAUNCHER = """#!/bin/sh
echo "legacy launcher [$*]"
"""

NAMESPACES = sys.platform.startswith("linux") and subprocess.run(
    ["unshare", "--user", "--map-root-user", "--net", "true"], capture_output=True).returncode == 0 \
    if __import__("shutil").which("unshare") else False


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
        (self.root / "server/bin/wordperch").write_text(STUB_SERVER)
        (self.root / "server/bin/wordperch").chmod(0o700)
        (self.root / "web/index.html").write_text("fixture")
        (self.root / "web/wordperch.js").write_text("reader")
        (self.root / "web/reader.wasm").write_bytes(b"wasm")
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
        # Build 200 is a release from before the generic launcher (as the household's releases up to 227 are), running
        # with the launcher installed for it; 201 and later carry their server in the Nix store and the generic one.
        (self.root / "legacy-start").write_text(LEGACY_LAUNCHER)
        (self.root / "legacy-start").chmod(0o700)
        self.h["stage"](200, "fixture", self.root / "server", self.root / "web", self.root / "app.apk",
                        self.root / "legacy-start")
        __import__("shutil").copy2(self.root / "legacy-start", self.root / "start")
        (self.root / "server.env").write_text("")
        (self.root / "server.env").chmod(0o600)
        self.rust_release(201)
        self.h["select"](self.h["release"](200))
        # Where user namespaces aren't allowed, the other rehearsal checks still run, without the server start.
        self.trial_start = self.h["trial_start"]
        if not NAMESPACES:
            self.h["rehearse"].__globals__["trial_start"] = lambda *_: None
            self.h["rehearse"].__globals__["trial_agents_check"] = lambda *_: None

    def rust_release(self, number, commit="fixture", web=None, program=STUB_SERVER):
        """Stages [number] as the updater does: a server in a stand-in Nix store kept by its root, the front door to
        it, the generic launcher and a plugin package."""
        store = self.root / "nix/store" / f"{number:032d}-wordperch-server"
        (store / "bin").mkdir(parents=True)
        (store / "bin/wordperch").write_text(program)
        (store / "bin/wordperch").chmod(0o755)
        self.add_shelf(store)
        self.h["ROOTS"].mkdir(exist_ok=True)
        self.h["server_root"](number).symlink_to(store)
        plugin = self.root / "openlibrary.wasm"
        plugin.write_bytes(b"\0asm synthetic plugin")
        with tempfile.TemporaryDirectory(dir=self.root) as src:
            self.h["stage"](number, commit, self.h["front_door"](Path(src)), web or self.root / "web",
                            self.root / "app.apk", ROOT / "deploy/household/start", store=store, plugins=[plugin])
        return self.h["release"](number)

    @staticmethod
    def add_shelf(store):
        shelf = store / "share/wordperch/shelf"
        shelf.mkdir(parents=True)
        (shelf / "shelf.json").write_text(json.dumps({"format": 1, "items": [{"id": "lab", "file": "lab.wasm"}]}))
        (shelf / "lab.wasm").write_bytes(b"\0asm synthetic plugin")
        return shelf

    def test_a_server_without_its_whole_plugin_shelf_is_never_released(self):
        store = self.root / "nix/store/shelfless-wordperch-server"
        (store / "bin").mkdir(parents=True)
        (store / "bin/wordperch").write_text(STUB_SERVER)
        stage = lambda: self.h["stage"](230, "fixture", self.root / "server", self.root / "web", store=store)
        refused = lambda: self.assertRaisesRegex(RuntimeError, "doesn't have all its plugins")
        with refused():
            stage()
        shelf = self.add_shelf(store)
        self.h["require_shelf"](store)
        (shelf / "lab.wasm").write_bytes(b"")
        with refused():
            stage()
        (shelf / "lab.wasm").unlink()
        with refused():
            stage()
        (shelf / "shelf.json").write_text('{"format": 1, "items": []}')
        with refused():
            stage()
        self.assertFalse((self.h["BUILDS"] / "230").exists())

    def test_a_server_code_comes_from_the_program_that_runs_the_install(self):
        answers = '#!/bin/sh\necho "$0 $*" > "$ASKED"\n'
        asked = self.root / "asked"
        (self.root / "start").write_text(answers)
        (self.root / "start").chmod(0o700)
        with patch.dict(os.environ, {"ASKED": str(asked)}):
            self.h["recover"]()
            self.assertEqual(f"{self.root}/start admin recover", asked.read_text().strip())
            manager = self.root / "manager"
            manager.write_text(answers)
            manager.chmod(0o700)
            with patch.dict(self.h["recover"].__globals__, taken=lambda: True), \
                    patch.object(self.h["managed"], "command", lambda: manager):
                self.h["recover"]()
            self.assertEqual(f"{manager} admin recover", asked.read_text().strip())
            (self.root / "start").write_text("#!/bin/sh\nexit 2\n")
            with self.assertRaisesRegex(RuntimeError, "made no code"):
                self.h["recover"]()

    def edit(self):
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("update reader_note set body='later'")

    def test_the_server_is_built_by_nix_with_its_build_number_and_kept_from_collection(self):
        src = self.root / "src"
        (src / "tools/dev").mkdir(parents=True)
        staged = self.root / "flake-stage"
        staged.mkdir()
        flake = src / "tools/dev/rust-flake"
        flake.write_text(f'#!/bin/sh\n[ "$1" = source ] && echo "path:{staged}"\n')
        flake.chmod(0o755)
        store = self.root / "nix/store/0123-wordperch-server-0.1.0"
        (store / "bin").mkdir(parents=True)
        (store / "bin/wordperch").write_text("server")
        self.add_shelf(store)
        tools = self.root / "tools"
        tools.mkdir()
        seen = self.root / "nix-seen.json"
        # A stand-in for nix: it records what it was asked and links the out-link to the store path.
        (tools / "nix").write_text(f"""#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
json.dump(dict(args=args, flake=os.environ.get("WORDPERCH_FLAKE"), build=os.environ.get("WORDPERCH_BUILD")),
          open({str(seen)!r}, "w"))
os.symlink({str(store)!r}, args[args.index("--out-link") + 1])
print({str(store)!r})
""")
        (tools / "nix").chmod(0o755)
        with patch.dict(os.environ, PATH=str(tools) + os.pathsep + os.environ["PATH"]):
            self.assertEqual(store, self.h["build_server"](src, 228))
        call = json.loads(seen.read_text())
        self.assertEqual((f"path:{staged}", None), (call["flake"], call["build"]))
        self.assertEqual(["build", "--impure", "--print-out-paths", "--out-link", str(self.h["server_root"](228)),
                          "--expr", self.h["SERVER_EXPRESSION"]], call["args"])
        # The expression builds the pure Nix server without baking the build number in, so UI-only releases hit cache.
        self.assertIn(".wordperch-server", self.h["SERVER_EXPRESSION"])
        self.assertNotIn("228", self.h["SERVER_EXPRESSION"])
        self.assertEqual(str(store), os.readlink(self.h["server_root"](228)))
        self.assertFalse(staged.exists(), "the flake's staged sources are removed once built")
        # A build that doesn't produce the server is refused.
        (store / "bin/wordperch").unlink()
        with patch.dict(os.environ, PATH=str(tools) + os.pathsep + os.environ["PATH"]), \
                self.assertRaisesRegex(RuntimeError, "didn't produce the server"):
            self.h["build_server"](src, 229)

    def test_corrupt_snapshot_and_artifact_are_rejected(self):
        snap = self.h["backup"]("manual")
        (snap / "data/key.tink").write_text("different key")
        with self.assertRaisesRegex(RuntimeError, "checksum"):
            self.h["verify"](snap)
        (self.h["release"](201) / "web/index.html").write_text("tampered")
        with self.assertRaisesRegex(RuntimeError, "verification"):
            self.h["promote"](201)
        self.assertEqual("200", (self.root / "current").resolve().name)

    def test_the_tv_app_can_join_a_release_that_was_built_without_it(self):
        folder = self.h["release"](201)
        app = self.root / "signed.apk"
        app.write_text("signed for the TV")
        self.h["add_to_release"](201, app, "tv.apk")
        self.assertEqual("signed for the TV", (self.h["release"](201) / "tv.apk").read_text())
        (folder / "tv.apk").write_text("tampered")
        with self.assertRaisesRegex(RuntimeError, "verification"):
            self.h["release"](201)

    def test_a_retry_rechecks_the_reader_even_when_its_checksums_were_rewritten(self):
        candidate = self.h["release"](201)
        (candidate / "web/reader.wasm").unlink()
        manifest = candidate / "release.json"
        info = json.loads(manifest.read_text())
        del info["files"]["web/reader.wasm"]
        manifest.write_text(json.dumps(info))
        with patch.dict(self.h["promote"].__globals__, service=Mock(), backup=Mock()) as scope:
            with self.assertRaisesRegex(RuntimeError, "Incomplete browser"):
                self.h["promote"](201)
            scope["service"].assert_not_called()
            scope["backup"].assert_not_called()
        self.assertEqual(200, self.h["active_build"]())

    def test_guard_detects_changed_note_even_if_row_count_is_unchanged(self):
        snap = self.h["backup"]("manual")
        self.edit()
        with self.assertRaisesRegex(RuntimeError, "reader_note"):
            self.h["inspect"](self.root / "data", snap / "data")

    def retype_reader_ids(self, change=""):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table library_reader(id text primary key, upstream_id integer not null);"
                             "insert into library_reader values('r1', 385), ('r2', 7);")
        snap = self.h["backup"]("manual")
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table next_reader(id text primary key, upstream_id text not null);"
                             "insert into next_reader select id, cast(upstream_id as text) from library_reader;"
                             "drop table library_reader; alter table next_reader rename to library_reader;" + change)
        return snap

    def test_guard_allows_an_integer_id_stored_as_the_same_text(self):
        snap = self.retype_reader_ids()
        self.assertEqual("42", self.h["inspect"](self.root / "data", snap / "data"))

    def test_guard_still_detects_a_retyped_id_whose_value_changed(self):
        snap = self.retype_reader_ids("update library_reader set upstream_id='386' where id='r1';")
        with self.assertRaisesRegex(RuntimeError, "library_reader"):
            self.h["inspect"](self.root / "data", snap / "data")

    def move_reader_key(self, change="", before_flag=False, flagged=True):
        flag = ", key_in_vault integer not null default 0" if before_flag else ""
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript(f"create table library_reader(id text primary key, upstream_id text not null, "
                             f"key_ciphertext blob not null{flag});"
                             "insert into library_reader(id, upstream_id, key_ciphertext) values('r1', '385', x'0102');"
                             + ("update library_reader set key_in_vault=1;" if before_flag and flagged else ""))
        snap = self.h["backup"]("manual")
        with closing(sqlite3.connect(self.db)) as db:
            if not before_flag:
                db.execute("alter table library_reader add column key_in_vault integer not null default 0")
            db.executescript(change or "update library_reader set key_ciphertext=randomblob(32), key_in_vault=1;")
        return snap

    def test_guard_allows_the_server_moving_a_reader_key_into_the_vault(self):
        snap = self.move_reader_key()
        self.assertEqual("42", self.h["inspect"](self.root / "data", snap / "data"))

    def test_guard_allows_the_move_when_an_earlier_start_already_added_the_flag(self):
        snap = self.move_reader_key("update library_reader set key_ciphertext=randomblob(32), key_in_vault=1;",
                                    before_flag=True, flagged=False)
        self.assertEqual("42", self.h["inspect"](self.root / "data", snap / "data"))

    def test_guard_detects_a_flag_set_without_moving_the_key_or_cleared_after(self):
        for change, flagged in (("update library_reader set key_in_vault=1;", False),
                                ("update library_reader set key_in_vault=0;", True)):
            with self.subTest(change=change):
                self.setUp()
                snap = self.move_reader_key(change, before_flag=True, flagged=flagged)
                with self.assertRaisesRegex(RuntimeError, "library_reader"):
                    self.h["inspect"](self.root / "data", snap / "data")

    def test_guard_detects_a_changed_reader_key_that_was_not_moved(self):
        snap = self.move_reader_key("update library_reader set key_ciphertext=randomblob(32);")
        with self.assertRaisesRegex(RuntimeError, "library_reader"):
            self.h["inspect"](self.root / "data", snap / "data")

    def test_guard_detects_a_reader_key_changed_after_it_was_already_in_the_vault(self):
        snap = self.move_reader_key("update library_reader set key_ciphertext=randomblob(32), key_in_vault=1;",
                                    before_flag=True)
        with self.assertRaisesRegex(RuntimeError, "library_reader"):
            self.h["inspect"](self.root / "data", snap / "data")

    def keep_plugin_notes(self, change):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table plugin_storage(plugin_id text not null, key text not null, value text not null, "
                             "updated_at integer not null, primary key(plugin_id, key));"
                             "insert into plugin_storage values('wordperch-music-files', 'folder/f1', 'looked at 1', 1), "
                             "('wordperch-music-files', 'playlists', 'yes', 1), "
                             "('wordperch-music-files', 'choice', 'loud', 1), ('openlibrary', 'folder/f1', 'found', 1);")
        snap = self.h["backup"]("manual")
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript(change)
        return snap

    def test_guard_allows_music_to_note_that_it_looked_through_a_folder(self):
        music = "where plugin_id='wordperch-music-files'"
        for change in (f"update plugin_storage set updated_at=2 {music} and key='folder/f1';",
                       f"update plugin_storage set value='looked at 2', updated_at=2 {music} and key='folder/f1';",
                       f"delete from plugin_storage {music} and key='playlists';"):
            with self.subTest(change=change):
                self.setUp()
                snap = self.keep_plugin_notes(change)
                self.assertEqual("42", self.h["inspect"](self.root / "data", snap / "data"))

    def test_guard_detects_any_other_change_to_what_plugins_keep(self):
        music = "where plugin_id='wordperch-music-files'"
        for change in (f"delete from plugin_storage {music} and key='folder/f1';",
                       f"update plugin_storage set value='quiet' {music} and key='choice';",
                       f"update plugin_storage set updated_at=2 {music} and key='choice';",
                       "update plugin_storage set value='other' where plugin_id='openlibrary';",
                       "delete from plugin_storage where plugin_id='openlibrary';"):
            with self.subTest(change=change):
                self.setUp()
                snap = self.keep_plugin_notes(change)
                with self.assertRaisesRegex(RuntimeError, "plugin_storage"):
                    self.h["inspect"](self.root / "data", snap / "data")

    def test_guard_detects_another_column_changed_alongside_a_moved_key(self):
        snap = self.move_reader_key("update library_reader set key_ciphertext=randomblob(32), key_in_vault=1, "
                                    "upstream_id='386';")
        with self.assertRaisesRegex(RuntimeError, "library_reader"):
            self.h["inspect"](self.root / "data", snap / "data")

    def test_rehearsal_rejects_replaced_key_or_added_policy_before_stopping_service(self):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table ai_book_policy(book, private); insert into ai_book_policy values('one', 1);")
        for expected, change in (
                ("installation key", None),
                ("local_provider_grant", "create table local_provider_grant(reader); insert into local_provider_grant values('new');"),
                ("ai_book_policy", "insert into ai_book_policy values('two', 0)"),
                ("ai_book_policy", "update ai_book_policy set private=0"),
                ("ai_book_policy", "alter table ai_book_policy drop column private"),
                ("ai_book_policy", "drop table ai_book_policy")):
            def migration(*args, env, **kwargs):
                if args[2] != "create-with-originals":
                    return
                if change is None:
                    Path(env["WORDPERCH_KEY_FILE"]).write_text("different fixture key")
                else:
                    with closing(sqlite3.connect(Path(env["WORDPERCH_STATE_DIR"]) / self.db.name)) as db:
                        db.executescript(change)

            service = Mock()
            with self.subTest(change=change), patch.dict(self.h["promote"].__globals__,
                    service=service, ready=lambda: None, run=migration):
                with self.assertRaisesRegex(RuntimeError, expected):
                    self.h["promote"](201)
                service.assert_not_called()
                self.assertEqual("200", (self.root / "current").resolve().name)

    def rehearse_startup(self, **plan):
        """Promotes 201 with a stub server that does [plan] as it starts; returns the service calls."""
        (self.root / "startup.json").write_text(json.dumps(plan))
        service = Mock()
        with patch.dict(self.h["promote"].__globals__, service=service, ready=lambda: None,
                        install_start=lambda *_: None, ai_environment=lambda *_: None, TRIAL_READY_SECONDS=3,
                        TRIAL_STOP_SECONDS=2), patch("builtins.print"):
            self.h["promote"](201)
        return service

    @unittest.skipUnless(NAMESPACES, "The rehearsal's server runs in a user and network namespace")
    def test_rehearsal_starts_the_new_server_on_the_trial_copy_without_network(self):
        service = self.rehearse_startup()
        seen = json.loads((self.root / "startup-seen.json").read_text())
        trial = Path(seen["state"]).parent
        # The trial copy and its key, never the live ones, on loopback, on a port that isn't the live one.
        self.assertNotEqual(self.root / "data", trial)
        self.assertEqual(str(trial / "key.tink"), seen["key"])
        self.assertTrue(seen["web"].endswith("releases/201/web"))
        self.assertEqual("127.0.0.1", seen["bind"])
        self.assertNotEqual(self.h["LIVE_PORT"], seen["port"])
        # Nothing outside loopback is reachable.
        self.assertNotEqual(0, seen["outside"])
        self.assertEqual("201", (self.root / "current").resolve().name)
        self.assertIn(unittest.mock.call("stop"), service.mock_calls)
        self.assertEqual([], list(self.root.glob("rehearsal-*.log")))

    @unittest.skipUnless(NAMESPACES, "The rehearsal's server runs in a user and network namespace")
    def test_a_startup_rewrite_the_guard_does_not_allow_stops_the_rehearsal_before_the_switch(self):
        with self.assertRaisesRegex(RuntimeError, "reader_note"):
            self.rehearse_startup(sql="update reader_note set body='rewritten at start'")
        self.assertEqual("200", (self.root / "current").resolve().name)
        with closing(sqlite3.connect(self.db)) as db:
            self.assertEqual("original", db.execute("select body from reader_note").fetchone()[0])

    @unittest.skipUnless(NAMESPACES, "The rehearsal's server runs in a user and network namespace")
    def test_the_vault_move_at_startup_passes_the_rehearsal(self):
        # a7847f52's allowance: #91 moves each reader's Kavita key into the vault as the server starts.
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table library_reader(id text primary key, upstream_id text not null, "
                             "key_ciphertext blob not null, key_in_vault integer not null default 0);"
                             "insert into library_reader(id, upstream_id, key_ciphertext) values('r1', '385', x'0102');")
        self.rehearse_startup(sql="update library_reader set key_ciphertext=randomblob(32), key_in_vault=1")
        self.assertEqual("201", (self.root / "current").resolve().name)
        with closing(sqlite3.connect(self.db)) as db:
            # The rehearsal's server rewrote only the trial copy; the live server moves the live keys when it starts.
            self.assertEqual((0, "385"), db.execute("select key_in_vault, upstream_id from library_reader").fetchone())

    @unittest.skipUnless(NAMESPACES, "The rehearsal's server runs in a user and network namespace")
    def test_a_key_changed_at_startup_without_the_vault_flag_still_stops_the_rehearsal(self):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table library_reader(id text primary key, upstream_id text not null, "
                             "key_ciphertext blob not null, key_in_vault integer not null default 0);"
                             "insert into library_reader(id, upstream_id, key_ciphertext) values('r1', '385', x'0102');")
        with self.assertRaisesRegex(RuntimeError, "library_reader"):
            self.rehearse_startup(sql="update library_reader set key_ciphertext=randomblob(32)")
        self.assertEqual("200", (self.root / "current").resolve().name)

    @unittest.skipUnless(NAMESPACES, "The rehearsal's server runs in a user and network namespace")
    def test_a_server_that_is_never_ready_or_never_stops_fails_the_rehearsal_and_says_what_next(self):
        for plan, expected in (({"hang": True}, "wasn't ready within 3 seconds"),
                               ({"stubborn": True}, "didn't stop within 2 seconds")):
            with self.subTest(plan=plan):
                with self.assertRaisesRegex(RuntimeError, expected + r".*rehearsal-201\.log.*Nothing was switched"):
                    self.rehearse_startup(**plan)
                self.assertEqual("200", (self.root / "current").resolve().name)
                self.assertTrue((self.root / "rehearsal-201.log").is_file())

    def test_the_rehearsal_refuses_to_start_the_server_without_network_isolation(self):
        with patch.dict(self.h["rehearse"].__globals__, trial_start=self.trial_start), patch("shutil.which", return_value=None), \
                self.assertRaisesRegex(RuntimeError, "needs unshare.*Nothing was switched"):
            self.rehearse_startup()
        self.assertEqual("200", (self.root / "current").resolve().name)

    def test_new_live_policy_after_restart_is_allowed(self):
        snap = self.h["backup"]("manual")
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("create table local_provider_grant(reader); insert into local_provider_grant values('new');")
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

    def test_a_forward_fix_keeps_writes_made_after_the_previous_promotion(self):
        self.edit()  # A reader writes on build 200 after it was promoted.
        calls = []
        with patch.dict(self.h["promote"].__globals__, service=calls.append, ready=lambda: None, rehearse=lambda *_: None):
            self.h["promote"](201)
        self.assertEqual(["stop", "start"], calls)
        self.assertEqual("201", (self.root / "current").resolve().name)
        with closing(sqlite3.connect(self.db)) as conn:
            self.assertEqual("later", conn.execute("select body from reader_note").fetchone()[0])

    def test_a_build_not_ready_after_the_switch_is_switched_back_with_the_data_it_left(self):
        calls = []

        def service(action):
            calls.append(action)
            if action == "start" and (self.root / "current").resolve().name == "201":
                self.edit()  # The candidate migrates and accepts a write before it fails its readiness check.

        def ready():
            calls.append("ready")
            if calls.count("ready") == 2:
                raise self.h["HouseholdError"]("Readiness failed.")

        with patch.dict(self.h["promote"].__globals__, service=service, ready=ready, rehearse=lambda *_: None), \
                patch("builtins.print"):
            with self.assertRaisesRegex(RuntimeError, "back on build 200 with the same data"):
                self.h["promote"](201)
        self.assertEqual(["ready", "stop", "start", "ready", "stop", "start", "ready"], calls)
        self.assertEqual("200", (self.root / "current").resolve().name)
        # Only the code went back: the write the candidate took stays.
        with closing(sqlite3.connect(self.db)) as conn:
            self.assertEqual("later", conn.execute("select body from reader_note").fetchone()[0])
        # Build 200 starts with the launcher it was made for, kept with it when the generic one was installed.
        self.assertEqual(LEGACY_LAUNCHER, (self.h["release"](200) / "start").read_text())
        self.assertTrue(self.h["generic"](self.root / "start"))
        frozen = next((self.root / "backups").glob("before-201-*"))
        self.assertEqual("200", self.h["verify"](frozen))
        with closing(sqlite3.connect(frozen / "data" / self.h["DB"])) as conn:
            self.assertEqual("original", conn.execute("select body from reader_note").fetchone()[0])
        with patch.dict(self.h["restore"].__globals__, service=lambda _: None, ready=lambda: None):
            self.h["restore"](frozen.name)
        self.assertEqual("200", (self.root / "current").resolve().name)
        for file, value in [(self.db, "original"), (next(self.root.glob("retained-*/state/*.sqlite3")), "later")]:
            with closing(sqlite3.connect(file)) as conn:
                self.assertEqual(value, conn.execute("select body from reader_note").fetchone()[0])

    def test_when_neither_build_comes_up_the_update_names_the_snapshot_to_restore(self):
        down = self.h["HouseholdError"]("down")
        ready = Mock(side_effect=[None, down, down])
        with patch.dict(self.h["promote"].__globals__, service=Mock(), ready=ready, rehearse=lambda *_: None), \
                patch("builtins.print"):
            with self.assertRaisesRegex(RuntimeError, r"neither did build 200.*restore before-201-"):
                self.h["promote"](201)
        self.assertEqual("200", (self.root / "current").resolve().name)

    def test_the_switch_installs_the_builds_plugins_with_its_own_server_awaiting_approval(self):
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None), patch("builtins.print") as said:
            self.h["promote"](201)
        seen = [json.loads(line) for line in (self.root / "plugins-seen.jsonl").read_text().splitlines()]
        # Through the launcher, on the live data, with no permissions granted: the owner approves them.
        self.assertEqual([dict(package="openlibrary.wasm", rest=[], state=str(self.root / "data/state"))], seen)
        self.assertIn("awaiting_approval", " ".join(str(c.args) for c in said.call_args_list))
        self.assertEqual(0o600, (self.root / "plugins-201.log").stat().st_mode & 0o777)
        # A package the live folder already holds is left alone: installing it again could take back an approval.
        (self.root / "data/plugins/openlibrary.wasm").write_bytes((self.h["release"](201) / "plugins/openlibrary.wasm").read_bytes())
        self.assertEqual([], self.h["install_plugins"](self.h["release"](201)))
        self.assertEqual(1, len((self.root / "plugins-seen.jsonl").read_text().splitlines()))

    def test_a_plugin_the_new_server_wont_install_is_named_but_does_not_stop_the_update(self):
        (self.root / "startup.json").write_text(json.dumps({"plugins_fail": True}))
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        trial_agents_check=lambda *_: None, trial_start=lambda *_: None), \
                patch("builtins.print") as said:
            self.h["promote"](201)
        self.assertEqual("201", (self.root / "current").resolve().name)
        text = " ".join(str(c.args) for c in said.call_args_list)
        self.assertIn("wouldn't install plugin openlibrary.wasm on the trial copy", text)
        self.assertIn("Plugin openlibrary.wasm wasn't installed", text)

    @unittest.skipUnless(NAMESPACES, "The rehearsal's AI check runs in a user and network namespace")
    def test_the_rehearsal_asks_the_new_server_about_every_provider_without_network_or_engine(self):
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        trial_start=lambda *_: None, ai_environment=lambda *_: None), patch("builtins.print"):
            self.h["promote"](201)
        seen = json.loads((self.root / "agents-seen.json").read_text())
        self.assertEqual(["claude", "codex", "openrouter"], seen["listed"])
        self.assertNotEqual(0, seen["outside"])
        self.assertNotEqual(os.environ.get("XDG_RUNTIME_DIR"), seen["runtime"])
        self.assertFalse(Path(seen["runtime"]).exists(), "its runtime folder was the rehearsal's own")
        self.h["select"](self.h["release"](200))
        self.rust_release(202)
        for plan, expected in (({"agents_fail": True}, "AI check didn't answer"),
                               ({"offered": ["claude"]}, "doesn't offer codex, openrouter")):
            with self.subTest(plan=plan):
                (self.root / "startup.json").write_text(json.dumps(plan))
                service = Mock()
                with patch.dict(self.h["promote"].__globals__, service=service, ready=lambda: None,
                                trial_start=lambda *_: None), patch("builtins.print"), \
                        self.assertRaisesRegex(RuntimeError, expected + ".*Nothing was switched"):
                    self.h["promote"](202)
                service.assert_not_called()
                self.assertEqual("200", (self.root / "current").resolve().name)

    def test_rollback_selects_the_build_the_active_one_replaced_and_keeps_the_data(self):
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None), patch("builtins.print"):
            self.h["promote"](201)
        self.edit()
        rollback = self.h["rollback"]
        calls = []
        scope = dict(service=calls.append, ready=lambda: calls.append("ready"),
                     verify_private_reader=lambda: calls.append("https"))
        # A server that doesn't run the build selected is switched back.
        with patch.dict(rollback.__globals__, served_build=lambda: 201, **scope), patch("builtins.print"), \
                self.assertRaisesRegex(RuntimeError, "Build 200 did not become ready.*build 201 is selected again"):
            rollback()
        self.assertEqual(["stop", "start", "ready", "stop", "start", "ready"], calls)
        self.assertEqual("201", (self.root / "current").resolve().name)
        calls.clear()
        with patch.dict(rollback.__globals__, served_build=lambda: 200, **scope), patch("builtins.print") as said:
            rollback()
        self.assertEqual(["stop", "start", "ready", "https"], calls)
        self.assertEqual("200", (self.root / "current").resolve().name)
        self.assertIn("restore before-201-", " ".join(str(c.args) for c in said.call_args_list))
        with closing(sqlite3.connect(self.db)) as conn:
            self.assertEqual("later", conn.execute("select body from reader_note").fetchone()[0])
        saved = sorted((self.root / "backups").glob("before-rollback-*"))
        self.assertEqual(["201", "201"], [self.h["verify"](snapshot) for snapshot in saved])
        # Nothing records what build 200 replaced.
        with self.assertRaisesRegex(RuntimeError, "No snapshot records"):
            rollback()

    def test_rollback_across_a_schema_change_stops_nothing_and_names_the_backup_to_restore(self):
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None), patch("builtins.print"):
            self.h["promote"](201)
        with closing(sqlite3.connect(self.db)) as conn:
            conn.execute("insert into flyway_schema_history values(2, '43', 1)")
            conn.commit()
        held, backups = self.db.read_bytes(), sorted((self.root / "backups").iterdir())
        before, = (self.root / "backups").glob("before-201-*")
        calls = []
        with patch.dict(self.h["rollback"].__globals__, service=calls.append), \
                self.assertRaises(RuntimeError) as refused:
            self.h["rollback"]()
        self.assertIn("Nothing was changed", str(refused.exception))
        self.assertIn(f"tools/release/household restore {before.name}", str(refused.exception))
        self.assertEqual([], calls)
        self.assertEqual("201", (self.root / "current").resolve().name)
        self.assertEqual((held, backups), (self.db.read_bytes(), sorted((self.root / "backups").iterdir())))
        with patch.dict(self.h["restore"].__globals__, service=calls.append, ready=lambda: None), patch("builtins.print"):
            self.h["restore"](before.name)
        self.assertEqual("200", (self.root / "current").resolve().name)
        self.assertEqual("42", self.h["schema_of"](self.root / "data"))

    def test_an_update_first_says_how_many_people_have_no_username(self):
        self.assertIsNone(self.h["username_warning"](self.root / "data"))
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("""
                drop table if exists library_reader; drop table if exists reader_account;
                create table library_reader(id, active); create table reader_account(principal_id);
                insert into library_reader values('ada', 1), ('ben', 1), ('cleo', 1), ('gone', 0);
                insert into reader_account values('ada');
            """)
        self.assertEqual(2, self.h["without_username"](self.root / "data"))
        order = []
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: order.append("rehearse"), inspect=lambda *_, **__: None,
                        backup=lambda reason: order.append(reason) or self.root), \
                patch("builtins.print", side_effect=lambda *said, **_: order.append(said[0])):
            self.h["promote"](201)
        self.assertIn("without a WordPerch username: 2.", order[0])
        self.assertEqual("trial", order[1])
        with closing(sqlite3.connect(self.db)) as conn:
            conn.executescript("insert into reader_account values('ben'), ('cleo');")
        self.assertIsNone(self.h["username_warning"](self.root / "data"))

    def test_a_full_disk_never_switches_builds_or_publishes_a_partial_snapshot(self):
        calls = []
        live = self.db.read_bytes()
        full = Mock(return_value=Mock(free=0))
        with patch.dict(self.h["promote"].__globals__, service=calls.append, ready=lambda: None, rehearse=lambda *_: None), \
                patch("shutil.disk_usage", full):
            with self.assertRaisesRegex(RuntimeError, "Not enough free space"):
                self.h["promote"](201)
            with self.assertRaisesRegex(RuntimeError, "Not enough free space"):
                self.h["backup"]("manual")
        self.assertEqual([], calls)
        self.assertEqual([], list((self.root / "backups").iterdir()))

        # The disk fills while the service is stopped for the final snapshot.
        copytree = __import__("shutil").copytree
        copies = []

        def fill(*args, **kw):
            copies.append(args[0])
            if len(copies) > 2:
                raise OSError(28, "No space left on device")
            return copytree(*args, **kw)

        with patch.dict(self.h["promote"].__globals__, service=calls.append, ready=lambda: None, rehearse=lambda *_: None), \
                patch("shutil.copytree", side_effect=fill):
            with self.assertRaisesRegex(OSError, "No space left"):
                self.h["promote"](201)
        self.assertEqual(["stop", "start"], calls)
        self.assertEqual("200", (self.root / "current").resolve().name)
        self.assertEqual(live, self.db.read_bytes())
        self.assertEqual(["trial"], [path.name.split("-")[0] for path in (self.root / "backups").iterdir()])

        snapshot = next((self.root / "backups").iterdir())
        with patch.dict(self.h["restore"].__globals__, service=calls.append, ready=lambda: None), patch("shutil.disk_usage", full):
            with self.assertRaisesRegex(RuntimeError, "Not enough free space"):
                self.h["restore"](snapshot.name)
        self.assertEqual(["stop", "start"], calls)
        self.assertEqual(live, self.db.read_bytes())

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

    def test_recovery_uses_the_exact_patched_browser_and_refuses_corruption(self):
        import shutil
        patched = self.root / "web-patches" / ("a" * 40) / "200"
        shutil.copytree(self.h["release"](200), patched)
        self.h["select"](patched)
        snap = self.h["backup"]("before-201")
        self.h["select"](self.h["release"](201))
        with patch.dict(self.h["restore"].__globals__, service=lambda _: None, ready=lambda: None):
            self.h["restore"](snap.name)
        self.assertEqual(patched, (self.root / "current").resolve())
        (patched / "web/index.html").write_text("corrupt")
        with self.assertRaisesRegex(RuntimeError, "verification"):
            self.h["backup"]("manual")

    def browser_candidate(self):
        web = self.root / "web"
        (web / "index.html").write_text("patched")
        (web / "wordperch.js").write_text("launcher")
        (web / "reader.wasm").write_text("wasm")
        return web

    def browser_job(self, revision, ready, changes="apps/flutter/lib/reader/view.dart"):
        def git(*args):
            return {"status": "", "rev-parse": revision, "diff": changes}[args[1]]

        return patch.dict(self.h["patch_web"].__globals__, ready=ready, output=git, run=Mock(),
                          service=Mock(side_effect=AssertionError("unexpected restart")),
                          iphone=Mock(side_effect=AssertionError("unexpected device access")))

    def flutter_build(self, number=202):
        """Stages [number] as a Rust release with a Flutter reader and selects it, as after a switch."""
        build = self.rust_release(number, web=self.flutter_candidate(name=f"flutter-{number}"))
        self.h["select"](build)
        return build

    def flutter_source(self, web):
        """The checkout a browser patch builds: its reader build is [web]."""
        (self.root / "apps/flutter/build").mkdir(parents=True)
        (self.root / "apps/flutter/pubspec.lock").touch()
        (self.root / "apps/flutter/build/reader").symlink_to(web)
        return self.root / "apps/flutter/build/reader"

    def test_web_patch_keeps_verified_packages_and_original_data_and_can_revert(self):
        revision = "b" * 40
        original = self.flutter_build()
        self.flutter_source(self.flutter_candidate(name="patched"))
        check = Mock()
        job = self.h["patch_web"]
        with self.browser_job(revision, lambda: None), patch.dict(
                job.__globals__, release_source=lambda _: nullcontext(self.root), verify_browser_startup=check):
            job(False, lambda _: None)
            job(False, lambda _: None)
            # The browser checks run the server the release carries.
            check.assert_called_once_with(self.root, number=202, server=original / "rust")
            patched = self.root / "web-patches" / revision / "202"
            self.assertEqual(patched, (self.root / "current").resolve())
            self.assertEqual(202, self.h["active_build"]())
            self.assertEqual(os.readlink(original / "rust"), os.readlink(patched / "rust"))
            for name in ("server/bin/wordperch", "household/start", "plugins/openlibrary.wasm", "wordperch.apk"):
                self.assertEqual((original / name).read_bytes(), (patched / name).read_bytes())
            saved = self.h["backup"]("manual")
            info = json.loads((saved / "manifest.json").read_text())
            self.assertEqual(self.h["snapshot_release"](info), patched)
            self.edit()
            job(True, lambda _: None)
            self.assertEqual(original, (self.root / "current").resolve())
            with closing(sqlite3.connect(self.db)) as db:
                self.assertEqual("later", db.execute("select body from reader_note").fetchone()[0])

    def test_browser_patch_preserves_the_release_launcher_server_and_plugins(self):
        base = self.rust_release(202)
        candidate = self.h["stage_web"](202, "b" * 40, self.browser_candidate())
        for name in ("household/start", "plugins/openlibrary.wasm", "server/bin/wordperch"):
            self.assertEqual((base / name).read_bytes(), (candidate / name).read_bytes())
            self.assertEqual((base / name).stat().st_mode, (candidate / name).stat().st_mode)
        self.assertEqual(os.readlink(base / "rust"), os.readlink(candidate / "rust"))
        self.assertEqual(json.loads((base / "release.json").read_text())["server"],
                         json.loads((candidate / "release.json").read_text())["server"])
        # A release from before the generic launcher keeps the launcher it starts with.
        with patch("builtins.print"):
            self.h["preserve_launcher"]()
        older = self.h["stage_web"](200, "c" * 40, self.browser_candidate())
        self.assertEqual(LEGACY_LAUNCHER, (older / "start").read_text())
        self.assertFalse((older / "rust").exists())
        self.assertEqual(200, self.h["active_build"]())

    def test_web_patch_rejects_changed_server_even_with_rebuilt_manifest(self):
        revision = "c" * 40
        self.flutter_build()
        patch_dir = self.h["stage_web"](202, revision, self.flutter_candidate(name="patch"))
        (patch_dir / "server/bin/wordperch").write_text("unexpected")
        manifest = patch_dir / "release.json"
        info = json.loads(manifest.read_text())
        manifest.unlink()
        info["files"] = self.h["files"](patch_dir, skip=self.h["OUTSIDE_INVENTORY"])
        manifest.write_text(json.dumps(info))
        with self.browser_job(revision, lambda: None), self.assertRaisesRegex(RuntimeError, "preserve"):
            self.h["patch_web"](False, lambda _: None)
        self.assertEqual(self.h["release"](202), (self.root / "current").resolve())

    def test_failed_web_delivery_reselects_the_previous_verified_patch(self):
        self.flutter_build()
        web = self.flutter_candidate(name="patch")
        previous = self.h["stage_web"](202, "a" * 40, web)
        self.h["select"](previous)
        revision = "d" * 40
        self.h["stage_web"](202, revision, web)
        ready = Mock(side_effect=[None, RuntimeError("stale bytes"), None])
        with self.browser_job(revision, ready), self.assertRaisesRegex(RuntimeError, "stale bytes"):
            self.h["patch_web"](False, lambda _: None)
        self.assertEqual(3, ready.call_count)
        self.assertEqual(previous, (self.root / "current").resolve())
        https = Mock(side_effect=RuntimeError("HTTPS failed"))
        with self.browser_job(revision, Mock()), patch.dict(self.h["patch_web"].__globals__, verify_private_reader=https):
            with self.assertRaisesRegex(RuntimeError, "HTTPS failed"):
                self.h["patch_web"](False, lambda _: None)
        self.assertEqual(previous, (self.root / "current").resolve())

    def test_web_patch_requires_ui_changes_and_refuses_server_or_shared_contract_edits(self):
        self.flutter_build()
        for changes in ["docs/readme.md", "apps/flutter/lib/a.dart\ncrates/server/src/main.rs",
                        "apps/flutter/web_reader/index.html\ncontracts/v2/setup.openapi.json"]:
            with self.browser_job("e" * 40, lambda: None, changes), self.assertRaisesRegex(RuntimeError, "full update"):
                self.h["patch_web"](False, lambda _: None)

    def test_cli_reports_preflight_failures_without_a_traceback(self):
        result = subprocess.run([sys.executable, "-I", str(ROOT / "tools/release/household"), "follow", "invalid"],
                                env=dict(os.environ, WORDPERCH_HOME=str(self.root)),
                                capture_output=True, text=True, timeout=5)
        self.assertEqual(1, result.returncode)
        self.assertEqual("WordPerch: Invalid batch ID", result.stderr.strip())
        self.assertNotIn("complete", result.stdout)

    def test_cli_never_prints_subprocess_arguments_and_preserves_busy_status(self):
        cmd = ["/usr/bin/systemd-run", "--setenv=PRIVATE=never-print"]
        cli = self.h["cli"]
        for error in (subprocess.CalledProcessError(9, cmd), subprocess.TimeoutExpired(cmd, 3)):
            with patch.dict(cli.__globals__, main=Mock(side_effect=error)), self.assertRaises(SystemExit) as stopped:
                cli()
            message = str(stopped.exception)
            self.assertIn("systemd-run", message)
            self.assertIn("household status", message)
            self.assertNotIn("never-print", message)
        with patch.dict(cli.__globals__, main=Mock(side_effect=SystemExit(os.EX_TEMPFAIL))), self.assertRaises(SystemExit) as busy:
            cli()
        self.assertEqual(os.EX_TEMPFAIL, busy.exception.code)

    def test_status_reports_phase_while_update_keeps_the_lock_and_clears_it_on_failure(self):
        def check_status(*options):
            result = subprocess.run([sys.executable, "-I", str(ROOT / "tools/release/household"), "status", *options],
                                    env=dict(os.environ, WORDPERCH_HOME=str(self.root)),
                                    capture_output=True, text=True, timeout=5)
            self.assertEqual(os.EX_TEMPFAIL, result.returncode, result.stderr)
            self.assertIn("Selected server build 200", result.stdout)
            self.assertNotIn("Serving", result.stdout)
            return result.stdout

        lock = self.root / ".maintenance"
        with self.assertRaisesRegex(RuntimeError, "signed archive"):
            with self.h["maintenance"]("update") as progress:
                progress("Preparing and verifying the signed iPhone archive for build 201")
                self.assertIn("signed iPhone archive for build 201", check_status())
                self.assertIn("signed iPhone archive for build 201", check_status("--iphone"))
                progress("Rechecking")
                status = check_status()
                self.assertIn("Rechecking (", status)
                self.assertNotIn("archive", status)
                raise RuntimeError("Missing signed archive")
        self.assertEqual(b"", lock.read_bytes())
        self.assertEqual(200, self.h["active_build"]())
        with self.h["maintenance"]("status") as progress:
            self.assertIsNone(progress)

    def test_browser_checks_validate_web_bundle_and_server_http_endpoints(self):
        verify = self.h["verify_browser_startup"]
        server = self.root / "nix/store/0007-wordperch-server"
        web = self.root / "apps/flutter/build/reader"
        web.mkdir(parents=True)
        with self.assertRaisesRegex(RuntimeError, "Incomplete browser distribution"):
            verify(self.root, number=7, server=server, web=web)
        (web / "index.html").write_text("<html></html>")
        (web / "app.js").write_text("console.log(1);")
        (web / "app.wasm").write_bytes(b"\0asm")
        # Without a server binary on disk, asset validation succeeds cleanly.
        verify(self.root, number=7, server=server, web=web)

    def test_busy_status_handles_a_legacy_lock_without_editing_it(self):
        import fcntl
        with (self.root / ".maintenance").open("a") as legacy:
            fcntl.flock(legacy, fcntl.LOCK_EX)
            with self.assertRaises(SystemExit) as busy:
                with self.h["maintenance"]("status"):
                    self.fail("status should not probe a busy installation")
            self.assertEqual(os.EX_TEMPFAIL, busy.exception.code)
            self.assertEqual(0, os.fstat(legacy.fileno()).st_size)

    def test_background_batch_pins_source_and_honors_dry_run_without_inheriting_secrets(self):
        revision = "a" * 40
        fn = self.h["background_update"]
        def git(*args):
            return "" if args[1] == "status" else revision
        with patch.dict(fn.__globals__, output=git), patch.dict(os.environ, SECRET_FOR_TEST="never-forward"), \
                patch("subprocess.run") as start:
            fn(server_only=True, dry_run=True)
            command, = start.call_args.args
            self.assertEqual(("systemd-run", "--user", "--collect"), command[:3])
            self.assertEqual(("update", "--server-only", "--dry-run"), command[-3:])
            self.assertNotIn("--background", command)
            self.assertNotIn("never-forward", str(command))
            self.assertIn("--setenv=WORDPERCH_UPDATE_REVISION=" + revision, command)
            self.assertIn("--setenv=WORDPERCH_HOME=" + str(self.root), command)
            log, = self.root.glob("update-*.log")
            self.assertEqual(0o600, log.stat().st_mode & 0o777)
            self.assertIn("--property=StandardOutput=append:" + str(log), command)
            fn(server_only=False, dry_run=False)
            command, = start.call_args.args
            self.assertEqual("update", command[-1])
            self.assertNotIn("--dry-run", command)
            self.assertNotIn("--server-only", command)
            self.assertEqual(2, len(list(self.root.glob("update-*.log"))))

    def test_wait_checks_worker_completion_then_only_the_requested_targets(self):
        fn = self.h["background_update"]
        script = ROOT / "tools/release/household"

        def git(*args):
            return "" if args[1] == "status" else "c" * 40

        def execute(*args):
            self.assertIn("--wait", args)
            self.assertNotIn("--wait", args[args.index(script):])
            path = next(a.split("append:", 1)[1] for a in args if str(a).startswith("--property=StandardOutput="))
            batch = Path(path).stem.removeprefix("update-")
            self.assertIn("--setenv=WORDPERCH_BATCH=" + batch, args)
            Path(path).write_text("private messages\n" + marker.replace("ID", batch) + "\n")

        check, status = Mock(side_effect=execute), Mock()
        with patch.dict(fn.__globals__, output=git, run=check, status=status), patch("builtins.print") as notice:
            for server_only, scope in ((True, "server"), (False, "household")):
                marker = f"Batch ID {scope} 204\nHousehold update verified."
                check.reset_mock()
                status.reset_mock()
                fn(server_only, False, wait=True)
                check.assert_called_once()
                status.assert_called_once_with(not server_only, expected=204)
            marker = "Would keep build 204.\nBatch ID preview 204\nDry run complete."
            check.reset_mock()
            status.reset_mock()
            fn(False, True, wait=True)
            check.assert_called_once()
            notice.assert_any_call("Would keep build 204.")
            self.assertNotIn("private messages", str(notice.call_args_list))
            for marker in ("", "Dry run complete.", "Household update verified.",
                           "Batch ID household 204\nHousehold update verified.\nFailure",
                           "Batch other household 204\nHousehold update verified."):
                check.reset_mock()
                with self.assertRaisesRegex(RuntimeError, "Incomplete update"):
                    fn(False, False, wait=True)
                check.assert_called_once()
            marker = "Batch ID server 204\nHousehold update verified."
            with self.assertRaisesRegex(RuntimeError, "Unexpected update targets"):
                fn(False, False, wait=True)
            status.assert_not_called()

    def test_reconnect_waits_and_verifies_only_the_named_build_without_installing(self):
        fn = self.h["follow"]
        batch = "c" * 12 + "-test_run"
        log = self.root / f"update-{batch}.log"
        log.touch(mode=0o600)
        def finish(_):
            log.write_text(f"Batch {batch} household 200\nHousehold update verified.\n")
        worker = Mock(side_effect=["active", "inactive", "inactive", "inactive", "failed", "inactive"])
        phone, ready = Mock(), Mock()
        with patch.dict(fn.__globals__, output=worker, run=lambda *_: self.fail("started deployment"),
                        ready=ready, iphone=phone), patch("time.sleep", side_effect=finish) as sleep:
            fn(batch)
            sleep.assert_called_once()
            phone.assert_called_once_with(200, status_only=True)
            ready.assert_called_once()
            self.h["select"](self.h["release"](201))
            with self.assertRaisesRegex(RuntimeError, "selected build is now 201"):
                fn(batch)
            log.write_text(f"Batch {batch} server 201\nHousehold update verified.\n")
            fn(batch)
            with self.assertRaisesRegex(RuntimeError, "worker failed"):
                fn(batch)
            log.write_text("Household update verified.\n")
            with self.assertRaisesRegex(RuntimeError, "Incomplete update"):
                fn(batch)
            phone.assert_called_once()
            self.assertEqual(2, ready.call_count)

    def test_reconnect_rejects_paths_and_unsafe_logs_before_waiting(self):
        fn = self.h["follow"]
        batch = "b" * 12 + "-log"
        log = self.root / f"update-{batch}.log"
        with patch.dict(fn.__globals__, output=lambda *_: self.fail("checked a service")):
            for name in ("../unsafe", "", batch):
                with self.assertRaises(RuntimeError):
                    fn(name)
            log.symlink_to(self.db)
            with self.assertRaisesRegex(RuntimeError, "unsafe"):
                fn(batch)
            log.unlink()
            log.touch()
            log.chmod(0o644)
            with self.assertRaisesRegex(RuntimeError, "unsafe"):
                fn(batch)

    def test_background_batch_refuses_dirty_or_changed_checkout(self):
        fn = self.h["background_update"]
        with patch.dict(fn.__globals__, output=lambda *_: "dirty"), patch("subprocess.run") as start:
            with self.assertRaisesRegex(RuntimeError, "Commit tracked changes"):
                fn(server_only=False, dry_run=False)
            start.assert_not_called()
        def git(*args):
            return "" if args[1] == "status" else "b" * 40
        with patch.dict(os.environ, WORDPERCH_UPDATE_REVISION="a" * 40), \
                patch.dict(fn.__globals__, output=git, run=lambda *_: None, iphone_config=lambda: self.fail("device")):
            with self.assertRaisesRegex(RuntimeError, "checkout changed"):
                self.h["update"]()

    def test_a_commit_the_main_gate_passed_builds_without_rerunning_its_check(self):
        log = self.root / "main-gate.log"
        gate = patch.dict(os.environ, WORDPERCH_MAIN_GATE_LOG=str(log))
        gate.start()
        self.addCleanup(gate.stop)
        passed, failed, retried = "a" * 40, "b" * 40, "c" * 40
        self.assertFalse(self.h["gate_passed"](passed))
        log.write_text(f"PASS {passed} t 11m feat: one |\nFAIL {failed} t 9m fix: two | :x:test\n"
                       f"PASS {retried} t 3m fix: three |\nFAIL {retried} t 3m fix: three | :y:test\n")
        self.assertTrue(self.h["gate_passed"](passed))
        self.assertFalse(self.h["gate_passed"](failed))
        self.assertFalse(self.h["gate_passed"](retried), "the latest verdict counts")
        self.assertFalse(self.h["gate_passed"](passed[:12]), "only the exact commit counts")
        self.assertEqual([], self.h["full_checks"](True))
        self.assertEqual([("tools/dev/rust-gate", "release"), ("tools/dev/flutter-review", "check")],
                         self.h["full_checks"](False))
        self.assertEqual([("tools/dev/flutter-review", "check")], self.h["full_checks"](False, rust=False, web=True))
        self.assertEqual([("tools/dev/rust-gate", "release")], self.h["full_checks"](False, rust=True, web=False))

    @unittest.skipUnless(shutil.which("rsync"), "rsync keeps the build folder between updates")
    def test_the_build_folder_takes_every_tracked_file_and_keeps_earlier_output(self):
        repo = self.root / "repo"
        (repo / "plugins/fixtures").mkdir(parents=True)
        (repo / "plugins/fixtures/build").write_text("a tracked tool")
        git = ["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
        for command in (["init", "-q"], ["add", "."], ["commit", "-qm", "test: fixture"]):
            subprocess.run([*git, *command], check=True)
        kept = ["build/server", "apps/flutter/build/web", "apps/flutter/.dart_tool/cache"]
        for name in [*kept, "removed/since"]:
            target = self.root / "build-source" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("earlier")
        with chdir(repo), self.h["release_source"]("HEAD") as src:
            self.assertEqual("a tracked tool", (src / "plugins/fixtures/build").read_text())
            for name in kept:
                self.assertEqual("earlier", (src / name).read_text())
            self.assertFalse((src / "removed").exists())

    def test_a_release_builds_its_server_reader_and_tv_package_from_the_archived_revision_only(self):
        build = self.h["build_candidate"]
        with self.assertRaisesRegex(RuntimeError, "Missing client"):
            build(self.root, 202, "fixture", False)
        for name in ("apps/flutter/pubspec.lock", "apps/flutter/build/reader/flutter_bootstrap.js"):
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.touch()
        store = self.root / "nix/store/0203-wordperch-server"
        with patch.dict(build.__globals__, run=Mock(), stage=Mock(), sign_tv_package=Mock(),
                        build_server=Mock(return_value=store), verify_browser_startup=Mock()) as ns:
            for passed in (True, False):
                for name in ("run", "stage", "sign_tv_package", "build_server", "verify_browser_startup"):
                    ns[name].reset_mock()
                build(self.root, 203, "fixture", passed, include_tv=True)
                args = {call.args for call in ns["run"].call_args_list}
                expected = {
                    ("tools/dev/flutter-reader",),
                    ("tools/dev/flutter-native", "tv-household"),
                    ("python3", "-I", "tests/integration/database_backup.py"),
                }
                if not passed:
                    expected |= {("tools/dev/rust-gate", "release"), ("tools/dev/flutter-review", "check")}
                self.assertEqual(expected, args)
                ns["build_server"].assert_called_once_with(self.root, 203)
                ns["sign_tv_package"].assert_called_once_with(self.root, 203)
                ns["verify_browser_startup"].assert_called_once_with(
                    self.root, number=203, server=store, web=self.root / "apps/flutter/build/reader")
                staged = ns["stage"].call_args
                self.assertEqual((203, "fixture"), staged.args[:2])
                self.assertEqual(self.h["FRONT_DOOR"], (staged.args[2] / "bin/wordperch").read_text())
                self.assertEqual(self.root / "apps/flutter/build/reader", staged.args[3])
                self.assertEqual(ns["sign_tv_package"].return_value, staged.args[4])
                self.assertEqual(self.root / "deploy/household/start", staged.args[5])
                self.assertEqual(store, staged.kwargs["store"])
                self.assertEqual([self.root / "plugins/shelf/openlibrary.wasm"], staged.kwargs["plugins"])
            # Without include_tv, the Android TV APK is skipped during server/web/iPhone updates.
            for name in ("run", "stage", "sign_tv_package", "build_server", "verify_browser_startup"):
                ns[name].reset_mock()
            build(self.root, 204, "fixture", True, include_tv=False)
            self.assertNotIn(("tools/dev/flutter-native", "tv-household"), {c.args for c in ns["run"].call_args_list})
            ns["sign_tv_package"].assert_not_called()
            self.assertIsNone(ns["stage"].call_args.args[4])

    def test_change_detection_skips_unchanged_server_or_web_builds(self):
        self.assertTrue(self.h["needs_server_build"](None))
        self.assertTrue(self.h["needs_web_build"](None))
        self.assertFalse(self.h["needs_server_build"](["apps/flutter/lib/reader/home.dart"]))
        self.assertTrue(self.h["needs_web_build"](["apps/flutter/lib/reader/home.dart"]))
        self.assertTrue(self.h["needs_server_build"](["crates/http/src/api/voice.rs"]))
        self.assertFalse(self.h["needs_web_build"](["crates/http/src/api/voice.rs"]))
        self.assertFalse(self.h["needs_plugins_check"](["crates/http/src/api/voice.rs"]))
        self.assertTrue(self.h["needs_plugins_check"](["plugins/shelf/openlibrary.wasm"]))
        build = self.h["build_candidate"]
        for name in ("apps/flutter/pubspec.lock", "apps/flutter/build/reader/flutter_bootstrap.js"):
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.touch()
        reused_store = self.root / "nix/store/0200-wordperch-server"
        reused_web = self.root / "releases/200/web"
        with patch.dict(build.__globals__, run=Mock(), stage=Mock(), build_server=Mock(),
                        verify_browser_startup=Mock(), reuse_active_server=Mock(return_value=reused_store),
                        reuse_active_web=Mock(return_value=reused_web)) as ns:
            # Flutter-only change reuses active server and skips rust-gate/build_server.
            build(self.root, 205, "fixture", False, changed=["apps/flutter/lib/reader/home.dart"])
            cmds = {c.args for c in ns["run"].call_args_list}
            self.assertEqual({("tools/dev/flutter-review", "check"), ("tools/dev/flutter-reader",)}, cmds)
            ns["build_server"].assert_not_called()
            self.assertEqual(reused_store, ns["stage"].call_args.kwargs["store"])
            # Rust-only change reuses active web and skips flutter-review/flutter-reader.
            for name in ("run", "stage", "build_server", "verify_browser_startup"):
                ns[name].reset_mock()
            built_store = self.root / "nix/store/0206-wordperch-server"
            ns["build_server"].return_value = built_store
            build(self.root, 206, "fixture", False, changed=["crates/server/src/main.rs"])
            cmds = {c.args for c in ns["run"].call_args_list}
            self.assertEqual({("tools/dev/rust-gate", "release"), ("python3", "-I", "tests/integration/database_backup.py")}, cmds)
            ns["build_server"].assert_called_once_with(self.root, 206)
            self.assertEqual(reused_web, ns["stage"].call_args.args[3])

    def test_package_refuses_missing_key_mismatched_signer_and_wrong_build(self):
        sign = self.h["sign_tv_package"]
        key = self.root / ".android/debug.keystore"
        with patch.object(Path, "home", return_value=self.root), patch.dict(
                sign.__globals__, run=Mock(), output=Mock(), signer_env=dict) as ns:
            with self.assertRaisesRegex(RuntimeError, "Missing original"):
                sign(self.root, 202)
            key.parent.mkdir()
            key.touch()
            fingerprint = "Signer #1 certificate SHA-256 digest: " + "a" * 64
            apk = "package: name='com.wordperch.app' versionCode='202'"
            for invalid in (apk.replace("202", "203"), apk + "\napplication-debuggable", apk.replace("app", "preview")):
                ns["output"].side_effect = [fingerprint, invalid]
                with self.assertRaisesRegex(RuntimeError, "Wrong or debuggable"):
                    sign(self.root, 202)
            ns["output"].side_effect = [fingerprint + "\n" + fingerprint]
            with self.assertRaisesRegex(RuntimeError, "exactly one"):
                sign(self.root, 202)
            ns["run"].assert_not_called()
            ns["output"].side_effect = [fingerprint, apk, fingerprint[:-1] + "b"]
            with self.assertRaisesRegex(RuntimeError, "signer changed"):
                sign(self.root, 202)
            self.assertEqual(200, self.h["active_build"]())
            ns["output"].side_effect = [fingerprint, apk, fingerprint, apk]
            self.assertEqual("household.apk", sign(self.root, 202).name)
            # The TV keeps the identity it was paired with, wherever the Android tools kept it: try each one.
            first = self.root / ".config/.android/debug.keystore"
            first.parent.mkdir(parents=True)
            first.touch()
            ns["run"].reset_mock()
            ns["output"].side_effect = [fingerprint, apk, fingerprint[:-1] + "b", fingerprint, apk]
            self.assertEqual("household.apk", sign(self.root, 202).name)
            self.assertEqual([first, key], [c.args[3] for c in ns["run"].call_args_list])
            ns["output"].side_effect = [fingerprint, apk, fingerprint, apk]
            ns["run"].reset_mock()
            sign(self.root, 202)
            self.assertEqual([first], [c.args[3] for c in ns["run"].call_args_list])
            # An attempt that stopped after signing left its copy behind: the next one replaces it, never a link.
            left = self.root / "apps/flutter/build/native/tv-household/household.apk"
            left.parent.mkdir(parents=True)
            left.write_text("the last attempt")
            ns["output"].side_effect = [fingerprint, apk, fingerprint, apk]
            sign(self.root, 202)
            self.assertFalse(left.exists())
            left.symlink_to(first)
            ns["output"].side_effect = [fingerprint, apk]
            with self.assertRaisesRegex(RuntimeError, "Unexpected household package"):
                sign(self.root, 202)
            self.assertTrue(first.exists())

    def test_flutter_browser_patch_stays_on_the_same_client_and_build(self):
        job = self.h["patch_web"]
        revision = "b" * 40
        # A build from before the Rust server and the Flutter reader takes no browser patch.
        with self.browser_job(revision, lambda: None), self.assertRaisesRegex(RuntimeError, "can't be patched"):
            job(False, lambda _: None)
        base = self.flutter_build()
        with patch.dict(job.__globals__, release_source=lambda _: nullcontext(self.root),
                        verify_browser_startup=Mock(), stage_web=Mock(return_value=base),
                        verify_production_web=Mock()) as ns:
            for change in ("apps/flutter/android/build.gradle.kts", "apps/flutter/ios/App.swift",
                           "apps/flutter/lib/a.dart\ncrates/http/src/reader.rs", "deploy/household/start"):
                with self.browser_job(revision, lambda: None, change), self.assertRaisesRegex(RuntimeError, "full update"):
                    job(False, lambda _: None)
            reader = self.flutter_source(self.root / "flutter-202")
            with self.browser_job(revision, lambda: None, "apps/flutter/lib/reader.dart"):
                job(False, lambda _: None)
                ns["verify_browser_startup"].assert_called_once_with(self.root, number=202, server=base / "rust")
                ns["stage_web"].assert_called_once_with(202, revision, reader)
                commands = [call for call in ns["run"].call_args_list if call.args[0] != "git"]
                self.assertEqual([("tools/dev/flutter-reader",)], [c.args for c in commands])
                self.assertEqual("202", commands[0].kwargs["env"]["WORDPERCH_BUILD_NUMBER"])

    def test_dry_run_selects_new_staged_and_active_builds_without_distribution(self):
        def unexpected(*args, **kwargs):
            self.fail("Dry run tried to build, contact a device or change the server")
        def fetch(*args):
            self.assertEqual(("git", "fetch", "origin", "main"), args)
        def git(*args):
            return "" if args[1] == "status" else revision
        def preview(server_only=False):
            plan = []
            self.h["update"](server_only, plan.append, dry_run=True)
            return "\n".join(plan)
        with patch.dict(self.h["update"].__globals__, run=fetch, output=git, build=unexpected,
                        iphone_config=lambda: {}, iphone=unexpected, promote=unexpected,
                        backup=unexpected, service=unexpected, ready=lambda: None):
            revision = "new"
            plan = preview()
            self.assertIn("Would build and test 202", plan)
            self.assertIn("signed iPhone archive", plan)
            self.assertIn("promote the server and browser to 202", plan)
            self.assertIn("install build 202 only if required", plan)
            revision = "fixture"
            plan = preview(server_only=True)
            self.assertIn("Would reuse verified package 201", plan)
            self.assertNotIn("signed iPhone", plan)
            self.assertNotIn("install build", plan)
            self.assertEqual(200, self.h["active_build"]())
            self.h["select"](self.h["release"](201))
            plan = preview()
            self.assertIn("Would keep build 201", plan)
            self.assertNotIn("promote", plan)
            self.assertEqual(201, self.h["active_build"]())
            self.assertFalse((self.root / "releases/202").exists())

    def ai_choice(self, providers=("claude", "openrouter")):
        """A private ai.json naming a synthetic stand-in program; no real program or account (#208)."""
        program = self.root / "vendor/claude"
        program.parent.mkdir(exist_ok=True)
        program.write_bytes(b"synthetic claude stand-in")
        glibc = self.root / "glibc"
        glibc.mkdir(exist_ok=True)
        for name in self.h["GLIBC_FILES"]:
            (glibc / name).write_text("synthetic " + name)
        archive = self.root / "vendor/codex.tar.gz"
        archive.write_bytes(b"synthetic codex archive stand-in")
        opencode = self.root / "vendor/opencode.tar.gz"
        opencode.write_bytes(b"synthetic opencode archive stand-in")
        ai = self.root / "ai.json"
        ai.write_text(json.dumps({"providers": list(providers), "claude": {"program": str(program), "glibc": str(glibc)},
                                  "codex": {"archive": str(archive)}, "opencode": {"archive": str(opencode)},
                                  "openrouter": {"model": "synthetic/free", "endpoint": "synthetic", "ceilingUsd": "0.01"}}))
        ai.chmod(0o600)
        return program

    def test_ai_preview_names_the_program_it_would_copy_and_changes_nothing(self):
        program = self.ai_choice(("claude", "codex", "openrouter"))
        source = self.root / "source"
        digest = self.h["sha"](program)
        self.pin_claude(source, {"9.9.9": digest})
        archive = self.root / "vendor/codex.tar.gz"
        self.pin_codex(self.root / "source", self.h["sha"](archive))
        opencode = self.root / "vendor/opencode.tar.gz"
        self.pin_opencode(self.root / "source", self.h["sha"](opencode))
        plan = []
        with patch.dict(os.environ, PATH=str(self.root)):
            self.h["ai_preview"](self.root / "source", plan.append)
            text = "\n".join(plan)
            self.assertIn("Would copy Claude 9.9.9 (sha256 " + digest[:12], text)
            self.assertIn("Would copy Codex 8.8.8 (sha256 " + self.h["sha"](archive)[:12], text)
            self.assertIn("Would copy OpenCode 7.7.7 (sha256 " + self.h["sha"](opencode)[:12], text)
            self.assertIn("before listing openrouter.", text)
            self.assertIn("AI would stay off: Podman isn't installed on this host", text)
            self.pin_claude(source, {})
            plan.clear()
            self.h["ai_preview"](self.root / "source", plan.append)
            self.assertIn("Would leave claude off: The Claude program is not one of Anthropic's published builds",
                          "\n".join(plan))
            self.pin_codex(self.root / "source", "0" * 64)
            plan.clear()
            self.h["ai_preview"](self.root / "source", plan.append)
            self.assertIn("Would leave codex off: The Codex archive is not OpenAI's Codex 8.8.8 release this build pins",
                          "\n".join(plan))
            self.pin_opencode(self.root / "source", "0" * 64)
            plan.clear()
            self.h["ai_preview"](self.root / "source", plan.append)
            self.assertIn("Would leave openrouter off: The OpenCode archive is not the OpenCode 7.7.7 release this build pins",
                          "\n".join(plan))
        self.assertFalse((self.root / "agents").exists())
        (self.root / "ai.json").chmod(0o644)
        with self.assertRaisesRegex(RuntimeError, "owner-only ai.json"):
            self.h["ai_preview"](self.root / "source", plan.append)
        (self.root / "ai.json").unlink()
        plan.clear()
        self.h["ai_preview"](self.root / "source", plan.append)
        self.assertEqual(["AI providers stay off: there is no ai.json."], plan)

    def pin_claude(self, source, builds):
        """A source tree whose bundled Claude recipe accepts [builds], one version to its digest, or nothing."""
        for version, digest in builds.items():
            self.pin_recipe(source, "claude", version, digest)
        if not builds:
            (source / self.h["RECIPES"] / "claude.json").unlink(missing_ok=True)

    def pin_recipe(self, source, program, version, digest):
        """A source tree whose bundled recipe pins [program]'s release [version] at [digest], on every platform."""
        recipes = source / self.h["RECIPES"]
        recipes.mkdir(parents=True, exist_ok=True)
        download = {"source": f"https://example.invalid/{program}.tar.gz", "sha256": digest, "libraries": []}
        (recipes / f"{program}.json").write_text(json.dumps({
            "format": 1, "program": program, "version": version,
            "downloads": {"linux/amd64": download, "linux/arm64": download}}))

    def pin_codex(self, source, digest):
        """A source tree that pins [digest] as synthetic Codex 8.8.8."""
        self.pin_recipe(source, "codex", "8.8.8", digest)

    def pin_opencode(self, source, digest):
        """A source tree that pins [digest] as synthetic OpenCode 7.7.7."""
        self.pin_recipe(source, "opencode", "7.7.7", digest)

    def test_openrouter_runs_only_through_the_opencode_archive_copied_in_by_checksum(self):
        self.ai_choice(("openrouter",))
        opencode = self.root / "vendor/opencode.tar.gz"
        checks = []
        def check(build, env, providers):
            checks.append((providers, sorted(env)))
            return {"ready": True, "providers": {"openrouter": {"ready": True}}}
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None, check_ai=check), patch("builtins.print"):
            self.h["promote"](201)
        agents = (self.root / "agents/201.env").read_text()
        self.assertIn("export WORDPERCH_AI_PROVIDERS=openrouter\n", agents)
        copied = Path(re.search(r"WORDPERCH_OPENCODE_ARCHIVE=(\S+)", agents).group(1))
        self.assertEqual(self.root / "agents/opencode" / self.h["sha"](opencode) / self.h["OPENCODE_ARCHIVE"], copied)
        self.assertEqual(opencode.read_bytes(), copied.read_bytes())
        self.assertEqual(0o400, copied.stat().st_mode & 0o777)
        glibc = Path(re.search(r"WORDPERCH_OPENCODE_GLIBC=(\S+)", agents).group(1))
        self.assertEqual(sorted(self.h["GLIBC_FILES"]), sorted(p.name for p in glibc.iterdir()))
        self.assertEqual([(["openrouter"], ["WORDPERCH_OPENCODE_ARCHIVE", "WORDPERCH_OPENCODE_GLIBC",
                           "WORDPERCH_OPENROUTER_CEILING_USD", "WORDPERCH_OPENROUTER_ENDPOINT", "WORDPERCH_OPENROUTER_MODEL"])],
                         checks)
        # Without the archive OpenRouter stays off and says why: there is no other way for readers' keys to run.
        opencode.unlink()
        plan = self.h["ai_plan"](self.h["ai_config"]())
        self.assertIn("OpenRouter runs only through OpenCode", plan["problems"]["openrouter"])

    def test_the_tv_is_sent_a_build_only_while_the_server_is_ready_and_running_it(self):
        # Build 220 once crash-looped, and push-tv still installed it on the TV ahead of the restored server.
        touched = []
        def adb(*args):
            touched.append(args)
            raise RuntimeError("reached the TV")
        def down():
            raise self.h["HouseholdError"]("Readiness failed. Check the service before allowing more writes.")
        with patch.dict(self.h["push_tv"].__globals__, ready=down, output=adb):
            with self.assertRaisesRegex(RuntimeError, "The TV stays as it is: the server isn't ready on build 200"):
                self.h["push_tv"]()
        with patch.dict(self.h["push_tv"].__globals__, ready=lambda: None, served_build=lambda: 199, output=adb):
            with self.assertRaisesRegex(RuntimeError, "the server runs build 199, but build 200 is selected"):
                self.h["push_tv"]()
        def silent():
            raise self.h["HouseholdError"]("The server didn't say which build it runs")
        with patch.dict(self.h["push_tv"].__globals__, ready=lambda: None, served_build=silent, output=adb):
            with self.assertRaisesRegex(RuntimeError, "didn't say which build it runs"):
                self.h["push_tv"]()
        self.assertEqual([], touched, "the TV was contacted before the server was confirmed")
        # Ready and running the selected build: only then is the TV contacted.
        (self.root / "tv-address").write_text("synthetic-tv")
        with patch.dict(self.h["push_tv"].__globals__, ready=lambda: None, served_build=lambda: 200, output=adb):
            with self.assertRaisesRegex(RuntimeError, "reached the TV"):
                self.h["push_tv"]()
        self.assertEqual(1, len(touched))

    def test_an_openrouter_price_ceiling_outside_the_servers_range_is_refused_before_any_build(self):
        # The server takes more than 0 and at most 1 US dollar (RouterRoute); a ceiling of 0 once stopped a build.
        for bad in ("0", "-0.01", "1.01", "NaN", "a cent"):
            with self.assertRaisesRegex(RuntimeError, "more than 0 and at most 1 US dollar"):
                self.h["write_ai_config"]("openrouter", openrouter={"model": "synthetic/free", "endpoint": "synthetic",
                                                                     "ceilingUsd": bad})
            self.assertFalse((self.root / "ai.json").exists(), bad)
        # An ai.json already holding one is reported by the dry run, and OpenRouter isn't listed.
        self.ai_choice(("openrouter",))
        saved = json.loads((self.root / "ai.json").read_text())
        saved["openrouter"]["ceilingUsd"] = "0"
        (self.root / "ai.json").write_text(json.dumps(saved))
        plan = self.h["ai_plan"](self.h["ai_config"]())
        self.assertIn("openrouter.ceilingUsd is 0: it must be more than 0 and at most 1 US dollar", plan["problems"]["openrouter"])
        for good in ("0.01", "1", "0.5"):
            self.assertIsNone(self.h["ceiling_problem"](good), good)

    def test_the_ai_command_takes_only_the_opencode_archive_this_source_pins(self):
        archive = self.root / "vendor/opencode.tar.gz"
        archive.parent.mkdir(exist_ok=True)
        archive.write_bytes(b"synthetic opencode archive stand-in")
        self.pin_opencode(self.root / "source", "0" * 64)
        with self.assertRaisesRegex(RuntimeError, "not the OpenCode release archive this source pins"):
            self.h["write_ai_config"]("openrouter", opencode_archive=str(archive), source=self.root / "source")
        self.assertFalse((self.root / "ai.json").exists())
        self.pin_opencode(self.root / "source", self.h["sha"](archive))
        with patch("builtins.print"):
            self.h["write_ai_config"]("openrouter", openrouter={"model": "synthetic/free"}, opencode_archive=str(archive),
                                      source=self.root / "source")
        saved = json.loads((self.root / "ai.json").read_text())
        self.assertEqual({"providers": ["openrouter"], "opencode": {"archive": str(archive.resolve())},
                          "openrouter": {"model": "synthetic/free"}}, saved)

    def test_codex_is_copied_in_by_checksum_and_named_to_the_server(self):
        self.ai_choice(("codex",))
        archive = self.root / "vendor/codex.tar.gz"
        checks = []
        def check(build, env, providers):
            checks.append((providers, sorted(env)))
            return {"ready": True, "providers": {"codex": {"ready": True}}}
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None, check_ai=check), patch("builtins.print"):
            self.h["promote"](201)
        agents = (self.root / "agents/201.env").read_text()
        self.assertIn("export WORDPERCH_AI_PROVIDERS=codex\n", agents)
        copied = Path(re.search(r"WORDPERCH_CODEX_ARCHIVE=(\S+)", agents).group(1))
        self.assertEqual(self.root / "agents/codex" / self.h["sha"](archive) / self.h["CODEX_ARCHIVE"], copied)
        self.assertEqual(archive.read_bytes(), copied.read_bytes())
        self.assertEqual(0o400, copied.stat().st_mode & 0o777)
        self.assertEqual([(["codex"], ["WORDPERCH_CODEX_ARCHIVE"])], checks)
        # A missing archive leaves Codex off and says why; the others are unaffected.
        archive.unlink()
        plan = self.h["ai_plan"](self.h["ai_config"]())
        self.assertEqual("Name OpenAI's Codex release archive in ai.json (codex.archive)", plan["problems"]["codex"])

    def test_the_ai_command_takes_only_the_codex_archive_this_source_pins(self):
        archive = self.root / "vendor/codex.tar.gz"
        archive.parent.mkdir(exist_ok=True)
        archive.write_bytes(b"synthetic codex archive stand-in")
        self.pin_codex(self.root / "source", "0" * 64)
        with self.assertRaisesRegex(RuntimeError, "not the Codex release archive this source pins"):
            self.h["write_ai_config"]("codex", codex_archive=str(archive), source=self.root / "source")
        self.assertFalse((self.root / "ai.json").exists())
        self.pin_codex(self.root / "source", self.h["sha"](archive))
        with patch("builtins.print"):
            self.h["write_ai_config"]("codex", codex_archive=str(archive), source=self.root / "source")
        saved = json.loads((self.root / "ai.json").read_text())
        self.assertEqual({"providers": ["codex"], "codex": {"archive": str(archive.resolve())}}, saved)
        self.assertEqual(0o600, (self.root / "ai.json").stat().st_mode & 0o777)

    def test_promotion_lists_only_the_providers_its_build_checked_on_this_host(self):
        program = self.ai_choice()
        answers = iter([
            {"ready": True, "claudeVersion": "9.9.9", "providers": {"claude": {"ready": True}, "openrouter": {"ready": True}}},
            {"ready": False, "environment": "Needs Podman on your server",
             "providers": {"claude": {"ready": False}, "openrouter": {"ready": False}}},
        ])
        checks, said = [], []
        def check(build, env, providers):
            checks.append((build.name, providers, sorted(env)))
            return next(answers)
        with patch.dict(self.h["promote"].__globals__, service=lambda _: None, ready=lambda: None,
                        rehearse=lambda *_: None, check_ai=check), patch("builtins.print", side_effect=lambda *a, **_: said.append(" ".join(map(str, a)))):
            self.h["promote"](201)
            agents = (self.root / "agents/201.env").read_text()
            self.assertIn("export WORDPERCH_AI_PROVIDERS=claude,openrouter\n", agents)
            self.assertIn("export WORDPERCH_OPENROUTER_MODEL=synthetic/free\n", agents)
            copied = Path(re.search(r"WORDPERCH_CLAUDE_PROGRAM=(\S+)", agents).group(1))
            self.assertEqual(self.root / "agents/claude" / self.h["sha"](program) / "claude", copied)
            self.assertEqual(program.read_bytes(), copied.read_bytes())
            glibc = Path(re.search(r"WORDPERCH_CLAUDE_GLIBC=(\S+)", agents).group(1))
            self.assertEqual(sorted(self.h["GLIBC_FILES"]), sorted(p.name for p in glibc.iterdir()))
            self.assertEqual(0o600, (self.root / "agents/201.env").stat().st_mode & 0o777)
            self.assertIn("AI providers listed: claude, openrouter (Claude 9.9.9).", "\n".join(map(str, said)))
            # The next build, on a host whose engine is gone: everything stays off, and the update says why.
            self.rust_release(202)
            self.h["promote"](202)
        agents = (self.root / "agents/202.env").read_text()
        self.assertIn("export WORDPERCH_AI_PROVIDERS=''\n", agents)
        self.assertNotIn("CLAUDE", agents)
        self.assertNotIn("OPENROUTER", agents)
        self.assertNotIn("OPENCODE", agents)
        self.assertIn("AI stays off: Needs Podman on your server", "\n".join(map(str, said)))
        self.assertEqual([("201", ["claude", "openrouter"], ["WORDPERCH_CLAUDE_GLIBC", "WORDPERCH_CLAUDE_PROGRAM",
                          "WORDPERCH_OPENCODE_ARCHIVE", "WORDPERCH_OPENCODE_GLIBC", "WORDPERCH_OPENROUTER_CEILING_USD", "WORDPERCH_OPENROUTER_ENDPOINT", "WORDPERCH_OPENROUTER_MODEL"])],
                         checks[:1])

    def test_a_changed_ai_choice_is_checked_then_applied_with_one_restart(self):
        self.ai_choice(("openrouter",))
        calls = []
        def check(build, env, providers):
            calls.append(("check", providers))
            return {"ready": True, "providers": {p: {"ready": True} for p in providers}}
        with patch.dict(self.h["refresh_ai"].__globals__, check_ai=check, service=calls.append, ready=lambda: None):
            self.h["select"](self.h["release"](201))
            for _ in range(2):
                self.h["refresh_ai"](201, lambda _: None)
            self.assertEqual([("check", ["openrouter"]), "restart"], calls)
            (self.root / "ai.json").unlink()
            for _ in range(2):
                self.h["refresh_ai"](201, lambda _: None)
        self.assertEqual([("check", ["openrouter"]), "restart", "restart"], calls)
        self.assertIn("WORDPERCH_AI_PROVIDERS=''", (self.root / "agents/201.env").read_text())

    @unittest.skipUnless(os.name == "posix", "The household launcher is a bash script")
    def test_the_launcher_starts_each_release_the_way_it_was_made_to_start(self):
        probe = '#!/bin/sh\necho "[$WORDPERCH_AI_PROVIDERS] [$*] $WORDPERCH_WEB_DIR"\n'
        for number in (202, 203):
            self.rust_release(number, program=probe)
        self.h["write_agents_env"](202, "export WORDPERCH_AI_PROVIDERS=claude\n")
        with patch("builtins.print"):
            self.h["install_start"](self.h["release"](202))
        launcher = (ROOT / "deploy/household/start").read_bytes()
        self.assertEqual(launcher, (self.root / "start").read_bytes())
        # The launcher it replaced stays with each release made for it, and only there.
        self.assertEqual(LEGACY_LAUNCHER, (self.h["release"](200) / "start").read_text())
        for number in (201, 202, 203):
            self.assertFalse((self.h["release"](number) / "start").exists())
            self.h["release"](number)

        def launch(number, *args):
            self.h["select"](self.h["release"](number))
            return subprocess.run(["bash", str(self.root / "start"), *args], env=dict(PATH=os.environ["PATH"]),
                                  capture_output=True, text=True, cwd="/")

        for number, args, providers in ((202, (), "claude"), (203, ("plugins", "install", "x"), "")):
            started = launch(number, *args)
            self.assertEqual(0, started.returncode, started.stderr)
            said = started.stdout.strip()
            self.assertTrue(said.startswith(f"[{providers}] [{' '.join(args)}] "), said)
            self.assertTrue(said.endswith("/current/web"), said)
        # A release from before it starts with its own launcher, which runs no commands.
        self.assertEqual("legacy launcher []", launch(200).stdout.strip())
        self.assertEqual(2, launch(200, "plugins", "install", "x").returncode)
        # Installing it again changes nothing, and an older launcher never replaces it.
        self.h["install_start"](self.h["release"](203))
        self.h["install_start"](self.h["release"](200))
        self.assertEqual(launcher, (self.root / "start").read_bytes())
        # Without the database the launcher refuses to start rather than begin a new library.
        self.db.rename(self.db.with_name("moved"))
        self.assertNotEqual(0, launch(202).returncode)

    def test_dry_run_rejects_a_corrupt_staged_package_and_unhealthy_active_build(self):
        def git(*args):
            return "" if args[1] == "status" else "fixture"
        def unready():
            raise RuntimeError("Unhealthy")
        with patch.dict(self.h["update"].__globals__, run=lambda *_: None, output=git, ready=unready):
            with self.assertRaisesRegex(RuntimeError, "Unhealthy"):
                self.h["update"](server_only=True, dry_run=True)
            (self.h["release"](201) / "web/index.html").write_text("changed")
            with self.assertRaisesRegex(RuntimeError, "Release verification failed"):
                self.h["update"](server_only=True, dry_run=True)
            self.assertEqual(200, self.h["active_build"]())

    def test_batch_checks_the_archive_first_then_resumes_without_another_restart(self):
        calls = []
        phases = []
        def phone(number, install=False):
            calls.append(("install" if install else "check", number))
            if install and calls.count(("install", number)) == 1:
                raise RuntimeError("offline")
        def promote(number):
            calls.append(("server", number))
            self.h["select"](self.h["release"](number))
        def git(*args):
            return "" if args[1] == "status" else "fixture"
        with patch.dict(self.h["update"].__globals__, run=lambda *_: None, output=git,
                        iphone_config=lambda: {}, iphone=phone, promote=promote, ready=lambda: None):
            with self.assertRaisesRegex(RuntimeError, "offline"):
                self.h["update"](progress=phases.append)
            self.assertIn("signed iPhone archive for build 201", phases[1])
            self.assertIn("promoting server and web build 201", phases[2])
            self.assertIn("paired iPhone on build 201", phases[3])
            self.assertEqual(201, self.h["active_build"]())
            self.h["update"]()
            self.h["update"](server_only=True)
        self.assertEqual([("check", 201), ("server", 201), ("install", 201),
                          ("install", 201)], calls)

    def test_new_build_signs_the_iphone_archive_while_the_server_builds(self):
        calls = []
        class Job:
            def wait(self):
                calls.append("archive done")
        def start(number, commit):
            calls.append(("archive started", number, commit))
            return Job()
        def build(number):
            calls.append(("build", number))
            self.h["stage"](number, "new", self.root / "server", self.root / "web", self.root / "app.apk")
        def phone(number, install=False):
            calls.append(("install" if install else "check", number))
        def promote(number):
            calls.append(("server", number))
            self.h["select"](self.h["release"](number))
        with patch.dict(self.h["update"].__globals__, run=lambda *_: None,
                        output=lambda *a: "" if a[1] == "status" else "new",
                        iphone_config=lambda: {}, start_archive=start, build=build, iphone=phone,
                        promote=promote, ready=lambda: None, verify_private_reader=lambda: None):
            self.h["update"]()
        # The archive starts before the server build and finishes before the archive check.
        self.assertEqual([("archive started", 202, "new"), ("build", 202), "archive done", ("check", 202),
                          ("server", 202), ("install", 202)], calls)

    def test_wrong_revision_or_failed_signing_never_stops_the_server(self):
        def reject(*args, **kwargs):
            raise RuntimeError("invalid archive")
        with patch.dict(self.h["update"].__globals__, run=lambda *_: None,
                        output=lambda *a: "" if a[1] == "status" else "fixture",
                        iphone_config=lambda: {}, iphone=reject, promote=lambda _: self.fail("promoted")):
            with self.assertRaisesRegex(RuntimeError, "invalid archive"):
                self.h["update"]()
        self.assertEqual(200, self.h["active_build"]())

    def test_phone_rejects_simulator_and_debug_binaries(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        verify = helper["verify_reader_binary"]
        info = dict(CFBundleSupportedPlatforms=["iPhoneOS"], CFBundleExecutable="WordPerch")
        app = self.root / "Reader.app"
        app.mkdir()
        binary = app / "WordPerch"
        binary.write_bytes(b"ordinary release fixture")
        verify(app, info)
        with self.assertRaisesRegex(RuntimeError, "device build"):
            verify(app, dict(info, CFBundleSupportedPlatforms=["iPhoneSimulator"]))
        debug = app / "WordPerch.debug.dylib"
        debug.touch()
        with self.assertRaisesRegex(RuntimeError, "debug reader"):
            verify(app, info)
        debug.unlink()
        binary.write_bytes(b"")
        with self.assertRaisesRegex(RuntimeError, "Empty"):
            verify(app, info)

    def test_iphone_uses_the_exact_paired_device_and_verifies_the_installed_version(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        phone = dict(hardwareProperties=dict(deviceType="iPhone", udid="selected"),
                     connectionProperties=dict(pairingState="paired"), identifier="paired phone")
        versions, installs = [200, 201, 201, 202], []
        def device(*args):
            if args[:2] == ("list", "devices"):
                return dict(devices=[phone])
            self.assertIn("paired phone", args)
            if args[1] == "install":
                installs.append(args)
                return {}
            return dict(apps=[dict(bundleVersion=str(versions.pop(0)), version="0.1.0",
                                   bundleIdentifier="com.wordperch.app")])
        with patch.dict(helper["install"].__globals__, device=device):
            for _ in range(2):
                helper["install"]("fixture.app", 201, "0.1.0", "selected")
            with self.assertRaisesRegex(RuntimeError, "downgrade"):
                helper["install"]("fixture.app", 201, "0.1.0", "selected")
            with self.assertRaisesRegex(RuntimeError, "paired"):
                helper["install"]("fixture.app", 201, "0.1.0", "other")
        self.assertEqual(len(installs), 1)

    def test_new_batch_uses_the_next_number_and_promotes_only_a_commit_main_contains(self):
        builds, pushes = [], []
        def build(number):
            builds.append(number)
            self.h["stage"](number, "new", self.root / "server", self.root / "web", self.root / "app.apk")
        # The recheck asks git for the merge base of the tested commit and origin/main: a rewritten
        # main answers something else, while a main that only moved forward still answers the commit.
        tips = iter(["new", "new", "rewritten", "new", "new", "new"])
        def git(*args):
            return "" if args[1] == "status" else next(tips)
        with patch.dict(self.h["update"].__globals__, run=lambda *_: None, output=git, build=build,
                        iphone=lambda *a, **kw: self.fail("phone contacted"), promote=pushes.append):
            with self.assertRaisesRegex(RuntimeError, "no longer contains"):
                self.h["update"](server_only=True)
            self.assertEqual([], pushes)
            self.h["update"](server_only=True)
        self.assertEqual([202], builds)
        self.assertEqual([202], pushes)

    def test_iphone_config_rejects_unsafe_permissions_or_shell_arguments(self):
        import json
        f = self.root / "iphone.json"
        values = dict(mac="user@mac", team="A" * 10, udid="a" * 25)
        f.write_text(json.dumps(values))
        f.chmod(0o644)
        with self.assertRaisesRegex(RuntimeError, "private"):
            self.h["iphone_config"]()
        f.chmod(0o600)
        self.assertEqual(values, self.h["iphone_config"]())
        for name in values:
            f.write_text(json.dumps({**values, name: "-o invalid"}))
            with self.assertRaisesRegex(RuntimeError, "Invalid"):
                self.h["iphone_config"]()

    def test_failed_reconnection_checks_before_retrying_an_install(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        installs = []
        def device(*args):
            if args[:2] == ("list", "devices"):
                return {"devices": [dict(hardwareProperties=dict(deviceType="iPhone", udid="selected"),
                     connectionProperties=dict(pairingState="paired"), identifier="phone")]}
            if args[1] == "install":
                installs.append(args)
                raise RuntimeError("disconnected")
            return dict(apps=[dict(bundleVersion="201" if installs else "200", version="0.1.0",
                                   bundleIdentifier="com.wordperch.app")])
        with patch.dict(helper["install"].__globals__, device=device):
            with self.assertRaisesRegex(RuntimeError, "disconnected"):
                helper["install"]("fixture.app", 201, "0.1.0", "selected")
            helper["install"]("fixture.app", 201, "0.1.0", "selected")
        self.assertEqual(1, len(installs))

    def test_only_an_interrupted_source_transfer_can_be_restarted_before_signing(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        archive = self.root / "WordPerchReleases/fixture-201"
        with patch.object(Path, "home", return_value=self.root), patch("subprocess.run", side_effect=AssertionError):
            (archive / "src").mkdir(parents=True)
            (archive / "src/partial").write_text("incomplete")
            with self.assertRaisesRegex(RuntimeError, "Incomplete archive"):
                helper["main"]("install", "fixture", 201, "0.1.0", {})
            with self.assertRaises(SystemExit) as retry:
                helper["main"]("check", "fixture", 201, "0.1.0", {})
            self.assertEqual(42, retry.exception.code)
            self.assertFalse(archive.exists())
            partial, = archive.parent.glob("fixture-201.interrupted-*/src/partial")
            self.assertEqual("incomplete", partial.read_text())
            archive.mkdir()
            (archive / "archive.log").write_text("unresolved signing state")
            with self.assertRaisesRegex(RuntimeError, "Incomplete archive"):
                helper["main"]("check", "fixture", 201, "0.1.0", {})
            self.assertTrue((archive / "archive.log").exists())
            linked = archive.with_name("fixture-202")
            linked.symlink_to(archive)
            with self.assertRaisesRegex(RuntimeError, "archive link"):
                helper["main"]("check", "fixture", 202, "0.1.0", {})

    def test_an_archive_whose_signing_ran_out_is_signed_again_and_never_installed(self):
        import plistlib
        from datetime import datetime
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        archive = self.root / "WordPerchReleases/fixture-201"
        app = archive / "WordPerch.xcarchive/Products/Applications/WordPerch.app"
        app.mkdir(parents=True)
        (archive / "build.exit").write_text("0")
        (app / "WordPerch").write_bytes(b"synthetic")
        (app / "Info.plist").write_bytes(plistlib.dumps(dict(
            CFBundleIdentifier="com.wordperch.app", CFBundleVersion="201", CFBundleShortVersionString="0.1.0",
            CFBundleSupportedPlatforms=["iPhoneOS"], CFBundleExecutable="WordPerch")))
        profile = dict(TeamIdentifier=["TEAM"], ProvisionedDevices=["phone"])
        def answer(command, **_):
            return plistlib.dumps(profile if command[0] == "security" else {
                "com.apple.developer.team-identifier": "TEAM", "application-identifier": "TEAM.com.wordperch.app"})
        config = dict(team="TEAM", udid="phone")
        with patch.object(Path, "home", return_value=self.root), patch("subprocess.check_output", side_effect=answer), \
                patch("subprocess.run", return_value=subprocess.CompletedProcess([], 0)), \
                patch.dict(helper["main"].__globals__, install=lambda *_: self.fail("installed")):
            profile["ExpirationDate"] = datetime(2999, 1, 1)
            helper["main"]("check", "fixture", 201, "0.1.0", config)
            profile["ExpirationDate"] = datetime(2020, 1, 1)
            with self.assertRaisesRegex(RuntimeError, "Expired iPhone provisioning profile"):
                helper["main"]("install", "fixture", 201, "0.1.0", config)
            self.assertTrue(archive.exists())
            with self.assertRaises(SystemExit) as again:
                helper["main"]("check", "fixture", 201, "0.1.0", config)
        self.assertEqual(42, again.exception.code)
        self.assertFalse(archive.exists())
        self.assertEqual(1, len(list(archive.parent.glob("fixture-201.expired-*/build.exit"))))

    def test_running_signing_job_is_rejoined_and_failed_build_is_preserved(self):
        import plistlib
        from subprocess import CompletedProcess
        from unittest.mock import Mock
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        src = self.root / "WordPerchReleases" / "fixture-201"
        src.mkdir(parents=True)
        (src / "build.plist").write_bytes(plistlib.dumps({"Label": "com.wordperch.localarchive.201.123"}))
        result = src / "build.exit"
        checked = Mock()
        with patch.object(Path, "home", return_value=self.root), \
                patch("subprocess.run", return_value=CompletedProcess([], 0, stdout=b"state = running")), \
                patch("time.sleep", side_effect=lambda _: result.write_text("0")), \
                patch.dict(helper["main"].__globals__, verify_app=checked):
            helper["main"]("check", "fixture", 201, "0.1.0", {})
            checked.assert_called_once()
            result.write_text("1")
            with self.assertRaises(SystemExit) as stop:
                helper["main"]("check", "fixture", 201, "0.1.0", {})
            self.assertEqual(42, stop.exception.code)
            self.assertEqual("1", next(src.parent.glob("fixture-201.failed-*/build.exit")).read_text())

    def test_ready_rejects_stale_browser_assets_even_when_health_is_green(self):
        from io import BytesIO
        from unittest.mock import Mock
        def reply(url, **kwargs):
            response = BytesIO(b"stale browser" if url.endswith("/reader/") else b"ready")
            response.status = 200
            return response
        opener = Mock(open=reply)
        with patch.dict(self.h["ready"].__globals__, build_opener=lambda *_: opener):
            with self.assertRaisesRegex(RuntimeError, "Served bytes differ"):
                self.h["ready"]()

    def flutter_candidate(self, *, mixed=False, name="flutter", extra=(), before_typing=False):
        web = self.root / name
        web.mkdir()
        tool = runpy.run_path(str(ROOT / "apps/flutter/tool/offline_shell.py"))
        fixtures = {"sw.js", "typing.js", "assets/fonts/inter.ttf", "canvaskit/chromium/canvaskit.wasm"}
        for name in tool["REQUIRED"] | fixtures | set(extra):
            source = ROOT / "apps/flutter/web_reader" / name
            if name.startswith("brand/") or name == "manifest.webmanifest":
                source = ROOT / "design/brand/web" / name
            path = web / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(source.read_bytes() if source.is_file() else name.encode())
        if before_typing:
            index = web / "index.html"
            index.write_text(index.read_text().replace('  <script src="typing.js"></script>\n', ""))
            (web / "typing.js").unlink()
        if mixed:
            with (web / "index.html").open("ab") as html:
                html.write(b'<meta name="wordperch-flutter-voice-lab" content="1">')
        tool["seal"](web)
        return web

    def test_offline_shell_pins_and_compresses_deferred_flutter_chunks(self):
        import gzip
        chunks = ("main.dart_module1.wasm", "module2.wasm", "main.dart.js_1.part.js")
        ignored = ("main.dart_moduleX.wasm", "book.wasm")
        web = self.flutter_candidate(extra=(
            *chunks, *ignored, "main.dart.wasm", "main.dart.mjs",
            "canvaskit/skwasm.wasm", "canvaskit/skwasm.js",
            "canvaskit/skwasm_heavy.wasm", "canvaskit/skwasm_heavy.js",
        ))
        verify = runpy.run_path(str(ROOT / "apps/flutter/tool/offline_shell.py"))["verify"]
        paths = verify(web)
        for name in chunks:
            self.assertIn(name, paths)
            self.assertEqual(gzip.decompress((web / (name + ".gz")).read_bytes()), (web / name).read_bytes())
        for name in ignored:
            self.assertNotIn(name, paths)
        (web / chunks[0]).write_bytes(b"stale")
        with self.assertRaisesRegex(ValueError, "do not match"):
            verify(web)

    def test_a_reader_from_before_the_typing_script_can_still_be_stepped_back_to(self):
        verify = runpy.run_path(str(ROOT / "apps/flutter/tool/offline_shell.py"))["verify"]
        self.assertNotIn("typing.js", verify(self.flutter_candidate(name="before", before_typing=True)))
        web = self.flutter_candidate()
        self.assertIn("typing.js", verify(web))
        (web / "typing.js").unlink()
        with self.assertRaisesRegex(ValueError, "missing Flutter reader asset: typing.js"):
            verify(web)

    def test_cannot_seal_a_reader_with_the_lab_marker(self):
        with self.assertRaisesRegex(ValueError, "Unexpected Flutter reader host"):
            self.flutter_candidate(mixed=True)

    def test_flutter_patch_preserves_legacy_rollback_and_nested_assets(self):
        web = self.flutter_candidate()
        original = self.h["release"](200)
        revision = "c" * 40
        staged = self.h["stage_web"](200, revision, web)
        self.assertEqual(original, (self.root / "current").resolve())
        self.h["select"](staged)
        selected = self.h["browser_files"]()
        self.assertEqual(selected["reader/"].read_bytes(), (web / "index.html").read_bytes())
        for name in ["main.dart.js", "sw.js", "canvaskit/chromium/canvaskit.wasm", "assets/fonts/inter.ttf"]:
            self.assertEqual(selected["reader/" + name].read_bytes(), (web / name).read_bytes())
        self.assertNotIn("reader/wordperch.js", selected)
        self.assertFalse(any(name.endswith(".gz") for name in selected))
        snapshot = self.h["backup"]("manual")
        self.assertEqual(staged, self.h["snapshot_release"](json.loads((snapshot / "manifest.json").read_text())))
        self.h["select"](original)
        self.assertIn("reader/wordperch.js", self.h["browser_files"]())
        self.assertNotIn("reader/main.dart.js", self.h["browser_files"]())

    def test_rejects_mixed_incomplete_or_preview_flutter_packages_before_selection(self):
        web = self.flutter_candidate()
        worker = (web / "sw.js").read_bytes()
        corruptions = [
            ("wordperch.js", b"mixed"),
            ("index.html", b"<html>playground</html>"),
            ("manifest.webmanifest", None),
            ("brand/app-512.png", b"stale"),
            ("brand/apple-touch-icon.png", None),
            ("main.dart.js", b"wpSelect"),
            ("main.dart.js", b"wpReview"),
            ("flutter_bootstrap.js", b"wpVoice"),
            ("canvaskit/canvaskit.wasm", None),
            ("canvaskit/chromium/canvaskit.wasm", b"stale"),
            ("assets/fonts/inter.ttf.gz", None),
            ("assets/fonts/inter.ttf.gz", b"corrupt"),
            ("sw.js", worker.replace(b'"alerts.js"', b'"../outside"')),
            ("sw.js", worker.replace(b"sha256-", b"stale-")),
            ("sw.js", None),
        ]
        for name, data in corruptions:
            path = web / name
            previous = path.read_bytes() if path.is_file() else None
            with self.subTest(name=name, data=str(data)[:24]):
                if data is None:
                    path.unlink()
                else:
                    path.write_bytes(data)
                with self.assertRaisesRegex(RuntimeError, "Invalid Flutter distribution|Compressed reader"):
                    self.h["stage"](202, "test", self.root / "server", web, self.root / "app.apk")
                self.assertFalse((self.root / "releases/202").exists())
                self.assertEqual(self.h["active_build"](), 200)
                if previous is None:
                    path.unlink()
                else:
                    path.write_bytes(previous)
        self.h["stage"](202, "test", self.root / "server", web, self.root / "app.apk")

    def test_stage_checks_compressed_reader_content_before_selecting_a_build(self):
        import gzip
        web = self.root / "web"
        for name in ("wordperch.js", "reader.wasm", "sw.js"):
            asset = web / name
            if not asset.exists():
                asset.write_bytes(b"worker")
            compressed = web / (name + ".gz")
            good = gzip.compress(asset.read_bytes())
            for data in (gzip.compress(b"stale"), good[:-1], b"flat file", gzip.compress(b"x" * 65536)):
                with self.subTest(asset=name), self.assertRaisesRegex(RuntimeError, "Compressed reader"):
                    compressed.write_bytes(data)
                    self.h["stage"](202, "fixture", self.root / "server", web, self.root / "app.apk")
                self.assertFalse((self.root / "releases/202").exists())
            compressed.write_bytes(good)
        self.h["stage"](202, "fixture", self.root / "server", web, self.root / "app.apk")
        self.assertEqual(200, self.h["active_build"]())

    def test_private_https_verifies_compressed_delivery_as_well_as_uncompressed_files(self):
        import gzip
        from io import BytesIO
        check = self.h["verify_private_reader"]
        config = self.root / "server.env"
        config.write_text("WORDPERCH_PUBLIC_ORIGIN=https://reader.example.ts.net")
        config.chmod(0o600)
        web = self.root / "current/web"
        (web / "reader.wasm.gz").write_bytes(gzip.compress(b"wasm"))
        def reply():
            _, path = connection.request.call_args.args
            headers = connection.request.call_args.kwargs["headers"]
            if "Accept-Encoding" in headers:
                self.assertEqual("/reader/reader.wasm", path)
                self.assertEqual({"Accept-Encoding": "gzip", "Cache-Control": "no-cache"}, headers)
                response = BytesIO(payload)
                response.headers = {"Content-Encoding": encoding}
            else:
                response = BytesIO((web / (path.removeprefix("/reader/") or "index.html")).read_bytes())
                response.headers = {}
            response.status = 200
            return response
        for encoding, payload, valid in (
            ("gzip", gzip.compress(b"wasm"), True), ("identity", b"wasm", True),
            ("gzip", gzip.compress(b"old"), False), ("gzip", gzip.compress(b"wasm")[:-3], False),
            ("identity", b"stale", False), ("br", b"wasm", False),
        ):
            connection = Mock()
            connection.getresponse.side_effect = reply
            with self.subTest(encoding=encoding, size=len(payload)), patch.dict(
                    check.__globals__, HTTPSConnection=Mock(return_value=connection)):
                if valid:
                    check()
                else:
                    with self.assertRaisesRegex(RuntimeError, "Compressed reader|different bytes|encoding"):
                        check()
                self.assertEqual(4, connection.request.call_count)
                connection.close.assert_called_once()

    def test_private_https_checks_the_same_reader_files_without_sending_account_data(self):
        from io import BytesIO
        check = self.h["verify_private_reader"]
        config = self.root / "server.env"
        config.write_text("export WORDPERCH_PUBLIC_ORIGIN='https://reader.example.ts.net:8443/'\n"
                          "SECRET=private-value\n")
        config.chmod(0o600)
        connection = Mock()
        paths = []
        def request(method, path, **kwargs):
            self.assertEqual("GET", method)
            self.assertEqual({"headers": {"Cache-Control": "no-cache"}}, kwargs)
            paths.append(path)
        def response():
            path = paths[-1].removeprefix("/reader/") or "index.html"
            reply = BytesIO((self.root / "current/web" / path).read_bytes())
            reply.headers = {}
            reply.status = 200
            return reply
        connection.request.side_effect = request
        connection.getresponse.side_effect = response
        dial = Mock(return_value=connection)
        with patch.dict(check.__globals__, HTTPSConnection=dial), patch("builtins.print") as output:
            check()
            dial.assert_called_once_with("reader.example.ts.net", 8443, timeout=8)
            self.assertEqual(["/reader/", "/reader/wordperch.js", "/reader/reader.wasm"], paths)
            self.assertNotIn("ts.net", str(output.call_args_list))
            self.assertNotIn("private-value", str(output.call_args_list))
            connection.close.assert_called_once()

    def test_private_https_rejects_redirects_stale_content_and_connection_failures(self):
        from io import BytesIO
        check = self.h["verify_private_reader"]
        config = self.root / "server.env"
        config.write_text("WORDPERCH_PUBLIC_ORIGIN=https://reader.example.ts.net")
        config.chmod(0o600)
        for status, reason in [(302, "returned 302"), (200, "different bytes"), (None, "check failed")]:
            with self.subTest(status=status):
                connection = Mock()
                reply = BytesIO(b"stale")
                reply.headers = {}
                reply.status = status
                connection.getresponse.return_value = reply
                if not status:
                    connection.getresponse.side_effect = OSError("reader.example.ts.net")
                with patch.dict(check.__globals__, HTTPSConnection=Mock(return_value=connection)):
                    with self.assertRaisesRegex(RuntimeError, reason) as error:
                        check()
                self.assertNotIn("ts.net", str(error.exception))
                self.assertEqual(1, connection.request.call_count)
                connection.close.assert_called_once()

    def test_private_https_never_evaluates_a_shell_command_or_follows_an_arbitrary_host(self):
        check = self.h["verify_private_reader"]
        config = self.root / "server.env"
        dial = Mock()
        with patch.dict(check.__globals__, HTTPSConnection=dial):
            check()
            config.write_text("WORDPERCH_PUBLIC_ORIGIN=https://example.org")
            config.chmod(0o600)
            check()
            for url in ("http://reader.example.ts.net", "https://reader.example.ts.net@elsewhere.test",
                        "https://reader.example.ts.net:99999", "https://$(hostname).example.ts.net"):
                config.write_text("WORDPERCH_PUBLIC_ORIGIN=" + url)
                with self.assertRaisesRegex(RuntimeError, "literal Tailscale"):
                    check()
            dial.assert_not_called()

    def test_failed_https_delivery_blocks_phone_install_and_final_success(self):
        self.h["select"](self.h["release"](201))
        phone = Mock()
        failed = Mock(side_effect=RuntimeError("HTTPS failed"))
        with patch.dict(self.h["update"].__globals__, output=lambda *a: "" if a[1] == "status" else "fixture",
                        run=Mock(), iphone_config=Mock(), iphone=phone, ready=Mock(), verify_private_reader=failed):
            self.h["update"](dry_run=True)
            failed.assert_not_called()
            with self.assertRaisesRegex(RuntimeError, "HTTPS failed"):
                self.h["update"]()
            with self.assertRaisesRegex(RuntimeError, "HTTPS failed"):
                self.h["status"](True)
            phone.assert_not_called()

    def test_maintenance_changes_skip_a_deployment_but_runtime_deletions_count(self):
        fn = self.h["maintenance_only"]
        files = ["docs/notes.md", "tools/release/household", "tools/release/ios-device.py",
                 "tests/integration/intelligence_demo.py", "tests/integration/study_home.py",
                 "apps/ios/WordPerchUITests/ReaderFlowTests.swift"]
        with patch.dict(fn.__globals__, output=lambda *_: "\n".join(files)):
            self.assertTrue(fn("a" * 40, "b" * 40))
            files.append("ui/screens/src/commonMain/Old.kt")
            self.assertFalse(fn("a" * 40, "b" * 40))

    def test_phone_status_reads_only_the_paired_installation_without_an_archive(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        config = {"udid": "selected"}
        phone = dict(hardwareProperties=dict(deviceType="iPhone", udid="selected"),
                     connectionProperties=dict(pairingState="paired"), identifier="chosen")
        apps = [dict(bundleVersion="201", version="0.1.0", bundleIdentifier="com.wordperch.app")]

        def device(*args):
            if args == ("list", "devices"):
                return dict(devices=[phone])
            self.assertEqual(args, ("device", "info", "apps", "--device", "chosen", "--bundle-id", "com.wordperch.app"))
            return dict(apps=apps)

        with patch.dict(helper["main"].__globals__, device=device), patch.object(Path, "home", side_effect=AssertionError):
            helper["main"]("status", "fixture", 201, "0.1.0", config)
            helper["main"]("current", "fixture", 201, "0.1.0", config)
            with self.assertRaises(SystemExit) as behind:
                helper["main"]("current", "fixture", 202, "0.1.0", config)
            self.assertEqual(42, behind.exception.code)
            with self.assertRaisesRegex(RuntimeError, "downgrade"):
                helper["main"]("current", "fixture", 200, "0.1.0", config)
            with self.assertRaisesRegex(RuntimeError, "does not match"):
                helper["main"]("current", "fixture", 201, "0.2.0", config)
            for number, version in [(200, "0.1.0"), (202, "0.1.0"), (201, "0.2.0")]:
                with self.assertRaisesRegex(RuntimeError, "No changes made"):
                    helper["main"]("status", "fixture", number, version, config)
            apps.clear()
            with self.assertRaisesRegex(RuntimeError, "not found"):
                helper["main"]("status", "fixture", 201, "0.1.0", config)

    def test_only_a_failed_unlocked_app_lookup_retries_once(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        attempts = []

        def reconnect(command, **kwargs):
            path = Path(command[command.index("--json-output") + 1])
            attempts.append(path)
            if len(attempts) == 1:
                path.write_text('{"result":{"apps":[]}}')
                return subprocess.CompletedProcess(command, 1, b"", b"lost connection")
            self.assertNotEqual(path, attempts[0])
            app = dict(bundleIdentifier="com.wordperch.app", bundleVersion="207", version="0.1.0")
            path.write_text(json.dumps(dict(result=dict(apps=[app]))))
            return subprocess.CompletedProcess(command, 0)

        with patch("subprocess.run", side_effect=reconnect) as run, patch("time.sleep") as sleep:
            self.assertEqual((207, "0.1.0"), helper["current"]("paired"))
            self.assertEqual(2, run.call_count)
            sleep.assert_called_once_with(2)
        for action, error, count in [(("info", "apps"), b"unreachable", 2),
                                     (("info", "apps"), b"Device locked", 1),
                                     (("install", "app"), b"lost connection", 1)]:
            with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 1, b"", error)) as run, \
                 patch("time.sleep") as sleep, self.assertRaises(RuntimeError):
                helper["device"]("device", *action, "--device", "paired")
            self.assertEqual(count, run.call_count)
            self.assertEqual(count - 1, sleep.call_count)

    def test_remote_phone_errors_show_recovery_without_private_commands(self):
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        remote = helper["remote_main"]
        for detail, reason in [(b"Device locked", "Unlock"), (b"Connection blocked", "pairing")]:
            with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 1, b"private", detail)), \
                 self.assertRaises(SystemExit) as failure:
                remote("status", "fixture", 201, "0.1.0", {"udid": "private"})
            self.assertIn(reason, str(failure.exception))
            self.assertNotIn("private", str(failure.exception))
        for error, reason in [(subprocess.TimeoutExpired("private", 5), "timed out"),
                              (subprocess.CalledProcessError(1, ["private"]), "Xcode"),
                              (RuntimeError("private"), "Xcode"), (SystemExit(42), "42")]:
            with patch.dict(remote.__globals__, main=Mock(side_effect=error)), self.assertRaises(SystemExit) as failure:
                remote()
            self.assertIn(reason, str(failure.exception))
            self.assertNotIn("private", str(failure.exception))

    def test_phone_status_never_falls_back_to_signing_or_installing(self):
        sha = "a" * 40
        self.h["stage"](202, sha, self.root / "server", self.root / "web", self.root / "app.apk")
        config = dict(mac="tester@mac", team="X" * 10, udid="a" * 24)
        with patch.dict(self.h["iphone"].__globals__, run=lambda *a, **kw: self.fail("unexpected build"),
                        output=lambda *_: "0.1.0", iphone_config=lambda: config), patch("subprocess.run") as remote:
            remote.return_value.returncode = 42
            with self.assertRaisesRegex(RuntimeError, "verify"):
                self.h["iphone"](202, status_only=True)
            remote.assert_called_once()
            self.assertIn("remote_main('status',", remote.call_args.kwargs["input"])
            self.assertNotIn(config["udid"], str(remote.call_args.args))
            self.assertEqual(remote.call_args.kwargs["timeout"], 60)
            remote.side_effect = subprocess.TimeoutExpired("ssh", 60)
            with self.assertRaisesRegex(RuntimeError, "timed out"):
                self.h["iphone"](202, status_only=True)
            with self.assertRaisesRegex(RuntimeError, "cannot install"):
                self.h["iphone"](202, status_only=True, install=True)

    def test_phone_only_retry_without_an_archive_skips_signing_when_already_current(self):
        sha = "a" * 40
        self.h["stage"](202, sha, self.root / "server", self.root / "web", self.root / "app.apk")
        self.h["select"](self.h["release"](202))
        with patch.dict(self.h["iphone"].__globals__, run=lambda *a, **kw: self.fail("unexpected build"),
                        output=lambda *_: "0.1.0", iphone_config=lambda: dict(mac="tester@mac")), \
                patch("subprocess.run", side_effect=[subprocess.CompletedProcess([], code)
                                                     for code in (42, 0, 1)]) as remote:
            self.h["iphone"](202, install=True)
            self.assertIn("remote_main('check',", remote.call_args_list[0].kwargs["input"])
            self.assertIn("remote_main('current',", remote.call_args_list[1].kwargs["input"])

    def test_phone_only_retry_archives_the_active_commit_after_checkout_changes(self):
        from subprocess import CompletedProcess
        sha = "a" * 40
        self.h["stage"](202, sha, self.root / "server", self.root / "web", self.root / "app.apk")
        self.h["select"](self.h["release"](202))
        config = dict(mac="tester@mac", team="X" * 10, udid="a" * 24)
        built = []
        def capture(*args, **opts):
            built.append(opts["env"]["WORDPERCH_ARCHIVE_COMMIT"])
        with patch.dict(self.h["iphone"].__globals__, run=capture, output=lambda *_: "0.1.0",
                        iphone_config=lambda: config), patch("subprocess.run", side_effect=[
                            CompletedProcess([], code) for code in (42, 42, 0, 0, 1)]):
            self.h["iphone"](202, install=True)
        self.assertEqual([sha], built)

    def test_the_day_the_phones_signing_runs_out_is_remembered_and_said_two_weeks_before(self):
        from datetime import datetime, timedelta, timezone
        sha = "a" * 40
        self.h["stage"](202, sha, self.root / "server", self.root / "web", self.root / "app.apk")
        self.h["select"](self.h["release"](202))
        now = datetime.now(timezone.utc)
        config = dict(mac="tester@mac", team="X" * 10, udid="a" * 24)

        def asked(until, code=0):
            def mac(*_, **opts):
                signing = "remote_main('signing'," in opts["input"]
                return subprocess.CompletedProcess([], code if signing else 0, until + "\n" if signing else None)
            with patch.dict(self.h["iphone"].__globals__, output=lambda *_: "0.1.0", iphone_config=lambda: config), \
                    patch("subprocess.run", side_effect=mac), patch("builtins.print") as said:
                self.h["iphone"](202, status_only=True)
            return " ".join(str(call.args[0]) for call in said.call_args_list)

        kept = self.root / "iphone-signing.json"
        self.assertIsNone(self.h["signing_notice"]())
        self.assertEqual("", asked("", 1))
        self.assertEqual("", asked("not a day"))
        self.assertFalse(kept.exists())
        self.assertEqual("", asked((now + timedelta(days=200)).isoformat()))
        self.assertEqual(202, json.loads(kept.read_text())["build"])
        self.assertEqual(0, kept.stat().st_mode & 0o077)
        self.assertIn("runs out in 9 days, on ", asked((now + timedelta(days=9, hours=1)).isoformat()))
        self.assertIn("runs out in 9 days", asked("", 1), "a Mac that can't tell changes nothing")

        until = datetime(2027, 3, 20, 12, tzinfo=timezone.utc)
        asked(until.isoformat())
        for before, words in [(timedelta(days=14, hours=1), None), (timedelta(days=14), "in 14 days, on 20 March 2027"),
                              (timedelta(days=1, hours=5), "in 1 day,"), (timedelta(hours=5), "runs out today"),
                              (-timedelta(days=2), "ran out on 20 March 2027, so the app no longer opens")]:
            notice = self.h["signing_notice"](until - before)
            self.assertIn(words, notice) if words else self.assertIsNone(notice)
        kept.write_text("{}")
        self.assertIsNone(self.h["signing_notice"]())

    def test_status_and_dry_run_say_when_the_signing_runs_out_without_the_mac(self):
        from datetime import datetime, timedelta, timezone
        until = datetime.now(timezone.utc) + timedelta(days=5, hours=1)
        (self.root / "iphone-signing.json").write_text(json.dumps({"build": 200, "until": until.isoformat()}))
        contacted = Mock(side_effect=AssertionError("The Mac was contacted"))
        same = dict(run=lambda *_: None, output=lambda *args: "" if args[1] == "status" else "new", iphone=contacted,
                    iphone_config=lambda: {}, ready=lambda: None, verify_private_reader=lambda: None)
        with patch.dict(self.h["update"].__globals__, same):
            for server_only in (False, True):
                plan = []
                self.h["update"](server_only, plan.append, dry_run=True)
                self.assertEqual(not server_only, any("signing runs out in 5 days" in line for line in plan), plan)
            with patch("builtins.print") as said:
                self.h["status"](False)
        self.assertTrue(any("signing runs out in 5 days" in str(call.args[0]) for call in said.call_args_list))

    def test_the_mac_tells_only_the_day_an_archives_signing_runs_out(self):
        import contextlib
        import io
        import plistlib
        from datetime import datetime
        helper = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
        said = io.StringIO()
        profile = plistlib.dumps(dict(ExpirationDate=datetime(2027, 3, 20, 12), TeamIdentifier=["PRIVATE"]))
        with patch.object(Path, "home", return_value=self.root), contextlib.redirect_stdout(said), \
                patch("subprocess.check_output", return_value=profile), \
                patch("subprocess.run", side_effect=AssertionError("The phone was contacted")):
            helper["main"]("signing", "fixture", 201, "0.1.0", {})
            self.assertEqual("", said.getvalue())
            (self.root / "WordPerchReleases/fixture-201/WordPerch.xcarchive/Products/Applications/WordPerch.app").mkdir(
                parents=True)
            helper["main"]("signing", "fixture", 201, "0.1.0", {})
        self.assertEqual("2027-03-20T12:00:00+00:00\n", said.getvalue())


if __name__ == "__main__":
    unittest.main()
