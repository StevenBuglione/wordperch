"""From a fresh stock Kavita to the right book, on a phone (#44).

    tools/dev/flutter-reader                                    # and a server, docs/contributing/rust.md
    python3 tests/integration/flutter_fresh_kavita.py [--screens NEW_FOLDER]

A disposable Kavita starts without a book. Its owner sets WordPerch up in the reader and connects it, meets the empty
library, adds books in Kavita, finds one and reads it. Kavita then goes away and comes back, and another Kavita takes
its address. Every account, book and server is made here and goes at the end.
"""
import argparse
from contextlib import contextmanager
from pathlib import Path
import re
from secrets import token_urlsafe
import shutil
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, sleep

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, focus_field, note_errors
from flutter_setup import printed_link
from intelligence_demo import fixture_server, stop, wait_for_server
from kavita_contract import FIXTURES, IMAGE, PASSPHRASE, Kavita, docker, library, routed_kavita, wait_for_catalog

SHELVES = ("Shared", "Alice Private")
# Two copies by one author and a book by another, all called The Glass Harbor.
BOOKS = 3
NAME = "Alex"


@contextmanager
def fresh_kavita(folder):
    """A stock Kavita that shows [folder], and its administrator."""
    run = ("run", "--rm", "-d", "--label", "org.wordperch.fixture=" + token_urlsafe(12),
           "-p", "127.0.0.1::5000", "--tmpfs", "/kavita/config:rw", "-e", "TZ=UTC",
           "--mount", f"type=bind,source={folder},target=/books,readonly", IMAGE)
    try:
        container = docker(*run)
    except subprocess.CalledProcessError:
        # Docker picks the port itself, and now and then another program has it already.
        container = docker(*run)
    try:
        api = Kavita(docker("port", container, "5000/tcp").removeprefix("127.0.0.1:"))
        api.wait()
        admin = api.call("Account/register", body={"username": "keeper", "email": "keeper@wordperch.test",
                                                   "password": "Wp!Admin-9-" + token_urlsafe(24)})["token"]
        key = api.call("Account/create-auth-key", auth=admin, body={"name": "WordPerch", "keyLength": 32})["key"]
        yield api, admin, key
    finally:
        docker("stop", "-t", "5", container)


def scanned(api, admin):
    """Kavita puts a scan off for hours when another one is still running."""
    until = monotonic() + 30
    while api.call("Server/is-task-running", auth=admin, query={"methodName": "ScanLibrary"}):
        assert monotonic() < until, "Kavita is still scanning"
        sleep(.25)
    sleep(.65)


def shelves_of(api, admin):
    made = []
    for name in SHELVES:
        made.append(library(api, admin, name))
        scanned(api, admin)
    return made


class Phone:
    def __init__(self, browser, wp, screens):
        self.context = browser.new_context(viewport={"width": 402, "height": 874}, device_scale_factor=2, has_touch=True)
        self.page = self.context.new_page()
        self.page.set_default_timeout(45000)
        self.wp, self.screens, self.count, self.errors = wp, screens, 0, []
        note_errors(self.context, wp.origin, self.errors)
        self.refused = []
        self.page.on("response", self._answered)
        self.page.on("requestfailed", lambda asked: self.refused.append(
            (round(monotonic()), asked.failure, asked.url.split("/api/v2/")[-1])))

    def _answered(self, response):
        if response.status >= 400:
            self.refused.append((round(monotonic()), response.status, response.url.split("/api/v2/")[-1]))

    def shot(self, name):
        self.count += 1
        if self.screens:
            self.page.wait_for_timeout(700)
            self.page.screenshot(path=self.screens / f"{self.count:02}-{name}.png")
            (self.screens / f"{self.count:02}-{name}.txt").write_text(self.page.locator("body").aria_snapshot())

    def heading(self, name):
        self.page.get_by_role("heading", name=name, exact=True).wait_for()
        self.page.wait_for_timeout(300)

    def enter(self, label, value):
        focus_field(self.page, self.page.get_by_role("textbox", name=label, exact=True))
        self.page.keyboard.insert_text(value)
        self.page.wait_for_timeout(180)

    def open(self):
        self.page.goto("about:blank")
        self.page.goto(self.wp.origin + "/reader/")
        accessible(self.page)


