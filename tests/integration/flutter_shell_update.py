"""Exercise the release worker across upgrades and rollback, on loopback only."""
from contextlib import closing
from http.client import HTTPConnection
import os
import runpy
from unittest.mock import patch
from urllib.parse import urlsplit
from pathlib import Path
import shutil
import subprocess
import sys
import time
from tempfile import TemporaryDirectory

from flutter_shipping import shipping_web
import kotlin_server_archive
from flutter_reader import accessible, button, reading_server, sync_playwright


ROOT = Path(__file__).resolve().parents[2]
FLUTTER = ROOT / "apps/flutter"


def alternate(build):
    # A second release with an observable change in the same-name script.
    # Only change a temporary copy. Let the actual packaging code fingerprint it.
    shutil.copytree(FLUTTER / "build/reader", build)
    for asset in ("sw.js", "index.html"):
        shutil.copyfile(FLUTTER / "web_reader" / asset, build / asset)
    script = build / "startup.js"
    script.write_bytes(b"window.alternateRelease = true;\n" + script.read_bytes())
    subprocess.run([sys.executable, FLUTTER / "tool/offline_shell.py", build], check=True)


def verify(browser, previous):
    with TemporaryDirectory() as folder:
        root = Path(folder)
        # Exercise the production staging and atomic current link on an
        # isolated home. No device, signing material or service is involved.
        with patch.dict(os.environ, WORDPERCH_HOME=folder):
            release = runpy.run_path(str(ROOT / "tools/release/household"))
        assert release["HOME"] == root.resolve()
        release["BUILDS"].mkdir()
        apk = root / "placeholder.apk"
        apk.write_bytes(b"device package sentinel")
        # The household still installs the Kotlin server: stage the archived build (kotlin_server_archive.py).
        release["stage"](200, "0" * 40, kotlin_server_archive.install(), previous, apk)
        kotlin = release["release"](200)
        first = release["stage_web"](200, "1" * 40, FLUTTER / "build/reader")
        alternate(root / "alternate")
        second = release["stage_web"](200, "2" * 40, root / "alternate")
        live = release["CURRENT"] / "web"
        release["select"](kotlin)
        with reading_server(flutter=True, web_root=live) as (wp, _):
            def check_delivery():
                url = urlsplit(wp.origin)
                assert url.scheme == "http" and url.hostname == "127.0.0.1"
                with closing(HTTPConnection(url.hostname, url.port, timeout=15)) as connection:
                    for name, asset in release["browser_files"]().items():
                        release["check_reader_response"](connection, name, asset)
                        if asset.with_name(asset.name + ".gz").is_file():
                            release["check_reader_response"](connection, name, asset, compressed=True)

            check_delivery()
            _, cookie = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            name, value = cookie.split("=", 1)
            ctx = browser.new_context(viewport={"width": 1440, "height": 900}, storage_state={
                "cookies": [], "origins": [{"origin": wp.origin, "localStorage": [
                    {"name": "wordperch.welcomed", "value": "1"},
                ]}],
            })
            ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            downloads = []
            ctx.on("request", lambda r: downloads.append(r.url)
                   if r.service_worker and r.url.endswith(("main.dart.js", ".wasm", ".mjs")) else None)
            page = ctx.new_page()
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)[:120]))

            def open_home(label, *, flutter=True, changed=False, warm=False):
                page.goto("about:blank")
                downloads.clear()
                page.goto(wp.origin + "/reader/")
                if flutter:
                    accessible(page)
                button(page, "Start reading").wait_for(state="visible", timeout=20000)
                assert page.evaluate("Boolean(window.alternateRelease)") == changed, label
                if flutter:
                    deadline = time.monotonic() + 25
                    while not page.evaluate("""async () => {
                      const release = document.querySelector('meta[name="wordperch-shell"]').content;
                      const names = await caches.keys();
                      const registration = await navigator.serviceWorker.getRegistration();
                      if (!registration) return false;
                      // Cache population finishes before skipWaiting and
                      // claim. Wait until the new worker owns the page.
                      return registration.active?.state === 'activated' &&
                        !registration.waiting && !registration.installing &&
                        navigator.serviceWorker.controller === registration.active &&
                        names.filter(n => n.startsWith('wordperch-flutter-shell-')).length === 1 &&
                        names.includes('wordperch-flutter-shell-' + release) &&
                        (await (await caches.open('wordperch-flutter-shell-' + release)).match(
                          new URL('startup.js',location.href))) !== undefined;
                    }"""):
                        if time.monotonic() >= deadline:
                            status = page.evaluate("""async () => {
                              const registration = await navigator.serviceWorker.getRegistration();
                              const id = document.querySelector('meta[name="wordperch-shell"]').content;
                              const cachesForApp = (await caches.keys()).filter(n =>
                                n.startsWith('wordperch-flutter-shell-'));
                              const key = 'wordperch-flutter-shell-' + id;
                              return {active: registration?.active?.state, waiting: registration?.waiting?.state,
                                installing: registration?.installing?.state, cached: cachesForApp.length,
                                assets: cachesForApp.includes(key) ? (await (await caches.open(key)).keys()).length : 0,
                                controlled: !!navigator.serviceWorker.controller};
                            }""")
                            raise AssertionError(f"Worker did not finish activating for {label}: {status}")
                        page.wait_for_timeout(100)
                    expected = sorted(name for name in release["browser_files"]()
                                      if name not in ("reader/", "reader/sw.js")) + ["reader/index.html"]
                    engine = page.evaluate("""() => new URL(
                      navigator.serviceWorker.controller.scriptURL).searchParams.get('engine')""")
                    assert engine in {"skwasm", "skwasm_heavy", "canvaskit", "chromium/canvaskit",
                                      "webparagraph/canvaskit"}, (label, engine)
                    wasm = engine.startswith("skwasm")
                    expected = [
                        name for name in expected
                        if (not name.startswith("reader/canvaskit/") or
                            name.startswith(f"reader/canvaskit/{engine}."))
                        and not (wasm and name.startswith("reader/main.dart.js"))
                        and not (not wasm and name.endswith((".wasm", ".mjs"))
                                 and not name.startswith("reader/canvaskit/"))
                    ]
                    cached = page.evaluate("""async () => {
                      const id = document.querySelector('meta[name="wordperch-shell"]').content;
                      const cache = await caches.open('wordperch-flutter-shell-' + id);
                      const requests = await cache.keys();
                      return requests.map(r => r.url);
                    }""")
                    assert sorted(cached) == sorted(wp.origin + "/" + name for name in expected), label
                    if warm:
                        # Browser resource timing can show zero bytes even
                        # for a network fetch forwarded by the worker.
                        assert not downloads, (label, [u.rsplit("/", 1)[-1] for u in downloads])
                        sizes = page.evaluate("""() => performance.getEntriesByType('resource')
                          .filter(e => /main[.]dart[.]js|[.]wasm$/.test(e.name))
                          .map(e => e.transferSize)""")
                        assert len(sizes) >= 2 and max(sizes) < 1024, (label, sizes)
                else:
                    assert not page.locator('meta[name="wordperch-shell"]').count()
                assert page.evaluate("localStorage.getItem('wordperch.welcomed')") == "1", label
                assert not errors, errors
                print(browser.browser_type.name, label, "passed", flush=True)

            try:
                open_home("Kotlin baseline", flutter=False)
                open_home("Kotlin reload", flutter=False)
                release["select"](first)
                check_delivery()
                open_home("first install")
                open_home("cached launch", warm=True)
                release["select"](second)
                check_delivery()
                open_home("upgrade", changed=True)
                open_home("cached upgrade", changed=True, warm=True)
                release["select"](first)
                check_delivery()
                open_home("rollback")
                release["select"](kotlin)
                check_delivery()
                open_home("Kotlin rollback", flutter=False)
                release["select"](first)
                check_delivery()
                open_home("Flutter after Kotlin")
                open_home("cached return", warm=True)
            finally:
                ctx.close()


if __name__ == "__main__":
    with shipping_web() as previous, sync_playwright() as pw:
        with pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
        ) as browser:
            verify(browser, previous)
        with pw.webkit.launch() as browser:
            verify(browser, previous)
