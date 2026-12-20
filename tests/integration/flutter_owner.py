"""Browser-only owner screens. All writes are confined to disposable data."""
import re

from playwright.sync_api import sync_playwright, expect

from flutter_reader import accessible, click, reading_server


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
        click(page, "Administration")

        def see(text):
            page.wait_for_function("""name => [...document.querySelectorAll('flt-semantics')].some(
                node => (node.getAttribute('aria-label') || node.innerText || '').includes(name))""", arg=text)

        phone = width < 600 or height < 500
        def visit(section, label):
            if phone:
                if section != "Libraries":
                    click(page, "Back")
                click(page, "Server settings" if section == "Settings" else section)
            elif width < 850:
                page.get_by_role('button', name='Admin pages').first.click()
                page.get_by_role("menuitem", name=section, exact=True).click()
            else:
                click(page, section)
            see(label)

        see("System health")
        visit("Libraries", "Review new library")
        visit("Readers and devices", "Invite reader")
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
        visit("Home", "Freeze Home")
        freeze = page.get_by_role("switch", name="Freeze Home")
        expect(freeze).not_to_be_checked()
        freeze.click()
        expect(freeze).to_be_checked()
        assert wp.request("admin/home", session=owner)[0]["frozen"] is not None
        visit("AI and X-Ray", "Allow readers to connect their own Claude plan")
        visit("Plugins", "Install plugin")
        see("Add registry")
        visit("Jobs", "Back up now")
        visit("API keys", "Make key")
        visit("Feedback", "No feedback yet.")
        visit("Settings", "Offline copies")
        if phone:
            copies = page.get_by_role("button", name=re.compile(r"^Offline copies"))
            copies.click()
            click(page, "10 GB")
            expect(copies).to_have_accessible_name(re.compile(r"10 GB"))
        else:
            page.get_by_role("checkbox", name="10 GB", exact=True).click()
            expect(page.get_by_role("checkbox", name="10 GB", exact=True)).to_be_checked()
        assert admin("settings")["offlineCacheGb"] == 10
        guest = browser.new_page(viewport={"width": width, "height": height})
        guest.goto(wp.origin + "/reader/?invite=synthetic-code")
        accessible(guest)
        expect(guest.get_by_role("textbox", name="Invitation code")).to_be_visible()
        assert "synthetic-code" not in guest.url
        expect(guest.get_by_role("button", name="Administration")).to_have_count(0)
        guest.context.close()
        assert not errors, errors
        page.context.close()
        print(browser.browser_type.name, "owner navigation and Home setting passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 1440, 900)
        verify(webkit, 402, 874)
