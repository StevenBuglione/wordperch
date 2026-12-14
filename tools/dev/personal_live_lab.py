#!/usr/bin/env python3
"""Desktop only. KMP account controls, disposable reader and real provider authorization.
No terminal sign-in. Never log launch tickets, callback addresses, cookies or account data.
"""
from pathlib import Path
import os
import resource
import select
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).
from codex_voice_lab import ROOT, library, report, require


def check(mode, output):
    from playwright.sync_api import sync_playwright
    os.umask(0o077)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    output.mkdir(mode=0o700, parents=True, exist_ok=True)
    if mode == "--one-saved-passage":
        sys.path.insert(0, str(ROOT / "tests/integration"))
        from personal_passage import library as passage_library, exercise
        with passage_library() as (wp, reader, book, connector, _, profile), sync_playwright() as pw:
            cp = os.pathsep.join((str(ROOT / "apps/connector/build/classes/kotlin/lab"),
                                  str(ROOT / "apps/connector/build/classes/kotlin/test"),
                                  str(Path(connector).parents[1] / "lib/*")))
            browser = pw.chromium.launch(executable_path=shutil.which("chromium"),
                args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
            host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PersonalLiveLab", wp.origin, mode, profile],
                                    stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            try:
                exercise(browser, wp, reader, book, host, output, live=True)
                report("Verified Chromium " + browser.version + " • saved passage and account lifecycle")
            finally:
                host.stdin.close()
                browser.close()
                require(host.wait(timeout=40) == 0, "Check provider settings. Cleanup unconfirmed.")
                report("Test account signed out")
        return
    chat = mode == "--one-chatgpt-explain"
    require(chat or mode == "--openrouter-account", "Choose a specific live check")
    build = ROOT / "apps/connector/build"
    cp = os.pathsep.join(str(build / p) for p in ("classes/kotlin/lab", "classes/kotlin/test", "install/wordperch-connector/lib/*"))
    with library() as (wp, reader, _), sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        host = subprocess.Popen(["java", "-cp", cp, "wordperch.connector.PersonalLiveLab", wp.origin, mode],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        try:
            require(select.select([host.stdout], [], [], 10)[0], "Bridge startup timeout")
            launch = host.stdout.readline().strip()
            settings = wp.origin + "/reader/#/settings/intelligence"
            require(launch.startswith(settings + "?personal="), "Bridge launch failed")
            port, ticket = launch.split("?personal=")[1].split(".")
            bridge = "http://127.0.0.1:" + str(int(port))
            context = browser.new_context(service_workers="block", viewport=dict(width=402, height=874))
            context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
                (wp.origin + "/", bridge + "/")) else r.abort())
            name, value = reader.split("=", 1)
            context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            page = context.new_page()
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            errors = []
            page.on("pageerror", lambda error: errors.append(error.name))
            with page.expect_response(bridge + "/attach") as attached:
                page.goto(launch)
            require(attached.value.ok, "Bridge refused attach")
            page.wait_for_timeout(1600)
            require(page.url == settings, "Launch URL was not cleared")
            slug = "chatgpt" if chat else "openrouter"

            def click(label, action):
                # Resolve the intended accessible control, independent of row order or viewport.
                button = page.get_by_role("button", name=label)
                require(button.count() == 1, "Missing or ambiguous account control")
                with page.expect_response(bridge + "/account", timeout=220000 if action == "CONNECT" else 20000) as reply:
                    button.click(force=True)
                command = reply.value.request.post_data_json
                require(reply.value.ok and command["action"] == action and command.get("slot", 0) == 0 and
                        command["provider"] == ("CHATGPT" if chat else "OPENROUTER"),
                        "Unexpected account operation")
                page.wait_for_timeout(700)
                page.screenshot(path=str(output / (slug + "-" + action.lower() + ".png")))
                result = reply.value.json()
                report(slug + " " + action + " " + result["state"] + " " + result.get("notice", "NONE"))
                return result

            require(click("ChatGPT ChatGPT plan" if chat else "OpenRouter Personal credits", "STATUS")["state"] == "SIGNED_OUT", "Unexpected prior account")
            report("Opening the official system browser. Finish sign-in there.")
            signed = click("Continue with ChatGPT" if chat else "Connect OpenRouter", "CONNECT")
            require(signed["state"] == ("PLAN" if chat else "KEY"), "Account authorization not verified")
            if signed.get("notice") == "FIRST_PLAN":
                page.keyboard.press("Escape")
                page.wait_for_timeout(600)
            page.screenshot(path=str(output / (slug + "-account.png")))
            verified = True
            if chat:
                host.stdin.write("EXPLAIN\n")
                host.stdin.flush()
                require(select.select([host.stdout], [], [], 90)[0], "No reply to one-shot check")
                status = host.stdout.readline().strip()
                verified = status.startswith("Verified GPT-6.1-Sol")
                report(status if verified or status.startswith("Stopped ") else "Unverified")
            ended = click("Sign out and revoke" if chat else "Remove from this device", "REVOKE" if chat else "REMOVE")
            require(ended["state"] == "SIGNED_OUT" and ended.get("notice") ==
                    ("REVOKED" if chat else "LOCAL_ONLY"), "Cleanup not confirmed")
            storage = page.evaluate("JSON.stringify([localStorage,sessionStorage,history.state])")
            require(ticket not in storage and attached.value.text() not in storage and not errors,
                    "Storage or UI errors")
            require(verified, "One-shot response not verified")
            report("Verified Chromium " + browser.version + " • KMP account lifecycle")
        finally:
            browser.close()
            host.stdin.close()
            require(host.wait(timeout=35) == 0, "Check provider settings. Cleanup unconfirmed.")


if __name__ == "__main__":
    lab_state.start()
    require(len(sys.argv) == 3, "Supply mode and private screen folder")
    try:
        check(sys.argv[1], Path(sys.argv[2]))
    except Exception as exc:
        report("Stopped: " + (str(exc) if type(exc) is RuntimeError else type(exc).__name__))
        sys.exit(1)
