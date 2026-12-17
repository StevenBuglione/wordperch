"""Drive a previously unclaimed, disposable WordPerch installation."""
import subprocess

from playwright.sync_api import sync_playwright, expect

from flutter_reader import accessible, button, click
from intelligence_demo import ComparisonBooks, fixture_server, stop, wait_for_server


class SetupLibrary(ComparisonBooks):
    def do_GET(self):
        if self.path == "/api/Server/server-info-slim":
            return self.send_json({"installId": "synthetic-install-0001"})
        if self.path == "/api/Account":
            return self.send_json(dict(id=1, username="reader", kavitaVersion="0.9.1.4",
                                       createdUtc="2026-01-01T00:00:00Z", roles=["Admin", "Download"]))
        super().do_GET()


def verify(browser, width, height):
    with fixture_server(compare=True, flutter=True) as (_, books, server, _, env, wp):
        books.RequestHandlerClass = SetupLibrary
        address = env.pop("WORDPERCH_KAVITA_URL")

        def admin(task):
            return subprocess.check_output([server, "admin", task], env=env, text=True,
                                           stderr=subprocess.DEVNULL).strip()
        admin("init-key")
        claim = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        page = browser.new_page(viewport={"width": width, "height": height})
        page.set_default_timeout(9500)
        errors = []
        page.on("pageerror", lambda e: errors.append(type(e).__name__))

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
            click(page, "Set up your server")
            enter("Your name", "Sample")
            enter("Server code", claim)
            click(page, "Claim this server")
            expect(button(page, "Connect your library")).to_be_visible()
            enter("Kavita address", address)
            enter("Administrator Auth Key", "synthetic-reader")
            click(page, "Connect your library")
            click(page, "Continue")
            expect(button(page, "Make an invitation")).to_be_visible()
            click(page, "Skip for now")
            expect(button(page, "Start reading")).to_be_visible()
            page.reload()
            accessible(page)
            expect(button(page, "Sign in to read")).to_be_visible()
            expect(button(page, "Start reading")).to_have_count(0)
            click(page, "Skip for now")
            click(page, "Resume")
            expect(button(page, "Make an invitation")).to_be_visible()
            assert not errors, errors
            print(browser.browser_type.name, "claim, connection, preview, skip, reload and resume passed", flush=True)
        finally:
            page.context.close()
            stop(process)


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(webkit, 402, 874)
