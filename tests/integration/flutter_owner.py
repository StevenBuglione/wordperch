"""Browser-only owner screens. All writes are confined to disposable data."""
import re

from browser import expect, sync_playwright

from flutter_reader import accessible, administration, button, click, reading_server
from wording import WORDS


def verify(browser, width, height):
    errors = []
    with reading_server(owner=True) as (wp, _, owner):
        page = browser.new_page(viewport={"width": width, "height": height})
        page.set_default_timeout(9000)
        page.on("pageerror", lambda error: errors.append(type(error).__name__))
        name, value = owner.split("=", 1)
        page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
        page.goto(wp.origin + "/reader/")
        accessible(page)
        administration(page)

        def heading(name):
            return page.get_by_role("heading", name=name, exact=True).first

        def row(name):
            return page.get_by_role("button", name=re.compile(f"^{re.escape(name)}(\\s|$)")).last

        def visit(name, *shown):
            """Opens a page of Your server or of Advanced and leaves it there."""
            row(name).click()
            expect(heading(name)).to_be_visible()
            for part in shown:
                expect(part).to_be_visible()

        def leave():
            """One page back. A page takes no Back while it still slides in or away."""
            page.wait_for_timeout(700)
            click(page, WORDS.commonBack)
            page.wait_for_timeout(700)

        def back(name):
            """One page back, then up to its title, which scrolls away with the drawing above the rows."""
            leave()
            page.mouse.move(width / 2, height / 2)
            page.mouse.wheel(0, -2000)
            expect(heading(name)).to_be_visible()

        def admin(path):
            return wp.request("admin/" + path, session=owner)[0]

        home, advanced = WORDS.phoneYourServer, WORDS.phoneAdvanced
        expect(heading("Finish setting up your server")).to_be_visible()
        click(page, "I’m done")
        expect(button(page, "I’m done")).to_have_count(0)
        assert admin("setup")["dismissed"] is True

        visit(WORDS.adminPlaceLibraries, heading("Add a library"), button(page, "Add, Your own files"))
        back(home)
        visit(WORDS.serverPeople, button(page, "Invite someone"))
        row("reader").click()
        row("Permissions").click()
        download = page.get_by_role("switch", name="Download books")
        expect(download).to_be_checked()
        download.click()
        click(page, "Save permissions")
        expect(download).to_have_count(0)
        reader = admin("readers")["readers"][0]["id"]
        permissions = admin(f"readers/{reader}/permissions")["permissions"]
        assert permissions["download"] is False and permissions["metadata"] is True
        for _ in range(4):
            if heading(WORDS.serverPeople).count():
                break
            leave()
            page.mouse.wheel(0, -2000)
            page.wait_for_timeout(700)
        expect(heading(WORDS.serverPeople)).to_be_visible()
        row(WORDS.serverMessages).click()
        expect(page.get_by_text("No feedback yet.")).to_be_visible()
        leave()
        back(home)
        visit(WORDS.adminPlacePlugins, row("ChatGPT"))
        back(home)
        visit(WORDS.backupsTitle, button(page, "Back up now"))
        back(home)
        visit(WORDS.adminUpdates)
        back(home)
        visit(WORDS.diagnosticsProblems, button(page, "Save a file"))
        back(home)
        visit(advanced)
        visit(WORDS.serverCompanySignIn, button(page, "Add provider"))
        back(advanced)
        visit(WORDS.adminPlaceApiKeys, button(page, "Make key"))
        back(advanced)
        visit(WORDS.serverAiPrograms, row("Add or remove an AI"))
        back(advanced)
        visit(WORDS.marketCustom, button(page, "Install plugin"), button(page, "Add registry"))
        back(advanced)
        visit(WORDS.serverActivity)
        back(advanced)
        visit(WORDS.serverDetails, heading("System health"))
        back(advanced)

        guest = browser.new_page(viewport={"width": width, "height": height})
        code = "synthetic-code-" * 3
        guest.goto(wp.origin + "/reader/?invite=wp-" + code[:43])
        accessible(guest)
        expect(guest.get_by_role("textbox", name="Invitation code")).to_be_visible()
        assert "synthetic-code" not in guest.url and "Kavita" not in guest.locator("body").aria_snapshot()
        expect(guest.get_by_role("button", name="Your server")).to_have_count(0)
        guest.context.close()
        assert not errors, errors
        page.context.close()
        print(browser.browser_type.name, browser.version, "owner navigation passed at", width, height, flush=True)


if __name__ == "__main__":
    expect.set_options(timeout=20000)
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(webkit, 402, 874)
