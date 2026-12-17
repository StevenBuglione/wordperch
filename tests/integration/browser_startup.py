"""Phone browser startup regression. Run after :apps:web-kmp:verifyWebDistribution.

Use --flutter after tools/dev/flutter-reader to check the replacement host.
Use Python Playwright with WebKit installed. With --chromium, set CHROME_BIN
to use a local Chromium. The synthetic HTTPS origin never reaches the network.
"""
import argparse
from base64 import b64encode
from pathlib import Path
import os
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
WEB = ROOT / "apps/web-kmp/build/dist/wasmJs/productionExecutable"
ORIGIN = "https://wordperch.test/private"
START = ORIGIN + "/reader/"
API = {
    "showcase": {"covers": [], "name": "Sample"},
    "me": {"code": "sign_in_required"},
    "admin/overview": {"code": "sign_in_required"},
    "auth/methods": {"kavita": True},
    "setup/status": {"state": "owner_exists"},
    "capabilities": {"apiMajor": 2, "libraryConfigured": True, "displayMajor": 2},
}


def assert_painted(page):
    # A working canvas, loaded fonts and accessible labels can all coexist
    # with an entirely white frame on WebKit. Inspect the composited result.
    png = b64encode(page.screenshot(scale="css")).decode("ascii")
    contrast = page.evaluate("""async png => {
        const image = new Image()
        image.src = "data:image/png;base64," + png
        await image.decode()
        const canvas = document.createElement("canvas")
        const ctx = canvas.getContext("2d")
        ctx.drawImage(image, 0, 0, canvas.width, canvas.height)
        const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height).data
        let low = 255, high = 0
        for (let i = 0; i < pixels.length; i += 4) {
            low = Math.min(low, pixels[i])
            high = Math.max(high, pixels[i])
        }
        return high - low
    }""", png)
    assert contrast > 60, f"Reader has no visible content (contrast range {contrast})"


def run(browser, web, phone, mode, *, flutter=False):
    storage = {"cookies": [], "origins": [{
        "origin": "https://wordperch.test",
        "localStorage": [
            {"name": "wordperch.mode", "value": "PAPER"},
            {"name": "wordperch.recovery-test", "value": "preserved"},
        ],
    }]} if flutter else None
    context = browser.new_context(**phone, service_workers="block", storage_state=storage)
    page = context.new_page()
    page.set_default_timeout(18000)
    scripts, events = [], []
    if flutter and mode == "unsupported":
        page.add_init_script("Object.defineProperty(window, 'WebAssembly', {value: undefined})")
    page.on("pageerror", lambda error: events.append(error.name))

    def route(r):
        url = r.request.url
        if r.request.method != "GET" or not url.startswith(ORIGIN + "/"):
            return r.abort()
        if url.startswith(ORIGIN + "/api/v2/"):
            endpoint = url[len(ORIGIN + "/api/v2/"):]
            if endpoint in API:
                return r.fulfill(json=API[endpoint], status=401 if endpoint in {"me", "admin/overview"} else 200)
            return r.abort()
        if not url.startswith(START):
            return r.abort()
        name = urlsplit(url).path[len("/private/reader/"):] or "index.html"
        failed_files = {"guard": {"startup.js"}, "entry": {"main.dart.js", "main.dart.wasm"}}.get(mode, set())
        if flutter and name in failed_files and not failed_files.intersection(scripts):
            scripts.append(name)
            return r.abort()
        if flutter and name == "flutter_bootstrap.js":
            scripts.append(name)
            if mode == "offline" and len(scripts) == 1:
                return r.abort()
            if mode == "slow":
                return r.fulfill(content_type="application/javascript", body="")
            if mode == "gpu":
                return r.fulfill(content_type="application/javascript", body="""
                    const host = document.body.appendChild(document.createElement('flt-glass-pane'));
                    const surface = host.attachShadow({mode: 'open'}).appendChild(document.createElement('canvas'));
                    window.dispatchEvent(new Event('flutter-first-frame'));
                    requestAnimationFrame(() => surface.dispatchEvent(new Event('webglcontextlost')));
                """)
        if name == "wordperch.js":
            scripts.append(name)
            if mode == "offline" and len(scripts) == 1:
                return r.abort()
            if mode == "gpu":
                # WebGL can succeed at context creation, then fail on the first paint.
                return r.fulfill(content_type="application/javascript", body="""
                    const app = document.querySelector('#app')
                    const host = app.appendChild(document.createElement('div')).appendChild(document.createElement('div'))
                    const surface = host.attachShadow({mode:'open'}).appendChild(document.createElement('canvas'))
                    document.querySelector('#splash').remove()
                    requestAnimationFrame(() => surface.dispatchEvent(new Event('webglcontextlost')))
                """)
            if mode == "unsupported":
                return r.fulfill(content_type="application/javascript", body="""
                    document.querySelector('#app').textContent = 'WebGL2 required'
                """)
        asset = (web / name).resolve()
        if not asset.is_relative_to(web) or not asset.is_file():
            return r.fulfill(status=404, body="")
        return r.fulfill(path=asset, content_type="application/wasm" if name.endswith(".wasm") else None)

    if mode == "slow":
        page.clock.install()
    context.route("**/*", route)
    page.goto(START)
    if flutter:
        check_flutter(page, scripts, mode)
        assert not events, events
        context.close()
        return
    if mode != "normal":
        page.locator("#retry").wait_for()
        assert len(scripts) == 1
        assert page.locator("#app").evaluate("node => node.inert")
        if mode != "offline":
            context.close()
            return
        page.locator("#retry").click()
    page.locator("#app canvas").first.wait_for()
    page.locator("#splash").wait_for(state="detached")
    page.wait_for_timeout(450)
    assert not page.locator("#recovery").is_visible()
    assert not page.locator("#app").evaluate("node => node.inert")
    ratio = page.locator("#app canvas").first.evaluate("c => c.width / c.getBoundingClientRect().width")
    assert abs(ratio - (2 if "iPhone" in phone["user_agent"] else 3)) < .02, ratio
    assert len(scripts) == (2 if mode == "offline" else 1)
    assert_painted(page)
    assert not events, events
    context.close()


