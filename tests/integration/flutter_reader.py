"""Run the release Flutter client and packaged server on loopback."""
from contextlib import ExitStack
import re
from urllib.parse import urlsplit

from browser import BrowserTimeout, expect, sync_playwright

from flutter_contract import reading_server
from kavita_contract import PASSPHRASE


# An upright phone adds the mode in use to the button's name. Other layouts don't.
READING_MODE = re.compile("^Reading mode( (Page|Focus|Listen))?$")
# A note in a list: its own first words, then its chapter and book.
NOTE_ROW = re.compile(r"^(.* )?Chapter 1\s+(·\s+)?The Lantern$", re.S)


def button(page, name):
    """A button by its whole name. The account button counts what is new."""
    if name == "Reading mode":
        return page.get_by_role("button", name=READING_MODE).first
    if name == "Account":
        return page.get_by_role("button", name=re.compile(r"^Account( \d+ new)?$")).first
    if name == "The Lantern":
        # A phone's shelves say the author and how much is read after the title.
        return page.get_by_role("button", name=re.compile(r"^The Lantern(, .*)?$")).first
    if name in ("Play", "Pause"):
        # An upright phone has no button for it in Focus. The word itself starts and stops, and it also carries the
        # speed, so browsers announce it as a slider.
        held = page.get_by_role("slider", name=re.compile(f"^{name} "))
        return page.get_by_role("button", name=name, exact=True).or_(held).first
    if name == "Chapter 1 The Lantern":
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
    target = page.get_by_role("slider", name="Playback speed")
    expect(target).to_have_attribute("aria-valuetext", f"{wpm} wpm")
    return target


def click(page, name):
    """Press a button. "Reading mode" brings the book's controls up, so it is left alone where they already show:
    a phone keeps them up while assistive technology is on. A phone keeps some reading tools in the More menu."""
    target = button(page, name)
    if name == "Reading mode":
        target.wait_for()
        if not page.get_by_role("button", name=name, exact=True).count():
            return
    if name in ("Display", "X-Ray", "Talk", "Contents", "Ask") and not target.count() and button(page, "More").count():
        button(page, "More").click()
        page.wait_for_timeout(350)
        if name == "Display":
            target = button(page, "Themes & Settings")
    target.click()
    page.wait_for_timeout(350)


def older_notes(page):
    """On a phone, every highlight and note is one step inside the Notes tab."""
    page.get_by_role("button", name=re.compile("^All highlights and notes")).first.click()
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
    expect(button(page, "Connect an AI account")).to_be_visible()
    expect(page.locator("flt-semantics-host").get_by_role("textbox")).to_have_count(0)
    expect(button(page, "Send")).to_have_count(0)


def reading_modes(page):
    """Open the choice of Page, Focus and Listen. With the controls showing, the button also names the mode in use."""
    button(page, "Reading mode").click()
    page.wait_for_timeout(350)


def choose_tab(page, name):
    page.get_by_role("tab", name=name, exact=True).click()
    page.wait_for_timeout(350)


def settings(page):
    """Open Settings. A phone's account button is Settings."""
    click(page, "Account")
    if page.viewport_size["width"] >= 600:
        click(page, "Settings")


def sign_out(page):
    """Sign out from the account menu, or from a phone's Settings, which ask first."""
    account = page.get_by_role("button", name=re.compile(r"^Account (?!\d+ new$)"))
    # The menu or sheet is still arriving when this is called. Wait for whichever way out this layout offers.
    expect(account.or_(button(page, "Sign out")).first).to_be_visible()
    if not account.count():
        try:
            button(page, "Sign out").click(timeout=3000)
        except BrowserTimeout:
            # That button was on a page that was leaving, so Settings and its account row are here now.
            expect(account.first).to_be_visible()
    if account.count():
        account.first.click()
        page.wait_for_timeout(350)
        button(page, "Sign out").click()
    page.wait_for_timeout(350)
    if page.viewport_size["width"] < 600:
        page.get_by_role("button", name="Sign out", exact=True).last.click()
        page.wait_for_timeout(350)


def signed_out(page):
    """Wait for the sign-in page, which asks only for a WordPerch account. Returns its username field."""
    username = page.get_by_role("textbox", name="Username", exact=True)
    username.wait_for(timeout=20000)
    expect(button(page, "Sign in")).to_be_visible()
    assert "Kavita" not in page.locator("body").aria_snapshot(), "the sign-in page names a library"
    page.wait_for_timeout(350)
    return username


def sign_in(page, username="reader", password=PASSPHRASE):
    """Sign in on the page as a reader kavita_contract.WordPerch.join made."""
    focus_field(page, signed_out(page))
    page.keyboard.type(username)
    focus_field(page, page.get_by_role("textbox", name="Password", exact=True))
    page.keyboard.type(password)
    click(page, "Sign in")


