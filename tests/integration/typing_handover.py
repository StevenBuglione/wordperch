"""Check that a field keeps every key typed before Flutter listens to it, with an intercepted, empty origin.

This page plays Flutter's part: it attaches its listener late, then writes the field's old text back. So the
test needs no server and no built reader. flutter_typing.py checks the same with the reader.
"""
import argparse
import os
from pathlib import Path
import shutil

from browser import sync_playwright


ROOT = Path(__file__).resolve().parents[2]
TYPING = ROOT / "apps/flutter/web_reader/typing.js"
PAGE = """<title>Typing test</title>
<input id="field" data-semantics-role="text-field"><textarea id="note" data-semantics-role="text-field"></textarea>
<input id="other" data-semantics-role="text-field"><input id="plain">
<script>
  const told = {}, sets = {};
  function write(id, text) {
    const field = document.getElementById(id);
    field.value = text;
    field.setSelectionRange(text.length, text.length);
  }
  function listen(id, text) {
    const field = document.getElementById(id);
    let last = text;
    sets[id] = () => { if (field.value !== last) told[id] = last = field.value; };
    field.addEventListener('input', sets[id]);
  }
  function leave(id) { document.getElementById(id).removeEventListener('input', sets[id]); }
  function takeOver(id, text) { listen(id, text); write(id, text); }
  function compose(id, name, text) {
    const field = document.getElementById(id);
    if (name === 'input') Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, text);
    field.dispatchEvent(name === 'input' ? new InputEvent('input', {bubbles: true, isComposing: true})
      : new CompositionEvent(name, {bubbles: true, data: text}));
  }
</script>"""


def fresh(browser):
    context = browser.new_context(service_workers="block")
    context.route("**/*", lambda r: r.fulfill(status=200, content_type="text/html", body=PAGE))
    page = context.new_page()
    page.goto("http://wordperch.test/")
    page.add_script_tag(path=str(TYPING))
    return page


def held(page, name="field"):
    page.wait_for_timeout(60)
    return page.evaluate("id => [document.getElementById(id).value, told[id] ?? null]", name)


def same(found, wanted, what):
    assert found == wanted, f"{what}: {found}, not {wanted}"


def early_keys(browser):
    for name in ("field", "note"):
        page = fresh(browser)
        page.click(f"#{name}")
        page.keyboard.type("made")
        page.evaluate("id => write(id, '')", name)
        page.evaluate("id => takeOver(id, '')", name)
        page.keyboard.type(" up")
        same(held(page, name), ["made up", "made up"], "keys on both sides of the takeover")

    page = fresh(browser)
    page.evaluate("write('field', 'old')")
    page.click("#field")
    page.keyboard.press("Control+a")
    page.keyboard.type("new")
    page.evaluate("takeOver('field', 'old')")
    same(held(page), ["new", "new"], "typed over the old text")

    page = fresh(browser)
    page.click("#field")
    page.evaluate("""() => {
        const field = document.getElementById('field');
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, 'from a manager');
        field.dispatchEvent(new Event('input', {bubbles: true}));
        takeOver('field', '');
    }""")
    same(held(page), ["from a manager", "from a manager"], "a password manager's fill")

    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("sent")
    page.keyboard.press("Enter")
    page.evaluate("takeOver('field', '')")
    same(held(page), ["sent", "sent"], "Enter before Flutter listens loses nothing")


def deleting(browser):
    page = fresh(browser)
    page.evaluate("write('field', 'olden')")
    page.click("#field")
    page.keyboard.press("End")
    page.keyboard.press("Backspace")
    page.keyboard.press("Backspace")
    page.evaluate("takeOver('field', 'olden')")
    same(held(page), ["old", "old"], "letters deleted at once stay deleted")

    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("ab")
    page.keyboard.press("Backspace")
    page.keyboard.press("Backspace")
    page.evaluate("takeOver('field', '')")
    same(held(page)[0], "", "everything typed was deleted again")


def on_purpose(browser):
    for text, what in (("", "cleared after sending"), ("Sent", "changed by the app"), ("mad", "cut short by the app")):
        page = fresh(browser)
        page.click("#field")
        page.keyboard.type("made")
        page.evaluate("takeOver('field', '')")
        same(held(page), ["made", "made"], what)
        page.evaluate("text => write('field', text)", text)
        same(held(page)[0], text, what)
        same(page.evaluate("Object.hasOwn(document.getElementById('field'), 'value')"), False, "the watch is over")

    page = fresh(browser)
    page.click("#field")
    page.evaluate("takeOver('field', '')")
    page.keyboard.type("query")
    page.evaluate("write('field', '')")
    same(held(page)[0], "", "a search cleared at once")

    page = fresh(browser)
    page.click("#plain")
    page.keyboard.type("x")
    page.evaluate("write('plain', '')")
    same(held(page, "plain")[0], "", "other fields are left alone")


