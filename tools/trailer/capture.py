"""Record real Flutter interactions against a local Studio build with synthetic data."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import shutil
import threading

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
STUDIO = ROOT / "apps/flutter/build/review"
OUT = ROOT / "target/trailer"
SHOTS = [
    ("web", "home", 1440, 900),
    ("tablet", "reader", 1194, 834),
    ("phone", "focus", 402, 874),
    ("phone", "listen", 402, 874),
    ("tv", "home", 1920, 1080),
    ("phone", "selection", 402, 874),
    ("phone", "notes", 402, 874),
]


def interact(page, scene, display):
    if display == "tv":
        page.keyboard.press("ArrowRight")
        page.wait_for_timeout(950)
        page.keyboard.press("Enter")
        page.wait_for_timeout(1500)
        page.keyboard.press("Enter")
    elif display == "web":
        page.mouse.click(780, 441)
        page.wait_for_timeout(1800)
        page.keyboard.press("ArrowRight")
    elif scene == "reader":
        page.keyboard.press("ArrowRight")
        page.wait_for_timeout(1600)
        page.mouse.click(605, 400)
    elif scene == "listen":
        page.mouse.click(201, 745)
        page.wait_for_timeout(2400)
        page.mouse.click(320, 742)
    else:
        page.mouse.click(200, 420)


def record(browser, origin, display, scene, width, height):
    size = dict(width=width, height=height)
    context = browser.new_context(viewport=size, record_video_dir=OUT, record_video_size=size)
    page = context.new_page()
    page.goto(f"{origin}/flutter/index.html?display={display}&scene={scene}")
    page.wait_for_selector("flt-glass-pane", state="attached")
    page.wait_for_timeout(4000)
    page.screenshot(path=OUT / f"{display}-{scene}.png")
    if scene in ("selection", "notes"):
        video = page.video
        context.close()
        video.delete()
        return
    start = page.evaluate("performance.now()")
    page.wait_for_timeout(1400)
    interact(page, scene, display)
    page.wait_for_timeout(max(0, 6650 - (page.evaluate("performance.now()") - start)))
    video = page.video
    context.close()
    video.save_as(OUT / f"{display}-{scene}.webm")
    video.delete()


if __name__ == "__main__":
    if not (STUDIO / "flutter/index.html").exists():
        raise SystemExit("Run tools/dev/flutter-review build first")
    OUT.mkdir(parents=True, exist_ok=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=STUDIO)) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(executable_path=shutil.which("chromium"),
                                                 args=["--enable-unsafe-swiftshader"])
            for shot in SHOTS:
                record(browser, f"http://127.0.0.1:{server.server_port}", *shot)
            browser.close()
        server.shutdown()
