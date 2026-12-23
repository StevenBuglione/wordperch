"""Check library credential ownership only on the disposable server fixture."""
import re
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, focus_field, key_choice, open_reader, reading_server


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        _, peer = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        status = wp.request("me/credentials", session=peer)[0]
        key = next(e for e in status["credentials"] if e["provider"] == "kavita")
        assert key["state"] == "linked"
        calls = []

        def record(request):
            if "/me/credentials" in request.url and request.method != "GET":
                calls.append(request.method)

        page.on("request", record)

        def account():
            page.get_by_role("button", name=re.compile("^Kavita account")).first.click()
            expect(button(page, "Replace")).to_be_visible()
            tree = page.locator("body").aria_snapshot()
            assert key["handle"] not in tree and "synthetic-reader" not in tree

        page.goto("about:blank")
        page.goto(wp.origin + "/reader/#/settings")
        accessible(page)
        page.get_by_role("button", name=re.compile("^Library & downloads" if width < 600 else "^Connected accounts")).first.click()
        account()
        click(page, "Replace")
        field = page.locator('input[type=password]')
        focus_field(page, field)
        page.keyboard.type("synthetic-reader")
        click(page, "Cancel")
        assert not calls
        click(page, "Replace")
        expect(field).to_have_value("")
        focus_field(page, field)
        page.keyboard.type("synthetic-reader")
        with page.expect_response(lambda r: r.url.endswith("/credentials/library/kavita") and r.request.method == "PUT") as reply:
            click(page, "Save")
        assert reply.value.ok and reply.value.json()["state"] == "linked"
        account()
        click(page, "Remove")
        click(page, "Cancel")
        expect(page.get_by_role("alertdialog")).to_have_count(0)
        assert wp.request("me/credentials", session=peer)[0]["credentials"]
        assert calls == ["PUT"]
        click(page, "Remove")
        with page.expect_response(lambda r: r.url.endswith("/credentials/" + key["handle"])
                                  and r.request.method == "DELETE") as removed:
            page.get_by_role("alertdialog").get_by_role("button", name="Remove", exact=True).click()
        assert removed.value.status == 204
        key_choice(page)
        assert calls == ["PUT", "DELETE"]
        wp.request("me/credentials", session=peer, status=401)
        assert not errors, errors
        print(engine.name, "private key entry, cancel, replace and all-session revocation passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
