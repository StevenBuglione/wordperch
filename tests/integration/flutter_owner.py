"""Browser-only owner screens. All writes are confined to disposable data."""
import re

from playwright.sync_api import sync_playwright, expect

from flutter_reader import administration, accessible, button, click, reading_server, scroll_to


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

        phone = width < 600
        advanced = {"Sign-in": "Company sign-in and groups", "AI and X-Ray": "AI programs and services", "Jobs": "Activity",
                    "API keys": "API keys", "Custom plugins": "Custom plugins", "Settings": "Server details"}
        places = {"Readers and devices": "People", "Settings": "Server settings"}

        def visit(section, label):
            if not phone:
                if section != "Libraries":
                    click(page, "Back")
                click(page, "Server settings" if section == "Settings" else section)
                see(label)
                return
            name = advanced.get(section, places.get(section, section))
            inner = page.get_by_role("button", name=re.compile(f"^{re.escape(name)}( [0-9]|$)")).first
            for _ in range(3):
                if inner.count():
                    break
                if section in advanced and button(page, "Advanced").count():
                    click(page, "Advanced")
                    break
                click(page, "Back")
                page.wait_for_timeout(600)
            inner.click()
            page.wait_for_timeout(350)
            see(label)

        see("People" if phone else "System health")
        if phone:
            see("Finish setting up your server")
            click(page, "I’m done")
            expect(button(page, "I’m done")).to_have_count(0)
            assert wp.request("admin/setup", session=owner)[0]["dismissed"] is True
        visit("Libraries", "Review new library")
        visit("Readers and devices", "Invite a reader")
        click(page, "Permissions")
        see("All their libraries")
        download = page.get_by_role("switch", name="Download books")
        expect(download).to_be_checked()
        download.click()
        click(page, "Save permissions")
        expect(download).to_have_count(0)
        def admin(path):
            return wp.request("admin/" + path, session=owner)[0]

        reader = admin("readers")["readers"][0]["id"]
        permissions = admin(f"readers/{reader}/permissions")["permissions"]
        assert permissions["download"] is False and permissions["metadata"] is True
        visit("Sign-in", "Add provider")
        if not phone:
            visit("Home", "Freeze Home")
            freeze = page.get_by_role("switch", name="Freeze Home")
            expect(freeze).not_to_be_checked()
            freeze.click()
            expect(freeze).to_be_checked()
            assert wp.request("admin/home", session=owner)[0]["frozen"] is not None
        visit("AI and X-Ray", "Add or remove an AI")
        visit("Plugins", "ChatGPT")
        if phone:
            scroll_to(page, page.get_by_text("open Advanced, then Custom plugins", exact=False).first)
            visit("Custom plugins", "Install plugin")
            see("Add registry")
        else:
            scroll_to(page, page.get_by_role("button", name=re.compile("^Custom plugins")).first).click()
            see("Install plugin")
            see("Add registry")
            click(page, "Back")
            see("Plugin updates")
        if phone:
            visit("Backups", "Back up now")
            click(page, "Back")
            page.get_by_role("button", name=re.compile("^Updates")).first.click()
            see("This server")
            page.keyboard.press("Escape")
            page.wait_for_timeout(700)
            visit("Jobs", "Activity")
        else:
            visit("Jobs", "Backups")
        visit("API keys", "Make key")
        if phone:
            visit("Settings", "System health")
            visit("Readers and devices", "Messages from readers")
            click(page, "Messages from readers")
            see("No feedback yet.")
        else:
            visit("Feedback", "No feedback yet.")
            visit("Settings", "Offline copies")
            copies = page.get_by_role("button", name=re.compile(r"^Offline copies"))
            copies.click()
            limit = page.get_by_role("checkbox", name="10 GB", exact=True)
            limit.or_(button(page, "10 GB")).first.click()
            expect(copies).to_have_accessible_name(re.compile(r"10 GB"))
            assert admin("settings")["offlineCacheGb"] == 10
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
        print(browser.browser_type.name, "owner navigation and Home setting passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(webkit, 402, 874)
