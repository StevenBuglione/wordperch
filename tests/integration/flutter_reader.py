"""Run the release Flutter client and packaged server on loopback."""
from contextlib import ExitStack
import re
from urllib.parse import urlsplit

from browser import BrowserTimeout, expect, sync_playwright

from flutter_contract import reading_server
from kavita_contract import PASSPHRASE
from wording import WORDS


# An upright phone adds the mode in use to the button's name. Other layouts don't.
READING_MODE = re.compile("^Reading mode( (Page|Focus|Listen))?$")
# A note in a list: its own first words, then its chapter and book.
# The sample note in the list of all notes: its own first words and its book. The sample book prints no
# chapter names, so the row has none. A chapter's file name there is a fault.
NOTE = "Who agreed to keep the lantern lit?"
NOTE_ROW = re.compile(rf"^{re.escape(NOTE)}\s+The Lantern$")


def either(*names):
    return re.compile("^(" + "|".join(map(re.escape, names)) + ")$")


def button(page, name):
    """A button by its whole name. The account button counts what is new."""
    if name == WORDS.clientReadingMode:
        return page.get_by_role("button", name=READING_MODE).first
    if name == WORDS.settingsAccount:
        return page.get_by_role("button", name=re.compile(r"^Account( \d+ new)?$")).first
    if name == "The Lantern":
        # A phone's shelves say the author and how much is read after the title.
        return page.get_by_role("button", name=re.compile(r"^The Lantern(, .*)?$")).first
    if name in (WORDS.readerChromePlay, WORDS.readerPlaybackPause):
        # An upright phone has no button for it in Focus. The word itself starts and stops, and says the speed too.
        held = page.get_by_role("button", name=re.compile(rf"^{name}\b.* [\d,.]+ wpm$"))
        return page.get_by_role("button", name=name, exact=True).or_(held).first
    if name == WORDS.libraryStart:
        # The first page of a book that was never opened, wherever it stands: its own page, Home or the welcome.
        return page.get_by_role("button", name=either(WORDS.libraryStart, WORDS.libraryStartReading)).first
    if name == NOTE:
        return page.get_by_role("button", name=NOTE_ROW).first
    return page.get_by_role("button", name=name, exact=True).first


ALL_BOOKS = re.compile(r"^All [\d,.]+ books")


def find_all_books(page):
    """Scrolls a phone's Library to the heading that opens every book. Returns the turns of the wheel it took."""
    heading = page.get_by_role("button", name=ALL_BOOKS).first
    size = page.viewport_size
    page.mouse.move(size["width"] * .5, size["height"] * .5)
    for turns in range(40):
        box = heading.bounding_box() if heading.count() else None
        if box and box["y"] + box["height"] < size["height"] * .7:
            return heading, turns
        page.mouse.wheel(0, 240)
        page.wait_for_timeout(80)
    raise AssertionError("Library has no heading for all of its books")


def speed(page, wpm):
    target = button(page, f"{WORDS.readerGesturesPlaybackSpeed}, {wpm} wpm")
    expect(target).to_be_visible()
    return target


def click(page, name):
    """Press a button. "Reading mode" brings the book's controls up, so it is left alone where they already show:
    a phone keeps them up while assistive technology is on. A phone keeps some reading tools in the More menu."""
    target = button(page, name)
    if name == WORDS.clientReadingMode:
        target.wait_for()
        if not page.get_by_role("button", name=name, exact=True).count():
            return
    if name in (WORDS.settingsDisplay, WORDS.settingsXray, WORDS.readerTalk, WORDS.readerContents, WORDS.appTabAsk) and not target.count() and button(page, WORDS.readerChromeMore).count():
        button(page, WORDS.readerChromeMore).click()
        page.wait_for_timeout(350)
        if name == WORDS.settingsDisplay:
            target = button(page, WORDS.readerThemesSettings)
    target.click()
    page.wait_for_timeout(350)


def older_notes(page):
    """Every highlight and note is one step inside the Notes tab, below the newest ones."""
    every = page.get_by_role("button", name=re.compile(f"^{WORDS.pagesAll}")).first
    expect(page.get_by_role("heading", name=WORDS.appTabNotes, exact=True).first).to_be_attached()
    page.wait_for_timeout(600)
    size = page.viewport_size
    for _ in range(8):
        if every.count():
            break
        page.mouse.move(size["width"] * .6, size["height"] * .6)
        page.mouse.wheel(0, 300)
        page.wait_for_timeout(300)
    every.click()
    page.wait_for_timeout(600)