def administration(page):
    """Open Administration from the sign-in page of a browser that holds the admin's session."""
    signed_out(page)
    click(page, "Your server")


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
    refused = ("Fetch API cannot load http", origin.removeprefix("http:/") +
               "/api/v2/me/diagnostics/reports due to access control checks.")
    context.on("weberror", lambda e: errors.append(str(e.error)[:120])
               if (e.error.name, e.error.message) != refused else None)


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
    click(page, "Start reading")
    click(page, "The Lantern")
    click(page, "Start" if width < 900 else "Start reading")
    modes = page.get_by_role("button", name=re.compile("^Reading mode( |$)")).first
    expect(modes.or_(button(page, "Next page")).first).to_be_visible()
    expect(button(page, "Play")).to_have_count(0)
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
        click(first, "Display")
        click(first, "Parchment")
        click(first, "Close")
        first.keyboard.press("PageDown")
        first.wait_for_timeout(400)
        click(first, "Reading mode")
        click(first, "Add bookmark")
        expect(button(first, "Remove bookmark")).to_be_visible()
        reading_modes(first)
        expect(button(first, "Focus")).to_be_visible()
        click(first, "Focus")
        expect(button(first, "Play")).to_be_visible()
        click(first, "Playback speed, 350 wpm")
        for wpm in range(360, 401, 10):
            click(first, "Faster")
            speed(first, wpm)
        first.keyboard.press("Escape")
        expect(button(first, "Playback speed, 400 wpm")).to_be_visible()
        button(first, "Play").click()
        expect(button(first, "Close book")).to_have_count(0)
        first.mouse.click(200, 380)
        click(first, "Close book")
        expect(button(first, "Resume")).to_be_visible()
        click(second, "Contents")
        click(second, "Bookmarks")
        second.get_by_role("button", name=re.compile(r"^Chapter 1")).first.click()
        expect(button(second, "Remove bookmark")).to_be_visible()
        click(second, "Remove bookmark")
        expect(button(second, "Add bookmark")).to_be_visible()
        second.keyboard.press("PageDown")
        second.wait_for_timeout(400)
        click(second, "Close book")
        click(second, "Other device")
        expect(button(second, "Continue reading")).to_be_visible()
        for page in (first, second):
            page.reload()
            accessible(page)
            resume = "Resume" if page == first else "Continue reading"
            expect(button(page, resume)).to_be_visible()
            click(page, resume)
            if page == second:
                expect(button(page, "Reading mode")).to_be_visible()
                click(page, "Reading mode")
                click(page, "Focus")
            expect(button(page, "Play")).to_be_visible()
            if page == first:
                expect(button(page, "Playback speed, 400 wpm")).to_be_visible()
            else:
                speed(page, 350)
            click(page, "Close book")
            # A reload now restores the detail page underneath the reader.
            expect(button(page, "Book actions")).to_be_visible()
            click(page, "Back")
            click(page, "Library")
            expect(button(page, "The Lantern")).to_be_visible()
            if page == first:
                expect(page.get_by_role("button", name=re.compile(r"^The Lantern, \d+% read$"))).to_be_visible()
            else:
                expect(page.get_by_role("progressbar", name=re.compile(r"\d+% read"))).to_be_attached()
            click(page, "Chats")
            if page != first:
                draft = page.get_by_role("textbox", name="Ask anything about your books")
                expect(draft).to_be_visible()
                expect(button(page, "Send")).to_have_count(0)
                focus_field(page, draft)
                page.keyboard.type("Why a lantern?")
                expect(button(page, "Send")).to_be_visible()
                page.keyboard.press("Control+a")
                page.keyboard.press("Backspace")
                expect(button(page, "Send")).to_have_count(0)
                click(page, "All chats")
                click(page, "New chat")
            if page == first:
                expect_no_composer(page)
            else:
                expect(button(page, "Send")).to_have_count(0)
                focus_field(page, page.get_by_role("textbox", name="Ask anything about your books"))
                page.keyboard.type("Why the river?")
                expect(button(page, "Send")).to_be_visible()
            if page == first:
                click(page, "All chats")
            else:
                click(page, "Back")
                click(page, "Close")
            click(page, "Notebook")
            if page.viewport_size["width"] < 600:
                older_notes(page)
            click(page, "Chapter 1 The Lantern")
            click(page, "Edit note")
            question = page.get_by_role("textbox", name="Question", exact=True)
            question.click()
            expect(question).to_have_value(re.compile("Who agreed"))
            field = page.get_by_role("textbox", name="Answer", exact=True)
            expect(field).to_be_visible()
            if page == first:
                field.click()
                expect(field).to_have_value(re.compile("Jory promised"))
                page.keyboard.press("Control+Home")
                page.keyboard.type("Remember this. ")
                expect(field).to_have_value(re.compile("Remember this"))
                click(page, "Save")
                click(page, "Back to notes")
                expect(button(page, "Chapter 1 The Lantern")).to_be_visible()
            else:
                field.click()
                expect(field).to_have_value(re.compile("Remember this"))
                click(page, "Close")
            if page == first:
                click(page, "Home")
            settings(page)
            page.get_by_role("button", name=re.compile("^Notifications( Inbox)?$")).first.click()
            if page == first:
                expect(page.get_by_role("switch", name=re.compile("^New books"))).to_be_attached()
                expect(page.get_by_role("switch", name=re.compile("^Quiet hours"))).to_have_count(0)
            else:
                click(page, "Quiet hours 10 PM to 7 AM")
                click(page, "9 PM to 7 AM")
                expect(button(page, "Quiet hours 9 PM to 7 AM")).to_be_attached()
            if page.viewport_size["width"] < 600:
                click(page, "Back")
                click(page, "Close")
            else:
                click(page, "Home")
            click(page, "Account")
            sign_out(page)
            expect(button(page, "Sign in")).to_be_visible()
        assert not errors, errors
        print("Chromium and WebKit passed reader, conditional save, conflict, session restore, tabs, cross-browser bookmarks, per-device speed, preferences, note handoff and sign-out.")


if __name__ == "__main__":
    verify()
