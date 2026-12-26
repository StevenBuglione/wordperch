"""Check library credential ownership only on the disposable server fixture."""
import re
from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, focus_field, open_reader, reading_server
from wording import WORDS


def save(page, status):
    with page.expect_response(lambda r: r.url.endswith("/credentials/library/kavita") and r.request.method == "PUT") as reply:
        click(page, WORDS.optionsAiConnectButton)
    assert reply.value.status == status, reply.value.status


def kavita(page, username, password, status):
    for name, value in (("Username", username), ("Password", password)):
        focus_field(page, page.get_by_role("textbox", name=name, exact=True))
        page.keyboard.press("ControlOrMeta+a")
        page.keyboard.type(value)
    save(page, status)


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        _, peer = wp.sign_in()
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
            expect(button(page, WORDS.settingsReplace)).to_be_visible()
            tree = page.locator("body").aria_snapshot()
            assert key["handle"] not in tree and "synthetic-reader" not in tree

        page.goto("about:blank")
        page.goto(wp.origin + "/reader/#/settings")
        accessible(page)
        page.get_by_role("button", name=re.compile("^Library & downloads")).first.click()
        account()
        click(page, WORDS.settingsReplace)
        password = page.get_by_role("textbox", name=WORDS.settingsPassword, exact=True)
        focus_field(page, password)
        page.keyboard.type("a wrong password")
        click(page, WORDS.commonCancel)
        assert not calls
        click(page, WORDS.settingsReplace)
        expect(password).to_have_value("")
        kavita(page, "reader", "a wrong password", 422)
        expect(page.get_by_text("Kavita didn’t accept that.", exact=False).first).to_be_visible()
        wp.request("me", session=peer)
        click(page, WORDS.kavitaUseKey)
        focus_field(page, page.locator("input[type=password]"))
        page.keyboard.type("synthetic-reader")
        save(page, 200)
        account()
        click(page, WORDS.commonRemove)
        click(page, WORDS.commonCancel)
        expect(page.get_by_role("alertdialog")).to_have_count(0)
        assert wp.request("me/credentials", session=peer)[0]["credentials"]
        assert calls == ["PUT"] * 2
        click(page, WORDS.commonRemove)
        with page.expect_response(lambda r: r.url.endswith("/credentials/" + key["handle"])
                                  and r.request.method == "DELETE") as removed:
            page.get_by_role("alertdialog").get_by_role("button", name=WORDS.commonRemove, exact=True).click()
        assert removed.value.status == 204
        # The library is gone from the reader's shelves. Nobody is signed out, here or on another device.
        connect = button(page, WORDS.kavitaConnect)
        connect.wait_for()
        assert calls == ["PUT", "PUT", "DELETE"]
        profile = wp.request("me", session=peer)[0]
        assert not profile["libraryAvailable"] and profile["wordPerchAccount"]
        connect.click()
        page.wait_for_timeout(350)
        kavita(page, "reader", "synthetic-reader-password", 200)
        click(page, WORDS.libraryLibrary)
        button(page, "The Lantern").wait_for()
        assert not errors, errors
        print(engine.name, "Kavita sign-in entry, cancel, refusal, replacement, removal without signing out and reconnection passed", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
