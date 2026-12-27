"""A link can prepare a question for an AI, and never sends it. Opening any link asks an AI nothing (stand-in account)."""
from urllib.parse import quote, urlsplit

from browser import expect, sync_playwright
from flutter_dictation import THREADS, stand_in_account
from flutter_reader import READY, accessible, button, click, focus_field, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS

QUESTION = "Who holds the key?"
# Every kind of address the reader opens. A question can stand only in the first.
LINKS = ("ask/{book}/{question}", "ask/{book}", "ask", "chats", "book/{book}", "reader/{book}", "listen/{book}", "debrief/{book}/1",
         "finished/{book}", "search/{question}", "notebook", "highlights", "inbox", "settings/intelligence", "export")
WAIT = 1500


def verify(engine, width, height):
    errors, questions, asked, allowed = [], [], [], {("POST", THREADS)}
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, allowed_ai_writes=allowed, service_workers="block")
        stand_in_account(page, allowed, questions)

        def record(request):
            path = urlsplit(request.url).path
            # An open chat gets its account ready on the server. That sends nothing to a provider.
            if path == READY:
                return
            if request.method != "GET" and ("/ai/" in path or "/intelligence/run" in path or "/voice/" in path):
                asked.append(f"{request.method} {path}")

        page.on("request", record)

        def visit(link):
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/" + link.format(book=quote(book, safe=""), question=quote(QUESTION)))
            accessible(page)
            page.wait_for_timeout(WAIT)

        click(page, WORDS.clientCloseBook)
        for link in LINKS:
            visit(link)
            assert not asked and not questions, f"opening {link} asked {asked or questions}"
        visit(LINKS[0])
        box = page.locator("flt-semantics-host").get_by_role("textbox").last
        focus_field(page, box)
        expect(box).to_have_value(QUESTION)
        assert not asked and not questions, "looking at a prepared question sent it"
        # The same page does ask once the reader says so. Without this, a page that can't ask at all would pass too.
        asks_a_model("POST /api/v2/me/ai/threads/{id}/messages")
        click(page, WORDS.composerSend)
        for _ in range(100):
            if questions:
                break
            page.wait_for_timeout(100)
        assert [each["text"] for each in questions] == [QUESTION], questions
        expect(button(page, WORDS.commonTryAgain)).to_be_visible()
        assert not errors, errors
        print(engine.name, f"{width}x{height}: {len(LINKS)} kinds of link asked nothing, and Send asked once", flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 402, 874)
        verify(pw.webkit, 1194, 834)
