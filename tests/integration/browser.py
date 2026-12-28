"""The browsers for every browser check.

Every check starts its browsers here, so a result names the browser it came from. CHROME_BIN, WEBKIT_BIN and
FIREFOX_BIN choose the program for each engine; without them Playwright uses its own. After each launch the browser
runs a script that tells the engines apart by what they can do, and a check stops if another engine answers. No browser
started here can reach this computer's speakers (tools/dev/silent.py). When a browser is closed, its check fails if the app
asked a model for something the check hadn't named (model_requests.py). Before its first Chromium or WebKit a check waits
until the graphics card has room (tools/dev/graphics_room.py).

Server checks share this code and run in the gate, where Playwright isn't installed.
"""
import os
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/dev"))
from silent import silenced  # noqa: E402  Before Playwright starts anything.
from graphics_room import wait_for_room  # noqa: E402
from model_requests import Watch, nothing_unasked  # noqa: E402

try:
    from playwright.async_api import async_playwright as _async_playwright, expect as async_expect
    from playwright.sync_api import (BrowserContext, Locator, Page, TimeoutError as BrowserTimeout, expect,
                                     sync_playwright as _sync_playwright)
except ModuleNotFoundError as missing:
    absent = missing
    BrowserContext = Locator = Page = None

    def _sync_playwright():
        raise absent

    _async_playwright = _sync_playwright
    expect = async_expect = None
    BrowserTimeout = TimeoutError

__all__ = ["BrowserTimeout", "async_expect", "async_playwright", "expect", "sync_playwright"]

# A builder runs many checks at once, so everything takes longer there. tools/dev/test-files sets this.
PATIENCE = float(os.environ.get("BROWSER_PATIENCE", "1"))
SHOWN = 4000


def _shows(page):
    """What a page says, for the log of a check that stopped on it."""
    try:
        return f"The page was {page.url.partition('/reader/')[2] or page.url}\n{page.locator('body').aria_snapshot()[:SHOWN]}"
    except Exception as gone:
        return f"The page can't be read: {gone}"


def _telling(act):
    def acted(self, *args, **kwargs):
        try:
            return act(self, *args, **kwargs)
        except Exception:
            print(_shows(self.page), flush=True)
            raise
    return acted


if _sync_playwright.__module__.startswith("playwright"):
    for act in ("click", "tap", "wait_for", "fill"):
        setattr(Locator, act, _telling(getattr(Locator, act)))
    for kind in (BrowserContext, Page):
        def patient(self, timeout, _set=kind.set_default_timeout):
            _set(self, timeout * PATIENCE)
        kind.set_default_timeout = patient
    expect.set_options(timeout=5000 * PATIENCE)

PROGRAMS = {"chromium": "CHROME_BIN", "webkit": "WEBKIT_BIN", "firefox": "FIREFOX_BIN"}
# Only V8 has Intl.v8BreakIterator and only Gecko has mozInnerScreenX. A user agent can be set to anything.
ENGINE = """() => typeof Intl.v8BreakIterator === 'function' ? 'chromium' : 'mozInnerScreenX' in window ? 'firefox'
    : navigator.vendor.startsWith('Apple') && !window.chrome ? 'webkit' : 'unknown'"""

# WebKit 27.2 on Linux hands over the frame before the one just drawn, so the last frame of anything that comes to rest
# is never shown. Safari on iOS 27.2 hands over the right one. A kept drawing buffer is always copied as it is now.
# See "Pictures from WebKit on Linux are one frame old" in docs/contributing/flutter-client.md.
NEWEST = """if (window.OffscreenCanvas) {
    const open = OffscreenCanvas.prototype.getContext;
    OffscreenCanvas.prototype.getContext = function (kind, options) {
        return open.call(this, kind, kind.startsWith('webgl') ? {...options, preserveDrawingBuffer: true} : options);
    };
}"""


def _newest(open_one):
    def opened(**options):
        made = open_one(**options)
        getattr(made, "context", made).add_init_script(NEWEST)
        return made
    return opened


