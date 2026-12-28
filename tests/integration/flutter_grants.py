"""Exercise personal library access on disposable servers. Never print a credential or snapshot."""
import re

from answers import answered
from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS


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
            with answered(page, lambda r: r.request.method == "POST" and r.url == path) as response:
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
            with answered(page, lambda r: r.request.method == "GET" and r.url == path) as fresh:
                click(page, WORDS.commonDone)
            assert doc["secret"] not in fresh.value.text()
            assert doc["secret"] not in page.url
            assert page.evaluate("secret => ![localStorage,sessionStorage].some(s => JSON.stringify(s).includes(secret))",
                                 doc["secret"])
            expect(button(page, "Copy " + field)).to_have_count(0)
            target = path + "/" + doc[field]["id"]
            if end == "agents":
                with answered(page, lambda r: r.request.method == "PATCH" and r.url == target) as changed:
                    page.get_by_role("switch", name=re.compile("^Allow changes")).last.click()
                assert changed.value.ok and changed.value.json()["allowChanges"]
            row("Revoke " + field).click()
            click(page, WORDS.commonCancel)
            row("Revoke " + field).click()
            with page.expect_response(lambda r: r.request.method == "DELETE" and r.url == target) as revoked:
                click(page, WORDS.adminRevoke)
            assert revoked.value.status == 204
            expect(row("Revoke " + field)).to_have_count(0)
            print(engine.name, title, "created, dismissed, refreshed and revoked", flush=True)
        settings("Plugins")
        expect(row("Other reading apps")).to_be_visible()
        expect(row("Plugin access")).to_have_count(0)
        assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
