"""Packaged synthetic trial on loopback. Build the packaged server, connector and production Wasm app first."""
import argparse
from base64 import b64decode, b64encode
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import pty
import select
import shutil
import socket
import sqlite3
from contextlib import closing, contextmanager
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from tempfile import TemporaryDirectory
from threading import Thread
import time
from uuid import uuid4
from xml.sax.saxutils import escape
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kavita_contract import WordPerch

ROOT = Path(__file__).resolve().parents[2]


STORY = ("Mara left the old iron key with Jory by the river. "
         "Jory promised Mara he would keep the lantern lit until morning.")


def sample_publication(paragraphs=(STORY,)):
    """Keep a single set of bytes for the lifetime of the disposable Kavita edition."""
    buf = BytesIO()
    with ZipFile(buf, "w") as book:
        book.writestr("mimetype", "application/epub+zip")
        book.writestr("META-INF/container.xml", """<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
            <rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""")
        book.writestr("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">lantern</dc:identifier>
            <dc:language>en</dc:language><dc:title>The Lantern</dc:title></metadata>
            <manifest><item id="story" href="a.xhtml" media-type="application/xhtml+xml"/></manifest>
            <spine><itemref idref="story"/></spine></package>""")
        body = "".join(f"<p>{escape(text)}</p>" for text in paragraphs)
        book.writestr("a.xhtml", f"""<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter 1</title></head>
            <body>{body}</body></html>""")
    return buf.getvalue()


class Books(BaseHTTPRequestHandler):
    # Keep connections alive across the authorization, markup and cover reads
    # that arrive together on return from a citation. Every reply has a length.
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.do_GET()

    def do_GET(self):
        body = []
        other = self.headers.get("x-api-key") == "synthetic-other"
        archive = other and getattr(self.server, "separate_libraries", False)
        if getattr(self.server, "separate_libraries", False) and self.path.startswith("/api/Image/"):
            image = b64decode("iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAIAAAA2iEnWAAAAFUlEQVQI12P8//8/AwMDEwMDA4ICADkbAwPRhX8nAAAAAElFTkSuQmCC")
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(image)))
            self.end_headers()
            self.wfile.write(image)
            return
        if self.path == "/api/Account":
            body = dict(id=2 if other else 1, username="other" if other else "reader",
                        kavitaVersion="0.9.1.4", createdUtc="2026-01-01T00:00:00Z", roles=["Download"])
        elif self.path == "/api/Library/libraries":
            body = [dict(id=2, name="Archive")] if archive else [dict(id=1, name="Stories")]
        elif self.path.startswith("/api/Series/v2?"):
            body = [] if archive else [dict(id=1, libraryId=1, name="The Lantern")]
        elif self.path == "/api/Series/1":
            body = dict(id=1, libraryId=1, name="The Lantern")
        elif self.path == "/api/Series/volumes?seriesId=1" and getattr(self.server, "epub", None):
            body = [dict(chapters=[dict(id=1, titleName="The Lantern")])]
        download = self.path == "/api/Download/chapter?chapterId=1" and getattr(self.server, "epub", None)
        payload = download or json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/epub+zip" if download else "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


class ComparisonBooks(Books):
    """A second pair of endpoints on the disposable loopback fixture. No real provider or account."""
    pins = {"Atlas": "a" * 64, "Birch": "b" * 64}
    answers = {"Atlas": "Mara left the iron key with Jory.",
               "Birch": "Jory promised to keep the lantern lit until morning."}

    def send_json(self, body):
        payload = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path == "/api/tags":
            return self.send_json(dict(models=[dict(name=name, digest=pin) for name, pin in self.pins.items()]))
        super().do_GET()

    def do_POST(self):
        if self.path != "/api/chat":
            return super().do_POST()
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        model = request["model"]
        self.server.inferences.append((model, json.dumps(request["messages"])))
        content = json.dumps(dict(items=[dict(component="Recap", source=0, point=self.answers[model])]))
        self.send_json(dict(model=model, done=True, done_reason="stop", message=dict(role="assistant", content=content)))


def check_study_handoff(browser, wp, reader, book, output):
    """Start a round elsewhere. Reopening a saved recap or resuming the round must never infer."""
    path = f"books/{book}/intelligence/"
    plan, _ = wp.request(path + "prepare", body=dict(mode="quiz", choice="source", operationId=str(uuid4())), session=reader)
    run = {k: plan[k] for k in ("operationId", "preparationId")}
    stream, _ = wp.request(path + "run", body=run, session=reader, binary=True)
    started = json.loads(stream.splitlines()[-1])
    assert started["session"] and len(started["questions"]) == 1
    _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    assert peer != reader
    home = wp.request("home", session=peer)[0]
    assert home["featured"]["id"] == book and home["featured"].get("progressPercent", 0) == 0
    note = next(n for n in home["notes"] if n["body"].endswith("\n\n#recap"))
    title = note["body"].removesuffix("\n\n#recap")
    assert title in ComparisonBooks.answers.values()
    context = browser.new_context(service_workers="block", viewport=dict(width=1194, height=834))
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = peer.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(9500)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        calls, errors = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: calls.append(r.url.split("/")[-1]) if "/intelligence/" in r.url else None)

        def capture(name):
            page.wait_for_timeout(650)
            page.screenshot(path=output / f"handoff-{name}.png")

        url = wp.origin + "/reader/#/"
        resume = page.get_by_role("button", name="Resume quiz")
        page.goto(url)
        resume.wait_for()
        capture("home")
        page.get_by_role("button", name="Saved recap", exact=True).click(force=True)
        page.get_by_role("heading", name=title, exact=True).wait_for()
        page.get_by_role("button", name="Read passage").wait_for()
        capture("recap")
        assert not calls
        page.get_by_role("tab", name="Home", exact=True).click(force=True)
        resume.wait_for()
        page.wait_for_timeout(650)
        # Read the no-store bodies before Compose consumes the stream.
        replies = {}
        def observe(route):
            response = route.fetch(max_redirects=0)
            assert "no-store" in response.headers.get("cache-control", "")
            replies[route.request.url.split("/")[-1]] = json.loads(response.body().splitlines()[-1])
            route.fulfill(response=response)
        page.route("**/intelligence/prepare", observe, times=1)
        page.route("**/intelligence/run", observe, times=1)
        with page.expect_response("**/intelligence/prepare") as offer, page.expect_response("**/intelligence/run") as result:
            resume.click(force=True)
        assert result.value.ok and offer.value.request.post_data_json["resumeOnly"]
        assert replies["prepare"]["destination"] == "source"
        current = replies["run"]
        assert current["cached"] and current["session"] == started["session"] and current["questions"] == started["questions"]
        capture("quiz")
        page.set_viewport_size(dict(width=402, height=874))
        capture("quiz-phone")
        # Another device finishes after this reader has already seen the shortcut.
        page.keyboard.press("Escape")
        page.wait_for_url(url)
        resume.wait_for()
        capture("home-phone")
        bounds = resume.bounding_box()
        assert bounds and bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= 402, bounds
        wp.request(f"books/{book}/study", body=dict(mode="grade", session=started["session"],
                   picks=started["questions"][0]["correct"]), session=reader, binary=True)
        with page.expect_response("**/intelligence/prepare") as stale:
            resume.click(force=True)
        assert stale.value.status == 409
        page.get_by_text("This quiz is no longer available. No new round was started.").wait_for()
        capture("stale")
        page.get_by_role("button", name="Done", exact=True).click(force=True)
        page.wait_for_url(url)
        page.wait_for_timeout(900)
        assert resume.count() == 0
        assert calls == ["prepare", "run", "prepare"], calls
        assert not errors, errors
    finally:
        context.close()
    print("Study handoff passed • saved recap, same quiz, stale resume rejected")


def synthetic_reviews(file):
    """Fictional paired results for two pinned fixture revisions. Never use as a real benchmark."""
    answerable = ("handoff short emoji accent dialogue negative quantity unit reason time spanish french "
                  "correction repeated metaphor boundary promise").split()
    skipped = "permission speaker motive cause missing-chapter destination ambiguous".split()
    runs = []
    for name, pin in ComparisonBooks.pins.items():
        model_id = "local:" + sha256(f"{name}@{pin}".encode()).hexdigest()[:32]
        fast = name == "Atlas"
        cases = [dict(id=case, outcome="incomplete" if fast and case == "short" else "useful",
                      coldMs=1400 if fast else 1600, warmMs=580 if fast else 880) for case in answerable]
        cases += [dict(id=case, outcome="abstain") for case in skipped]
        runs.append(dict(modelId=model_id, safetyFailures=0, cases=cases))
    file.write_text(json.dumps(dict(task="explain", pack="explain-v1", cohort="a" * 64, runs=runs)))
    return str(file)


def check_guide(page, wp, reader, output, books):
    page.goto(wp.origin + "/reader/#/settings/intelligence")
    page.get_by_role("button", name="By feature").click(force=True)
    page.get_by_role("button", name="Explain").click(force=True)
    page.get_by_role("tab", name="Quality").click(force=True)
    use = page.get_by_role("button", name="Use Birch", exact=True)
    use.wait_for()
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "guide-quality.png"))
    with page.expect_response(lambda r: r.request.method == "PATCH" and r.url.endswith("/me/intelligence")) as saved:
        use.click(force=True)
    assert saved.value.ok
    page.get_by_role("button", name="Explain Birch").wait_for()
    prefs, _ = wp.request("me/intelligence", session=reader)
    birch = next(item["id"] for item in prefs["models"] if item["label"] == "Birch")
    assert prefs["settings"]["tasks"] == {"explain": birch}
    assert prefs["settings"].get("defaultModel", "auto") == "auto"
    assert not books.inferences
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "guide-pinned.png"))


def check_comparison(wp, reader, output, book, state, books):
    from playwright.sync_api import sync_playwright
    output.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        [(owner,)] = db.execute("SELECT id FROM library_reader").fetchall()
        for model, pin in ComparisonBooks.pins.items():
            db.execute("INSERT INTO local_provider_grant(principal_id,profile,granted_at) VALUES(?,?,?)",
                       (owner, model + "@" + pin, int(time.time())))
    models, _ = wp.request("me/intelligence", session=reader)
    assert len(models["models"]) == 2
    assert sorted((r["useful"], r["warmP95Ms"]) for r in models["reviews"]) == [(16, 580), (17, 880)]
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        context = browser.new_context(service_workers="block", viewport=dict(width=1440, height=900))
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, operations = [], []
        page.on("pageerror", lambda error: errors.append(error.name))
        page.on("request", lambda req: operations.append(req.post_data_json)
                if req.url.endswith("/intelligence/run") else None)
        page.set_default_timeout(12000)

        check_guide(page, wp, reader, output, books)

        def shot(label):
            page.wait_for_timeout(900)
            page.screenshot(path=str(output / ("comparison-" + label + ".png")))

        with page.expect_response(lambda r: r.url.endswith("/intelligence/prepare")) as prep, \
                page.expect_response(lambda r: r.url.endswith("/intelligence/run")) as first:
            page.goto(f"{wp.origin}/reader/#/ask/{book}/Recap")
            # A recap starts with its setup (#61): nothing is prepared until Recap.
            page.get_by_role("button", name="Recap", exact=True).click(force=True)
        assert first.value.ok and prep.value.json()["comparisonAllowed"]
        shot("first")
        assert len(books.inferences) == 1
        page.mouse.click(400, 330)
        shot("approval")
        assert len(books.inferences) == 1
        with page.expect_response(lambda r: r.url.endswith("/intelligence/prepare")) as second, \
                page.expect_response(lambda r: r.url.endswith("/intelligence/run")) as answer:
            page.keyboard.press("Enter")
        assert answer.value.ok and second.value.json()["compareTo"] == prep.value.json()["operationId"]
        assert second.value.json()["model"] == "Birch"
        attempt = second.value.request.post_data_json
        assert all(set(op) == {"operationId", "preparationId"} for op in operations)
        for profile, width, height in [("web", 1440, 900), ("phone", 402, 874), ("phone-landscape", 874, 402),
                                       ("tablet", 1194, 834), ("wide", 1920, 1080)]:
            page.set_viewport_size(dict(width=width, height=height))
            shot(profile)
            if profile == "phone":
                with page.expect_response(lambda r: r.url.endswith("/intelligence/save")) as saved:
                    page.mouse.click(216, 455)
                assert saved.value.ok
                body = saved.value.request.post_data_json
                assert body["operationId"] == second.value.json()["operationId"]
                assert set(body) == {"operationId", "block", "format"} and body["format"] == "note"
                shot("saved")
                page.mouse.click(54, 147)
                shot("switched")
                with page.expect_response(lambda r: r.url.endswith("/intelligence/save")) as earlier:
                    page.mouse.click(216, 430)
                assert earlier.value.ok
                assert earlier.value.request.post_data_json["operationId"] == prep.value.json()["operationId"]
                assert earlier.value.json()["noteId"] != saved.value.json()["noteId"]
                restores = []
                page.on("response", lambda response: restores.append((response.status, response.request.post_data_json))
                        if response.url.endswith("/intelligence/restore") else None)
                with page.expect_response(f"{wp.origin}/api/v2/books/{book}/prepare") as edition:
                    page.mouse.click(84, 408)
                assert edition.value.ok
                shot("chapter")
                page.go_back()
                shot("resumed")
                assert restores == [(200, op) for op in operations]
        page.keyboard.press("Escape")
        shot("returned")
        assert not errors and len(operations) == 2
        assert [model for model, _ in books.inferences] == ["Atlas", "Birch"]
        assert books.inferences[0][1] == books.inferences[1][1]
        assert ComparisonBooks.answers["Atlas"] not in books.inferences[1][1]
        receipts, _ = wp.request("me/intelligence/usage", session=reader)
        assert len(receipts) == 2 and all(r["state"] == "completed" for r in receipts)
        check_study_handoff(browser, wp, reader, book, output)
        assert len(books.inferences) == 2 and wp.request("me/intelligence/usage", session=reader)[0] == receipts
        browser.close()
    print("Comparison passed • explicit approval, identical inputs, separate receipts and notes, resize, Escape, no replay")
    return attempt


def check_comparison_rollback(wp, reader, book, state, books, previous):
    """After restart both local models remain granted. Only comparison has been switched off."""
    path = f"books/{book}/intelligence/prepare"
    settings, _ = wp.request("me/intelligence", session=reader)
    assert len(settings["models"]) == 2 and not settings.get("reviews")
    assert settings["settings"]["tasks"] == {"explain": next(
        item["id"] for item in settings["models"] if item["label"] == "Birch")}
    primary, _ = wp.request(path, body=dict(mode="recap", operationId=str(uuid4())), session=reader)
    assert primary["model"] == "Atlas" and not primary.get("comparisonAllowed")
    wp.request(path, body=previous, session=reader, status=409)
    wp.request(path, body=dict(previous, operationId=str(uuid4()), compareTo=primary["operationId"]),
               session=reader, status=409)
    receipts, _ = wp.request("me/intelligence/usage", session=reader)
    assert len(receipts) == 2 and len(books.inferences) == 2
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db:
        notes = db.execute("SELECT quote,body FROM reader_note WHERE book_id=? AND body LIKE '%#recap'", (book,)).fetchall()
        assert len(notes) == 2 and len({note[0] for note in notes}) == 1
        assert {note[1] for note in notes} == {answer + "\n\n#recap" for answer in ComparisonBooks.answers.values()}
    print("Comparison rollback passed • previous and new attempts rejected, two notes and receipts preserved")


def binary(tmp, project, name, root=ROOT):
    path = max((root / project / "build/distributions").glob(name + "*.zip"), key=lambda p: p.stat().st_mtime)
    folder = tmp / project
    with ZipFile(path) as archive:
        archive.extractall(folder)
    executable = next(folder.glob("*/bin/" + name))
    # A connector trial or household server must never acquire the developer sign-in path.
    root = executable.parents[1]
    for jar in (root / "lib").glob("*.jar"):
        with ZipFile(jar) as archive:
            for entry in archive.namelist():
                if entry.startswith("wordperch/connector/"):
                    assert project == "apps/connector", "Connector code in server distribution"
                    assert not entry.startswith(("wordperch/connector/ProviderLab", "wordperch/connector/LoginTransport",
                                                 "wordperch/connector/PassageFixture",
                                                 "wordperch/connector/PersonalFixture", "wordperch/connector/PersonalLiveLab", "wordperch/connector/ReaderFixture", "wordperch/connector/TrialLab",
                                                 "wordperch/connector/ExplainLab", "wordperch/connector/LabVault",
                                                 "wordperch/connector/ApprovalLab", "wordperch/connector/AccountRecoveryLab",
                                                 "wordperch/connector/AccountRecoveryScenario")), "Sign-in lab in connector distribution"
    executable.chmod(0o700)
    return str(executable)


def wait_for(fd, marker):
    deadline = time.monotonic() + 20
    buf = b""
    while time.monotonic() < deadline and len(buf) < 16384:
        if select.select([fd], [], [], .25)[0]:
            buf += os.read(fd, 2048)
            if marker in buf:
                return buf
    raise AssertionError("Connector prompt did not arrive")


def stop(process):
    process.terminate()
    try:
        process.wait(10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def exercise(wp, owner, connector, env):
    wp.request("setup/claim", body=dict(code=owner, name="Trial"), status=201)
    _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    exercise_link(wp, reader, connector, env)
    return reader


def exercise_link(wp, reader, connector, env):
    settings, _ = wp.request("me/intelligence", session=reader)
    assert settings["pairingAvailable"]
    cancelled, _ = wp.request("intelligence/pairings", session=reader, method="POST")
    wp.request("intelligence/pairings/cancel", body={"code": cancelled["code"]}, session=reader, status=204)
    wp.request("intelligence/runtime/offer", body={"id": cancelled["code"]}, status=409)
    link, _ = wp.request("intelligence/pairings", session=reader, method="POST")
    master, slave = pty.openpty()
    cli = subprocess.Popen([connector, "--demo", wp.origin], stdin=slave, stdout=slave, stderr=slave, env=env)
    try:
        wait_for(master, b"Code from Settings")
        os.write(master, link["code"].encode() + b"\n")
        message = wait_for(master, b"same code")
        state, _ = wp.request("intelligence/pairings", session=reader)
        assert state["confirmation"].encode() in message
        device, _ = wp.request("intelligence/pairings/confirm", session=reader,
                               body=dict(code=link["code"], confirmation=state["confirmation"]))
        wait_for(master, b"Linked for this session")
        for _ in range(30):
            if wp.request("me/intelligence/devices", session=reader)[0][0]["online"]:
                break
            time.sleep(.1)
        else:
            raise AssertionError("Connector did not check in")
        for decision, expected in [(b"n", "declined"), (b"y", "completed")]:
            operation = str(uuid4())
            wp.request("intelligence/demo", body=dict(operation=operation, device=device["id"]), session=reader)
            wait_for(master, b"Allow this request once?")
            os.write(master, decision + b"\n")
            for _ in range(50):
                result, _ = wp.request("intelligence/operations/" + operation, session=reader)
                if result["status"] == expected:
                    break
                time.sleep(.1)
            assert result["status"] == expected
            assert bool(result.get("answer")) == (decision == b"y")
        wp.request("me/intelligence/devices/" + device["id"], method="DELETE", session=reader, status=204)
        assert wp.request("me/intelligence/devices", session=reader)[0] == []
        wp.request("intelligence/runtime/challenge", body={"id": device["id"]}, status=409)
    finally:
        stop(cli)
        os.close(master)
        os.close(slave)


def synthetic_reading(state, *, note_trial=False, open_book=None, in_context=False, text=STORY, note_text=None, prepare_only=False):
    """Seed only this test's new, single-reader database with one confirmed passage."""
    book, edition = str(uuid4()), str(uuid4())
    start, chapter = 0, text
    quote = text.split(". ", 1)[0] + "." if note_trial else text
    body = note_text or ("Who has the iron key?\n\nMara left it with Jory.\n\n#flashcard" if note_trial else
            "Who agreed to keep the lantern lit?\n\nJory promised to keep it lit until morning.\n\n#flashcard")
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(reader, source)] = db.execute("SELECT id,connection_id FROM library_reader").fetchall()
        db.execute("INSERT INTO library_series(id) VALUES(?)", (book,))
        db.execute("INSERT INTO library_copy(id,work_id,connection_id,upstream_series,link,linked_at) VALUES(?,?,?,'1','origin',0)",
                   (book, book, source))
        if open_book is not None:
            db.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
                         VALUES(?,1,1,'The Lantern','lantern','2026-01-01','2026-01-01',1,1)""", (source,))
            db.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,added_at)
                         VALUES(?,'1','1',?,?,1,'The Lantern','lantern','2026-01-01')""", (source,book,book))
            db.commit()
            edition = open_book(book)["editionId"]
            if prepare_only:
                return book
            [(href, chapter)] = db.execute("SELECT href, text FROM reading_resource WHERE edition_id=?", (edition,)).fetchall()
            assert href == "a.xhtml"
            if in_context:
                assert chapter.count(text) == 1
                start = chapter.index(text)
                assert start > 0 and start + len(text) < len(chapter)
            else:
                assert chapter == text
        else:
            db.execute("INSERT INTO reading_edition VALUES(?,?,'source','text-v1')", (edition, book))
            db.execute("INSERT INTO reading_resource VALUES(?,'a.xhtml',?,'hash')", (edition, text))
            db.execute("INSERT INTO reading_block VALUES(?,'b','a.xhtml',0,0,?,'hash')", (edition, len(text)))
        db.execute("INSERT INTO confirmed_reading_range VALUES(?,?,'a.xhtml',0,?)", (reader, edition, len(chapter)))
        db.execute("""INSERT INTO reader_note(id, principal_id, book_id, edition_id, href,
            start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES(?,?,?,?,'a.xhtml',?,?,?,?,1,1,1)""",
                   (str(uuid4()), reader, book, edition, start, start + len(quote), quote, body))
    return book