def scroll_to(page, target):
    """Scroll down until [target] shows, clear of a phone's bottom bar unless the page ends there. Flutter describes only
    what is on screen and just past it."""
    size = page.viewport_size
    page.mouse.move(size["width"] / 2, size["height"] / 2)
    before = None
    for _ in range(40):
        box = target.bounding_box() if target.count() else None
        shown = box and box["y"] >= 0 and box["y"] + box["height"] <= size["height"]
        if shown and (box == before or box["y"] + box["height"] <= size["height"] * .85):
            return target
        before = box
        page.mouse.wheel(0, size["height"] * .3)
        page.wait_for_timeout(250)
    raise AssertionError("Scrolling down never showed it.")


def expect_no_composer(page):
    """Without an AI account, a phone offers to connect one where the message box would be."""
    expect(button(page, WORDS.composerConnect)).to_be_visible()
    expect(page.locator("flt-semantics-host").get_by_role("textbox")).to_have_count(0)
    expect(button(page, WORDS.composerSend)).to_have_count(0)


def reading_modes(page):
    """Open the choice of Page, Focus and Listen. With the controls showing, the button also names the mode in use."""
    button(page, WORDS.clientReadingMode).click()
    page.wait_for_timeout(350)


def choose_tab(page, name):
    page.get_by_role("tab", name=name, exact=True).click()
    page.wait_for_timeout(350)


def settings(page):
    """Open Settings. A phone's account button is Settings."""
    click(page, WORDS.settingsAccount)


def sign_out(page):
    """Sign out from the account menu, or from a phone's Settings, which ask first."""
    account = page.get_by_role("button", name=re.compile(r"^Account (?!\d+ new$)"))
    # The menu or sheet is still arriving when this is called. Wait for whichever way out this layout offers.
    expect(account.or_(button(page, WORDS.settingsSignOut)).first).to_be_visible()
    if not account.count():
        try:
            button(page, WORDS.settingsSignOut).click(timeout=3000)
        except BrowserTimeout:
            # That button was on a page that was leaving, so Settings and its account row are here now.
            expect(account.first).to_be_visible()
    if account.count():
        account.first.click()
        page.wait_for_timeout(350)
        button(page, WORDS.settingsSignOut).click()
    page.wait_for_timeout(350)
    page.get_by_role("button", name=WORDS.settingsSignOut, exact=True).last.click()
    page.wait_for_timeout(350)


def signed_out(page):
    """Wait for the sign-in page, which asks only for a WordPerch account. Returns its username field."""
    username = page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True)
    username.wait_for(timeout=20000)
    expect(button(page, WORDS.optionsAccountSignIn)).to_be_visible()
    assert "Kavita" not in page.locator("body").aria_snapshot(), "the sign-in page names a library"
    page.wait_for_timeout(350)
    return username


def sign_in(page, username="reader", password=PASSPHRASE):
    """Sign in on the page as a reader kavita_contract.WordPerch.join made."""
    focus_field(page, signed_out(page))
    page.keyboard.type(username)
    focus_field(page, page.get_by_role("textbox", name=WORDS.settingsPassword, exact=True))
    page.keyboard.type(password)
    click(page, WORDS.optionsAccountSignIn)


def administration(page):
    """Open Administration from the sign-in page of a browser that holds the admin's session."""
    signed_out(page)
    click(page, WORDS.phoneYourServer)


def focus_field(page, field):
    # Flutter's semantic input can receive DOM focus before the framework
    # attaches its editing client. Let the focus frame finish before sending
    # the entire string in one burst. Keep the exact value assertion.
    field.click()
    expect(field).to_be_focused()
    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done())))")


def accessible(page):
    page.locator("flt-semantics-placeholder").first.evaluate("(node) => node.click()")


def note_errors(context, origin, errors):
    """Add every error a page raises to errors."""
    # The app reports how it ran as its page goes away. WebKit refuses that request and writes this line itself, which
    # Playwright passes on as a page error, split at the first colon. The app keeps the report and sends it again.
    scheme, _, address = origin.partition(":")
    refused = (f"Fetch API cannot load {scheme}", address.removeprefix("/") +
               "/api/v2/me/diagnostics/reports due to access control checks.")
    context.on("weberror", lambda e: errors.append(str(e.error)[:120])
               if (e.error.name, e.error.message) != refused else None)


