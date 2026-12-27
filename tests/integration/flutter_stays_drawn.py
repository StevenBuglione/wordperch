"""Check that the reader stays on screen on a phone, in Chromium and WebKit.

    CHROME_BIN=... WEBKIT_BIN=... python3 tests/integration/flutter_stays_drawn.py [apps/flutter/build/reader]

What the reader prepares while it is idle must never cost the page. Only the pixels tell: a page can turn into one flat
colour with no error and no lost graphics context. The reader starts as it does for anyone, and nothing here touches it
for the first 15 seconds. Then Library, a book's page, its menu six times, a page of the book and a turned page have to
be drawn too.
"""
from base64 import b64encode
from pathlib import Path
import re
import sys

from browser import sync_playwright
from flutter_reader import accessible, button, note_errors, reading_server
from wording import WORDS

PHONE = dict(width=402, height=874)
WATCHED = 15
MENUS = 6
ARGUMENTS = {"chromium": ["--disable-background-networking", "--enable-unsafe-swiftshader"], "webkit": []}
FLAT = 40
# The glass alone reaches 45 where a row's words belong. With its words the row reaches 173.
LETTERED = 100
SPREAD = """async ([png, box]) => {
    const image = await createImageBitmap(await (await fetch('data:image/png;base64,' + png)).blob());
    const canvas = new OffscreenCanvas(image.width, image.height), ink = canvas.getContext('2d');
    ink.drawImage(image, 0, 0);
    const {data} = ink.getImageData(...box);
    let low = 255, high = 0;
    for (let i = 0; i < data.length; i += 4) {
        const grey = .2126 * data[i] + .7152 * data[i + 1] + .0722 * data[i + 2];
        low = Math.min(low, grey);
        high = Math.max(high, grey);
    }
    return Math.round(high - low);
}"""


class Watched:
    """Reads the screen from a second page, so that nothing runs inside the reader."""

    def __init__(self, page, side, name):
        self.page, self.side, self.name, self.failed = page, side, name, []

    def spread(self, box=None):
        png = b64encode(self.page.screenshot(scale="css")).decode("ascii")
        area = [round(box[k]) for k in ("x", "y", "width", "height")] if box else [0, 0, *PHONE.values()]
        return self.side.evaluate(SPREAD, [png, area])

    def drawn(self, what, box=None, least=FLAT):
        spread = self.spread(box)
        print(f"{self.name}: {what}: contrast {spread}", flush=True)
        if spread < least:
            self.failed.append(f"{what}: contrast {spread} in {self.name}, at least {least} expected")


def verify(engine, root):
    errors = []
    with reading_server(web_root=root) as (wp, _), engine.launch(args=ARGUMENTS[engine.name]) as browser:
        _, cookie = wp.sign_in()
        name, value = cookie.split("=", 1)
        context = browser.new_context(viewport=PHONE, device_scale_factor=2)
        context.set_default_timeout(9000)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        kept = {"welcomed": "1", "reader.layout": "pages", "reader.turn": "curl"}
        stores = "".join(f"localStorage.setItem('wordperch.{k}', '{v}');" for k, v in kept.items())
        context.add_init_script("if (location.protocol.startsWith('http')) {" + stores + "}")
        side = browser.new_page()
        note_errors(context, wp.origin, errors)
        page = context.new_page()
        seen = Watched(page, side, engine.name)
        page.goto(wp.origin + "/reader/")
        for _ in range(40):
            page.wait_for_timeout(500)
            if seen.spread() >= FLAT:
                break
        every = []
        for _ in range(WATCHED):
            page.wait_for_timeout(1000)
            every.append(seen.spread())
        print(f"{engine.name}: Home, each second: {every}", flush=True)
        flat = sum(spread < FLAT for spread in every)
        if flat:
            seen.failed.append(f"Home was one flat colour for {flat} of its first {WATCHED} seconds in {engine.name}")

        accessible(page)
        button(page, WORDS.libraryLibrary).click()
        page.wait_for_timeout(1500)
        seen.drawn("Library")
        button(page, "The Lantern").click()
        page.wait_for_timeout(1500)
        seen.drawn("The book's page")
        for opening in range(1, MENUS + 1):
            button(page, WORDS.clientBookActions).click()
            page.wait_for_timeout(1300)
            row = page.get_by_role("button", name=WORDS.libraryMenuMarkFinished, exact=True).first
            seen.drawn(f"The menu's words, opening {opening}", row.bounding_box(), LETTERED)
            page.keyboard.press("Escape")
            page.wait_for_timeout(800)
        button(page, WORDS.libraryStart).or_(page.get_by_role("button", name=re.compile("^(Resume|Start reading)"))).first.click()
        page.wait_for_timeout(2500)
        seen.drawn("A page of the book")
        before = page.screenshot(scale="css")
        page.keyboard.press("PageDown")
        page.wait_for_timeout(180)
        seen.drawn("The page while it turns")
        page.wait_for_timeout(1500)
        seen.drawn("The next page")
        if page.screenshot(scale="css") == before:
            seen.failed.append(f"The page didn't turn in {engine.name}")
        if errors or seen.failed:
            raise SystemExit("\n".join(["flutter_stays_drawn:", *seen.failed, *map(str, errors)]))


if __name__ == "__main__":
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "apps/flutter/build/reader").absolute()
    with sync_playwright() as pw:
        broken = []
        for engine in (pw.chromium, pw.webkit):
            try:
                verify(engine, root)
            except SystemExit as failure:
                broken.append(str(failure))
        if broken:
            sys.exit("\n".join(broken))
        print("The reader stays on screen in both browsers", flush=True)
