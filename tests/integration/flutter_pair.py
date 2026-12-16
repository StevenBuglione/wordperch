"""Test the scan, sign-in and approval boundary without involving a real TV."""
from playwright.sync_api import sync_playwright, expect

from flutter_reader import accessible, button, click, reading_server


def verify(browser):
    with reading_server(flutter=True) as (wp, _):
        offer, _ = wp.request("pairings", body={"name": "Sample TV", "apiMajor": 2}, status=201)
        page = browser.new_page(viewport={"width": 402, "height": 874})
        page.set_default_timeout(9500)
        errors, approvals = [], []
        page.on("pageerror", lambda e: errors.append(type(e).__name__))
        page.on("request", lambda req: approvals.append(True) if req.url.endswith("/approve") else None)

        def pending():
            return page.evaluate("() => !!localStorage.getItem('wordperch.pair.pending')")

        def exchange(status):
            return wp.request(f'pairings/{offer["id"]}/exchange', body={"proof": offer["proof"]}, status=status)[0]

        try:
            page.goto(wp.origin + "/reader/?pair=" + offer["code"])
            accessible(page)
            expect(button(page, "Use a Kavita API key")).to_be_visible()
            assert offer["code"] not in page.url and pending()
            page.reload()
            accessible(page)
            click(page, "Use a Kavita API key")
            page.get_by_role("textbox", name="Kavita API key").click()
            page.keyboard.type("synthetic-reader")
            click(page, "Sign in")
            click(page, "Start reading")
            expect(button(page, "Approve")).to_be_visible()
            assert not pending() and not approvals
            click(page, "Cancel")
            exchange(409)
            assert not approvals
            click(page, "Review device")
            click(page, "Approve")
            assert len(approvals) == 1
            assert exchange(200)["name"] == "Sample TV"
            page.reload()
            accessible(page)
            expect(button(page, "Disconnect")).to_be_visible()
            expect(button(page, "Approve")).to_have_count(0)
            assert not pending() and not errors and len(approvals) == 1
            print(browser.browser_type.name, "pair link, reload, sign-in, cancel and approval passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome)
        verify(webkit)
