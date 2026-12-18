"""Start a disposable WordPerch server with the fixture library, for tools that drive it from outside.

    python3 tests/integration/serve.py --out server.json [--server rust|kotlin]
    python3 tests/integration/serve.py --out pair.json --pair kotlin,rust
    python3 tests/integration/serve.py --out pair.json --pair kotlin,kotlin --oidc

It prepares the same synthetic install as tests/integration/flutter_contract.py: the Kavita stand-in, a claimed
installation, an owner, a reader with one prepared book and confirmed reading. It then writes a descriptor and
keeps the server running until it receives SIGTERM or SIGINT, or its standard input closes.

The server is `rust` unless --server, --pair or WORDPERCH_TEST_SERVER says otherwise (#270, M10 slice S7). The install
is prepared on the Rust server, with its own `admin` commands and migrations, unless every server asked for is
`kotlin`; then it is prepared on the Kotlin server alone, which stays possible until slice S9 archives it.

With --pair, the prepared state is copied (SQLite's backup API, plus the key, assets and plugins) and a second
server is started on the copy, so both begin from identical data with the same sessions. The descriptor lists
both. This is how crates/wordperch-conformance compares the Kotlin and Rust servers (#262).

Each server's own CLI (`admin recover`, run against its own copy before it starts) issues it a recovery code, so a
scenario can recover the owner on each. The prepared state also holds an invitation for the Kavita account `lapsed`
that expired an hour earlier, two libraries beside the first, books for the owner's works view (see
owner_libraries) and jobs for Admin → Jobs (seeded_jobs). With --reader-admission closed the servers run without
WORDPERCH_ALLOW_READER_ADMISSION, so a new Kavita account needs an invitation; the install is prepared the same way.
Apart from their ports, state folders and recovery codes, the servers of a pair are identical.

Beside them runs a second set, one server of each kind again, on a fresh install: claimed by an owner, with no
library yet and no WORDPERCH_KAVITA_URL, so the owner can connect the stand-in and replace its source. The Kavita
stand-in knows administrators' keys for that (intelligence_demo.KAVITA_ADMINS).

The descriptor (JSON):
    {"servers": [{"name", "kind", "origin", "database", "pid", "startup_ms", "recovery_code", "exports"}...],
     "owner_cookie", "reader_cookie", "book", "kavita",
     "kavita_accounts": {"reader": {"key", "username", "password"}, "other": {...}},
     "reader_admission": "open" | "closed", "expired_invitation",
     "fresh": {"servers": [...], "owner_cookie"},
     "plugin_fixtures": {"greeter-v1": {"jar", "wasm"}, ...}}
`plugin_fixtures` names each plugin fixture's builds that exist (#269), null where one doesn't: the JAR Kotlin loads
(plugins/testing/<name>, built by Gradle's `:plugins:testing:<name>:jar`) and its WebAssembly twin the front door loads
(plugins/fixtures/<name>, committed). A scenario installs the one its server runs: each server's `plugins` is `wasm`
when the front door runs plugins (unless `WORDPERCH_RUST_PLUGINS=off`), else `jar`.
startup_ms runs from starting the process to its first ready health check. `reader` is the prepared reader's Kavita
account; `other` is a second account that is not a reader yet; `third` is a reader whose first catalogue sync is
held back (live_reader), so their library is always listed live. Kavita's login trades any one's username and
password for its key.
Cookies are `name=value` pairs. Everything is disposable and synthetic; no real account is involved.

With --oidc, one OpenID Connect stand-in (tests/integration/oidc_provider.py) serves every server, and each server
is pointed at it as an owner does in Admin (PUT /api/v2/admin/sign-in). The descriptor then also has
    "oidc": {"issuer", "client_id", "client_secret", "name", "admin_group", "control"}
where `control` is the stand-in's URL for choosing the next user and minting logout tokens.

Every server posts what it sends on its own (push messages, the relay's wake-ups, automations) to the stand-ins of
tests/integration/receivers.py, and runs its push round every two seconds. The descriptor's
    "receivers": {"control", "outside", "local", "relay_secret", "openrouter"}
says where they listen. `openrouter` is tests/integration/router.py's stand-in for OpenRouter's API, which every server
reaches through WORDPERCH_OPENROUTER_BASE and WORDPERCH_OPENROUTER_MODELS_URL, so nothing reaches openrouter.ai. The prepared install already has its VAPID key, so both servers of a pair push with one key.
"""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
import json
import secrets
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_contract import reading_server  # noqa: E402
from intelligence_demo import KAVITA_ACCOUNTS, stop  # noqa: E402
from kavita_contract import WordPerch  # noqa: E402
from oidc_provider import TestProvider  # noqa: E402
from receivers import Receivers  # noqa: E402
from servers import rust_server, server_kind  # noqa: E402

KINDS = ("rust", "kotlin")


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def own_temp(env):
    """Points the server's JVMs at a temporary folder inside its disposable install, removed with it: the SQLite driver
    unpacks its native library on every start and never removes it from a shared /tmp."""
    folder = Path(env["WORDPERCH_STATE_DIR"]).parent / "java-tmp"
    folder.mkdir(parents=True, exist_ok=True)
    return dict(env, JAVA_OPTS=f"{env.get('JAVA_OPTS', '')} -Djava.io.tmpdir={folder}".strip())


def server_for(kind, kotlin, env):
    """The executable and environment that run a server of [kind] on a prepared state copy. [kotlin] is the packaged
    Kotlin server: run alone, or as the Rust server's child until slice S8."""
    env = own_temp(env)
    if kind == "kotlin":
        env.pop("WORDPERCH_KOTLIN_SERVER", None)
        return kotlin, env
    rust = rust_server()
    env["WORDPERCH_KOTLIN_SERVER"] = str(kotlin)
    # `off` gives every route back to Kotlin, for checking that the front door alone changes nothing.
    if routes := os.environ.get("WORDPERCH_RUST_ROUTES"):
        env["WORDPERCH_RUST_ROUTES"] = routes
    # `off` gives Intelligence back to Kotlin (#268); unset, the front door runs it, as it does by default since S9.
    if intelligence := os.environ.get("WORDPERCH_RUST_INTELLIGENCE"):
        env["WORDPERCH_RUST_INTELLIGENCE"] = intelligence
    # `off` gives plugins, their routes and hooks, and the JARs back to Kotlin (#269); unset, the front door runs the
    # WebAssembly plugins, as it does by default since the cut-over (M9 slice 10).
    if plugins := os.environ.get("WORDPERCH_RUST_PLUGINS"):
        env["WORDPERCH_RUST_PLUGINS"] = plugins
    return rust, env


