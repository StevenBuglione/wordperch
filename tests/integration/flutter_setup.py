"""Drive a previously unclaimed, disposable WordPerch installation.

A wide browser uses the web wizard. A phone uses the four-step setup, starting from the link the server prints."""
import argparse
from pathlib import Path
import re
import subprocess
import time

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, focus_field, note_errors
from kavita_contract import PASSPHRASE
from intelligence_demo import ComparisonBooks, fixture_server, sample_publication, stop, wait_for_server
from wording import WORDS


class SetupLibrary(ComparisonBooks):
    def do_GET(self):
        if self.path == "/api/Server/server-info-slim":
            return self.send_json({"installId": "synthetic-install-0001"})
        if self.path == "/api/Account":
            return self.send_json(dict(id=1, username="reader", kavitaVersion="0.9.1.4",
                                       createdUtc="2026-01-01T00:00:00Z", roles=["Admin", "Download"]))
        super().do_GET()


def verify(browser, width, height):
    with fixture_server(compare=True) as (_, books, server, _, env, wp):
        books.RequestHandlerClass = SetupLibrary
        address = env.pop("WORDPERCH_KAVITA_URL")

        def admin(task):
            return subprocess.check_output([server, "admin", task], env=env, text=True,
                                           stderr=subprocess.DEVNULL).strip()
        claim = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        page = browser.new_page(viewport={"width": width, "height": height})
        page.set_default_timeout(9500)
        errors = []
        note_errors(page.context, wp.origin, errors)

        def enter(label, value):
            page.get_by_role("textbox", name=label, exact=True).click()
            page.wait_for_function("() => document.activeElement?.matches('input, textarea')")
            page.wait_for_timeout(180)
            page.keyboard.insert_text(value)
            page.wait_for_timeout(180)

        try:
            wait_for_server(wp, process)
            page.goto(wp.origin + "/reader/#/setup")
            accessible(page)
            click(page, WORDS.setupClaimTitle)
            enter("Your name", "Sample")
            enter("Server code", claim)
            click(page, WORDS.setupClaimServer)
            page.get_by_role("heading", name=WORDS.setupPhoneAccount, exact=True).wait_for()
            assert "Kavita" not in page.locator("body").aria_snapshot(), "setup named a library before the account"
            click(page, WORDS.finishAccountCreate)
            enter("Username", "Sample")
            enter("New password", PASSPHRASE)
            click(page, WORDS.setupContinue)
            page.get_by_role("heading", name=WORDS.setupPhoneSaveCode, exact=True).wait_for()
            click(page, WORDS.setupPhoneSavedCode)
            expect(button(page, WORDS.setupConnectLibraryTitle)).to_be_visible()
            enter("Kavita address", address)
            enter("Administrator Auth Key", "synthetic-reader")
            click(page, WORDS.setupConnectLibraryTitle)
            click(page, WORDS.partInstall)
            click(page, WORDS.setupContinue)
            expect(button(page, WORDS.setupInviteMake)).to_be_visible()
            click(page, WORDS.setupSkipForNow)
            expect(button(page, WORDS.clientOpenLibrary)).to_be_visible()
            kavita = page.evaluate("async () => (await (await fetch('/api/v2/me')).json()).libraryAvailable !== false")
            assert kavita is True, "setup left its owner's own shelves without the library it connected"
            page.reload()
            accessible(page)
            expect(button(page, WORDS.clientOpenLibrary)).to_be_visible()
            click(page, WORDS.setupSkipForNow)
            click(page, WORDS.libraryBookResume)
            expect(button(page, WORDS.setupInviteMake)).to_be_visible()
            assert not errors, errors
            print(browser.browser_type.name, "claim, connection, preview, skip, reload and resume passed", flush=True)
        finally:
            page.context.close()
            stop(process)


def printed_link(log, process):
    """The setup link a server nobody owns prints when it starts."""
    for _ in range(200):
        found = re.search(r"\S+#/setup\?code=([\w-]{43})", log.read_text())
        if found:
            return found[0], found[1]
        assert process.poll() is None, "The server stopped before it printed a setup link."
        time.sleep(.1)
    raise AssertionError("The server printed no setup link.")


