"""One reader on two signed-in browsers: positions, bookmarks and note edits across an interruption and a restart.

Device A is Chromium at desktop size and device B is WebKit at phone size. Each signs in separately and runs the
production Wasm reader against the packaged server with an isolated, synthetic library. A second reader checks
that none of it is visible to anyone else. No model, provider or private account is involved.
"""
import argparse
from contextlib import closing, contextmanager
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
from uuid import uuid4

from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import STORY, fixture_server, sample_publication, stop, synthetic_reading, wait_for_server
from notebook_offline import PROFILES, tap
from tv_study import CHAPTER

FILL = [c for c in CHAPTER if c != STORY]
# Long enough that a page is a small part of one reading block, so a place or a bookmark at the
# block's start can't pass for the place on screen.
BOOK = CHAPTER + tuple(f"Paragraph {i}. " + " ".join(FILL[(i + k) % len(FILL)] for k in range(3)) for i in range(90))


class Device:
    def __init__(self, browser, profile, session, origin, screens, label):
        self.label, self.origin, self.screens = label, origin, screens
        self.ctx = browser.new_context(service_workers="block", reduced_motion="reduce", **profile)
        self.ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(origin + "/") else r.abort())
        name, value = session.split("=", 1)
        self.ctx.add_cookies([dict(name=name, value=value, url=origin, httpOnly=True)])
        self.ctx.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        self.errors, self.sent = [], []

    def page(self, route):
        page = self.ctx.new_page()
        page.set_default_timeout(15000)
        page.on("pageerror", lambda e: self.errors.append(e.name))
        page.on("requestfinished", lambda r: self.sent.append((r.method, r.url.split("/api/v2/")[-1], r.post_data))
                if "/api/v2/" in r.url and r.method in ("PUT", "PATCH", "POST", "DELETE") else None)
        page.goto(f"{self.origin}/reader/#/{route}")
        return page

    def shot(self, page, step):
        if self.screens:
            page.wait_for_timeout(400)
            page.screenshot(path=self.screens / f"{self.label}-{step}.png")


def scroll(page, steps):
    """Reads on (or back, with negative steps) and waits for the place to settle and save."""
    size = page.viewport_size
    page.mouse.move(size["width"] / 2, size["height"] / 2)
    for _ in range(abs(steps)):
        page.mouse.wheel(0, 360 if steps > 0 else -360)
        page.wait_for_timeout(150)
    page.wait_for_timeout(2600)


@contextmanager
def captured(page):
    """On a failure, keeps what the page showed at WP_FAIL_SHOT, a path for a synthetic capture."""
    try:
        yield
    except Exception:
        if os.environ.get("WP_FAIL_SHOT"):
            page.screenshot(path=os.environ["WP_FAIL_SHOT"])
        raise


def edit_note(page, current, text, offline=False):
    with captured(page):
        change_note(page, current, text, offline)


def change_note(page, current, text, offline):
    page.get_by_role("button").filter(has_text=current).first.wait_for()
    page.wait_for_timeout(600)
    tap(page.get_by_role("button").filter(has_text=current).first)
    edit = page.get_by_role("button", name="Edit note", exact=True)
    edit.wait_for()
    page.wait_for_timeout(400)
    tap(edit)
    save = page.get_by_role("button", name="Save changes", exact=True)
    save.wait_for()
    page.wait_for_timeout(500)
    page.keyboard.press("ControlOrMeta+a")
    page.keyboard.type(text, delay=20)
    page.wait_for_timeout(300)
    assert save.is_enabled(), "the edit was not taken"
    if offline:
        tap(save)
        page.get_by_text("Waiting to sync", exact=True).wait_for()
    else:
        with page.expect_response(lambda r: r.request.method == "PATCH" and "/api/v2/notes/" in r.url) as done:
            tap(save)
        assert done.value.ok, done.value.status


def same(notes, expected):
    return sorted(notes, key=lambda n: n["id"]) == sorted(expected, key=lambda n: n["id"])


