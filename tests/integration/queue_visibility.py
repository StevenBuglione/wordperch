"""Stress the browser queue lock in independent Chromium tabs with an intercepted, empty origin.

This exercises the exact JS critical section used by Kotlin/Wasm. The packaged UI, model,
server and cross-account checks live in intelligence_demo.py.
"""
import argparse
import os
from pathlib import Path
import shutil

from playwright.sync_api import sync_playwright


PLATFORM = (Path(__file__).resolve().parents[2] /
            "ui/screens/src/wasmJsMain/kotlin/wordperch/ui/screens/WebPlatform.kt")


def lock_body():
    source = PLATFORM.read_text()
    start = source.index('js("""', source.index("private fun withBrowserQueueLock(")) + len('js("""')
    return source[start:source.index('""")', start)]


def isolated(browser):
    # Nothing leaves this browser context. Even the initial document is a test fixture.
    context = browser.new_context(service_workers="block")
    context.route("**/*", lambda r: r.fulfill(status=200, content_type="text/html", body="<title>Queue test</title>"))
    return context


def race(browser, modes, count):
    context = isolated(browser)
    try:
        tabs = []
        for enabled in modes:
            tab = context.new_page()
            tab.goto("http://wordperch.test/" if enabled is None else "http://127.0.0.1:34932/")
            if enabled is None:
                assert tab.evaluate("!isSecureContext && !navigator.locks")
            elif enabled:
                assert tab.evaluate("!!navigator.locks")
            else:
                tab.evaluate("Object.defineProperty(navigator, 'locks', {value:undefined})")
            tab.evaluate("() => { window.takeTurn=(work,unavailable)=>" + lock_body() + " }")
            tabs.append(tab)
        for tab in tabs:
            tab.evaluate("""count => {
                window.done = (async () => {
                    for (let i = 0; i < count; i++) {
                        await new Promise((resolve, reject) => window.takeTurn(() => {
                            const before = Number(localStorage.getItem('counter'));
                            localStorage.setItem('counter', String(before + 1));
                            resolve();
                        }, () => reject(Error('Queue unavailable'))));
                    }
                })();
            }""", count)
        for tab in tabs:
            tab.evaluate("window.done")
        expected = count * len(tabs)
        for tab in tabs:
            tab.wait_for_function("n => Number(localStorage.getItem('counter')) === n",
                                  arg=expected, timeout=3000, polling=50)
        names = {True: "Web Locks", False: "IndexedDB", None: "Insecure HTTP"}
        print(" + ".join(names[mode] for mode in modes), "passed", expected, "updates")
    finally:
        context.close()


def check_interruption(browser):
    context, unrelated = isolated(browser), isolated(browser)
    try:
        holder, waiting, separate = context.new_page(), context.new_page(), unrelated.new_page()
        for tab in [holder, waiting, separate]:
            tab.goto("http://127.0.0.1:34932/")
            tab.evaluate("() => { window.takeTurn=(work,unavailable)=>" + lock_body() + " }")
        holder.evaluate("""() => new Promise((ready, reject) => takeTurn(() => {
            localStorage.setItem('counter', '1');
            ready();
        }, reject))""")
        holder.evaluate("""() => new Promise(ready => navigator.locks.request('wordperch.offline', () =>
            new Promise(() => ready())))""")
        waiting.evaluate("""() => {
            window.saved = new Promise((ready, reject) => takeTurn(() => {
                localStorage.setItem('counter', String(Number(localStorage.getItem('counter')) + 1));
                ready();
            }, reject));
        }""")
        waiting.wait_for_function("""async () => (await navigator.locks.query()).pending.some(
            l => l.name === 'wordperch.offline')""", polling=50)
        holder.close()
        waiting.evaluate("window.saved")
        assert waiting.evaluate("localStorage.getItem('counter')") == "2"
        assert separate.evaluate("localStorage.getItem('counter') === null")
        assert separate.evaluate("localStorage.getItem('wordperch.offline.sequence') === null")
        # If the previous write never becomes visible, leave the queue untouched.
        blocked = waiting.evaluate("""() => {
            const get = Storage.prototype.getItem;
            Storage.prototype.getItem = function(k) {
                return k === 'wordperch.offline.sequence' ? '0' : get.call(this, k);
            };
            return new Promise(done => takeTurn(() => done(false), () => done(true)));
        }""")
        assert blocked and waiting.evaluate("localStorage.getItem('counter')") == "2"
        print("Tab close, independent storage and stale write refusal passed")
    finally:
        context.close()
        unrelated.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iterations", type=int, default=1500, help="increments per tab and mode")
    args = parser.parse_args()
    if args.iterations <= 0:
        parser.error("Use a positive iteration count")
    with sync_playwright() as play:
        chromium = play.chromium.launch(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                                        args=["--disable-background-networking"])
        for pairing in [(True, True), (False, False), (True, False), (None, None)]:
            race(chromium, pairing, args.iterations)
        check_interruption(chromium)
        chromium.close()
