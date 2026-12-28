"""The web reader when a phone ends it: the whole browser is killed, as iOS does with an app that waits in the background.

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_closed_app.py [--engine chromium|webkit]

Served over HTTPS under a base path, at iPhone size, with one browser profile that stays on the disk. The book, the notes and
the reader are made up. WebKit on Linux is Safari's engine and not Safari, so a real iPhone still has to be tried (#6).
"""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import sys
from tempfile import TemporaryDirectory
import time
from uuid import uuid4

from browser import BrowserTimeout, ENGINE, PROGRAMS, expect, sync_playwright
from flutter_dictation import MODELS
from flutter_reader import NOTE, accessible, button, click, focus_field, older_notes
from flutter_study_apart import KEPT, PHONE, WELCOMED, keep_book, opened, sign_in, tree
from secure_origin import secure_study
from silent import silenced

FURTHER = tuple(f"On the {day}. day of the walk Mara wrote down the weather, counted the boats in the bay and slept in a barn."
                for day in range(1, 121))
ADDED = "Written just before the phone closed me. "
ASKED = "Who hid the key before the ferry left?"
# A message box needs an AI account. This one exists only in the page, and nothing is ever sent to it.
ACCOUNT = """(models => { const ask = window.fetch;
  window.fetch = (what, how) => String(what?.url ?? what).split('?')[0].endsWith('/api/v2/me/ai/models')
    ? Promise.resolve(new Response(models, {headers: {'Content-Type': 'application/json'}})) : ask(what, how);
})(%s)""" % json.dumps(json.dumps(MODELS))
DRAFTS = """words => Object.entries(localStorage).some(([key, value]) =>
  key.startsWith('wordperch.chat.drafts.') && value.includes(words))"""
WAITING = """() => Object.entries(localStorage).filter(([key]) => key.includes('notes.waiting'))
  .flatMap(([, value]) => JSON.parse(value))"""
COPIES = """() => Object.fromEntries(Object.entries(localStorage).filter(([key]) =>
  key.includes('notes.waiting') || key === 'wordperch.offline.copied'))"""
# A save as builds before 297 did it: page storage and the count, and nothing said about the entries in the database.
OLDER = """copies => new Promise((resolve, reject) => {
  const open = indexedDB.open('wordperch.offline.lock', 1);
  open.onerror = () => reject(open.error);
  open.onsuccess = () => {
    const change = open.result.transaction('lock', 'readwrite'), store = change.objectStore('lock');
    const count = store.get('sequence');
    change.oncomplete = () => { open.result.close(); resolve(); };
    change.onabort = () => reject(change.error);
    count.onsuccess = () => {
      const next = Math.max(count.result, Number(localStorage.getItem('wordperch.offline.sequence'))) + 1;
      store.put(next, 'sequence');
      for (const [key, value] of Object.entries(copies)) localStorage.setItem(key, value);
      localStorage.setItem('wordperch.offline.sequence', String(next).padStart(16, '0'));
    };
  };
})"""
UNSENT = "() => JSON.parse(localStorage.getItem('wordperch.saved.books') || '[]')[0]?.placeUnsent"


def below(pid):
    """This process and everything it started."""
    parents = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            parents.setdefault(int(stat.read_text().rpartition(")")[2].split()[1]), []).append(int(stat.parent.name))
        except (OSError, ValueError, IndexError):
            continue
    found = [pid]
    for one in found:
        found += parents.get(one, [])
    return found