def abandon_jobs(state, book):
    """Seed a crash snapshot after stopping the disposable server. No provider is installed at restart."""
    owner, batch, study, chapter = (str(uuid4()) for _ in range(4))
    now = int(time.time())
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        db.execute("PRAGMA foreign_keys=ON")
        [(source, edition)] = db.execute("""SELECT b.connection_id,e.id FROM library_copy b
            JOIN reading_edition e ON e.series_id=b.work_id WHERE b.work_id=?""", (book,)).fetchall()
        db.execute("""INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
            VALUES(?,?,987654,'Offline fixture',X'00',1)""", (owner, source))
        db.execute("""INSERT INTO study_prompt_job(id,principal_id,owner_session,edition_id,href,profile,operation,
            state,expires_at,lease_until,fence,created_at,scheduled_at)
            VALUES(?,?,zeroblob(32),?,'a.xhtml','removed','study','running',?,?,'old-study',?,?)""",
            (study, owner, edition, now + 900, now - 1, now - 1500, now - 1400))
        db.execute("""INSERT INTO metadata_batch(id,principal_id,operation_id,request_hash,recipe,language,
            visibility,provider_profile,created_at) VALUES(?,?,'test','fixture','chapter_summary','en',
            'private','removed',?)""", (batch, owner, now - 1500))
        db.execute("""INSERT INTO metadata_job(id,batch_id,principal_id,series_id,edition_id,recipe,language,
            visibility,provider_profile,state,fence,lease_until,created_at,updated_at)
            VALUES(?,?,?,?,?,'chapter_summary','en','private','removed','running','old-chapter',?,?,?)""",
            (chapter, batch, owner, book, edition, now - 1, now - 1500, now - 1400))
        db.executemany("""INSERT INTO ai_operation VALUES(?,?,?,?,'removed','local',?,?,?)""", [
            (owner, study, book, "study_prompt", "started", now - 1400, None),
            (owner, chapter, book, "chapter_summary", "started", now - 1400, None),
            (owner, str(uuid4()), book, "explain", "completed", now - 1500, now - 1498),
        ])
    return owner


