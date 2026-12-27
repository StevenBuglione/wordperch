"""An app and a server of two different versions, and updates that meet a full disk or lose the network (#80).

tests/integration/server_manager.py runs this with --mixed-only in each of its virtual machines. --bundle and --newer are
real bundles. The apps are the web readers inside them, which share all of their Dart code with the phone apps, at a
phone's size in Chromium. A page that is already open keeps its version, and one opened later gets the files of the
version asked for, whichever server is running. So an old app meets the new server and a new app the old one, each
already open and opened cold. It needs Playwright and CHROME_BIN, and port 8785 free on this computer: the app's
address has to be the one the server in the machine knows.
"""
from contextlib import contextmanager
import json
import mimetypes
import re
import shlex
import socket
import subprocess
import tarfile
import time
from urllib.parse import urlsplit

import server_diary
import server_firsts
from browser import sync_playwright
from flutter_reader import accessible, click, sign_in
from intelligence_demo import sample_publication
from server_journey import FOLDER, Reader, begins
from server_nights import done
from server_setup import ORIGIN, PASSWORD

SETTLED = ("home", "library", "notebook", "chats", "authors", "series", "highlights", "inbox", "export", "settings",
           "settings/home", "settings/devices", "settings/intelligence", "settings/fonts", "admin")
# What a signed-out page and a reader who isn't the admin are always told.
USUAL = {("GET", "me", 401), ("GET", "admin/overview", 403), ("GET", "plugin-views", 401)}
# What an older server doesn't have yet: the app then shows no question (before 285), no helpers (before 287) and no
# projects (before 291).
NOT_YET = r"^(GET books/[^/]+/question|GET me/helpers|PUT me/helpers/clock|GET me/ai/projects) 404$"
NO_COVER = r"^GET books/[^/]+/cover 404$"
LANTERN = ["The lantern by the quay glowed steadily. " * 120] * 12
# The steps of an update after which the disk is filled. The earlier ones need the room themselves.
FILLED = ("unpack", "rehearse", "stop", "backup", "switch", "start", "ready", "keep")
OUTDATED = re.compile("update (the|this|wordperch) ?app|too old|newer version of the app", re.I)


# A busy computer takes several times as long for the same step, and slow isn't what this looks for.
PATIENCE = 4


def until(check, what, seconds=60):
    end = time.monotonic() + seconds * PATIENCE
    while time.monotonic() < end:
        if found := check():
            return found
        time.sleep(.3)
    raise AssertionError(what() if callable(what) else what)


def web(bundle, folder):
    """The web reader inside a bundle."""
    folder.mkdir()
    with tarfile.open(bundle) as packed:
        subprocess.run(["tar", "--zstd", "-xf", "-", "-C", folder, "web"], check=True,
                       input=packed.extractfile("files.tar.zst").read())
    return folder / "web"


@contextmanager
def reached(machine):
    """The machine's own port 8785, at the same address here. It fails when something here already uses it."""
    *start, person = machine.ssh("ada")
    # Longer than any time the machine is without its network, or SSH would give up and not the app.
    start = [part.replace("ServerAliveCountMax=3", "ServerAliveCountMax=60") for part in start]
    tunnel = subprocess.Popen([*start, "-N", "-o", "ExitOnForwardFailure=yes", "-L", "127.0.0.1:8785:127.0.0.1:8785", person])
    try:
        def answers():
            assert tunnel.poll() is None, "port 8785 on this computer isn't free"
            with socket.socket() as probe:
                return probe.connect_ex(("127.0.0.1", 8785)) == 0
        until(answers, "the machine's port can't be reached")
        yield
    finally:
        tunnel.kill()
        tunnel.wait()