class App:
    """The reader in a browser that can be killed and started again with the same profile."""

    def __init__(self, engine, name, profile, wp):
        self.engine, self.name, self.profile, self.wp = engine, name, profile, wp

    def _launch(self):
        flags = ["--mute-audio", "--ignore-certificate-errors"] if self.name == "chromium" else []
        self.context = self.engine.launch_persistent_context(
            str(self.profile), executable_path=os.environ.get(PROGRAMS[self.name]) or None, env=silenced(None), args=flags,
            viewport=PHONE, ignore_https_errors=True, reduced_motion="reduce")
        self.context.set_default_timeout(30000)
        self.context.add_init_script(WELCOMED)
        self.context.add_init_script(ACCOUNT)

    def start(self):
        self._launch()
        page = self.context.new_page()
        answered = page.evaluate(ENGINE)
        assert answered == self.name, f"asked for {self.name}, but {answered} answered"
        page.goto(f"{self.wp.origin}/reader/")
        accessible(page)
        return page

    def before(self):
        """The same profile on a page of the server without the reader, where a test can save as an older build did."""
        self._launch()
        page = self.context.new_page()
        page.goto(f"{self.wp.origin}/reader/version.json")
        return page

    def end(self, closes=False):
        """The browser is killed with the page open, a second after the last change. iOS does it, and so does a crash."""
        if closes:
            self.context.close()
            return
        time.sleep(1)
        held = [int(one.parent.name) for one in Path("/proc").glob("[0-9]*/cmdline") if self._ours(one)]
        assert held, "the browser wasn't found"
        for pid in {each for one in held for each in below(one)}:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        ends = time.monotonic() + 20
        while any(self._ours(one) for one in Path("/proc").glob("[0-9]*/cmdline")):
            assert time.monotonic() < ends, "the browser is still there"
            time.sleep(.1)
        try:
            self.context.close()
        except Exception:
            pass

    def _ours(self, cmdline):
        try:
            return int(cmdline.parent.name) != os.getpid() and str(self.profile).encode() in cmdline.read_bytes()
        except OSError:
            return False


def until(what, look, seconds=20):
    ends = time.monotonic() + seconds
    while time.monotonic() < ends:
        if found := look():
            return found
        time.sleep(.2)
    raise AssertionError(f"never {what}")


def still_signed_in(page):
    try:
        button(page, "Notebook").wait_for()
    except BrowserTimeout:
        raise AssertionError("the reader didn't open:\n" + tree(page)[:1500]) from None
    assert not page.get_by_role("textbox", name="Username").count()


def turned(page):
    page.keyboard.press("PageDown")
    page.wait_for_timeout(700)


def message_box(page, app):
    """The box where a question for the AI is written, on the page of all chats."""
    page.goto(f"{app.wp.origin}/reader/#/ask")
    page.reload()
    accessible(page)
    return page.locator("flt-semantics-host").locator("textarea").last


