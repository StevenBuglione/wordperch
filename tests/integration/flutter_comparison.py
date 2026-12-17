"""Exercise the synthetic comparison host. Pass a local review URL, never a reading installation."""
import argparse
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright


def inspect(page, origin, output, devices, scenes=None):
    errors = []
    marks = set()

    def provider_asset(response):
        path = urlsplit(response.url).path
        if "/mark-" in path and path.endswith(".svg"):
            if response.headers.get("content-type", "").split(";")[0] != "image/svg+xml":
                errors.append(f"Wrong provider image type for {path}")
            marks.add(path.split("/")[-1])

    page.on("response", provider_asset)
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("request", lambda r: errors.append("Unexpected network request")
            if r.url.startswith(("https:", "http:")) and not r.url.startswith(origin) else None)
    page.on("response", lambda r: errors.append(f"{r.status} {urlsplit(r.url).path}")
            if r.status >= 400 else None)
    page.goto(origin + "#display=phone&view=compare&still=1")
    expect(page.locator("#device option")).to_have_count(12)
    expect(page.locator("#status")).to_be_hidden(timeout=18000)
    # Queue a genuine scene report just before changing displays. It belongs
    # to the old app and must not acknowledge or redirect the TV launch.
    page.evaluate("""() => {
        const display = document.querySelector('#device');
        document.querySelector('iframe').contentWindow.wpReport('details');
        display.value = 'tv';
        display.dispatchEvent(new Event('change'));
    }""")
    expect(page.locator("#status")).to_be_hidden(timeout=18000)
    expect(page.locator("#scene")).to_have_value("home")
    expect(page.locator("#device")).to_have_value("tv")
    expect(page.frame_locator("iframe").locator("flt-glass-pane")).to_be_attached()
    assert not errors, errors
    model = page.evaluate("model")
    assert len(model["displays"]) == 12 and set(model["scenes"]) >= {
        "home", "details", "reader", "playing", "ask", "answer", "notes", "blank",
        "libraryPage", "author", "series", "find", "timer", "audio", "podcast", "mix",
    }
    count = 0
    for display in devices or model["displays"]:
        page.select_option("#device", display)
        expect(page.locator("#status")).to_be_hidden(timeout=18000)
        for scene in scenes or model["scenes"]:
            page.select_option("#scene", scene)
            page.locator("#reference").evaluate("img => img.decode()")
            page.wait_for_timeout(480)
            assert page.locator("#scene").input_value() == scene, (display, scene, page.locator("#scene").input_value())
            assert page.locator("#reference").get_attribute("src").endswith(
                f"/{display}-{model['scenes'][scene][1]}.png"
            ), (display, scene)
            _, w, h = model["displays"][model["frames"][display][scene]]
            assert page.locator("iframe").get_attribute("width") == str(int(w))
            assert page.locator("iframe").get_attribute("height") == str(int(h))
            panes = [page.locator(p).bounding_box() for p in ("#reference", "iframe")]
            for box in panes:
                assert box and abs(box["width"] / box["height"] - w / h) < 0.01
                assert box["x"] >= 0 and box["x"] + box["width"] <= page.viewport_size["width"] + 1
            assert abs(panes[0]["width"] - panes[1]["width"]) < 1
            assert page.frames[1].locator("flt-glass-pane").count()
            if output:
                page.locator("main").screenshot(path=output / f"{display}-{scene}.png")
            assert not errors, (display, scene, errors)
            count += 1
        print(display, count, flush=True)
    if not scenes or "accounts" in scenes:
        assert marks == {f"mark-{mark}.svg" for mark in ("openai", "claude", "antigravity", "openrouter")}, marks
    page.set_viewport_size({"width": 390, "height": 844})
    page.select_option("#device", "phone")
    expect(page.locator("#status")).to_be_hidden(timeout=18000)
    page.click("button[data-view=flutter]")
    page.select_option("#scene", "home")
    page.wait_for_timeout(550)
    box = page.locator("iframe").bounding_box()
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] * 0.32)
    expect(page.locator("#scene")).to_have_value("details", timeout=9500)
    page.click("#play")
    expect(page.locator("#scene")).to_have_value("reader", timeout=9500)
    page.click("#play")
    page.click("button[data-view=kotlin]")
    assert page.locator("iframe").is_hidden()
    page.click("button[data-view=compare]")
    assert page.locator("iframe").is_visible()
    assert not errors, errors
    print(f"{count} comparisons and mobile controls passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("url")
    parser.add_argument("--engine", choices=["chromium", "webkit"], default="chromium")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--devices", nargs="+")
    parser.add_argument("--scenes", nargs="+", help="Check only these scenes in order, plus the mobile walkthrough")
    args = parser.parse_args()
    with sync_playwright() as p:
        browser = getattr(p, args.engine).launch(headless=True, args=["--enable-unsafe-swiftshader"]
                                                if args.engine == "chromium" else [])
        inspect(browser.new_page(viewport={"width": 1640, "height": 1000}),
                args.url.rstrip("/") + "/", args.output, args.devices, args.scenes)
        browser.close()
