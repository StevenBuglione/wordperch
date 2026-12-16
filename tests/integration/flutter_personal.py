"""Local WordPerch Personal boundary. Intercept only test commands, never a provider."""
import re
from urllib.parse import urlsplit
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


def verify(engine, width, height):
    errors, calls = [], []
    offer, tab, token = "z"*43, "a"*43, "b"*43
    with reading_server(flutter=True) as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")
        # Intercept under the same disposable origin. Even here no cookies or referrer may be sent.
        port = urlsplit(wp.origin).port
        settings = wp.origin + "/reader/#/settings/intelligence"

        def visit(suffix):
            page.goto("about:blank")
            page.goto(settings + suffix)
            accessible(page)
            # The semantics placeholder can be ready before the Dart entry
            # point. Require the exact cleaned route before the first screen.
            page.locator("#opening").wait_for(state="detached")
            assert page.evaluate("location.href") == settings

        def desktop(route):
            r = route.request
            assert r.method == "POST"
            headers = r.all_headers()
            assert not headers.get("cookie") and not headers.get("referer")
            body = r.post_data_json
            if r.url.endswith("/attach"):
                assert page.evaluate("location.href") == settings
                assert headers["x-wordperch-tab"] == offer and body == {}
                calls.append("attach")
                return route.fulfill(body=tab)
            assert headers["x-wordperch-tab"] == tab
            assert set(body) <= {"action", "provider", "reader", "slot", "choice"}
            action = body["action"]
            slot = body.get("slot", 0)
            calls.append((body["provider"], slot, action))
            if body["provider"] == "OPENROUTER":
                assert action == "STATUS" and slot == 0
                return route.fulfill(json={"state": "SIGNED_OUT"})
            assert body["provider"] == "CHATGPT"
            if action == "STATUS":
                return route.fulfill(json={"state": "PLAN" if slot == 1 else "SIGNED_OUT"})
            assert slot == 1
            if action == "LIST_MODELS":
                return route.fulfill(json={"state": "PLAN", "models": {"rows": [
                    {"title": "Sample A", "choice": token}]}})
            if action == "PREFER_MODEL":
                assert body["choice"] == token
                return route.fulfill(json={"state": "PLAN", "preferredModel": "Sample A", "notice": "MODEL_SAVED"})
            if action == "CLEAR_MODEL":
                return route.fulfill(json={"state": "PLAN", "notice": "MODEL_CLEARED"})
            if action == "REVOKE":
                return route.fulfill(json={"state": "SIGNED_OUT", "notice": "CHECK_CHATGPT"})
            assert action == "ACKNOWLEDGE"
            return route.fulfill(json={"state": "SIGNED_OUT"})

        page.route(wp.origin + "/attach", desktop)
        page.route(wp.origin + "/account", desktop)
        page.route("**/api/v2/me/ai", lambda route: route.fulfill(json={"signInHere": True, "connections": []}))

        def named(pattern):
            return page.get_by_role("button", name=re.compile(pattern)).first

        try:
            visit(f"?personal=65536.{offer}")
            expect(page.get_by_role("heading", name="Intelligence")).to_be_visible()
            assert not calls
            visit(f"?personal={port}.{offer}")
            expect(named("ChatGPT On this device · Plan connected")).to_be_visible()
            click(page, "Back")
            click(page, "Account")
            click(page, "Sign out")
            named("ChatGPT · Account 2").click()
            expect(button(page, "Sign out and revoke")).to_be_visible()
            expect(named("Preferred model")).to_have_count(0)
            click(page, "Back to accounts")
            expect(button(page, "Sign out of WordPerch")).to_be_visible()
            click(page, "Cancel")
            assert all(r[2] == "STATUS" for r in calls[1:])
            click(page, "Account")
            click(page, "Settings")
            named("Intelligence( Models and privacy)?").click()
            named("ChatGPT On this device · Plan connected").click()
            page.wait_for_timeout(450)
            click(page, "Model capabilities")
            expect(page.get_by_text("Input only", exact=False).first).to_be_visible()
            assert "Unsupported" in page.locator("body").aria_snapshot()
            click(page, "Account 2 · Switch or add")
            named("Account 1 Sign in").click()
            expect(button(page, "Continue with ChatGPT")).to_be_visible()
            page.wait_for_timeout(450)
            click(page, "Account 1 · Switch or add")
            named("Account 2 Plan connected").click()
            page.wait_for_timeout(450)
            click(page, "Preferred model No preference")
            expect(button(page, "Sample A")).to_be_visible()
            model = button(page, "Sample A").bounding_box()
            picker = button(page, "Preferred model No preference").bounding_box()
            assert model["y"] >= picker["y"] + picker["height"] and model["height"] <= 80
            click(page, "Sample A")
            expect(named("Preferred model Sample A")).to_be_visible()
            click(page, "Clear preference")
            click(page, "Sign out and revoke")
            click(page, "Dismiss warning")
            expect(button(page, "Continue with ChatGPT")).to_be_visible()
            assert [r[2] for r in calls[1:] if r[2] != "STATUS"] == [
                "LIST_MODELS", "PREFER_MODEL", "CLEAR_MODEL", "REVOKE", "ACKNOWLEDGE"]
            visit("")
            expect(page.get_by_role("heading", name="Intelligence")).to_be_visible()
            expect(named("ChatGPT On this device")).to_have_count(0)
            assert calls.count("attach") == 1 and not errors, errors
            print(engine.name, "desktop attach, cancellation, device access, account slots, model choice, warning and fresh tab passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1100:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as browsers:
        verify(browsers.chromium, 1400, 950)
        verify(browsers.webkit, 1024, 768)