class App:
    """One person's phone with one version of the app."""

    def __init__(self, browser, name, files):
        self.name, self.files, self.wrong, self.places = name, files, [], []
        self.context = browser.new_context(viewport={"width": 402, "height": 874}, service_workers="block",
                                           reduced_motion="reduce")
        self.context.set_default_timeout(90000)
        self.context.route(ORIGIN + "/reader/**", self.serve)
        self.page = None

    def serve(self, route):
        path = urlsplit(route.request.url).path.removeprefix("/reader/") or "index.html"
        file = (self.files / path).resolve()
        if not file.is_relative_to(self.files) or not file.is_file():
            return route.fulfill(status=404)
        return route.fulfill(body=file.read_bytes(), content_type=mimetypes.guess_type(path)[0] or "application/octet-stream")

    def told(self, what, request, status=None):
        """Every reading place the app sends, when it left and what came back."""
        if request.method != "GET" and "/progress" in request.url:
            sent = (request.post_data or "")[:160]
            self.places.append((round(time.monotonic(), 1), what, request.method, urlsplit(request.url).path[-60:], status, sent))

    def heard(self, answer):
        self.told("answered", answer.request, answer.status)
        if "/api/v2/" not in answer.url or answer.status < 400:
            return
        path = urlsplit(answer.url).path.partition("/api/v2/")[2]
        if (answer.request.method, path, answer.status) not in USUAL:
            self.wrong.append(f"{answer.request.method} {path} {answer.status}")

    def opens(self):
        """A cold start: a new page with this version's files."""
        if self.page:
            self.page.close()
        self.page = self.context.new_page()
        self.page.on("response", self.heard)
        self.page.on("request", lambda request: self.told("sent", request))
        self.page.on("requestfailed", lambda request: self.told("failed", request, request.failure))
        self.page.on("pageerror", lambda error: self.wrong.append(str(error)))
        self.page.goto(ORIGIN + "/reader/")
        accessible(self.page)
        self.page.wait_for_timeout(2500)

    def signs_in(self):
        sign_in(self.page, "ada", PASSWORD)
        welcome = self.page.get_by_role("button", name="Start reading", exact=True)
        library = self.page.get_by_role("button", name="Library", exact=True)
        until(lambda: welcome.count() or library.count(), lambda: f"{self.name}: nothing after signing in: {self.shows()}", 60)
        if welcome.count():
            click(self.page, "Start reading")
            until(library.count, lambda: f"{self.name}: the welcome page stays: {self.shows()}", 60)

    def goes(self, place):
        self.page.evaluate("place => { location.hash = '#/' + place }", place)
        self.page.wait_for_timeout(1500)

    def shows(self):
        return self.page.locator("body").aria_snapshot()

    def looks_around(self):
        """Every main page once: each has something on it, and none asks for another version of the app."""
        before = ""
        for place in SETTLED:
            self.goes("" if place == "home" else place)
            until(lambda: self.shows() != before and len(self.shows()) > 60, lambda: f"{self.name}: {place} never came after {before}", 30)
            words = self.shows()
            before = words
            assert not OUTDATED.search(words), (self.name, place, words)

    def went_well(self, *expected):
        """Nothing was refused and nothing failed since the last look, except what the caller expects."""
        wrong, self.wrong = [one for one in self.wrong if not any(re.search(like, one) for like in (NO_COVER, *expected))], []
        assert not wrong, (self.name, wrong)

    def opens_book(self):
        self.goes("library")
        lantern = self.page.get_by_role("button", name=re.compile("^The Lantern")).first
        until(lantern.count, lambda: f"{self.name}: the Library has no Lantern: {self.shows()}")
        lantern.click()
        self.page.wait_for_timeout(1500)
        start = self.page.get_by_role("button", name=re.compile("^(Start|Resume)$")).first
        until(start.count, lambda: f"{self.name}: The Lantern can't be opened: {self.shows()}")
        start.click()
        self.page.wait_for_timeout(2500)

    def number(self):
        """The page the open book is on, or nothing while no book is there."""
        found = re.search(r'button "(?:About )?(\d+) of \d+"', self.shows())
        return int(found[1]) if found else None

    def turns(self, pages=2):
        """Turns pages of the open book and sees each one turn: a key pressed before the book is there does nothing."""
        until(self.number, lambda: f"{self.name}: no open book: {self.shows()}", 60)
        for _ in range(pages):
            before = self.number()
            self.page.keyboard.press("PageDown")
            until(lambda: self.number() not in (None, before), lambda: f"{self.name}: page {before} never turned: {self.shows()}", 60)

    def starts_note(self, title, line):
        self.goes("notebook")
        fresh = self.page.get_by_role("button", name="New page", exact=True)
        for _ in range(3):
            end = time.monotonic() + 15
            while not fresh.count() and time.monotonic() < end:
                time.sleep(.3)
            if fresh.count():
                break
            print(f"{self.name}: asked for the Notebook and got {self.page.url}, so asked again", flush=True)
            self.goes("notebook")
        until(fresh.count, lambda: f"{self.name}: no New page at {self.page.url}: {self.wrong} {self.shows()}", 60)
        click(self.page, "New page")
        heading = self.page.get_by_role("textbox", name="Title", exact=True)
        until(heading.count, lambda: f"{self.name}: no new page came: {self.shows()}")
        self.writes(title, heading)
        self.page.keyboard.press("Enter")
        self.page.wait_for_timeout(3000)
        self.writes(line)

    def writes(self, words, field=None):
        """Types once a field has the cursor: before that the keys go nowhere."""
        try:
            until(lambda: self.page.evaluate("['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName)"), "no cursor", 5)
        except AssertionError:
            assert field, f"{self.name}: nowhere to write {words}: {self.shows()}"
            field.last.click()
        self.page.wait_for_timeout(1000)
        self.page.keyboard.type(words, delay=40)
        until(lambda: words.strip() in self.shows(), lambda: f"{self.name}: the page has no {words}: {self.shows()}", 15)

    def away(self, gone):
        self.context.set_offline(gone)


