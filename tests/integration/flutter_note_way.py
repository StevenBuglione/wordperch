"""Change how notes are kept on a phone: a layout, a rule, a rule tried on one page, the yes and the undo.

There is no AI here. What the reader's model would answer is put where the server keeps it, and the server does the rest."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import time
from uuid import uuid4

from browser import expect, sync_playwright
from flutter_notes_tab import until
from flutter_reader import button, click, focus_field, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS

NOTES = [
    ("Mara keeps the lamp lit every night, whatever the weather, and never says who it is for.",
     "Who is the lamp for?", "A light for someone"),
    ("Jory promised to come back before the first frost. Nobody but Mara remembers him saying it.",
     "What did Jory promise?", "The promise"),
    ("The harbor master looks away when she passes. He knows more than he tells.",
     "Who else knows?", "The man who looks away"),
    ("The ferry bell rang twice.", "", ""),
]
SHORT = ["The lamp is for someone she won’t name.", "Only Mara remembers Jory’s promise.",
         "The harbor master knows more than he tells.", ""]
RULE = "Keep every note to one short sentence"


def verify(browser, screens=None):
    errors, held, asks = [], {}, []
    with reading_server(setup_data=lambda path, book: held.update(path=path)) as (wp, book):
        page = open_reader(browser, wp.origin, 402, 874, errors, service_workers="block")
        _, reader = wp.sign_in()
        page.set_default_timeout(12000)

        def shot(step):
            page.mouse.move(1, 500)
            page.wait_for_timeout(1300)
            if screens:
                page.screenshot(path=screens / f"{step}.png")

        def scroll(by):
            page.mouse.move(200, 500)
            page.mouse.wheel(0, by)
            page.wait_for_timeout(700)

        def way():
            return wp.request("me/notebook/way", session=reader)[0]

        def texts():
            return [block["text"] for block in wp.request("me/notebook/pages/" + mara, session=reader)[0]["blocks"]]

        def said(words):
            return page.get_by_text(words).first

        def answered(rule=None, layout=None):
            """The answer the reader's model would give, as the server keeps it until the reader decides."""
            with closing(sqlite3.connect(held["path"], timeout=20)) as db, db:
                who, revision = db.execute("SELECT principal_id, revision FROM notebook_page WHERE id=?", [mara]).fetchone()
                edition = db.execute("SELECT id FROM reading_edition WHERE series_id=?", [book]).fetchone()[0]
                blocks = [row[0] for row in db.execute("SELECT id FROM notebook_block WHERE page_id=? ORDER BY sort", [mara])]
                lines = [dict(block=block, cue=note[1] or "What rang?") if layout else dict(block=block, text=text)
                         for block, text, note in zip(blocks, SHORT, NOTES)]
                place = dict(book=book, edition=edition, section=0, offset=0)
                db.execute("INSERT OR REPLACE INTO notebook_trial(principal_id,id,page_id,revision,book_id,rule_id,layout,"
                           "lines,place,created_at) VALUES(?,?,?,?,?,?,?,?,?,?)",
                           [who, str(uuid4()), mara, revision, book, rule, layout, json.dumps(lines), json.dumps(place),
                            int(time.time() * 1000)])

        def able(route):
            """This server has no AI, so it never offers to try a rule. Offer it here."""
            told = route.fetch()
            body = told.json()
            (body.get("way") or body)["canTry"] = True
            route.fulfill(response=told, json=body)

        def asked(route):
            goal = route.request.post_data_json
            assert goal["page"] == mara, goal
            page.wait_for_timeout(1400)
            answered(goal.get("rule"), goal.get("layout"))
            asks.append(goal)
            route.fulfill(json=dict(id=goal["operationId"], status="done"))

        try:
            mara = wp.request("me/notebook/pages", session=reader, status=201, body=dict(
                operationId=str(uuid4()), title="Mara and the lamp", kind="page", book=book,
                blocks=[dict(id=str(uuid4()), kind="paragraph", text=text,
                             fields=dict(chapter=1, **(dict(cue=cue, name=name) if cue else {})))
                        for text, cue, name in NOTES]))[0]["page"]["id"]
            with closing(sqlite3.connect(held["path"], timeout=20)) as db, db:
                db.execute("UPDATE notebook_block SET author='agent' WHERE page_id=?", [mara])
            for label in (WORDS.clientCloseBook, WORDS.commonBack, WORDS.appTabNotes):
                click(page, label)
            door = page.get_by_role("button", name=re.compile("^How your notes are kept")).first
            for _ in range(8):
                if door.count() and door.is_visible():
                    break
                scroll(250)
            shot("1-door")
            door.click()
            page.get_by_role("heading", name=WORDS.notebookLookWay).first.wait_for()
            expect(button(page, WORDS.commonBack)).to_be_visible()
            shot("2-way")
            title = page.get_by_role("heading", name=WORDS.notebookLookWay).first.bounding_box()
            back = button(page, WORDS.commonBack).bounding_box()
            assert 0 < title["y"] - back["y"] - back["height"] < 40, (title, back)

            spoken = page.locator("flt-semantics-host").aria_snapshot()
            assert spoken.count(NOTES[0][0]) == 1, "The small pictures' notes are read aloud"
            questions = page.get_by_role("button", name=re.compile("^Questions\\.")).first
            questions.click()
            button(page, WORDS.notebookLookWayKeep).wait_for()
            shot("3-questions-tried")
            assert way()["layout"] == "plain", "Looking at a layout changed it"
            click(page, WORDS.studyCompareNotNow)
            expect(button(page, WORDS.notebookLookWayKeep)).to_have_count(0)
            page.get_by_role("button", name=re.compile("^Idea cards")).first.click()
            click(page, WORDS.notebookLookWayKeep)
            said("Your notes look like this now").wait_for()
            until(lambda: way()["layout"] == "cards", "The layout was not kept")
            shot("4-cards-kept")
            click(page, WORDS.voiceUndo)
            until(lambda: way()["layout"] == "plain", "The layout was not undone")

            scroll(900)
            click(page, WORDS.notebookLookAddRule)
            focus_field(page, page.locator("flt-semantics-host").get_by_role("textbox").first)
            page.keyboard.type(RULE)
            shot("5-writing")
            click(page, WORDS.commonDone)
            rule = until(lambda: way()["rules"], "The rule was not kept")[0]
            assert rule["words"] == RULE and "book" not in rule, rule
            said("New notes will follow this").wait_for()
            shot("6-rule")

            before = texts()
            page.route(re.compile("/me/notebook/way(/|$)"), able)
            asks_a_model("POST /api/v2/me/notebook/way/trial")
            page.route("**/me/notebook/way/trial", lambda route: asked(route) if route.request.method == "POST" else able(route))
            click(page, WORDS.commonBack)
            page.wait_for_timeout(700)
            door.click()
            scroll(900)
            page.get_by_role("button", name=re.compile("^" + RULE)).first.click()
            focus_field(page, page.locator("flt-semantics-host").get_by_role("textbox").first)
            page.keyboard.press("End")
            page.keyboard.type(" each")
            click(page, WORDS.commonDone)
            until(lambda: way()["rules"][0]["words"] == RULE + " each", "The rule was not changed")
            button(page, WORDS.notebookLookRuleShow).click()
            said("Trying it on your page").wait_for()
            said(f"Your page with “{RULE} each”").wait_for()
            said("Lines left out: 1").wait_for()
            shot("7-tried")
            assert texts() == before, "Trying a rule changed the page"
            page.get_by_role("button", name=re.compile("^Change this page")).first.click()
            said("This page follows it now").wait_for()
            until(lambda: texts() == SHORT[:3], "The page was not changed")
            shot("8-changed")
            click(page, WORDS.voiceUndo)
            until(lambda: texts() == before, "The change was not undone")

            answered(rule["id"])
            click(page, WORDS.commonBack)
            page.wait_for_timeout(700)
            door.click()
            click(page, WORDS.notebookLookRuleLeave)
            until(lambda: "trial" not in way(), "The trial stayed")
            assert texts() == before

            with closing(sqlite3.connect(held["path"], timeout=20)) as db, db:
                db.execute("UPDATE notebook_block SET fields='{\"chapter\":1}' WHERE page_id=?", [mara])
            click(page, WORDS.commonBack)
            page.wait_for_timeout(700)
            door.click()
            page.get_by_role("button", name=re.compile("^Questions\\.")).first.click()
            said("Getting your page ready").wait_for()
            click(page, WORDS.notebookLookWayKeep)
            until(lambda: way()["layout"] == "questions", "The layout was not kept")
            cues = [block["fields"].get("cue") for block in wp.request("me/notebook/pages/" + mara, session=reader)[0]["blocks"]]
            assert cues[0] == NOTES[0][1], cues
            click(page, WORDS.voiceUndo)
            until(lambda: way()["layout"] == "plain", "The layout was not undone")
            assert [list(ask)[-1] for ask in asks] == ["rule", "layout"], asks

            wp.request("me/notebook/way/rules", session=reader, status=201, body=dict(words="Write long notes with everything", book=book))
            click(page, WORDS.commonBack)
            page.wait_for_timeout(700)
            door.click()
            page.get_by_role("heading", name=WORDS.notebookLookWay).first.wait_for()
            scroll(900)
            said("Write long notes with everything").wait_for()
            shot("9-clash")

            for layout in ("questions", "cards"):
                wp.request("me/notebook/way", method="PUT", session=reader, body=dict(layout=layout))
                click(page, WORDS.commonBack)
                page.wait_for_timeout(700)
                opened = page.get_by_role("button", name=re.compile("^Mara and the lamp")).first
                for _ in range(8):
                    if opened.count() and opened.is_visible():
                        break
                    scroll(250)
                opened.click()
                page.get_by_role("heading", name="Mara and the lamp").first.wait_for()
                expect(button(page, WORDS.libraryHomeEdit)).to_be_visible()
                shot(f"a-page-{layout}")
            click(page, WORDS.libraryHomeEdit)
            page.wait_for_timeout(900)
            page.get_by_text(NOTES[3][0]).first.click()
            page.wait_for_timeout(500)
            page.keyboard.press("End")
            page.keyboard.type(" I heard it.")
            until(lambda: texts()[3].endswith("I heard it."), "The edit never reached the server")
            click(page, WORDS.commonDone)
            click(page, WORDS.commonBack)
            said("The ferry bell rang twice. I heard it.").wait_for()
            shot("b-edited")
            assert not errors, errors
            print("layouts, rule, trial, yes, undo and drawn pages passed", flush=True)
        except Exception:
            shot("failed")
            print(page.locator("body").aria_snapshot()[-3500:], flush=True)
            raise
        page.context.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--screens", type=Path)
    args = parser.parse_args()
    if args.screens:
        args.screens.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as play:
        with play.chromium.launch(
            executable_path=os.environ.get("CHROME_BIN") or shutil.which("chromium"),
            args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        ) as opened:
            verify(opened, args.screens)