def hold(page, target, shows):
    """Hold a button until what the hold opens is there, as a person does, and only then let go.

    With a screen reader's tree on, Flutter's web engine keeps a press back for 200 ms and turns it into a tap when the
    release arrives meanwhile. On a busy computer that can happen to a press of a second (ClickDebouncer).
    """
    target.scroll_into_view_if_needed()
    box = target.bounding_box()
    page.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    page.mouse.down()
    shows.wait_for()
    page.mouse.up()


def hold_word(page, x, y):
    """Select a word on a phone, where a tap turns the page at once and a held finger selects."""
    page.mouse.move(0, 0)
    touch = page.context.new_cdp_session(page)
    touch.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
    page.wait_for_timeout(800)
    touch.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
    touch.detach()


def open_reader(browser, origin, width, height, errors, *, allowed_ai_writes=(), service_workers='allow'):
    context = browser.new_context(viewport=dict(width=width, height=height), service_workers=service_workers)
    context.set_default_timeout(9000)
    note_errors(context, origin, errors)
    page = context.new_page()

    def inspect(req):
        path = urlsplit(req.url).path
        if req.url.startswith(("http:", "https:")) and not req.url.startswith(origin + "/"):
            errors.append("Off-origin request")
        if "/ai/" in path and req.method != "GET" and (req.method, path) not in allowed_ai_writes:
            errors.append("Unexpected AI write")

    context.on("request", inspect)
    page.goto(origin + "/reader/")
    accessible(page)
    sign_in(page)
    click(page, WORDS.libraryStartReading)
    click(page, "The Lantern")
    click(page, WORDS.libraryStart)
    modes = page.get_by_role("button", name=re.compile("^Reading mode( |$)")).first
    expect(modes.or_(button(page, WORDS.tvRemoteNextPage)).first).to_be_visible()
    expect(button(page, WORDS.readerChromePlay)).to_have_count(0)
    return page