def check_flutter(page, scripts, mode):
    assert page.locator("html").evaluate("e => e.classList.contains('paper')")
    if mode != "normal":
        if mode == "slow":
            page.clock.fast_forward(31000)
            assert "longer than usual" in page.locator("#detail").inner_text()
        page.locator("#retry").wait_for()
        assert len(scripts) == {"unsupported": 0, "entry": 2}.get(mode, 1), scripts
        assert page.locator("#recovery").evaluate("node => node.matches(':modal')")
        assert page.locator("#retry").evaluate("node => node === document.activeElement")
        if mode == "slow":
            page.evaluate("window.dispatchEvent(new Event('flutter-first-frame'))")
            page.locator("#opening").wait_for(state="detached")
            assert not page.locator("#recovery").is_visible()
            return
        if mode not in {"offline", "guard", "entry"}:
            return
        page.locator("#retry").click()
    page.locator("#opening").wait_for(state="detached")
    # TalkBack signals activation at the exact center of the placeholder.
    placeholder = page.locator("flt-semantics-placeholder").first
    if page.evaluate("navigator.userAgent.includes('Android')"):
        placeholder.tap(force=True)
    else:
        placeholder.evaluate("node => node.click()")
    page.get_by_role("button", name="Use a Kavita API key", exact=True).first.wait_for()
    page.wait_for_timeout(450)
    assert_painted(page)
    # Never cover an active reading session with the startup guard.
    page.evaluate("document.body.dispatchEvent(new Event('webglcontextlost'))")
    assert not page.locator("#recovery").is_visible()
    assert page.evaluate("localStorage.getItem('wordperch.recovery-test')") == "preserved"
    assert len(scripts) == {"guard": 2, "entry": 3, "offline": 2}.get(mode, 1), scripts


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--web", type=Path)
    args.add_argument("--flutter", action="store_true")
    args.add_argument("--chromium", action="store_true")
    options = args.parse_args()
    client = ROOT / "apps/flutter/build/reader" if options.flutter else WEB
    web = (options.web or client).resolve()
    assert (web / ("flutter_bootstrap.js" if options.flutter else "wordperch.js")).is_file()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROME_BIN"),
            args=["--enable-unsafe-swiftshader"]) if options.chromium else p.webkit.launch()
        phone = dict(p.devices["iPhone 15"], device_scale_factor=3)
        modes = ["normal", "gpu", "unsupported", "offline"]
        if options.flutter:
            modes.extend(["guard", "entry", "slow"])
        for mode in modes:
            run(browser, web, phone, mode, flutter=options.flutter)
        run(browser, web, dict(p.devices["Pixel 7"], device_scale_factor=3), "normal", flutter=options.flutter)
        print("Flutter" if options.flutter else "Kotlin", "startup, context loss, unsupported graphics and retry passed", browser.version)
        browser.close()