def plugin_build(kind):
    """Which plugin package a server of [kind] installs: `wasm` where the front door runs plugins, else `jar`."""
    runs = os.environ.get("WORDPERCH_RUST_PLUGINS") != "off" and os.environ.get("WORDPERCH_RUST_ROUTES") != "off"
    return "wasm" if kind == "rust" and runs else "jar"


def ready(wp, process, seconds=120):
    """Waits for the first answer, checking every 20 ms so the start-up time is measured closely."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError("serve: the server exited while starting")
        try:
            wp.request("setup/status")
            return
        except OSError:
            time.sleep(.02)
    raise TimeoutError("serve: the server did not start")


def copy_state(source: Path, target: Path):
    """An identical copy of a running install's state: a consistent database snapshot and its files."""
    (target / "db").mkdir(parents=True)
    with sqlite3.connect(source / "db/wordperch.sqlite3") as live, \
            sqlite3.connect(target / "db/wordperch.sqlite3") as copy:
        live.backup(copy)
    for name in ("assets", "plugins"):
        if (source / name).is_dir():
            shutil.copytree(source / name, target / name, symlinks=True)
    shutil.copy2(source / "key", target / "key")


def expired_invitation(state: Path):
    """Adds an invitation for the Kavita account `lapsed` that expired an hour ago, and returns its code."""
    code = secrets.token_urlsafe(32)
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (connection,) = db.execute("SELECT connection_id FROM library_active_source").fetchone()
        db.execute("INSERT INTO reader_invitation VALUES(?,?,?,?)",
                   (sha256(code.encode()).digest(), connection, "lapsed", int(time.time()) - 3600))
    return code


def owner_libraries(state: Path, book: str):
    """Adds two libraries beside the first, for the owner's library routes: `Shelf`, and `Attic`, turned off, whose
    readers link their own accounts, the prepared reader among them. Neither is served, as no kind of library beside
    the first is built in, so neither has a catalog.

    For the owner's works view it adds books to the first library, in a Kavita library of their own no reader sees and
    no sync touches: a copy that joined the prepared book by itself, a book whose title only looks like it, and two
    books that share an ISBN."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (home,) = db.execute("SELECT connection_id FROM library_active_source").fetchone()
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        for position, (key, name, enabled, accounts) in enumerate((("shelf", "Shelf", 1, 0), ("attic", "Attic", 0, 1)), 1):
            db.execute("INSERT INTO library_connection(id, generation, base_url) VALUES(?, NULL, ?)",
                       (f"member-{key}", f"https://{key}.example"))
            db.execute("INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link,"
                       " added_at, reader_accounts) VALUES(?, ?, ?, 'opds', ?, ?, x'00', ?, ?)",
                       (f"member-{key}", key, name, position, enabled, now, accounts))
        db.execute("INSERT INTO library_member_account VALUES(?, 'member-attic', 'a-7', 'Attic reader', ?)", (reader, now))
        books = (("11", book, "identifier", "The Lantern", None, ()),
                 ("12", None, "origin", "The Lantern (EPUB)", None, ()),
                 ("13", None, "origin", "Moth Songs", "0-306-40615-2", ("Ann Reed",)),
                 ("14", None, "origin", "Moth Songs", "978-0-306-40615-7", ("Reed, Ann",)))
        for number, work, link, title, isbn, writers in books:
            copy, series = f"5eed0000-0000-4000-8000-0000000000{number}", f"90{number}"
            if work is None:
                work = copy
                db.execute("INSERT INTO library_series(id) VALUES(?)", (work,))
            db.execute("INSERT INTO library_copy VALUES(?, ?, ?, ?, '1', ?, ?, NULL)",
                       (copy, work, home, series, link, now - int(number)))
            db.execute("INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at,"
                       " changed_at, seen) VALUES(?, ?, '90', ?, ?, '', '', ?)", (home, series, title, title, now))
            db.execute("INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id,"
                       " position, title, sort_title, isbn, added_at) VALUES(?, ?, '1', ?, ?, 0, ?, ?, ?, '')",
                       (home, series, copy, work, title, title, isbn))
            for position, writer in enumerate(writers):
                db.execute("INSERT INTO catalog_writer VALUES(?, ?, '1', ?, ?, ?)",
                           (home, series, f"p-{number}", writer, position))


def seeded_jobs(state: Path):
    """Adds jobs for Admin → Jobs (#267), titled `Seeded: …` so the other scenarios' waits pass them by: a failure of
    each kind, for the server or the prepared reader, two days old for one Kotlin registers no kind for, and three
    waiting jobs of that kind, which no server runs, to hold back, reorder and cancel."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        (position,) = db.execute("SELECT coalesce(max(position), 0) FROM server_job").fetchone()
        rows = (("seeded-backup", "backup", "server", None, "failed", "backup_write_failed", now - 3600),
                ("seeded-sync", "catalog_sync", "seeded/nobody", reader, "failed", "upstream_key_rejected", now - 3500),
                ("seeded-pages", "pdf_pages", "0" * 64 + "/1080", reader, "failed", "original_missing", now - 3400),
                ("seeded-other", "seeded", "stuck", None, "failed", "interrupted_repeatedly", now - 2 * 86400),
                ("seeded-first", "seeded", "first", None, "queued", None, None),
                ("seeded-second", "seeded", "second", reader, "paused", None, None),
                ("seeded-third", "seeded", "third", None, "paused", None, None))
        for offset, (job, kind, subject, principal, state_, failure, finished) in enumerate(rows, 1):
            db.execute("INSERT INTO server_job(id, kind, subject, principal_id, title, state, position, failure, attempts,"
                       " created_at, finished_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                       (job, kind, subject, principal, f"Seeded: {job[7:]}", state_, position + offset, failure,
                        1 if failure else 0, now - 7200 + offset, finished))


