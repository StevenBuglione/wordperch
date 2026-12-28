"""Exercise one-shot browser speech with synthetic results and no audio."""
import json
from urllib.parse import quote
from browser import expect, sync_playwright
from flutter_reader import accessible, button, click, focus_field, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS


SAID = "Who are the characters so far?"
# Both constructor names are in use by the shipping reader.
RECOGNIZER = """
window.prompts = 0
window.aborted = 0
window.transcript = 'Who are the characters so far?'
window.SpeechRecognition = undefined
window.webkitSpeechRecognition = undefined
window[NAME] = class {
  start() {
    window.prompts++
    window.promptUnderTest = this
    if (this.interimResults !== false || this.maxAlternatives !== 1 || !this.lang) {
      throw Error('unexpected recognition settings')
    }
    if (window.behavior === 'wait') return
    if (window.behavior === 'denied') this.onerror(new Event('error'))
    this.finish()
  }
  finish() {
    const result = {length: 1, item: () => ({transcript: window.transcript})}
    this.onresult({results: {length: 1, item: () => result}})
    this.onend(new Event('end'))
    this.onend(new Event('end'))
  }
  stop() { setTimeout(() => this.finish(), 300) }
  abort() { window.aborted++ }
}
"""

# A phone offers the message box only to a reader with an account to ask.
MODELS = dict(
    accounts=[dict(id="synthetic", label="Synthetic", provider="anthropic", monogram="S", costLine="", privacyLine="",
                   models=[dict(id="model", label="Synthetic model", reasoning=False, tools=True, vision=False)])],
    defaults=dict(ask=dict(account="synthetic", model="model")), favorites=[], recent=[])


THREADS = "/api/v2/me/ai/threads"


def stand_in_account(page, allowed, questions):
    """An AI account that exists only in this browser. What it is asked is kept in questions, and it never answers."""
    page.route("**/api/v2/me/ai/models", lambda route: route.fulfill(json=MODELS))

    def start(route):
        """The server keeps the chat. It doesn't know the synthetic account, so the chat starts without one."""
        if route.request.method != "POST":
            return route.fallback()
        body = {key: value for key, value in route.request.post_data_json.items() if key != "choice"}
        reply = route.fetch(post_data=json.dumps(body))
        allowed.add(("POST", THREADS + "/" + reply.json()["id"] + "/messages"))
        route.fulfill(response=reply)

    def ask(route):
        questions.append(route.request.post_data_json)
        route.fulfill(status=503, json=dict(code="unavailable"))

    page.route("**" + THREADS, start)
    page.route("**" + THREADS + "/*/messages", ask)


def verify(engine, width, height, name):
    asks_a_model("POST /api/v2/me/ai/threads/{id}/messages")
    phone = width < 600
    errors, questions, agreed = [], [], []
    allowed = {("POST", THREADS)}
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, allowed_ai_writes=allowed,
                           service_workers="block")
        page.add_init_script(RECOGNIZER.replace("NAME", repr(name)))
        stand_in_account(page, allowed, questions)

        def visit(route):
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/" + route)
            accessible(page)

        def holds(words):
            """The browser learns what a message box holds only while it has the focus."""
            box = page.locator("flt-semantics-host").locator("textarea").last
            focus_field(page, box)
            expect(box).to_have_value(words)

        def speak(mic, *, done=None):
            """A denial, one result and a late event. Nothing is asked until the reader sends it."""
            asked = len(questions)
            expect(button(page, mic)).to_be_visible()
            assert page.evaluate("prompts") == 0
            page.evaluate("window.behavior = 'denied'")
            click(page, mic)
            if not agreed:
                expect(button(page, WORDS.onlineAgree)).to_be_visible()
                assert page.evaluate("prompts") == 0, "the microphone waits for the answer"
                click(page, WORDS.onlineAgree)
                agreed.append(True)
            page.wait_for_function("prompts === 1")
            expect(button(page, mic)).to_be_visible()
            holds("")
            if done:
                page.evaluate("window.behavior = 'wait'")
                click(page, mic)
                expect(button(page, done)).to_be_visible()
                click(page, WORDS.commonCancel)
                expect(button(page, mic)).to_be_visible()
                page.evaluate("window.promptUnderTest.finish()")
                holds("")
                aborted = page.evaluate("aborted")
                click(page, mic)
                click(page, done)
                holds(SAID)
                assert page.evaluate("aborted") == aborted, "Done keeps what was said"
            else:
                page.evaluate("window.behavior = 'result'")
                click(page, mic)
                holds(SAID)
            page.evaluate("window.promptUnderTest.onend(new Event('end'))")
            holds(SAID)
            assert len(questions) == asked, "what was heard waits for the reader"

        def send():
            asked = len(questions)
            click(page, WORDS.composerSend)
            # The question is kept for later once the app knows that it didn't arrive.
            expect(button(page, WORDS.composerTryAgain)).to_be_visible()
            page.wait_for_function("""([said, kept]) => Object.entries(localStorage).some(([key, value]) =>
                key.startsWith('wordperch.chat.drafts.') && value.split(said).length > kept)""", arg=[SAID, asked + 1])
            assert len(questions) == asked + 1 and questions[-1]["text"] == SAID, questions

        def leave(mic, away):
            page.evaluate("window.behavior = 'wait'")
            asked, aborted = len(questions), page.evaluate("aborted")
            click(page, mic)
            click(page, away)
            page.wait_for_function("before => window.aborted > before", arg=aborted)
            page.evaluate("window.promptUnderTest.finish()")
            page.wait_for_timeout(300)
            assert len(questions) == asked

        try:
            click(page, WORDS.clientCloseBook)
            for route in ("ask", "ask/" + quote(book, safe="")):
                visit(route)
                speak(WORDS.composerDictate, done=WORDS.commonDone)
                send()
            visit("ask")
            expect(button(page, WORDS.composerDictate)).to_be_visible()
            leave(WORDS.composerDictate, WORDS.composerHistory if phone else WORDS.appTabNotes)
            visit("")
            click(page, "The Lantern")
            click(page, WORDS.libraryStart)
            click(page, WORDS.clientReadingMode)
            click(page, WORDS.appTabAsk)
            holds(SAID)
            # With its accessibility tree on, Chromium hands a focused box its old words back after the app empties it.
            page.evaluate("document.activeElement.blur()")
            page.wait_for_timeout(350)
            click(page, WORDS.aiNewChat)
            speak(WORDS.composerDictate, done=WORDS.commonDone)
            page.keyboard.press("Control+a")
            page.keyboard.press("Backspace")
            leave(WORDS.composerDictate, WORDS.composerBack if phone else WORDS.commonClose)
            assert not errors, errors
            print(engine.name, "explicit dictation, denial, one result, cancellation passed", flush=True)
        except Exception:
            print(len(questions), page.locator("body").aria_snapshot()[-1160:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834, "SpeechRecognition")
        verify(pw.webkit, 402, 874, "webkitSpeechRecognition")
