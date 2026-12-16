"""Use the actual connector's loopback HTTP boundary with an isolated provider fixture."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import select
import subprocess
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server
from intelligence_demo import ROOT, binary, stop


@contextmanager
def personal_host(origin):
    classes = ROOT / "apps/connector/build/classes/kotlin/test"
    assert (classes / "wordperch/connector/PersonalFixture.class").is_file(), "Run :apps:connector:testClasses"
    with TemporaryDirectory() as home:
        path = binary(Path(home), "apps/connector", "wordperch-connector")
        cp = os.pathsep.join((str(classes), str(Path(path).parents[1] / "lib/*")))
        host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PersonalFixture", origin],
                                env={"HOME": home, "PATH": os.environ["PATH"], "LANG": "C.UTF-8"},
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        try:
            assert select.select([host.stdout], [], [], 8)[0]
            launch = host.stdout.readline().strip()
            assert launch.startswith(origin + "/reader/#/settings/intelligence?personal=")
            port, _ = launch.split("?personal=")[1].split(".")
            yield launch, f"http://127.0.0.1:{int(port)}"
        finally:
            stop(host)


def verify(engine):
    errors, attempts = [], []
    with reading_server(flutter=True) as (wp, _), engine.launch() as browser, personal_host(wp.origin) as (offer, link):
        first = open_reader(browser, wp.origin, 402, 874, errors, service_workers="block")
        page = browser.new_page(storage_state=first.context.storage_state(), service_workers="block",
                                viewport=dict(width=402, height=874))
        first.close()
        page.set_default_timeout(12000)
        page.on("pageerror", lambda e: errors.append(e.name))

        def inspect(route):
            request = route.request
            url = request.url
            if url.startswith(link + "/"):
                assert url in (link + "/account", link + "/attach")
                headers = request.all_headers()
                assert not headers.get("cookie") and not headers.get("referer")
                if url.endswith("/account") and request.method == "POST":
                    attempts.append(request.post_data_json["action"])
            elif not url.startswith(wp.origin + "/"):
                errors.append("Unexpected origin")
                return route.abort()
            return route.continue_()

        page.route("**/*", inspect)

        def named(label):
            return page.get_by_role("button", name=re.compile("^" + label)).first

        try:
            with page.expect_response(link + "/attach") as attached:
                page.goto(offer)
            assert attached.value.ok
            policy = page.locator('meta[http-equiv="Content-Security-Policy"]').get_attribute("content")
            assert policy.split(";")[0].split()[4:] == [link + "/attach", link + "/account"]
            accessible(page)
            expect(named("ChatGPT On this device · Sign in")).to_be_visible()
            expect(named("OpenRouter On this device · Key saved")).to_be_visible()
            assert page.url == wp.origin + "/reader/#/settings/intelligence"
            assert attempts == ["STATUS"] * 4
            named("ChatGPT On this device").click()
            click(page, "Continue with ChatGPT")
            click(page, "Got it")
            click(page, "Preferred model No preference")
            expect(button(page, "Atlas")).to_be_visible()
            assert "Hidden" not in page.locator("body").aria_snapshot()
            click(page, "Birch")
            expect(named("Preferred model Birch")).to_be_visible()
            click(page, "Clear preference")
            click(page, "Sign out and revoke")
            expect(button(page, "Continue with ChatGPT")).to_be_visible()
            click(page, "Account 1 · Switch or add")
            named("Account 2 Sign in").click()
            for leave in [False, True]:
                with page.expect_response(lambda r: r.url == link + "/account" and
                                          r.request.post_data_json["action"] == "CONNECT") as ended:
                    click(page, "Continue with ChatGPT")
                    expect(button(page, "Cancel")).to_be_visible()
                    if not leave:
                        for w, h in ((1194, 834), (874, 402), (402, 874)):
                            page.set_viewport_size(dict(width=w, height=h))
                            expect(button(page, "Cancel")).to_be_visible()
                    click(page, "Back" if leave else "Cancel")
                assert ended.value.ok and ended.value.json()["notice"] == "CANCELLED"
            expect(named("ChatGPT On this device · Sign in")).to_be_visible()
            assert [a for a in attempts if a != "STATUS"] == [
                "CONNECT", "LIST_MODELS", "PREFER_MODEL", "CLEAR_MODEL", "REVOKE",
                "CONNECT", "CANCEL", "CONNECT", "CANCEL"]
            assert not errors
            print(engine.name, "real loopback bridge, test plan, model, revoke, resize and cancel passed", flush=True)
        except Exception:
            print(attempts, page.locator("body").aria_snapshot()[-850:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for engine in (browsers.chromium, browsers.webkit):
            verify(engine)