class Server:
    """What the server in the machine holds, read from its database and through one more signed-in person's calls."""

    def __init__(self, machine, wp, reader):
        self.machine, self.wp, self.reader = machine, wp, reader

    def lantern(self):
        rows = self.wp.sql("SELECT utf16_offset FROM reading_checkpoint WHERE href='a.xhtml'")
        return rows[0][0] if rows else 0

    def notes(self):
        """Every Notebook page with its lines, as the app would get them."""
        found = {}
        for page in done(self.machine, "jar", "GET", "me/notebook/pages")["pages"]:
            blocks = done(self.machine, "jar", "GET", "me/notebook/pages/" + page["id"])["blocks"]
            found[page["title"]] = [block["text"] for block in blocks]
        return found

    def holds(self, title, *lines):
        end = time.monotonic() + 90 * PATIENCE
        while not all(line in " ".join((found := self.notes()).get(title, [])) for line in lines):
            assert time.monotonic() < end, f"{title}: {lines} never came, only {found}"
            time.sleep(1)

    def whole(self, build, place):
        """The right build runs, and what was there from the start still is."""
        status = self.wp.status()
        assert (status["ready"], status["release"]["build"]) == (True, build), status
        found = self.reader.call("GET", "progress")
        assert found["offset"] == place and self.reader.text() == self.reader.page, found
        assert self.reader.files() == self.reader.kept, "a book or the key changed"
        assert self.wp.sql("SELECT integrity_check FROM pragma_integrity_check") == [["ok"]]


def reads_and_writes(app, server, title):
    """A book read further and a new page in the Notebook, both kept by the server."""
    before = server.lantern()
    app.opens_book()
    app.turns()
    app.goes("library")
    until(lambda: server.lantern() > before, lambda: f"{app.name}: the server never got the place, the app sent {app.places}")
    app.starts_note(title, "First line.")
    server.holds(title, "First line.")


# No plugin here has films, so a film and two people's evenings go in by hand, as the server itself would store them.
FILM = """INSERT INTO screen_works(id,kind,title,name,filed,added_at) VALUES('harbour-film','FILM','The Harbour','the harbour','harbour',1800000000);
INSERT INTO screen_identifiers VALUES('harbour-film','name','the harbour|');
INSERT INTO watch_places SELECT id,'harbour-film',600000,5400000,NULL,1,1800000000000,'Tablet' FROM library_reader;
INSERT INTO watch_history SELECT 'evening-'||id,id,'harbour-film',1799999000000,1800000000000 FROM library_reader;
INSERT INTO watch_off_tv SELECT id,'harbour-film' FROM library_reader;"""
WATCHED = "SELECT count(*) FROM {} WHERE work='harbour-film'"
WATCHING = ("watch_places", "watch_history", "watch_off_tv")