def verify():
    errors = []
    with reading_server() as (wp, _), sync_playwright() as pw, ExitStack() as stack:
        chromium = pw.chromium.launch()
        stack.callback(chromium.close)
        webkit = pw.webkit.launch()
        stack.callback(webkit.close)
        first = open_reader(chromium, wp.origin, 402, 874, errors)
        second = open_reader(webkit, wp.origin, 1194, 834, errors)
        click(first, WORDS.settingsDisplay)
        click(first, WORDS.readerThemeParchment)
        click(first, WORDS.commonClose)
        first.keyboard.press("PageDown")
        first.wait_for_timeout(400)
        click(first, WORDS.clientReadingMode)
        click(first, WORDS.clientAddBookmark)
        expect(button(first, WORDS.readerRemoveBookmark)).to_be_visible()
        reading_modes(first)
        expect(button(first, WORDS.readerChromeModeFocus)).to_be_visible()
        click(first, WORDS.readerChromeModeFocus)
        expect(button(first, WORDS.readerChromePlay)).to_be_visible()
        click(first, "Playback speed, 350 wpm")
        for wpm in range(360, 401, 10):
            click(first, WORDS.clientFaster)
            speed(first, wpm)
        first.keyboard.press("Escape")
        expect(button(first, "Playback speed, 400 wpm")).to_be_visible()
        button(first, WORDS.readerChromePlay).click()
        expect(button(first, WORDS.clientCloseBook)).to_have_count(0)
        first.mouse.click(200, 380)
        click(first, WORDS.clientCloseBook)
        expect(button(first, WORDS.libraryBookResume)).to_be_visible()
        click(second, WORDS.readerContents)
        click(second, WORDS.readerBookmarks)
        second.get_by_role("button", name=re.compile(r"^Chapter 1")).first.click()
        expect(button(second, WORDS.readerRemoveBookmark)).to_be_visible()
        click(second, WORDS.readerRemoveBookmark)
        expect(button(second, WORDS.clientAddBookmark)).to_be_visible()
        second.keyboard.press("PageDown")
        second.wait_for_timeout(400)
        click(second, WORDS.clientCloseBook)
        click(second, "Other device")
        expect(button(second, WORDS.libraryContinueReading)).to_be_visible()
        for page in (first, second):
            page.reload()
            accessible(page)
            resume = "Resume" if page == first else "Continue reading"
            expect(button(page, resume)).to_be_visible()
            click(page, resume)
            if page == second:
                expect(button(page, WORDS.clientReadingMode)).to_be_visible()
                click(page, WORDS.clientReadingMode)
                click(page, WORDS.readerChromeModeFocus)
            expect(button(page, WORDS.readerChromePlay)).to_be_visible()
            if page == first:
                expect(button(page, "Playback speed, 400 wpm")).to_be_visible()
            else:
                speed(page, 350)
            click(page, WORDS.clientCloseBook)
            # A reload now restores the detail page underneath the reader.
            expect(button(page, WORDS.clientBookActions)).to_be_visible()
            click(page, WORDS.commonBack)
            click(page, WORDS.libraryLibrary)
            expect(button(page, "The Lantern")).to_be_visible()
            if page == first:
                expect(page.get_by_role("button", name=re.compile(r"^The Lantern, \d+% read$"))).to_be_visible()
            else:
                expect(page.get_by_role("progressbar", name=re.compile(r"\d+% read"))).to_be_attached()
            click(page, WORDS.appTabChats)
            if page != first:
                draft = page.get_by_role("textbox", name="Ask anything about your books")
                expect(draft).to_be_visible()
                expect(button(page, WORDS.composerSend)).to_have_count(0)
                focus_field(page, draft)
                page.keyboard.type("Why a lantern?")
                expect(button(page, WORDS.composerSend)).to_be_visible()
                page.keyboard.press("Control+a")
                page.keyboard.press("Backspace")
                expect(button(page, WORDS.composerSend)).to_have_count(0)
                click(page, WORDS.composerHistory)
                click(page, WORDS.aiNewChat)
            if page == first:
                expect_no_composer(page)
            else:
                expect(button(page, WORDS.composerSend)).to_have_count(0)
                focus_field(page, page.get_by_role("textbox", name="Ask anything about your books"))
                page.keyboard.type("Why the river?")
                expect(button(page, WORDS.composerSend)).to_be_visible()
            if page == first:
                click(page, WORDS.composerHistory)
            else:
                click(page, WORDS.commonBack)
                click(page, WORDS.commonClose)
            click(page, WORDS.appTabNotes)
            older_notes(page)
            click(page, NOTE)
            click(page, WORDS.notesEditNote)
            question = page.get_by_role("textbox", name=WORDS.notesKindQuestion, exact=True)
            question.click()
            expect(question).to_have_value(re.compile("Who agreed"))
            field = page.get_by_role("textbox", name=WORDS.talkAnswer, exact=True)
            expect(field).to_be_visible()
            if page == first:
                field.click()
                expect(field).to_have_value(re.compile("Jory promised"))
                page.keyboard.press("Control+Home")
                page.keyboard.type("Remember this. ")
                expect(field).to_have_value(re.compile("Remember this"))
                click(page, WORDS.commonSave)
                click(page, WORDS.notesBackToList)
                expect(button(page, NOTE)).to_be_visible()
            else:
                field.click()
                expect(field).to_have_value(re.compile("Remember this"))
                click(page, WORDS.commonClose)
            if page == first:
                click(page, WORDS.appTabHome)
            settings(page)
            page.get_by_role("button", name=re.compile("^Notifications( Inbox)?$")).first.click()
            if page == first:
                expect(page.get_by_role("switch", name=re.compile("^New books"))).to_be_attached()
                expect(page.get_by_role("switch", name=re.compile("^Quiet hours"))).to_have_count(0)
            else:
                click(page, "Quiet hours 10 PM to 7 AM")
                click(page, WORDS.appAlertsQuiet_21_7)
                expect(button(page, "Quiet hours 9 PM to 7 AM")).to_be_attached()
            click(page, WORDS.commonBack)
            click(page, WORDS.commonClose)
            click(page, WORDS.settingsAccount)
            sign_out(page)
            expect(button(page, WORDS.optionsAccountSignIn)).to_be_visible()
        assert not errors, errors
        print("Chromium and WebKit passed reader, conditional save, conflict, session restore, tabs, cross-browser bookmarks, per-device speed, preferences, note handoff and sign-out.")


if __name__ == "__main__":
    verify()
