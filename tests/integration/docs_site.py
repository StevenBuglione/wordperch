"""Check generated pages at phone, tablet and desktop widths, with or without a trailer."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import shutil
import re
from html import unescape
from urllib.parse import unquote
import threading
from playwright.sync_api import sync_playwright


def check_links(folder):
    pages = {file.name: file.read_text() for file in folder.glob("*.html")}
    assert len([key for key in pages if key.startswith("ref-")]) >= 120
    for file, content in pages.items():
        for raw in re.findall(r'(?:href|src)="(.*?)"', content):
            if "://" in raw or raw.startswith("mailto:"):
                continue
            name, _, anchor = unescape(raw).partition("#")
            name = name or file
            assert (folder / name).is_file(), (file, name)
            if anchor and name in pages:
                assert f'id="{unquote(anchor)}"' in pages[name], (file, name, anchor)


def verify(page, origin, folder):
    for file in folder.glob("*.html"):
        if file.name.startswith("ref-") and not file.name.endswith(("intelligence--support.html", "plugin-kit.html")):
            continue
        assert page.goto(f"{origin}/{file.name}").status == 200
        page.evaluate("document.fonts.ready")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), file
        if file.name.startswith("ref-"):
            continue
        if file.name == "reference.html":
            page.locator("#lookup").fill("Kavita")
            page.wait_for_selector("#matches a")
            page.locator("#matches a").first.click()
            assert page.url.split("/")[-1].startswith("ref-")
            continue
        if file.name == "plugins.html":
            page.locator("#wordperch-kavita summary").click()
            assert page.locator("#wordperch-kavita p").is_visible()
        if file.name == "index.html":
            for mode in ("Page", "Focus", "Listen"):
                page.get_by_role("button", name=mode, exact=True).click()
                assert page.locator("#preview").get_attribute("src") == mode.lower() + ".png"
                page.locator("#preview").evaluate("image => image.decode()")
            if page.locator("#watch").count():
                page.locator("#watch").click()
                page.wait_for_function('document.querySelector("video").currentTime > 0', timeout=10000)
                page.keyboard.press("Escape")
                assert not page.locator("dialog").is_visible()
        else:
            page.locator("#filter").fill("backup")
            assert page.locator("aside nav a:visible").count() == 1


if __name__ == "__main__":
    site = ROOT / "target/site"
    assert (site / "index.html").exists(), "Run python3 docs/site/build.py first"
    check_links(site)
    handler = partial(SimpleHTTPRequestHandler, directory=site)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server, sync_playwright() as playwright:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        browser = playwright.chromium.launch(executable_path=shutil.which("chromium"))
        for width, height in [(1440, 900), (390, 844), (820, 1100), (320, 710)]:
            view = browser.new_page(viewport=dict(width=width, height=height))
            verify(view, f"http://127.0.0.1:{server.server_port}", site)
            view.close()
        browser.close()
        server.shutdown()