def knows_films(server):
    return server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name='watch_places'") == [[1]]


def watches_and_adds_dates(server):
    """What build 286 brought: a place in a film, dates of the server's own that come back every year, no holidays."""
    server.wp.sql(FILM)
    assert server.wp.sql(WATCHED.format("watch_places"))[0][0] > 0
    for date in ({"title": "Winter club", "starts": "2027-01-04", "ends": "2027-01-05", "words": ["snow"]},
                 {"title": "Founding day", "starts": "2020-05-04", "ends": "2020-05-04", "yearly": True}):
        done(server.machine, "jar", "POST", "admin/home/dates", date)
    done(server.machine, "jar", "PUT", "admin/home", {"holidays": False})


def films_and_dates_went_back(server, left_out):
    """They are there again, or the answer names what this version has no place for."""
    named = " ".join(left_out)
    if knows_films(server):
        assert all(server.wp.sql(WATCHED.format(table))[0][0] > 0 for table in WATCHING), left_out
        assert "film" not in named and "date" not in named, left_out
    else:
        for what in ("places in films", "films watched", "films kept off shared screens", "holidays", "without words"):
            assert what in named, (what, left_out)
    dates = {date["title"] for date in done(server.machine, "jar", "GET", "admin/home")["dates"]}
    assert dates == {"Winter club", "Founding day"}, dates


def has_helpers(server):
    return server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name='helper'") == [[1]]


HELPER = {"what it is": "SELECT id, name, chosen, version, state FROM helper",
          "its books": "SELECT list, position, book_id, value FROM helper_row ORDER BY 1, 2",
          "its next time": "SELECT rule, nth, next_day FROM helper_due ORDER BY 1, 2",
          "what it did": "SELECT operation, ended, message FROM helper_run ORDER BY 1"}


# What build 288 brought: helpers that wait for a book, and the books they put in a collection.
NOTICING = {"what it waits for": "SELECT rule, kind FROM helper_waits ORDER BY 1, 2",
            "what it put in a collection": "SELECT run_id, shelf_id, book_id FROM helper_run_shelf ORDER BY 1, 2, 3"}


def helpers_notice(server):
    return server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name IN ('helper_waits', 'helper_run_shelf')") == [[2]]


def asked_of_helper(server):
    asked = {**HELPER, **NOTICING} if helpers_notice(server) else HELPER
    return {what: server.wp.sql(sql) for what, sql in asked.items()}


def notices_a_book(server):
    """This helper has no such rule, and there is no collection here, so both are put into the database by hand."""
    for sql in ("INSERT INTO helper_waits SELECT id, principal_id, 'pick', 'book.finished' FROM helper",
                "INSERT INTO reader_shelf(id, principal_id, kind, name, position, created_at, updated_at) "
                "SELECT 'shelf-by-helper', principal_id, 'collection', 'Finished', 9, 1800000000, 1800000000 FROM helper",
                "INSERT INTO helper_run_shelf SELECT r.id, r.principal_id, 'shelf-by-helper', s.id "
                "FROM helper_run r, (SELECT id FROM library_series LIMIT 1) s"):
        server.wp.sql(sql)


def keeps_a_helper(server):
    """What build 287 brought: a helper that picks a book each week. It has run once, has a book and knows its next time."""
    ask = lambda method, path, body: done(server.machine, "jar", method, path, body)
    wanted = {"example": "sunday-pick", "changes": [], "zone": "America/New_York"}
    preview = ask("POST", "me/helpers/preview", wanted)
    kept = ask("POST", "me/helpers", {**wanted, "fingerprint": preview["fingerprint"],
                                      "operationId": "00000000-0000-4000-8000-000000000001"})
    ask("POST", f"me/helpers/{kept['id']}/press", {"operationId": "00000000-0000-4000-8000-000000000002", "rule": "pick"})
    if not server.wp.sql(HELPER["its books"]):
        # Both books here are being read, so it had none to pick.
        server.wp.sql("INSERT INTO helper_row SELECT h.id, h.principal_id, 'picks', 0, s.id, "
                      "'{\"values\":{\"book\":{\"book\":\"' || s.id || '\"}},\"reached\":[]}' "
                      "FROM helper h, (SELECT id FROM library_series LIMIT 1) s")
    if helpers_notice(server):
        notices_a_book(server)
    found = asked_of_helper(server)
    assert all(found.values()), found
    return found


