"""One temporary reader, simulated account availability, real server spending state."""
import re
from answers import answered
from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server
from wording import WORDS


def verify(engine, width, height):
    errors = []
    consent = "/api/v2/me/ai/openrouter/consent"
    prefs = "/api/v2/me/intelligence"
    allowed = {("PUT", consent), ("DELETE", consent)}
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, allowed_ai_writes=allowed,
                           service_workers="block")
        # No provider is active. Supply just the roster entry, with no key.
        page.route(wp.origin + "/api/v2/me/ai", lambda route: route.fulfill(json=dict(
            signInHere=True, connections=[dict(provider="openrouter", label="OpenRouter", domain="openrouter.ai",
                                               method="api_key", state="connected")])))
        actions = []
        preferences = []
        page.on("request", lambda r: preferences.append(r.post_data_json["settings"]["openRouterFreeOnly"])
                if r.url == wp.origin + prefs and r.method == "PATCH" else None)
        page.on("request", lambda r: actions.append(r.method)
                if r.url == wp.origin + consent and r.method != "GET" else None)

        def change(method, label):
            with answered(page, lambda r: r.url == wp.origin + consent and r.request.method == method) as result:
                click(page, label)
            assert result.value.ok, result.value.status
            assert result.value.request.headers.get("x-wordperch-reader")
            return result.value

        def open_terms():
            row = page.get_by_role("button", name=re.compile("Sending your text"))
            expect(row).to_be_visible()
            upper = toggle.bounding_box()
            lower = row.bounding_box()
            assert upper["y"] + upper["height"] <= lower["y"] + 1, (upper, lower)
            row.click()

        try:
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/settings/intelligence")
            accessible(page)
            if width < 600:
                # A phone keeps the accounts on a page of their own.
                click(page, WORDS.phoneAiAccounts)
            page.get_by_role("button", name=re.compile("OpenRouter")).first.click()
            toggle = page.get_by_role("switch", name=re.compile("Free models only"))
            with answered(page, lambda r: r.url == wp.origin + prefs and r.request.method == "PATCH") as save:
                toggle.click()
            assert save.value.ok, save.value.status
            assert save.value.json()["settings"]["openRouterFreeOnly"] is False
            click(page, WORDS.studyCompareNotNow)
            assert actions == []
            open_terms()
            initial = change("PUT", "Allow OpenRouter").json()
            assert initial["perTask"] == 20000 and initial["daily"] == 200000
            open_terms()
            expect(button(page, WORDS.optionsConsentSave)).to_be_disabled()
            page.get_by_role("checkbox", name="$0.05", exact=True).click()
            changed = change("PUT", "Save limits")
            assert changed.request.post_data_json["revision"] == initial["revision"]
            assert changed.json()["perTask"] == 50000
            open_terms()
            change("DELETE", "Stop using OpenRouter")
            expect(page.get_by_role("button", name=re.compile("sends nothing"))).to_be_visible()
            assert actions == ["PUT", "PUT", "DELETE"]
            assert preferences == [False]
            assert not errors, errors
            print(engine.name, "free-only switch, decline, allow, edit and withdraw passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1400:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
