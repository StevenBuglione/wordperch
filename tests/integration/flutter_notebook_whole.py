"""Open a finished book's page on a phone, for a novel, a book of ideas and three hundred notes, follow its sources and edit it by hand."""
import argparse
import os
from pathlib import Path
import re
import shutil
from uuid import uuid4

from browser import expect, sync_playwright
from flutter_notes_tab import until
from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS


def lines(book, words, notes):
    def source(at):
        note = notes[at % len(notes)]
        return dict(kind="note", id=note["id"], book=book, href=note["href"], start=note["start"], end=note["end"],
                    chapter=1 + at % 3)

    def line(part, text, *at, kind="paragraph", **fields):
        return dict(id=str(uuid4()), kind=kind, text=text, sources=[source(one) for one in at],
                    fields=dict(part=part, kept=words["kept"], **fields))

    made = [line("made", text, at) for at, text in enumerate(words["made"])]
    things = [line("thing", text, chapter - 1, name=name, thing=kind, chapter=chapter)
              for name, kind, moments in words["things"] for chapter, text in moments]
    ties = [line("tie", text, chapter - 1, one=one, other=other, chapter=chapter)
            for one, other, chapter, text in words["ties"]]
    asked = []
    for at, (question, answer) in enumerate(words["wondered"]):
        more = dict(answer=answer, answered=dict(sources=[source(at + 1)], pages=[], chapter=2)) if answer else {}
        asked.append(line("wondered", question, at, kind="prompt", **more))
    changed = []
    for about, before, after in words["changed"]:
        pair = str(uuid4())
        changed += [line("changed", before, 0, about=about, pair=pair, side="before"),
                    line("changed", after, 1, 2, about=about, pair=pair, side="after")]
    met = []
    for title, text in words["meets"]:
        one = line("meets", text, 0, book="other", title=title)
        met.append(one | dict(sources=one["sources"] + [dict(source(1), book="other", id="far")]))
    return made + things + ties + asked + changed + met


NOVEL = dict(
    kept=23,
    made=["It is a book about waiting, and who gets to stop.", "The lamp was never for the ships."],
    things=[("Mara", "person", [(1, "Keeps the lamp and says little."), (3, "Walks away from it.")]),
            ("Jory", "person", [(1, "Promises to come back."), (2, "Rings the ferry bell.")]),
            ("The quay", "place", [(1, "Lit every night.")]),
            ("The lantern", "thing", [(2, "Its light is a promise."), (3, "Goes out.")])],
    ties=[("Mara", "The lantern", 2, "keeps it lit"), ("Mara", "Jory", 1, "waits for him"),
          ("Mara", "Jory", 3, "stops waiting"), ("The lantern", "The quay", 2, "lights it")],
    wondered=[("Why does Jory ring the bell?", "He wants to be heard, not seen."), ("Who lit the lamp first?", "")],
    changed=[("Mara", "She stays because she is loyal.", "She stays because leaving would be a choice.")],
    meets=[("The Salt Road", "Both books ask what a promise is worth once nobody is watching.")],
)
IDEAS = dict(
    kept=3,
    made=["Attention is something you spend."],
    things=[("Attention", "idea", [(1, "Shown as a budget."), (2, "Shown as a habit.")]),
            ("Rest", "idea", [(2, "What gives it back.")])],
    ties=[("Rest", "Attention", 2, "restores")],
    wondered=[("Can it be trained?", "")],
    changed=[],
    meets=[],
)

NAMES = ["Mara", "Jory", "Agnes", "Tobias", "Hanne", "Ines", "Old Pell", "The harbour master", "The quay", "The mill",
         "The lantern", "The rope", "The north lighthouse", "Sister Oda", "The ferry", "The ledger", "Wick", "The well"]
MANY = dict(
    kept=300,
    made=[f"{who} is the one who changes most between the first night and the last." for who in NAMES[:8]],
    things=[(who, ("person", "place", "thing")[at % 3], [(1, f"Seen on night {at + 1}."), (3, "Seen again at the end.")])
            for at, who in enumerate(NAMES)],
    ties=[(who, NAMES[(at * step + step) % len(NAMES)], 1 + at % 3, ("waits for", "owes", "lies to")[at % 3])
          for step in (3, 5) for at, who in enumerate(NAMES) if (at * step + step) % len(NAMES) != at],
    wondered=[(f"Why does {who} come back on night {night}?", "To see if the lamp is lit." if night % 2 else "")
              for night in range(1, 7) for who in NAMES[:10]],
    changed=[(who, f"{who} stays out of duty.", f"For {who}, leaving would be a choice.") for who in NAMES[:6]],
    meets=[(f"Book {at + 1} of the coast", "Both ask what a promise is worth.") for at in range(5)],
)


