"""Test the shipping client, a fresh Rust installation and a virtual WebAuthn device on loopback."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from contextlib import contextmanager
import os
import re
import subprocess

from answers import answered
from browser import sync_playwright

from flutter_contract import reading_server
from flutter_reader import accessible, button, click, focus_field, sign_out
from kavita_contract import PASSPHRASE, before_accounts
from intelligence_demo import fixture_server, stop, wait_for_server
from wording import WORDS


@contextmanager
def standalone(*, page_size=30):
    with fixture_server() as (_, _, server, _, env, wp):
        env["WORDPERCH_CATALOG_PAGE_SIZE"] = str(page_size)
        env.pop("WORDPERCH_KAVITA_URL")
        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL, text=True).strip()
        admin("init-key")
        claim = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            _, owner = wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
            invitation, _ = wp.request("admin/account-invitations", session=owner, body={"username": "Alex"})
            yield wp, invitation["code"], owner, Path(env["WORDPERCH_STATE_DIR"])
        finally:
            stop(process)


def enter(page, field, value):
    focus_field(page, field)
    page.keyboard.insert_text(value)


def check(browser, wp, invitation, owner):
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.set_default_timeout(16000)
    origin = wp.origin.replace("127.0.0.1", "localhost")
    session = page.context.new_cdp_session(page)
    session.send("WebAuthn.enable")
    session.send("WebAuthn.addVirtualAuthenticator", {"options": {
        "protocol": "ctap2", "transport": "internal", "hasResidentKey": True,
        "hasUserVerification": True, "isUserVerified": True, "automaticPresenceSimulation": True,
    }})
    errors = []
    def inspect(req):
        if invitation in req.url.split("#")[0]:
            errors.append("invitation sent in request URL")
        if (req.url.startswith(("https:", "http:")) and not req.url.startswith(origin + "/")) or "/auth/kavita" in req.url:
            errors.append("unexpected destination")
    page.on("request", inspect)
    page.on("pageerror", lambda _e: errors.append("page error"))
    page.goto(origin + "/reader/#/join?invite=wp-" + invitation)
    accessible(page)
    page.get_by_role("textbox", name=WORDS.joinCode, exact=True).wait_for()
    assert invitation not in page.url and "invite=" not in page.url
    secret = "Six blue lanterns by the sea."
    for label, value in [("Username", "Alex"), ("New password", secret)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with answered(page, lambda r: r.url.endswith("/auth/enroll")) as enrolled:
        click(page, WORDS.setupContinue)
    recovery = enrolled.value.json()["recoveryCode"]
    click(page, WORDS.setupPhoneSavedCode)
    button(page, "Open Notebook").wait_for()
    click(page, WORDS.phonePasskeys)
    enter(page, page.get_by_role("textbox", name="WordPerch password", exact=True), secret)
    with page.expect_response(lambda r: r.url.endswith("/auth/passkeys/save")) as added:
        click(page, "Add passkey")
    assert added.value.status == 204
    button(page, WORDS.settingsSignOut).wait_for()
    sign_out(page)
    click(page, WORDS.signInPasskey)
    button(page, "Open Notebook").wait_for()
    sign_out(page)
    button(page, WORDS.signInPasskey).wait_for()
    click(page, WORDS.signInHelp)
    page.get_by_role("button", name=re.compile("^Reset your password")).click()
    page.wait_for_timeout(350)
    changed = "Three umbrellas in the park."
    for label, value in [("Username", "Alex"), ("Recovery code", recovery), ("New password", changed)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with page.expect_response(lambda r: r.url.endswith("/auth/recover")) as recovered:
        click(page, WORDS.setupContinue)
    assert recovered.value.status == 200, recovered.value.status
    click(page, WORDS.setupPhoneSavedCode)
    button(page, WORDS.signInPasskey).wait_for()
    with page.expect_response(lambda r: r.url.endswith("/auth/passkeys/authenticate")) as gone:
        click(page, WORDS.signInPasskey)
    assert gone.value.status == 401
    wp.request("auth/wordperch", body=dict(username="Alex", password=secret), status=401)
    profile, _ = wp.request("auth/wordperch", body=dict(username="Alex", password=changed))
    assert profile["wordPerchAccount"] and not profile["libraryAvailable"]

    # Each code opens its own page, in the words the admin's boxes use.
    click(page, WORDS.clientIHaveAnInvitation)
    page.get_by_role("heading", name=WORDS.joinTitle, exact=True).wait_for()
    click(page, WORDS.commonBack)
    reset, _ = wp.request("admin/account-invitations", session=owner, body={"readerId": profile["id"]})
    click(page, WORDS.signInHelp)
    page.get_by_role("button", name=re.compile("^Use a code from the admin")).click()
    page.wait_for_timeout(350)
    page.get_by_role("heading", name=WORDS.returnTitle, exact=True).wait_for()
    chosen = "Two kites above the harbour."
    for label, value in [("Username", reset["username"]), ("One-time code", reset["code"]), ("New password", chosen)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with page.expect_response(lambda r: r.url.endswith("/auth/enroll")) as returned:
        click(page, WORDS.setupContinue)
    assert returned.value.status == 200, returned.value.status
    click(page, WORDS.setupPhoneSavedCode)
    button(page, "Open Notebook").wait_for()
    assert wp.request("auth/wordperch", body=dict(username="Alex", password=chosen))[0]["id"] == profile["id"]
    wp.request("auth/wordperch", body=dict(username="Alex", password=changed), status=401)
    assert not errors, errors
    page.close()


def signed_in(browser, wp, session):
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.set_default_timeout(16000)
    name, value = session.split("=", 1)
    page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
    page.goto(wp.origin + "/reader/")
    accessible(page)
    click(page, WORDS.libraryStart)
    return page


def upgrade(browser):
    """Readers from before WordPerch accounts cross over with everything they had."""
    with reading_server(owner=True) as (wp, _, _):
        database = wp.state / "db/wordperch.sqlite3"
        original = wp.reader_session
        _, elsewhere = wp.sign_in()
        _, robin = wp.join("other")
        robins = before_accounts(database, "other")
        before_accounts(database, "reader")
        profile, _ = wp.request("me", session=original)
        assert profile["finishAccount"] and not profile.get("wordPerchAccount")
        before, _ = wp.request("notebook", session=original)
        assert before["notes"]
        outdated, cookie = wp.request("auth/kavita", body={"key": "synthetic-reader"}, status=410)
        assert outdated["code"] == "not_in_this_app" and not cookie

        # Signed in: the app asks on opening. The person's other devices stay signed in once the account exists.
        page = signed_in(browser, wp, original)
        page.get_by_role("heading", name=WORDS.finishAccountTitle, exact=True).wait_for()
        focus_field(page, page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True))
        page.keyboard.press("ControlOrMeta+a")
        page.keyboard.insert_text("Rowan")
        enter(page, page.get_by_role("textbox", name=WORDS.settingsPassword, exact=True), PASSPHRASE)
        with answered(page, lambda r: r.url.endswith("/me/account")) as made:
            click(page, WORDS.finishAccountCreate)
        assert made.value.request.post_data_json == {"username": "Rowan", "password": PASSPHRASE}, made.value.request.post_data_json
        assert made.value.status == 200 and made.value.json()["recoveryCode"]
        click(page, WORDS.setupPhoneSavedCode)
        button(page, WORDS.libraryLibrary).wait_for()
        page.close()
        assert wp.request("me", session=original)[0]["id"] == profile["id"]
        assert wp.request("me", session=elsewhere)[0]["id"] == profile["id"]
        after, local = wp.sign_in("Rowan")
        assert after["id"] == profile["id"] and after["wordPerchAccount"]
        assert wp.request("notebook", session=local)[0]["notes"] == before["notes"]

        # Signed out with no account: only the admin's one-time code, which opens that reader and works once.
        wp.request("auth/logout", method="POST", session=robin, status=(200, 204))
        code = wp.invite("Robin", reader=robins)
        wp.enroll("Rowan", code, status=403)
        _, back = wp.enroll("Robin", code)
        wp.enroll("Robin", code, status=403)
        assert wp.request("me", session=back)[0]["id"] == robins

        # The library is a connection: losing it signs nobody out and takes no notes.
        vault, _ = wp.request("me/credentials", session=local)
        key = next(e for e in vault["credentials"] if e["provider"] == "kavita")
        wp.request("me/credentials/" + key["handle"], session=local, method="DELETE", status=204)
        for session in (original, local):
            alone, _ = wp.request("me", session=session)
            assert alone["id"] == profile["id"] and not alone["libraryAvailable"]
            assert wp.request("notebook", session=session)[0]["notes"] == before["notes"]
        wp.connect(local, "synthetic-reader")
        assert wp.request("me", session=local)[0].get("libraryAvailable", True)
        assert wp.request("notebook", session=local)[0]["notes"] == before["notes"]
        print("Finishing an account on opening, the admin's code, disconnect, personal Notebook and reconnection passed")


def refused_key(browser):
    """Kavita stops accepting a reader's key while the app is open."""
    with reading_server() as (wp, _):
        class Refusing(wp.library.RequestHandlerClass):
            def do_GET(self):
                if self.headers.get("x-api-key") == "synthetic-reader":
                    return self.send_error(401)
                super().do_GET()

        page = signed_in(browser, wp, wp.reader_session)
        button(page, WORDS.libraryLibrary).wait_for()
        accepting, wp.library.RequestHandlerClass = wp.library.RequestHandlerClass, Refusing
        wp.request("books", session=wp.reader_session, status=(200, 401))
        page.reload()
        accessible(page)
        reconnect = button(page, WORDS.kavitaReconnect)
        reconnect.wait_for()
        assert page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True).count() == 0
        profile, _ = wp.request("me", session=wp.reader_session)
        assert profile["wordPerchAccount"] and not profile["libraryAvailable"]
        wp.library.RequestHandlerClass = accepting
        reconnect.click()
        page.wait_for_timeout(350)
        enter(page, page.get_by_role("textbox", name=WORDS.settingsUsername, exact=True), "reader")
        enter(page, page.get_by_role("textbox", name=WORDS.settingsPassword, exact=True), "synthetic-reader-password")
        click(page, WORDS.optionsAiConnectButton)
        button(page, WORDS.libraryLibrary).wait_for()
        page.close()
        print("A refused library key kept the reader signed in, and the app reconnected Kavita")


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) as browser:
        upgrade(browser)
        refused_key(browser)
        with standalone() as (wp, invitation, owner, _):
            check(browser, wp, invitation, owner)
    print("Standalone enrollment, WebAuthn registration, sign-in, logout and recovery with revocation passed")
