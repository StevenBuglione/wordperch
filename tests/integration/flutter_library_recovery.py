"""A library key can fail and be replaced without ending a WordPerch session."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: F401

# isort: split
import os
from playwright.sync_api import expect, sync_playwright
from flutter_folder_library import reader
from flutter_independent_accounts import standalone
from flutter_reader import accessible, button, click, focus_field
from unified_library import account, add, upstream


def submit(page, path, key, status):
    field = page.get_by_role("textbox").last
    focus_field(page, field)
    page.keyboard.press("Control+a")
    page.keyboard.press("Backspace")
    page.keyboard.insert_text(key)
    with page.expect_response(
        lambda r: r.request.method == "PUT" and r.url.endswith("/" + path)
    ) as response:
        click(page, "Connect")
    assert response.value.status == status
    assert key not in response.value.text()
    assert key not in page.url


def check(browser, wp, invitation, owner, server):
    path = account(add(wp, owner, server))
    session = reader(wp, "Alex", invitation)
    initial = wp.request("me", session=session)[0]["id"]
    page = browser.new_page(viewport={"width": 402, "height": 874})
    page.set_default_timeout(18000)
    errors = []
    page.on("pageerror", lambda _e: errors.append("page error"))
    page.on("request", lambda r: errors.append("key in URL") if "synthetic-" in r.url else None)
    name, value = session.split("=", 1)
    page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
    page.goto(wp.origin + "/reader/")
    accessible(page)
    button(page, "Connect a library").wait_for()
    expect(button(page, "Connect your Kavita account")).to_have_count(0)
    expect(button(page, "Administration")).to_have_count(0)
    click(page, "Connect a library")
    click(page, "Connect library")
    submit(page, path, "synthetic-invalid", 401)
    expect(page.get_by_text("The library declined this key.", exact=False).first).to_be_visible(timeout=10000)
    submit(page, path, "synthetic-reader", 200)
    click(page, "Start reading")
    button(page, "Library").wait_for()
    server.keys.remove("synthetic-reader")
    page.reload()
    accessible(page)
    recovery = button(page, "Reconnect your library").or_(button(page, "Your libraries"))
    recovery.first.wait_for()
    assert wp.request("me", session=session)[0]["id"] == initial
    assert wp.request("me/libraries", session=session)[0]["libraries"][0]["state"] == "needs_relink"
    recovery.first.click()
    click(page, "Reconnect this library")
    server.keys.add("synthetic-reader")
    submit(page, path, "synthetic-reader", 200)
    assert wp.request("me/libraries", session=session)[0]["libraries"][0]["state"] == "linked"
    assert wp.request("me", session=session)[0]["id"] == initial
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with standalone() as (wp, invitation, owner, _), upstream("Aurora") as server, sync_playwright() as pw:
        with pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN")) as browser:
            check(browser, wp, invitation, owner, server)
    print("Independent browser session survived rejected, revoked and replaced library keys")