def check(webkit, chromium, wp, server_restart, book, edition, note, sessions, other, screens):
    a_session, b_session = sessions

    def progress(session=a_session):
        return wp.request(f"editions/{edition}/progress", session=session)[0]

    def marks(session=a_session):
        return wp.request(f"books/{book}/bookmarks", session=session)[0]["bookmarks"]

    def notes(session=a_session):
        return [n for n in wp.request("notebook", session=session)[0]["notes"] if n["bookId"] == book]

    def entry(session=a_session):
        [mine] = [n for n in notes(session) if n["id"] == note]
        return mine

    a = Device(chromium, PROFILES["desktop"], a_session, wp.origin, screens, "a-chromium-desktop")
    # The phone layout follows the width. Playwright has no wheel in mobile WebKit, so B scrolls with one.
    b = Device(webkit, dict(viewport=PROFILES["phone"]["viewport"]), b_session, wp.origin, screens, "b-webkit-phone")
    seeded = entry()
    others = [n for n in notes() if n["id"] != note]

    # A reads on, bookmarks the page and edits the note, all acknowledged by the server.
    reader_a = a.page(f"reader/{book}")
    reader_a.get_by_role("button", name="Bookmark this page", exact=True).wait_for()
    scroll(reader_a, 6)
    first = progress()
    assert first["offset"] > 0 and first["savedBy"], first
    tap(reader_a.get_by_role("button", name="Bookmark this page", exact=True))
    reader_a.get_by_role("button", name="Remove bookmark", exact=True).wait_for()
    [mark] = marks()
    # The page on screen, not the start of its reading block several pages back.
    assert mark["offset"] == first["offset"] and mark["excerpt"].startswith("Paragraph"), (mark, first)
    a.shot(reader_a, "1-bookmarked")
    notebook_a = a.page("notebook")
    edit_note(notebook_a, seeded["body"], "Synthetic edit from A.")
    after_a = entry()
    assert after_a["body"] == "Synthetic edit from A." and after_a["revision"] == seeded["revision"] + 1, after_a

    # A loses the network. Its place and a second edit stay on the device; nothing reaches the server.
    a.ctx.set_offline(True)
    scroll(reader_a, 4)
    edit_note(notebook_a, "Synthetic edit from A.", "Offline edit from A.", offline=True)
    a.shot(notebook_a, "2-offline-waiting")
    assert progress() == first and entry() == after_a and len(marks()) == 1

    # B opens the book at A's acknowledged place, has A's bookmark, reads past A and edits the note.
    assert marks(b_session) == [mark]
    reader_b = b.page(f"reader/{book}")
    reader_b.wait_for_timeout(4000)
    assert progress(b_session) == first, "B moved the place just by opening the book"
    scroll(reader_b, 14)
    second = progress(b_session)
    assert second["revision"] == first["revision"] + 1 and second["offset"] > first["offset"], (first, second)
    assert second["savedBy"] != first["savedBy"], second
    b.shot(reader_b, "3-read-on")
    notebook_b = b.page("notebook")
    edit_note(notebook_b, "Synthetic edit from A.", "Synthetic edit from B.")
    after_b = entry(b_session)
    assert after_b["body"] == "Synthetic edit from B." and after_b["revision"] == after_a["revision"] + 1

    # The server restarts with both clients open. Everything acknowledged survives it.
    server_restart()
    assert progress() == second and entry() == after_b and marks() == [mark]

    # A comes back. Its stale offline edit is held for comparison, not written over B's, and its reader
    # offers B's further place instead of saving its own over it.
    a.sent.clear()
    a.ctx.set_offline(False)
    notebook_a.close()
    notebook_a = a.page("notebook")
    # The device still shows the reader's own version, marked as changed elsewhere, until they compare.
    with captured(notebook_a):
        notebook_a.get_by_role("button").filter(has_text="Offline edit from A.").first.wait_for()
        notebook_a.wait_for_timeout(1500)
        tap(notebook_a.get_by_role("button").filter(has_text="Offline edit from A.").first)
        notebook_a.get_by_text("Changed elsewhere. Edit to compare", exact=True).wait_for()
    a.shot(notebook_a, "4-reconnected-clash")
    assert same(notes(), others + [after_b]), notes()
    # The open reader asks too. Keeping the synced version drops A's offline edit without writing anything.
    reader_a.get_by_text("Compare edits", exact=True).wait_for(timeout=30000)
    reader_a.get_by_text("Offline edit from A.", exact=True).wait_for()
    a.shot(reader_a, "5-compare-edits")
    sent = len(a.sent)
    tap(reader_a.get_by_role("button", name="Keep synced", exact=True))
    reader_a.get_by_text("Compare edits", exact=True).wait_for(state="hidden")
    reader_a.wait_for_timeout(1500)
    assert entry() == after_b and not [s for s in a.sent[sent:] if s[0] == "PATCH"], a.sent[sent:]
    with captured(reader_a):
        reader_a.get_by_text(second["savedBy"], exact=True).wait_for(timeout=30000)
        reader_a.get_by_role("button", name="Go there", exact=True).wait_for()
    a.shot(reader_a, "6-place-offer")
    assert progress() == second, "A saved its older place over B's"
    tap(reader_a.get_by_role("button", name="Go there", exact=True))
    reader_a.wait_for_timeout(2500)
    assert progress() == second
    assert not [s for s in a.sent if s[0] == "PUT"], a.sent

    # A deliberate backward seek on B is kept: going back is a reader's choice, not a stale write.
    scroll(reader_b, -12)
    third = progress(b_session)
    assert third["revision"] == second["revision"] + 1 and third["offset"] < second["offset"], (second, third)
    b.shot(reader_b, "7-went-back")
    # A, still showing the further place, isn't asked to follow a place behind it. Reading on there saves its own.
    reader_a.wait_for_timeout(22000)
    assert reader_a.get_by_role("button", name="Go there", exact=True).count() == 0
    scroll(reader_a, 2)
    fourth = progress()
    assert fourth["revision"] > third["revision"] and fourth["offset"] > third["offset"], (third, fourth)

    # Nothing acknowledged was lost or doubled, and the other reader sees none of it.
    assert marks() == [mark] and same(notes(), others + [after_b]), (marks(), notes())
    wp.request(f"editions/{edition}/progress", session=other, status=204)
    assert wp.request("notebook", session=other)[0]["notes"] == []
    wp.request(f"notes/{note}", method="PATCH", session=other, body=dict(body="Not mine.", expectedRevision=after_b["revision"]),
               status=404)
    wp.request(f"bookmarks/{mark['id']}", method="DELETE", session=other, status=404)
    assert marks() == [mark] and entry() == after_b
    assert not a.errors and not b.errors, (a.errors, b.errors)
    for device in (a, b):
        device.ctx.close()
    print("A", chromium.version, "and B", webkit.version, "kept one reader's place, bookmark and notes in step")


