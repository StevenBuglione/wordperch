"""Check production Home, Library, Search, book details, Notebook, Page or Focus controls on synthetic data in the web reader.

The TV app has its own display credentials and is exercised by flutter_native.
Use an empty local directory for screenshots. Never pass a household origin.
"""
import argparse
import os
import re
from pathlib import Path
from urllib.parse import quote
import shutil

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, older_notes, reading_modes, reading_server

SIZES = {
    "phone": (402, 874), "small": (360, 800), "landscape": (874, 402),
    "pad": (834, 1194), "tablet": (1194, 834), "android": (800, 1280),
    "slate": (1280, 800), "mini": (1024, 600), "large": (1366, 1024),
    "web": (1440, 900), "compact": (600, 760),
}


def inspect_controls(page, folder, preset, width, height, phone):
    # This check turns on the accessibility tree, as a screen reader does. An upright phone then keeps its controls.
    kept = phone and width < height
    # A phone on its side keeps only Display while its controls are hidden.
    resting = "Display" if phone and not kept else "Contents"
    expect(button(page, resting)).to_be_in_viewport(timeout=15000)
    if kept:
        expect(button(page, "More")).to_be_in_viewport()
    else:
        expect(button(page, "More")).to_have_count(0)
    page.screenshot(path=folder / f"{preset}.png")
    pointer = page.touchscreen.tap if phone else page.mouse.click
    pointer(width / 2, height * .4)
    expect(button(page, "More")).to_be_in_viewport()
    if phone:
        expect(button(page, "X-Ray")).to_have_count(0)
    else:
        expect(button(page, "X-Ray")).to_be_in_viewport()
    expect(page.get_by_role("button", name="Focus", exact=True)).to_have_count(0)
    reading_modes(page)
    positions = []
    for name in ("Focus", "Listen", "Page"):
        control = page.get_by_role("button", name=name, exact=True)
        expect(control).to_be_in_viewport()
        box = control.bounding_box()
        assert box["y"] + box["height"] / 2 > height * .48, (preset, box)
        positions.append(box["x"] + box["width"] / 2)
    assert positions[0] < positions[1] < positions[2], positions
    assert abs(positions[1] - width / 2) < 4, positions
    for label in ("Contents", "Ask"):
        action = button(page, label)
        expect(action).to_be_in_viewport()
        assert action.bounding_box()["y"] > height / 2, label
    page.wait_for_timeout(350)
    page.screenshot(path=folder / f"{preset}-controls.png")
    button(page, "Page").click()
    expect(button(page, "Focus")).to_have_count(0)
    if not kept:
        expect(button(page, "More")).to_have_count(0)
    expect(button(page, resting)).to_be_in_viewport()


def inspect_focus(page, folder, preset, width, height, phone, *, enter, play):
    pointer = page.touchscreen.tap if phone else page.mouse.click

    def tap(control):
        box = control.bounding_box()
        pointer(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)

    if enter:
        expect(button(page, "Contents")).to_be_in_viewport(timeout=15000)
        page.wait_for_timeout(650)
        pointer(width / 2, height * .4)
        reading_modes(page)
        mode = page.get_by_role("button", name="Focus", exact=True)
        expect(mode).to_be_in_viewport()
        page.wait_for_timeout(350)
        tap(mode)
    expect(button(page, "Play")).to_be_in_viewport()
    page.wait_for_timeout(650)
    box = button(page, "Play").bounding_box()
    assert abs(box["x"] + box["width"] / 2 - width / 2) < 3, (preset, box)
    for name in ("More", "Back a sentence", "Ahead a sentence", "Contents"):
        expect(button(page, name)).to_be_in_viewport()
    for name in ("Playback speed", "Reading position"):
        expect(page.get_by_role("slider", name=name)).to_be_in_viewport()
    page.screenshot(path=folder / f"{preset}.png")
    if play:
        tap(button(page, "Play"))
        expect(button(page, "More")).to_have_count(0)
        page.wait_for_timeout(220)
        page.screenshot(path=folder / f"{preset}-playing.png")
        pointer(width / 2, height * .4)
        expect(button(page, "Play")).to_be_in_viewport()


def inspect(browser, folder, *, phone, details, library, reader, search, notebook, focus):
    errors = []
    with reading_server() as (wp, book):
        _, session = wp.sign_in()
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
                accessible(page)
                if notebook and phone:
                    older_notes(page)
            if notebook:
                expect(button(page, "New note")).to_be_in_viewport(timeout=15000)
                expect(button(page, "Chapter 1 The Lantern")).to_be_in_viewport()
                expect(button(page, "Edit note")).to_have_count(0)
                if not phone and width >= 845 and height >= 525:
                    # There is room for an open note beside the list.
                    click(page, "Chapter 1 The Lantern")
                    expect(button(page, "Edit note")).to_be_in_viewport()
                    expect(button(page, "Chapter 1 The Lantern")).to_be_in_viewport()
                page.wait_for_timeout(600)
                assert not errors, errors
                page.screenshot(path=folder / f"{preset}.png")
                if button(page, "Edit note").count():
                    click(page, "Recent Notes")
                print(preset, "notebook passed", flush=True)
                continue
            if search:
                expect(button(page, "The Lantern")).to_be_in_viewport(timeout=15000)
                top = page.get_by_role("button", name=re.compile(", best match$")).first if phone and width < height else page.get_by_role("heading", name="Top result", exact=True)
                expect(top).to_be_attached()
                page.wait_for_timeout(550)
                assert not errors, errors
                page.screenshot(path=folder / f"{preset}.png")
                print(preset, "search passed", flush=True)
                continue
            if focus:
                inspect_focus(page, folder, preset, width, height, phone,
                              enter=preset == sizes[0][0], play=preset == sizes[-1][0])
                assert not errors, errors
                print(preset, "Focus passed", flush=True)
                continue
            if reader:
                expect(button(page, "Contents")).to_be_visible(timeout=15000)
                page.wait_for_timeout(850)
                inspect_controls(page, folder, preset, width, height, phone)
                assert not errors, errors
                print(preset, "reader and controls passed", flush=True)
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
                expect(page.get_by_role("button", name="Details", exact=True)).to_be_attached()
            elif not phone or width > height:
                expect(button(page, "1 card due")).to_be_attached()
            assert not errors, errors
            page.screenshot(path=folder / f"{preset}.png")
            print(preset, "passed", flush=True)
        context.close()


def run(folder, details=False, library=False, reader=False, search=False, notebook=False, focus=False):
    folder.mkdir(parents=True, exist_ok=False)
    with sync_playwright() as pw:
        with pw.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
        ) as browser:
            for phone in (True, False):
                inspect(browser, folder, phone=phone, details=details,
                        library=library, reader=reader, search=search, notebook=notebook, focus=focus)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", required=True, type=Path)
    surface = parser.add_mutually_exclusive_group()
    surface.add_argument("--library", action="store_true", help="Check library filters and grid")
    surface.add_argument("--details", action="store_true", help="Check an unstarted book's details")
    surface.add_argument("--reader", action="store_true", help="Check quiet reading and the revealed controls")
    surface.add_argument("--search", action="store_true", help="Check ranked book results on a direct search link")
    surface.add_argument("--notebook", action="store_true", help="Check the Notebook list and split note preview")
    surface.add_argument("--focus", action="store_true", help="Check Focus playback, controls and rotation")
    args = parser.parse_args()
    run(args.screens, args.details, args.library, args.reader, args.search, args.notebook, args.focus)
