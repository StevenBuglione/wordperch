"""Only the lender may download the original. Use two isolated fixture accounts."""
import re
from zipfile import ZipFile
from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS


def leave_details(page, width):
    """A phone shows the details in a sheet over the chapters. Its close button is named for them."""
    click(page, WORDS.libraryBookChapters)


def verify(engine, width, height):
    errors = []
    with reading_server(separate_libraries=True) as (wp, book), engine.launch() as browser:
        _, other = wp.join("other")
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            click(page, WORDS.clientCloseBook)
            click(page, WORDS.libraryDetails)
            with page.expect_download() as file:
                page.get_by_role("button", name=re.compile("^Download original")).click()
            with ZipFile(file.value.path()) as epub:
                assert "a.xhtml" in epub.namelist()
            assert page.request.get(file.value.url).status in {401, 403}
            leave_details(page, width)
            click(page, WORDS.clientBookActions)
            page.get_by_text(WORDS.libraryMenuLend, exact=True).click()
            page.get_by_text("Lend to other", exact=True).click()
            expect(page.get_by_text(re.compile("^Ask other for it back"))).to_be_visible()
            loan = wp.request(f"books/{book}/loans", session=other)[0]["borrowed"]
            assert loan["canRenew"]
            borrower = browser.new_page(viewport=dict(width=width, height=height))
            borrower.set_default_timeout(9000)
            borrower.on("pageerror", lambda e: errors.append(str(e)[:120]))
            name, value = other.split("=", 1)
            borrower.context.add_cookies([dict(name=name, value=value, url=wp.origin)])
            borrower.on("response", lambda r: errors.append("Read a returned loan")
                        if r.url.endswith(f"/books/{book}/detail") and r.status == 404 else None)
            borrower.goto(f"{wp.origin}/reader/#/book/{book}")
            accessible(borrower)
            click(borrower, WORDS.libraryStart)
            expect(borrower.get_by_text(re.compile("^Borrowed from reader until"))).to_be_attached()
            click(borrower, WORDS.libraryDetails)
            expect(borrower.get_by_role("button", name=re.compile("^Download original"))).to_have_count(0)
            expect(borrower.get_by_role("switch",name=re.compile("^Keep on this device"))).to_have_count(0)
            leave_details(borrower, width)
            click(borrower, WORDS.clientBookActions)
            borrower.get_by_text("Borrowed from reader", exact=True).click()
            borrower.get_by_text("Renew for 21 more days", exact=True).click()
            expect(borrower.get_by_text(re.compile("renewed it once already"))).to_be_visible()
            renewed = wp.request(f"books/{book}/loans", session=other)[0]["borrowed"]
            assert not renewed["canRenew"] and renewed["dueAt"] - loan["dueAt"] == 21 * 86400
            borrower.get_by_text("Give it back to reader", exact=True).click()
            expect(button(borrower, WORDS.libraryLibrary)).to_be_visible()
            click(page, WORDS.commonBack)
            expect(page.get_by_text(WORDS.libraryMenuLend, exact=True)).to_be_visible()
            page.get_by_text(WORDS.libraryMenuLend, exact=True).click()
            page.get_by_text("Lend to other", exact=True).click()
            page.get_by_text(re.compile("^Ask other for it back")).click()
            expect(page.get_by_text("Lend to other", exact=True)).to_be_visible()
            assert not errors, errors
            print(engine.name, "one-use EPUB, lending, renewal, return and recall passed", flush=True)
        except Exception:
            for tab in browser.contexts:
                for p in tab.pages:
                    if not p.is_closed():
                        print(p.locator("body").aria_snapshot()[-740:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834)
        verify(pw.webkit, 402, 874)