def helper_went_back(server, before, left_out):
    """It is there as it was, or the answer names it."""
    if has_helpers(server):
        found = asked_of_helper(server)
        assert found == {what: before[what] for what in found}, (before, found, left_out)
        for kind in ("helpers: ", "what helpers put in collections: "):
            assert any(one.startswith(kind) for one in left_out) == (len(found) < len(before)), (kind, left_out)
    else:
        assert any(one.startswith("helpers: ") for one in left_out), left_out


OPEN_ACCOUNT = "SELECT provider, label, page, held, since FROM reader_ai_unresolved ORDER BY principal_id, provider"


def knows_open_accounts(server):
    return server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name='reader_ai_unresolved'") == [[1]]


def leaves_an_account_open(server):
    """What build 288 brought: the note that a disconnected AI account may still be open. No account is used here."""
    server.wp.sql("INSERT INTO reader_ai_unresolved SELECT id,'claude','Claude','https://claude.ai/',1,1800000000 "
                  "FROM library_reader")
    found = server.wp.sql(OPEN_ACCOUNT)
    assert found
    return found


def open_account_went_back(server, before, left_out):
    """The note is there as it was, or the answer names it."""
    if knows_open_accounts(server):
        assert server.wp.sql(OPEN_ACCOUNT) == before
    else:
        assert any(one.startswith("AI accounts that may still be open at their provider: ") for one in left_out), left_out


def finishes_a_book(server):
    """A book marked as finished."""
    book = server_diary.printed(server)
    now = int(server.machine.run("date +%s")) - 60
    done(server.machine, "jar", "POST", "me/stats/finishes", {"bookId": book, "to": now})
    found = finished(server)
    assert found[book] == [now], found
    return found


def finished(server):
    return {book["bookId"]: book["finishes"] for book in done(server.machine, "jar", "GET", "me/stats")["books"] if book["finishes"]}


LINKS = "SELECT id, removed_at IS NOT NULL, why, quote, other_quote FROM notebook_pair ORDER BY id"
LINKED = [["link-kept", 0, "Both wait for a light.", "The first words.", "The other words."], ["link-removed", 1, "", "", ""]]
LINKED_PAGES = ("About the first book", "About the second book")


def knows_links(server):
    return server.wp.sql("SELECT count(*) FROM sqlite_master WHERE name='notebook_pair'") == [[1]]


def links_two_books(server):
    """What build 289 brought: lines in the notes on two books that belong together. A model finds them, so they go into the
    database by hand. The person then removes one of the two."""
    ask = lambda method, path, body=None: done(server.machine, "jar", method, path, body)
    read = server.wp.sql("SELECT DISTINCT e.id, e.series_id FROM reading_checkpoint p JOIN reading_edition e ON e.id=p.edition_id "
                         "ORDER BY 1 LIMIT 2")
    assert len(read) == 2, read
    for page, title, (_, book) in zip(("first-page", "second-page"), LINKED_PAGES, read):
        ask("POST", "me/notebook/pages", {"operationId": "make-" + page, "id": page, "title": title, "book": book, "blocks": [
            {"id": f"line-{number}", "kind": "paragraph", "text": f"Line {number} of the {page}."} for number in (1, 2)]})
    source = lambda edition, book: json.dumps({"kind": "passage", "book": book, "edition": edition, "href": "a.xhtml",
                                               "start": 0, "end": 1, "chapter": 1})
    places = json.dumps([{"book": book, "edition": edition, "section": 0, "offset": 0} for edition, book in read])
    (first, one), (second, other) = read
    for name, line in (("link-kept", 1), ("link-removed", 2)):
        words = [name, "first-page", f"line-{line}", one, source(first, one), "The first words.", "second-page",
                 f"line-{line}", other, source(second, other), "The other words.", "Both wait for a light.", places]
        held = ",".join("'" + word + "'" for word in words)
        server.wp.sql("INSERT INTO notebook_pair(principal_id,id,page_id,block_id,book_id,source,quote,other_page_id,"
                      "other_block_id,other_book_id,other_source,other_quote,why,places,created_at) "
                      f"SELECT principal_id,{held},1800000000000 FROM notebook_page WHERE id='first-page'")
    shown = ask("GET", "me/notebook/pages/first-page")["pairs"]
    assert len(shown) == 2, shown
    ask("DELETE", "me/notebook/pairs/link-removed")
    links_are_whole(server)