def _async_newest(open_one):
    async def opened(**options):
        made = await open_one(**options)
        await getattr(made, "context", made).add_init_script(NEWEST)
        return made
    return opened


def _watched(open_one, watch):
    def opened(**options):
        made = open_one(**options)
        watch.on(getattr(made, "context", made))
        return made
    return opened


def _async_watched(open_one, watch):
    async def opened(**options):
        made = await open_one(**options)
        watch.on(getattr(made, "context", made))
        return made
    return opened


def _ends(close, watch):
    def closed(**options):
        close(**options)
        watch.check()
    return closed


def _async_ends(close, watch):
    async def closed(**options):
        await close(**options)
        watch.check()
    return closed


def _watch_models(browser, watched, ends):
    watch = Watch()
    for name in ("new_context", "new_page"):
        setattr(browser, name, watched(getattr(browser, name), watch))
    browser.close = ends(browser.close, watch)


def _show_newest(browser, asked, prepared):
    if asked == "webkit":
        for name in ("new_context", "new_page"):
            setattr(browser, name, prepared(getattr(browser, name)))


def _options(name, options):
    program = os.environ.get(PROGRAMS[name])
    # On a full computer a browser took more than 90 s to start. Only one that never comes is a fault.
    return {"timeout": 600_000, **options, "executable_path": options.get("executable_path") or program or None,
            "env": silenced(options.get("env"))}


def _confirm(name, answered, version):
    if answered != name:
        raise RuntimeError(f"Asked for {name}, but {answered} {version} answered. Set {PROGRAMS[name]} to {name}.")
    print(f"browser: {answered} {version}", file=sys.stderr, flush=True)


class _Engine:
    # Only before the first browser: a check's own browsers may fill the card.
    has_room = False

    def __init__(self, engine, asked):
        self._engine, self._asked = engine, asked

    def _find_room(self):
        if self._asked != "firefox" and not _Engine.has_room:
            wait_for_room()
            _Engine.has_room = True

    def __getattr__(self, name):
        return getattr(self._engine, name)

    @property
    def name(self):
        return self._asked


class _SyncEngine(_Engine):
    def launch(self, **options):
        self._find_room()
        browser = self._engine.launch(**_options(self._asked, options))
        try:
            page = browser.new_page()
            answered = page.evaluate(ENGINE)
            page.close()
            _confirm(self._asked, answered, browser.version)
        except BaseException:
            browser.close()
            raise
        _show_newest(browser, self._asked, _newest)
        _watch_models(browser, _watched, _ends)
        return browser


class _AsyncEngine(_Engine):
    async def launch(self, **options):
        self._find_room()
        browser = await self._engine.launch(**_options(self._asked, options))
        try:
            page = await browser.new_page()
            answered = await page.evaluate(ENGINE)
            await page.close()
            _confirm(self._asked, answered, browser.version)
        except BaseException:
            await browser.close()
            raise
        _show_newest(browser, self._asked, _async_newest)
        _watch_models(browser, _async_watched, _async_ends)
        return browser


class _Browsers:
    def __init__(self, play, engine):
        self._play = play
        for name in PROGRAMS:
            setattr(self, name, engine(getattr(play, name), name))

    def __getattr__(self, name):
        return getattr(self._play, name)


class sync_playwright:
    def __enter__(self):
        self._manager = _sync_playwright()
        return _Browsers(self._manager.__enter__(), _SyncEngine)

    def __exit__(self, *problem):
        handled = self._manager.__exit__(*problem)
        if problem[0] is None:
            nothing_unasked()
        return handled


class async_playwright:
    async def __aenter__(self):
        self._manager = _async_playwright()
        return _Browsers(await self._manager.__aenter__(), _AsyncEngine)

    async def __aexit__(self, *problem):
        handled = await self._manager.__aexit__(*problem)
        if problem[0] is None:
            nothing_unasked()
        return handled