LIVE_SYNC = "5ef04000-0000-4000-8000-000000000001"


def live_reader(state: Path):
    """Holds back the first catalogue sync of the reader `third` (signed in while the install was prepared): a paused
    sync on their subject, titled `Seeded: …`, which no server runs and every request leaves as it is. Their
    catalogue is never ready, so their shelf, writers, series and searches come live from Kavita."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        reader, connection = db.execute("SELECT id, connection_id FROM library_reader WHERE name='third'").fetchone()
        (position,) = db.execute("SELECT coalesce(max(position), 0) FROM server_job").fetchone()
        db.execute("INSERT INTO server_job(id, kind, subject, principal_id, title, state, position, attempts, created_at)"
                   " VALUES(?, 'catalog_sync', ?, ?, 'Seeded: live listing', 'paused', ?, 0, ?)",
                   (LIVE_SYNC, f"{connection}/{reader}", reader, position + 1, now - 7000))


STUDY_JOB = "5eed1000-0000-4000-8000-0000000000{:02d}".format
STUDY_NOTE = "5eed2000-0000-4000-8000-0000000000{:02d}".format


def study_rows(state: Path):
    """Study work and reading-app passwords the prepared reader left, for the routes that read and change them: in the
    first section of the reader's book, a finished question kept as a note with a later reflection, another kept with
    one carried over from an older note, a finished question not kept, a queued one, and one whose run stopped (the
    start-up sweep fails it); one reading-app password with two downloads, and a revoked one. Every row outlives the
    run."""
    now, later = int(time.time()), int(time.time()) + 400 * 86400
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        edition, href = db.execute("SELECT edition_id, href FROM confirmed_reading_range WHERE principal_id=?"
                                   " LIMIT 1", (reader,)).fetchone()

        def prompt(n):
            return json.dumps({"question": f"Why does the lantern stay lit ({n})?", "quote": "The lamp burned.\nAll night.",
                               "href": href, "start": 0, "end": 4}, separators=(",", ":"))
        jobs = ((1, "succeeded", prompt(1), None, None), (2, "succeeded", prompt(2), None, None),
                (3, "succeeded", prompt(3), None, None), (4, "queued", None, None, None),
                (5, "running", None, None, now - 30))
        for n, state_, result, reason, lease in jobs:
            db.execute("INSERT INTO study_prompt_job(id, principal_id, owner_session, edition_id, href, profile, operation,"
                       " state, result, reason, expires_at, lease_until, fence, created_at) VALUES(?, ?, x'00', ?, ?,"
                       " 'ollama', ?, ?, ?, ?, ?, ?, ?, ?)",
                       (STUDY_JOB(n), reader, edition, href, f"op-{n}", state_, result, reason, later, lease,
                        "fence" if lease else None, now - 600 + n))
        for n, original in ((1, ""), (2, "Kept from the old notebook.")):
            db.execute("INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at,"
                       " original_reflection) VALUES(?, ?, ?, ?, ?, ?, ?, ?)",
                       (STUDY_NOTE(n), reader, edition, href, STUDY_JOB(n), prompt(n), now - 500 + n, original))
        db.execute("INSERT INTO study_note_revision VALUES(?, 2, 'A first thought.', 'op-r1', '{}', ?, NULL)",
                   (STUDY_NOTE(1), now - 400))
        for n, revoked in ((1, None), (2, now - 50)):
            db.execute("INSERT INTO reading_app_password(id, principal_id, label, login, verifier, created_at,"
                       " last_used_at, revoked_at) VALUES(?, ?, ?, ?, zeroblob(32), ?, ?, ?)",
                       (f"5eed3000-0000-4000-8000-00000000000{n}", reader, f"E-reader {n}", f"wp-seededapp{n + 1}",
                        now - 900 + n, now - 60 if n == 1 else None, revoked))
        for n in (1, 2):
            db.execute("INSERT INTO reading_app_download(principal_id, password_id, book_id, title, downloaded_at)"
                       " VALUES(?, '5eed3000-0000-4000-8000-000000000001', ?, ?, ?)",
                       (reader, f"book-{n}", f"Downloaded {n}", now - 100 + n))
        metadata_rows(db, reader, edition, href, now)


ASSISTANT = "5eed6000-0000-4000-8000-0000000000{:02d}".format


def assistant_rows(state: Path):
    """What the reader's no-model Intelligence reads and clears (#268), beside the study rows: the search index of the
    two kept study notes, a third kept from past what they have read, an entry for a note that is gone and one filed
    under another edition; two questions asked, a finished and an unfinished model run and a voice bookmark turn,
    which clearing the ask history removes but for the unfinished run, and another reader's question it keeps; and
    the assistant's turns: a choice that expired, one already answered and a reply kept for its operation."""
    now, later = int(time.time()), int(time.time()) + 400 * 86400
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        edition, href = db.execute("SELECT edition_id, href FROM confirmed_reading_range WHERE principal_id=?"
                                   " LIMIT 1", (reader,)).fetchone()
        (book,) = db.execute("SELECT series_id FROM reading_edition WHERE id=?", (edition,)).fetchone()
        far = json.dumps({"question": "Where does the lantern go at last?", "quote": "Out.", "href": href,
                          "start": 10 ** 6 - 4, "end": 10 ** 6}, separators=(",", ":"))
        db.execute("INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at,"
                   " original_reflection) VALUES(?, ?, ?, ?, 'display:seeded', ?, ?, '')", (ASSISTANT(1), reader, edition, href,
                                                                               far, now - 450))
        index = ((STUDY_NOTE(1), edition, "Why does the lantern stay lit (1)?", "A first thought."),
                 (STUDY_NOTE(2), edition, "Why does the lantern stay lit (2)?", "Kept from the old notebook."),
                 (ASSISTANT(1), edition, "Where does the lantern go at last?", ""),
                 (ASSISTANT(2), edition, "A lantern note that was deleted", "Gone."),
                 (STUDY_NOTE(2), ASSISTANT(3), "Why does the lantern stay lit elsewhere?", ""))
        for note, where, question, reflection in index:
            db.execute("INSERT INTO note_search_fts(note_id, principal_id, edition_id, href, question, quote, reflection)"
                       " VALUES(?, ?, ?, ?, ?, 'The lamp burned.\nAll night.', ?)", (note, reader, where, href, question,
                                                                                    reflection))
        for n, who in ((10, reader), (11, reader), (12, "5eed6000-other-reader")):
            db.execute("INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at)"
                       " VALUES(?, ?, ?, 'Who keeps the lantern?', 1, ?)", (ASSISTANT(n), who, book, now - 300 + n))
        # 14 was abandoned long ago: both servers' first sweep, at start, marks it unknown. Started 290 s before
        # seeding, it turned unknown about ten minutes into a run, on each server's own minute, and a usage list read
        # inside that minute differed between them.
        for n, started, finished in ((13, now - 290, now - 280), (14, now - 16 * 60, None)):
            db.execute("INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at,"
                       " finished_at) VALUES(?, ?, ?, 'ask', 'removed', 'local', ?, ?, ?)",
                       (reader, ASSISTANT(n), book, "completed" if finished else "started", started, finished))
        session = db.execute("SELECT verifier FROM reader_session WHERE reader_id=? LIMIT 1", (reader,)).fetchone()
        if session:
            db.execute("INSERT INTO voice_bookmark_turn(id, owner_session, principal_id, book_id, edition_id,"
                       " policy_revision, boot, expires_at) VALUES(?, ?, ?, ?, ?, 1, 'boot', ?)",
                       (ASSISTANT(15), session[0], reader, book, edition, later))
        kept = json.dumps({"turnId": ASSISTANT(22), "assistantName": "Jeff", "intent": "noop",
                           "reply": "Select a book or command to continue."}, separators=(",", ":"))
        options = json.dumps([{"optionId": "a", "ordinal": 1, "label": "The Lantern"}], separators=(",", ":"))
        turns = ((20, "open the lantern", "clarify_selection", options, now - 60, None),
                 (21, "open the lantern", "clarify_selection", None, None, None),
                 (22, "hello", "noop", None, None, "seeded-operation"))
        for n, query, intent, pending, expires, operation in turns:
            db.execute("INSERT INTO assistant_turn(id, principal_id, edition_id, href, utf16_offset, screen_revision,"
                       " target_display_id, assistant_name, query_text, intent, pending_options_json,"
                       " pending_expires_at, temporary_chapter_href, response_json, operation_id, created_at)"
                       " VALUES(?, ?, NULL, '', 0, 3, NULL, 'Jeff', ?, ?, ?, ?, NULL, ?, ?, ?)",
                       (ASSISTANT(n), reader, query, intent, pending, expires, kept, operation, now - 100 + n))


