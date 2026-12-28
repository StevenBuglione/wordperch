"""Use the library, a book and a note on a tablet's screen with the keyboard, large text and less motion.

Every page is checked at both orientations: each control has a name, stands whole between the two sides and shows its
words. The keyboard opens the sections, the book and the note, and Escape goes back one step at a time."""
import argparse
from pathlib import Path
import re

from browser import PATIENCE, BrowserTimeout, expect, sync_playwright
from flutter_reader import NOTE_ROW, accessible, button, click, focus_field, older_notes, reading_server, sign_in
from wording import WORDS

LARGE = 1.5
TALL, WIDE = (834, 1194), (1194, 834)
CONTROLS = """() => {
  const roles = ['button', 'tab', 'switch', 'checkbox', 'slider', 'link', 'textbox', 'menuitem', 'menuitemradio'];
  const all = [...document.querySelectorAll('flt-semantics, flt-semantics input, flt-semantics textarea')];
  return all.filter(e => roles.includes(e.getAttribute('role')) || /INPUT|TEXTAREA/.test(e.tagName)).map(e => {
    const {left, right, top, bottom} = e.getBoundingClientRect();
    const name = e.getAttribute('aria-label') || (e.readOnly && e.value) || e.textContent || '';
    return {role: e.getAttribute('role') ?? e.tagName, name: name.trim(), left, right, top, bottom};
  });
}"""
# The control that has the focus, once two looks in a row find it there. For a moment, or for good if something went wrong,
# a browser may give the focus to the page's root, whose text is everything on the page.
REACHED = """moved => {
  const e = document.activeElement, before = window.lookedAt;
  window.lookedAt = e;
  const control = e?.matches('input, textarea, flt-semantics[role]') && !e.matches('[role=group], [role=dialog]');
  if (!control || e !== before || moved && e === window.tabbedFrom) return null;
  return {name: (e.getAttribute('aria-label') || e.textContent || '').trim()};
}"""
# What has the focus, for the message of a run that failed.
HELD = """() => {
  const e = document.activeElement, {x, y, width, height} = e.getBoundingClientRect();
  const name = (e.getAttribute('aria-label') || e.textContent || '').trim().slice(0, 40);
  return `${Math.round(performance.now())} ms ${location.hash} ${e.tagName}#${e.id} ${e.getAttribute('role')} ` +
    `"${name}" ${[x, y, width, height].map(Math.round)}`;
}"""


class Tablet:
    def __init__(self, engine, page, screens):
        self.engine, self.page, self.screens = engine, page, screens
        self.found, self.moved, self.trail = [], [], []

    def turn(self, size):
        self.page.set_viewport_size(dict(width=size[0], height=size[1]))
        self.page.wait_for_timeout(500)

    def check(self, where):
        """Look at the page at both orientations and leave it as it was held."""
        for size in (WIDE, TALL):
            self.turn(size)
            for control in self.page.evaluate(CONTROLS):
                on_screen = control["bottom"] > 0 and control["top"] < size[1] and control["right"] > control["left"]
                said = (f"{where} at {size[0]} x {size[1]}: {control['role']} {control['name'][:40]!r} "
                        f"from {control['left']:.0f} to {control['right']:.0f}")
                if on_screen and not control["name"]:
                    self.found.append(said + " has no name")
                in_row = control["left"] >= size[0] or control["right"] <= 0
                # Browsers give a slider's input a margin of two.
                if on_screen and not in_row and (control["left"] < -2 or control["right"] > size[0] + 2):
                    self.found.append(said + " is cut off")
            if self.screens:
                self.page.screenshot(path=self.screens / f"{self.engine}-{where.replace(' ', '-')}-{size[0]}.png")

    def tab(self, may_stay):
        """Press Tab and tell the name of the control that has the focus then, and whether it moved there."""
        self.page.evaluate("() => { window.tabbedFrom = document.activeElement; window.lookedAt = null }")
        self.page.keyboard.press("Tab")
        for moved in (True, False) if may_stay else (True,):
            try:
                found = self.page.wait_for_function(REACHED, arg=moved, timeout=(2000 if moved else 500) * PATIENCE)
                return found.json_value()["name"], moved
            except BrowserTimeout:
                pass
        raise AssertionError(f"Tab gave the focus to no other control. It is on {self.page.evaluate(HELD)}")

    def reach(self, name):
        """Press Tab until the control with this name has the focus."""
        # On a page that just opened, the first Tab can stay on the control a browser already shows as focused.
        passed, moved = [], True
        for _ in range(60):
            here, moved = self.tab(may_stay=moved)
            if re.search(name, here):
                return here
            passed.append(here[:40])
        raise AssertionError(f"Tab never reached {name}. It passed {passed}.")

    def press(self, key):
        self.trail.append(f"before {key}: {self.page.evaluate(HELD)}")
        self.page.keyboard.press(key)
        self.page.wait_for_timeout(500)
        self.trail.append(f"after {key}: {self.page.evaluate(HELD)}")


