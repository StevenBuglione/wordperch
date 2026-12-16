"""Run the real, permissionless view-lab fixture on an isolated server."""
import re
from pathlib import Path
from urllib.request import Request

from playwright.sync_api import expect, sync_playwright

from kavita_contract import OPEN
from flutter_reader import accessible, button, click, open_reader, reading_server


def install_views(wp, owner):
    root = Path(__file__).resolve().parents[2]
    jar = root / "plugins/testing/view-lab/build/libs/view-lab.jar"
    req = Request(wp.origin + "/api/v2/admin/plugins", data=jar.read_bytes(),
                  headers={"Origin": wp.origin, "Content-Type": "application/java-archive", "Cookie": owner})
    with OPEN(req, timeout=15) as response:
        assert response.status == 201
    wp.request("admin/plugins/fixture.views/approve", body={"permissions": []}, session=owner)


def verify(engine, width, height):
    errors = []
    with reading_server(flutter=True, owner=True) as (wp, book, owner), engine.launch() as browser:
        install_views(wp, owner)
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
