"""Release client account boundaries. Provider routes below use test responses only."""
import re
import time
from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS


def verify(engine, width, height):
    errors = []
    base = "/api/v2/me/ai"
    provider = base + "/claude"
    ref = "abcdeFGHiJklmnopqrs"
    flow = "test-authorization-001"
    redeem = provider + "/handoff/redeem"
    finish = provider + "/sign-in/" + flow
    allowed = {("POST", redeem), ("DELETE", finish)}
    with reading_server() as (wp, _), engine.launch() as browser:
        # Keep the page-level provider double in charge of its matching
        # endpoints, including on WebKit after the first navigation.
        page = open_reader(browser, wp.origin, width, height, errors,
                           allowed_ai_writes=allowed, service_workers="block")
        written = []

        def visit(path):
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/" + path)
            accessible(page)

        def fake(route):
            r = route.request
            if r.method != "GET":
                written.append((r.method, r.url.removeprefix(wp.origin)))
            if r.url == wp.origin + base and r.method == "GET":
                return route.fulfill(json=dict(signInHere=True, connections=[
                    dict(provider="claude", label="Claude", domain="example.test",
                         state="signed_out", method="paste_code")
                ]))
            if r.url == wp.origin + redeem and r.method == "POST":
                assert r.post_data_json == {"reference": ref}
                assert r.headers.get("x-wordperch-reader")
                return route.fulfill(json=dict(flow=flow, domain="example.test", expiresAt=int(time.time())+120,
                                               authorizeUrl="https://example.test/approve"))
            if r.url == wp.origin + finish and r.method == "DELETE":
                return route.fulfill(status=204, body="")
            errors.append("Unexpected provider operation")
            route.abort()

        try:
            # Test the real catalog first. No provider sign-in is configured.
            with page.expect_response(lambda r: r.url == wp.origin + base) as result:
                visit("#/settings/intelligence")
                page.get_by_role("button", name=re.compile("^AI accounts")).first.click()
            assert result.value.ok
            expect(button(page, WORDS.commonBack)).to_be_visible()
            page.route(re.compile(re.escape(wp.origin + base) + r"(?:/claude/.*)?$"), fake)
            visit("?connect=claude&handoff=" + ref)
            expect(button(page, WORDS.setupContinue)).to_be_visible()
            assert ref not in page.url and ref not in page.locator("body").aria_snapshot()
            assert not written
            page.get_by_role("button", name=re.compile("^(Close|Cancel)$")).first.click()
            page.wait_for_timeout(350)
            assert not written
            visit("?connect=claude&handoff=" + ref)
            click(page, WORDS.setupContinue)
            expect(page.get_by_role("button", name=re.compile("^(Open sign-in page|Sign in to )")).first).to_be_visible()
            assert written == [("POST", redeem)]
            with page.expect_response(lambda r: r.url == wp.origin + finish and r.request.method == "DELETE"):
                page.get_by_role("button", name=re.compile("^(Close|Cancel)$")).first.click()
            page.reload()
            accessible(page)
            expect(page.get_by_role("heading", name=WORDS.phoneAiVoice, exact=True)).to_be_visible()
            expect(button(page, WORDS.setupContinue)).to_have_count(0)
            assert written == [("POST", redeem), ("DELETE", finish)]
            assert not errors, errors
            print(engine.name, "real connection list and simulated one-time sign-in, cancellation and reload passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-700:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