def verify(engine, screens=None):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        context = browser.new_context(viewport=dict(width=TALL[0], height=TALL[1]), reduced_motion="reduce")
        context.set_default_timeout(9000)
        context.on("weberror", lambda e: errors.append(str(e.error)[:120]))
        page = context.new_page()
        page.add_init_script("addEventListener('DOMContentLoaded', () => "
                             f"document.documentElement.style.fontSize = '{16 * LARGE}px')")
        tablet = Tablet(engine.name, page, screens)
        try:
            page.goto(wp.origin + "/reader/")
            accessible(page)
            tablet.check("Sign in")
            sign_in(page)
            click(page, WORDS.libraryStartReading)
            expect(button(page, WORDS.appTabLibrary)).to_be_visible()
            tablet.check("Home")
            tablet.reach(f"^{WORDS.appTabLibrary}$")
            tablet.press("Enter")
            tablet.check("Library")
            tablet.reach("The Lantern")
            tablet.press("Enter")
            expect(button(page, WORDS.libraryStart)).to_be_visible()
            tablet.check("Book details")
            tablet.reach(f"^{WORDS.libraryStart}$")
            tablet.press("Enter")
            expect(button(page, WORDS.clientCloseBook)).to_be_visible()
            tablet.check("Page")
            tablet.press("Escape")
            expect(button(page, WORDS.clientCloseBook)).to_have_count(0)
            tablet.press("Escape")
            expect(button(page, WORDS.appTabLibrary)).to_be_visible()
            tablet.reach(f"^{WORDS.appTabNotes}$")
            tablet.press("Enter")
            tablet.check("Notebook")
            older_notes(page)
            tablet.check("All notes")
            tablet.reach(NOTE_ROW.pattern)
            tablet.press("Enter")
            expect(button(page, WORDS.notesEditNote)).to_be_visible()
            tablet.check("Note")
            tablet.reach(f"^{WORDS.notesEditNote}$")
            tablet.press("Enter")
            field = page.locator("flt-semantics-host").get_by_role("textbox", name=WORDS.talkAnswer)
            focus_field(page, field)
            page.keyboard.press("ControlOrMeta+Home")
            page.keyboard.type("Draft. ")
            tablet.check("Editor")
            expect(field).to_be_focused()
            page.keyboard.type("Still here. ")
            expect(field).to_have_value(re.compile("^Draft. Still here. "))
            tablet.press("Escape")
            expect(button(page, WORDS.settingsKeepWriting)).to_be_visible()
            tablet.check("Discard")
            click(page, WORDS.settingsKeepWriting)
            expect(field).to_have_value(re.compile("^Draft. Still here. "))
            assert not tablet.found, "\n".join(tablet.found)
            assert not errors, errors
            print(engine.name, "keyboard, Escape, names, whole controls and a kept draft with large text passed", flush=True)
        except Exception:
            print("\n".join(tablet.found + tablet.trail + [f"at the end: {page.evaluate(HELD)}"]), flush=True)
            print(page.locator("body").aria_snapshot()[-1500:], flush=True)
            raise
        finally:
            context.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--screens", type=Path)
    screens = parser.parse_args().screens
    if screens:
        screens.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit):
            verify(engine, screens)
