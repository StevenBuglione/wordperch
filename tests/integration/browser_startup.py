"""Phone browser startup regression. Run after :apps:web-kmp:verifyWebDistribution.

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


def run(browser, web, phone, mode):
    context = browser.new_context(**phone, service_workers="block")
    page = context.new_page()
    page.set_default_timeout(18000)
    scripts, events = [], []
    page.on("pageerror", lambda error: events.append(error.name))

    def route(r):
        url = r.request.url
        if r.request.method != "GET" or not url.startswith(ORIGIN + "/"):
            return r.abort()
        if url.startswith(ORIGIN + "/api/v2/"):
            endpoint = url[len(ORIGIN + "/api/v2/"):]
            if endpoint in API:
                return r.fulfill(json=API[endpoint], status=401 if endpoint == "me" else 200)
            return r.abort()
        if not url.startswith(START):
            return r.abort()
        name = urlsplit(url).path[len("/private/reader/"):] or "index.html"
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

    context.route("**/*", route)
    page.goto(START)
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


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--web", type=Path, default=WEB)
    args.add_argument("--chromium", action="store_true")
    options = args.parse_args()
    web = options.web.resolve()
    assert (web / "wordperch.js").is_file()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROME_BIN"),
            args=["--enable-unsafe-swiftshader"]) if options.chromium else p.webkit.launch()
        phone = dict(p.devices["iPhone 15"], device_scale_factor=3)
        for mode in ("normal", "gpu", "unsupported", "offline"):
            run(browser, web, phone, mode)
        run(browser, web, dict(p.devices["Pixel 7"], device_scale_factor=3), "normal")
        print("Startup, context loss, unsupported graphics, retry and unchanged Android density passed", browser.version)
        browser.close()