def verify_phone(browser, screens=None, text=1):
    with fixture_server() as (tmp, _, server, _, env, wp):
        env.pop("WORDPERCH_KAVITA_URL")
        key = Path(env["WORDPERCH_KEY_FILE"])
        log = tmp / "server.log"
        with log.open("w") as output:
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=output)
        context = browser.new_context(viewport={"width": 402, "height": 874}, device_scale_factor=2,
                                      has_touch=True)
        page = context.new_page()
        if text != 1:
            page.add_init_script("addEventListener('DOMContentLoaded', () => "
                                 f"document.documentElement.style.fontSize = '{16 * text}px')")
        page.set_default_timeout(15000)
        errors = []
        note_errors(page.context, wp.origin, errors)
        count = 0

        def shot(name):
            nonlocal count
            count += 1
            if screens:
                page.wait_for_timeout(500)
                page.screenshot(path=screens / f"{count:02}-{name}.png")

        def heading(name):
            page.get_by_role("heading", name=name, exact=True).wait_for()
            page.wait_for_timeout(300)

        def enter(label, value):
            focus_field(page, page.get_by_role("textbox", name=label, exact=True))
            page.keyboard.insert_text(value)
            page.wait_for_timeout(180)

        try:
            wait_for_server(wp, process)
            link, code = printed_link(log, process)
            assert key.stat().st_mode & 0o777 == 0o600, "the first start made no private key"
            page.goto(wp.origin + "/reader/")
            accessible(page)
            heading("Set up your server")
            shot("new-server")

            page.goto("about:blank")
            page.goto(wp.origin + "/reader/" + link[link.index("#"):])
            accessible(page)
            heading("Become the owner")
            assert code not in page.url, "the code stayed in the address"
            shot("become-the-owner")
            click(page, WORDS.setupContinue)

            heading("Create your account")
            enter("Username", "Alex")
            enter("Password", "short")
            click(page, WORDS.setupContinue)
            page.get_by_text("at least 15 characters").first.wait_for()
            shot("password-too-short")
            enter("Password", " synthetic words only")
            click(page, WORDS.setupContinue)
            heading("Save your password and code")
            shot("recovery-code")
            click(page, WORDS.setupPhoneSavedCode)

            heading("Find your books")
            shot("find-your-books")
            click(page, WORDS.setupPhoneLater)
            button(page, WORDS.setupContinueSetup).wait_for()
            page.get_by_text("Carry on setting up to add your books").first.wait_for()
            shot("finished-later")
            click(page, WORDS.setupContinueSetup)
            heading("Set up your server")
            page.reload()
            accessible(page)
            heading("Set up your server")
            shot("resumed")
            click(page, WORDS.setupContinue)

            heading("Find your books")
            with page.expect_file_chooser() as chooser:
                page.get_by_role("button", name=re.compile("^Add from this device")).click()
            chooser.value.set_files([
                {"name": "Harbour.epub", "mimeType": "application/epub+zip", "buffer": sample_publication()},
                {"name": "Holiday.jpg", "mimeType": "image/jpeg", "buffer": b"synthetic"},
            ])
            heading("1 book found")
            page.get_by_text("Couldn’t add Holiday.jpg").first.wait_for()
            shot("books-found")
            click(page, WORDS.setupContinue)

            heading("Connect an AI")
            shot("connect-an-ai")
            click(page, WORDS.setupContinue)

            heading("Invite people")
            shot("invite-people")
            enter("Username", "Robin")
            click(page, WORDS.setupInviteMake)
            heading("An invitation for Robin")
            shot("invitation")
            click(page, WORDS.setupContinue)

            heading("Your server is ready")
            shot("ready")
            click(page, WORDS.libraryStart)
            page.get_by_role("heading", name=WORDS.setupReadyTitle).wait_for(state="detached")
            page.wait_for_timeout(2500)
            shot("signed-in")
            assert button(page, WORDS.setupContinueSetup).count() == 0
            assert not errors, errors
            print(browser.browser_type.name, f"phone setup at {text}x text: owner, account, books, resume and invitation passed", flush=True)
        except Exception:
            if screens:
                page.screenshot(path=screens / "failed.png")
            raise
        finally:
            context.close()
            stop(process)


def verify_missing_key(browser, screens=None):
    """A server that can't save its key says so in setup, and works once the folder is there."""
    with fixture_server() as (tmp, _, server, _, env, wp):
        env.pop("WORDPERCH_KAVITA_URL")
        folder = tmp / "secrets"
        env["WORDPERCH_KEY_FILE"] = str(folder / "key")
        log = tmp / "server.log"

        def start():
            with log.open("a") as output:
                started = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=output)
            wait_for_server(wp, started)
            return started
        process = start()
        context = browser.new_context(viewport={"width": 402, "height": 874}, device_scale_factor=2, has_touch=True)
        page = context.new_page()
        page.set_default_timeout(15000)
        try:
            link, _ = printed_link(log, process)
            assert "doesn't exist" in log.read_text() and not folder.exists()
            page.goto(wp.origin + "/reader/" + link[link.index("#"):])
            accessible(page)
            click(page, WORDS.setupContinue)
            page.get_by_role("heading", name=WORDS.setupPhoneAccount, exact=True).wait_for()
            for label, value in (("Username", "Alex"), ("Password", " synthetic words only")):
                focus_field(page, page.get_by_role("textbox", name=label, exact=True))
                page.keyboard.insert_text(value)
                page.wait_for_timeout(180)
            click(page, WORDS.setupContinue)
            click(page, WORDS.setupPhoneSavedCode)
            page.get_by_text("couldn’t save the key").first.wait_for()
            if screens:
                page.wait_for_timeout(500)
                page.screenshot(path=screens / "key-not-saved.png")
            stop(process)
            folder.mkdir(mode=0o700)
            process = start()
            assert (folder / "key").stat().st_mode & 0o777 == 0o600
            page.reload()
            accessible(page)
            click(page, WORDS.setupContinueSetup if button(page, WORDS.setupContinueSetup).count() else WORDS.setupContinue)
            page.get_by_role("heading", name=WORDS.setupPhoneBooks, exact=True).wait_for()
            assert page.get_by_text("couldn’t save the key").count() == 0
            print(browser.browser_type.name, "setup explains a key it can't save and recovers", flush=True)
        except Exception:
            if screens:
                page.screenshot(path=screens / "failed.png")
            raise
        finally:
            context.close()
            stop(process)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="Save a screenshot of every phone step here")
    parser.add_argument("--phone-only", action="store_true", help="Skip the web wizard and WebKit")
    args = parser.parse_args()
    large = args.screens and args.screens / "large-text"
    if args.screens:
        large.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        with pw.chromium.launch() as chrome:
            verify_phone(chrome, args.screens)
            verify_phone(chrome, large, text=2)
            verify_missing_key(chrome, args.screens)
            if not args.phone_only:
                verify(chrome, 1440, 900)
        if not args.phone_only:
            with pw.webkit.launch() as webkit:
                verify_phone(webkit)
                verify(webkit, 1280, 800)