AI = "5eed7000-0000-4000-8000-0000000000{:02d}".format


def ai_rows(state: Path, book: str):
    """Intelligence work the prepared reader left (#268), all of it finished, so no server runs a model for it and the
    start-up sweep leaves it alone: a pinned conversation about the book with a question and its answer, the answer's
    task and receipt, an archived conversation, a failed task and a background one; and an agent token (`wpa_`) the
    reader revoked, under ids `5eed7000-…`. Times are recent, so nothing is past its retention. No server is set up to run models."""
    now = int(time.time())
    ms = now * 1000
    compact = {"separators": (",", ":")}
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        provider = json.dumps({"id": "account:openrouter", "label": "OpenRouter", "monogram": "O", "account": "your key",
                               "model": "synthetic/lantern-small:free", "free": True}, **compact)
        choice = json.dumps({"account": "account:openrouter", "model": "synthetic/lantern-small:free"}, **compact)
        for n, title, pinned, archived, line in ((1, "Where is the key?", 1, 0, "By the river."),
                                                 (2, "The ferry bell", 0, 1, None)):
            db.execute("INSERT INTO ai_thread(id, principal_id, title, mode, book_id, book_title, pinned, archived, choice,"
                       " created_at, updated_at, last_line) VALUES(?, ?, ?, 'ask', ?, 'The Lantern', ?, ?, ?, ?, ?, ?)",
                       (AI(n), reader, title, book, pinned, archived, choice, ms - 9000 + n, ms - 5000 + n, line))
        question = json.dumps([{"type": "text", "text": "Where did Mara leave the key?"}], **compact)
        answer = json.dumps([{"type": "text", "text": "By the river."}, {"type": "citation", "label": "Chapter 1", "n": 1},
                             {"type": "followups", "items": ["Who is Jory?"]}], **compact)
        sent = json.dumps({"passages": 2, "destination": "OpenRouter"}, **compact)
        for n, role, parts, text, task, seq in ((11, "reader", question, "Where did Mara leave the key?", None, 1),
                                               (12, "assistant", answer, "By the river.", AI(21), 2)):
            db.execute("INSERT INTO ai_message(id, thread_id, principal_id, role, parts, text, task_id, provider, sent,"
                       " elapsed_ms, scope, created_at, seq, context) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
                       (AI(n), AI(1), reader, role, parts, text, task, provider if task else None, sent if task else None,
                        1234 if task else None, '{"upToChapter":1}' if task else None, ms - 8000 + n, seq))
        steps = json.dumps([{"kind": "reading", "label": "Reading", "at": ms - 7900, "endedAt": ms - 7800,
                             "doneLabel": "Read 2 passages", "count": 2}], **compact)
        tasks = ((21, reader, "ask", "done", "reader", "Where is the key?", AI(1), AI(12), None, sent),
                 (22, reader, "explain", "failed", "reader", "Explain the bell", None, None, "openrouter_unavailable", None),
                 (23, None, "prepare_books", "done", "background", "Preparing books", None, None, None, None))
        for n, owner, kind, status, origin, title, thread, message, problem, sent_ in tasks:
            db.execute("INSERT INTO ai_task(id, principal_id, kind, status, origin, title, book_id, book_title, thread_id,"
                       " provider, steps, started_at, finished_at, problem, mode, sent, retryable, summary, message_id)"
                       " VALUES(?, ?, ?, ?, ?, ?, ?, 'The Lantern', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                       (AI(n), owner, kind, status, origin, title, book, thread, provider, steps, ms - 7950 + n,
                        ms - 7700 + n, problem, "ask" if thread else None, sent_, 1 if problem else 0,
                        "By the river." if thread else None, message))
        db.execute("INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at,"
                   " finished_at, provider, charge) VALUES(?, ?, ?, 'ask', 'synthetic/lantern-small:free', 'OpenRouter',"
                   " 'completed', ?, ?, 'openrouter', 'none')", (reader, AI(21), book, now - 8, now - 7))
        db.execute("INSERT INTO api_key(id, principal_id, kind, label, hint, verifier, allow_changes, created_at,"
                   " last_used_at, revoked_at) VALUES(?, ?, 'agent', 'Seeded agent', 'wpa_…seed', ?, 0, ?, ?, ?)",
                   (AI(31), reader, bytes.fromhex("5eed" * 16), now - 900, now - 600, now - 300))


