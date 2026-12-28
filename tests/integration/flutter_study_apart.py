"""Saved study when the connection, the tab or the browser's storage goes, over HTTPS and under a base path.

    python3 tests/integration/flutter_study_apart.py [--engine chromium|webkit]

The library, the notes and the people are made up. No AI is asked: the server's own list of requests has to stay empty.
"""
import argparse
from contextlib import closing
import re
import sqlite3

from browser import BrowserTimeout, expect, sync_playwright
from flutter_reader import accessible, button, click, note_errors, older_notes
from kavita_contract import PASSPHRASE
from secure_origin import secure_study
from tv_study import EXPLANATION, STORY

PHONE = dict(width=402, height=874)
WELCOMED = "try { localStorage.setItem('wordperch.welcomed', '1') } catch (_) {}"
DENIED = "{ get() { throw new DOMException('denied', 'SecurityError') } }"
STORAGE = {
    "no site data": f"Object.defineProperty(window, 'localStorage', {DENIED});",
    "no room": "Storage.prototype.setItem = () => { throw new DOMException('full', 'QuotaExceededError') };",
    "no database": f"Object.defineProperty(window, 'indexedDB', {DENIED});",
}
# A database that is asked to open and never says a word.
SILENT = """const real = IDBFactory.prototype.open;
IDBFactory.prototype.open = function(name, version) {
  return %s ? new EventTarget() : real.call(this, name, version);
};"""
WAITING = """() => Object.entries(localStorage).filter(([key]) => key.includes('cards.waiting'))
  .flatMap(([, value]) => JSON.parse(value))"""
WAITING_IN_DATABASE = """() => new Promise((resolve, reject) => {
  const open = indexedDB.open('wordperch.offline.lock', 1);
  open.onerror = reject;
  open.onsuccess = () => {
    const store = open.result.transaction('lock').objectStore('lock');
    const names = store.getAllKeys(), values = store.getAll();
    values.onsuccess = () => {
      open.result.close();
      resolve(names.result.flatMap((name, i) => name.startsWith('entry:cards.waiting')
        ? JSON.parse(JSON.parse(values.result[i]).value ?? '[]') : []));
    };
  };
})"""
SENT = "() => !Object.entries(localStorage).some(([key, value]) => key.includes('cards.waiting') && value !== '[]')"
KEPT = """() => { const book = JSON.parse(localStorage.getItem('wordperch.saved.books') || '[]')[0];
  return book && !book.automatic }"""
LEFT_NOTHING = """() => localStorage.getItem('wordperch.saved.books') === null && new Promise((resolve, reject) => {
  const open = indexedDB.open('wordperch.books', 1);
  open.onerror = reject;
  open.onsuccess = () => {
    const kept = open.result.transaction('files').objectStore('files').count();
    kept.onsuccess = () => { open.result.close(); resolve(kept.result === 0); };
  };
})"""
TABLES = ("reader_note", "reading_checkpoint", "reader_study", "ai_operation", "ai_message")


class Evening:
    def __init__(self, browser, wp, book, reader, door):
        self.browser, self.wp, self.book, self.reader, self.door = browser, wp, book, reader, door
        self.writes, self.errors = [], []

    def profile(self, *, person="reader", script=""):
        """A browser profile of its own. Its writes to the server are listed in [writes]."""
        context = self.browser.new_context(viewport=PHONE, ignore_https_errors=True, reduced_motion="reduce")
        context.set_default_timeout(45000)
        context.add_init_script(WELCOMED + script)
        if person:
            name, value = self.wp.sign_in(person)[1].split("=", 1)
            context.add_cookies([dict(name=name, value=value, url=self.wp.origin, httpOnly=True, secure=True)])
        context.on("request", self._note)
        note_errors(context, self.wp.origin, self.errors)
        return context

    def _note(self, request):
        path = request.url.partition("/api/v2/")[2]
        if request.method != "GET" and path and "diagnostics" not in path:
            self.writes.append((request.method, path))

    def open(self, context, route=""):
        page = context.new_page()
        page.goto(f"{self.wp.origin}/reader/#/{route}")
        accessible(page)
        page.wait_for_timeout(1500)
        return page

    def stored(self):
        with closing(sqlite3.connect(self.wp.database)) as db:
            return {table: db.execute(f"SELECT * FROM {table} ORDER BY 1, 2").fetchall() for table in TABLES}

    def card(self):
        notes = self.wp.request("notebook", session=self.reader)[0]["notes"]
        [review] = [note["review"] for note in notes if note.get("review")]
        return review["revision"], review["due"]

    def reviews(self):
        return [path for method, path in self.writes if method == "POST" and path.endswith("notebook/review")]


