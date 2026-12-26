"""Exercise import, export and profile removal only inside the temporary fixture."""
from io import BytesIO
import json
import re
from zipfile import ZipFile
from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, signed_out, open_reader, reading_server
from wording import WORDS


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        _, peer = wp.sign_in()

        def choose(label):
            page.get_by_role("button", name=re.compile("^" + label)).first.click()

        def download():
            with page.expect_download() as file:
                click(page, WORDS.notesExportDownload)
            contents = file.value.path().read_bytes()
            expect(button(page, WORDS.notesExportDownload)).to_be_visible()
            return contents

        def restore(payload, name, ok=True):
            with page.expect_file_chooser() as picker:
                choose("Import a WordPerch")
            replies = []

            def keep(route):
                """The reader may move on before the answer's body is read, so it is kept on the way through."""
                response = route.fetch()
                replies.append((response.ok, response.status, response.json()))
                route.fulfill(response=response)

            page.route("**/me/import", keep)
            with page.expect_response(lambda r: r.url.endswith("/me/import")) as heard:
                picker.value.set_files(dict(name=name, mimeType="application/octet-stream", buffer=payload))
            page.unroute("**/me/import", keep)
            if not replies:
                # WebKit sends an upload past the page's routes, and keeps the answer's body.
                replies.append((heard.value.ok, heard.value.status, heard.value.json()))
            (succeeded, status, report), = replies
            assert succeeded == ok, status
            return report

        try:
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings")
            accessible(page)
            if width < 600:
                choose("^Account")
                choose("^Your data")
            else:
                choose("Privacy")
            choose("Export your data")
            original = download()
            with ZipFile(BytesIO(original)) as archive:
                data = archive.read("wordperch.json")
                assert b"Jory" in data and "notes.md" in archive.namelist()
            choose("Markdown files")
            with ZipFile(BytesIO(download())) as vault:
                assert any(p.startswith("WordPerch/") and b"Jory" in vault.read(p) for p in vault.namelist())
            choose("WordPerch archive")
            raw = download()
            assert b"Jory" in raw and json.loads(raw)
            click(page, WORDS.commonBack)
            assert restore(b"{", "truncated.json", False)["code"] == "invalid_archive"
            wp.request(f"me/books/{book}", method="DELETE", session=peer, status=204)
            assert not wp.request("me/data", session=peer)[0].get("notes")
            assert restore(original, "restore.zip")["notes"] == 1
            for _ in range(2):
                report = restore(raw, "wordperch.json")
                assert report["alreadyHere"] >= 1 and not report.get("notes"), report
            choose("Delete my profile")
            click(page, WORDS.commonCancel)
            assert wp.request("me/data", session=peer)[0]["notes"] == 1
            choose("Delete my profile")
            with page.expect_response(lambda r: r.url.endswith("/me") and r.request.method == "DELETE") as removed:
                click(page, WORDS.settingsDelete)
            assert removed.value.status == 204
            signed_out(page)
            wp.request("me/data", session=peer, status=401)
            assert not errors, errors
            print(engine.name, "ZIP, Markdown, JSON, invalid import, repeat import and test profile removal passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1080:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1210, 828)
        verify(pw.webkit, 402, 874)