def check_source_study(wp, reader, book):
    """Disabling a provider must leave saved evidence and study without a model usable."""
    path = f"books/{book}/intelligence/"
    before = wp.request("me/intelligence/usage", session=reader)[0]
    for mode in ("recap", "quiz"):
        plan, _ = wp.request(path + "prepare", body={"mode": mode, "operationId": str(uuid4())}, session=reader)
        assert plan["task"] == mode and plan["destination"] == "source"
        run = {key: plan[key] for key in ("operationId", "preparationId")}
        stream, headers = wp.request(path + "run", body=run, session=reader, binary=True)
        assert "no-store" in headers["cache-control"]
        answer = json.loads(stream.splitlines()[-1])
        assert answer["mode"] == mode and answer["sources"]
        for source in answer["sources"]:
            assert source["href"] == "a.xhtml"
            assert 0 <= source["start"] < source["end"] <= len(STORY)
            assert STORY[source["start"]:source["end"]] == source["quote"]
        parts = answer["questions" if mode == "quiz" else "blocks"]
        assert parts and all(not part.get("ai") for part in parts)
        for part in parts:
            refs = [part["source"]] if mode == "quiz" else part["sources"]
            assert refs and all(0 <= ref < len(answer["sources"]) for ref in refs)
    assert wp.request("me/intelligence/usage", session=reader)[0] == before
    print("Rollback passed • source-only recap and quiz, exact passage references, no new usage entries")


def check_abandoned_jobs(state, owner):
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db:
        for _ in range(50):
            rows = db.execute("""SELECT task,state,model,finished_at IS NOT NULL FROM ai_operation
                WHERE principal_id=? ORDER BY task""", (owner,)).fetchall()
            if all(row[-1] for row in rows):
                break
            time.sleep(.1)
        assert rows == [("chapter_summary", "unknown", "removed", 1), ("explain", "completed", "removed", 1),
                        ("study_prompt", "unknown", "removed", 1)]
        for table, status in [("study_prompt_job", "failed"), ("metadata_job", "blocked")]:
            assert db.execute(f"SELECT state,reason,fence FROM {table} WHERE principal_id=?", (owner,)).fetchall() == [
                (status, "provider_outcome_unknown", None)]
        assert db.execute("SELECT count(*) FROM enrichment_field_revision WHERE owner_principal_id=?", (owner,)).fetchone() == (0,)
    print("Restart passed • removed model, two abandoned claims, no replay, completed receipt preserved")


def check_trial(wp, reader, connector, env, page=None, output=None):
    """Exercise the test-only, provider-free JVM fixture. No live lab, keyring or sign-in."""
    classes = ROOT / "apps/connector/build/classes/kotlin/test"
    assert (classes / "wordperch/connector/ReaderFixture.class").is_file(), "Build :apps:connector:testClasses"
    cp = os.pathsep.join((str(classes), str(Path(connector).parents[1] / "lib/*")))
    assert wp.request("me/intelligence", session=reader)[0]["planTrialAvailable"]
    link, _ = wp.request("intelligence/pairings", session=reader, method="POST")
    master, slave = pty.openpty()
    command = ["java", "-cp", cp, "wordperch.connector.ReaderFixture", wp.origin]
    if page is None:
        command.append("--full")  # Exercise the catalog limit with multi-byte titles over real HTTP.
    cli = subprocess.Popen(command,
                           stdin=slave, stdout=slave, stderr=slave, env=env)
    kind = "chatgpt-fixture"

    def capture(step, pause=600):
        page.wait_for_timeout(pause)
        page.screenshot(path=str(output / ("plan-" + step + ".png")))

    try:
        wait_for(master, b"Code from Settings")
        os.write(master, link["code"].encode() + b"\n")
        message = wait_for(master, b"same code")
        state, _ = wp.request("intelligence/pairings", session=reader)
        assert state["kind"] == kind and state["confirmation"].encode() in message
        linked, _ = wp.request("intelligence/pairings/confirm", session=reader,
                               body=dict(code=link["code"], confirmation=state["confirmation"]))
        wait_for(master, b"Models ready.")
        [device] = wp.request("me/intelligence/devices", session=reader)[0]
        assert linked["id"] == device["id"] and linked["kind"] == device["kind"] == kind
        assert len(device["choices"]) == (32 if page is None else 2)
        assert [item["label"] for item in device["choices"][:2]] == ["Sample A", "Sample B"]
        if page is None:
            assert device["choices"][-1]["label"] == "書" * 98 + "32"
        fields = dict(device=device["id"], model=device["choices"][1]["id"], kind=kind)
        wp.request("intelligence/plan-trial", session=reader, body=dict(fields, operation=str(uuid4()), kind="chatgpt-lab"), status=409)
        if page:
            capture("ready", 3800)
            page.mouse.click(570, 238)
            capture("choices")
            page.mouse.click(535, 485)
            capture("selected")
            with page.expect_response(lambda r: r.url.endswith("/api/v2/intelligence/plan-trial"), timeout=4000) as action:
                page.mouse.click(532, 406)
            assert action.value.ok
            submitted = action.value.request.post_data_json
            assert submitted == dict(fields, operation=submitted["operation"])
            capture("pending")
        else:
            submitted = dict(fields, operation=str(uuid4()))
            wp.request("intelligence/plan-trial", session=reader, body=submitted)
        approval = wait_for(master, b"Type EXPLAIN")
        assert b"Sample B" in approval and b"Mara left the old iron key with Jory by the river." in approval
        os.write(master, b"EXPLAIN\n")
        assert cli.wait(12) == 0
        result, _ = wp.request("intelligence/operations/" + submitted["operation"], session=reader)
        assert result["status"] == "completed" and result["kind"] == kind and result["model"] == "Sample B"
        assert result["answer"] == "Mara left the key in Jory’s care by the river."
        assert wp.request("intelligence/plan-trial", session=reader, body=submitted)[0] == result
        wp.request("intelligence/plan-trial", session=reader, body=dict(fields, operation=str(uuid4())), status=409)
        if page:
            capture("answer", 2600)
        wp.request("me/intelligence/devices/" + linked["id"], method="DELETE", session=reader, status=204)
        assert not wp.request("me/intelligence/devices", session=reader)[0]
        print("Simulated plan trial passed • session-bound catalog, second model, explicit approval, answer, no replay")
    finally:
        stop(cli)
        os.close(master)
        os.close(slave)


def reveal_card(wp, tab, selected):
    tab.set_viewport_size(dict(width=402, height=874))
    # Simulate two different filtered decks. The note, revision and schedule come from SQLite.
    def select_card(route):
        response = route.fetch()
        data = response.json()
        data["notes"] = [n for n in data["notes"] if n["review"]["id"] == selected["review"]["id"]]
        assert len(data["notes"]) == 1
        route.fulfill(response=response, json=data)
    tab.route("**/api/v2/notebook", select_card)
    with tab.expect_response(lambda r: r.url.endswith("/api/v2/notebook")):
        tab.goto(wp.origin + "/reader/#/notebook")
    tab.wait_for_timeout(1000)
    tab.mouse.click(228, 43)
    tab.wait_for_timeout(550)
    tab.mouse.click(200, 827)
    tab.wait_for_timeout(550)


