"""Use the checked-in typeface with the disposable server, never a reader's own files."""
from pathlib import Path
import re

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, click, focus_field, open_reader, reading_server

FONT = Path(__file__).resolve().parents[2] / "apps/flutter/assets/inter.ttf"


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def settings():
            # One cold navigation. Reloading while a fresh client is still
            # bootstrapping cancels its manifest and account requests.
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings/fonts")
            accessible(page)
            expect(button(page, "Add font")).to_be_visible()

        try:
            settings()
            with page.expect_file_chooser() as chosen:
                click(page, "Add font")
            with page.expect_response(lambda r: r.request.method == "POST" and "/fonts" in r.url) as upload:
                chosen.value.set_files(str(FONT))
            assert upload.value.ok, upload.value.status
            face = upload.value.json()
            with page.expect_response(lambda r: r.url.endswith("/fonts/" + face["id"])) as read:
                page.get_by_role("button", name=re.compile("^" + re.escape(face["family"]))).first.click()
            assert read.value.ok
            page.get_by_role("button", name=re.compile("Read in ")).first.click()
            key = "wordperch.reader.font"
            page.wait_for_function("k => localStorage.getItem(k)?.includes('|font-')", arg=key)
            field = page.get_by_role("textbox", name="Typeface name")
            focus_field(page, field)
            page.keyboard.press("Control+a")
            page.keyboard.type("Lantern Type")
            expect(field).to_have_value("Lantern Type")
            click(page, "Rename")
            expect(page.get_by_role("heading", name="Lantern Type")).to_be_visible()
            settings()
            page.get_by_role("button", name=re.compile("^Lantern Type")).first.click()
            expect(page.get_by_text("Your reading typeface", exact=False).first).to_be_attached()
            if width < 600:
                page.get_by_role("group", name=re.compile("^" + re.escape(face["style"]))).get_by_role("button", name="Remove", exact=True).click()
                page.wait_for_timeout(350)
            else:
                click(page, "Remove " + face["style"])
            click(page, "Remove")
            expect(button(page, "Add font")).to_be_visible()
            assert not errors, errors
            print(engine.name, "font upload, preview, selection, rename and removal passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-840:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
