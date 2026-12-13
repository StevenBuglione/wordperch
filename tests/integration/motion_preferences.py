"""Check the normal reader's live Reduce Motion preference in an isolated library."""
import argparse
import os
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
from codex_voice_lab import library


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
