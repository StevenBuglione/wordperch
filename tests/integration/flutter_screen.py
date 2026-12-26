"""Watch the browser's own screen wake lock while a book opens, hides, returns and closes."""
from browser import sync_playwright
from flutter_reader import click, open_reader, reading_server
from wording import WORDS

WATCH = """(() => {
    window.screenLocks = [];
    const lock = navigator.wakeLock;
    if (!lock) return;
    const request = lock.request.bind(lock);
    lock.request = async kind => {
        const held = await request(kind);
        window.screenLocks.push(held);
        return held;
    };
})()"""
WITHOUT = "Object.defineProperty(Navigator.prototype, 'wakeLock', {get: undefined}); delete Navigator.prototype.wakeLock"
HELD = "() => window.screenLocks.filter(lock => !lock.released).length"
SHOW = """state => {
    Object.defineProperty(document, 'visibilityState', {configurable: true, get: () => state});
    document.dispatchEvent(new Event('visibilitychange'));
}"""


class Watched:
    def __init__(self, browser, script):
        self.browser, self.script = browser, script

    def new_context(self, **options):
        context = self.browser.new_context(**options)
        context.grant_permissions(["screen-wake-lock"])
        context.add_init_script(self.script)
        return context


def held(page, count):
    page.wait_for_function(f"() => ({HELD})() === {count}")


def verify(engine):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(Watched(browser, WATCH), wp.origin, 402, 874, errors)
        held(page, 1)
        page.evaluate(SHOW, "hidden")
        held(page, 0)
        page.evaluate(SHOW, "visible")
        held(page, 1)
        click(page, WORDS.clientCloseBook)
        held(page, 0)
        page.mouse.click(200, 300)
        page.wait_for_timeout(500)
        held(page, 0)
        plain = open_reader(Watched(browser, WITHOUT), wp.origin, 402, 874, errors)
        assert plain.evaluate("() => !('wakeLock' in navigator)")
        assert not errors, errors
        print(engine.name, "holds one screen lock on the page, none hidden or after Back, and reads without the feature", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium)
