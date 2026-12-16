"""Compare production Home on synthetic data using both browser distributions.

The TV app has its own display credentials and is exercised by flutter_native.
Use an empty local directory for screenshots. Never pass a household origin.
"""
import argparse
import os
from pathlib import Path
import shutil

from playwright.sync_api import expect, sync_playwright

from flutter_reader import accessible, button, reading_server

SIZES = {
    "phone": (402, 874), "small": (360, 800), "landscape": (874, 402),
    "pad": (834, 1194), "tablet": (1194, 834), "android": (800, 1280),
    "slate": (1280, 800), "mini": (1024, 600), "large": (1366, 1024),
    "web": (1440, 900), "compact": (600, 760),
}


def inspect(browser, flutter, folder, *, phone):
    engine = "flutter" if flutter else "kotlin"
    errors = []
    with reading_server(flutter=flutter) as (wp, _):
        _, session = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        name, value = session.split("=", 1)
        sizes = [(name, size) for name, size in SIZES.items()
                 if (name in {"phone", "small", "landscape"}) == phone]
        context = browser.new_context(service_workers="block", reduced_motion="reduce",
                                      has_touch=phone, screen=dict(width=402, height=874) if phone else None)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        context.route("**/*", lambda route: route.continue_() if route.request.url.startswith(wp.origin + "/")
                      else route.abort())
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.on("pageerror", lambda error: errors.append(str(error)[:100]))
        for preset, (width, height) in sizes:
            page.set_viewport_size(dict(width=width, height=height))
            if preset == sizes[0][0]:
                page.goto(wp.origin + "/reader/#/")
                if flutter:
                    accessible(page)
            start = button(page, "Start reading")
            expect(start).to_be_visible(timeout=15000)
            page.wait_for_timeout(800)
            expect(start).to_be_in_viewport()
            expect(button(page, "1 card due")).to_be_attached()
            assert not errors, errors
            page.screenshot(path=folder / f"{engine}-{preset}.png")
            print(engine, preset, "passed", flush=True)
        context.close()


def run(folder):
    folder.mkdir(parents=True, exist_ok=False)
    with sync_playwright() as pw:
        with pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
        ) as browser:
            for flutter in (False, True):
                for phone in (True, False):
                    inspect(browser, flutter, folder, phone=phone)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", required=True, type=Path)
    run(parser.parse_args().screens)