def run(webkit, chromium, screens):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication(BOOK)

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        def start():
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            wait_for_server(wp, process)
            return process

        admin("init-key")
        owner = admin("claim")
        running = [start()]

        def restart():
            stop(running.pop())
            running.append(start())

        try:
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            # Two separate sign-ins of the same reader: one per device.
            _, a = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            _, b = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            assert a != b
            book = synthetic_reading(tmp / "db", in_context=True, open_book=lambda i: wp.request(
                f"books/{i}/prepare", method="POST", session=a)[0])
            edition = wp.request(f"books/{book}/prepare", method="POST", session=a)[0]["editionId"]
            with closing(sqlite3.connect(tmp / "db" / "wordperch.sqlite3")) as db:
                [(first, last)] = db.execute("SELECT start_offset, end_offset FROM reader_note").fetchall()
            note = str(uuid4())
            wp.request(f"books/{book}/notes", session=a, status=201, body=dict(
                id=note, body="A promise at dusk.", quote=STORY, href="a.xhtml", start=first, end=last, chapter=1))
            _, other = wp.request("auth/kavita", body={"key": "synthetic-other"})
            check(webkit, chromium, wp, restart, book, edition, note, (a, b), other, screens)
        finally:
            stop(running.pop())


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New directory for synthetic captures")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(mode=0o700, parents=True)
    with sync_playwright() as play:
        chrome = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                      args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        with play.webkit.launch() as webkit, play.chromium.launch(**chrome) as chromium:
            run(webkit, chromium, args.screens)
