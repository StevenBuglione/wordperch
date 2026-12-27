"""Verify the existing install identity and launch assets on the disposable reader."""
import json
import os
from pathlib import Path
from urllib.parse import urljoin

from browser import PROGRAMS, sync_playwright
from flutter_reader import accessible, button, signed_out, reading_server
from wording import WORDS

SOURCE = Path(__file__).resolve().parents[2] / "design/brand/web"
ICONS = {
    "brand/app-192.png": 192, "brand/app-512.png": 512, "brand/maskable-512.png": 512,
    "brand/apple-touch-icon.png": 180, "brand/tab-16.png": 16, "brand/tab-32.png": 32,
}


def verify(engine, base, *, setup=False):
    with engine.launch() as browser:
        page = browser.new_page(viewport={"width": 402, "height": 874})
        page.goto(base + ("#/setup" if setup else "#/notebook"))
        accessible(page)
        if setup:
            page.get_by_role("heading", name=WORDS.setupClaimTitle, exact=True).wait_for(timeout=20000)
        else:
            signed_out(page)
        href = page.locator("link[rel=manifest]").evaluate("node => node.href")
        assert href == base + "manifest.webmanifest"
        data = page.request.get(href)
        assert data.ok and data.body() == (SOURCE / "manifest.webmanifest").read_bytes()
        manifest = json.loads(data.body())
        for name in ("scope", "start_url", "id"):
            assert urljoin(href, manifest[name]) == base, name
        assert manifest["display"] == "standalone" and manifest["name"] == manifest["short_name"] == "WordPerch"
        assert {item["src"]: item["purpose"] for item in manifest["icons"]} == {
            "brand/app-192.png": "any", "brand/app-512.png": "any", "brand/maskable-512.png": "maskable"}
        assert page.locator("link[rel=apple-touch-icon]").get_attribute("href") == "brand/apple-touch-icon.png"
        assert set(page.locator("link[rel=icon]").evaluate_all("links => links.map(e=>e.href)")) == {
            base + "brand/tab-16.png", base + "brand/tab-32.png"}
        page.wait_for_function("navigator.serviceWorker.controller != null", timeout=25000)
        for name, size in ICONS.items():
            response = page.request.get(base + name)
            assert response.ok and response.body() == (SOURCE / name).read_bytes()
            assert response.headers["content-type"].split(";")[0] == "image/png"
            assert page.evaluate("""async src => {
                const image = new Image(); image.src = src; await image.decode();
                return [image.naturalWidth, image.naturalHeight];
            }""", name) == [size, size]
        # Use normal install requests. Firefox rejects explicit no-store fetches
        # in offline mode before they reach the controlling service worker.
        page.context.set_offline(True)
        page.reload(wait_until="domcontentloaded")
        page.wait_for_function("navigator.serviceWorker.controller != null")
        assert page.evaluate("""async names => {
            const release = document.querySelector('meta[name="wordperch-shell"]').content;
            const cache = await caches.open('wordperch-flutter-shell-' + release);
            for (const name of names) {
              const cached = await cache.match(new URL(name, location.href));
              const served = await fetch(name);
              if (!cached?.ok || !served.ok) return false;
              const a = new Uint8Array(await cached.arrayBuffer());
              const b = new Uint8Array(await served.arrayBuffer());
              if (!a.length || a.length !== b.length || a.some((v,i)=>v!==b[i])) return false;
            }
            return true;
        }""", ["manifest.webmanifest", *ICONS])
        print(engine.name, "install identity, six decoded icons and offline launch assets passed", flush=True)


if __name__ == "__main__":
    with reading_server() as (wp, _), sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit, pw.firefox):
            if engine is pw.firefox and not Path(os.environ.get(PROGRAMS["firefox"]) or engine.executable_path).exists():
                print("firefox isn't installed, so it wasn't checked")
                continue
            verify(engine, wp.origin + "/reader/")
