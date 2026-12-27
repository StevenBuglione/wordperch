"""Browser-only owner screens. All writes are confined to disposable data."""
import re

from browser import expect, sync_playwright

from flutter_reader import administration, accessible, button, click, reading_server, scroll_to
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

        def see(text):
            page.wait_for_function("""name => [...document.querySelectorAll('flt-semantics')].some(
                node => (node.getAttribute('aria-label') || node.innerText || '').includes(name))""", arg=text)

        advanced = {"Sign-in": "Company sign-in and groups", "AI and X-Ray": "AI programs and services", "Jobs": "Activity",
                    "API keys": "API keys", "Custom plugins": "Custom plugins", "Settings": "Server details"}
        places = {"Readers and devices": "People", "Settings": "Server settings"}

        def visit(section, label):
            name = advanced.get(section, places.get(section, section))
            inner = page.get_by_role("button", name=re.compile(f"^{re.escape(name)}( [0-9N]|$)")).first
            for _ in range(3):
                if inner.count():
                    break
                if section in advanced and button(page, WORDS.phoneAdvanced).count():
                    click(page, WORDS.phoneAdvanced)
                    break
                click(page, WORDS.commonBack)
                page.wait_for_timeout(600)
            inner.click()
            page.wait_for_timeout(350)
            see(label)

        see("People")
        see("Finish setting up your server")
        click(page, WORDS.clientIMDone)
        expect(button(page, WORDS.clientIMDone)).to_have_count(0)
        assert wp.request("admin/setup", session=owner)[0]["dismissed"] is True
        visit("Libraries", "Your libraries")
        visit("Readers and devices", "Invite someone")
        click(page, "reader")
        click(page, WORDS.adminPermissions)
        see(WORDS.adminPermissionsAllLibraries)
        download = page.get_by_role("switch", name="Download books")
        expect(download).to_be_checked()
        download.click()
        click(page, WORDS.clientSavePermissions)
        expect(download).to_have_count(0)
        def admin(path):
            return wp.request("admin/" + path, session=owner)[0]

        reader = admin("readers")["readers"][0]["id"]
        permissions = admin(f"readers/{reader}/permissions")["permissions"]
        assert permissions["download"] is False and permissions["metadata"] is True
        visit("Sign-in", "Add provider")
        visit("AI and X-Ray", "Add or remove an AI")
        visit("Plugins", "ChatGPT")
        scroll_to(page, page.get_by_text("open Advanced, then Custom plugins", exact=False).first)
        visit("Custom plugins", "Install plugin")
        see("Add registry")
        visit("Backups", "Back up now")
        click(page, WORDS.commonBack)
        page.get_by_role("button", name=re.compile("^Updates")).first.click()
        see("hasn’t looked for a new version yet")
        page.keyboard.press("Escape")
        page.wait_for_timeout(700)
        visit("Jobs", "Activity")
        visit("API keys", "Make key")
        visit("Settings", "System health")
        visit("Readers and devices", "Messages from readers")
        click(page, WORDS.serverMessages)
        see("No feedback yet.")
        guest = browser.new_page(viewport={"width": width, "height": height})
        code = "synthetic-code-" * 3
        guest.goto(wp.origin + "/reader/?invite=wp-" + code[:43])
        accessible(guest)
        expect(guest.get_by_role("textbox", name=WORDS.joinCode)).to_be_visible()
        assert "synthetic-code" not in guest.url and "Kavita" not in guest.locator("body").aria_snapshot()
        expect(guest.get_by_role("button", name=WORDS.phoneYourServer)).to_have_count(0)
        guest.context.close()
        assert not errors, errors
        page.context.close()
        print(browser.browser_type.name, "owner navigation and Home setting passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(webkit, 402, 874)