TASKS = "5eedb000-0000-4000-8000-0000000000{:02d}".format


def ai_task_rows(state: Path, book: str):
    """More finished Intelligence work for the task and conversation routes (#268, M8 slice 7a), under ids
    `5eedb000-…`: a refused task, a stopped one, one of a kind this build doesn't know, one past the week the list shows;
    a conversation in each other mode, one with no model chosen, and messages with every kind of part and context.
    Nothing is queued or running, so the start-up sweep leaves it all alone."""
    ms = int(time.time()) * 1000
    compact = {"separators": (",", ":")}
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        for n, kind, status, title, problem, stopped, age in (
                (1, "ask", "refused", "Ask again", "intelligence_limit_daily", None, 0),
                (2, "recap", "stopped", "Recap so far", "ai_task_stopped", "reader", 0),
                (3, "lantern_magic", "done", "Something new", None, None, 0),
                (4, "quiz", "done", "Last week's quiz", None, None, 8 * 86_400_000)):
            db.execute("INSERT INTO ai_task(id, principal_id, kind, status, origin, title, book_id, book_title, steps,"
                       " started_at, finished_at, problem, stopped_by) VALUES(?, ?, ?, ?, 'reader', ?, ?, 'The Lantern',"
                       " '[]', ?, ?, ?, ?)", (TASKS(n), reader, kind, status, title, book, ms - age - 6000 + n,
                                              ms - age - 5000 + n, problem, stopped))
        threads = ((11, "Explain “keel”", "explain", None, None), (12, "", "xray", book, None),
                   (13, "Quiz me", "quiz", book, json.dumps({"account": "account:claude"}, **compact)))
        for n, title, mode, book_id, choice in threads:
            db.execute("INSERT INTO ai_thread(id, principal_id, title, mode, book_id, book_title, choice, created_at,"
                       " updated_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
                       (TASKS(n), reader, title or "New conversation", mode, book_id,
                        "The Lantern" if book_id else None, choice, ms - 4000 + n, ms - 3000 + n))
        context = json.dumps([{"kind": "book", "label": "The Lantern", "book": book},
                              {"kind": "passage", "label": "Chapter 1", "book": book, "upToChapter": 1,
                               "quote": "the key", "locator": "epubcfi(/6/2)"}], **compact)
        parts = json.dumps([
            {"type": "openui", "program": "root = Card([title])", "components": ["Card", "Title"]},
            {"type": "action", "action": {"id": "a1", "contract": "note.create", "title": "Save a note",
                                          "preview": "The keel", "confirmLabel": "Save"}},
            {"type": "card", "kind": "quiz", "data": {"questions": ["Q1"], "n": 1}},
            {"type": "problem", "code": "openrouter_free_busy", "message": "Busy.", "retryable": True},
            {"type": "reasoning", "text": "Thinking.", "seconds": 3, "source": "summary"},
            {"type": "tool_call", "callId": "c1", "tool": "search_book", "label": "Searching the book",
             "state": "done", "result": "3 passages", "count": 3}], **compact)
        for n, role, body, ctx, text, seq in ((21, "reader", json.dumps([{"type": "text", "text": "What is a keel?"}]),
                                               context, "What is a keel?", 1),
                                              (22, "assistant", parts, None, "", 2)):
            db.execute("INSERT INTO ai_message(id, thread_id, principal_id, role, parts, text, created_at, seq, context)"
                       " VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)", (TASKS(n), TASKS(11), reader, role, body, text,
                                                             ms - 2000 + n, seq, ctx))


SETTINGS = "5eed8000-0000-4000-8000-0000000000{:02d}".format


