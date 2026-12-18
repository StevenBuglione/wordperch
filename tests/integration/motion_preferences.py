"""Check the normal reader's live Reduce Motion preference in an isolated library."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
from threading import Thread

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intelligence_demo as demo  # noqa: E402
from servers import installed_server  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


@contextmanager
def library(*, flutter=False):
    """A disposable server, synthetic library and reader (kept from the retired voice lab's host, M10 S5h)."""
    with tempfile.TemporaryDirectory() as folder, demo.ThreadingHTTPServer(("127.0.0.1", 0), demo.Books) as books:
        tmp = Path(folder)
        Thread(target=books.serve_forever, daemon=True).start()
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        server = str(installed_server(None))
        web = ROOT / ("apps/flutter/build/reader" if flutter else "apps/web-kmp/build/dist/wasmJs/productionExecutable")
        env = dict(HOME=folder, PATH=os.environ["PATH"], LANG="C.UTF-8",
                   WORDPERCH_STATE_DIR=str(tmp / "db"), WORDPERCH_ASSETS_DIR=str(tmp / "assets"),
                   WORDPERCH_PLUGINS_DIR=str(tmp / "plugins"), WORDPERCH_KEY_FILE=str(tmp / "key"),
                   WORDPERCH_WEB_DIR=str(web), WORDPERCH_BIND_ADDRESS="127.0.0.1", WORDPERCH_PORT=str(port),
                   WORDPERCH_LOCAL_PORT=str(port), WORDPERCH_ALLOW_READER_ADMISSION="true",
                   WORDPERCH_ALLOW_PRIVATE_HTTP="true", WORDPERCH_KAVITA_URL="http://127.0.0.1:%d" % books.server_port)

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env, stderr=subprocess.DEVNULL,
                                           text=True).strip()
        admin("init-key")
        owner = admin("claim")
        wp = demo.WordPerch(port)
        wp.origin = "http://127.0.0.1:%d" % port
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Trial"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            yield wp, reader, demo.synthetic_reading(tmp / "db", open_book=None)
        finally:
            demo.stop(process)
            books.shutdown()


def exercise(browser, wp, reader, width, height, output):
    ctx = browser.new_context(viewport=dict(width=width, height=height), service_workers="block",
                              reduced_motion="reduce")
    try:
        ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = reader.split("=", 1)
        ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = ctx.new_page()
        errors = []
        page.on("pageerror", lambda err: errors.append(err.name))
        page.add_init_script("""localStorage.setItem("wordperch.welcomed", "1");
                                localStorage.setItem("wordperch.a11y.motion", "off")""")
        page.goto(wp.origin + "/reader/#/settings/accessibility")
        page.get_by_role("heading", name="Accessibility", exact=True).wait_for(timeout=15000)
        notice = "Your device is reducing motion"
        switch = page.get_by_role("switch", name="Reduce motion")
        preference = 'localStorage.getItem("wordperch.a11y.motion")'
        body = page.locator("body")
        # Bring the row inside the canvas viewport before interacting with its semantics node.
        page.wait_for_timeout(550)
        page.mouse.move(width * .7, height * .65)
        page.mouse.wheel(0, 360)
        page.wait_for_timeout(650)

        def check_system(saved):
            expect(body).to_contain_text(notice)
            assert notice in body.aria_snapshot()
            expect(switch).to_have_count(0)
            assert page.evaluate(preference) == saved
            page.emulate_media(reduced_motion="no-preference")
            expect(switch).to_have_attribute("aria-checked", "true" if saved == "on" else "false")
            expect(body).not_to_contain_text(notice)
            assert page.evaluate(preference) == saved

        if output:
            page.screenshot(path=output / ("motion-system-%d.png" % width))
        check_system("off")
        bounds = switch.bounding_box()
        assert bounds and bounds["y"] >= 0 and bounds["y"] + bounds["height"] <= height
        # A Compose/Wasm click targets the canvas at the semantics node's centre.
        switch.click(force=True)
        expect(switch).to_have_attribute("aria-checked", "true")
        assert page.evaluate(preference) == "on"
        page.emulate_media(reduced_motion="reduce")
        check_system("on")
        if output:
            page.screenshot(path=output / ("motion-local-%d.png" % width))
        switch.click(force=True)
        expect(switch).to_have_attribute("aria-checked", "false")
        assert page.evaluate(preference) == "off" and not errors
    finally:
        ctx.close()


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("--chromium", action="store_true")
    args.add_argument("--output", type=Path)
    opts = args.parse_args()
    if opts.output:
        opts.output.mkdir(parents=True, exist_ok=True)
    with library() as (wp, reader, _), sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROME_BIN"),
            args=["--enable-unsafe-swiftshader"]) if opts.chromium else p.webkit.launch()
        try:
            for width, height in ((402, 874), (1194, 834)):
                exercise(browser, wp, reader, width, height, opts.output)
            print("Verified motion settings", browser.version)
        finally:
            browser.close()
