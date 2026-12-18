"""Admin's plugin upload and the real, permissionless view-lab fixture on an isolated server.

Plugins are WebAssembly components (#269): Admin sends `application/wasm`. Until the M9 cut-over the server that
answers uploads is Kotlin, which refuses that type with 415 `expected_plugin_jar`; Admin says the server can't install
WebAssembly plugins yet. Only Kotlin sends that code, so a 415 with it identifies the Kotlin window and any other answer
than 201 or that refusal fails. A JAR is refused either way (415 on Kotlin, 422 `invalid_plugin` on the WebAssembly host)
and Admin says Java plugins no longer run. The reader views install the fixture the answering host runs.
"""
import json
import re
from pathlib import Path
from urllib.request import Request

from playwright.sync_api import expect, sync_playwright

from kavita_contract import OPEN
from flutter_reader import accessible, button, click, open_reader, reading_server

ROOT = Path(__file__).resolve().parents[2]
COMPONENT = ROOT / "plugins/fixtures/probe/probe.wasm"
JAR = ROOT / "plugins/testing/view-lab/build/libs/view-lab.jar"
# The view-lab component comes with the WebAssembly fixtures (#269, slice 4).
VIEWS_COMPONENT = ROOT / "plugins/fixtures/view-lab/view-lab.wasm"
JAVA = "Java plugins no longer run on WordPerch."
NOT_YET = "Your server can’t install WebAssembly plugins yet."


def install_views(wp, owner, wasm):
    package = VIEWS_COMPONENT if wasm else JAR
    assert package.is_file(), f"Build {package.relative_to(ROOT)} first."
    media = "application/wasm" if wasm else "application/java-archive"
    req = Request(wp.origin + "/api/v2/admin/plugins", data=package.read_bytes(),
                  headers={"Origin": wp.origin, "Content-Type": media, "Cookie": owner})
    with OPEN(req, timeout=15) as response:
        assert response.status == 201
    wp.request("admin/plugins/fixture.views/approve", body={"permissions": []}, session=owner)


def upload(browser, wp, owner, width, height, errors):
    """Install through Admin → Plugins. Returns whether the WebAssembly host answered."""
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(9000)
    page.on("pageerror", lambda error: errors.append(str(error)[:120]))
    name, value = owner.split("=", 1)
    page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
    try:
        page.goto(wp.origin + "/reader/")
        accessible(page)
        click(page, "Administration")
        if width < 850:
            page.get_by_role("button", name="Admin pages").first.click()
            page.get_by_role("menuitem", name="Plugins", exact=True).click()
        else:
            click(page, "Plugins")
        expect(button(page, "Install plugin")).to_be_visible()

        def send(package):
            with page.expect_file_chooser() as picker:
                button(page, "Install plugin").click()
            with page.expect_response(lambda r: r.url.endswith("/api/v2/admin/plugins")
                                      and r.request.method == "POST") as sent:
                picker.value.set_files(dict(name=package.name, mimeType="application/octet-stream",
                                            buffer=package.read_bytes()))
            reply = sent.value
            assert reply.request.headers["content-type"] == "application/wasm", reply.request.headers
            body = reply.body()
            return reply.status, json.loads(body) if body else {}

        def toast(text):
            expect(page.get_by_text(text, exact=False).first).to_be_attached()

        status, body = send(COMPONENT)
        wasm = status == 201
        if wasm:
            assert body["id"] == "fixture.probe" and body["status"] == "AWAITING_APPROVAL", body
            expect(page.get_by_text("Probe", exact=False).first).to_be_attached()
        else:
            assert (status, body.get("code")) == (415, "expected_plugin_jar"), (status, body)
            toast(NOT_YET)
        status, body = send(JAR)
        assert (status, body.get("code")) == ((422, "invalid_plugin") if wasm else (415, "expected_plugin_jar")), \
            (status, body)
        toast(JAVA)
        listed = {p["id"] for p in wp.request("admin/plugins", session=owner)[0]["plugins"]}
        assert listed == ({"fixture.probe"} if wasm else set()), listed
        if wasm:
            wp.request("admin/plugins/fixture.probe", method="DELETE", session=owner, status=204)
        return wasm
    except Exception:
        print(page.locator("body").aria_snapshot()[-850:], flush=True)
        raise
    finally:
        page.close()


def verify(engine, width, height):
    errors = []
    with reading_server(flutter=True, owner=True) as (wp, book, owner), engine.launch() as browser:
        wasm = upload(browser, wp, owner, width, height, errors)
        host = "WebAssembly host" if wasm else "Kotlin window (415 expected_plugin_jar)"
        print(engine.name, f"Admin upload sent application/wasm; {host}; the JAR was refused as Java", flush=True)
        install_views(wp, owner, wasm)
        page = open_reader(browser, wp.origin, width, height, errors)

        def row(title):
            return page.get_by_role("button", name=re.compile(re.escape(title))).first

        def settings():
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings")
            accessible(page)
            row("Library and server").click()
            expect(row("Counter")).to_be_visible()
            expect(page.get_by_text("For the owner", exact=False)).to_have_count(0)
            expect(row("Plain address")).to_have_count(0)
            row("Counter").click()
            expect(button(page, "Add one")).to_be_visible()

        try:
            if width < 600:
                click(page, "Reading mode")
            click(page, "Contents")
            row("Where").click()
            expect(page.get_by_text("title=withheld", exact=False).first).to_be_attached()
            expect(page.get_by_text(f"book={book} href=a.xhtml", exact=False).first).to_be_attached()
            page.keyboard.press("Escape")
            expect(row("Where")).to_be_visible()
            settings()
            expect(page.get_by_text("Count 0", exact=False).first).to_be_attached()
            with page.expect_response("**/plugin-views/fixture.views/counter/actions") as reply:
                click(page, "Add one")
            assert reply.value.ok
            assert reply.value.request.post_data_json == {"slot": "settings", "action": "add"}
            expect(page.get_by_text("Count 1", exact=False).first).to_be_attached()
            settings()
            expect(page.get_by_text("Count 1", exact=False).first).to_be_attached()
            assert not errors, errors
            print(engine.name, "reader view, title withheld, Back, settings action and reload passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-850:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