def set_up(phone, link, origin, key):
    """The owner's first use: from the link the server prints to an account with an empty library."""
    page = phone.page
    page.goto(phone.wp.origin + "/reader/" + link[link.index("#"):])
    accessible(page)
    click(page, "Continue")
    phone.heading("Create your account")
    phone.enter("Username", NAME)
    phone.enter("Password", PASSPHRASE)
    click(page, "Continue")
    click(page, "I’ve saved them")
    phone.heading("Find your books")
    phone.shot("find-your-books")
    page.get_by_role("button", name=re.compile("Kavita")).first.click()
    click(page, "Install and continue")
    phone.enter("Kavita address", origin)
    phone.enter("Kavita Auth Key", key)
    phone.shot("connect-kavita")
    click(page, "Continue")
    phone.heading("No books found yet")
    phone.shot("no-books-yet")
    click(page, "Continue")
    for optional in ("Connect an AI", "Invite people"):
        page.get_by_role("heading", name=re.compile(optional + "|Your server is ready|An invitation")).first.wait_for()
        page.wait_for_timeout(400)
        if page.get_by_role("heading", name=optional, exact=True).count():
            click(page, "Continue")
    phone.heading("Your server is ready")
    click(page, "Start reading")
    phone.heading("Welcome, " + NAME)
    click(page, "Start reading")
    page.get_by_text("No books yet").first.wait_for()
    phone.shot("empty-home")
    click(page, "Library")
    page.get_by_text("No books yet").first.wait_for()
    phone.shot("empty-library")


def books_arrive(phone, api, admin, libraries, made, folder):
    """The owner puts books into Kavita, and they are in the library the next time it is opened."""
    for name in SHELVES:
        shutil.copytree(made / "library" / name, folder / name, dirs_exist_ok=True)
    subprocess.run(["chmod", "-R", "a+rX", str(folder)], check=True)
    for count, shelf in enumerate(libraries, 1):
        api.call("Library/scan", auth=admin, method="POST", query={"libraryId": shelf, "force": "true"})
        wait_for_catalog(api, admin, libraries[:count])
        scanned(api, admin)
    until = monotonic() + 150
    while True:
        phone.open()
        click(phone.page, "Library")
        phone.page.wait_for_timeout(3000)
        if phone.page.get_by_text("The Glass Harbor").count():
            break
        assert monotonic() < until, "the books never came"
        sleep(5)
    phone.shot("books-arrived")


def find_and_read(phone):
    """Two books have the same title. The reader opens the one by the author they want and reads it."""
    page = phone.page
    click(page, "Search")
    page.wait_for_timeout(800)
    focus_field(page, page.get_by_role("textbox").first)
    page.keyboard.type("harbor", delay=60)
    wanted = page.get_by_role("button", name="The Glass Harbor, Other Fixture Author", exact=True)
    wanted.wait_for()
    expect(button(page, "The Glass Harbor, best match")).to_be_visible()
    phone.shot("search")
    for back in (True, False):
        wanted.click()
        button(page, "By Other Fixture Author").wait_for()
        if back:
            click(page, "Back")
            wanted.wait_for()
            expect(page.get_by_role("textbox").first).to_have_value("harbor")
    phone.shot("details")
    click(page, "Start")
    page.wait_for_timeout(5000)
    phone.shot("reading")
    page.keyboard.press("ArrowRight")
    page.wait_for_timeout(2500)
    phone.shot("reading-on")
    page.keyboard.press("Escape")
    page.wait_for_timeout(2500)
    phone.shot("closed")


def at_tab(phone, tab):
    phone.open()
    click(phone.page, tab)
    phone.page.wait_for_timeout(3000)


def books_shown(phone):
    at_tab(phone, "Library")
    phone.page.wait_for_timeout(2500)
    return phone.page.get_by_role("button", name=re.compile("^The Glass Harbor, ")).count()


