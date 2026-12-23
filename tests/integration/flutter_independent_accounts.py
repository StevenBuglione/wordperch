"""Test the shipping client, a fresh Rust installation and a virtual WebAuthn device on loopback."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from contextlib import contextmanager
import os
import subprocess

from browser import sync_playwright

from flutter_contract import reading_server
from flutter_reader import accessible, button, click, focus_field, sign_out
from intelligence_demo import fixture_server, stop, wait_for_server


@contextmanager
def standalone(*, page_size=30):
    with fixture_server() as (_, _, server, _, env, wp):
        env["WORDPERCH_CATALOG_PAGE_SIZE"] = str(page_size)
        env.pop("WORDPERCH_KAVITA_URL")
        env.pop("WORDPERCH_ALLOW_READER_ADMISSION")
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
    page.get_by_role("textbox", name="Invitation code", exact=True).wait_for()
    assert invitation not in page.url and "invite=" not in page.url
    secret = "Six blue lanterns by the sea."
    for label, value in [("Username", "Alex"), ("New password", secret)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with page.expect_response(lambda r: r.url.endswith("/auth/enroll")) as enrolled:
        click(page, "Accept invitation")
    recovery = enrolled.value.json()["recoveryCode"]
    click(page, "I’ve saved them")
    button(page, "Open Notebook").wait_for()
    click(page, "Passkeys")
    enter(page, page.get_by_role("textbox", name="WordPerch password", exact=True), secret)
    with page.expect_response(lambda r: r.url.endswith("/auth/passkeys/save")) as added:
        click(page, "Add passkey")
    assert added.value.status == 204
    button(page, "Sign out").wait_for()
    sign_out(page)
    click(page, "Use a passkey")
    button(page, "Open Notebook").wait_for()
    sign_out(page)
    button(page, "Use a passkey").wait_for()
    click(page, "Reset password")
    changed = "Three umbrellas in the park."
    for label, value in [("Username", "Alex"), ("Recovery code", recovery), ("New password", changed)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with page.expect_response(lambda r: r.url.endswith("/auth/recover")) as recovered:
        click(page, "Reset password")
    assert recovered.value.status == 200, recovered.value.status
    click(page, "I’ve saved them")
    button(page, "Use a passkey").wait_for()
    with page.expect_response(lambda r: r.url.endswith("/auth/passkeys/authenticate")) as gone:
        click(page, "Use a passkey")
    assert gone.value.status == 401
    wp.request("auth/wordperch", body=dict(username="Alex", password=secret), status=401)
    profile, _ = wp.request("auth/wordperch", body=dict(username="Alex", password=changed))
    assert profile["wordPerchAccount"] and not profile["libraryAvailable"]

    # The admin's box sends a reader who forgot their password to "I have an invitation".
    reset, _ = wp.request("admin/account-invitations", session=owner, body={"readerId": profile["id"]})
    click(page, "I have an invitation")
    page.get_by_role("heading", name="Accept invitation", exact=True).wait_for()
    chosen = "Two kites above the harbour."
    for label, value in [("Username", reset["username"]), ("Invitation code", reset["code"]), ("New password", chosen)]:
        enter(page, page.get_by_role("textbox", name=label, exact=True), value)
    with page.expect_response(lambda r: r.url.endswith("/auth/enroll")) as returned:
        click(page, "Accept invitation")
    assert returned.value.status == 200, returned.value.status
    click(page, "I’ve saved them")
    button(page, "Open Notebook").wait_for()
    assert wp.request("auth/wordperch", body=dict(username="Alex", password=chosen))[0]["id"] == profile["id"]
    wp.request("auth/wordperch", body=dict(username="Alex", password=changed), status=401)
    assert not errors, errors
    page.close()


def upgrade():
    with reading_server(owner=True) as (wp, _, owner):
        original = wp.reader_session
        profile, _ = wp.request("me", session=original)
        before, _ = wp.request("notebook", session=original)
        assert before["notes"]
        invite, _ = wp.request("admin/account-invitations", session=owner,
                               body=dict(username="Rowan", readerId=profile["id"]))
        credentials = dict(username="Rowan", password="Morning light on the water.")
        wp.request("auth/enroll", session=original, body=dict(**credentials, invitation=invite["code"]))
        _, local = wp.request("auth/wordperch", body=credentials)
        second, _ = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        assert second["id"] == profile["id"]
        vault, _ = wp.request("me/credentials", session=local)
        key = next(e for e in vault["credentials"] if e["provider"] == "kavita")
        wp.request("me/credentials/" + key["handle"], session=local, method="DELETE", status=204)
        wp.request("me", session=original, status=401)
        after, _ = wp.request("me", session=local)
        assert after["id"] == profile["id"] and not after["libraryAvailable"]
        assert wp.request("notebook", session=local)[0]["notes"] == before["notes"]
        wp.request("me/credentials/library/kavita", method="PUT", session=local, body={"secret":"synthetic-reader"})
        assert wp.request("me", session=local)[0].get("libraryAvailable", True)
        assert wp.request("notebook", session=local)[0]["notes"] == before["notes"]
        print("Kavita upgrade, legacy sign-in, disconnect, personal Notebook and reconnection passed")


if __name__ == "__main__":
    upgrade()
    with standalone() as (wp, invitation, owner, _), sync_playwright() as pw:
        with pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) as browser:
            check(browser, wp, invitation, owner)
    print("Standalone enrollment, WebAuthn registration, sign-in, logout and recovery with revocation passed")
