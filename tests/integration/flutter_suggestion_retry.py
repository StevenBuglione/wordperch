"""Lose the Accept all reply after the server commits two synthetic merges."""
from pathlib import Path
import re
import sys
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parent))
from browser import sync_playwright
from flutter_contract import reading_server
from flutter_reader import accessible, button, older_notes
from wording import WORDS


def verify(engine):
    with reading_server() as (wp, book), engine.launch() as browser:
        _, session = wp.sign_in()

        def get(path):
            return wp.request(path, session=session)[0]

        def notes():
            return get(f"books/{book}/notes")["notes"]

        [card] = notes()
        for i in range(4):
            note = {key: card[key] for key in ("chapter", "href", "start", "end", "quote")}
            note.update(id=str(uuid4()), body=f"Thought {i + 1}")
            wp.request(f"books/{book}/notes", session=session, body=note, status=201)
        proposals = get("notes/suggestions")["suggestions"]
        assert len(proposals) == 2 and all(change["kind"] == "merge" for change in proposals)
        expected = {change["after"]["body"] for change in proposals}
        usage = get("me/intelligence/usage")
        context = browser.new_context(viewport=dict(width=1194, height=834), service_workers="block",
                                      reduced_motion="reduce")
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        name, value = session.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(12000)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        errors, attempts, results = [], [], []
        page.on("pageerror", lambda e: errors.append(e.name))

        def deliver(route):
            attempts.append(route.request.post_data_json)
            reply = route.fetch(max_retries=0)
            assert reply.ok, reply.status
            results.append(reply.json())
            if len(attempts) == 1:
                # The write succeeded, but the client did not receive its receipt.
                route.abort("failed")
            else:
                route.fulfill(response=reply)

        page.route("**/api/v2/notes/suggestions/accept", deliver)
        page.goto(wp.origin + "/reader/#/notebook")
        accessible(page)
        older_notes(page)
        page.get_by_role("button", name=re.compile("^2 suggested changes")).click()
        accept = button(page, "Accept all 2")
        accept.click()
        page.get_by_text("Couldn't change your notes.", exact=False).first.wait_for()
        committed = notes()
        assert len(attempts) == 1 and len(committed) == 3 and card in committed
        assert {n["body"] for n in committed if n["id"] != card["id"]} == expected
        accept.click()
        page.locator("flt-semantics").get_by_text(WORDS.notesSuggestionsNone, exact=True).wait_for()
        assert len(attempts) == 2 and attempts[0] == attempts[1]
        assert attempts[0]["operation"] and set(attempts[0]["ids"]) == {p["id"] for p in proposals}
        assert results[0] == results[1] and len(results[1]["changed"]) == 2
        assert notes() == committed and get("me/intelligence/usage") == usage and not errors
        # The two new notes still share an anchor. A later visit may propose
        # merging those two. It must not replay either original decision.
        [next_change] = get("notes/suggestions")["suggestions"]
        assert next_change["kind"] == "merge" and next_change["id"] not in attempts[0]["ids"]
        assert {next_change[k]["body"] for k in ("note", "other")} == expected
        print(engine.name, "two merges, lost receipt and retry without a duplicate revision passed", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    with sync_playwright() as pw:
        verify(pw.chromium)
        verify(pw.webkit)