def settings_rows(state: Path, book: str):
    """What Settings → AI and the owner's usage read (#268, M8 slice 2), beside the AI rows, under ids `5eed8000-…`:
    the reader's receipts (three OpenRouter requests whose charge is unknown, each naming the record the scenarios
    answer for it, one with a record name OpenRouter never gives, one with no record and one it confirmed), a consent
    for OpenAI's API, an OpenAI key linked to the vault that has expired (its sealed value is never opened, so it is
    synthetic bytes), and nine agent tokens, one short of the most a reader may hold, the first of which made a
    change and quoted a passage. No server is set up to run models."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        receipts = ((1, "unknown", "openrouter", "gen-5eed8000billed", None),
                    (2, "unknown", "openrouter", "gen-5eed8000absent", None),
                    (3, "unknown", "openrouter", "gen-5eed8000refused", None),
                    (4, "unknown", "openrouter", "not-a-generation", None),
                    (5, "unknown", "openai", None, None),
                    (6, "confirmed", "openrouter", "gen-5eed8000settled", (812, 96, 1234)))
        for n, charge, provider, reference, used in receipts:
            inputs, outputs, cost = used or (None, None, None)
            db.execute("INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at,"
                       " finished_at, provider, charge, input_units, output_units, cost, currency, reference)"
                       " VALUES(?, ?, ?, 'ask', 'synthetic/lantern-small:free', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                       (reader, SETTINGS(n), book, "OpenRouter" if provider == "openrouter" else "openai",
                        "completed" if used else "unknown", now - 700 + n, now - 690 + n, provider, charge, inputs,
                        outputs, cost, "USD" if used else None, reference))
        db.execute("INSERT INTO reader_spend_consent(principal_id, provider, per_task, daily, currency, accepted_at,"
                   " revision) VALUES(?, 'openai', NULL, NULL, 'USD', ?, 1)", (reader, now - 650))
        db.execute("INSERT INTO reader_credential(handle, principal_id, kind, provider, method, label, ciphertext, state,"
                   " expires_at, created_at, updated_at, last_used_at) VALUES(?, ?, 'intelligence', 'openai', 'api_key',"
                   " 'Seeded key', ?, 'linked', ?, ?, ?, NULL)",
                   (SETTINGS(21), reader, bytes.fromhex("5eed" * 24), now - 60, now - 640, now - 640))
        for n in range(1, 10):
            db.execute("INSERT INTO api_key(id, principal_id, kind, label, hint, verifier, allow_changes, created_at,"
                       " last_used_at) VALUES(?, ?, 'agent', ?, ?, ?, ?, ?, ?)",
                       (SETTINGS(30 + n), reader, f"Seeded helper {n}", f"wpa_…hlp{n}", bytes.fromhex(f"5eed80{n:02d}" * 8),
                        1 if n == 1 else 0, now - 640 + n, now - 120 if n == 1 else None))
        for n, tool, summary, chars in ((1, "add_note", "Added a note", 0), (2, "quote_passage", "Quoted a passage", 40)):
            db.execute("INSERT INTO agent_activity(principal_id, token_id, tool, book_id, summary, chars, at)"
                       " VALUES(?, ?, ?, ?, ?, ?, ?)", (reader, SETTINGS(31), tool, book, summary, chars, now - 200 + n))


FALLBACK = "5ef00000-0000-4000-8000-0000000000{:02d}".format


def fallback_rows(state: Path):
    """An archived conversation of the reader's whose one message isn't JSON, which no route can read: Kotlin answers
    it with Ktor's reply to an exception no handler takes (`suite::fallback`, #270)."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        db.execute("INSERT INTO ai_thread(id, principal_id, title, mode, archived, created_at, updated_at)"
                   " VALUES(?, ?, 'Unreadable', 'ask', 1, ?, ?)", (FALLBACK(1), reader, now, now))
        db.execute("INSERT INTO ai_message(id, thread_id, principal_id, role, parts, created_at, seq)"
                   " VALUES(?, ?, ?, 'reader', 'not json', ?, 1)", (FALLBACK(2), FALLBACK(1), reader, now))


def reader_data_rows(state: Path, book: str):
    """A notebook change the reader accepted, kept for its replay under ids `5ef05e00-…` (M10 S5e): it changed a note
    on the prepared book and one on a book elsewhere, so forgetting the book keeps only the other in the replay."""
    def note(n, on):
        return {"id": f"5ef05e00-0000-4000-8000-00000000000{n}", "bookId": on, "href": "a.xhtml", "start": 0,
                "end": 3, "quote": "The", "body": "", "createdAt": 1_700_000_000, "updatedAt": 1_700_000_000}
    result = {"accepted": ["5ef05e00-0000-4000-8000-000000000010"],
              "changed": [note(1, book), note(2, "5ef05e00-elsewhere")]}
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        db.execute("INSERT INTO note_operation(principal_id, operation_id, result, created_at) VALUES(?, ?, ?, ?)",
                   (reader, "5ef05e00-0000-4000-8000-000000000011", json.dumps(result, separators=(",", ":")),
                    int(time.time())))


THROWN = "5ef03d00-0000-4000-8000-0000000000{:02d}".format


def thrown_rows(state: Path):
    """Stored state of the reader's that Kotlin can't read, whose exception it answers (`suite::thrown`, #270 slice
    S3d): a reply kept for operation `thrown-operation` that is a list, not an object, and an archived conversation
    whose message names its provider with a list long enough that the message shows only its start."""
    now = int(time.time())
    with sqlite3.connect(state / "db/wordperch.sqlite3") as db:
        (reader,) = db.execute("SELECT id FROM library_reader WHERE name='reader'").fetchone()
        db.execute("INSERT INTO assistant_turn(id, principal_id, edition_id, href, utf16_offset, screen_revision,"
                   " target_display_id, assistant_name, query_text, intent, pending_options_json, pending_expires_at,"
                   " temporary_chapter_href, response_json, operation_id, created_at)"
                   " VALUES(?, ?, NULL, '', 0, 3, NULL, 'Jeff', 'hello', 'noop', NULL, NULL, NULL, '[\"kept\"]',"
                   " 'thrown-operation', ?)", (THROWN(1), reader, now - 50))
        db.execute("INSERT INTO ai_thread(id, principal_id, title, mode, archived, created_at, updated_at)"
                   " VALUES(?, ?, 'Unreadable provider', 'ask', 1, ?, ?)", (THROWN(2), reader, now, now))
        provider = "[" + ",".join(['"lantern"'] * 30) + "]"
        db.execute("INSERT INTO ai_message(id, thread_id, principal_id, role, parts, provider, created_at, seq)"
                   " VALUES(?, ?, ?, 'assistant', '[]', ?, ?, 1)", (THROWN(3), THROWN(2), reader, provider, now))


METADATA = "5eed5000-0000-4000-8000-0000000000{:02d}".format