def links_are_whole(server):
    """One link is shown with its words. The removed one is remembered without them, so it is never made again."""
    assert server.wp.sql(LINKS) == LINKED, server.wp.sql(LINKS)
    shown = done(server.machine, "jar", "GET", "me/notebook/pages/first-page")["pairs"]
    assert [pair["id"] for pair in shown] == ["link-kept"], shown


def links_went_back(server, left_out):
    """They are there as they were, or the answer names them."""
    named = [one for one in left_out if one.startswith("notes on two books that belong together: ")]
    if knows_links(server):
        assert not named, left_out
        links_are_whole(server)
    else:
        assert len(named) == 1 and "(2)" in named[0], left_out


def updates_again(machine, wp, server, three, file, lost, left_out, say):
    """The same newer version once more. What the older one had no place for returns by itself, and the kept file adds nothing."""
    notes = [note["message"] for note in wp.ask("update --file three.tar --unsigned")["notes"]]
    server.whole(three, 40)
    if lost:
        assert notes == ["1 thing the version before had no place for is back: notes on two books that belong together."], notes
    else:
        assert all(one.partition(":")[0] in " ".join(notes) for one in left_out), (left_out, notes)
    if knows_links(server):
        links_are_whole(server)
    said = json.loads(machine.run(f"~/.local/bin/wordperch backup import-writes {shlex.quote(file)}").splitlines()[-1])
    assert not said["applied"] and not said["removed"], said
    say(f"updated again: {' '.join(notes) or 'nothing had been left out.'} Adding the kept file after that changed nothing")
    if knows_links(server):
        links_are_whole(server)


def leaves(app, words):
    """The connection goes while a page of the Notebook is open, and the person writes on."""
    app.away(True)
    app.writes(words)


def network(machine, there):
    with socket.socket(socket.AF_UNIX) as monitor:
        monitor.connect(str(machine.work / "monitor"))
        monitor.recv(4096)
        monitor.sendall(f"set_link net {'on' if there else 'off'}\n".encode())
        time.sleep(.5)


def begins_update(machine, wp, name):
    machine.run("rm -f begun; systemd-run --user --quiet --collect --unit=ask-update "
                f"{wp.command.replace('~', '/home/ada')} update --file /home/ada/{name}.tar --unsigned")


def fills(machine, spare=0):
    """Takes all the room there is, except `spare` bytes. The room only administrators may use goes too."""
    machine.run("room=$(($(stat -f -c '%f*%S' /home) - " + str(spare) + ")); [ $room -gt 0 ] && "
                "fallocate -l $room /home/filler; sync; [ " + str(spare) + " -gt 0 ] || "
                "dd if=/dev/zero of=/home/filler2 bs=4k 2>/dev/null; true", user="root")


def frees(machine):
    machine.run("rm -f /home/filler /home/filler2; sync", user="root")