def tree(page):
    return page.locator("body").aria_snapshot()


def show_card(page):
    page.get_by_role("button", name=re.compile("^Worth remembering")).first.click()
    page.wait_for_timeout(900)
    click(page, "Show answer")


def answer(page, name):
    page.get_by_role("button", name=re.compile("^" + name)).first.click()
    page.wait_for_timeout(1500)


def keep_book(page):
    click(page, "The Lantern")
    page.wait_for_timeout(1500)
    if button(page, "Details").count():
        click(page, "Details")
    page.get_by_role("switch", name=re.compile("Keep on this device")).first.click()
    page.wait_for_function(KEPT)
    page.wait_for_function("() => navigator.serviceWorker?.controller != null")


def opened(page):
    """Opens the book from Home. One that was begun may open at its place without its own page in between."""
    click(page, "The Lantern")
    begin = page.get_by_role("button", name=re.compile("^(Start|Resume|Continue)")).first
    reading = page.get_by_role("button", name=re.compile("^Reading mode")).first
    try:
        begin.or_(reading).first.wait_for()
        if not reading.count():
            begin.click()
        reading.wait_for()
    except BrowserTimeout:
        raise AssertionError("the book didn't open:\n" + tree(page)[:2500]) from None


def silent_database(evening):
    """A kept book still opens, from the server, when a database of the browser never answers."""
    context = evening.profile()
    page = evening.open(context)
    keep_book(page)
    page.close()
    for name, which in {"the kept texts": "name === 'wordperch.books'", "every database": "true"}.items():
        page = context.new_page()
        page.add_init_script(SILENT % which)
        page.goto(f"{evening.wp.origin}/reader/#/")
        accessible(page)
        assert page.evaluate(KEPT), name
        opened(page)
        page.close()
    context.close()


def storage_refused(evening):
    """The reader opens. A review that can't be kept is said to be unsaved, and isn't half sent. One of the two places
    it can be kept in is enough: page storage without a database, or the database when page storage has no room."""
    before = evening.card()
    for name, script in STORAGE.items():
        context = evening.profile(script=script)
        page = evening.open(context, "notebook")
        # A browser without site data can't remember that the reader has been welcomed.
        button(page, "Notebook").or_(button(page, "Start reading")).first.wait_for()
        if not button(page, "Notebook").count():
            click(page, "Start reading")
            click(page, "Notebook")
        show_card(page)
        evening.writes.clear()
        unsaved = page.get_by_text("Review unsaved. Check device storage and try again.").first
        if name == "no site data":
            answer(page, "Got it")
            expect(unsaved).to_be_visible()
            assert not evening.reviews()
        else:
            context.set_offline(True)
            answer(page, "Got it")
            expect(page.get_by_text("Saved on this device. Waiting to sync.").last).to_be_visible()
            expect(unsaved).to_have_count(0)
            assert len(page.evaluate(WAITING if name == "no database" else WAITING_IN_DATABASE)) == 1, name
        assert evening.card() == before, name
        context.close()


def explanation(evening):
    """A saved explanation and its passage open without a connection. The place in the book stays."""
    context = evening.profile()
    page = evening.open(context)
    keep_book(page)
    page.goto(f"{evening.wp.origin}/reader/#/notebook")
    page.wait_for_timeout(1500)
    older_notes(page)
    note = page.get_by_role("button", name=re.compile("^" + re.escape(EXPLANATION))).first
    note.wait_for()
    before = evening.stored()
    evening.writes.clear()
    context.set_offline(True)
    evening.door.shut()
    note.click()
    heading = page.get_by_role("heading", name=EXPLANATION, exact=True)
    heading.wait_for()
    button(page, "Read passage").click()
    page.get_by_text(STORY[:40], exact=False).first.wait_for()
    page.wait_for_timeout(2500)
    page.go_back()
    heading.wait_for()
    page.close()

    # The browser dropped the tab while the server was away: a page that says so, the kept book and a way back.
    page = evening.open(context)
    page.get_by_text("Can't reach your server").first.wait_for()
    assert "The Lantern" in tree(page)
    context.set_offline(False)
    evening.door.unlock()
    click(page, "Try again")
    button(page, "Notebook").wait_for()
    page.wait_for_timeout(2500)
    assert evening.stored() == before and not evening.reviews(), evening.writes
    assert not [path for _, path in evening.writes if "intelligence" in path], evening.writes
    context.close()


