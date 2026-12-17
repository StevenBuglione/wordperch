"""Compare production Home, Library, Search, book details, Notebook, Page or Focus controls on synthetic data using both browser distributions.

The TV app has its own display credentials and is exercised by flutter_native.
Use an empty local directory for screenshots. Never pass a household origin.
"""
import argparse
import os
from pathlib import Path
from urllib.parse import quote
import shutil

from playwright.sync_api import expect, sync_playwright

from flutter_shipping import shipping_web
from flutter_reader import accessible, button, reading_server

SIZES = {
    "phone": (402, 874), "small": (360, 800), "landscape": (874, 402),
    "pad": (834, 1194), "tablet": (1194, 834), "android": (800, 1280),
    "slate": (1280, 800), "mini": (1024, 600), "large": (1366, 1024),
    "web": (1440, 900), "compact": (600, 760),
}


def inspect_controls(page, folder, engine, preset, width, height, phone):
    expect(button(page, "Display")).to_be_in_viewport(timeout=15000)
    expect(button(page, "More")).to_have_count(0)
    page.screenshot(path=folder / f"{engine}-{preset}.png")
    pointer = page.touchscreen.tap if phone else page.mouse.click
    pointer(width / 2, height * .4)
    expect(button(page, "More")).to_be_in_viewport()
    mode = "tab" if engine == "kotlin" else "button"
    positions = []
    for name in ("Focus", "Listen", "Page"):
        control = page.get_by_role(mode, name=name, exact=True)
        expect(control).to_be_in_viewport()
        box = control.bounding_box()
        assert box["y"] + box["height"] < 90, (preset, box)
        positions.append(box["x"] + box["width"] / 2)
    assert positions[0] < positions[1] < positions[2], positions
    assert abs(positions[1] - width / 2) < 4, positions
    for label in ("Contents", "Ask"):
        action = button(page, label)
        expect(action).to_be_in_viewport()
        assert action.bounding_box()["y"] > height / 2, label
    page.wait_for_timeout(350)
    page.screenshot(path=folder / f"{engine}-{preset}-controls.png")
    pointer(width / 2, height * .4)
    expect(button(page, "More")).to_have_count(0)
    expect(button(page, "Display")).to_be_in_viewport()


def inspect_focus(page, folder, engine, preset, width, height, phone, *, enter, play):
    pointer = page.touchscreen.tap if phone else page.mouse.click

    def tap(control):
        box = control.bounding_box()
        pointer(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)

    if enter:
        expect(button(page, "Display")).to_be_in_viewport(timeout=15000)
        page.wait_for_timeout(650)
        pointer(width / 2, height * .4)
        mode = page.get_by_role("tab" if engine == "kotlin" else "button", name="Focus", exact=True)
        expect(mode).to_be_in_viewport()
        page.wait_for_timeout(350)
        tap(mode)
    expect(button(page, "Play")).to_be_in_viewport()
    page.wait_for_timeout(650)
    box = button(page, "Play").bounding_box()
    assert abs(box["x"] + box["width"] / 2 - width / 2) < 3, (preset, box)
    for name in ("More", "Back a sentence", "Ahead a sentence", "Display"):
        expect(button(page, name)).to_be_in_viewport()
    for name in ("Playback speed", "Reading position"):
        expect(page.get_by_role("slider", name=name)).to_be_in_viewport()
    page.screenshot(path=folder / f"{engine}-{preset}.png")
    if play:
        tap(button(page, "Play"))
        expect(button(page, "More")).to_have_count(0)
        page.wait_for_timeout(220)
        page.screenshot(path=folder / f"{engine}-{preset}-playing.png")
        pointer(width / 2, height * .4)
        expect(button(page, "Play")).to_be_in_viewport()