def metadata_rows(db, reader, edition, href, now):
    """The reader's metadata work and an edition's fields, beside the study rows: a batch of four jobs (finished,
    queued, failed, one whose run stopped, which the start-up sweep blocks), a shared batch with a failed job, a running
    schedule at a fixed offset with a batch of its own, a paused shared one and a one-off in a region's zone with no
    next run; the reader may use the local model `ollama`. The edition holds the reader's own summary, made from what
    they have read, a field made from further on, and a shared field a person protected with a newer imported
    candidate."""
    (series,) = db.execute("SELECT series_id FROM reading_edition WHERE id=?", (edition,)).fetchone()
    later = now + 30 * 86400
    db.execute("INSERT INTO local_provider_grant(principal_id, profile, granted_at, can_schedule) VALUES(?, 'ollama', ?, 1)",
               (reader, now - 1000))
    schedules = ((1, "daily", "09:00", None, "+01:00", "private", 0, later),
                 (2, "weekly", "18:30", 6, "UTC", "shared", 1, later),
                 (3, "once", "07:15", None, "Europe/Paris", "private", 1, None))
    for n, rule, time_, day, zone, visibility, paused, next_run in schedules:
        db.execute("INSERT INTO metadata_schedule(id, principal_id, etag, rule, local_time, day_of_week, zone_id, recipe,"
                   " language, visibility, provider_profile, paused, next_run_utc, skipped_missed_count, created_at,"
                   " updated_at) VALUES(?, ?, ?, ?, ?, ?, ?, 'chapter_summary', 'en', ?, 'ollama', ?, ?, 0, ?, ?)",
                   (METADATA(40 + n), reader, f"etag-{n}", rule, time_, day, zone, visibility, paused, next_run,
                    now - 800 + n, now - 800 + n))
        db.execute("INSERT INTO metadata_schedule_item VALUES(?, ?, ?, NULL)", (METADATA(40 + n), series, edition))
    for n, schedule, visibility in ((1, None, "private"), (2, METADATA(41), "private"), (3, None, "shared")):
        db.execute("INSERT INTO metadata_batch(id, principal_id, operation_id, request_hash, recipe, language, visibility,"
                   " provider_profile, schedule_id, created_at) VALUES(?, ?, ?, 'hash', 'chapter_summary', 'en',"
                   " ?, 'ollama', ?, ?)", (METADATA(n), reader, f"batch-op-{n}", visibility, schedule, now - 700 + n))
    jobs = ((10, 1, "succeeded", "private", None, None), (11, 1, "queued", "private", None, None),
            (12, 1, "failed", "private", "provider_failed", None), (13, 1, "running", "private", None, now - 30),
            (14, 3, "failed", "shared", "provider_failed", None), (15, 2, "queued", "private", None, None),
            (16, 1, "queued", "private", None, None))
    for n, batch, state, visibility, reason, lease in jobs:
        db.execute("INSERT INTO metadata_job(id, batch_id, principal_id, series_id, edition_id, recipe, language,"
                   " visibility, provider_profile, state, reason, fence, lease_until, created_at, updated_at)"
                   " VALUES(?, ?, ?, ?, ?, 'chapter_summary', 'en', ?, 'ollama', ?, ?, ?, ?, ?, ?)",
                   (METADATA(n), METADATA(batch), reader, series, edition, visibility, state, reason,
                    "fence" if lease else None, lease, now - 600 + n, now - 600 + n))
    fields = ((1, "private", reader, "summary/chapter-1", 1, "generated", "The lamp burns all night.", href, 4, 0,
               "published"),
              (2, "private", reader, "spoiler/ending", 1, "generated", "The lamp goes out.", href, 10 ** 6, 0,
               "published"),
              (3, "shared", "", "characters/lantern", 1, "human", "A keeper of the light.", "", 0, 1, "published"),
              (4, "shared", "", "characters/lantern", 2, "imported", "The lantern's keeper.", "", 0, 0, "candidate"))
    for n, audience, owner, key, revision, origin, value, scope_href, scope_end, protected, review in fields:
        db.execute("INSERT INTO enrichment_field_revision(id, edition_id, audience, owner_principal_id, field_key,"
                   " revision, origin, value_text, max_input_spine_index, max_input_href, max_input_end_utf16,"
                   " protected, review_state, editor_principal_id, created_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?,"
                   " ?, ?, ?, ?)",
                   (METADATA(20 + n), edition, audience, owner, key, revision, origin, value, scope_href, scope_end,
                    protected, review, reader, now - 500 + n))


def fresh_install(server, env, tmp: Path):
    """A claimed install with no library, as an owner has it before connecting Kavita: its state, environment and the
    owner's cookie. Prepared on [server], the one that prepared the main install, which is stopped again."""
    state, port = tmp / "fresh", free_port()
    state.mkdir()
    run_env = dict(env, WORDPERCH_STATE_DIR=str(state / "db"), WORDPERCH_ASSETS_DIR=str(state / "assets"),
                   WORDPERCH_PLUGINS_DIR=str(state / "plugins"), WORDPERCH_KEY_FILE=str(state / "key"),
                   WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port), HOME=str(state))
    run_env.pop("WORDPERCH_KAVITA_URL", None)
    run_env = own_temp(run_env)

    def admin(task):
        return subprocess.check_output([server, "admin", task], env=run_env, stderr=subprocess.DEVNULL, text=True).strip()
    admin("init-key")
    claim = admin("claim")
    process = subprocess.Popen([server], env=run_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wp = WordPerch(port)
        wp.origin = f"http://127.0.0.1:{port}"
        ready(wp, process)
        _, owner = wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
    finally:
        stop(process)
    return state, run_env, owner


def plan(kinds, state: Path, env):
    """Where each server runs: the first on the prepared [state], each other on an identical copy."""
    plans = []
    for index, kind in enumerate(kinds):
        if index == 0:
            plans.append((kind, state, int(env["WORDPERCH_PORT"]), env))
            continue
        copy = state / f"copy{index}"
        copy_state(state, copy)
        port = free_port()
        plans.append((kind, copy, port, dict(
            env, WORDPERCH_STATE_DIR=str(copy / "db"), WORDPERCH_ASSETS_DIR=str(copy / "assets"),
            WORDPERCH_PLUGINS_DIR=str(copy / "plugins"), WORDPERCH_KEY_FILE=str(copy / "key"),
            WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port), HOME=str(copy))))
    return plans