def composing(browser):
    page = fresh(browser)
    page.click("#field")
    page.evaluate("""() => {
        compose('field', 'compositionstart', '');
        compose('field', 'input', 'に');
        takeOver('field', '');
    }""")
    same(held(page), ["に", None], "a word being composed isn't interrupted")
    page.evaluate("() => { compose('field', 'input', 'にほ'); }")
    same(held(page), ["にほ", "にほ"], "the composed text goes on")
    page.evaluate("() => { compose('field', 'input', '日本'); compose('field', 'compositionend', '日本'); }")
    same(held(page), ["日本", "日本"], "the composed word is whole")

    page = fresh(browser)
    page.click("#field")
    page.evaluate("""() => {
        compose('field', 'compositionstart', '');
        compose('field', 'input', '´');
        compose('field', 'input', 'é');
        compose('field', 'compositionend', 'é');
        takeOver('field', '');
    }""")
    same(held(page), ["é", "é"], "an accent")


def left_at_once(browser):
    """Text filled into a field that is left before Flutter listens is offered to the app, once and for that field."""
    def offered(page, *steps):
        page.evaluate("""() => {
            window.offers = [];
            window.accepts = true;
            window.wordperchTyped = (x, y, ...said) => {
                offers.push([document.elementFromPoint(x, y).id, ...said]);
                return accepts;
            };
            window.fill = (id, text) => {
                const field = document.getElementById(id);
                field.focus();
                Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, text);
                field.dispatchEvent(new Event('input', {bubbles: true}));
            };
        }""")
        for step in steps:
            page.evaluate(step)
        return page.evaluate("offers")

    page = fresh(browser)
    page.evaluate("document.getElementById('other').type = 'password'")
    found = offered(page, "() => { fill('field', 'ada'); fill('other', 'secret'); document.getElementById('plain').focus(); }")
    same(found, [["field", "", "ada", False], ["other", "", "secret", True]], "each field's own text")

    page = fresh(browser)
    page.evaluate("write('field', 'old')")
    found = offered(page, "() => { fill('field', 'new'); document.getElementById('plain').click(); }",
                    "() => takeOver('field', 'new')")
    same(found, [["field", "old", "new", False]], "a button pressed at once, while the field keeps the focus")
    same(held(page)[0], "new", "the field goes on with the new text")

    page = fresh(browser)
    found = offered(page, "() => fill('field', 'one')", "() => document.getElementById('plain').click()",
                    "() => fill('field', 'one two')", "() => write('field', 'one')")
    same(held(page)[0], "one two", "what the app was given never replaces what came after it")

    page = fresh(browser)
    found = offered(page, "() => { fill('field', 'ada'); takeOver('field', ''); }", "() => new Promise(r => setTimeout(r, 60))",
                    "() => fill('other', 'x')")
    same(found, [], "a field Flutter listens to is Flutter's own")

    page = fresh(browser)
    said = []
    page.on("console", lambda message: said.append(message.text))
    page.click("#field")
    page.keyboard.type("no app yet")
    page.evaluate("document.activeElement.blur()")
    same(held(page), ["no app yet", None], "without the app nothing breaks")
    same(page.evaluate("[localStorage.length, sessionStorage.length]"), [0, 0], "nothing is stored")
    same(said, [], "nothing is logged")


def moving_on(browser):
    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("ada")
    page.focus("#other")
    page.keyboard.type("secret")
    page.evaluate("takeOver('other', '')")
    same(held(page, "other"), ["secret", "secret"], "the second field has its own text")
    page.evaluate("takeOver('field', '')")
    same(held(page, "field"), ["", None], "the first field takes no part in it")
    same(held(page, "other"), ["secret", "secret"], "nothing moved between the fields")

    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("a")
    page.evaluate("takeOver('field', '')")
    page.evaluate("leave('field')")
    page.focus("#other")
    page.focus("#field")
    page.keyboard.type("b")
    page.evaluate("takeOver('field', 'a')")
    same(held(page)[0], page.evaluate("told.field"), "a field that is entered again")
    assert sorted(held(page)[0]) == ["a", "b"], held(page)

    page = fresh(browser)
    page.click("#field")
    page.keyboard.type("kept nowhere")
    page.evaluate("document.activeElement.blur()")
    page.wait_for_timeout(30)
    same(page.evaluate("Object.hasOwn(document.getElementById('field'), 'value')"), False, "leaving ends the watch")
    same(page.evaluate("[localStorage.length, sessionStorage.length]"), [0, 0], "nothing is stored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=("chromium", "webkit", "firefox"), default="chromium")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Typing checks require Python assertions")
    with sync_playwright() as play:
        options = {}
        if args.engine == "chromium":
            options = dict(executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
                           args=["--disable-background-networking"])
        with getattr(play, args.engine).launch(**options) as browser:
            for check in (early_keys, deleting, on_purpose, composing, left_at_once, moving_on):
                check(browser)
    print(args.engine, "early keys, deleting, clearing, composing, leaving at once and moving between fields passed")