def check_tabs(wp, reader, context, state, errors, *, web_locks):
    """Race two independent Wasm instances over real storage and the real review endpoint."""
    with closing(sqlite3.connect(state / "wordperch.sqlite3")) as db, db:
        [row] = db.execute("""SELECT principal_id, book_id, edition_id, href, start_offset, end_offset, quote
                              FROM reader_note ORDER BY created_at LIMIT 1""").fetchall()
        for index in range(2):
            db.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,
                quote,body,chapter,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,1,2,2)""",
                       (str(uuid4()), *row, f"Which river {index if web_locks else index + 2}?\n\nThe river by the key.\n\n#flashcard"))
    owner = row[0]
    notes = wp.request("notebook", session=reader)[0]["notes"]
    due = [n for n in notes if n["review"]["due"]]
    assert len(due) == 2
    target = "**/api/v2/notebook/review"
    aborted = []
    def unavailable(route):
        aborted.append(route.request.post_data_json)
        route.abort()
    context.route(target, unavailable)
    views = []
    for selected in due:
        tab = context.new_page()
        tab.set_default_timeout(15000)
        views.append(tab)
        tab.on("pageerror", lambda error: errors.append(error.name))
        tab.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        if not web_locks:
            tab.add_init_script("""Object.defineProperty(navigator, 'locks', {value: undefined});
                const transact = IDBDatabase.prototype.transaction;
                window.writes = 0;
                IDBDatabase.prototype.transaction = function(store, mode, ...args) {
                    if (this.name === 'wordperch.offline.lock' && mode === 'readwrite') window.writes++;
                    return transact.call(this, store, mode, ...args);
                };""")
        reveal_card(wp, tab, selected)
    a, b = views
    # Synchronize both writers to start with an empty queue, then release them together.
    if web_locks:
        a.evaluate("""() => new Promise(ready => { navigator.locks.request('wordperch.offline', () =>
            new Promise(release => { window.unlock = release; ready(); })); })""")
    else:
        # Hold a real transaction until both browser instances have asked for a turn.
        a.evaluate("""() => new Promise((ready, reject) => {
            const request = indexedDB.open('wordperch.offline.lock', 1);
            request.onupgradeneeded = () => request.result.createObjectStore('lock');
            request.onerror = reject;
            request.onsuccess = () => {
                const db = request.result;
                const tx = db.transaction('lock', 'readwrite');
                const store = tx.objectStore('lock');
                const deadline = performance.now() + 6000;
                window.unlock = () => { window.released = true; };
                const hold = () => {
                    if (!window.released && performance.now() < deadline) store.get('hold').onsuccess = hold;
                };
                tx.oncomplete = () => db.close();
                hold();
                ready();
            };
        })""")
        for tab in views:
            tab.evaluate("window.writes = 0")
    a.mouse.click(301, 827)
    b.mouse.click(92, 827)
    if web_locks:
        a.wait_for_function("""async () => (await navigator.locks.query()).pending.filter(
            lock => lock.name === 'wordperch.offline').length >= 2""")
    else:
        for tab in views:
            tab.wait_for_function("window.writes > 0", timeout=2600)
            assert not tab.evaluate("Object.keys(localStorage).some(k => k.startsWith('wordperch.cards.waiting.'))")
    # An exclusive lock need not make another renderer's localStorage writes visible yet.
    # Force both tabs to see an older sequence once, while the real transaction is held.
    for tab in views:
        tab.evaluate("""() => {
            const marker = 'wordperch.offline.sequence';
            if (!(Number(localStorage.getItem(marker)) > 0)) throw Error('Missing queue sequence');
            const read = Storage.prototype.getItem;
            const write = Storage.prototype.setItem;
            window.sequenceReads = 0;
            window.staleWrite = false;
            Storage.prototype.getItem = function(key) {
                if (key === marker && ++window.sequenceReads === 1) return '0';
                return read.call(this, key);
            };
            Storage.prototype.setItem = function(key, value) {
                if (key.startsWith('wordperch.cards.waiting.') && window.sequenceReads < 2)
                    window.staleWrite = true;
                return write.call(this, key, value);
            };
        }""")
    a.evaluate("() => window.unlock()")
    key = "wordperch.cards.waiting." + wp.origin + ".reader." + owner
    for tab in views:
        tab.wait_for_function("""key => JSON.parse(localStorage.getItem(key) || '[]').length === 2""", arg=key, polling=50)
        assert tab.evaluate("window.sequenceReads >= 2 && !window.staleWrite")
    operations = a.evaluate("key => JSON.parse(localStorage.getItem(key))", key)
    assert {x["reviewId"]: x["recalled"] for x in operations} == {due[0]["review"]["id"]: True, due[1]["review"]["id"]: False}
    assert all(set(x) == {"reviewId", "revision", "operationId", "recalled"} for x in operations)
    assert len({x["operationId"] for x in operations}) == 2
    a.wait_for_timeout(900)
    assert aborted
    assert all(n["review"]["due"] for n in wp.request("notebook", session=reader)[0]["notes"]
               if n["review"]["id"] in {op["reviewId"] for op in operations})
    for op in operations:
        wp.request("notebook/review", body=op, session=reader, status=403,
                   extra_headers={"X-WordPerch-Reader": "another-reader"})
    a.close()
    # Keep the same origin and storage. Switch the actual session cookie while both
    # grades are still pending, and restore service under the other reader first.
    notebook = b.url
    b.goto(wp.origin + "/api/v2/setup/status")
    b.unroute("**/api/v2/notebook")
    _, second = wp.request("auth/kavita", body={"key": "synthetic-other"})
    assert second != reader and wp.request("notebook", session=second)[0]["notes"] == []
    def switch(session):
        name, value = session.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
    context.unroute(target, unavailable)
    sent = []
    b.on("response", lambda r: sent.append(r.request) if r.url.endswith("/notebook/review") else None)
    switch(second)
    with b.expect_response("**/api/v2/notebook") as other:
        b.goto(notebook)
    assert other.value.json()["notes"] == []
    b.wait_for_timeout(1600)
    assert not sent and b.evaluate("key => JSON.parse(localStorage.getItem(key))", key) == operations
    b.goto(wp.origin + "/api/v2/setup/status")
    switch(reader)
    b.goto(notebook)
    b.wait_for_function("key => !localStorage.getItem(key)", arg=key)
    assert [request.post_data_json for request in sent] == operations
    assert all(request.headers["x-wordperch-reader"] == owner for request in sent)
    current = {n["review"]["id"]: n["review"] for n in wp.request("notebook", session=reader)[0]["notes"]}
    for op in operations:
        item = current[op["reviewId"]]
        assert item["revision"] == 1 and item["streak"] == int(op["recalled"]) and not item["due"]
    b.close()
    print("Two Wasm tabs passed •", "Web Locks" if web_locks else "IndexedDB",
          "• concurrent offline grades, account switch, owner return, two acknowledged revisions")


def check_edits(wp, reader, context, book, errors, output):
    """Race a phone draft with two edits and confirm only the visible revision can be replaced."""
    original = wp.request("notebook", session=reader)[0]["notes"][0]
    note = original["id"]
    endpoint = "notes/" + note
    mine = "I think the key is a sign of trust."

    def elsewhere(body, revision):
        changed, _ = wp.request(endpoint, method="PATCH", session=reader, body=dict(body=body, expectedRevision=revision))
        assert changed["revision"] == revision + 1 and changed["body"] == body

    elsewhere("Mara leaves an iron key by the river.", original["revision"])
    initial = original["revision"] + 1
    page = context.new_page()
    page.on("pageerror", lambda error: errors.append(error.name))
    page.set_default_timeout(12000)
    page.set_viewport_size(dict(width=402, height=874))

    def capture(name):
        page.wait_for_timeout(600)
        page.screenshot(path=str(output / ("edit-" + name + ".png")))

    with page.expect_response("**/api/v2/notebook") as seen:
        page.goto(wp.origin + "/reader/#/notebook")
    assert seen.value.json()["notes"][0]["id"] == note
    page.wait_for_timeout(1100)
    page.mouse.click(160, 272)
    page.wait_for_timeout(600)
    page.mouse.click(357, 33)
    page.wait_for_timeout(700)
    page.keyboard.press("Home")
    page.keyboard.press("Shift+End")
    page.wait_for_timeout(200)
    page.keyboard.type(mine, delay=55)
    page.wait_for_timeout(300)

    # Chromium can evict a failed PATCH body as the Wasm client refreshes.
    # Forward the real loopback response unchanged and inspect it before delivery.
    edits = []

    def forward_edit(route):
        response = route.fetch(max_redirects=0)
        edits.append(response.json())
        route.fulfill(response=response)

    page.route(wp.origin + "/api/v2/" + endpoint, forward_edit)

    def save(y, revision, status):
        before = len(edits)
        with page.expect_response("**/api/v2/" + endpoint) as change:
            page.mouse.click(110, y)
        assert len(edits) == before + 1
        assert change.value.status == status
        assert change.value.request.headers.get("x-wordperch-reader")
        assert change.value.request.post_data_json == dict(body=mine, expectedRevision=revision)
        if status == 409:
            assert edits[-1]["code"] == "note_changed"
        else:
            assert edits[-1]["revision"] == revision + 1

    elsewhere("Jory has promised to keep the light on.", initial)
    save(398, initial, 409)
    capture("compare")
    page.keyboard.press("Escape")
    capture("draft")
    save(398, initial, 409)
    page.wait_for_timeout(600)
    elsewhere("The light must stay on until morning.", initial + 1)
    save(517, initial + 1, 409)
    capture("updated")
    with page.expect_response("**/api/v2/notebook") as refreshed:
        save(490, initial + 2, 200)
    saved = next(n for n in refreshed.value.json()["notes"] if n["id"] == note)
    assert saved["body"] == mine and saved["revision"] == initial + 3 and saved["bookId"] == book
    capture("saved")

    # Keeping the other version should just reload it, without another mutation.
    page.mouse.click(357, 33)
    page.wait_for_timeout(700)
    page.keyboard.press("Home")
    page.keyboard.press("Shift+End")
    page.wait_for_timeout(200)
    mine = "A second thought."
    page.keyboard.type(mine, delay=55)
    page.wait_for_timeout(300)
    synced = "The lantern is still lit."
    elsewhere(synced, initial + 3)
    save(398, initial + 3, 409)
    page.wait_for_timeout(650)
    mutations = []
    page.on("request", lambda request: mutations.append(request.method) if request.url.endswith("/" + endpoint) else None)
    with page.expect_response("**/api/v2/notebook") as refreshed:
        page.mouse.click(289, 490)
    kept = next(n for n in refreshed.value.json()["notes"] if n["id"] == note)
    assert not mutations and kept["body"] == synced and kept["revision"] == initial + 4
    page.close()
    print("Wasm edits passed • draft survived Escape, rechecked a racing edit, saved the chosen version once")


def check_edit_tabs(wp, reader, context, errors, output, *, peer=None):
    """Keep both offline drafts visible. Reconnect the same two editors against one revision."""
    base = wp.request("notebook", session=reader)[0]["notes"][0]
    assert base["body"] == "The lantern is still lit."
    target = wp.origin + "/api/v2/notes/" + base["id"]
    drafts = ["The river is near.", "Jory has the key."]
    tabs = []
    def drop(route):
        route.abort()
    for index, draft in enumerate(drafts):
        tab = (peer if index and peer else context).new_page()
        tab.route(target, drop)
        tab.set_default_timeout(12000)
        tab.on("pageerror", lambda err: errors.append(err.name))
        tab.set_viewport_size(dict(width=402, height=874))
        with tab.expect_response("**/api/v2/notebook") as notebook:
            tab.goto(wp.origin + "/reader/#/notebook")
        assert notebook.value.json()["notes"][0]["revision"] == base["revision"]
        tab.wait_for_timeout(1100)
        tab.mouse.click(160, 272)
        tab.wait_for_timeout(610)
        tab.mouse.click(357, 33)
        tab.wait_for_timeout(720)
        tab.keyboard.press("Home")
        tab.keyboard.press("Shift+End")
        tab.wait_for_timeout(200)
        tab.keyboard.type(draft, delay=45)
        tab.wait_for_timeout(300)
        with tab.expect_request(target) as lost:
            tab.mouse.click(110, 398)
        assert lost.value.post_data_json == dict(body=draft, expectedRevision=base["revision"])
        tab.wait_for_timeout(680)
        tab.screenshot(path=str(output / f"edit-offline-{index}.png"))
        tabs.append(tab)
    assert wp.request("notebook", session=reader)[0]["notes"][0]["body"] == base["body"]
    for tab in tabs:
        tab.unroute(target, drop)
    for index, tab in enumerate(tabs):
        with tab.expect_response(target) as retry:
            tab.mouse.click(110, 432)
        assert retry.value.request.post_data_json == dict(body=drafts[index], expectedRevision=base["revision"])
        assert retry.value.status == (200 if index == 0 else 409)
        tab.wait_for_timeout(750)
    first, second = tabs
    second.screenshot(path=str(output / "edit-two-tabs.png"))
    with second.expect_response(target) as chosen:
        second.mouse.click(110, 490)
    assert chosen.value.ok and chosen.value.request.post_data_json == dict(
        body=drafts[1], expectedRevision=base["revision"] + 1)
    final = wp.request("notebook", session=reader)[0]["notes"][0]
    assert final["id"] == base["id"] and final["body"] == drafts[1] and final["revision"] == base["revision"] + 2
    first.close()
    second.close()
    print("Two Wasm editors passed • retained both offline drafts, checked the conflict and the exact chosen revision")


def check_activity(wp, page, output, book, database):
    """A status refresh reads only receipts. No prompt or real model is involved."""
    endpoint = wp.origin + "/api/v2/me/intelligence/usage"
    active, uncertain = str(uuid4()), str(uuid4())
    plan = str(uuid4())
    recent = [str(uuid4()) for _ in range(21)]
    with closing(sqlite3.connect(database / "wordperch.sqlite3")) as db, db:
        [(owner,)] = db.execute("SELECT id FROM library_reader").fetchall()
        now = int(time.time())
        db.executemany("""INSERT INTO ai_operation VALUES(?,?,?,?,'Sample model','local',?,?,?)""", [
            (owner, active, book, "study_prompt", "started", now, None),
            (owner, uncertain, book, "chapter_summary", "unknown", now - 3600, now - 3598),
        ])
        db.execute("""INSERT INTO ai_operation VALUES(?,?,?,'explain','Plan model','openai','unknown',?,?)""",
                   (owner, plan, book, now - 86400, now - 86399))
        db.executemany("""INSERT INTO ai_operation VALUES(?,?,?,'recap','Sample model','local','completed',?,?)""",
                       [(owner, item, book, now - 7200, now - 7199) for item in recent])

    # Read the no-store body before delivering it. Chromium can discard the body after delivery.
    snapshots = []
    def observe(route):
        response = route.fetch(max_redirects=0)
        snapshots.append(response.json())
        route.fulfill(response=response)
    page.route(endpoint, observe)

    def read(response, expected):
        assert response.ok and "no-store" in response.headers.get("cache-control", "")
        data = snapshots[-1]
        assert [r["state"] for r in data] == [expected, "unknown"] + ["completed"] * 18 + ["unknown"]
        assert [r["id"] for r in data if r["destination"] == "openai"] == [plan]
        assert not any(word in json.dumps(data) for word in (book, "Mara", "Jory"))

    with page.expect_response(endpoint) as opened:
        page.get_by_role("button", name="Recent activity").click(force=True)
    read(opened.value, "started")
    page.wait_for_timeout(550)
    page.screenshot(path=str(output / "activity-live.png"))
    with page.expect_response(endpoint, timeout=10500) as refreshed:
        with closing(sqlite3.connect(database / "wordperch.sqlite3")) as db, db:
            db.execute("UPDATE ai_operation SET state='cancelled',finished_at=unixepoch() WHERE id=?", (active,))
    read(refreshed.value, "cancelled")
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "activity-settled.png"))
    manage = page.get_by_role("button", name="Manage usage")
    for width, height in [(1440, 900), (820, 1180), (844, 390), (390, 844)]:
        page.set_viewport_size(dict(width=width, height=height))
        page.wait_for_timeout(600)
        manage.wait_for()
        page.screenshot(path=str(output / f"activity-{width}.png"))
    outgoing = []
    def intercept(route):
        request = route.request
        outgoing.append((request.url, request.method, request.headers.get("referer", ""), request.post_data))
        route.abort()
    page.context.route("https://chatgpt.com/**", intercept)
    # Follow Compose focus through Back to Manage usage. The accessibility mirror is behind the canvas.
    for _ in range(2):
        page.keyboard.press("Tab")
        page.wait_for_timeout(200)
    page.screenshot(path=str(output / "activity-focused.png"))
    with page.context.expect_event("requestfailed", predicate=lambda r: r.url.startswith("https://chatgpt.com/"), timeout=5000):
        page.keyboard.press("Enter")
    assert outgoing == [("https://chatgpt.com/settings/usage", "GET", "", None)]
    page.context.unroute("https://chatgpt.com/**", intercept)
    page.bring_to_front()
    page.set_viewport_size(dict(width=1440, height=900))
    page.wait_for_timeout(600)
    with page.expect_response("**/api/v2/me/intelligence"):
        page.keyboard.press("Escape")
    page.wait_for_timeout(800)
    page.route(endpoint, lambda route: route.fulfill(status=503, json={"code": "storage_unavailable"}), times=1)
    with page.expect_response(endpoint) as down:
        page.get_by_role("button", name="Recent activity Review usage").click(force=True)
    assert down.value.status == 503
    page.wait_for_timeout(550)
    page.screenshot(path=str(output / "activity-unavailable.png"))
    with closing(sqlite3.connect(database / "wordperch.sqlite3")) as db, db:
        db.executemany("DELETE FROM ai_operation WHERE principal_id=? AND id=?",
                       [(owner, item) for item in (active, uncertain, plan, *recent)])
    with page.expect_response(endpoint) as retry:
        page.mouse.click(989, 223)
    assert retry.value.ok and snapshots[-1] == []
    page.unroute(endpoint, observe)
    page.wait_for_timeout(500)
    page.screenshot(path=str(output / "activity-cleared.png"))
    with page.expect_response("**/api/v2/me/intelligence"):
        page.keyboard.press("Escape")
    page.wait_for_timeout(800)


def check_browser(wp, reader, output, book, database, fixture=None):
    """Optional Wasm test. Use the synthetic loopback server and an isolated browser profile."""
    from playwright.sync_api import sync_playwright
    output.mkdir(parents=True, exist_ok=True)
    screens = [("web", 1440, 900), ("phone", 402, 874), ("tablet", 1194, 834),
               ("phone-landscape", 874, 402), ("wide", 1920, 1080)]
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        context = browser.new_context(service_workers="block")
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors = []
        page.on("pageerror", lambda error: errors.append(error.name))
        settings = wp.origin + "/reader/#/settings/intelligence"
        for profile, width, height in screens:
            page.set_viewport_size(dict(width=width, height=height))
            if profile == "web":
                with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence")) as response:
                    page.goto(settings)
                assert response.value.status == 200
            else:
                page.goto(settings)
            page.wait_for_selector("canvas")
            page.wait_for_timeout(1500)
            assert page.url == settings
            page.screenshot(path=str(output / (profile + ".png")))
        page.set_viewport_size(dict(width=1440, height=900))
        page.goto(wp.origin + "/reader/#/settings/privacy")
        page.wait_for_timeout(800)
        assert page.url.endswith("#/settings/privacy")
        with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence")) as back:
            page.goto(settings)
        assert back.value.ok
        page.wait_for_timeout(800)
        if fixture:
            check_activity(wp, page, output, book, database)
        with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence/devices")) as devices:
            page.get_by_role("button", name="Personal connections" if fixture else "Try the connector").click(force=True)
        assert devices.value.ok
        page.wait_for_timeout(500)
        page.screenshot(path=str(output / "connector.png"))
        if fixture:
            check_trial(wp, reader, *fixture, page, output)
        with page.expect_response(lambda r: r.url.endswith("/api/v2/me/intelligence")) as returned:
            page.keyboard.press("Escape")
        assert returned.value.ok
        # Service workers are disabled here. Assert that the real Wasm client only sends
        # opaque identifiers in the second step, and the server never invokes a model.
        page.set_default_timeout(12000)
        endpoint = f"/api/v2/books/{book}/intelligence"
        for task, width, height in [("Recap", 1440, 900), ("Quiz", 402, 874)]:
            page.set_viewport_size(dict(width=width, height=height))
            with page.expect_response(lambda r: r.url.endswith(endpoint + "/prepare")) as prep, \
                    page.expect_response(lambda r: r.url.endswith(endpoint + "/run")) as run:
                page.goto(f"{wp.origin}/reader/#/ask/{book}/{task}")
                if task == "Recap":
                    page.get_by_role("button", name="Recap", exact=True).click(force=True)
            assert prep.value.ok and run.value.ok
            assert "no-store" in prep.value.headers["cache-control"] and "no-store" in run.value.headers["cache-control"]
            plan = prep.value.json()
            assert plan["destination"] == "source" and plan["task"] == task.lower()
            assert run.value.request.post_data_json == {k: plan[k] for k in ("operationId", "preparationId")}
            page.wait_for_timeout(1200)
            page.screenshot(path=str(output / ("source-" + task.lower() + ".png")))
            state, _ = wp.request("intelligence/operations/" + plan["operationId"], session=reader)
            assert state == {"operation": plan["operationId"], "status": "completed"}, state["status"]
            # Chromium can discard a consumed no-store stream. Rejoin the completed operation
            # over HTTP with the same session to verify the exact terminal frame.
            frames, _ = wp.request(f"books/{book}/intelligence/run", body=run.value.request.post_data_json,
                                   session=reader, binary=True)
            final = json.loads(frames.splitlines()[-1])
            assert final["mode"] == task.lower() and final["sources"]
            assert final["questions" if task == "Quiz" else "blocks"]
        # Disconnect only the review endpoint. Restart the Wasm app before the pending
        # self-grade can be delivered. No book content should be staged for synchronization.
        page.set_viewport_size(dict(width=402, height=874))
        with page.expect_response(lambda r: r.url.endswith("/api/v2/notebook")) as notebook:
            page.goto(wp.origin + "/reader/#/notebook")
        card = notebook.value.json()["notes"][0]["review"]
        assert card["due"] and card["revision"] == 0
        page.wait_for_timeout(900)
        page.screenshot(path=str(output / "cards-due.png"))
        page.mouse.click(228, 43)
        page.wait_for_timeout(500)
        page.screenshot(path=str(output / "cards-prompt.png"))
        page.mouse.click(201, 827)
        page.wait_for_timeout(550)
        page.screenshot(path=str(output / "cards-answer.png"))
        target = "**/api/v2/notebook/review"
        page.route(target, lambda route: route.abort())
        # Simulate a LAN browser without Web Locks and a device refusing the first write.
        no_locks = "Object.defineProperty(navigator, 'locks', {value: undefined})"
        page.add_init_script(no_locks)
        page.evaluate(no_locks)
        page.evaluate("""() => {
            const original = Storage.prototype.setItem;
            Storage.prototype.setItem = function (key, value) {
                if (key.startsWith('wordperch.cards.waiting.')) {
                    Storage.prototype.setItem = original;
                    window.writeFailed = true;
                    throw new DOMException("Simulated quota", "QuotaExceededError");
                }
                return original.call(this, key, value);
            };
        }""")
        page.mouse.click(301, 827)
        page.wait_for_function("() => window.writeFailed === true")
        page.wait_for_timeout(400)
        assert page.evaluate("() => !Object.keys(localStorage).some(k => k.startsWith('wordperch.cards.waiting.'))")
        assert page.evaluate("async () => (await indexedDB.databases()).some(db => db.name === 'wordperch.offline.lock')")
        page.screenshot(path=str(output / "cards-storage.png"))
        with page.expect_request(target) as dropped:
            page.mouse.click(301, 827)
        lost = dropped.value.post_data_json
        assert set(lost) == {"reviewId", "revision", "recalled", "operationId"}
        assert lost["reviewId"] == card["id"] and lost["recalled"]
        page.wait_for_timeout(500)
        page.screenshot(path=str(output / "cards-offline.png"))
        pending = page.evaluate("""() => Object.keys(localStorage).filter(k => k.startsWith(
            "wordperch.cards.waiting.")).map(k => JSON.parse(localStorage.getItem(k)))""")
        assert pending == [[lost]]
        assert wp.request("notebook", session=reader)[0]["notes"][0]["review"] == card
        # Unload the offline instance before enabling the network. Otherwise its retry
        # can win the race against navigation and leave Chromium with no response body.
        previous = page.url
        page.goto(wp.origin + "/api/v2/setup/status")
        page.unroute(target)
        # Capture the server's exact acknowledgement before Chromium can discard
        # a consumed no-store body. Forward it unchanged to the real offline queue.
        acknowledgements = []

        def capture_review(route):
            response = route.fetch(max_redirects=0)
            acknowledgements.append(response.json())
            route.fulfill(response=response)

        page.route(target, capture_review, times=1)
        with page.expect_response(target) as synced:
            page.goto(previous)
        assert synced.value.ok and synced.value.request.post_data_json == lost
        review, = acknowledgements
        assert review["revision"] == 1 and not review["due"]
        page.wait_for_function("""() => !Object.keys(localStorage).some(k => k.startsWith("wordperch.cards.waiting."))""")
        assert wp.request("notebook/review", body=lost, session=reader)[0] == review
        wp.request("notebook/review", body=dict(lost, operationId=str(uuid4())), session=reader, status=409)
        assert wp.request("notebook", session=reader)[0]["notes"][0]["review"]["revision"] == 1
        assert wp.request("me/intelligence/usage", session=reader)[0] == []
        page.close()
        for web_locks in (True, False):
            check_tabs(wp, reader, context, database, errors, web_locks=web_locks)
        check_edits(wp, reader, context, book, errors, output)
        check_edit_tabs(wp, reader, context, errors, output)
        assert not errors, errors
        print(f"Chromium {browser.version} passed • Wasm, five viewports, deep links, Escape, prepared study and review recovery")
        browser.close()


def check_plan_preferences(page, bridge, output, attempts):
    """Model discovery is explicit. Preference changes stay local to the personal session."""
    def action(label, verb, caption, *, keyboard=False):
        button = page.get_by_role("button", name=label)
        with page.expect_response(lambda res: res.url == bridge + "/account" and res.request.method == "POST"
                                  and res.request.post_data_json["action"] == verb) as response:
            if keyboard:
                # Traverse Back, the account switcher, the menu and both choices.
                # The next Enter must reopen the same menu.
                for _ in range(5 if label == "Birch" else 0):
                    page.keyboard.press("Tab")
                    page.wait_for_timeout(120)
                page.keyboard.press("Enter")
            else:
                # Compose renders the accessible button behind its input canvas. Send a real touch at its bounds.
                button.tap(force=True)
        reply = response.value
        assert reply.ok and reply.json()["state"] == "PLAN"
        assert reply.request.post_data_json.get("slot", 0) == 0
        for protected in ("internal-", "private-model", "fixture-plan-", "Hidden"):
            assert protected not in reply.text() and protected not in reply.request.post_data
        page.wait_for_timeout(550)
        page.screenshot(path=str(output / ("models-" + caption + ".png")))
        return reply.json()

    menu = action("Preferred model", "LIST_MODELS", "choices")
    assert [row["title"] for row in menu["models"]["rows"]] == ["Atlas", "Birch"]
    saved = action("Birch", "PREFER_MODEL", "saved", keyboard=True)
    assert saved["notice"] == "MODEL_SAVED" and saved["preferredModel"] == "Birch"
    changed = action("Preferred model", "LIST_MODELS", "keyboard-return", keyboard=True)
    assert changed["preferredModel"] == "Birch"
    count = len(attempts)
    for width, height in ((320, 740), (1194, 834), (402, 874)):
        page.set_viewport_size(dict(width=width, height=height))
        page.wait_for_timeout(550)
        assert page.get_by_role("button", name="Atlas", exact=True).is_visible()
        assert "Birch" in page.locator("body").aria_snapshot()
        assert not attempts[count:], ("Resizing refreshed the model list", attempts[count:])
        page.screenshot(path=str(output / f"models-resize-{width}.png"))
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Preferred for account 1 · Birch").wait_for(timeout=2500)
    page.wait_for_timeout(550)
    page.screenshot(path=str(output / "account-preference.png"))
    with page.expect_response(lambda res: res.url == bridge + "/account" and res.request.method == "POST"
                              and res.request.post_data_json["action"] == "STATUS"
                              and res.request.post_data_json["provider"] == "CHATGPT"
                              and res.request.post_data_json.get("slot", 0) == 0) as restored:
        page.get_by_role("button", name="ChatGPT ChatGPT plan").tap(force=True)
    assert restored.value.json()["preferredModel"] == "Birch" and "models" not in restored.value.json()
    page.get_by_role("button", name="Preferred model").wait_for()
    page.wait_for_timeout(450)
    missing = action("Preferred model", "LIST_MODELS", "unavailable")
    assert missing["preferredModel"] == "Birch" and not any(row.get("selected") for row in missing["models"]["rows"])
    assert "Your saved model is unavailable" in page.locator("body").aria_snapshot()
    page.get_by_role("button", name="Preferred model").tap(force=True)
    page.wait_for_timeout(500)
    assert action("Preferred model", "LIST_MODELS", "limit")["notice"] == "MODEL_LIMIT"
    assert "ChatGPT reported a limit" in page.locator("body").aria_snapshot()
    cleared = action("Clear preference", "CLEAR_MODEL", "cleared")
    assert cleared["notice"] == "MODEL_CLEARED" and "preferredModel" not in cleared
    storage = page.evaluate("JSON.stringify([localStorage,sessionStorage,history.state])")
    assert all(row["choice"] not in storage for row in menu["models"]["rows"])
    assert all(value not in storage for value in ("Birch", "internal-birch", "fixture-plan-"))


def brightness(page, region):
    """Inspect the frame under the accessibility node. A populated tree can hide a stale canvas."""
    image = b64encode(page.screenshot(clip=region)).decode()
    return page.evaluate("""async data => {
        const img = new Image()
        img.src = "data:image/png;base64," + data
        await img.decode()
        const canvas = document.createElement("canvas")
        canvas.width = img.width
        canvas.height = img.height
        const ctx = canvas.getContext("2d")
        ctx.drawImage(img, 0, 0)
        const pixels = ctx.getImageData(0, 0, img.width, img.height).data
        let count = 0
        for (let i = 0; i < pixels.length; i += 4) {
            if (pixels[i] > 180) count++
        }
        return count / (pixels.length / 4)
    }""", image)


def check_departure(page, output, attempts):
    """A locally removed key still needs review. Never acknowledge it or leave implicitly."""
    def tap(label):
        page.get_by_role("button", name=label).click(force=True)
        page.wait_for_timeout(450)

    def back():
        page.keyboard.press("Escape")
        page.wait_for_timeout(500)

    def painted(caption, action):
        page.wait_for_timeout(600)
        page.screenshot(path=str(output / (caption + ".png")))
        box = page.get_by_role("button", name=action, exact=True).bounding_box()
        assert box and brightness(page, box) > .4, caption + " is missing its visible action"

    start = len(attempts)
    back()
    tap("Account, sign out, delete profile")
    tap("Sign out")
    row = page.get_by_role("button", name="OpenRouter Review keys")
    row.wait_for()
    assert attempts[start:] == ["STATUS"] * 4
    assert "Delete my profile" not in page.locator("body").aria_snapshot()
    painted("before-sign-out", "Sign out of WordPerch")
    tap("OpenRouter Review keys")
    page.get_by_role("button", name="Manage keys").wait_for()
    snapshot = page.locator("body").aria_snapshot()
    assert "Dismiss warning" in snapshot and "Connect OpenRouter" not in snapshot
    painted("before-sign-out-key", "Manage keys")
    back()
    row.wait_for()
    tap("Cancel")
    tap("Delete my profile")
    row.wait_for()
    tap("Review deletion")
    assert "Delete your profile?" in page.locator("body").aria_snapshot()
    painted("before-delete", "Delete")
    tap("Cancel")
    assert attempts[start:] == ["STATUS"] * 13
    back()
    tap("Intelligence")
    page.get_by_role("button", name="OpenRouter Personal credits · Review keys").wait_for()


def check_cancel_during_exit(page, bridge, output, attempts):
    """The local listener gets one stop even when Back follows a delayed Cancel immediately."""
    endpoint = bridge + "/account"
    held = []
    drops = []

    def delay(route):
        request = route.request
        if request.method != "POST" or request.post_data_json["action"] != "CANCEL":
            return route.continue_()
        assert request.post_data_json["slot"] == 1
        if not drops:
            drops.append(True)
            return route.abort()
        held.append(route)

    def tap(label):
        page.get_by_role("button", name=label).tap(force=True)
        page.wait_for_timeout(450)

    page.get_by_role("button", name="ChatGPT ChatGPT plan").click(force=True)
    page.get_by_role("button", name="Switch or add").click(force=True)
    page.wait_for_timeout(650)
    page.get_by_role("button", name="Account 2").click(force=True)
    page.get_by_role("button", name="Account 2 · Switch or add").wait_for(timeout=3000)
    page.wait_for_timeout(550)
    start = len(attempts)
    page.route(endpoint, delay)
    with page.expect_response(lambda r: r.url == endpoint and r.request.method == "POST"
                              and r.request.post_data_json["action"] == "CONNECT") as login:
        page.get_by_role("button", name="Continue with ChatGPT").click(force=True)
        page.get_by_role("button", name="Cancel", exact=True).wait_for(timeout=3000)
        page.wait_for_timeout(350)
        tap("Cancel")
        page.get_by_text("Couldn’t confirm cancellation", exact=False).wait_for(timeout=3000)
        page.screenshot(path=str(output / "account-cancel-retry.png"))
        # This deliberate retry reaches the listener. The following Back must
        # not retry it again, nor should leaving abort the outgoing request.
        tap("Cancel")
        assert len(held) == 1
        page.keyboard.press("Escape")
        page.get_by_role("button", name="ChatGPT ChatGPT plan").wait_for(timeout=3000)
        page.wait_for_timeout(350)
        assert len(held) == 1
        with page.expect_response(lambda r: r.url == endpoint and r.request.method == "POST"
                                  and r.request.post_data_json["action"] == "CANCEL") as stopped:
            held[0].continue_()
        assert stopped.value.ok
        page.unroute(endpoint, delay)
    assert login.value.ok and login.value.json()["notice"] == "CANCELLED"
    assert [a for a in attempts[start:] if a != "STATUS"] == ["CONNECT", "CANCEL", "CANCEL"]
    assert "Sign-in cancelled" not in page.locator("body").aria_snapshot()


def check_accounts(wp, reader, output, connector, env, *, webkit=False):
    """Real KMP UI and local account bridge, simulated provider. All external network blocked."""
    from playwright.sync_api import sync_playwright
    classes = ROOT / "apps/connector/build/classes/kotlin/test"
    cp = os.pathsep.join((str(classes), str(Path(connector).parents[1] / "lib/*")))
    host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PersonalFixture", wp.origin],
                            env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        assert select.select([host.stdout], [], [], 8)[0]
        launch = host.stdout.readline().strip()
        settings = wp.origin + "/reader/#/settings/intelligence"
        assert launch.startswith(settings + "?personal=")
        port, ticket = launch.split("?personal=")[1].split(".")
        bridge = f"http://127.0.0.1:{int(port)}"
        with sync_playwright() as play:
            browser = play.webkit.launch() if webkit else play.chromium.launch(
                executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
            context = browser.new_context(service_workers="block", viewport=dict(width=402, height=874), has_touch=True)
            context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
                (wp.origin + "/", bridge + "/")) else r.abort())
            name, value = reader.split("=", 1)
            context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            page = context.new_page()
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            page.set_default_timeout(12000)
            errors, attempts = [], []
            page.on("pageerror", lambda error: errors.append(error.name))
            page.on("request", lambda req: attempts.append(req.post_data_json["action"])
                    if req.url == bridge + "/account" and req.method == "POST" else None)
            with page.expect_response(bridge + "/attach") as attached:
                page.goto(launch)
            assert attached.value.ok
            attachment = attached.value.text()
            page.wait_for_timeout(1600)
            assert page.url == settings
            page.screenshot(path=str(output / "accounts.png"))
            assert attempts == ["STATUS"] * 4, attempts
            for caption, action, label, expected in [
                    ("account-sign-in", "STATUS", "ChatGPT ChatGPT plan", "SIGNED_OUT"),
                    ("account-connected", "CONNECT", "Continue with ChatGPT", "PLAN"),
                    ("account-revoked", "REVOKE", "Sign out and revoke", "SIGNED_OUT")]:
                if action == "REVOKE":
                    page.keyboard.press("Escape")
                    page.wait_for_timeout(500)
                    check_plan_preferences(page, bridge, output, attempts)
                with page.expect_response(bridge + "/account") as reply:
                    page.get_by_role("button", name=label).click(force=True)
                command = reply.value.request.post_data_json
                assert command["provider"] == "CHATGPT" and command.get("slot", 0) == 0
                assert reply.value.ok and reply.value.json()["state"] == expected, (action, attempts, reply.value.status)
                assert attempts[-1] == action
                page.wait_for_timeout(600)
                page.screenshot(path=str(output / (caption + ".png")))
            page.get_by_role("button", name="Model capabilities").click(force=True)
            page.wait_for_timeout(550)
            assert "Input only" in page.locator("body").aria_snapshot()
            page.screenshot(path=str(output / "account-capabilities.png"))
            page.get_by_role("button", name="Model capabilities").click(force=True)
            page.wait_for_timeout(500)
            page.get_by_role("button", name="Switch or add").click(force=True)
            page.wait_for_timeout(650)
            page.screenshot(path=str(output / "account-switch.png"))
            with page.expect_response(bridge + "/account") as switched:
                page.get_by_role("button", name="Account 2").click(force=True)
            assert switched.value.ok and switched.value.request.post_data_json["slot"] == 1
            assert switched.value.request.post_data_json["action"] == "STATUS"
            page.wait_for_timeout(500)
            page.screenshot(path=str(output / "account-second.png"))
            # The second account simulates a slow browser. Cancel once using
            # the button, then interrupt another attempt by navigating back.
            for navigate in (False, True):
                def command(request, action):
                    return request.url == bridge + "/account" and request.method == "POST" and (
                        request.post_data_json["action"], request.post_data_json.get("slot", 0)) == (action, 1)
                with page.expect_response(lambda r: command(r.request, "CONNECT")) as ended:
                    page.get_by_role("button", name="Continue with ChatGPT").click(force=True)
                    page.get_by_role("button", name="Cancel", exact=True).wait_for()
                    page.wait_for_timeout(350)
                    page.screenshot(path=str(output / "account-pending.png"))
                    if not navigate:
                        # Changing window classes isn't a departure. Keep the exact sign-in
                        # and its slot until Cancel or Back is actually invoked.
                        count = len(attempts)
                        for width, height in ((1194, 834), (874, 402), (402, 874)):
                            page.set_viewport_size(dict(width=width, height=height))
                            page.wait_for_timeout(500)
                            page.screenshot(path=str(output / f"account-pending-{width}.png"))
                            assert not attempts[count:], ("Resizing changed sign-in", width, attempts[count:])
                            assert page.get_by_role("button", name="Cancel", exact=True).is_visible()
                            assert "Account 2" in page.locator("body").aria_snapshot()
                    with page.expect_response(lambda r: command(r.request, "CANCEL")) as cancelled:
                        if navigate:
                            page.keyboard.press("Escape")
                        else:
                            page.get_by_role("button", name="Cancel", exact=True).click(force=True)
                    assert cancelled.value.ok
                assert ended.value.ok and ended.value.json()["notice"] == "CANCELLED"
                page.wait_for_timeout(650)
                if not navigate:
                    assert "Sign-in cancelled" in page.locator("body").aria_snapshot()
                    page.screenshot(path=str(output / "account-cancelled.png"))
            check_cancel_during_exit(page, bridge, output, attempts)
            # Local removal must stay distinct from provider revocation across navigation.
            def router(caption, label, action, state, notice="NONE"):
                with page.expect_response(lambda r: r.url == bridge + "/account" and r.request.method == "POST"
                                          and r.request.post_data_json["provider"] == "OPENROUTER"
                                          and r.request.post_data_json["action"] == action) as reply:
                    page.get_by_role("button", name=label).click(force=True)
                value = reply.value.json()
                assert reply.value.ok and (value["state"], value.get("notice", "NONE")) == (state, notice)
                assert "fixture-local-key" not in reply.value.text()
                page.wait_for_timeout(600)
                page.screenshot(path=str(output / (caption + ".png")))

            router("key-connected", "OpenRouter Personal credits", "STATUS", "KEY")
            router("key-removed", "Remove from this device", "REMOVE", "SIGNED_OUT", "LOCAL_ONLY")
            for step in range(2):
                page.keyboard.press("Escape")
                row = page.get_by_role("button", name="OpenRouter Personal credits · Review keys")
                row.wait_for()
                page.wait_for_timeout(500)
                if step == 0:
                    page.screenshot(path=str(output / "key-reminder.png"))
                    check_departure(page, output, attempts)
                router("key-review", "OpenRouter Personal credits", "STATUS", "SIGNED_OUT", "LOCAL_ONLY")
                snapshot = page.locator("body").aria_snapshot()
                assert "Manage keys" in snapshot and "Dismiss warning" in snapshot and "Connect OpenRouter" not in snapshot
            router("key-dismissed", "Dismiss warning", "ACKNOWLEDGE", "SIGNED_OUT")
            page.get_by_role("button", name="Connect OpenRouter").wait_for()
            page.keyboard.press("Escape")
            page.get_by_role("button", name="OpenRouter Personal credits · Sign in").wait_for()
            # A subscription opens Claude itself without any auth command or reading data.
            # Intercept the navigation before any external network access.
            outgoing = []
            def external(route):
                request = route.request
                # WebKit sends an empty value for noreferrer. Chromium omits the header.
                outgoing.append((request.url, request.method, request.headers.get("referer", ""), request.post_data))
                route.abort()
            context.route("https://claude.ai/**", external)
            page.get_by_role("button", name="Claude Claude subscription").click(force=True)
            open_claude = page.get_by_role("button", name="Open Claude")
            open_claude.wait_for()
            page.wait_for_timeout(600)
            page.screenshot(path=str(output / "account-claude.png"))
            with context.expect_event("requestfailed", predicate=lambda r: r.url == "https://claude.ai/new", timeout=5000):
                open_claude.click(force=True)
            assert outgoing == [("https://claude.ai/new", "GET", "", None)]
            actions = [a for a in attempts if a != "STATUS"]
            assert actions == ["CONNECT", "LIST_MODELS", "PREFER_MODEL", "LIST_MODELS", "LIST_MODELS", "LIST_MODELS", "CLEAR_MODEL",
                               "REVOKE", "CONNECT", "CANCEL", "CONNECT", "CANCEL",
                               "CONNECT", "CANCEL", "CANCEL", "REMOVE", "ACKNOWLEDGE"] and not errors, (attempts, errors)
            storage = page.evaluate("JSON.stringify([localStorage,sessionStorage,history.state])")
            assert ticket not in storage and attachment not in storage and "fixture-local-key" not in storage
            assert wp.request("me/intelligence/usage", session=reader)[0] == []
            browser.close()
    finally:
        host.stdin.close()
        host.wait(timeout=10)
    print(f"Personal preview passed • {browser.browser_type.name} {browser.version} • KMP sign-in, revoke, switching, cancellation, no credentials in browser storage")


def wait_for_server(wp, process):
    for _ in range(120):
        if process.poll() is not None:
            raise RuntimeError("Isolated server exited early")
        try:
            wp.request("setup/status")
            return
        except OSError:
            time.sleep(.2)
    raise TimeoutError("Isolated server did not start")


def check_upgrade(previous, tmp, wp, base, env, server, connector):
    """Keep the synthetic library and origin, change both packages, then recover a separate copy."""
    old_server = binary(tmp / "previous", "services/server", "wordperch", previous)
    old_connector = binary(tmp / "previous", "apps/connector", "wordperch-connector", previous)
    log = tmp / "server.log"

    @contextmanager
    def running(binary, settings):
        with log.open("ab") as output:
            process = subprocess.Popen([binary], env=settings, stdout=output, stderr=output)
            try:
                wait_for_server(wp, process)
                yield
            finally:
                stop(process)

    def no_pairings(reader, code, *, recovered=False):
        assert not wp.request("me/intelligence/devices", session=reader)[0]
        wp.request("intelligence/runtime/offer", body={"id": code}, status=409)
        [note] = wp.request("notebook", session=reader)[0]["notes"]
        if recovered:
            # Recovery rotates only the review ID so old queued grades cannot be applied.
            assert note["review"]["id"] != original["review"]["id"]
            note["review"]["id"] = original["review"]["id"]
        assert note == original

    def pending(reader):
        return wp.request("intelligence/pairings", session=reader, method="POST")[0]["code"]

    def previous_admin(*args):
        return subprocess.check_output([old_server, "admin", *args], env=env, stderr=subprocess.DEVNULL,
                                       text=True).strip()

    previous_admin("init-key")
    owner = previous_admin("claim")
    with running(old_server, env):
        reader = exercise(wp, owner, old_connector, base)
        synthetic_reading(tmp / "db")
        [original] = wp.request("notebook", session=reader)[0]["notes"]
        first = pending(reader)

    snapshot = tmp / "snapshot"
    restored = tmp / "recovered"
    with running(server, env):
        no_pairings(reader, first)
        exercise_link(wp, reader, connector, base)
        check_trial(wp, reader, connector, base)
        second = pending(reader)
        subprocess.run([server, "backup", "create", snapshot], env=env, check=True, stdout=subprocess.DEVNULL)
    for args in [("verify", snapshot), ("restore", snapshot, restored)]:
        subprocess.run([server, "backup", *args], env=env, check=True, stdout=subprocess.DEVNULL)
    with running(server, dict(env, WORDPERCH_STATE_DIR=str(restored))):
        wp.request("me/intelligence/devices", session=reader, status=401)
        _, fresh = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        no_pairings(fresh, second, recovered=True)
        exercise_link(wp, fresh, connector, base)

    for directory in (tmp / "db", snapshot, restored):
        for artifact in directory.rglob("*"):
            if artifact.is_file():
                assert b"wp-fixture-credential-" not in artifact.read_bytes(), "Credential marker in server files"
    data = log.read_bytes()
    for value in ("wp-fixture-credential-", first, second, reader.split("=", 1)[1], STORY.split(". ")[0]):
        assert value.encode() not in data, "Sensitive marker in server diagnostics"
    print("Packaged upgrade and restore passed • notes retained, stale links rejected, new pairing verified")


@contextmanager
def fixture_server(*, compare=False, flutter=False):
    """Create disposable books and a packaged server environment. The caller owns the JVM."""
    os.umask(0o077)
    assert shutil.which("java"), "Run with a JDK on PATH."
    with TemporaryDirectory() as folder, ThreadingHTTPServer(("127.0.0.1", 0), ComparisonBooks if compare else Books) as books:
        tmp = Path(folder)
        if compare:
            books.epub = sample_publication()
        Thread(target=books.serve_forever, daemon=True).start()
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        server = binary(tmp, "services/server", "wordperch")
        if flutter:
            web = ROOT / "apps/flutter/build/reader"
            assert (web / "main.dart.js").is_file(), "Run tools/dev/flutter-reader first."
        else:
            web = ROOT / "apps/web-kmp/build/dist/wasmJs/productionExecutable"
            assert (web / "wordperch.js").is_file(), "Run :apps:web-kmp:verifyWebDistribution first."
        base = {"HOME": folder, "PATH": os.environ["PATH"], "LANG": "C.UTF-8"}
        env = dict(base, WORDPERCH_STATE_DIR=str(tmp / "db"), WORDPERCH_ASSETS_DIR=str(tmp / "assets"),
                   WORDPERCH_PLUGINS_DIR=str(tmp / "plugins"), WORDPERCH_WEB_DIR=str(web),
                   WORDPERCH_KEY_FILE=str(tmp / "key"), WORDPERCH_BIND_ADDRESS="127.0.0.1",
                   WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port),
                   WORDPERCH_ALLOW_READER_ADMISSION="true",
                   WORDPERCH_ALLOW_PRIVATE_HTTP="true", WORDPERCH_KAVITA_URL="http://127.0.0.1:%d" % books.server_port)

        wp = WordPerch(port)
        wp.origin = f"http://127.0.0.1:{port}"
        try:
            yield tmp, books, server, base, env, wp
        finally:
            books.shutdown()


def run(screens=None, trial=False, compare=False, previous=None, *, webkit_accounts=False):
    with fixture_server(compare=compare) as (tmp, books, server, base, env, wp):
        connector = binary(tmp, "apps/connector", "wordperch-connector")
        env["WORDPERCH_CONNECTOR_DEMO"] = "1"
        if compare:
            books.inferences = []
            env["WORDPERCH_MODEL_REVIEWS"] = synthetic_reviews(tmp / "reviews.json")
            env.update(WORDPERCH_MODEL_COMPARISON="true", WORDPERCH_LOCAL_OLLAMA_ORIGIN=env["WORDPERCH_KAVITA_URL"],
                       WORDPERCH_LOCAL_OLLAMA_MODEL="Atlas", WORDPERCH_LOCAL_OLLAMA_DIGEST=ComparisonBooks.pins["Atlas"],
                       WORDPERCH_LOCAL_OLLAMA_PINS=json.dumps({"Birch": ComparisonBooks.pins["Birch"]}))
        if trial:
            env["WORDPERCH_PLAN_TRIAL"] = "1"

        if previous:
            check_upgrade(previous, tmp, wp, base, env, server, connector)
            return

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            if compare:
                wp.request("setup/claim", body=dict(code=owner, name="Comparison"), status=201)
                _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
                def open_book(book):
                    return wp.request(f"books/{book}/prepare", method="POST", session=reader)[0]
                book = synthetic_reading(tmp / "db", open_book=open_book)
                previous = check_comparison(wp, reader, screens, book, tmp / "db", books)
                stop(process)
                del env["WORDPERCH_MODEL_COMPARISON"], env["WORDPERCH_MODEL_REVIEWS"]
                process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                wait_for_server(wp, process)
                check_comparison_rollback(wp, reader, book, tmp / "db", books, previous)
                return
            reader = exercise(wp, owner, connector, base)
            book = synthetic_reading(tmp / "db")
            if screens is not None:
                check_browser(wp, reader, screens, book, tmp / "db", (connector, base) if trial else None)
            elif trial:
                check_trial(wp, reader, connector, base)
            # Shut the trial off without changing the reader or restoring the database.
            stale, _ = wp.request("intelligence/pairings", method="POST", session=reader)
            stop(process)
            offline = abandon_jobs(tmp / "db", book)
            del env["WORDPERCH_CONNECTOR_DEMO"]
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            wait_for_server(wp, process)
            assert wp.request("me/intelligence/usage", session=reader)[0] == []
            settings, _ = wp.request("me/intelligence", session=reader)
            assert not settings.get("pairingAvailable") and not settings.get("models") and not settings.get("planTrialAvailable")
            wp.request("intelligence/plan-trial", method="POST", session=reader, status=404)
            wp.request("intelligence/pairings", method="POST", session=reader, status=404)
            wp.request("intelligence/runtime/offer", body={"id": stale["code"]}, status=404)
            check_source_study(wp, reader, book)
            check_abandoned_jobs(tmp / "db", offline)
            if trial and screens is not None:
                check_accounts(wp, reader, screens, connector, base)
                if webkit_accounts:
                    folder = screens / "webkit-accounts"
                    folder.mkdir(mode=0o700, exist_ok=True)
                    check_accounts(wp, reader, folder, connector, base, webkit=True)
        finally:
            stop(process)
    print("Packaged trial passed • pair, decline, approve, disconnect, reject stale device, rollback")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Run Chromium via Python Playwright and capture the Wasm UI")
    parser.add_argument("--trial", action="store_true", help="Include the provider-free paired model fixture")
    parser.add_argument("--webkit-accounts", action="store_true", help="Also exercise personal accounts in Playwright WebKit")
    parser.add_argument("--upgrade-from", type=Path, help="Trusted previous checkout with server and connector distZip outputs")
    parser.add_argument("--compare", action="store_true", help="Run the independent two-model browser fixture")
    args = parser.parse_args()
    if args.compare and (not args.screens or args.trial):
        parser.error("--compare requires --screens and a separate run from --trial")
    if args.webkit_accounts and not (args.screens and args.trial):
        parser.error("--webkit-accounts requires --trial and --screens")
    if args.upgrade_from and (not args.trial or args.screens or args.upgrade_from.resolve() == ROOT):
        parser.error("--upgrade-from requires --trial, a separate build and no --screens")
    run(args.screens, args.trial, args.compare, args.upgrade_from, webkit_accounts=args.webkit_accounts)