def verify(browser, screens=None, only=None):
    for name, words in (("novel", NOVEL), ("ideas", IDEAS), ("many", MANY)):
        if only not in (None, name):
            continue
        errors = []
        with reading_server() as (wp, book):
            page = open_reader(browser, wp.origin, 402, 874, errors)
            _, reader = wp.sign_in()
            page.set_default_timeout(12000)

            def shot(step):
                page.mouse.move(1, 500)
                page.wait_for_timeout(1100)
                if screens:
                    page.screenshot(path=screens / f"{name}-{step}.png")

            def journal():
                return wp.request("me/notebook/books/" + book, session=reader)[0]

            try:
                notes = [scrap for scrap in journal()["scraps"] if scrap.get("href")]
                assert notes, "The sample book has no highlights"
                assert "canMakeOnePage" not in journal(), "An unfinished book was offered a page"
                click(page, WORDS.clientCloseBook)
                click(page, WORDS.clientBookActions)
                click(page, WORDS.libraryMenuMarkFinished)
                click(page, WORDS.libraryFinishedBackHome)
                assert until(lambda: journal().get("canMakeOnePage"), "A finished book wasn't offered a page")
                click(page, WORDS.appTabNotes)
                page.get_by_role("button", name=re.compile("^The Lantern, journal")).first.click()
                page.get_by_role("button", name=re.compile("^Put this book on one page")).first.wait_for()
                expect(page.get_by_text(WORDS.pagesClosed)).to_have_count(0)
                shot("1-journal-offer")

                made = wp.request("me/notebook/pages", session=reader, status=201, body=dict(
                    operationId=str(uuid4()), title="The Lantern", kind="book", book=book,
                    blocks=lines(book, words, notes)))[0]["page"]["id"]
                opened = page.get_by_role("button", name=re.compile("^This book on one page")).first
                opened.wait_for()
                shot("2-journal")
                opened.click()
                page.get_by_role("heading", name=WORDS.notebookLookMade).first.wait_for()
                shot("3-page")
                page.mouse.move(200, 500)
                for step in ("4-map", "5-questions", "6-end"):
                    page.mouse.wheel(0, 560)
                    shot(step)
                page.mouse.wheel(0, -4000)
                page.wait_for_timeout(600)

                click(page, WORDS.libraryHomeEdit)
                page.wait_for_timeout(900)
                page.get_by_text(words["made"][0]).first.click()
                page.wait_for_timeout(500)
                page.keyboard.press("End")
                page.keyboard.type(" Mine now.")
                page.get_by_text(re.compile(f"^{words['things'][0][0]}, Chapter 1")).first.wait_for()
                shot("7-edit")

                def kept():
                    blocks = wp.request("me/notebook/pages/" + made, session=reader)[0]["blocks"]
                    return blocks[0] if blocks[0]["text"].endswith("Mine now.") else None

                line = until(kept, "The edit never reached the server")
                assert line["fields"]["part"] == "made" and line["sources"], line
                click(page, WORDS.commonDone)
                click(page, WORDS.commonBack)
                changed = page.get_by_role("button", name=re.compile(r"Mine now\."))
                changed.first.wait_for()
                shot("8-edited")

                page.mouse.move(200, 500)
                if words["changed"]:
                    page.mouse.wheel(0, 4000)
                    page.wait_for_timeout(800)
                    page.get_by_role("button", name=re.compile("leaving would be a choice")).first.click()
                    page.get_by_role("heading", name=WORDS.pagesWholeSources).first.wait_for()
                    shot("9-sources")
                    page.keyboard.press("Escape")
                    page.wait_for_timeout(600)
                    page.mouse.wheel(0, -4000)
                    page.wait_for_timeout(800)
                changed.first.click()
                expect(button(page, WORDS.clientCloseBook)).to_be_visible()
                shot("a-passage")
                assert not errors, errors
                print(f"{name}: offer, page, edit, sources and passage passed", flush=True)
            except Exception:
                shot("failed")
                print(page.locator("body").aria_snapshot()[-2500:], flush=True)
                raise
        page.context.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--only", choices=("novel", "ideas", "many"))
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as play:
        with play.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        ) as opened:
            verify(opened, args.screens, args.only)