def run(engines):
    with sync_playwright() as pw:
        for name in engines:
            with secure_study(FURTHER) as (wp, book, reader, door), TemporaryDirectory() as profile:
                app = App(getattr(pw, name), name, Path(profile), wp)

                def say(text):
                    print(name, app.context.browser.version if app.context.browser else "", text, "passed", flush=True)

                edition = wp.request(f"books/{book}/prepare", method="POST", session=reader)[0]["editionId"]

                def place():
                    found = wp.request(f"editions/{edition}/progress", session=reader, status=(200, 204))[0]
                    return (found["href"], found["offset"]) if found else None

                before = place()
                page = app.start()
                sign_in(page, "reader")
                still_signed_in(page)
                opened(page)
                turned(page)
                here = until("saved the place", lambda: place() != before and place())
                page.wait_for_timeout(1500)
                here = place()
                # Chromium writes a new sign-in to the disk within half a minute, so it is closed properly this once.
                app.end(closes=name == "chromium")

                page = app.start()
                still_signed_in(page)
                assert place() == here, (place(), here)
                opened(page)
                page.wait_for_timeout(2500)
                assert place() == here, (place(), here)
                say("signed in and at the same place after the browser ended")

                page.goto(f"{wp.origin}/reader/")
                accessible(page)
                assert not page.evaluate(KEPT)
                keep_book(page)
                app.end()
                page = app.start()
                still_signed_in(page)
                # Chromium loses what page storage took last. The database makes it good soon after the start.
                until("listed the kept book", lambda: page.evaluate(KEPT))
                door.shut()
                opened(page)
                say("a book kept just before the browser was killed is still listed and opens without the server")

                turned(page)
                until("kept the place", lambda: page.evaluate(UNSENT))
                app.end()
                door.unlock()
                assert place() == here
                page = app.start()
                still_signed_in(page)
                until("sent the place", lambda: place() != here)
                further = place()
                assert further > here, (further, here)
                say("a place turned to without a connection is sent after the browser was killed")

                box = message_box(page, app)
                focus_field(page, box)
                page.keyboard.type(ASKED, delay=30)
                expect(box).to_have_value(ASKED)
                until("kept the draft", lambda: page.evaluate(DRAFTS, ASKED))
                app.end()
                page = app.start()
                still_signed_in(page)
                box = message_box(page, app)
                focus_field(page, box)
                expect(box).to_have_value(ASKED)
                say("a question typed in a chat and not sent is still in its box after the browser was killed")

                page.goto(f"{wp.origin}/reader/#/notebook")
                page.wait_for_timeout(1500)
                older_notes(page)
                click(page, NOTE)
                click(page, "Edit note")
                field = page.get_by_role("textbox", name="Answer")
                field.click()
                expect(field).to_have_value(re.compile("Jory promised"))
                page.keyboard.press("Control+Home")
                page.keyboard.type(ADDED, delay=30)
                expect(field).to_have_value(re.compile("closed me"))
                door.shut()
                click(page, "Save")
                kept, = until("kept the note", lambda: page.evaluate(WAITING))
                queue, = (key for key in page.evaluate(COPIES) if "notes.waiting" in key)
                assert ADDED in kept["body"], json.dumps(kept)
                app.end()
                door.unlock()
                page = app.start()
                still_signed_in(page)

                def written():
                    notes = wp.request("notebook", session=reader)[0]["notes"]
                    return [note["body"] for note in notes if ADDED.strip() in note["body"]]

                until("sent the note", written)
                page.wait_for_timeout(2000)
                body, = written()
                assert body.count(ADDED.strip()) == 1 and "Jory promised" in body, body
                assert page.evaluate(WAITING) == [] and place() == further
                say("a note whose saving was cut off is sent once after the browser was killed")
                app.end()

                older = wp.request(f"books/{book}/notes", session=reader)[0]["notes"][0]
                note = {key: older[key] for key in ("href", "start", "end", "quote", "chapter")}
                note.update(id=str(uuid4()), body="Written in the build before.")
                waits = [{"kind": "add", "bookId": book, "id": note["id"], "input": note, "operation": str(uuid4())}]

                def there():
                    return any(one["id"] == note["id"] for one in wp.request(f"books/{book}/notes", session=reader)[0]["notes"])

                page = app.before()
                page.evaluate(OLDER, {queue: json.dumps(waits)})
                stale = page.evaluate(COPIES)
                assert queue in stale and "wordperch.offline.copied" in stale, stale
                app.end(closes=True)
                page = app.start()
                still_signed_in(page)
                until("sent what the older build kept", there)
                until("cleared the queue", lambda: page.evaluate(WAITING) == [])
                say("a note an older build left unsent is carried over and sent")

                wp.request(f"notes/{note['id']}", method="DELETE", session=reader, status=204)
                app.end()
                page = app.before()
                page.evaluate(OLDER, stale)
                assert json.loads(page.evaluate(COPIES)[queue]) == waits
                app.end(closes=True)
                page = app.start()
                still_signed_in(page)
                page.wait_for_timeout(6000)
                assert page.evaluate(WAITING) == [] and not there(), "a deleted note came back"
                say("a deleted note stays deleted when a crash and an older build bring its unsent copy back")
                app.end()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--engine", choices=("chromium", "webkit"), action="append")
    run(parser.parse_args().engine or ("chromium", "webkit"))
