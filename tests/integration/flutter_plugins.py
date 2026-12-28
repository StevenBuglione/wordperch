"""Admin's plugin upload and the real, permissionless view-lab fixture on an isolated server.

Plugins are WebAssembly components (#269): Admin sends `application/wasm` and the server installs the component (201).
A JAR, here a synthetic one, is refused with 422 `invalid_plugin`, and Admin says it was made for an older WordPerch. The reader
views install the committed view-lab component.
"""
from io import BytesIO
from zipfile import ZipFile
import json
import re
from pathlib import Path
from urllib.request import Request

from browser import expect, sync_playwright

from kavita_contract import OPEN
from flutter_reader import administration, accessible, button, click, open_reader, reading_server, scroll_to
from wording import WORDS

ROOT = Path(__file__).resolve().parents[2]
COMPONENT = ROOT / "plugins/fixtures/probe/probe.wasm"
# The view-lab component comes with the WebAssembly fixtures (#269, slice 4).
VIEWS_COMPONENT = ROOT / "plugins/fixtures/view-lab/view-lab.wasm"
JAVA = "This plugin was made for an older WordPerch."


def synthetic_jar():
    """A JAR as an older plugin was packed: a ZIP with a manifest. Only its refusal is checked."""
    buffer = BytesIO()
    with ZipFile(buffer, "w") as jar:
        jar.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\n")
    return buffer.getvalue()


def install_views(wp, owner):
    req = Request(wp.origin + "/api/v2/admin/plugins", data=VIEWS_COMPONENT.read_bytes(),
                  headers={"Origin": wp.origin, "Content-Type": "application/wasm", "Cookie": owner})
    with OPEN(req, timeout=15) as response:
        assert response.status == 201
    wp.request("admin/plugins/fixture.views/approve", body={"permissions": []}, session=owner)


def upload(browser, wp, owner, width, height, errors):
    """Install through Admin → Plugins, then remove what it installed."""
    page = browser.new_page(viewport={"width": width, "height": height})
    page.set_default_timeout(9000)
    page.on("pageerror", lambda error: errors.append(str(error)[:120]))
    name, value = owner.split("=", 1)
    page.context.add_cookies([{"url": wp.origin, "name": name, "value": value, "httpOnly": True}])
    try:
        page.goto(wp.origin + "/reader/")
        accessible(page)
        administration(page)
        click(page, WORDS.phoneAdvanced)
        click(page, WORDS.marketCustom)
        expect(button(page, WORDS.clientInstallPlugin)).to_be_visible()

        def send(name, data):
            with page.expect_file_chooser() as picker:
                button(page, WORDS.clientInstallPlugin).click()
            answers = []

            def keep(route):
                # Chromium can let go of a refused answer's body before it is read, so it is kept on its way.
                # WebKit doesn't, and doesn't send the upload through here.
                if route.request.method != "POST":
                    return route.fallback()
                reply = route.fetch()
                answers.append((route.request.headers["content-type"], reply.status, reply.body()))
                route.fulfill(response=reply)

            page.route("**/api/v2/admin/plugins", keep)
            with page.expect_response(lambda r: r.url.endswith("/api/v2/admin/plugins")
                                      and r.request.method == "POST") as sent:
                picker.value.set_files(dict(name=name, mimeType="application/octet-stream", buffer=data))
            page.unroute("**/api/v2/admin/plugins", keep)
            reply = sent.value
            kind, status, body = answers.pop() if answers else (
                reply.request.headers["content-type"], reply.status, reply.body())
            assert kind == "application/wasm", kind
            return status, json.loads(body) if body else {}

        def toast(text):
            expect(page.get_by_text(text, exact=False).first).to_be_attached()

        def installed():
            return {p["id"]: p["status"] for p in wp.request("admin/plugins", session=owner)[0]["plugins"]}

        # The library's own plugin is already there.
        shipped = installed()
        assert "fixture.probe" not in shipped, shipped
        status, body = send(COMPONENT.name, COMPONENT.read_bytes())
        assert status == 201 and body["id"] == "fixture.probe" and body["status"] == "AWAITING_APPROVAL", (status, body)
        expect(page.get_by_text("Probe", exact=False).first).to_be_attached()
        status, body = send("view-lab.wasm", synthetic_jar())
        assert (status, body.get("code")) == (422, "invalid_plugin"), (status, body)
        toast(JAVA)
        assert installed() == {**shipped, "fixture.probe": "AWAITING_APPROVAL"}, installed()
        click(page, WORDS.commonBack)
        click(page, WORDS.commonBack)
        page.get_by_role("button", name=re.compile(f"^{WORDS.settingsPlugins}( [0-9]+)?$")).first.click()
        page.get_by_role("button", name=re.compile("^Probe")).first.click()
        click(page, WORDS.marketAllow)
        expect(button(page, WORDS.addressOff)).to_be_visible()
        assert installed() == {**shipped, "fixture.probe": "ACTIVE"}, installed()
        wp.request("admin/plugins/fixture.probe", method="DELETE", session=owner, status=204)
    except Exception:
        print(page.locator("body").aria_snapshot()[-850:], flush=True)
        raise
    finally:
        page.close()


def verify(engine, width, height):
    errors = []
    with reading_server(owner=True) as (wp, book, owner), engine.launch() as browser:
        wp.request("admin/plugin-developer", method="PUT", session=owner, body={"on": True})
        upload(browser, wp, owner, width, height, errors)
        print(engine.name, "Admin upload sent application/wasm; the server installed it; the JAR was refused as Java",
              flush=True)
        install_views(wp, owner)
        page = open_reader(browser, wp.origin, width, height, errors)

        def row(title):
            return page.get_by_role("button", name=re.compile(re.escape(title))).first

        def settings():
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings")
            accessible(page)
            row("Library & downloads").click()
            expect(row("Counter")).to_be_visible()
            expect(page.get_by_text("For the owner", exact=False)).to_have_count(0)
            expect(row("Plain address")).to_have_count(0)
            row("Counter").click()
            expect(button(page, "Add one")).to_be_visible()

        try:
            click(page, WORDS.clientReadingMode)
            click(page, WORDS.readerContents)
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
