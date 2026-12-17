"""Measure signed-in browser startup against a disposable WordPerch server.

Use fresh contexts for cold HTTP caches and reopen the same address for warm
caches. The service worker is disabled to isolate the server distribution.
Run flutter_saved.py separately to exercise the installed offline shell.
"""
import argparse
from contextlib import nullcontext
import gzip
from math import ceil
import os
import shutil
import statistics
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from flutter_shipping import shipping_web
from flutter_reader import accessible, button, reading_server, sync_playwright


def verify_assets(origin):
    def fetch(asset, encoding):
        request = Request(origin + "/reader/" + asset, headers={"Accept-Encoding": encoding})
        with urlopen(request, timeout=10) as response:
            assert response.status == 200
            return response.headers, response.read()

    for asset in ("main.dart.js", "main.dart.wasm", "main.dart.mjs", "assets/AssetManifest.bin.json",
                  "canvaskit/skwasm.wasm", "canvaskit/skwasm_heavy.wasm",
                  "canvaskit/canvaskit.wasm", "canvaskit/chromium/canvaskit.wasm"):
        headers, plain = fetch(asset, "identity")
        compressed_headers, wire = fetch(asset, "gzip")
        assert not headers.get("Content-Encoding")
        assert compressed_headers.get("Content-Encoding") == "gzip"
        assert headers.get_content_type() == compressed_headers.get_content_type()
        if asset.endswith(".mjs"):
            assert headers.get_content_type() in ("text/javascript", "application/javascript")
        if asset.endswith(".wasm"):
            assert headers.get_content_type() == "application/wasm"
        assert len(wire) < len(plain) and gzip.decompress(wire) == plain
        first, zipped = headers["ETag"], compressed_headers["ETag"]
        assert first and zipped and first != zipped
        for encoding, tag in (("identity", first), ("gzip", zipped)):
            conditional = Request(origin + "/reader/" + asset, headers={
                "Accept-Encoding": encoding, "If-None-Match": tag,
            })
            try:
                response = urlopen(conditional, timeout=10)
            except HTTPError as error:
                response = error  # urllib also represents 304 as HTTPError.
            with response:
                assert response.status == 304 and not response.read(), (asset, encoding, response.status)
        print(asset, len(plain), "bytes,", len(wire), "on the wire", flush=True)


def sample(context, origin, flutter):
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)[:120]))
    page.set_default_timeout(20000)
    page.add_init_script('localStorage.setItem("wordperch.welcomed", "1")')
    page.goto(origin + "/reader/#/", wait_until="domcontentloaded")
    if flutter:
        accessible(page)
    start = button(page, "Start reading")
    start.wait_for(state="visible")
    # Compose's accessibility tree sits behind its canvas. Use the same
    # viewport pointer on both clients and require a usable Page control.
    box = start.bounding_box()
    assert box and box["width"] > 0 and box["height"] > 0
    ready, transferred = page.evaluate("""() => [
        performance.now(),
        performance.getEntriesByType('navigation').concat(performance.getEntriesByType('resource'))
          .reduce((n, item) => n + (item.transferSize || 0), 0)
    ]""")
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    button(page, "Display").wait_for(state="visible")
    elapsed = page.evaluate("performance.now()") - ready
    assert not errors, errors
    page.close()
    return round(ready), round(elapsed), transferred


def distribution(numbers):
    values = sorted(numbers)
    return f"median {statistics.median(values)}, p95 {values[ceil(len(values) * .95) - 1]}"


def run(browser, flutter, repeats, previous=None):
    client = "Flutter" if flutter else "Kotlin"
    with reading_server(flutter=True, web_root=previous) as (wp, _):
        if flutter:
            verify_assets(wp.origin)
        _, cookie = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        name, value = cookie.split("=", 1)
        results = {"cold": [], "warm": []}
        for _ in range(repeats):
            context = browser.new_context(viewport={"width": 1440, "height": 900},
                                          service_workers="block")
            try:
                context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
                for state in results:
                    results[state].append(sample(context, wp.origin, flutter))
            finally:
                context.close()
        for state, runs in results.items():
            home, reader, size = zip(*runs)
            print(f"{client} {state} n={repeats} | Start reading ms {distribution(home)} | "
                  f"Page ms {distribution(reader)} | transfer bytes {distribution(size)}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--compare", action="store_true", help="Build and run the pinned Kotlin distribution")
    parser.add_argument("--engine", choices=("chromium", "firefox", "webkit"), default="chromium")
    options = parser.parse_args()
    if options.runs < 1:
        parser.error("--runs must be positive")
    with (shipping_web() if options.compare else nullcontext()) as previous, sync_playwright() as pw:
        launch = {}
        if options.engine == "chromium":
            launch = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                          args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        with getattr(pw, options.engine).launch(**launch) as browser:
            print(options.engine, browser.version, flush=True)
            if options.compare:
                run(browser, False, options.runs, previous)
            run(browser, True, options.runs)
