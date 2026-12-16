"""Check AppFlowy multiline editing on the synthetic release Playground only."""
import json
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

REVIEW = Path(__file__).resolve().parents[2] / "apps/flutter/build/review"
BASE = "https://editor.test/"
# The first paragraph on the blank reference page, in preset CSS pixels.
# Do not activate semantics to locate it. Doing so can select an alternate
# accessible editor instead of testing the normal keyboard input path.
ROW = dict(phone=232, small=206, landscape=178, pad=342, tablet=342,
           android=336, slate=336, mini=334, large=342, web=310, compact=245)

FIXTURE = r"""
window.addEventListener('flutter-first-frame', () => { window.painted = true; });
const text = 'First line\nSecond line';
Object.defineProperty(navigator, 'clipboard', {value: {
    readText: async () => text,
    read: async () => [new ClipboardItem({'text/plain':new Blob([text], {type:'text/plain'})})]
}});
"""


def verify(browser, catalog, display):
    frame = catalog["frames"][display]["blank"]
    assert frame == ("phone" if display == "tv" else display)
    _, width, height = catalog["displays"][frame]
    page = browser.new_page(viewport={"width": int(width), "height": int(height)}, service_workers="block")
    page.set_default_timeout(12000)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)[:128]))

    def files(route):
        url = route.request.url
        # WebKit routes the local text blob used by the clipboard adapter.
        if url.startswith("blob:" + BASE):
            return route.continue_()
        root = (REVIEW / "flutter").resolve()
        asset = (root / urlsplit(url).path.lstrip("/")).resolve()
        if not url.startswith(BASE) or not asset.is_relative_to(root) or not asset.is_file():
            errors.append("Unexpected resource request")
            return route.abort()
        route.fulfill(path=asset, content_type="application/wasm" if asset.suffix == ".wasm" else None)

    def value(expected):
        page.wait_for_function("""text => document.activeElement.tagName === 'TEXTAREA'
            && document.activeElement.value.trimStart() === text""", arg=expected, timeout=2500)
        # Wait for Flutter to attach the editing client after changing paragraphs.
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done())))")

    try:
        page.route("**/*", files)
        page.add_init_script(FIXTURE)
        page.goto(f"{BASE}index.html?display={display}&scene=blank&still=1")
        page.wait_for_function("window.painted === true")
        page.wait_for_timeout(300)
        page.mouse.click(width / 2, ROW[frame])
        value("")
        # Let the editor finish handling the initial tap before typing.
        page.wait_for_timeout(300)
        page.keyboard.type("Note. ", delay=35)
        value("Note. ")
        page.keyboard.press("Control+v")
        value("Second line")
        page.keyboard.press("ArrowUp")
        value("Note. First line")
        page.keyboard.press("ArrowDown")
        value("Second line")
        page.keyboard.press("Control+z")
        value("Note. ")
        page.keyboard.press("Control+Shift+z")
        value("Second line")
        # Exercise Chromium's composition event path without a host IME.
        # WebKit receives the same committed text through the input client.
        page.keyboard.press("End")
        if browser.browser_type.name == "chromium":
            session = page.context.new_cdp_session(page)
            session.send("Input.imeSetComposition", {"text": "ne", "selectionStart": 2, "selectionEnd": 2})
            session.send("Input.insertText", {"text": "ñ"})
            session.detach()
        else:
            page.keyboard.insert_text("ñ")
        value("Second lineñ")
        assert not errors, errors
        print(browser.browser_type.name, display, "paste, navigation, undo, redo and input passed", flush=True)
    finally:
        page.close()


if __name__ == "__main__":
    catalog = json.loads((REVIEW / "manifest.json").read_text())
    assert set(catalog["displays"]) == {*ROW, "tv"}
    with sync_playwright() as playwright:
        for engine in (playwright.chromium, playwright.webkit):
            with engine.launch() as browser:
                for display in catalog["displays"]:
                    verify(browser, catalog, display)