def away_and_back(phone, disconnect, reconnect):
    """Kavita stops answering for a while. Nothing the reader had is gone, and it all works again after."""
    page = phone.page
    disconnect()
    at_tab(phone, "Home")
    button(page, "Resume").wait_for()
    phone.shot("away-home")
    at_tab(phone, "Library")
    phone.shot("away-library")
    assert not page.get_by_text("No books yet").count(), "an unreachable Kavita was shown as an empty library"
    reconnect()
    until = monotonic() + 90
    while books_shown(phone) != BOOKS:
        assert not page.get_by_text("No books yet").count(), "the library was shown as empty after Kavita came back"
        assert monotonic() < until, "the books did not come back"
        phone.open()
    phone.shot("back-library")
    at_tab(phone, "Home")
    button(page, "Resume").wait_for()
    phone.shot("back-home")


def reconnect(phone, key):
    click(phone.page, "Reconnect Kavita")
    click(phone.page, "Use an Auth Key instead")
    phone.enter("Kavita Auth Key", key)
    click(phone.page, "Connect")


def move_to(phone, origin, key):
    """The owner finds another Kavita at the address, moves the server to it and reads there."""
    page = phone.page
    at_tab(phone, "Home")
    phone.heading("Reconnect your library")
    phone.shot("other-home")
    phone.open()
    page.get_by_text("Your library key needs attention.").first.wait_for()
    phone.shot("other-start")
    reconnect(phone, key)
    page.get_by_text("That’s a different Kavita account").first.wait_for()
    phone.shot("other-account")
    click(page, "Cancel")
    page.wait_for_timeout(1000)
    click(page, "Your libraries")
    click(page, "Move to another Kavita")
    page.wait_for_timeout(1500)
    phone.enter("Kavita address", origin)
    phone.enter("Administrator Auth Key", key)
    click(page, "Check the new Kavita")
    page.get_by_text("This looks like a different Kavita").first.wait_for()
    phone.shot("move-review")
    click(page, "Move to this Kavita")
    page.get_by_text("You’ve moved to the new Kavita").first.wait_for()
    phone.shot("moved")
    phone.open()
    reconnect(phone, key)
    page.get_by_text("The Glass Harbor").first.wait_for()
    until = monotonic() + 90
    while books_shown(phone) != BOOKS:
        assert monotonic() < until, "the new Kavita’s books did not come"
        phone.open()
    phone.shot("moved-library")
    page.get_by_role("button", name=re.compile("^The Glass Harbor, Other Fixture Author")).click()
    click(page, "Start")
    button(page, "Close book").wait_for()
    phone.shot("moved-reading")


def verify(browser, screens=None):
    with TemporaryDirectory(prefix="wordperch-fresh-kavita-") as folder:
        made, shelves = Path(folder) / "made", Path(folder) / "shelves"
        subprocess.run(["python3", str(FIXTURES / "generate.py"), str(made)], check=True)
        for name in SHELVES:
            (shelves / name).mkdir(parents=True)
        with fresh_kavita(shelves) as (api, admin, key), routed_kavita(api, True) as (origin, replace):
            libraries = shelves_of(api, admin)
            with fixture_server() as (tmp, _, server, _, env, wp):
                env.pop("WORDPERCH_KAVITA_URL")
                log = tmp / "server.log"
                with log.open("w") as output:
                    process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=output)
                phone = Phone(browser, wp, screens)
                try:
                    wait_for_server(wp, process)
                    set_up(phone, printed_link(log, process)[0], origin, key)
                    books_arrive(phone, api, admin, libraries, made, shelves)
                    find_and_read(phone)
                    port = api.origin.rsplit(":", 1)[1]
                    away_and_back(phone, lambda: replace(0), lambda: replace(port))
                    with fresh_kavita(shelves) as (other, other_admin, other_key):
                        wait_for_catalog(other, other_admin, shelves_of(other, other_admin))
                        replace(other.origin.rsplit(":", 1)[1])
                        move_to(phone, origin, other_key)
                except BaseException:
                    phone.shot("stopped-here")
                    print("last refusals", round(monotonic()), phone.refused[-14:])
                    print("server", *log.read_text().splitlines()[-25:], sep="\n")
                    raise
                finally:
                    phone.context.close()
                    stop(process)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Save a screenshot of every step in this new folder")
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(parents=True)
    with sync_playwright() as pw, pw.chromium.launch() as chrome:
        verify(chrome, args.screens)