def inspect(browser, flutter, folder, *, previous, phone, details, library, reader, search, notebook, focus):
    engine = "flutter" if flutter else "kotlin"
    errors = []
    with reading_server(flutter=True, web_root=None if flutter else previous) as (wp, book):
        _, session = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        name, value = session.split("=", 1)
        sizes = [(name, size) for name, size in SIZES.items()
                 if (name in {"phone", "small", "landscape"}) == phone]
        context = browser.new_context(service_workers="block", reduced_motion="reduce",
                                      has_touch=phone, screen=dict(width=402, height=874) if phone else None)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        context.route("**/*", lambda route: route.continue_() if route.request.url.startswith(wp.origin + "/")
                      else route.abort())
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.on("pageerror", lambda error: errors.append(str(error)[:100]))
        for preset, (width, height) in sizes:
            page.set_viewport_size(dict(width=width, height=height))
            if preset == sizes[0][0]:
                location = "book/" + quote(book, safe="") if details else "library" if library else ""
                if notebook:
                    location = "notebook"
                if search:
                    location = "search/Lantern"
                if reader or focus:
                    location = "reader/" + quote(book, safe="")
                page.goto(wp.origin + "/reader/#/" + location)
                if flutter:
                    accessible(page)
            if notebook:
                expect(button(page, "New note")).to_be_in_viewport(timeout=15000)
                if flutter:
                    expect(button(page, "Chapter 1 The Lantern")).to_be_in_viewport()
                else:
                    expect(page.get_by_text("Who agreed to keep the lantern lit?", exact=False).first).to_be_attached()
                expect(button(page, "Edit note")).to_have_count(int(width >= 845 and height >= 525))
                page.wait_for_timeout(600)
                assert not errors, errors
                page.screenshot(path=folder / f"{engine}-{preset}.png")
                print(engine, preset, "notebook passed", flush=True)
                continue
            if search:
                expect(button(page, "The Lantern")).to_be_in_viewport(timeout=15000)
                expect(page.get_by_text("Top result", exact=True)).to_be_attached()
                page.wait_for_timeout(550)
                assert not errors, errors
                page.screenshot(path=folder / f"{engine}-{preset}.png")
                print(engine, preset, "search passed", flush=True)
                continue
            if focus:
                inspect_focus(page, folder, engine, preset, width, height, phone,
                              enter=preset == sizes[0][0], play=preset == sizes[-1][0])
                assert not errors, errors
                print(engine, preset, "Focus passed", flush=True)
                continue
            if reader:
                expect(button(page, "Display")).to_be_visible(timeout=15000)
                page.wait_for_timeout(850)
                inspect_controls(page, folder, engine, preset, width, height, phone)
                assert not errors, errors
                print(engine, preset, "reader and controls passed", flush=True)
                continue
            short = details and width < 900
            start = button(page, "The Lantern" if library else "Start" if short else "Start reading")
            expect(start).to_be_visible(timeout=15000)
            page.wait_for_timeout(800)
            expect(start).to_be_in_viewport()
            if library:
                expect(button(page, "Search")).to_be_in_viewport()
            elif details:
                expect(button(page, "Listen")).to_be_in_viewport()
                role = "button" if flutter else "tab"
                expect(page.get_by_role(role, name="Details", exact=True)).to_be_attached()
            else:
                expect(button(page, "1 card due")).to_be_attached()
            assert not errors, errors
            page.screenshot(path=folder / f"{engine}-{preset}.png")
            print(engine, preset, "passed", flush=True)
        context.close()


def run(folder, details=False, library=False, reader=False, search=False, notebook=False, focus=False):
    folder.mkdir(parents=True, exist_ok=False)
    with shipping_web() as previous, sync_playwright() as pw:
        with pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
        ) as browser:
            for flutter in (False, True):
                for phone in (True, False):
                    inspect(browser, flutter, folder, previous=previous, phone=phone, details=details,
                            library=library, reader=reader, search=search, notebook=notebook, focus=focus)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", required=True, type=Path)
    surface = parser.add_mutually_exclusive_group()
    surface.add_argument("--library", action="store_true", help="Compare library filters and grid")
    surface.add_argument("--details", action="store_true", help="Compare the same unstarted book on both clients")
    surface.add_argument("--reader", action="store_true", help="Compare quiet reading and the revealed controls")
    surface.add_argument("--search", action="store_true", help="Compare ranked book results on a direct search link")
    surface.add_argument("--notebook", action="store_true", help="Compare the Notebook list and split note preview")
    surface.add_argument("--focus", action="store_true", help="Compare Focus playback, controls and rotation")
    args = parser.parse_args()
    run(args.screens, args.details, args.library, args.reader, args.search, args.notebook, args.focus)
