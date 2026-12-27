"""Stress the browser queue lock in independent browser tabs with an intercepted, empty origin.

Run tools/dev/flutter-reader first: the tabs load the built reader's queue script.
The origin is synthetic, and no application or account data is loaded.
"""
import argparse
import os
from pathlib import Path
import shutil
import signal
import sys
from tempfile import TemporaryDirectory
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from browser import sync_playwright  # noqa: E402


ROOT = Path(__file__).resolve().parents[2]
QUEUES = ROOT / "apps/flutter/build/reader/offline.js"


def install(tab):
    tab.add_script_tag(path=str(QUEUES))
    tab.evaluate("""() => {
        window.takeTurn = (work, unavailable) => window.wordperchQueues.lock(work).catch(unavailable)
    }""")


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
            install(tab)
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
        for tab in (holder, waiting, separate):
            tab.goto("http://127.0.0.1:34932/")
            install(tab)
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
        refused = separate.evaluate("""() => {
            Object.defineProperty(window, 'indexedDB', {value: {open() { throw new DOMException('Refused', 'SecurityError'); }}});
            return new Promise(done => takeTurn(() => done('worked'), () => done('refused')));
        }""")
        assert refused == "refused", "a browser without its database has to say so"
        print("Refused database passed")
        silent = context.new_page()
        silent.goto("http://127.0.0.1:34932/")
        install(silent)
        found = silent.evaluate("""async () => {
            const real = IDBFactory.prototype.open, took = [], said = [];
            const turn = () => new Promise(done => wordperchQueues.turn(
                () => { said.push('database'); return {}; }, false, () => said.push('page storage')).then(done));
            IDBFactory.prototype.open = () => new EventTarget();
            for (let i = 0; i < 2; i++) {
                const began = performance.now();
                await turn();
                took.push(performance.now() - began);
            }
            IDBFactory.prototype.open = real;
            await turn();
            return [said, took];
        }""")
        assert found[0] == ["page storage", "page storage", "database"], found
        assert 2500 < found[1][0] < 8000 and found[1][1] < 3000, found
        print("Database that never answers passed")
    finally:
        context.close()
        unrelated.close()


HOME = "http://127.0.0.1:34932/"
SAVE = """() => new Promise((saved, refused) => takeTurn(() => {
    localStorage.setItem('counter', String(Number(localStorage.getItem('counter')) + 1));
    saved(Number(localStorage.getItem('counter')));
}, () => refused(Error('refused'))))"""
KEEP = """() => new Promise((saved, refused) => wordperchQueues.turn(held => {
    const at = held.indexOf('entry:saved.check');
    const next = String((at < 0 ? 0 : Number(held[at + 1])) + 1);
    saved(Number(next));
    return {put: ['entry:saved.check', next], copy: ['wordperch.saved.check', next]};
}, false, () => refused(Error('no database'))).catch(() => refused(Error('refused'))))"""
COUNTS = """() => new Promise(done => {
    const open = indexedDB.open('wordperch.offline.lock', 1);
    open.onsuccess = () => {
        const read = open.result.transaction('lock').objectStore('lock').get('sequence');
        read.onsuccess = () => { open.result.close(); done([read.result, Number(localStorage.getItem('wordperch.offline.sequence'))]); };
    };
})"""


def check_late_tab(browser, engine):
    """A tab that is only behind waits for the others, and never saves over them."""
    context = isolated(browser)
    try:
        older, newer = context.new_page(), context.new_page()
        for tab in (older, newer):
            tab.goto(HOME)
            install(tab)
        assert older.evaluate(SAVE) == 1
        assert newer.evaluate(SAVE) == 2
        older.evaluate("""() => {
            const get = Storage.prototype.getItem, behind = performance.now() + 700;
            Storage.prototype.getItem = function(k) {
                return k === 'wordperch.offline.sequence' && performance.now() < behind ? '1' : get.call(this, k);
            };
        }""")
        assert older.evaluate(SAVE) == 3
        if engine == "chromium":
            session = context.new_cdp_session(older)
            session.send("Page.setWebLifecycleState", {"state": "frozen"})
            for expected in range(4, 24):
                assert newer.evaluate(SAVE) == expected
            newer.close()
            session.send("Page.setWebLifecycleState", {"state": "active"})
            assert older.evaluate(SAVE) == 24
        for number in range(0, 60, 2):
            if engine == "chromium":
                newer = older
            assert [older.evaluate(KEEP), newer.evaluate(KEEP)] == [number + 1, number + 2]
        print("Late tab passed")
    finally:
        context.close()