def review(evening):
    """A card answered offline in a tab that is then lost. The next tab sends it once, and other profiles see it.
    A second profile's later answer to the same card never counts twice."""
    revision, _ = evening.card()
    first, second = evening.profile(), evening.profile()
    page, other = evening.open(first, "notebook"), evening.open(second, "notebook")
    spare = evening.open(first, "notebook")
    show_card(page)
    show_card(other)
    first.set_offline(True)
    answer(page, "Got it")
    page.get_by_text("Saved on this device. Waiting to sync.").first.wait_for()
    kept, = page.evaluate(WAITING)
    page.close()
    evening.writes.clear()
    first.set_offline(False)
    back = evening.open(first, "notebook")
    for tab in (back, spare):
        tab.wait_for_function(SENT)
    back.wait_for_timeout(3000)
    assert kept["revision"] == revision and evening.reviews() == ["notebook/review"], evening.writes
    assert evening.card() == (revision + 1, False)

    answer(other, "Again")
    other.wait_for_function(SENT)
    other.get_by_text("We kept the latest version.").first.wait_for()
    assert evening.card() == (revision + 1, False)
    first.close()
    second.close()


def sign_in(page, person):
    for field, words in (("Username", person), ("Password", PASSPHRASE)):
        page.get_by_role("textbox", name=field).first.click()
        page.wait_for_timeout(700)
        page.keyboard.type(words, delay=30)
        page.wait_for_timeout(300)
    page.get_by_role("button", name="Sign in", exact=True).first.click()


def nothing_of_the_first(page):
    text = tree(page)
    assert not re.search("Lantern|Mara|Jory|card is ready", text), text


def next_person(evening):
    """Someone else in the same browser sees nothing of the one before, online or not."""
    context = evening.profile(person=None)
    page = evening.open(context)
    sign_in(page, "reader")
    button(page, "Notebook").wait_for()
    page.wait_for_timeout(2500)
    keep_book(page)
    page.goto(f"{evening.wp.origin}/reader/#/")
    page.reload()
    accessible(page)
    click(page, "Account")
    page.get_by_role("button", name=re.compile("^Account")).last.click()
    click(page, "Sign out")
    page.wait_for_timeout(1200)
    page.get_by_role("button", name="Sign out", exact=True).last.click()
    page.get_by_role("textbox", name="Username").first.wait_for()
    page.wait_for_function(LEFT_NOTHING)
    context.set_offline(True)
    page.reload()
    accessible(page)
    page.get_by_text("reach your server").first.wait_for()
    nothing_of_the_first(page)
    context.set_offline(False)
    page.reload()
    accessible(page)
    sign_in(page, "robin")
    page.get_by_text("Welcome, robin").first.wait_for()
    nothing_of_the_first(page)
    page.goto(f"{evening.wp.origin}/reader/#/notebook")
    page.wait_for_timeout(2500)
    nothing_of_the_first(page)
    context.close()


def run(engines):
    with sync_playwright() as pw:
        for name in engines:
            flags = {"args": ["--mute-audio", "--ignore-certificate-errors"]} if name == "chromium" else {}
            with secure_study() as (wp, book, reader, door), getattr(pw, name).launch(**flags) as browser:
                evening = Evening(browser, wp, book, reader, door)
                for part in (silent_database, storage_refused, explanation, review, next_person):
                    part(evening)
                    print(name, browser.version, part.__name__.replace("_", " "), "passed", flush=True)
                assert not wp.asked and wp.request("me/intelligence/usage", session=reader)[0] == []
                assert not evening.errors, evening.errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--engine", choices=("chromium", "webkit"), action="append")
    run(parser.parse_args().engine or ("chromium", "webkit"))