def start(plans, kotlin, processes, provider=None, owner=None, label=""):
    """Starts each planned server, each issued a recovery code first, and describes them."""
    servers = []
    for index, (kind, state, port, run_env) in enumerate(plans):
        # Each server's own folder for readers' Markdown automations.
        run_env = dict(run_env, WORDPERCH_AUTOMATION_EXPORT_DIR=str(state / "exports"))
        executable, run_env = server_for(kind, kotlin, run_env)
        recovery = subprocess.check_output([executable, "admin", "recover"], env=run_env,
                                           stderr=subprocess.DEVNULL, text=True).strip()
        started = time.monotonic()
        process = subprocess.Popen([executable], env=run_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        processes.append(process)
        other = WordPerch(port)
        other.origin = f"http://127.0.0.1:{port}"
        ready(other, process)
        startup_ms = round((time.monotonic() - started) * 1000)
        if provider:
            provider.register(other.origin)
            other.request("admin/sign-in", method="PUT", body=provider.sign_in_settings(), session=owner)
        servers.append(dict(describe(kind, other.origin, state, index, label), pid=process.pid, startup_ms=startup_ms,
                            recovery_code=recovery, exports=str(state / "exports")))
    return servers


def main():
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", required=True, type=Path, help="where to write the descriptor")
    parser.add_argument("--server", choices=KINDS, default=server_kind())
    parser.add_argument("--pair", help="two kinds to compare, for example kotlin,rust or kotlin,kotlin")
    parser.add_argument("--oidc", action="store_true", help="sign in through a shared OpenID Connect stand-in")
    parser.add_argument("--reader-admission", choices=("open", "closed"), default="open",
                        help="whether a new Kavita account may sign in without an invitation (default: open)")
    arg = parser.parse_args()
    kinds = arg.pair.split(",") if arg.pair else [arg.server]
    if len(kinds) not in (1, 2) or any(k not in KINDS for k in kinds):
        parser.error("--pair takes two of: " + ", ".join(KINDS))

    done = threading.Event()
    for sig in (signal.SIGTERM, signal.SIGINT):
        signal.signal(sig, lambda *_: done.set())
    threading.Thread(target=lambda: (sys.stdin.read(), done.set()), daemon=True).start()

    # The install is prepared once by the shared fixture, on Rust unless every server is Kotlin, so every side starts
    # from the same migrations and data. Its server is then stopped, the state copied while nothing writes to it, and
    # every server started the same way, so their start-up times compare.
    os.environ["WORDPERCH_TEST_SERVER"] = "kotlin" if set(kinds) == {"kotlin"} else "rust"
    # The other reader's libraries don't hold the book, so the reader can lend it to them.
    with reading_server(flutter=True, owner=True, separate_libraries=True, catalog=True) as (wp, book, _):
        tmp, env, kavita = wp.state, dict(wp.env), wp.env["WORDPERCH_KAVITA_URL"]
        # The server's VAPID key, made once here so every copy pushes with the same one.
        wp.request("me/push/config", session=wp.reader_session)
        wp.request("auth/kavita", body={"key": KAVITA_ACCOUNTS["third"]["key"]})
        stop(wp.process)
        if arg.reader_admission == "closed":
            env.pop("WORDPERCH_ALLOW_READER_ADMISSION", None)
        lapsed = expired_invitation(tmp)
        owner_libraries(tmp, book)
        seeded_jobs(tmp)
        live_reader(tmp)
        study_rows(tmp)
        assistant_rows(tmp)
        ai_rows(tmp, book)
        ai_task_rows(tmp, book)
        settings_rows(tmp, book)
        fallback_rows(tmp)
        reader_data_rows(tmp, book)
        thrown_rows(tmp)
        receivers = Receivers().start()
        env.update(receivers.env())
        fresh, fresh_env, fresh_owner = fresh_install(wp.server, env, tmp)
        kotlin = wp.kotlin
        plans, fresh_plans = plan(kinds, tmp, env), plan(kinds, fresh, fresh_env)
        processes = []
        provider = TestProvider().start() if arg.oidc else None
        try:
            servers = start(plans, kotlin, processes, provider, wp.owner_session)
            fresh_servers = start(fresh_plans, kotlin, processes, label="fresh-")
            arg.out.write_text(json.dumps({
                "servers": servers, "owner_cookie": wp.owner_session, "reader_cookie": wp.reader_session,
                "book": book, "kavita": kavita, "kavita_accounts": KAVITA_ACCOUNTS,
                "reader_admission": arg.reader_admission, "expired_invitation": lapsed,
                "fresh": {"servers": fresh_servers, "owner_cookie": fresh_owner},
                "receivers": receivers.describe(), "plugin_fixtures": plugin_fixtures(),
                **({"oidc": provider.describe()} if provider else {})}, indent=2) + "\n")
            print(f"serve: {', '.join(s['name'] + ' ' + s['origin'] for s in servers + fresh_servers)}; descriptor {arg.out}",
                  flush=True)
            done.wait()
        finally:
            for process in processes:
                stop(process)
            if provider:
                provider.stop()
            receivers.stop()


PLUGIN_FIXTURES = ("greeter-v1", "greeter-v2", "broken", "hook-recorder", "view-lab", "boundary-lab", "probe")


def plugin_fixtures():
    """Each plugin fixture's JAR and WebAssembly component, where built (#269)."""
    root = Path(__file__).resolve().parents[2]
    found = {}
    for name in PLUGIN_FIXTURES:
        jar, wasm = root / f"plugins/testing/{name}/build/libs/{name}.jar", root / f"plugins/fixtures/{name}/{name}.wasm"
        found[name] = {"jar": str(jar) if jar.is_file() else None, "wasm": str(wasm) if wasm.is_file() else None}
    return found


def describe(kind, origin, state, index, label=""):
    return {"name": f"{label}{kind}-{index + 1}", "kind": kind, "origin": origin, "database": str(state / "db/wordperch.sqlite3"),
            "plugins": plugin_build(kind)}


if __name__ == "__main__":
    main()