def end(profile):
    """Kill the browser of this profile, as a crash or a power cut would."""
    def ours():
        for line in Path("/proc").glob("[0-9]*/cmdline"):
            try:
                if os.fsencode(profile) in line.read_bytes() and int(line.parent.name) != os.getpid():
                    yield int(line.parent.name)
            except OSError:
                pass
    deadline = time.monotonic() + 20
    while pids := list(ours()):
        assert time.monotonic() < deadline, "the browser is still running"
        for pid in pids:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        time.sleep(0.2)


def check_crash(engine, options, home, rounds):
    """A browser that lost its page storage in a crash can save again, in every tab it opens."""
    lost = 0
    with TemporaryDirectory() as profile:
        def start(tabs):
            context = engine.launch_persistent_context(profile, service_workers="block", **options)
            context.route("**/*", lambda r: r.fulfill(status=200, content_type="text/html", body="<title>Queue test</title>"))
            pages = [context.new_page() for _ in range(tabs)]
            for page in pages:
                page.goto(home)
            return context, pages

        context, (page,) = start(1)
        install(page)
        page.evaluate(SAVE)
        for _ in range(rounds):
            page.wait_for_timeout(1500)
            for _ in range(25):
                page.evaluate(SAVE)
                kept = page.evaluate(KEEP)
            end(profile)
            try:
                context.close()
            except Exception:
                pass
            context, pages = start(2)
            committed, visible = pages[0].evaluate(COUNTS)
            lost += visible < committed
            for each in pages:
                install(each)
            assert [each.evaluate(KEEP) for each in pages] == [kept + 1, kept + 2], "an entry was lost"
            begun = time.monotonic()
            found = [each.evaluate(SAVE) for each in pages + pages]
            assert found == list(range(found[0], found[0] + 4)), found
            assert time.monotonic() - begun < 8, "saving took too long after a crash"
            committed, visible = pages[1].evaluate(COUNTS)
            assert visible >= committed, (committed, visible)
            pages[0].close()
            page = pages[1]
        context.close()
    print(f"Killed at {home} and saved again; storage was behind {lost} of {rounds} times")
    return lost


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iterations", type=int, default=1500, help="increments per tab and mode")
    parser.add_argument("--engine", choices=("chromium", "webkit", "firefox"), default="chromium")
    args = parser.parse_args()
    if args.iterations <= 0:
        parser.error("Use a positive iteration count")
    if not QUEUES.is_file() or QUEUES.read_bytes() != (ROOT / "apps/flutter/web_reader/offline.js").read_bytes():
        parser.error("Run tools/dev/flutter-reader for this revision first")
    if not __debug__:
        raise RuntimeError("Queue checks require Python assertions")
    with sync_playwright() as play:
        options = {}
        if args.engine == "chromium":
            options = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                           args=["--disable-background-networking"])
        with getattr(play, args.engine).launch(**options) as browser:
            print(args.engine, flush=True)
            for modes in [(True, True), (False, False), (True, False), (None, None)]:
                race(browser, modes, args.iterations)
            check_interruption(browser)
            check_late_tab(browser, args.engine)
        if args.engine != "firefox":
            if args.engine == "webkit" and os.environ.get("WEBKIT_BIN"):
                options = dict(executable_path=os.environ["WEBKIT_BIN"])
            for home, rounds in ((HOME, 3), ("http://wordperch.test/", 1)):
                lost = check_crash(getattr(play, args.engine), options, home, rounds)
                assert lost or args.engine != "chromium", "Chromium lost nothing, so this proved nothing"
