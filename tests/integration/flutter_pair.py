"""Test the scan, sign-in and approval boundary without involving a real TV."""
import re

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, focus_field, note_errors, reading_server, sign_in, signed_out
from wording import WORDS


def verify(browser):
    with reading_server() as (wp, book):
        offer, _ = wp.request("pairings", body={"name": "Sample TV", "apiMajor": 2}, status=201)
        page = browser.new_page(viewport={"width": 402, "height": 874})
        page.set_default_timeout(9500)
        errors, approvals = [], []
        note_errors(page.context, wp.origin, errors)
        page.on("request", lambda req: approvals.append(True) if req.url.endswith("/approve") else None)

        def pending():
            return page.evaluate("() => !!localStorage.getItem('wordperch.pair.pending')")

        def exchange(status):
            return wp.request(f'pairings/{offer["id"]}/exchange', body={"proof": offer["proof"]}, status=status)[0]

        try:
            page.goto(wp.origin + "/reader/?pair=" + offer["code"])
            accessible(page)
            signed_out(page)
            assert offer["code"] not in page.url and pending()
            page.reload()
            accessible(page)
            sign_in(page)
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.optionsAiConnectButton)).to_be_visible()
            assert not pending() and not approvals
            click(page, WORDS.commonCancel)
            exchange(409)
            assert not approvals
            click(page, WORDS.clientReviewDevice)
            click(page, WORDS.optionsAiConnectButton)
            assert len(approvals) == 1
            tv, display = wp.request(f'pairings/{offer["id"]}/exchange', body={"proof": offer["proof"]})
            assert tv["name"] == "Sample TV"
            page.reload()
            accessible(page)
            page.get_by_role("button", name=re.compile("^Sample TV")).click()
            expect(button(page, WORDS.settingsDisconnect)).to_be_visible()
            expect(button(page, WORDS.optionsAiConnectButton)).to_have_count(0)
            assert not pending() and not errors and len(approvals) == 1
            remote(page, wp, display, book)
            assert not errors, errors
            print(browser.browser_type.name, "pair link, reload, approval, remote, playback and passage note passed",
                  flush=True)
        finally:
            page.context.close()


def remote(page, wp, display, book):
    opened, _ = wp.request(f"display/books/{book}/open", method="POST", session=display)
    state = {"mode": "pages", "bookId": book, "title": "The Lantern",
             "editionId": opened["editionId"], "href": opened["href"], "offset": 0, "chapter": "Chapter 1"}

    def poll():
        reply, _ = wp.request("display/now", method="PUT", session=display, body=state)
        return [cmd["action"] for cmd in reply.get("commands", [])]

    assert not poll()
    click(page, WORDS.settingsRemote)
    click(page, WORDS.tvRemoteNextPage)
    assert poll() == ["next"]
    assert not poll()
    click(page, WORDS.readerChromeMore)
    page.get_by_role("menuitem", name=WORDS.tvRemoteSaveNote, exact=True).or_(button(page, WORDS.tvRemoteSaveNote)).first.click()
    field = page.get_by_role("textbox", name=WORDS.tvRemoteNoteHint)
    focus_field(page, field)
    page.keyboard.type("Before the page turned.")
    expect(field).to_have_value("Before the page turned.")
    state.update(mode="focus", offset=750, playing=False)
    assert not poll()
    click(page, WORDS.readerChromePlay)
    assert poll() == ["play"]
    state.update(playing=True)
    assert not poll()
    # A pointer resting on the button adds its tooltip to the name.
    page.get_by_role("button", name=re.compile("^Pause")).first.click()
    page.wait_for_timeout(350)
    assert poll() == ["pause"]
    with page.expect_response(lambda r: r.request.method == "POST" and r.url.endswith("/notes")) as made:
        click(page, WORDS.tvNoteSave)
    assert made.value.ok
    value = made.value.request.post_data_json
    assert value["start"] == 0 and value["body"] == "Before the page turned."
    assert value["quote"].startswith("The lantern")
    expect(button(page, WORDS.tvRemoteAsk)).to_be_visible()
    click(page, "Read on this phone")
    # The local reader opens at the passage. Next page belongs to the phone
    # remote above. The default reader uses continuous scrolling.
    expect(button(page, WORDS.clientReadingMode)).to_be_visible()
    expect(page.get_by_role("group", name=re.compile("^The Lantern"))).to_be_visible()
    expect(page.get_by_text(re.compile("The lantern by the quay")).first).to_be_visible()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome)
        verify(webkit)