def with_a_full_disk(machine, wp, server, one, three):
    fills(machine, 60 << 20)
    problem = wp.ask("update --file three.tar --unsigned", expected=4)
    assert problem["code"] == "disk_space", problem
    frees(machine)
    server.whole(one, 40)
    print(f"{machine.system}: refused at once without enough room, and nothing changed", flush=True)
    for step in FILLED:
        begins_update(machine, wp, "three")
        machine.run(f"for i in $(seq 60000); do grep -Eq '\"step\": ?\"{step}\"' {FOLDER}/operation.json && "
                    f"grep -Eq '\"finished\": ?false' {FOLDER}/operation.json && break; sleep .002; done")
        fills(machine)
        time.sleep(25)
        reading = machine.run("curl -s -m 5 -o /dev/null -w '%{http_code}' http://127.0.0.1:8785/health/ready || true")
        frees(machine)
        status = wp.settle()
        build = status["release"]["build"]
        assert build in (one, three), status
        server.whole(build, 40)
        kept = " ".join(server.notes()["Old app, old server"])
        assert "First line." in kept and "Written while the server was updated." in kept, kept
        machine.run("systemctl --user stop ask-update.service 2>/dev/null || true")
        print(f"{machine.system}: disk full from {step}: answered {reading or 'nothing'} meanwhile, "
              f"then {'went on' if build == three else 'stayed'} on {build}", flush=True)
        if build == three:
            wp.ask("rollback")
            server.whole(one, 40)


