"""Exercise personal library access on disposable servers. Never print a credential or snapshot."""
import re

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def row(title):
            return page.get_by_role("button", name=re.compile(re.escape(title))).first

        def settings(title):
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings")
            accessible(page)
            if width >= 600:
                row("Library and server").click()
                row(title).click()
                return
            for step in {"Reading apps": ["Library & downloads", "Other reading apps"],
                         "AI agents": ["AI & voice", "Other AI apps"],
                         "API keys": ["Account", "Advanced", "Your scripts"],
                         "Plugins": ["Library & downloads"]}[title]:
                row(step).click()

        for title, end, field, label in [
                ("Reading apps", "reading-apps", "password", "Reading app"),
                ("AI agents", "agents", "token", "AI agent"),
                ("API keys", "keys", "key", "Script")]:
            settings(title)
            path = wp.origin + "/api/v2/me/" + end
            with page.expect_response(lambda r: r.request.method == "POST" and r.url == path) as response:
                click(page, "Make " + field)
            assert response.value.ok, response.value.status
            doc = response.value.json()
            assert doc.get("secret") and doc[field]["label"] == label
            if end == "keys":
                assert doc[field]["scopes"] == ["library:read"]
                assert doc[field]["expiresAt"] - doc[field]["createdAt"] == 90 * 86400
            if end == "agents":
                assert not doc[field].get("allowChanges")
            expect(button(page, "Copy " + field)).to_be_visible()
            if end == "reading-apps":
                expect(button(page, "Copy username")).to_be_visible()
            with page.expect_response(lambda r: r.request.method == "GET" and r.url == path) as fresh:
                click(page, "Done")
            assert doc["secret"] not in fresh.value.text()
            assert doc["secret"] not in page.url
            assert page.evaluate("secret => ![localStorage,sessionStorage].some(s => JSON.stringify(s).includes(secret))",
                                 doc["secret"])
            expect(button(page, "Copy " + field)).to_have_count(0)
            target = path + "/" + doc[field]["id"]
            if end == "agents":
                with page.expect_response(lambda r: r.request.method == "PATCH" and r.url == target) as changed:
                    page.get_by_role("switch", name=re.compile("^Allow changes")).last.click()
                assert changed.value.ok and changed.value.json()["allowChanges"]
            row("Revoke " + field).click()
            click(page, "Cancel")
            row("Revoke " + field).click()
            with page.expect_response(lambda r: r.request.method == "DELETE" and r.url == target) as revoked:
                click(page, "Revoke")
            assert revoked.value.status == 204
            expect(row("Revoke " + field)).to_have_count(0)
            print(engine.name, title, "created, dismissed, refreshed and revoked", flush=True)
        settings("Plugins")
        if width < 600:
            expect(row("Other reading apps")).to_be_visible()
            expect(row("Plugin access")).to_have_count(0)
        else:
            nothing = page.get_by_text("None yet", exact=False).or_(page.get_by_role("group", name=re.compile("^None yet")))
            expect(nothing.first).to_be_attached()
        assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