def check(machine, wp, files, book, work):
    one, three = (files[name][1] for name in ("one", "three"))
    say = lambda words: print(f"{machine.system}: {words}", flush=True)
    begins(machine, wp, book)
    reader = Reader(machine, wp)
    reader.reads_to(40)
    server_diary.records(machine, work)
    (work / "lantern.epub").write_bytes(sample_publication(LANTERN))
    machine.send(work / "lantern.epub", "Novels/lantern.epub")
    until(lambda: len(done(machine, "jar", "GET", "books")["books"]) >= 2, "the server never found the second book", 150)
    server = Server(machine, wp, reader)
    until(lambda: server_diary.shelved(machine), "the server never found the series", 150)
    server_diary.in_order(server)
    server_diary.listens(server, server_diary.HEARD)
    with reached(machine), sync_playwright() as play:
        browser = play.chromium.launch()
        old = App(browser, f"app {one}", web(files["one"][0], work / "old"))
        old.opens()
        old.signs_in()
        old.looks_around()
        reads_and_writes(old, server, "Old app, old server")
        old.went_well()
        say("the old app worked with its own server")

        leaves(old, " Written while the server was updated.")
        begins_update(machine, wp, "three")
        network(machine, False)
        time.sleep(30)
        network(machine, True)
        machine.wait()
        assert wp.settle()["release"]["build"] == three
        server.whole(three, 40)
        say("the update finished while the computer had no network")
        server_diary.heard(server, server_diary.HEARD)
        server_diary.in_order(server)
        old.away(False)
        server.holds("Old app, old server", "First line.", "Written while the server was updated.")
        reads_and_writes(old, server, "Open old app, new server")
        old.looks_around()
        old.went_well()
        old.opens()
        old.looks_around()
        reads_and_writes(old, server, "Old app, new server")
        old.went_well()
        say("the old app, open and opened again, worked with the new server and sent what was waiting")

        new = App(browser, f"app {three}", web(files["three"][0], work / "new"))
        new.opens()
        new.signs_in()
        new.looks_around()
        reads_and_writes(new, server, "New app, new server")
        new.went_well()
        films = knows_films(server)
        if films:
            watches_and_adds_dates(server)
        helper = keeps_a_helper(server) if has_helpers(server) else None
        account = leaves_an_account_open(server) if knows_open_accounts(server) else None
        diary = server_diary.keeps_a_diary(server) if helper and server_diary.knows_diaries(server) else None
        done_books = finishes_a_book(server)
        paper = server_diary.written(server, diary) if diary else None
        done_books = finished(server) if diary else done_books
        if helper:
            server_diary.pauses(server, "sunday-pick")
            helper = asked_of_helper(server)
        server_diary.listens(server, server_diary.HEARD * 2)
        looked_up = server_diary.looks_up(server)
        firsts = server_firsts.Firsts(server)
        firsts.arrives(work)
        first_seen = firsts.seen()
        projects = firsts.knows_projects()
        if projects:
            made, chats = firsts.makes_project(), firsts.chats()
            begun = firsts.begins_again()
        say(f"{len(first_seen)} looks at an EPUB, a PDF and a recording that this version was the first to open")
        links = knows_links(server)
        if links:
            links_two_books(server)
        leaves(new, " Written while the server went back.")
        furthest = server.lantern()
        kept = wp.ask("rollback")["kept"]
        server.whole(one, 40)
        if kept:
            assert kept["brought"] and not kept["addBack"], kept
            written = json.loads(machine.run(f"cat {shlex.quote(kept['file'])}"))
            kinds = {f"{name} {what}": len(rows) for name, lists in written["kinds"].items() for what, rows in lists.items() if rows}
            say(f"came back: {kept['brought']}, from a file with {kinds}")
            say(f"left out: {kept['leftOut'] or 'nothing'}")
        else:
            say("the older version can open the database, so only the program went back")
        left_out = kept["leftOut"] if kept else []
        if films:
            films_and_dates_went_back(server, left_out)
        if helper:
            if diary and not server_diary.knows_diaries(server):
                assert any("know what they do" in one for one in left_out), left_out
            else:
                helper_went_back(server, helper, left_out)
        if account:
            open_account_went_back(server, account, left_out)
        if links:
            links_went_back(server, left_out)
        assert finished(server) == done_books, "a finished book didn't come back"
        server_diary.heard(server, server_diary.HEARD * 2)
        server_diary.in_order(server)
        chosen_is_back = server_diary.looked_up(server)["what was chosen"] == looked_up["what was chosen"]
        assert chosen_is_back or any(one.startswith("chosen book details: ") for one in left_out), left_out
        if helper and has_helpers(server):
            assert server_diary.helpers(server)["sunday-pick"]["state"] == "paused"
        if diary:
            assert server_diary.on_paper(server, paper["page"]) == paper
        assert firsts.seen() == first_seen, (firsts.seen(), first_seen)
        if projects:
            assert firsts.place() == begun[0], firsts.place()
        if links:
            for title in LINKED_PAGES:
                assert len(server.notes()[title]) == 2, server.notes()
        assert server.lantern() == furthest, "the place from after the update didn't come back"
        back = {title: " ".join(lines) for title, lines in server.notes().items()}
        for title in ("Open old app, new server", "Old app, new server", "New app, new server"):
            assert "First line." in back.get(title, ""), (title, back)
        assert "Written while the server was updated." in back["Old app, old server"], back
        new.away(False)
        server.holds("New app, new server", "First line.", "Written while the server went back.")
        new.went_well()
        if kept:
            applied = json.loads(machine.run(
                f"~/.local/bin/wordperch backup import-writes {shlex.quote(kept['file'])}").splitlines()[-1])
            assert not applied["applied"] and not applied["removed"], f"adding the same writes again changed something: {applied}"
        say("after going back everything readers wrote since was there, the Notebook too"
            + (", and adding it again changed nothing" if kept else ""))
        new.opens()
        new.looks_around()
        reads_and_writes(new, server, "New app, old server")
        new.went_well(NOT_YET)
        say("the new app, opened again, worked with the old server")
        browser.close()
        if kept:
            lost = links and not knows_links(server)
            updates_again(machine, wp, server, three, kept["file"], lost, kept["leftOut"], say)
            server_diary.heard(server, server_diary.HEARD * 2)
            server_diary.in_order(server)
            if helper:
                assert server_diary.helpers(server)["sunday-pick"]["state"] == "paused"
            if diary:
                assert server_diary.on_paper(server, paper["page"]) == paper
                assert server_diary.helpers(server)[server_diary.DIARY]["state"] == "on"
            assert firsts.seen() == first_seen, (firsts.seen(), first_seen)
            if projects:
                assert (firsts.projects(), firsts.chats()) == (made, chats), firsts.projects()
                assert (firsts.place(), firsts.starts()) == begun, firsts.starts()
            say("the recordings, the paused helper, the diary and what only this version keeps were there after updating again")
            wp.ask("rollback")
            server.whole(one, 40)
    with_a_full_disk(machine, wp, server, one, three)
